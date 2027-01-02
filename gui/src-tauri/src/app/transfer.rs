//! 传输管理器：同一时刻只允许一个发送或接收任务；取消立即丢弃临时数据。
//!
//! 决策：
//! - 发送：传输码或单独指定已配对设备 → `orchestrate::serve_file`；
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
use hermod_core::{failure::Failure, session::DeviceWaitStatus};
use tokio::sync::Notify;

const SAMPLE_MS: u64 = 250;

/// 共享的最后状态快照（get_transfer_status 用）。
pub type StateSlot = Arc<Mutex<Option<TransferStatePayload>>>;

/// 单任务槽：acquire 成功后交给任务闭包保管。
pub struct TaskSlot {
    pub generation: u64,
    pub state: StateSlot,
    pub cancelled: Arc<AtomicBool>,
    interrupted: Arc<AtomicBool>,
    wait_marker: Option<std::path::PathBuf>,
    cancel_setup: Arc<Notify>,
}

#[derive(Default)]
pub struct TransferManager {
    inner: Mutex<Option<RunningTask>>,
    next_generation: AtomicU64,
    wait_marker: Option<std::path::PathBuf>,
    paused: Mutex<Option<TransferStatePayload>>,
}

struct RunningTask {
    generation: u64,
    abort: AbortHandle,
    cancelled: Arc<AtomicBool>,
    interrupted: Arc<AtomicBool>,
    state: StateSlot,
    #[cfg(any(target_os = "android", test))]
    notification: Option<tokio::sync::oneshot::Sender<bool>>,
}

impl TransferManager {
    // The marker is only a hint to the user. Never persist an offer, peer,
    // code or authorization, and never recreate a task from it.
    #[cfg(any(target_os = "android", test))]
    pub fn with_wait_marker(path: std::path::PathBuf) -> Self {
        let manager = Self {
            wait_marker: Some(path.clone()),
            ..Self::default()
        };
        let direction = match std::fs::read(&path).as_deref() {
            Ok(b"receive") => Some(TransferDirection::Receive),
            Ok(b"send") => Some(TransferDirection::Send),
            _ => None,
        };
        if let Some(direction) = direction {
            let mut state = manager.snapshot();
            state.phase = "failed".into();
            state.stage = Some("waiting");
            state.direction = Some(direction);
            state.error_code = Some("WAIT_INTERRUPTED");
            *manager.paused.lock().unwrap() = Some(state);
            let _ = std::fs::remove_file(path);
        }
        manager
    }

    /// 占用任务槽；已有任务时返回 None（单任务锁）。
    pub fn acquire(&self) -> Option<TaskSlot> {
        let mut inner = self.inner.lock().ok()?;
        if inner.is_some() {
            return None;
        }
        self.paused.lock().ok()?.take();
        let generation = self.next_generation.fetch_add(1, Ordering::Relaxed);
        let slot = TaskSlot {
            generation,
            state: Arc::new(Mutex::new(None)),
            cancelled: Arc::new(AtomicBool::new(false)),
            interrupted: Arc::new(AtomicBool::new(false)),
            wait_marker: self.wait_marker.clone(),
            cancel_setup: Arc::new(Notify::new()),
        };
        let wake = slot.cancel_setup.clone();
        *inner = Some(RunningTask {
            generation,
            // Keep a permit even if the user cancels before the session is polled.
            abort: AbortHandle::new(move || wake.notify_one()),
            cancelled: slot.cancelled.clone(),
            interrupted: slot.interrupted.clone(),
            state: slot.state.clone(),
            #[cfg(any(target_os = "android", test))]
            notification: None,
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

    /// The notification task may still be starting when a short transfer ends.
    #[cfg(any(target_os = "android", test))]
    fn watch_result(&self, generation: u64) -> Option<tokio::sync::oneshot::Receiver<bool>> {
        let mut inner = self.inner.lock().ok()?;
        let task = inner.as_mut().filter(|t| t.generation == generation)?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        task.notification = Some(tx);
        Some(rx)
    }

    #[cfg(any(target_os = "android", test))]
    fn notification_action(&self, generation: u64, verified: bool) -> &'static str {
        if verified && self.next_generation.load(Ordering::Relaxed) == generation.wrapping_add(1) {
            "complete"
        } else {
            "stop"
        }
    }

    /// 仅当 generation 仍是当前任务时释放；新任务不受影响。
    pub fn release(&self, generation: u64) {
        if let Ok(mut inner) = self.inner.lock()
            && inner
                .as_ref()
                .is_some_and(|task| task.generation == generation)
        {
            #[cfg(any(target_os = "android", test))]
            if let Some(task) = inner.as_mut()
                && let Some(tx) = task.notification.take()
            {
                let verified = !task.cancelled.load(Ordering::Relaxed)
                    && task.state.lock().is_ok_and(|s| {
                        s.as_ref()
                            .is_some_and(|p| p.phase == "completed" && p.receipt.is_some())
                    });
                let _ = tx.send(verified);
            }
            if let Some(path) = &self.wait_marker {
                let _ = std::fs::remove_file(path);
                if let Some(task) = inner.as_ref()
                    && let Ok(state) = task.state.lock()
                    && let Some(payload) = state.as_ref()
                    && matches!(
                        payload.error_code,
                        Some("WAIT_BACKGROUND_LIMIT" | "ANDROID_BACKGROUND_LIMIT")
                    )
                    && let Ok(mut paused) = self.paused.lock()
                {
                    *paused = Some(payload.clone());
                }
            }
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
        self.stop_if(expected, false)
    }
    fn stop_if(&self, expected: Option<u64>, interrupted: bool) -> bool {
        if let Ok(inner) = self.inner.lock()
            && let Some(task) = inner.as_ref()
            && expected.is_none_or(|id| task.generation == id)
        {
            if task.cancelled.load(Ordering::Acquire) {
                return false;
            }
            task.interrupted.store(interrupted, Ordering::Release);
            task.cancelled.store(true, Ordering::Release);
            if !interrupted && let Some(path) = &self.wait_marker {
                let _ = std::fs::remove_file(path);
            }
            task.abort.abort();
            return true;
        }
        false
    }

    /// 最近一次状态快照；无任务时为 idle。
    pub fn snapshot(&self) -> TransferStatePayload {
        let last = self
            .inner
            .lock()
            .ok()
            .and_then(|inner| match inner.as_ref() {
                Some(task) => task.state.lock().ok().and_then(|s| s.clone()),
                None => self.paused.lock().ok()?.take(),
            });
        last.unwrap_or(TransferStatePayload {
            error_code: None,
            stage: None,
            attempt: 0,
            peer_device_id: None,
            waiting_since_ms: None,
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
    let Some(mut finished) = manager.watch_result(id) else {
        return;
    };
    let state = slot.state.clone();
    tauri::async_runtime::spawn(async move {
        use hermod_android_plugin::{ServiceStatus, service};
        use serde_json::json;
        let start = json!({"action": "start", "id": id, "sending": sending});
        let started = service(&window, start).await;
        if let Err(e) = &started {
            hermod_core::log_warn!(error=%e,"background transfer service unavailable");
            let _ = tauri::Emitter::emit(&window, "background-unavailable", ());
        }
        let verified = loop {
            tokio::select! {
                biased;
                result = &mut finished => break result.unwrap_or(false),
                _ = tokio::time::sleep(std::time::Duration::from_millis(700)), if started.is_ok() => {}
            }
            let Some(p) = state.lock().ok().and_then(|p| p.clone()) else {
                continue;
            };
            let percent = p
                .total
                .filter(|&n| n > 0)
                .map_or(-1, |n| (p.bytes.saturating_mul(100) / n).min(99) as i64);
            let update = json!({
                "action": "update", "id": id, "bytes": p.bytes,
                "speed": p.speed.unwrap_or(0), "percent": percent, "stage": p.stage
            });
            match service(&window, update).await {
                Ok(ServiceStatus::Interrupted) => {
                    manager.stop_if(Some(id), true);
                    break false;
                }
                Ok(ServiceStatus::Cancelled) => {
                    manager.cancel_if(Some(id));
                    break false;
                }
                Ok(ServiceStatus::Running) | Err(_) => {}
            }
        };
        let action = manager.notification_action(id, verified);
        let end = json!({"action": action, "id": id, "sending": sending});
        if let Err(e) = service(&window, end).await {
            hermod_core::log_warn!(error=%e,"could not finalize transfer notification");
        }
    });
}

/// 进度/状态上报：节流 + 快照 + 事件。
#[derive(Clone)]
pub struct Reporter {
    network: Option<hermod_core::transport::NetworkStatsHandle>,
    app: AppHandle,
    direction: TransferDirection,
    slot: StateSlot,
    interrupted: Arc<AtomicBool>,
    wait_marker: Option<std::path::PathBuf>,
    bytes: Arc<AtomicU64>,
    meter: Arc<Mutex<super::metrics::Meter>>,
    pack: Option<hermod_core::archive::PackProgress>,
    started: Instant,
    peer: Option<String>,
    waiting_since: u64,
}

impl Reporter {
    fn new(app: AppHandle, task: &TaskSlot, direction: TransferDirection) -> Self {
        Self {
            network: None,
            app,
            direction,
            slot: task.state.clone(),
            interrupted: task.interrupted.clone(),
            wait_marker: task.wait_marker.clone(),
            bytes: Default::default(),
            meter: Default::default(),
            pack: None,
            started: Instant::now(),
            peer: None,
            waiting_since: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
        }
    }

    fn target(mut self, peer: Option<String>) -> Self {
        self.peer = peer;
        self
    }

    fn connecting(&self, name: Option<String>, size: Option<u64>) {
        let mut payload = self.custom("preparing", None, name, 0, size, None, None);
        payload.stage = Some("connecting");
        self.report(payload);
    }

    fn wait_status(&self, status: DeviceWaitStatus, name: Option<String>, size: Option<u64>) {
        let (stage, attempt) = match status {
            DeviceWaitStatus::Connecting => ("connecting", 0),
            DeviceWaitStatus::Waiting => ("waiting", 0),
            DeviceWaitStatus::Authenticating => ("authenticating", 0),
            DeviceWaitStatus::Reconnecting { attempt, .. } => ("reconnecting", attempt),
        };
        let mut payload = self.custom("waiting", None, name, 0, size, None, None);
        payload.stage = Some(stage);
        payload.attempt = attempt;
        self.report(payload)
    }

    fn connected(mut self, conn: &impl TransportConnection) -> Self {
        self.network = conn.network_stats();
        self.started = Instant::now();

        self
    }

    async fn track<T>(&self, name: &str, size: Option<u64>, future: impl Future<Output = T>) -> T {
        // Publish the direct handshake even if it fails before the first timer tick.
        self.report(self.custom(
            "transferring",
            None,
            Some(name.to_owned()),
            0,
            size,
            None,
            None,
        ));
        let mut timer = tokio::time::interval(std::time::Duration::from_millis(SAMPLE_MS));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        timer.tick().await;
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
            if payload.phase == "transferring" {
                payload.stage = Some(if net.peer_ip.is_none() && payload.bytes == 0 {
                    "direct"
                } else {
                    "transferring"
                });
            }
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
            update_status(
                &mut payload,
                slot.as_ref(),
                self.wait_marker.as_deref(),
                self.interrupted.load(Ordering::Acquire),
            );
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
            peer_device_id: self.peer.clone(),
            waiting_since_ms: (phase == "waiting" && self.peer.is_some())
                .then_some(self.waiting_since),
            error_code: None,
            stage: None,
            attempt: 0,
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

    fn finish_err(&self, file_name: Option<String>, cancelled: bool, _error: String) {
        self.fail(file_name, cancelled, Failure::FILE);
    }
    fn fail(&self, file_name: Option<String>, cancelled: bool, error: Failure) {
        let phase = if cancelled && !self.interrupted.load(Ordering::Acquire) {
            "cancelled"
        } else {
            "failed"
        };
        let mut payload = self.custom(
            phase,
            None,
            file_name,
            0,
            None,
            (!cancelled).then(|| error.message.into()),
            None,
        );
        if phase == "failed" {
            payload.error_code = Some(error.code);
            hermod_core::log_warn!(reason = error.code, "Transfer failed");
        }
        self.report(payload);
    }
}

fn waiting_for_peer(p: &TransferStatePayload) -> bool {
    p.peer_device_id.is_some()
        && (p.phase == "waiting" || p.phase == "preparing" && p.stage == Some("connecting"))
}

fn update_status(
    payload: &mut TransferStatePayload,
    previous: Option<&TransferStatePayload>,
    marker: Option<&std::path::Path>,
    interrupted: bool,
) {
    let was_waiting = previous.is_some_and(waiting_for_peer);
    let waiting = waiting_for_peer(payload);
    // Only touch the small direction marker when crossing a state boundary.
    if let Some(path) = marker
        && was_waiting != waiting
    {
        if waiting {
            let direction = if matches!(payload.direction, Some(TransferDirection::Receive)) {
                "receive"
            } else {
                "send"
            };
            if std::fs::write(path, direction).is_err() {
                hermod_core::log_warn!("Could not record interrupted wait marker");
            }
        } else {
            let _ = std::fs::remove_file(path);
        }
    }
    if let Some(last) = previous {
        payload.attempt = payload.attempt.max(last.attempt);
        if payload.phase == "failed" {
            payload.stage = last.stage;
            payload.ip_family = payload.ip_family.or(last.ip_family);
        }
    }
    if payload.phase == "failed" && interrupted {
        payload.error_code = Some(if was_waiting {
            "WAIT_BACKGROUND_LIMIT"
        } else {
            "ANDROID_BACKGROUND_LIMIT"
        });
        payload.error = Some("Android interrupted the background task.".into());
    }
}

// Keep only the original picker grants after a failure. Complete the cleanup
// before publishing the outcome so a quick retry never races the old task.
async fn finish_selection(_app: &AppHandle, _paths: &[std::path::PathBuf], _retry: bool) {
    #[cfg(windows)]
    if !_retry {
        crate::platform::windows::picker::forget(_paths);
    }
    #[cfg(target_os = "android")]
    if let Some(window) = _app.get_webview_window("main") {
        let paths = _paths.iter().map(|p| p.display().to_string()).collect();
        let result = if _retry {
            hermod_android_plugin::reset_selection(&window, paths).await
        } else {
            hermod_android_plugin::cleanup_selection(&window, paths).await
        };
        if let Err(err) = result {
            hermod_core::log_warn!(error = %err, "Send selection cleanup failed");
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
    pub peer: Option<hermod_core::contacts::Pairing>,
    pub pair: bool,
}

#[cfg(any(target_os = "android", test))]
impl TaskSlot {
    /// Keep ownership until the native worker has closed the provider and removed its temporary copy.
    async fn stage_single(
        &self,
        copy: impl Future<Output = Result<(), String>>,
        cancel: impl Future<Output = Result<(), String>>,
    ) -> Result<(), String> {
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        tokio::pin!(copy);
        let result = tokio::select! {
            biased;
            result = &mut copy => result,
            _ = self.cancel_setup.notified() => {
                if let Err(error) = cancel.await {
                    hermod_core::log_warn!(%error, "Could not interrupt document preparation");
                }
                let _ = copy.await;
                return Err(String::new());
            }
        };
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(String::new());
        }
        result
    }
}

impl SendTask {
    pub fn start(self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        if let [path] = self.paths.as_slice()
            && path.is_file()
        {
            let window = self
                .app
                .get_webview_window("main")
                .ok_or("missing Android webview")?;
            let name = path.file_name().and_then(|n| n.to_str()).map(str::to_owned);
            let reporter = Reporter::new(self.app.clone(), &self.slot, TransferDirection::Send);
            reporter.report(reporter.custom("preparing", None, name.clone(), 0, None, None, None));
            monitor_service(&self.app, self.manager.clone(), &self.slot, true);
            tauri::async_runtime::spawn(async move {
                let id = self.slot.generation;
                let manager = self.manager.clone();
                let paths = self.paths.clone();
                let cancelled = self.slot.cancelled.clone();
                let staged = self
                    .slot
                    .stage_single(
                        hermod_android_plugin::ensure_single_file(&window, &paths[0], id),
                        hermod_android_plugin::cancel_single_file(&window, id),
                    )
                    .await;
                // Read the exact file size only after the completed copy replaces its placeholder.
                if let Err(error) = staged.and_then(|_| self.start_prepared()) {
                    let cancelled = cancelled.load(Ordering::Relaxed);
                    finish_selection(&reporter.app, &paths, !cancelled).await;
                    reporter.finish_err(name, cancelled, error);
                    manager.release(id);
                }
            });
            return Ok(());
        }
        self.start_prepared()
    }

    /// 校验文件、生成传输码并启动任务。
    fn start_prepared(self) -> Result<(), String> {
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
            #[cfg(windows)]
            let target = path.canonicalize().map_err(|e| e.to_string())?;
            #[cfg(not(windows))]
            let target = path.clone();
            let meta = target.symlink_metadata().map_err(|e| e.to_string())?;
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
                PayloadSource::File(target),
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
        let kind = offer.kind;
        let size = offer.size;
        let file_name = offer.name.clone();
        let mut options = self.options.clone();
        options.multi_stream_capable = kind == Kind::File;
        options.offer = Some(offer);

        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        let (_channel, code) = hermod_core::crypto::wordlist::generate_transfer_code(&mut rng, 3);

        let reporter = Reporter::new(self.app.clone(), &self.slot, TransferDirection::Send).target(
            self.peer
                .as_ref()
                .map(|p| p.contact().device_id.to_string()),
        );
        reporter.connecting(Some(file_name.clone()), size);

        #[cfg(target_os = "android")]
        if kind != Kind::File {
            monitor_service(&self.app, self.manager.clone(), &self.slot, true);
        }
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
            let mut reporter = reporter;
            let setup = async {
                if (self.pair || self.peer.is_some()) && self.identity.platform_id().is_none() {
                    return Err(Failure::ID);
                }
                let result = if let Some(peer) = &self.peer {
                    hermod_core::session::sender_targeted_session(
                        &self.config,
                        peer,
                        &options,
                        &self.identity,
                        &self.contacts,
                        |status| reporter.wait_status(status, Some(file_name.clone()), size),
                    )
                    .await
                } else {
                    hermod_core::session::device::sender_device_session(
                        &self.config,
                        &code,
                        &options,
                        &self.identity,
                        &self.contacts,
                        self.pair,
                        on_ready,
                    )
                    .await
                };
                result.map_err(|e| Failure::session(&e))
            };
            let session = tokio::select! {
                biased;
                _=self.slot.cancel_setup.notified()=>Err(Failure::CANCELLED),
                result=setup=>result,
            };
            let result = match session {
                Ok(mut session) => {
                    reporter = reporter.connected(&session.conn);
                    if kind == Kind::Archive {
                        reporter.pack = Some(pack);
                    }
                    manager.set_abort(generation, session.conn.abort_handle());
                    let sent = reporter.bytes.clone();
                    reporter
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
                        .await
                        .map_err(|error| Failure::transfer(&error))
                        .and_then(|outcome| {
                            outcome.verified.then_some(outcome).ok_or(Failure::DIGEST)
                        })
                }
                Err(error) => Err(error),
            };
            let cancelled = cancelled.load(Ordering::Relaxed);
            finish_selection(&self.app, &self.paths, result.is_err() && !cancelled).await;
            match result {
                Ok(outcome) => reporter.finish_ok(
                    &file_name,
                    outcome.size,
                    outcome.sha256,
                    None,
                    kind == Kind::Archive,
                ),
                Err(error) => reporter.fail(Some(file_name), cancelled, error),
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
    async fn connect(
        &self,
        reporter: &Reporter,
    ) -> Result<hermod_core::session::RxSession, Failure> {
        if (self.pair || self.device_id.is_some()) && self.identity.platform_id().is_none() {
            return Err(Failure::ID);
        }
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
            let id = self.device_id.as_deref().ok_or(Failure::PAIR)?;
            let device = id.parse().map_err(|_| Failure::PAIR)?;
            let pairing = self.contacts.lookup(device).map_err(|_| Failure::PAIR)?;
            hermod_core::session::receiver_device_session_with_status(
                &self.config,
                &pairing,
                &self.options,
                &self.identity,
                &self.contacts,
                |status| reporter.wait_status(status, None, None),
            )
            .await
        }
        .map_err(|error| Failure::session(&error))
    }

    pub fn start(self) -> Result<(), String> {
        #[cfg(target_os = "android")]
        monitor_service(&self.app, self.manager.clone(), &self.slot, false);
        let reporter = Reporter::new(self.app.clone(), &self.slot, TransferDirection::Receive)
            .target(self.device_id.clone());
        reporter.connecting(None, None);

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
                result = self.connect(&reporter) => result,
            };
            match session {
                Ok(mut session) => {
                    let reporter = reporter.connected(&session.conn);
                    manager.set_abort(generation, session.conn.abort_handle());
                    let Some(offer) = session.offer.clone() else {
                        reporter.fail(None, cancelled.load(Ordering::Relaxed), Failure::VERSION);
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
                            reporter.fail(
                                Some(offer.name.clone()),
                                cancelled.load(Ordering::Relaxed),
                                Failure::transfer(&error),
                            );
                        }
                    }
                }
                Err(error) => {
                    reporter.fail(None, cancelled.load(Ordering::Relaxed), error);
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

    #[test]
    fn interrupted_wait_restarts_with_only_a_direction_and_never_an_active_task() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wait");
        let mut waiting = TransferManager::default().snapshot();
        waiting.direction = Some(TransferDirection::Receive);
        waiting.peer_device_id = Some("private peer".into());
        waiting.phase = "waiting".into();
        waiting.stage = Some("waiting");
        update_status(&mut waiting, None, Some(&path), false);
        assert_eq!(std::fs::read(&path).unwrap(), b"receive");
        let manager = TransferManager::with_wait_marker(path.clone());
        assert!(!manager.has_active());
        let paused = manager.snapshot();
        assert_eq!(paused.error_code, Some("WAIT_INTERRUPTED"));
        assert!(matches!(paused.direction, Some(TransferDirection::Receive)));
        assert!(paused.code.is_none() && paused.peer_device_id.is_none());
        assert!(!path.exists());
        assert_eq!(manager.snapshot().phase, "idle");
    }

    #[test]
    fn timeout_and_manual_cancel_stay_distinct_and_failures_keep_last_stage() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("wait");
        let manager = TransferManager::with_wait_marker(path.clone());
        let mut waiting = manager.snapshot();
        let slot = manager.acquire().unwrap();
        waiting.direction = Some(TransferDirection::Send);
        waiting.peer_device_id = Some("peer".into());
        waiting.phase = "waiting".into();
        waiting.stage = Some("reconnecting");
        waiting.attempt = 3;
        update_status(&mut waiting, None, Some(&path), false);
        assert!(manager.stop_if(Some(slot.generation), true));
        assert!(!manager.cancel_active());
        let mut failed = manager.snapshot();
        failed.phase = "failed".into();
        update_status(
            &mut failed,
            Some(&waiting),
            Some(&path),
            slot.interrupted.load(Ordering::Acquire),
        );
        assert!(!path.exists());
        assert_eq!(failed.error_code, Some("WAIT_BACKGROUND_LIMIT"));
        assert_eq!(failed.stage, Some("reconnecting"));
        assert_eq!(failed.attempt, 3);
        *slot.state.lock().unwrap() = Some(failed);
        manager.release(slot.generation);
        assert_eq!(manager.snapshot().error_code, Some("WAIT_BACKGROUND_LIMIT"));
        let next = manager.acquire().unwrap();
        assert!(manager.cancel_active());
        assert!(!manager.stop_if(Some(next.generation), true));
        assert!(!next.interrupted.load(Ordering::Acquire));
        let mut direct = manager.snapshot();
        direct.phase = "transferring".into();
        direct.stage = Some("direct");
        update_status(&mut direct, Some(&waiting), Some(&path), false);
        let mut error = manager.snapshot();
        error.phase = "failed".into();
        error.error_code = Some("DIRECT_TIMEOUT");
        update_status(&mut error, Some(&direct), Some(&path), false);
        assert_eq!(
            (error.stage, error.attempt, error.error_code),
            (Some("direct"), 3, Some("DIRECT_TIMEOUT"))
        );
    }

    #[tokio::test]
    async fn cancelling_single_file_preparation_waits_for_native_cleanup() {
        let manager = TransferManager::default();
        let slot = manager.acquire().unwrap();
        let closed = Notify::new();
        let interrupted = AtomicBool::new(false);
        let stage = slot.stage_single(
            async {
                closed.notified().await;
                Ok(())
            },
            async {
                interrupted.store(true, Ordering::Relaxed);
                Ok(())
            },
        );
        tokio::pin!(stage);
        for cancelled in [false, true] {
            if cancelled {
                assert!(manager.cancel_active());
            }
            tokio::select! {
                biased;
                _ = &mut stage => panic!("the copy still owns the staging path"),
                _ = std::future::ready(()) => {}
            }
            assert_eq!(interrupted.load(Ordering::Relaxed), cancelled);
            assert!(manager.acquire().is_none());
        }
        closed.notify_one();
        assert!(stage.await.is_err());
        manager.release(slot.generation);
        assert!(manager.acquire().is_some());
    }

    #[tokio::test]
    async fn simultaneous_copy_success_and_cancel_never_start_sending() {
        let manager = TransferManager::default();
        let slot = manager.acquire().unwrap();
        let copy = async {
            assert!(manager.cancel_active());
            Ok(())
        };
        assert!(slot.stage_single(copy, async { Ok(()) }).await.is_err());
    }

    #[test]
    fn only_current_verified_transfers_can_notify_even_before_the_first_tick() {
        let manager = TransferManager::default();
        for (phase, receipt, cancel, expected) in [
            ("completed", true, false, "complete"),
            ("completed", true, true, "stop"),
            ("completed", false, false, "stop"),
            ("failed", false, false, "stop"),
            ("cancelled", false, false, "stop"),
        ] {
            let slot = manager.acquire().unwrap();
            let id = slot.generation;
            let mut result = manager.watch_result(id).unwrap();
            let mut state = manager.snapshot();
            state.phase = phase.into();
            state.receipt = receipt.then(|| ReceiptPayload {
                archive: false,
                inbox_id: Some("inbox".into()),
                file_name: "private".into(),
                size: 1,
                sha256: String::new(),
            });
            *slot.state.lock().unwrap() = Some(state);
            if cancel {
                assert!(manager.cancel_active());
            }
            manager.release(id);
            let verified = result.try_recv().unwrap();
            assert_eq!(manager.notification_action(id, verified), expected);
            let next = manager.acquire().unwrap();
            assert_eq!(manager.notification_action(id, verified), "stop");
            assert!(manager.watch_result(id).is_none());
            manager.release(next.generation);
        }
    }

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
