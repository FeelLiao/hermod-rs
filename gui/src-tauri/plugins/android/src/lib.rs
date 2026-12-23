//! Android 平台插件 Rust 侧：命令转发给 Kotlin（run_mobile_plugin）。
//!
//! Kotlin 职责（GUI_IMPLEMENTATION_PLAN.md §4.3）：
//! - Material 3 dynamic color roles 读取并推送 `system-colors-changed`；
//! - SAF 文件选择 / 导出目录授权 / URI 复制到 cache；
//! - `dataSync` 前台服务 + 通知 + `POST_NOTIFICATIONS` 运行时权限。
//!
//! 注意：该 crate 只在 Android 目标构建（gui/src-tauri workspace exclude）。

use serde_json::Value;

/// 插件命令清单；与 Kotlin @Command 方法一一对应。
const COMMANDS: &[&str] = &[
    "get_dynamic_colors",
    "pick_send_file",
    "pick_export_directory",
    "copy_uri_to_cache",
    "request_notifications_permission",
    "start_transfer_service",
    "update_transfer_progress",
    "stop_transfer_service",
];

/// 统一路由到 Kotlin 方法名。
fn kotlin_method(command: &str) -> Option<&'static str> {
    match command {
        "get_dynamic_colors" => Some("getDynamicColors"),
        "pick_send_file" => Some("pickSendFile"),
        "pick_export_directory" => Some("pickExportDirectory"),
        "copy_uri_to_cache" => Some("copyUriToCache"),
        "request_notifications_permission" => Some("requestNotificationsPermission"),
        "start_transfer_service" => Some("startTransferService"),
        "update_transfer_progress" => Some("updateTransferProgress"),
        "stop_transfer_service" => Some("stopTransferService"),
        _ => None,
    }
}

/// run_mobile_plugin 的薄封装：payload 直传，返回 JSON。
fn call<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    method: &str,
    payload: Value,
) -> Result<Value, String> {
    app.run_mobile_plugin(method, payload)
        .map_err(|e| format!("mobile plugin {method} failed: {e}"))
}

#[tauri::command]
pub async fn get_dynamic_colors<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Value, String> {
    call(&app, "getDynamicColors", Value::Null).await
}

#[tauri::command]
pub async fn pick_send_file<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> Result<Value, String> {
    call(&app, "pickSendFile", Value::Null).await
}

#[tauri::command]
pub async fn pick_export_directory<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Value, String> {
    call(&app, "pickExportDirectory", Value::Null).await
}

#[tauri::command]
pub async fn copy_uri_to_cache<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    uri: String,
) -> Result<Value, String> {
    call(&app, "copyUriToCache", serde_json::json!({ "uri": uri })).await
}

#[tauri::command]
pub async fn request_notifications_permission<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Value, String> {
    call(&app, "requestNotificationsPermission", Value::Null).await
}

#[tauri::command]
pub async fn start_transfer_service<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    title: String,
    body: String,
    progressPercent: u8,
) -> Result<Value, String> {
    call(
        &app,
        "startTransferService",
        serde_json::json!({ "title": title, "body": body, "progressPercent": progressPercent }),
    )
    .await
}

#[tauri::command]
pub async fn update_transfer_progress<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    body: String,
    progressPercent: u8,
) -> Result<Value, String> {
    call(
        &app,
        "updateTransferProgress",
        serde_json::json!({ "body": body, "progressPercent": progressPercent }),
    )
    .await
}

#[tauri::command]
pub async fn stop_transfer_service<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> Result<Value, String> {
    call(&app, "stopTransferService", Value::Null).await
}

/// 注册插件；mobile_entry_point 阶段调用。
pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri_plugin::Builder::new(COMMANDS)
        .invoke_handler(tauri::generate_handler![
            get_dynamic_colors,
            pick_send_file,
            pick_export_directory,
            copy_uri_to_cache,
            request_notifications_permission,
            start_transfer_service,
            update_transfer_progress,
            stop_transfer_service,
        ])
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_routing_is_complete() {
        for command in COMMANDS {
            assert!(
                kotlin_method(command).is_some(),
                "missing Kotlin mapping for {command}"
            );
        }
        assert!(kotlin_method("unknown").is_none());
    }
}
