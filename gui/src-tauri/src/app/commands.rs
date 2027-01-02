//! Tauri 命令：前端 → Rust 的全部入口。
//! 所有负载键名与 `src/bridge/types.ts` 一致（camelCase）。

#[cfg(windows)]
use crate::platform::windows::picker;
use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow};
#[cfg(desktop)]
use tauri_plugin_dialog::{DialogExt, FilePath};

use hermod_core::contacts::{Contact, Contacts};

use super::devices::{self, DeviceInfo};
use super::events::TransferStatePayload;
use super::inbox::InboxEntry;
use super::logs;
use super::settings::Settings;
use super::state::AppState;
use super::transfer::{ReceiveTask, SendTask};
use super::{events, trust};

/// bootstrap：窗口启动快照。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub version: String,
    pub data_directory: Option<String>,
    pub platform: String,
    pub requires_picker: bool,
    pub settings: Settings,
    pub device_id: Option<String>,
    pub contacts: Vec<DeviceInfo>,
    pub inbox: Vec<InboxEntry>,
    pub logs: Vec<String>,
    pub transfer: TransferStatePayload,
}

fn contacts_snapshot(contacts: &Contacts) -> Vec<DeviceInfo> {
    contacts
        .list()
        .map_err(|error| {
            hermod_core::log_warn!(error = %error, "contact list failed");
            Vec::<Contact>::new()
        })
        .unwrap_or_default()
        .iter()
        .map(super::devices::DeviceInfo::from)
        .collect()
}

#[tauri::command]
pub async fn bootstrap(
    app: AppHandle,
    state: State<'_, AppState>,
    window: tauri::WebviewWindow,
) -> Result<Bootstrap, String> {
    #[cfg(target_os = "android")]
    let local_id = hermod_android_plugin::platform_id(&window)
        .await
        .and_then(|id| hermod_core::identity::DeviceId::from_platform("android", &id));
    #[cfg(not(target_os = "android"))]
    let local_id = {
        let _ = window;
        hermod_core::identity::DeviceId::local()
    };
    if let Some(id) = local_id {
        state
            .identity
            .bind_platform(id)
            .map_err(|e| e.to_string())?;
    }
    let version = app.package_info().version.to_string();
    Ok(Bootstrap {
        version,
        data_directory: cfg!(windows).then(|| state.data_dir.display().to_string()),
        platform: std::env::consts::OS.into(),
        #[cfg(windows)]
        requires_picker: picker::packaged(),
        #[cfg(not(windows))]
        requires_picker: cfg!(target_os = "android"),
        settings: state
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?
            .clone(),
        device_id: state.identity.platform_id().map(|id| id.to_string()),
        contacts: contacts_snapshot(&state.contacts),
        inbox: state.inbox.list(),
        logs: logs::snapshot(),
        transfer: state.transfer.snapshot(),
    })
}

// ---------- 设置 ----------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    state
        .settings
        .lock()
        .map(|settings| settings.clone())
        .map_err(|_| "settings lock poisoned".into())
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, mut settings: Settings) -> Result<(), String> {
    if settings.version != super::settings::SETTINGS_VERSION {
        return Err(format!(
            "unsupported settings version {} (expected {})",
            settings.version,
            super::settings::SETTINGS_VERSION
        ));
    }
    settings.network.validate()?;
    let mut current = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned")?;
    settings.trust = current.trust.clone();
    settings.save(&settings_path(&state))?;
    #[cfg(windows)]
    if settings.export_directory.is_none() && current.export_directory.is_some() {
        picker::forget_default();
    }
    logs::set_level(settings.log_level);
    *current = settings;
    Ok(())
}

#[tauri::command]
pub fn reset_settings(state: State<'_, AppState>) -> Result<Settings, String> {
    // 恢复默认只重置偏好（信任/语言/网络），不删除设备身份、联系人和收件箱。
    let default = Settings::default();
    let mut current = state
        .settings
        .lock()
        .map_err(|_| "settings lock poisoned")?;
    default.save(&settings_path(&state))?;
    #[cfg(windows)]
    picker::forget_default();
    logs::set_level(default.log_level);
    *current = default.clone();
    Ok(default)
}

fn settings_path(state: &State<'_, AppState>) -> PathBuf {
    state.data_dir.join("settings.json")
}

// ---------- 信任 ----------

#[tauri::command]
pub async fn check_signaling(
    state: State<'_, AppState>,
) -> Result<hermod_core::signal::client::ServiceReport, hermod_core::signal::client::ProbeError> {
    let settings =
        get_settings(state).map_err(|_| hermod_core::signal::client::ProbeError::Configuration)?;
    trust::check_signaling(&settings).await
}

#[tauri::command]
pub async fn fetch_server_fingerprint(server: String) -> Result<String, String> {
    trust::fetch_fingerprint(&server).await
}

#[tauri::command]
pub async fn save_trust(
    state: State<'_, AppState>,
    server: String,
    fingerprint: Option<String>,
) -> Result<(), hermod_core::signal::client::ProbeError> {
    use hermod_core::signal::client::ProbeError;
    let mut candidate = state
        .settings
        .lock()
        .map_err(|_| ProbeError::Configuration)?
        .clone();
    let previous = candidate.trust.clone();
    trust::save(
        &mut candidate,
        &server,
        fingerprint.as_deref().unwrap_or_default(),
    )
    .map_err(|_| ProbeError::Configuration)?;
    trust::check_signaling(&candidate).await?;
    let mut current = state
        .settings
        .lock()
        .map_err(|_| ProbeError::Configuration)?;
    if current.trust != previous {
        return Err(ProbeError::Configuration);
    }
    let mut settings = current.clone();
    settings.trust = candidate.trust;
    settings
        .save(&state.data_dir.join("settings.json"))
        .map_err(|_| ProbeError::Configuration)?;
    *current = settings;
    Ok(())
}

// ---------- 设备 ----------

#[tauri::command]
pub fn list_devices(state: State<'_, AppState>) -> Result<Vec<DeviceInfo>, String> {
    devices::list(&state.contacts)
}

#[tauri::command]
pub async fn rename_device(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> Result<(), String> {
    devices::rename(&state.contacts, &id, &name)?;
    let _ = events::emit_devices_changed(&app);
    Ok(())
}

#[tauri::command]
pub async fn remove_device(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    let removed = devices::remove(&state.contacts, &id)?;
    let _ = events::emit_devices_changed(&app);
    Ok(removed)
}

// ---------- 文件 ----------

/// Only read native grants. The webview cannot supply paths to this command.
#[tauri::command]
pub async fn take_share(window: WebviewWindow) -> Result<Vec<String>, String> {
    #[cfg(target_os = "android")]
    return hermod_android_plugin::take_share(&window).await;
    #[cfg(not(target_os = "android"))]
    let _ = window;
    #[cfg(windows)]
    return tauri::async_runtime::spawn_blocking(crate::platform::windows::share::take)
        .await
        .map_err(|_| "SHARE_FAILED".to_string())?;
    #[cfg(not(any(windows, target_os = "android")))]
    Ok(Vec::new())
}

/// 打开系统文件多选对话框，取消返回空列表。
#[cfg(desktop)]
#[tauri::command]
pub async fn pick_send_files(window: WebviewWindow) -> Result<Vec<String>, String> {
    #[cfg(windows)]
    if picker::packaged() {
        return picker::files(&window).await;
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    window.dialog().file().pick_files(move |files| {
        let _ = tx.send(files);
    });
    rx.await
        .map_err(|_| "dialog dropped")?
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            p.into_path()
                .map(|p| p.to_string_lossy().into_owned())
                .map_err(|e| e.to_string())
        })
        .collect()
}

#[cfg(desktop)]
#[tauri::command]
pub async fn pick_send_folder(window: WebviewWindow) -> Result<Option<String>, String> {
    #[cfg(windows)]
    if picker::packaged() {
        return picker::send_folder(&window).await;
    }
    Ok(pick_export_directory(window)
        .await?
        .map(|p| p.to_string_lossy().into_owned()))
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn android_local_network(window: WebviewWindow) -> Result<bool, String> {
    hermod_android_plugin::local_network(&window).await
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn pick_send_files(window: WebviewWindow) -> Result<Vec<String>, String> {
    hermod_android_plugin::pick_send_files(&window).await
}
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn pick_send_folder(window: WebviewWindow) -> Result<Option<String>, String> {
    hermod_android_plugin::pick_send_folder(&window).await
}
#[cfg(windows)]
#[tauri::command]
pub fn cleanup_selection(paths: Vec<PathBuf>) {
    picker::forget(&paths)
}
#[cfg(target_os = "android")]
#[tauri::command]
pub async fn cleanup_selection(window: WebviewWindow, paths: Vec<String>) -> Result<(), String> {
    // The native picker only releases exact registered roots, including stale entries.
    hermod_android_plugin::cleanup_selection(&window, paths).await
}

#[cfg(target_os = "android")]
fn check_staged_path(path: &str, state: &AppState) -> Result<(), String> {
    // Tauri's Android data directory is Activity.dataDir. Kotlin stages each
    // document in an isolated subdirectory of its private cache.
    let root = state
        .data_dir
        .join("cache/hermod-send")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let file = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    if file.parent().and_then(std::path::Path::parent) != Some(root.as_path()) {
        return Err("select a document with the Android file picker".into());
    }
    Ok(())
}

// ---------- 传输 ----------

/// 校验拖拽/选择路径（与选择流程共用）；返回 (name, size)。
#[tauri::command]
pub async fn validate_send_file(
    path: String,
    retry: bool,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<SendFileInfo, String> {
    #[cfg(target_os = "android")]
    {
        check_staged_path(&path, &state)?;
        if retry {
            hermod_android_plugin::validate_send_root(&window, &path).await?;
        }
    }
    #[cfg(not(target_os = "android"))]
    let _ = (state, window, retry);
    #[cfg(windows)]
    if picker::packaged() {
        let path = std::path::Path::new(&path);
        let name = path
            .file_name()
            .and_then(|f| f.to_str())
            .ok_or("invalid name")?
            .to_owned();
        hermod_core::transfer::validate_filename(&name).map_err(|e| e.to_string())?;
        let selected = path.to_owned();
        let (directory, size) =
            tauri::async_runtime::spawn_blocking(move || picker::info(&selected))
                .await
                .map_err(|e| e.to_string())??;
        return Ok(SendFileInfo {
            name,
            directory,
            size,
        });
    }
    #[cfg(windows)]
    let meta = std::fs::metadata(&path).map_err(|_| "WINDOWS_LINK_UNAVAILABLE")?;
    #[cfg(not(windows))]
    let meta = std::fs::symlink_metadata(&path).map_err(|e| format!("stat file: {e}"))?;
    if !meta.is_file() && !meta.is_dir() {
        return Err("not a regular file".into());
    }
    let name = path
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("file")
        .to_string();
    hermod_core::transfer::validate_filename(&name)
        .map_err(|e| format!("invalid filename: {e}"))?;
    Ok(SendFileInfo {
        name,
        // An Android placeholder of length zero may represent an unknown-size
        // provider stream. Do not advertise 0 bytes before opening it.
        size: (meta.is_file() && (!cfg!(target_os = "android") || meta.len() != 0))
            .then_some(meta.len()),
        directory: meta.is_dir(),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendFileInfo {
    pub name: String,
    pub size: Option<u64>,
    pub directory: bool,
}

#[tauri::command]
pub async fn start_send(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    pair: bool,
    zstd_level: i32,
    device_id: Option<String>,
) -> Result<(), String> {
    if device_id.is_some() && pair {
        return Err("choose pairing or a specific device".into());
    }
    let peer = device_id
        .map(|id| {
            state
                .contacts
                .resolve(&id)
                .map_err(|_| "PAIRING_CHANGED".to_string())
        })
        .transpose()?;
    if paths.is_empty() {
        return Err("choose files or a folder".into());
    }
    #[cfg(target_os = "android")]
    for path in &paths {
        check_staged_path(path, &state)?;
    }
    let paths: Vec<_> = paths.into_iter().map(PathBuf::from).collect();
    let (config, options) = state.transfer_snapshot(true)?;
    let slot = state
        .transfer
        .acquire()
        .ok_or_else(|| "another transfer is already active".to_string())?;
    let task = SendTask {
        app,
        manager: state.transfer.clone(),
        slot,
        config,
        options,
        identity: state.identity.clone(),
        contacts: state.contacts.clone(),
        paths,
        zstd_level,
        peer,
        pair,
    };
    // A file can disappear after selection but before the native task starts.
    let generation = task.slot.generation;
    task.start()
        .inspect_err(|_| state.transfer.release(generation))
}

#[tauri::command]
pub async fn start_receive_code(
    app: AppHandle,
    state: State<'_, AppState>,
    code: String,
    pair: bool,
) -> Result<(), String> {
    if state.transfer.has_active() {
        return Err("another transfer is already active".into());
    }
    let (config, options) = state.transfer_snapshot(false)?;
    let slot = state
        .transfer
        .acquire()
        .ok_or_else(|| "another transfer is already active".to_string())?;
    let task = ReceiveTask {
        app,
        manager: state.transfer.clone(),
        slot,
        config,
        options,
        identity: state.identity.clone(),
        contacts: state.contacts.clone(),
        inbox: state.inbox.clone(),
        pair,
        code: Some(code),
        device_id: None,
    };
    task.start()
}

#[tauri::command]
pub async fn start_receive_device(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    if state.transfer.has_active() {
        return Err("another transfer is already active".into());
    }
    let (config, options) = state.transfer_snapshot(false)?;
    let slot = state
        .transfer
        .acquire()
        .ok_or_else(|| "another transfer is already active".to_string())?;
    let task = ReceiveTask {
        app,
        manager: state.transfer.clone(),
        slot,
        config,
        options,
        identity: state.identity.clone(),
        contacts: state.contacts.clone(),
        inbox: state.inbox.clone(),
        pair: false,
        code: None,
        device_id: Some(id),
    };
    task.start()
}

#[tauri::command]
pub fn cancel_transfer(state: State<'_, AppState>) -> Result<bool, String> {
    Ok(state.transfer.cancel_active())
}

#[tauri::command]
pub fn get_transfer_status(state: State<'_, AppState>) -> Result<TransferStatePayload, String> {
    Ok(state.transfer.snapshot())
}

// ---------- 收件箱 ----------

#[tauri::command]
pub fn list_inbox(state: State<'_, AppState>) -> Result<Vec<InboxEntry>, String> {
    Ok(state.inbox.list())
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn export_inbox_item(
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
    raw: bool,
) -> Result<Option<String>, String> {
    let entry = state
        .inbox
        .list()
        .into_iter()
        .find(|entry| entry.id == id)
        .ok_or_else(|| "inbox entry not found".to_string())?;
    let directory = get_settings(state.clone())?.export_directory;
    if entry.archive && !raw {
        let cache = state.data_dir.join("cache/hermod-export");
        std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
        let temp = tempfile::tempdir_in(cache).map_err(|e| e.to_string())?;
        let dest = temp.path().to_owned();
        let inbox = state.inbox.clone();
        let root = tauri::async_runtime::spawn_blocking(move || inbox.export(&id, &dest, false))
            .await
            .map_err(|e| e.to_string())??;
        return hermod_android_plugin::export_folder(&window, &root, directory.as_deref()).await;
    }
    hermod_android_plugin::export(&window, &entry.stored_name, directory.as_deref()).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn export_inbox_item(
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
    raw: bool,
) -> Result<Option<String>, String> {
    let directory = get_settings(state.clone())?.export_directory;
    #[cfg(windows)]
    if picker::packaged() {
        let inbox = state.inbox.clone();
        let entry = inbox
            .list()
            .into_iter()
            .find(|e| e.id == id)
            .ok_or("inbox entry not found")?;
        let Some(dest) = picker::export_folder(&window, directory).await? else {
            return Ok(None);
        };
        let cache = state.data_dir.clone();
        return tauri::async_runtime::spawn_blocking(move || {
            picker::export(dest, &inbox.path_of(&entry), entry.archive && !raw, &cache)
        })
        .await
        .map_err(|e| e.to_string())?
        .map(Some);
    }
    let dest = match directory {
        Some(path) if path.is_absolute() && path.is_dir() => path,
        _ => match pick_export_directory(window).await? {
            Some(path) => path,
            None => return Ok(None),
        },
    };
    let inbox = state.inbox.clone();
    tauri::async_runtime::spawn_blocking(move || inbox.export(&id, &dest, raw))
        .await
        .map_err(|e| e.to_string())?
        .map(|path| Some(path.to_string_lossy().to_string()))
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn pick_export_directory(window: WebviewWindow) -> Result<Option<String>, String> {
    hermod_android_plugin::pick_export_directory(&window).await
}

#[cfg(desktop)]
#[tauri::command]
pub async fn pick_export_directory(window: WebviewWindow) -> Result<Option<PathBuf>, String> {
    #[cfg(windows)]
    if picker::packaged() {
        return picker::default_folder(&window).await;
    }
    let (tx, rx) = tokio::sync::oneshot::channel();
    window.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder);
    });
    let Some(folder) = rx.await.map_err(|_| "dialog dropped".to_string())? else {
        return Ok(None); // 用户取消：不报错
    };
    let dest = match folder {
        FilePath::Path(p) => p,
        FilePath::Url(url) => PathBuf::from(url.path()),
    };
    Ok(Some(dest))
}

#[tauri::command]
pub async fn delete_inbox_item(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, String> {
    let removed = state.inbox.remove(&id)?;
    if removed {
        let _ = events::emit_inbox_changed(&app);
    }
    Ok(removed)
}

// ---------- 日志 ----------

#[tauri::command]
pub fn get_logs() -> Vec<String> {
    logs::snapshot()
}

#[tauri::command]
pub fn clear_logs(app: AppHandle) {
    logs::clear(&app);
}

// ---------- 系统颜色 ----------

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn android_colors(window: WebviewWindow) -> Result<serde_json::Value, String> {
    hermod_android_plugin::colors(&window).await
}

#[cfg(desktop)]
#[tauri::command]
pub fn refresh_system_colors(app: AppHandle) -> Result<(), String> {
    crate::platform::refresh_and_emit(&app)
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn refresh_system_colors(window: WebviewWindow) -> Result<(), String> {
    use tauri::Emitter;
    let palette = android_colors(window.clone()).await?;
    window
        .emit(events::SYSTEM_COLORS_CHANGED, palette)
        .map_err(|e| e.to_string())
}

#[cfg(windows)]
#[tauri::command]
pub async fn local_addresses() -> Result<crate::platform::windows::Addresses, String> {
    crate::platform::windows::addresses().map_err(|e| e.to_string())
}

#[cfg(target_os = "android")]
#[tauri::command]
pub async fn android_network_info(window: WebviewWindow) -> Result<serde_json::Value, String> {
    hermod_android_plugin::network_info(&window).await
}
