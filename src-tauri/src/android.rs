#![cfg(target_os = "android")]

use hermod_gui_core::gui_api::{GuiError, GuiErrorCode};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Runtime,
    plugin::{Builder, PluginApi, PluginHandle, TauriPlugin},
};

#[derive(Debug, Clone, Deserialize)]
pub struct AndroidPickedSource {
    pub path: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
struct SupportDirectoryResult {
    path: String,
}

#[derive(Debug, Deserialize)]
struct BoolResult {
    ok: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct OperationArgs {
    operation_id: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct StopServiceArgs {
    operation_id: String,
    reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExportArgs {
    operation_id: String,
    source_path: String,
    name: String,
}

#[derive(Debug, Serialize)]
struct PathArgs {
    path: String,
}

pub struct HermodPlatformHandle<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Clone for HermodPlatformHandle<R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

fn plugin_error(err: impl std::fmt::Display) -> GuiError {
    GuiError {
        code: GuiErrorCode::Internal,
        message: err.to_string(),
        retryable: true,
    }
}

impl<R: Runtime> HermodPlatformHandle<R> {
    pub fn get_support_directory(&self) -> Result<String, GuiError> {
        let res: SupportDirectoryResult = self
            .0
            .run_mobile_plugin("getSupportDirectory", ())
            .map_err(plugin_error)?;
        if res.path.is_empty() {
            return Err(GuiError {
                code: GuiErrorCode::Storage,
                message: "Application private directory is unavailable.".into(),
                retryable: false,
            });
        }
        Ok(res.path)
    }

    pub fn pick_source(
        &self,
        operation_id: String,
    ) -> Result<Option<AndroidPickedSource>, GuiError> {
        self.0
            .run_mobile_plugin("pickSource", OperationArgs { operation_id })
            .map_err(plugin_error)
    }

    pub fn release_staged_source(&self, path: String) -> Result<bool, GuiError> {
        let res: BoolResult = self
            .0
            .run_mobile_plugin("releaseStagedSource", PathArgs { path })
            .map_err(plugin_error)?;
        Ok(res.ok)
    }

    pub fn export_file(
        &self,
        operation_id: String,
        source_path: String,
        name: String,
    ) -> Result<bool, GuiError> {
        let res: BoolResult = self
            .0
            .run_mobile_plugin(
                "exportFile",
                ExportArgs {
                    operation_id,
                    source_path,
                    name,
                },
            )
            .map_err(plugin_error)?;
        Ok(res.ok)
    }

    pub fn start_transfer_service(&self, operation_id: String) -> Result<bool, GuiError> {
        let res: BoolResult = self
            .0
            .run_mobile_plugin("startTransferService", OperationArgs { operation_id })
            .map_err(plugin_error)?;
        Ok(res.ok)
    }

    pub fn stop_transfer_service(
        &self,
        operation_id: String,
        reason: String,
    ) -> Result<bool, GuiError> {
        let res: BoolResult = self
            .0
            .run_mobile_plugin(
                "stopTransferService",
                StopServiceArgs {
                    operation_id,
                    reason,
                },
            )
            .map_err(plugin_error)?;
        Ok(res.ok)
    }

    pub fn cancel_platform_operation(&self, operation_id: String) -> Result<bool, GuiError> {
        let res: BoolResult = self
            .0
            .run_mobile_plugin("cancelPlatformOperation", OperationArgs { operation_id })
            .map_err(plugin_error)?;
        Ok(res.ok)
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("hermod-platform")
        .setup(|app, api| {
            let handle = setup_android(app, api)?;
            app.manage(handle);
            Ok(())
        })
        .build()
}

fn setup_android<R: Runtime>(
    _app: &AppHandle<R>,
    api: PluginApi<R, ()>,
) -> Result<HermodPlatformHandle<R>, Box<dyn std::error::Error>> {
    let handle = api.register_android_plugin("org.hermod.transfer", "HermodPlatformPlugin")?;
    Ok(HermodPlatformHandle(handle))
}
