//! 传输管理器：同一时刻只允许一个发送或接收任务；取消立即丢弃临时数据。
//!
//! 决策：
//! - 发送：生成 3 词传输码（与 CLI 对齐）→ `sender_device_session`（普通发送
//!   内部即 dual 降级）→ `orchestrate::serve_file`；
//! - 接收：`receiver_session_with` / `receiver_pairing_session` /
//!   `receiver_device_session` → `orchestrate::receive` 写入 inbox；
//! - 取消：保存 core `AbortHandle`，取消后等待任务收尾并清理临时文件
//!   （orchestrate 的 TempGuard 负责）；不做断点续传；
//! - 进度按约 250ms 节流推送，结束时强制发送最终状态。

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

use hermod_core::orchestrate::{PayloadSource, ReceiveOptions, ServeOptions, receive, serve_file};
use hermod_core::session::SessionOptions;
use hermod_core::transfer::{Kind, TransferOffer};
use hermod_core::{AbortHandle, TransportConnection};

use super::events::{ReceiptPayload, TransferDirection, TransferStatePayload};
use tokio::sync::Notify;

const SAMPLE_MS: u64 = 250;

/// 共享的最后状态快照（get_transfer_status 用）。
pub type StateSlot = Arc<Mutex<Option<TransferStatePayload>>>;

/// 单任务槽：acquire 成功后交给任务闭包保管。
pub struct TaskSlot {
    pub generation: u64,
    pub state: StateSlot,
    pub cancelled: Arc<AtomicBool>,
    cancel_setup: Arc<Notify>,
}

#[derive(Default)]
pub struct TransferManager {
    inner: Mutex<Option<RunningTask>>,
    next_generation: AtomicU64,
}

struct RunningTask {
    generation: u64,
    abort: AbortHandle,
    cancelled: Arc<AtomicBool>,
    state: StateSlot,
}

impl TransferManager {
    /// 占用任务槽；已有任务时返回 None（单任务锁）。
    pub fn acquire(&self) -> Option<TaskSlot> {
        let mut inner = self.inner.lock().ok()?;
        if inner.is_some() {
            return None;
        }
        let generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
        let slot = TaskSlot {
            generation,
            state: Arc::new(Mutex::new(None)),
            cancelled: Arc::new(AtomicBool::new(false)),
            cancel_setup: Arc::new(Notify::new()),
        };
        let wake = slot.cancel_setup.clone();
        *inner = Some(RunningTask {
            generation,
            // Keep a permit even if the user cancels before the session is polled.
            abort: AbortHandle::new(move || wake.notify_one()),
            cancelled: slot.cancelled.clone(),
            state: slot.state.clone(),
        });
        Some(slot)
    }

    /// 会话建立后登记真实的连接中断句柄。
    pub fn set_abort(&self, generation: u64, abort: AbortHandle) {
        if let Ok(mut inner) = self.inner.lock()
            && let Some(task) = inner.as_mut()
            && task.generation == generation
        {
            if task.cancelled.load(Ordering::Relaxed) {
                abort.abort();
            }
            task.abort = abort;
        }
    }

    /// 仅当 generation 仍是当前任务时释放；新任务不受影响。
    pub fn release(&self, generation: u64) {
        if let Ok(mut inner) = self.inner.lock()
            && inner
                .as_ref()
                .is_some_and(|task| task.generation == generation)
        {
            inner.take();
        }
    }

    pub fn has_active(&self) -> bool {
        self.inner
            .lock()
            .map(|inner| inner.is_some())
            .unwrap_or(false)
    }

    /// 取消当前任务：标记 + 中断连接；收尾由任务闭包完成。
    pub fn cancel_active(&self) -> bool {
        self.cancel_if(None)
    }
    fn cancel_if(&self, expected: Option<u64>) -> bool {
        if let Ok(inner) = self.inner.lock()
            && let Some(task) = inner.as_ref()
            && expected.is_none_or(|id| task.generation == id)
        {
            task.cancelled.store(true, Ordering::Relaxed);
            task.abort.abort();
            return true;
        }
        false
    }

    /// 最近一次状态快照；无任务时为 idle。
    pub fn snapshot(&self) -> TransferStatePayload {
        let last = self.inner.lock().ok().and_then(|inner| {
            inner
                .as_ref()
                .and_then(|task| task.state.lock().ok().and_then(|s| s.clone()))
        });
        last.unwrap_or(TransferStatePayload {
            metrics: None,
            ip_family: None,
            direction: None,
            phase: "idle".into(),
            code: None,
            file: None,
            bytes: 0,
            total: None,
            speed: None,
            error: None,
            receipt: None,
        })
    }
}

#[cfg(target_os = "android")]
fn monitor_service(app: &AppHandle, manager: Arc<TransferManager>, slot: &TaskSlot, sending: bool) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let id = slot.generation;
    tauri::async_runtime::spawn(async move {
        use hermod_android_plugin::service;
        use serde_json::json;
        if let Err(e) = service(&window, json!({"action":"start","id":id,"sending":sending})).await
        {
            hermod_core::log_warn!(error=%e,"background transfer service unavailable");
            return;
        }
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(700)).await;
            let state = manager.inner.lock().ok().and_then(|t| {
                t.as_ref()
                    .filter(|t| t.generation == id)
                    .map(|t| t.state.clone())
            });
            let Some(state) = state else { break };
            let Some(p) = state.lock().ok().and_then(|p| p.clone()) else {
                continue;
            };
            let percent = p
                .total
                .filter(|&n| n > 0)
                .map_or(-1, |n| (p.bytes.saturating_mul(100) / n).min(99) as i64);
            let update = json!({
                "action": "update", "id": id, "bytes": p.bytes,
                "speed": p.speed.unwrap_or(0), "percent": percent
            });
            if service(&window, update).await.unwrap_or(false) {
                manager.cancel_if(Some(id));
                break;
            }
        }
        let _ = service(&window, json!({"action":"stop","id":id})).await;
    });
}

/// 进度/状态上报：节流 + 快照 + 事件。
#[derive(Clone)]
pub struct Reporter {
    network: Option<hermod_core::transport::NetworkStatsHandle>,
    app: AppHandle,
    direction: TransferDirection,
    slot: StateSlot,
    bytes: Arc<AtomicU64>,
    meter: Arc<Mutex<super::metrics::Meter>>,
    pack: Option<hermod_core::archive::PackProgress>,
    started: Instant,
}

impl Reporter {
    pub fn new(app: AppHandle, slot: StateSlot, direction: TransferDirection) -> Self {
        Self {
            network: None,
            app,
            direction,
            slot,
            bytes: Default::default(),
            meter: Default::default(),
            pack: None,
            started: Instant::now(),
        }
    }

    fn connected(mut self, conn: &impl TransportConnection) -> Self {
        self.network = conn.network_stats();
        self.started = Instant::now();

        self
    }

    async fn track<T>(&self, name: &str, size: Option<u64>, future: impl Future<Output = T>) -> T {
        let mut timer = tokio::time::interval(std::time::Duration::from_millis(SAMPLE_MS));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        tokio::pin!(future);
        loop {
            tokio::select! {
                result = &mut future => return result,
                _ = timer.tick() => {
                    let bytes = self.bytes.load(Ordering::Relaxed);
                    self.report(self.custom("transferring", None, Some(name.to_owned()), bytes, size, None, None))
                }
            }
        }
    }
    fn report(&self, mut payload: TransferStatePayload) {
        if self.network.is_some() || payload.phase == "transferring" || payload.phase == "completed"
        {
            let ms = self.started.elapsed().as_millis() as u64;
            let net = self
                .network
                .as_ref()
                .map(|n| n.snapshot())
                .unwrap_or_default();
            payload.ip_family = net.ip_family;
            let (speed, metrics) = self.meter.lock().unwrap().sample(
                ms,
                payload.bytes,
                self.pack.as_ref().map(|p| p.snapshot()),
                net,
            );
            payload.speed = Some(speed);
            payload.metrics = Some(metrics);
        }
        if let Ok(mut slot) = self.slot.lock() {
            *slot = Some(payload.clone());
        }
        let _ = super::events::emit_transfer_state(&self.app, &payload);
    }
    #[allow(clippy::too_many_arguments)]
    fn custom(
        &self,
        phase: &str,
        code: Option<String>,
        file: Option<String>,
        bytes: u64,
        total: Option<u64>,
        error: Option<String>,
        receipt: Option<ReceiptPayload>,
    ) -> TransferStatePayload {
        TransferStatePayload {
            metrics: None,
            ip_family: None,
            direction: Some(self.direction),
            phase: phase.into(),
            code,
            file,
            bytes,
            total,
            speed: None,
            error,
            receipt,
        }
    }

    fn finish_ok(
        &self,
        file_name: &str,
        size: u64,
        sha256: String,
        inbox_id: Option<String>,
        archive: bool,
    ) {
        self.report(self.custom(
            "completed",
            None,
            Some(file_name.to_string()),
            size,
            Some(size),
            None,
            Some(ReceiptPayload {
                archive,
                inbox_id,
                file_name: file_name.to_string(),
                size,
                sha256,
            }),
        ));
    }

    fn finish_err(&self, file_name: Option<String>, cancelled: bool, error: String) {
        let phase = if cancelled { "cancelled" } else { "failed" };
        self.report(self.custom(
            phase,
            None,
            file_name,
            0,
            None,
            (!cancelled).then_some(error),
            None,
        ));
    }
}

#[cfg(target_os = "android")]
struct SelectionCleanup(AppHandle, Vec<std::path::PathBuf>);

#[cfg(target_os = "android")]
impl Drop for SelectionCleanup {
    fn drop(&mut self) {
        if let Some(window) = self.0.get_webview_window("main") {
            let paths = self.1.iter().map(|p| p.display().to_string()).collect();
            tauri::async_runtime::spawn(async move {
                let _ = hermod_android_plugin::cleanup_selection(&window, paths).await;
            });
        }
    }
}

/// 发送任务上下文；由命令层组装后 spawn。
pub struct SendTask {
    pub app: AppHandle,
    pub manager: Arc<TransferManager>,
    pub slot: TaskSlot,
    pub config: hermod_core::config::Config,
    pub options: SessionOptions,
    pub identity: Arc<hermod_core::identity::Identity>,
    pub contacts: hermod_core::contacts::Contacts,
    pub paths: Vec<std::path::PathBuf>,
    pub zstd_level: i32,
    pub pair: bool,
}

impl SendTask {
    /// 校验文件、生成传输码并启动任务。
    pub fn start(self) -> Result<(), String> {
        let pack = hermod_core::archive::PackProgress::default();
        #[cfg(windows)]
        let selected = if crate::platform::windows::picker::packaged() {
            Some(crate::platform::windows::picker::prepare(
                &self.paths,
                self.zstd_level,
                pack.clone(),
            )?)
        } else {
            None
        };
        #[cfg(not(windows))]
        let selected: Option<(TransferOffer, PayloadSource)> = None;
        let (offer, source) = if let Some(selected) = selected {
            selected
        } else if let [path] = self.paths.as_slice()
            && path.is_file()
        {
            let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
            if !meta.is_file() {
                return Err("not a regular file".into());
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("invalid file path")?
                .to_owned();
            (
                TransferOffer {
                    kind: Kind::File,
                    name,
                    size: Some(meta.len()),
                },
                PayloadSource::File(path.clone()),
            )
        } else {
            #[cfg(target_os = "android")]
            let archive = {
                let window = self
                    .app
                    .get_webview_window("main")
                    .ok_or("missing Android webview")?;
                let listing = window.clone();
                hermod_core::archive::prepare_batched(
                    self.paths.clone(),
                    self.zstd_level,
                    pack.clone(),
                    move |path| hermod_android_plugin::list_send_directory(&listing, path),
                    move |path| hermod_android_plugin::open_send_files(&window, path),
                )
            };
            #[cfg(not(target_os = "android"))]
            let archive = hermod_core::archive::prepare_tracked(
                self.paths.clone(),
                self.zstd_level,
                pack.clone(),
            );
            archive.map_err(|e| e.to_string())?
        };
        offer.validate()?;
        #[cfg(windows)]
        crate::platform::windows::picker::forget(&self.paths);
        let kind = offer.kind;
        let size = offer.size;
        let file_name = offer.name.clone();
        let mut options = self.options.clone();
        options.multi_stream_capable = kind == Kind::File;
        options.offer = Some(offer);

        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        let (_channel, code) = hermod_core::crypto::wordlist::generate_transfer_code(&mut rng, 3);

        let reporter = Reporter::new(
            self.app.clone(),
            self.slot.state.clone(),
            TransferDirection::Send,
        );
        reporter.report(reporter.custom(
            "preparing",
            None,
            Some(file_name.clone()),
            0,
            size,
            None,
            None,
        ));

        #[cfg(target_os = "android")]
        monitor_service(&self.app, self.manager.clone(), &self.slot, true);
        let code_for_ready = code.clone();
        let file_for_ready = file_name.clone();
        let reporter_ready = reporter.clone();
        let on_ready = move || {
            reporter_ready.report(reporter_ready.custom(
                "waiting",
                Some(code_for_ready.clone()),
                Some(file_for_ready.clone()),
                0,
                size,
                None,
                None,
            ));
        };

        let manager = self.manager.clone();
        let generation = self.slot.generation;
        let cancelled = self.slot.cancelled.clone();
        tauri::async_runtime::spawn(async move {
            #[cfg(target_os = "android")]
            let _cleanup = SelectionCleanup(self.app.clone(), self.paths);
            let reporter = reporter;
            let setup = hermod_core::session::device::sender_device_session(
                &self.config,
                &code,
                &options,
                &self.identity,
                &self.contacts,
                self.pair,
                on_ready,
            );
            let session = tokio::select! {
                biased;
                _ = self.slot.cancel_setup.notified() => {
                    reporter.finish_err(Some(file_name), true, String::new());
                    manager.release(generation);
                    return;
                }
                result = setup => result,
            };
            match session {
                Ok(mut session) => {
                    let mut reporter = reporter.connected(&session.conn);
                    if kind == Kind::Archive {
                        reporter.pack = Some(pack);
                    }
                    manager.set_abort(generation, session.conn.abort_handle());
                    let sent = reporter.bytes.clone();
                    let result = reporter
                        .track(
                            &file_name,
                            size,
                            serve_file(
                                &mut session.conn,
                                ServeOptions {
                                    kind,
                                    name: file_name.clone(),
                                    size,
                                    source,
                                    progress: Some(Box::new(move |n| {
                                        sent.fetch_max(n, Ordering::Relaxed);
                                    })),
                                },
                            ),
                        )
                        .await;
                    match result {
                        Ok(outcome) if outcome.verified => {
                            reporter.finish_ok(
                                &file_name,
                                outcome.size,
                                outcome.sha256,
                                None,
                                kind == Kind::Archive,
                            );
                        }
                        Ok(_) => {
                            reporter.finish_err(
                                Some(file_name.clone()),
                                false,
                                "receiver verification failed".into(),
                            );
                        }
                        Err(error) => {
                            reporter.finish_err(
                                Some(file_name.clone()),
                                cancelled.load(Ordering::Relaxed),
                                error.to_string(),
                            );
                        }
                    }
                }
                Err(error) => {
                    reporter.finish_err(
                        Some(file_name.clone()),
                        cancelled.load(Ordering::Relaxed),
                        error.to_string(),
                    );
                }
            }
            manager.release(generation);
        });
        Ok(())
    }
}

/// 接收任务上下文；由命令层组装后 spawn。
pub struct ReceiveTask {
    pub app: AppHandle,
    pub manager: Arc<TransferManager>,
    pub slot: TaskSlot,
    pub config: hermod_core::config::Config,
    pub options: SessionOptions,
    pub identity: Arc<hermod_core::identity::Identity>,
    pub contacts: hermod_core::contacts::Contacts,
    pub inbox: super::inbox::Inbox,
    /// pair=true 时传输码接收走显式配对（receiver_pairing_session）。
    pub pair: bool,
    /// 传输码接收。
    pub code: Option<String>,
    /// 设备 ID 接收（与 code 互斥）。
    pub device_id: Option<String>,
}

impl ReceiveTask {
    async fn connect(&self) -> Result<hermod_core::session::RxSession, String> {
        if let Some(code) = self.code.as_deref() {
            if self.pair {
                hermod_core::session::device::receiver_pairing_session(
                    &self.config,
                    code,
                    &self.options,
                    &self.identity,
                    &self.contacts,
                )
                .await
            } else {
                hermod_core::session::receiver_session_with(&self.config, code, &self.options).await
            }
        } else {
            let id = self.device_id.as_deref().ok_or("no receive target")?;
            let device = id.parse().map_err(|_| "invalid device id")?;
            let pairing = self
                .contacts
                .lookup(device)
                .map_err(|error| error.to_string())?;
            hermod_core::session::receiver_device_session(
                &self.config,
                &pairing,
                &self.options,
                &self.identity,
                &self.contacts,
            )
            .await
        }
        .map_err(|error| error.to_string())
    }

    pub fn start(self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        monitor_service(&self.app, self.manager.clone(), &self.slot, false);
        let reporter = Reporter::new(
            self.app.clone(),
            self.slot.state.clone(),
            TransferDirection::Receive,
        );
        reporter.report(reporter.custom("preparing", None, None, 0, None, None, None));

        let manager = self.manager.clone();
        let generation = self.slot.generation;
        let cancelled = self.slot.cancelled.clone();
        tauri::async_runtime::spawn(async move {
            let reporter = reporter;
            let options = self.options.clone();
            let session = tokio::select! {
                biased;
                _ = self.slot.cancel_setup.notified() => {
                    reporter.finish_err(None, true, String::new());
                    manager.release(generation);
                    return;
                }
                result = self.connect() => result,
            };
            match session {
                Ok(mut session) => {
                    let reporter = reporter.connected(&session.conn);
                    manager.set_abort(generation, session.conn.abort_handle());
                    let Some(offer) = session.offer.clone() else {
                        reporter.finish_err(
                            None,
                            cancelled.load(Ordering::Relaxed),
                            "sender did not announce a transfer offer".into(),
                        );
                        manager.release(generation);
                        return;
                    };
                    let received = reporter.bytes.clone();
                    let mut progress = move |n| {
                        received.fetch_max(n, Ordering::Relaxed);
                    };
                    let result = reporter
                        .track(
                            &offer.name,
                            offer.size,
                            receive(
                                &mut session.conn,
                                self.inbox.dir(),
                                ReceiveOptions {
                                    offer: Some(&offer),
                                    progress: Some(&mut progress),
                                    profile: options.profile,
                                    peer_multi_stream: session.peer_multi_stream,
                                },
                            ),
                        )
                        .await;
                    match result {
                        Ok(receipt) => {
                            let name = receipt
                                .path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(&offer.name)
                                .to_string();
                            match self.inbox.register(&receipt) {
                                Ok(entry) => {
                                    let _ = super::events::emit_inbox_changed(&self.app);
                                    reporter.finish_ok(
                                        &name,
                                        receipt.size,
                                        receipt.sha256,
                                        Some(entry.id),
                                        entry.archive,
                                    );
                                }
                                Err(error) => {
                                    reporter.finish_err(Some(name), false, error);
                                }
                            }
                        }
                        Err(error) => {
                            reporter.finish_err(
                                Some(offer.name.clone()),
                                cancelled.load(Ordering::Relaxed),
                                error.to_string(),
                            );
                        }
                    }
                }
                Err(error) => {
                    reporter.finish_err(None, cancelled.load(Ordering::Relaxed), error);
                }
            }
            manager.release(generation);
        });
        Ok(())
    }
}

/// 关闭确认：有进行中任务时先确认并取消，再退出。
/// 调用方在 `CloseRequested` 里先 `api.prevent_close()`，由本函数决定最终 destroy。
pub fn confirm_close(window: &tauri::Window) {
    let app = window.app_handle().clone();
    let state = app.state::<super::state::AppState>();
    let has_active = state.transfer.has_active();
    if !has_active {
        let _ = window.destroy();
        return;
    }
    // 语言跟随设置（跟随系统时用英文，避免误判）。
    let chinese = state
        .settings
        .lock()
        .ok()
        .and_then(|settings| settings.locale.clone())
        .map(|locale| locale == "zh-CN");
    let (title, body, yes, no) = match chinese {
        Some(true) => (
            "Hermod",
            "有传输任务正在进行，退出将取消任务并丢弃临时数据。确认退出？",
            "退出",
            "取消",
        ),
        _ => (
            "Hermod",
            "A transfer is in progress. Exiting will cancel it and discard temporary data. Exit anyway?",
            "Exit",
            "Cancel",
        ),
    };
    let window = window.clone();
    window
        .dialog()
        .message(body)
        .title(title)
        .kind(tauri_plugin_dialog::MessageDialogKind::Warning)
        .buttons(tauri_plugin_dialog::MessageDialogButtons::OkCancelCustom(
            yes.to_string(),
            no.to_string(),
        ))
        .show(move |confirmed| {
            if confirmed {
                {
                    let state = window.app_handle().state::<super::state::AppState>();
                    let _ = state.transfer.cancel_active();
                }
                let _ = window.destroy();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cancellation_wakes_setup_and_does_not_affect_next_transfer() {
        let manager = TransferManager::default();
        let slot = manager.acquire().unwrap();
        assert!(manager.cancel_active());
        tokio::select! {
            biased;
            _ = slot.cancel_setup.notified() => {}
            _ = std::future::ready(()) => panic!("setup would still be waiting"),
        }
        let aborted = Arc::new(AtomicBool::new(false));
        let signal = aborted.clone();
        manager.set_abort(
            slot.generation,
            AbortHandle::new(move || signal.store(true, Ordering::Relaxed)),
        );
        assert!(aborted.load(Ordering::Relaxed));
        manager.release(slot.generation);
        let next = manager.acquire().unwrap();
        assert!(!manager.cancel_if(Some(slot.generation)));
        manager.release(slot.generation);
        assert!(manager.has_active());
        assert!(!next.cancelled.load(Ordering::Relaxed));
    }
}
