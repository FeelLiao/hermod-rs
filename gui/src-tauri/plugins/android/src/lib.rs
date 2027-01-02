//! Android-only native bridge. The app exposes typed commands, not arbitrary URI or file access.
#![cfg(target_os = "android")]

use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs::File, io, os::fd::FromRawFd, path::Path};
use tauri::{
    Manager, Runtime, WebviewWindow,
    plugin::{Builder, PluginHandle, TauriPlugin},
};

struct Android<R: Runtime>(PluginHandle<R>);

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("hermod-android-plugin")
        .setup(|app, api| {
            let handle =
                api.register_android_plugin("com.feelliao.hermod.plugins", "HermodPlugin")?;
            app.manage(Android(handle));
            Ok(())
        })
        .build()
}

async fn call<R: Runtime, T: serde::de::DeserializeOwned>(
    window: &WebviewWindow<R>,
    command: &str,
    args: Value,
) -> Result<T, String> {
    let plugin = window.state::<Android<R>>();
    plugin
        .inner()
        .0
        .run_mobile_plugin_with_webview_async(window.as_ref(), command, args)
        .await
        .map_err(|e| format!("{command}: {e}"))
}

pub async fn platform_id<R: Runtime>(window: &WebviewWindow<R>) -> Option<String> {
    call::<_, Selection>(window, "getPlatformId", json!({}))
        .await
        .ok()?
        .value
}

pub async fn colors<R: Runtime>(window: &WebviewWindow<R>) -> Result<Value, String> {
    call(window, "getDynamicColors", json!({})).await
}

/// Request local network access at transfer time. Public addresses still work after denial.
pub async fn local_network<R: Runtime>(window: &WebviewWindow<R>) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct Access {
        granted: bool,
    }
    Ok(call::<_, Access>(window, "localNetwork", json!({}))
        .await?
        .granted)
}

#[derive(Deserialize)]
struct Selection {
    // The native picker resolves with an empty object on user cancellation.
    value: Option<String>,
}

pub async fn pick_send_files<R: Runtime>(window: &WebviewWindow<R>) -> Result<Vec<String>, String> {
    send_paths(window, "pickSendFiles").await
}

pub async fn take_share<R: Runtime>(window: &WebviewWindow<R>) -> Result<Vec<String>, String> {
    send_paths(window, "takeShare").await
}

async fn send_paths<R: Runtime>(
    window: &WebviewWindow<R>,
    command: &str,
) -> Result<Vec<String>, String> {
    #[derive(Deserialize)]
    struct Files {
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        unreadable: bool,
    }
    let files = call::<_, Files>(window, command, json!({})).await?;
    if files.unreadable {
        return Err("SHARE_UNREADABLE".into());
    }
    Ok(files.paths)
}

pub async fn pick_send_folder<R: Runtime>(
    window: &WebviewWindow<R>,
) -> Result<Option<String>, String> {
    Ok(call::<_, Selection>(window, "pickSendFolder", json!({}))
        .await?
        .value)
}

fn send_member<R: Runtime, T: serde::de::DeserializeOwned>(
    window: &WebviewWindow<R>,
    command: &str,
    path: &Path,
) -> io::Result<T> {
    window
        .state::<Android<R>>()
        .inner()
        .0
        .run_mobile_plugin_with_webview(window.as_ref(), command, json!({ "path": path }))
        .map_err(|e| io::Error::other(e.to_string()))
}

/// SAF always supplies the immediate child names and types, including empty directories.
/// Descendant paths only identify registered provider entries, so never fall back to read_dir.
pub fn list_send_directory<R: Runtime>(
    window: &WebviewWindow<R>,
    path: &Path,
) -> io::Result<Option<Vec<(String, bool)>>> {
    #[derive(Deserialize)]
    struct Listing {
        children: Vec<(String, bool)>,
    }
    let listing: Listing = send_member(window, "listSendDirectory", path)?;
    Ok(Some(listing.children))
}

/// Each private, same-process response transfers ownership of fresh FDs.
pub fn open_send_files<R: Runtime>(
    window: &WebviewWindow<R>,
    paths: &[std::path::PathBuf],
) -> io::Result<Vec<(u64, File)>> {
    #[derive(Deserialize)]
    struct Opened {
        files: Vec<(u64, i32)>,
    }
    let opened: Opened = window
        .state::<Android<R>>()
        .inner()
        .0
        .run_mobile_plugin_with_webview(window.as_ref(), "openSendFiles", json!({"paths":paths}))
        .map_err(|e| io::Error::other(e.to_string()))?;
    let mut files = Vec::new();
    for (size, fd) in opened.files {
        if fd >= 0 {
            // SAFETY: HermodPlugin detached this descriptor exactly once. It is
            // exclusively owned by File, including when a malformed batch is discarded.
            #[allow(unsafe_code)]
            let file = unsafe { File::from_raw_fd(fd) };
            files.push((size, file))
        }
    }
    if files.len() != paths.len() {
        return Err(io::Error::other("invalid document handles"));
    }
    Ok(files)
}

/// Materialize a remaining single selection for the seekable direct-transfer path.
pub async fn ensure_single_file<R: Runtime>(
    window: &WebviewWindow<R>,
    path: &Path,
    id: u64,
) -> Result<(), String> {
    call(
        window,
        "ensureSingleFile",
        json!({ "path": path, "id": id }),
    )
    .await
}

pub async fn cancel_single_file<R: Runtime>(
    window: &WebviewWindow<R>,
    id: u64,
) -> Result<(), String> {
    call(window, "cancelSingleFile", json!({ "id": id })).await
}

/// Retry only. Check the real SAF grant behind a registered root.
pub async fn validate_send_root<R: Runtime>(
    window: &WebviewWindow<R>,
    path: &str,
) -> Result<(), String> {
    call(window, "validateSendRoot", json!({ "path": path })).await
}

pub async fn cleanup_selection<R: Runtime>(
    window: &WebviewWindow<R>,
    paths: Vec<String>,
) -> Result<(), String> {
    call(window, "cleanupSelection", json!({ "paths": paths })).await
}

pub async fn reset_selection<R: Runtime>(
    window: &WebviewWindow<R>,
    paths: Vec<String>,
) -> Result<(), String> {
    call(
        window,
        "cleanupSelection",
        json!({ "paths": paths, "retry": true }),
    )
    .await
}

pub async fn export_folder<R: Runtime>(
    window: &WebviewWindow<R>,
    root: &Path,
    tree: Option<&Path>,
) -> Result<Option<String>, String> {
    Ok(call::<_, Selection>(
        window,
        "exportFolder",
        json!({ "root": root, "tree": tree }),
    )
    .await?
    .value)
}

pub async fn pick_export_directory<R: Runtime>(
    window: &WebviewWindow<R>,
) -> Result<Option<String>, String> {
    Ok(
        call::<_, Selection>(window, "pickExportDirectory", json!({}))
            .await?
            .value,
    )
}

pub async fn export<R: Runtime>(
    window: &WebviewWindow<R>,
    name: &str,
    tree: Option<&Path>,
) -> Result<Option<String>, String> {
    Ok(call::<_, Selection>(
        window,
        "exportInboxItem",
        json!({ "name": name, "tree": tree }),
    )
    .await?
    .value)
}

pub async fn network_info<R: Runtime>(window: &WebviewWindow<R>) -> Result<Value, String> {
    call(window, "networkInfo", json!({})).await
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServiceStatus {
    Running,
    Cancelled,
    Interrupted,
}

pub async fn service<R: Runtime>(
    window: &WebviewWindow<R>,
    args: Value,
) -> Result<ServiceStatus, String> {
    #[derive(Deserialize)]
    struct Status {
        status: ServiceStatus,
    }
    Ok(call::<_, Status>(window, "transferService", args)
        .await?
        .status)
}
