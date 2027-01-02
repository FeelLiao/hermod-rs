pub mod app;
pub mod platform;

use std::sync::Arc;

use hermod_core::{contacts::Contacts, identity::Identity};
use tauri::Manager;
#[cfg(desktop)]
use tauri::WindowEvent;

use crate::app::state::AppState;

/// 应用装配：single-instance → 权限后端 → 数据目录 → 日志 → 身份/联系人 →
/// 设置 → 插件 → 窗口事件。
///
/// 状态边界：Rust 侧是唯一状态拥有者；
/// 前端只通过命令/事件交互，绝不接触文件系统、设备私钥或 core。
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    platform::windows::share::enqueue_arguments(
        std::env::args_os()
            .skip(1)
            .filter_map(|s| s.into_string().ok()),
    );
    let builder = tauri::Builder::default();

    #[cfg(target_os = "android")]
    let builder = builder.plugin(hermod_android_plugin::init());

    #[cfg(all(desktop, windows))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        use tauri::Emitter;
        platform::windows::share::enqueue_arguments(argv.into_iter().skip(1));
        let _ = app.emit("share-ready", ());
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));

    let builder = builder
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app = app.handle().clone();
            #[cfg(windows)]
            let data_dir = match platform::windows::install_storage_permissions()? {
                Some(root) => root.join("com.feelliao.hermod"),
                None => app.path().app_local_data_dir()?,
            };
            #[cfg(not(windows))]
            let data_dir = app.path().app_local_data_dir()?;
            // Resolve only the system-supplied app root. Never follow links inside device-state.
            #[cfg(target_os = "android")]
            let data_dir = data_dir.canonicalize()?;
            std::fs::create_dir_all(&data_dir)?;

            let settings =
                app::settings::Settings::load_or_default(&data_dir.join("settings.json"))?;
            let identity = Arc::new(Identity::load_or_create(&data_dir)?);
            let contacts = Contacts::open(&data_dir)?;
            let inbox = app::inbox::Inbox::open(&data_dir.join("inbox"))?;

            app::logs::set_level(settings.log_level);
            app.manage(AppState::new(data_dir, settings, identity, contacts, inbox));

            app::logs::install_subscriber(&app);
            // Android requests native roles from Kotlin after WebView initialization.
            #[cfg(desktop)]
            platform::refresh_and_emit(&app)?;

            #[cfg(desktop)]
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
            app::commands::check_signaling,
            app::commands::fetch_server_fingerprint,
            app::commands::save_trust,
            app::commands::list_devices,
            app::commands::rename_device,
            app::commands::remove_device,
            app::commands::take_share,
            app::commands::pick_send_files,
            app::commands::pick_send_folder,
            #[cfg(any(windows, target_os = "android"))]
            app::commands::cleanup_selection,
            app::commands::validate_send_file,
            app::commands::start_send,
            app::commands::start_receive_code,
            app::commands::start_receive_device,
            app::commands::cancel_transfer,
            app::commands::get_transfer_status,
            app::commands::list_inbox,
            app::commands::export_inbox_item,
            app::commands::pick_export_directory,
            app::commands::delete_inbox_item,
            app::commands::get_logs,
            app::commands::clear_logs,
            app::commands::refresh_system_colors,
            #[cfg(target_os = "android")]
            app::commands::android_colors,
            #[cfg(target_os = "android")]
            app::commands::android_network_info,
            #[cfg(target_os = "android")]
            app::commands::android_local_network,
            #[cfg(windows)]
            app::commands::local_addresses,
        ]);

    #[cfg(desktop)]
    let builder = builder.on_window_event(|window, event| match event {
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
                let _ =
                    app::events::emit_send_file_dropped(window, paths.iter().map(|p| p.as_path()));
            }
        }
        _ => {}
    });
    builder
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
