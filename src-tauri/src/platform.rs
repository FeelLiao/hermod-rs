use hermod_gui_core::gui_api::{GuiController, GuiError, GuiErrorCode};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, Runtime};

#[cfg(windows)]
pub fn resolve_support_dir<R: Runtime>(app: &AppHandle<R>) -> Result<(PathBuf, bool), GuiError> {
    // packaged_support_directory 在进程内只做一次 WinRT 激活并缓存；Tauri setup
    // 在 webview 创建前已预热缓存，此后任何线程的调用都不再触碰 WinRT。
    match hermod_gui_core::windows::files::packaged_support_directory() {
        Ok(Some(dir)) => Ok((dir, true)),
        Ok(None) => {
            let dir = app.path().app_local_data_dir().map_err(|e| GuiError {
                code: GuiErrorCode::Storage,
                message: e.to_string(),
                retryable: false,
            })?;
            Ok((dir, false))
        }
        Err(err) => Err(GuiError {
            code: GuiErrorCode::Storage,
            message: err,
            retryable: false,
        }),
    }
}

#[cfg(target_os = "android")]
pub fn resolve_support_dir<R: Runtime>(app: &AppHandle<R>) -> Result<(PathBuf, bool), GuiError> {
    let handle = app.state::<crate::android::HermodPlatformHandle<R>>();
    let path = handle.get_support_directory()?;
    Ok((PathBuf::from(path), false))
}

#[cfg(all(not(windows), not(target_os = "android")))]
pub fn resolve_support_dir<R: Runtime>(app: &AppHandle<R>) -> Result<(PathBuf, bool), GuiError> {
    let dir = app.path().app_local_data_dir().map_err(|e| GuiError {
        code: GuiErrorCode::Storage,
        message: e.to_string(),
        retryable: false,
    })?;
    Ok((dir, false))
}

#[cfg(windows)]
pub fn apply_window_theme<R: Runtime>(window: &tauri::WebviewWindow<R>, theme: &str) {
    let dark = match theme {
        "dark" => Some(true),
        "light" => Some(false),
        _ => None,
    };
    if window_vibrancy::apply_mica(window, dark).is_err() {
        let _ = window_vibrancy::apply_acrylic(window, None);
    }
}

#[cfg(not(windows))]
pub fn apply_window_theme<R: Runtime>(_window: &tauri::WebviewWindow<R>, _theme: &str) {}

pub struct ExportScratch {
    pub path: PathBuf,
    pub keep: bool,
}

impl Drop for ExportScratch {
    fn drop(&mut self) {
        if self.keep {
            return;
        }
        if let Err(error) = std::fs::remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%error, "Could not clean private export staging file");
        }
    }
}

pub fn prepare_export(controller: &GuiController, id: &str) -> Result<PathBuf, GuiError> {
    controller.ensure_idle()?;
    let root = controller.export_cache();
    std::fs::create_dir_all(&root).map_err(|e| GuiError {
        code: GuiErrorCode::Storage,
        message: e.to_string(),
        retryable: true,
    })?;
    let path = root.join(format!(
        "{}.export",
        hermod_gui_core::app::storage::new_id()
    ));
    let output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| GuiError {
            code: GuiErrorCode::Storage,
            message: e.to_string(),
            retryable: true,
        })?;
    let mut scratch = ExportScratch {
        path: path.clone(),
        keep: false,
    };
    let mut output = output;
    controller.export(id, &mut output)?;
    output.sync_all().map_err(|e| GuiError {
        code: GuiErrorCode::Storage,
        message: e.to_string(),
        retryable: true,
    })?;
    drop(output);
    scratch.keep = true;
    Ok(path)
}

pub fn release_private_file(root: &Path, path: &Path, export: bool) -> Result<(), GuiError> {
    let platform_error = |message: String| GuiError {
        code: GuiErrorCode::Internal,
        message,
        retryable: true,
    };
    let root = root
        .canonicalize()
        .map_err(|e| platform_error(e.to_string()))?;
    let parent = path
        .parent()
        .ok_or_else(|| platform_error("Invalid staging path".into()))?;
    if parent
        .canonicalize()
        .map_err(|e| platform_error(e.to_string()))?
        != root
    {
        return Err(platform_error(
            "Staging path is outside its private directory".into(),
        ));
    }
    if export {
        let id = path
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_suffix(".export"));
        if !id.is_some_and(|id| id.len() == 32 && id.bytes().all(|c| c.is_ascii_hexdigit())) {
            return Err(platform_error("Invalid export staging filename".into()));
        }
    }
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(platform_error(e.to_string())),
        Ok(metadata) if !metadata.file_type().is_file() => {
            return Err(platform_error("Staging path is not a regular file".into()));
        }
        Ok(_) => {}
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| platform_error(e.to_string()))?;
    if canonical.parent() != Some(root.as_path()) {
        return Err(platform_error(
            "Staging path resolves outside its private directory".into(),
        ));
    }
    std::fs::remove_file(path).map_err(|e| platform_error(e.to_string()))
}
