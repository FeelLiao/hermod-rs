//! 进度条与空闲超时（indicatif）。

use indicatif::{ProgressBar, ProgressStyle};
use std::future::Future;
use std::time::Duration;
use tokio::sync::mpsc;

/// The QUIC handshake completes lazily. Resolve the actual family when the
/// first payload bytes arrive, not when the user selects an address policy.
pub fn path_reporter(
    net: Option<hermod_core::transport::NetworkStatsHandle>,
) -> impl FnMut() + Send {
    let mut pending = net;
    move || {
        if let Some(family) = pending.as_ref().and_then(|n| n.snapshot().ip_family) {
            crate::verbosity::status(format!("Connected over {family}"));
            pending = None;
        }
    }
}

/// 已知总字节数的进度条；非 tty 或 quiet 时隐藏。
pub fn bar(total: u64, quiet: bool) -> ProgressBar {
    if quiet || !crate::tty::stderr_is_tty() {
        return ProgressBar::hidden();
    }
    let pb = ProgressBar::new(total);
    let style =
        ProgressStyle::with_template("{bar:40} {bytes}/{total_bytes} {bytes_per_sec} ({eta})")
            .map(|s| s.progress_chars("=>-"))
            .unwrap_or_else(|_| ProgressStyle::default_bar());
    pb.set_style(style);
    pb
}

/// 发送端 QUIC 用的进度条：位置是本地写入字节，速度由网络统计消息覆盖。
pub fn bar_net(total: u64, quiet: bool) -> ProgressBar {
    if quiet || !crate::tty::stderr_is_tty() {
        return ProgressBar::hidden();
    }
    let pb = ProgressBar::new(total);
    let style = ProgressStyle::with_template("{bar:40} {bytes}/{total_bytes} {msg}")
        .map(|s| s.progress_chars("=>-"))
        .unwrap_or_else(|_| ProgressStyle::default_bar());
    pb.set_style(style);
    pb.set_message("0 B/s (--)");
    pb
}

/// 把字节/秒格式化成 `7.2 MiB/s` 这样的字符串。
pub fn format_rate(bytes_per_sec: f64) -> String {
    const K: f64 = 1024.0;
    if !bytes_per_sec.is_finite() || bytes_per_sec < 1.0 {
        "0 B/s".to_string()
    } else if bytes_per_sec < K {
        format!("{bytes_per_sec:.0} B/s")
    } else if bytes_per_sec < K * K {
        format!("{:.1} KiB/s", bytes_per_sec / K)
    } else if bytes_per_sec < K * K * K {
        format!("{:.1} MiB/s", bytes_per_sec / (K * K))
    } else {
        format!("{:.2} GiB/s", bytes_per_sec / (K * K * K))
    }
}

/// 把剩余秒数格式化成 `(5m)` 风格。
pub fn format_eta(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "--".to_string();
    }
    if seconds < 60.0 {
        format!("{}s", seconds.ceil() as u64)
    } else if seconds < 3600.0 {
        format!("{}m", (seconds / 60.0).ceil() as u64)
    } else {
        format!("{}h", (seconds / 3600.0).ceil() as u64)
    }
}

/// 流式归档没有预告长度，压缩后的累计字节与速率，发送端另附文件读取统计。
pub fn spinner(quiet: bool) -> ProgressBar {
    if quiet || !crate::tty::stderr_is_tty() {
        return ProgressBar::hidden();
    }
    let pb = ProgressBar::new_spinner();
    pb.set_style(
        ProgressStyle::with_template("{spinner} {bytes} ({bytes_per_sec}) {msg}")
            .unwrap_or_else(|_| ProgressStyle::default_spinner()),
    );
    pb.enable_steady_tick(Duration::from_millis(120));
    pb
}

/// 在 `fut` 运行期间做**空闲超时**：每次 `ticks` 收到一个信号就重置计时；
/// 超过 `idle` 没有任何进展则返回 `Err("payload idle timeout")`。
pub async fn with_idle_timeout<F, T>(
    fut: F,
    mut ticks: mpsc::Receiver<()>,
    idle: Duration,
) -> Result<T, &'static str>
where
    F: Future<Output = T>,
{
    let mut fut = Box::pin(fut);
    let mut sleep = Box::pin(tokio::time::sleep(idle));
    let mut ticks_open = true;
    loop {
        tokio::select! {
            r = &mut fut => return Ok(r),
            tick = ticks.recv(), if ticks_open => {
                // 通道关闭后禁用此分支，避免持续就绪导致忙循环。
                if tick.is_some() {
                    sleep.as_mut().reset(tokio::time::Instant::now() + idle);
                } else {
                    ticks_open = false;
                }
            }
            _ = &mut sleep => return Err("payload idle timeout"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn continuing_progress_resets_idle_deadline() {
        let (sender, receiver) = mpsc::channel(1);
        let payload = async move {
            for _ in 0..5 {
                tokio::time::sleep(Duration::from_millis(40)).await;
                sender.send(()).await.unwrap();
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
            42
        };
        let result = with_idle_timeout(payload, receiver, Duration::from_millis(200)).await;
        assert_eq!(result, Ok(42));
    }

    #[tokio::test]
    async fn no_progress_expires_even_with_open_channel() {
        let (_sender, receiver) = mpsc::channel(1);
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            with_idle_timeout(
                std::future::pending::<()>(),
                receiver,
                Duration::from_millis(30),
            ),
        )
        .await
        .unwrap();
        assert_eq!(result, Err("payload idle timeout"));
    }

    #[tokio::test]
    async fn closed_channel_allows_payload_and_idle_timer_to_finish() {
        let (sender, receiver) = mpsc::channel(1);
        drop(sender);
        let payload = async {
            tokio::time::sleep(Duration::from_millis(20)).await;
            42
        };
        assert_eq!(
            with_idle_timeout(payload, receiver, Duration::from_secs(2)).await,
            Ok(42)
        );
        let (sender, receiver) = mpsc::channel(1);
        drop(sender);
        let result = tokio::time::timeout(
            Duration::from_secs(2),
            with_idle_timeout(
                std::future::pending::<()>(),
                receiver,
                Duration::from_millis(30),
            ),
        )
        .await
        .unwrap();
        assert_eq!(result, Err("payload idle timeout"));
    }

    #[test]
    fn formats_rate_in_binary_units() {
        assert_eq!(format_rate(0.0), "0 B/s");
        assert_eq!(format_rate(512.0), "512 B/s");
        assert_eq!(format_rate(1536.0), "1.5 KiB/s");
        assert_eq!(format_rate(7.2 * 1024.0 * 1024.0), "7.2 MiB/s");
        assert_eq!(format_rate(2.0 * 1024.0 * 1024.0 * 1024.0), "2.00 GiB/s");
    }

    #[test]
    fn formats_eta() {
        assert_eq!(format_eta(0.0), "--");
        assert_eq!(format_eta(9.2), "10s");
        assert_eq!(format_eta(5.0 * 60.0), "5m");
        assert_eq!(format_eta(2.0 * 3600.0), "2h");
    }
}
