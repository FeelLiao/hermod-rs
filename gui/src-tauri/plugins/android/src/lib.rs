//! Android-only native bridge. The app exposes typed commands, not arbitrary URI or file access.
#![cfg(target_os = "android")]

use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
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

pub async fn pick_send_file<R: Runtime>(
    window: &WebviewWindow<R>,
) -> Result<Option<String>, String> {
    Ok(call::<_, Selection>(window, "pickSendFile", json!({}))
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
