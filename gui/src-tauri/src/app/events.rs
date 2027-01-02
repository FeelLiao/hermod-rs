//! 事件负载与发送辅助。负载键名与前端 `src/bridge/types.ts` 一致（camelCase）。

use std::path::Path;

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::platform::colors::ColorTokens;

pub const TRANSFER_STATE: &str = "transfer-state";
pub const SYSTEM_COLORS_CHANGED: &str = "system-colors-changed";
pub const INBOX_CHANGED: &str = "inbox-changed";
pub const DEVICES_CHANGED: &str = "devices-changed";
pub const LOGS_CHANGED: &str = "logs-changed";
pub const SEND_FILE_DROPPED: &str = "send-file-dropped";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TransferDirection {
    Send,
    Receive,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferStatePayload {
    pub error_code: Option<&'static str>,
    pub stage: Option<&'static str>,
    pub attempt: u32,
    pub peer_device_id: Option<String>,
    pub waiting_since_ms: Option<u64>,
    pub metrics: Option<super::metrics::Metrics>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip_family: Option<&'static str>,
    pub direction: Option<TransferDirection>,
    /// idle | preparing | waiting | transferring | completed | failed | cancelled
    pub phase: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt: Option<ReceiptPayload>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptPayload {
    pub archive: bool,
    pub inbox_id: Option<String>,
    pub file_name: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemColorsPayload {
    pub mode: String,
    pub tokens: ColorTokens,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DroppedFilePayload {
    pub paths: Vec<String>,
}

pub fn emit_transfer_state(app: &AppHandle, payload: &TransferStatePayload) -> tauri::Result<()> {
    app.emit(TRANSFER_STATE, payload)
}

pub fn emit_system_colors_changed(
    app: &AppHandle,
    dark: bool,
    tokens: &ColorTokens,
) -> tauri::Result<()> {
    app.emit(
        SYSTEM_COLORS_CHANGED,
        SystemColorsPayload {
            mode: if dark { "dark".into() } else { "light".into() },
            tokens: tokens.clone(),
        },
    )
}

pub fn emit_inbox_changed(app: &AppHandle) -> tauri::Result<()> {
    app.emit(INBOX_CHANGED, ())
}

pub fn emit_devices_changed(app: &AppHandle) -> tauri::Result<()> {
    app.emit(DEVICES_CHANGED, ())
}

pub fn emit_logs_changed(app: &AppHandle) -> tauri::Result<()> {
    app.emit(LOGS_CHANGED, ())
}

pub fn emit_send_file_dropped<'a, I>(window: &tauri::Window, paths: I) -> tauri::Result<()>
where
    I: IntoIterator<Item = &'a Path>,
{
    let paths = paths
        .into_iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    window.emit(SEND_FILE_DROPPED, DroppedFilePayload { paths })
}

static HANDLE: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();

pub(crate) fn app_handle() -> Option<AppHandle> {
    HANDLE.get().cloned()
}

pub(crate) fn store_app_handle(app: &AppHandle) {
    let _ = HANDLE.set(app.clone());
}
