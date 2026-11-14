//! GUI 可稳定匹配的错误类别。
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuiErrorCode {
    InvalidInput,
    Busy,
    NotFound,
    PermissionDenied,
    UntrustedServer,
    Network,
    Transfer,
    Storage,
    Internal,
}

#[derive(Debug, Clone, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct GuiError {
    pub code: GuiErrorCode,
    pub message: String,
    pub retryable: bool,
}

impl From<GuiError> for String {
    fn from(error: GuiError) -> Self {
        error.message
    }
}

impl GuiError {
    pub fn from_message(message: String) -> Self {
        let lower = message.to_ascii_lowercase();
        let (code, retryable) = if lower.contains("already") || lower.contains("in progress") {
            (GuiErrorCode::Busy, true)
        } else if lower.contains("untrusted") || lower.contains("fingerprint") {
            (GuiErrorCode::UntrustedServer, true)
        } else if lower.contains("permission") || lower.contains("denied") {
            (GuiErrorCode::PermissionDenied, true)
        } else if lower.contains("invalid") || lower.contains("choose") || lower.contains("must") {
            (GuiErrorCode::InvalidInput, false)
        } else if lower.contains("server")
            || lower.contains("network")
            || lower.contains("timed out")
        {
            (GuiErrorCode::Network, true)
        } else if lower.contains("file") || lower.contains("directory") || lower.contains("export")
        {
            (GuiErrorCode::Storage, true)
        } else {
            (GuiErrorCode::Transfer, true)
        };
        Self {
            code,
            message,
            retryable,
        }
    }
}

pub(crate) trait GuiResultExt<T> {
    fn gui(self) -> Result<T, GuiError>;
}

impl<T> GuiResultExt<T> for Result<T, String> {
    fn gui(self) -> Result<T, GuiError> {
        self.map_err(|message| {
            let error = GuiError::from_message(message);
            // 诊断日志必须带着失败原因：GUI 只读内存日志，缺少 message 时
            // 界面能看到错误、日志里却只有类别，无法定位。这里写入的是
            // 校验/传输失败原因，不含私钥、配对秘密或完整传输码。
            tracing::error!(
                code = ?error.code,
                retryable = error.retryable,
                error = %error.message,
                "GUI operation failed"
            );
            error
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct Capture(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Capture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// GUI 只能读内存日志：失败必须带出原因，而不是仅有一句“操作失败”。
    /// 同时确认错误类别映射没有因为日志改动而变化。
    #[test]
    fn gui_failures_are_logged_with_their_message() {
        let capture = Capture::default();
        let output = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .with_writer(move || output.clone())
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let failed: Result<(), String> = Err("server wss://example:4376 untrusted".into());
            let error = failed.gui().unwrap_err();
            assert_eq!(error.code, GuiErrorCode::UntrustedServer);
        });
        let text = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        assert!(text.contains("ERROR"), "{text}");
        assert!(text.contains("GUI operation failed"), "{text}");
        assert!(text.contains("untrusted"), "{text}");
    }
}
