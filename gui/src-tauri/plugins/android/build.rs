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

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .build();
}
