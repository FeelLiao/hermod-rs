//! 日志：tracing subscriber 写入最多 500 条内存环形缓冲。
//! 不自动上传、不写日志文件；提供读取/清空命令和变更事件。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

use super::events;

pub const CAPACITY: usize = 500;

/// 线程安全的环形缓冲。
#[derive(Debug, Default)]
pub struct RingBuffer {
    entries: Mutex<VecDeque<String>>,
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

struct MessageVisitor(String);

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" && self.0.is_empty() {
            self.0 = format!("{value:?}");
        } else if self.0.is_empty() {
            self.0 = format!("{field}={value:?}");
        } else {
            self.0.push_str(&format!(" {field}={value:?}"));
        }
    }
}

/// 把事件格式化为一行并入环形缓冲，随后发出 logs-changed。
struct RingLayer {
    ring: Arc<RingBuffer>,
}

impl<S: Subscriber> Layer<S> for RingLayer {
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
    let subscriber = tracing_subscriber::registry().with(RingLayer { ring: ring.clone() });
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
