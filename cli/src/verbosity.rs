//! 日志级别与输出（`--verbose` / `--quiet`），带 tty 感知的颜色。

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// 日志级别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Level {
    None = 0,
    Error = 1,
    Warning = 2,
    Info = 3,
    Debug = 4,
}

static LEVEL: AtomicU8 = AtomicU8::new(0);
static QUIET: AtomicBool = AtomicBool::new(false);

/// 由 `main` 在启动时设置一次。
pub fn set(level: Level, quiet: bool) {
    LEVEL.store(level as u8, Ordering::Relaxed);
    QUIET.store(quiet, Ordering::Relaxed);
}

/// `--quiet` 是否开启（状态输出被抑制，错误仍显示）。
pub fn is_quiet() -> bool {
    QUIET.load(Ordering::Relaxed)
}

fn enabled(level: Level) -> bool {
    LEVEL.load(Ordering::Relaxed) >= level as u8
}

/// 仅当 stderr 是终端时上色。
fn paint(s: &str, color: console::Color) -> String {
    if crate::tty::stderr_is_tty() {
        console::style(s).fg(color).to_string()
    } else {
        s.to_string()
    }
}

/// 调试信息。
pub fn debug(msg: impl AsRef<str>) {
    if enabled(Level::Debug) {
        eprintln!("{}", msg.as_ref());
    }
}

/// 普通信息（`--quiet` 时抑制）。
pub fn info(msg: impl AsRef<str>) {
    if enabled(Level::Info) && !is_quiet() {
        eprintln!("{}", msg.as_ref());
    }
}

/// 状态输出：受 `--quiet` 抑制，但与 `--verbose` **无关**（对应 Go 的 `printStatus`）。
///
/// 例：`Establishing P2P connection...`、`Saved to ...`、`Transfer complete.`
pub fn status(msg: impl AsRef<str>) {
    if !is_quiet() {
        eprintln!("{}", msg.as_ref());
    }
}

/// 错误（**永不被抑制**）。
///
/// 失败必须同时进入日志系统：GUI 与日志收集器只读 tracing，不再解析 stderr
/// 文本。开启 `--verbose error` 及以上时由 tracing 打印结构化行，否则退化为
/// 纯文本行——两种情况都恰好输出一次，不会重复。
pub fn error(msg: impl AsRef<str>) {
    let msg = msg.as_ref();
    if enabled(Level::Error) {
        tracing::error!(error = msg, "command failed");
    } else {
        eprintln!("{}", paint(&format!("error: {msg}"), console::Color::Red));
    }
}
