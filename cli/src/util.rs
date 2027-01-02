//! CLI 小工具。

/// 把任意 error 装箱，便于 handler 统一返回 `Box<dyn Error>`。
pub fn boxed<E: std::error::Error + 'static>(e: E) -> Box<dyn std::error::Error> {
    Box::new(e)
}

/// tx/rx 和离线导出共用的中止句柄，Ctrl+C 处理器取出并中止。
pub type AbortSlot = std::sync::Arc<std::sync::Mutex<Option<hermod_core::AbortHandle>>>;

pub fn paired_identity(
    dir: &std::path::Path,
) -> hermod_core::identity::Result<hermod_core::identity::Identity> {
    use hermod_core::identity::{DeviceId, Error, Identity};
    let id = DeviceId::local().ok_or(Error::Invalid(
        "Device ID unavailable. Use a transfer code without pairing.",
    ))?;
    let identity = Identity::load_or_create(dir)?;
    identity.bind_platform(id)?;
    Ok(identity)
}
pub async fn with_wait_limit<F: std::future::Future>(
    limit: Option<std::time::Duration>,
    future: F,
) -> Result<F::Output, &'static str> {
    match limit {
        Some(limit) => tokio::time::timeout(limit, future).await.map_err(
            |_| "Waiting for the peer timed out. Check the device or retry without a time limit.",
        ),
        None => Ok(future.await),
    }
}
pub fn wait_status(status: hermod_core::session::DeviceWaitStatus) {
    use hermod_core::session::DeviceWaitStatus::*;
    crate::verbosity::status(match status {
        Connecting => "Connecting to the signaling service…".to_owned(),
        Waiting => "Waiting for the paired device. Press Ctrl+C to cancel.".to_owned(),
        Authenticating => "Verifying the paired device…".to_owned(),
        Reconnecting {
            attempt,
            retry_after_ms,
        } => format!("Reconnecting (attempt {attempt}) in {retry_after_ms} ms…"),
    });
}
