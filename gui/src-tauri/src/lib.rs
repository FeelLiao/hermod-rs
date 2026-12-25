pub mod app;
pub mod platform;

use std::sync::Arc;

use hermod_core::{contacts::Contacts, identity::Identity};
use tauri::{Manager, WindowEvent};

use crate::app::state::AppState;

/// 应用装配：single-instance → 权限后端 → 数据目录 → 日志 → 身份/联系人 →
/// 设置 → 插件 → 窗口事件。
///
/// 状态边界（GUI_IMPLEMENTATION_PLAN.md §2.5）：Rust 侧是唯一状态拥有者；
/// 前端只通过命令/事件交互，绝不接触文件系统、设备私钥或 core。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(mobile)]
    // Android 平台插件：动态颜色、SAF、前台服务（阶段 4）。
    let builder = builder.plugin(hermod_android_plugin::init());

    #[cfg(all(desktop, windows))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));

    builder
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app = app.handle().clone();
            #[cfg(windows)]
            platform::windows::install_storage_permissions()
                .map_err(|e| format!("install storage permissions: {e}"))?;

            let data_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;

            let settings =
                app::settings::Settings::load_or_default(&data_dir.join("settings.json"))?;
            let identity = Arc::new(Identity::load_or_create(&data_dir)?);
            let contacts = Contacts::open(&data_dir)?;
            let inbox = app::inbox::Inbox::open(&data_dir.join("inbox"))?;

            app.manage(AppState::new(data_dir, settings, identity, contacts, inbox));

            app::logs::install_subscriber(&app);
            // Android 的系统颜色由 Kotlin 插件（DynamicColors）推送；
            // Windows 由 WinRT UISettings 读取。
            #[cfg(desktop)]
            platform::refresh_and_emit(&app)?;

            #[cfg(windows)]
            if let Some(window) = app.get_webview_window("main") {
                // 仅 Win11 22H2+ 启用 Mica；Windows 10/21H2 保持不透明实色窗口。
                if platform::windows::supports_mica() {
                    use tauri::window::{Effect, EffectsBuilder};
                    let _ = window.set_effects(EffectsBuilder::new().effect(Effect::Mica).build());
                }
            }
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app::commands::bootstrap,
            app::commands::get_settings,
            app::commands::save_settings,
            app::commands::reset_settings,
            app::commands::fetch_server_fingerprint,
            app::commands::save_trust,
            app::commands::list_devices,
            app::commands::rename_device,
            app::commands::remove_device,
            app::commands::pick_send_file,
            app::commands::validate_send_file,
            app::commands::start_send,
            app::commands::start_receive_code,
            app::commands::start_receive_device,
            app::commands::cancel_transfer,
            app::commands::get_transfer_status,
            app::commands::list_inbox,
            app::commands::export_inbox_item,
            app::commands::delete_inbox_item,
            app::commands::get_logs,
            app::commands::clear_logs,
            app::commands::refresh_system_colors,
            app::commands::window_backdrop,
        ])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                // 有任务时先确认；确认后取消并 destroy，否则保留窗口。
                app::transfer::confirm_close(window);
                api.prevent_close();
            }
            WindowEvent::Focused(true) | WindowEvent::ThemeChanged(_) => {
                // 决策 §2.4：启动/聚焦/主题变化时刷新系统颜色并推送。
                let app = window.app_handle();
                let _ = platform::refresh_and_emit(app);
            }
            WindowEvent::DragDrop(drag_drop_event) => {
                use tauri::DragDropEvent;
                if let DragDropEvent::Drop { paths, .. } = drag_drop_event {
                    let _ = app::events::emit_send_file_dropped(
                        window,
                        paths.iter().map(|p| p.as_path()).take(1),
                    );
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn workspace_is_isolated() {
        // 占位：确保独立 workspace 的测试链路可用。
        assert_eq!(2 + 2, 4);
    }
}
