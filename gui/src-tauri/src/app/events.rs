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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferStatePayload {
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
    pub path: String,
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
    let payload: Option<DroppedFilePayload> = paths.into_iter().next().and_then(|path| {
        path.to_str().map(|p| DroppedFilePayload {
            path: p.to_string(),
        })
    });
    match payload {
        Some(payload) => window.emit(SEND_FILE_DROPPED, payload),
        None => Ok(()),
    }
}

/// 日志层从任意线程发事件用：setup 阶段注册的 AppHandle。
pub(crate) fn app_handle() -> Option<AppHandle> {
    static HANDLE: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
    HANDLE.get().cloned()
}

/// 由 setup 阶段注册，供日志层在任意线程取到 AppHandle。
pub(crate) fn store_app_handle(app: &AppHandle) {
    static HANDLE: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
    let _ = HANDLE.set(app.clone());
}
