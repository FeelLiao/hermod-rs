//! 日志：tracing subscriber 写入最多 500 条内存环形缓冲。
//! 不自动上传、不写日志文件；提供读取/清空命令和变更事件。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use tracing::field::{Field, Visit};
use tracing::subscriber::Interest;
use tracing::{Event, Level, Metadata, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

use super::events;

pub const CAPACITY: usize = 500;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[repr(u8)]
pub enum LogLevel {
    Off,
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl From<Level> for LogLevel {
    fn from(level: Level) -> Self {
        match level {
            Level::ERROR => Self::Error,
            Level::WARN => Self::Warn,
            Level::INFO => Self::Info,
            Level::DEBUG => Self::Debug,
            Level::TRACE => Self::Trace,
        }
    }
}

/// 线程安全的环形缓冲。
#[derive(Debug)]
pub struct RingBuffer {
    entries: Mutex<VecDeque<String>>,
    level: AtomicU8,
}

impl Default for RingBuffer {
    fn default() -> Self {
        Self {
            entries: Mutex::default(),
            level: AtomicU8::new(LogLevel::default() as u8),
        }
    }
}

impl RingBuffer {
    fn push(&self, line: String) {
        if let Ok(mut entries) = self.entries.lock() {
            if entries.len() >= CAPACITY {
                entries.pop_front();
            }
            entries.push_back(line);
        }
    }

    pub fn snapshot(&self) -> Vec<String> {
        self.entries
            .lock()
            .map(|entries| entries.iter().cloned().collect())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        if let Ok(mut entries) = self.entries.lock() {
            entries.clear();
        }
    }
}

static RING: OnceLock<Arc<RingBuffer>> = OnceLock::new();
static GLOBAL_SEQ: AtomicU64 = AtomicU64::new(0);

/// 进程级共享缓冲（窗口重启/多调用一致）。
pub fn shared() -> Arc<RingBuffer> {
    RING.get_or_init(|| Arc::new(RingBuffer::default())).clone()
}

/// 只影响之后采集的事件；保留已有日志直到用户主动清空。
pub fn set_level(level: LogLevel) {
    shared().level.store(level as u8, Ordering::Relaxed);
}

struct MessageVisitor(String);

// Filter before storing, so the live view, snapshots and clipboard all get
// identical safe data. Keep message text static at call sites. Only include
// known measurements and protocol labels, never arbitrary errors or paths.
impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let text = format!("{value:?}");
            // Static event descriptions are plain English. Omit accidental
            // interpolation of paths, endpoints or numeric channel codes.
            if text
                .chars()
                .all(|c| c.is_ascii_alphabetic() || " ,;()-".contains(c))
            {
                self.0.push_str(&text);
            } else {
                self.0.push_str("[redacted]");
            }
            return;
        }
        if matches!(field.name(), "role" | "mode" | "transport" | "congestion") {
            let text = format!("{value:?}");
            let label = text.trim_matches('"');
            if matches!(
                label,
                "tx" | "rx"
                    | "Sender"
                    | "Receiver"
                    | "single"
                    | "multi"
                    | "archive"
                    | "stream"
                    | "quic"
                    | "bbr"
                    | "cubic"
                    | "newreno"
                    | "auto"
            ) {
                self.0.push_str(&format!(" {field}={label}"));
            }
        }
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        if matches!(
            field.name(),
            "size"
                | "expected"
                | "streams"
                | "bytes"
                | "wire_bytes"
                | "lost_packets"
                | "lost_bytes"
                | "cwnd"
                | "rtt_ms"
                | "initial_mtu"
                | "capacity"
                | "attempt"
                | "connection_window"
        ) {
            self.0.push_str(&format!(" {field}={value}"));
        }
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        if matches!(field.name(), "secs" | "mbps") {
            self.0.push_str(&format!(" {field}={value:.3}"));
        }
    }
}

/// 把事件格式化为一行并入环形缓冲，随后发出 logs-changed。
struct RingLayer {
    ring: Arc<RingBuffer>,
}

fn hermod_event(metadata: &Metadata<'_>) -> bool {
    metadata.is_event()
        && matches!(
            metadata.target().split("::").next(),
            Some("hermod_core" | "hermod_gui_lib" | "hermod_gui")
        )
}

impl<S: Subscriber> Layer<S> for RingLayer {
    fn register_callsite(&self, metadata: &'static Metadata<'static>) -> Interest {
        // 只接收 Hermod 事件，避免日志刷新触发 Tauri IPC 日志再引发刷新。
        if hermod_event(metadata) {
            // 不能缓存当前级别，否则切换到 Debug 后已访问的调用点仍会被跳过。
            Interest::sometimes()
        } else {
            Interest::never()
        }
    }

    fn enabled(&self, metadata: &Metadata<'_>, _ctx: Context<'_, S>) -> bool {
        hermod_event(metadata)
            && self.ring.level.load(Ordering::Relaxed) >= LogLevel::from(*metadata.level()) as u8
    }

    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut visitor = MessageVisitor(String::new());
        event.record(&mut visitor);
        let level = match *event.metadata().level() {
            Level::ERROR => "ERROR",
            Level::WARN => "WARN",
            Level::INFO => "INFO",
            Level::DEBUG => "DEBUG",
            Level::TRACE => "TRACE",
        };
        let timestamp = {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default();
            let secs = now.as_secs();
            format!(
                "{:02}:{:02}:{:02}",
                (secs / 3600) % 24,
                (secs / 60) % 60,
                secs % 60
            )
        };
        let seq = GLOBAL_SEQ.fetch_add(1, Ordering::Relaxed);
        let line = format!("{timestamp} [{seq:04}] {level} {}", visitor.0);
        self.ring.push(line);
        if let Some(app) = events::app_handle() {
            let _ = events::emit_logs_changed(&app);
        }
    }
}

/// 安装订阅进程级日志；重复安装直接返回（tauri lib 单实例下只会调用一次）。
pub fn install_subscriber(app: &tauri::AppHandle) {
    events::store_app_handle(app);
    let ring = shared();
    let subscriber = tracing_subscriber::registry().with(RingLayer { ring });
    // 不覆盖进程内已存在的 subscriber（例如测试环境）；丢弃新构建。
    let _ = tracing::subscriber::set_global_default(subscriber);
    hermod_core::log_info!(
        capacity = CAPACITY,
        "log subscriber installed (in-memory ring)"
    );
}

/// 读取快照（按时间顺序，最多 500 条）。
pub fn snapshot() -> Vec<String> {
    shared().snapshot()
}

/// 清空并发出变更事件。
pub fn clear(app: &tauri::AppHandle) {
    shared().clear();
    let _ = events::emit_logs_changed(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_settings_are_lowercase_and_default_to_info() {
        assert_eq!(LogLevel::default(), LogLevel::Info);
        for name in ["off", "error", "warn", "info", "debug", "trace"] {
            let level: LogLevel = serde_json::from_value(serde_json::json!(name)).unwrap();
            assert_eq!(serde_json::to_value(level).unwrap(), name);
        }
        assert!(serde_json::from_str::<LogLevel>(r#""unknown""#).is_err());
    }

    #[test]
    fn filters_live_callsites_without_recording_ipc() {
        let ring = Arc::new(RingBuffer::default());
        let subscriber = tracing_subscriber::registry().with(RingLayer { ring: ring.clone() });
        tracing::subscriber::with_default(subscriber, || {
            for (level, count) in [
                (LogLevel::Off, 0),
                (LogLevel::Error, 1),
                (LogLevel::Warn, 2),
                (LogLevel::Info, 3),
                (LogLevel::Debug, 4),
                (LogLevel::Trace, 5),
                (LogLevel::Off, 0),
            ] {
                ring.level.store(level as u8, Ordering::Relaxed);
                let before = ring.snapshot().len();
                hermod_core::log_error!("error");
                hermod_core::log_warn!("warning");
                hermod_core::log_info!("info");
                tracing::debug!(target: "hermod_core::session", "debug");
                tracing::trace!("trace");
                tracing::error!(target: "tauri::ipc", "ignored");
                assert_eq!(ring.snapshot().len(), before + count);
            }
        });
    }

    #[test]
    fn log_snapshot_keeps_metrics_but_omits_identifiers_and_error_payloads() {
        let ring = Arc::new(RingBuffer::default());
        let subscriber = tracing_subscriber::registry().with(RingLayer { ring: ring.clone() });
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(target: "hermod_core::transport", peer = "[2001:db8::1]:4376",
                candidates = ?["192.0.2.1"], path = r"C:\Private\a.txt", channel_id = 12345u64,
                device_id = "secret", code = "12345-cat-dog-owl", error = %"/home/demo/project",
                rtt_ms = 6u64, "QUIC handshake complete");
            tracing::warn!(target: "hermod_core", "Failure at {}", "/home/demo");
        });
        let entries = ring.snapshot();
        assert!(entries[0].ends_with("INFO QUIC handshake complete rtt_ms=6"));
        assert!(entries[1].ends_with("WARN [redacted]"));
    }

    #[test]
    fn ring_evicts_oldest_beyond_capacity() {
        let ring = RingBuffer::default();
        for i in 0..(CAPACITY + 10) {
            ring.push(format!("line-{i}"));
        }
        let snapshot = ring.snapshot();
        assert_eq!(snapshot.len(), CAPACITY);
        assert_eq!(snapshot.first().map(String::as_str), Some("line-10"));
        assert_eq!(snapshot.last().map(String::as_str), Some("line-509"));
        ring.clear();
        assert!(ring.snapshot().is_empty());
    }
}
