#[cfg(target_os = "android")]
mod android;
mod platform;

use hermod_core::config::Config;
use hermod_gui_core::gui_api::{
    ApiBootstrap, ApiSettings, GuiController, GuiDeviceDto, GuiError, GuiErrorCode, ReceivedDto,
    SelectionDto, StartRequest, TransferSnapshot,
};
#[cfg(target_os = "android")]
use std::sync::atomic::AtomicU64;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WindowEvent};
#[cfg(not(target_os = "android"))]
use tauri_plugin_dialog::DialogExt;

struct AppState {
    controller: Mutex<Option<Arc<GuiController>>>,
    support_root: Mutex<Option<PathBuf>>,
    is_packaged: AtomicBool,
    force_close: AtomicBool,
    stream_started: AtomicBool,
    #[cfg(target_os = "android")]
    op_seq: AtomicU64,
    staged_sources: Mutex<HashMap<String, Option<String>>>,
    #[cfg(target_os = "android")]
    pending_platform_op: Mutex<Option<String>>,
    service_op: Mutex<Option<String>>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            controller: Mutex::new(None),
            support_root: Mutex::new(None),
            is_packaged: AtomicBool::new(false),
            force_close: AtomicBool::new(false),
            stream_started: AtomicBool::new(false),
            #[cfg(target_os = "android")]
            op_seq: AtomicU64::new(0),
            staged_sources: Mutex::new(HashMap::new()),
            #[cfg(target_os = "android")]
            pending_platform_op: Mutex::new(None),
            service_op: Mutex::new(None),
        }
    }
}

impl AppState {
    #[cfg(target_os = "android")]
    fn next_op_id(&self) -> String {
        let seq = self.op_seq.fetch_add(1, Ordering::Relaxed) + 1;
        format!("op-{seq}")
    }

    fn controller(&self) -> Result<Arc<GuiController>, GuiError> {
        self.controller
            .lock()
            .map_err(|_| GuiError {
                code: GuiErrorCode::Internal,
                message: "Controller lock poisoned".into(),
                retryable: false,
            })?
            .clone()
            .ok_or_else(|| GuiError {
                code: GuiErrorCode::Internal,
                message: "GUI is not initialized".into(),
                retryable: true,
            })
    }
}

fn internal_err(message: impl Into<String>) -> GuiError {
    GuiError {
        code: GuiErrorCode::Internal,
        message: message.into(),
        retryable: true,
    }
}

fn release_source<R: Runtime>(
    app: &AppHandle<R>,
    state: &AppState,
    id: &str,
) -> Result<(), GuiError> {
    let entry = state
        .staged_sources
        .lock()
        .map_err(|_| internal_err("Source lock poisoned"))?
        .remove(id);
    let Some(maybe_path) = entry else {
        return Ok(());
    };
    match maybe_path {
        None => {
            #[cfg(windows)]
            if state.is_packaged.load(Ordering::Acquire) {
                if let Ok(gui) = state.controller() {
                    gui.ensure_idle()?;
                }
                let root = state
                    .support_root
                    .lock()
                    .map_err(|_| internal_err("Support root lock poisoned"))?
                    .clone();
                if let Some(root) = root {
                    let cache = root.join("authorized-sources");
                    let _ = cache;
                }
            }
            let _ = app;
        }
        Some(path) => {
            #[cfg(windows)]
            if state.is_packaged.load(Ordering::Acquire) {
                if let Ok(gui) = state.controller() {
                    gui.ensure_idle()?;
                }
                let root = state
                    .support_root
                    .lock()
                    .map_err(|_| internal_err("Support root lock poisoned"))?
                    .clone()
                    .ok_or_else(|| internal_err("Support root unavailable"))?;
                let cache = root.join("authorized-sources");
                platform::release_private_file(&cache, PathBuf::from(path).as_path(), false)?;
                return Ok(());
            }
            #[cfg(target_os = "android")]
            {
                let handle = app.state::<android::HermodPlatformHandle<R>>();
                let released = handle.release_staged_source(path)?;
                if !released {
                    return Err(GuiError {
                        code: GuiErrorCode::Storage,
                        message: "Cannot release private source staging.".into(),
                        retryable: false,
                    });
                }
            }
            #[cfg(all(not(windows), not(target_os = "android")))]
            let _ = (app, path);
        }
    }
    Ok(())
}

fn release_all_sources<R: Runtime>(app: &AppHandle<R>, state: &AppState) {
    let ids: Vec<String> = state
        .staged_sources
        .lock()
        .map(|map| map.keys().cloned().collect())
        .unwrap_or_default();
    for id in ids {
        let _ = release_source(app, state, &id);
    }
}

fn stop_android_service<R: Runtime>(_app: &AppHandle<R>, state: &AppState, reason: &str) {
    let op = state
        .service_op
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    #[cfg(target_os = "android")]
    if let Some(op_id) = op {
        let handle = _app.state::<android::HermodPlatformHandle<R>>();
        let _ = handle.stop_transfer_service(op_id, reason.to_string());
    }
    #[cfg(not(target_os = "android"))]
    let _ = (op, reason);
}

fn ensure_status_stream<R: Runtime>(app: &AppHandle<R>, controller: &GuiController) {
    let state = app.state::<AppState>();
    if state.stream_started.swap(true, Ordering::AcqRel) {
        return;
    }
    let Some(mut subscription) = controller.subscribe() else {
        state.stream_started.store(false, Ordering::Release);
        return;
    };
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let initial = subscription.current();
        let _ = app_handle.emit("transfer-status", &initial);
        while let Some(event) = subscription.next().await {
            if let Some(ref status) = event.status
                && status.done
            {
                let state = app_handle.state::<AppState>();
                let reason = if status.cancelled {
                    "cancelled"
                } else if status.error.is_some() {
                    "failed"
                } else {
                    "completed"
                };
                stop_android_service(&app_handle, &state, reason);
                release_all_sources(&app_handle, &state);
            }
            if app_handle.emit("transfer-status", &event).is_err() {
                break;
            }
        }
        app_handle
            .state::<AppState>()
            .stream_started
            .store(false, Ordering::Release);
    });
}

#[tauri::command]
async fn bootstrap<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<ApiBootstrap, GuiError> {
    let existing = state
        .controller
        .lock()
        .map_err(|_| internal_err("Lock poisoned"))?
        .clone();
    let (controller, is_packaged) = if let Some(existing) = existing {
        (existing, state.is_packaged.load(Ordering::Acquire))
    } else {
        let app_clone = app.clone();
        let (root, is_packaged) =
            tauri::async_runtime::spawn_blocking(move || platform::resolve_support_dir(&app_clone))
                .await
                .map_err(|e| internal_err(e.to_string()))??;
        let root_for_engine = root.clone();
        let instance = tauri::async_runtime::spawn_blocking(move || {
            match GuiController::new(root_for_engine.clone(), Config::default()) {
                Ok(instance) => Ok(Arc::new(instance)),
                Err(error) => {
                    let _ =
                        std::fs::write(root_for_engine.join("startup-error.txt"), &error.message);
                    Err(error)
                }
            }
        })
        .await
        .map_err(|e| internal_err(e.to_string()))??;
        *state
            .support_root
            .lock()
            .map_err(|_| internal_err("Support root lock poisoned"))? = Some(root);
        state.is_packaged.store(is_packaged, Ordering::Release);
        let mut slot = state
            .controller
            .lock()
            .map_err(|_| internal_err("Controller lock poisoned"))?;
        if let Some(already) = slot.as_ref() {
            (already.clone(), is_packaged)
        } else {
            *slot = Some(instance.clone());
            (instance, is_packaged)
        }
    };
    ensure_status_stream(&app, &controller);
    let data = ApiBootstrap::from_engine(&controller.bootstrap(), is_packaged);
    if let Some(window) = app.get_webview_window("main") {
        platform::apply_window_theme(&window, &data.settings.theme);
    }
    Ok(data)
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> Result<Option<TransferSnapshot>, GuiError> {
    Ok(state.controller()?.status())
}

#[tauri::command]
async fn choose_source<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<Option<SelectionDto>, GuiError> {
    let controller = state.controller()?;
    controller.ensure_idle()?;
    let previous: Vec<String> = state
        .staged_sources
        .lock()
        .map_err(|_| internal_err("Source lock poisoned"))?
        .keys()
        .cloned()
        .collect();
    let is_packaged = state.is_packaged.load(Ordering::Acquire);

    let result: Option<(SelectionDto, Option<String>)> = if cfg!(target_os = "android") {
        #[cfg(target_os = "android")]
        {
            let op_id = state.next_op_id();
            *state
                .pending_platform_op
                .lock()
                .map_err(|_| internal_err("Op lock poisoned"))? = Some(op_id.clone());
            let app_clone = app.clone();
            let op_clone = op_id.clone();
            let picked = tauri::async_runtime::spawn_blocking(move || {
                let handle = app_clone.state::<android::HermodPlatformHandle<R>>();
                handle.pick_source(op_clone)
            })
            .await
            .map_err(|e| internal_err(e.to_string()))?;
            {
                let mut pending = state
                    .pending_platform_op
                    .lock()
                    .map_err(|_| internal_err("Op lock poisoned"))?;
                if pending.as_deref() == Some(op_id.as_str()) {
                    *pending = None;
                }
            }
            let Some(picked) = picked? else {
                return Ok(None);
            };
            let path_clone = picked.path.clone();
            let name_clone = picked.name.clone();
            let ctrl_clone = controller.clone();
            let selection = tauri::async_runtime::spawn_blocking(move || {
                ctrl_clone.select_file_named(PathBuf::from(&path_clone).as_path(), name_clone)
            })
            .await
            .map_err(|e| internal_err(e.to_string()))?;
            match selection {
                Ok(sel) => Some((sel, Some(picked.path))),
                Err(err) => {
                    let app_clone = app.clone();
                    let path_rel = picked.path;
                    let _ = tauri::async_runtime::spawn_blocking(move || {
                        let handle = app_clone.state::<android::HermodPlatformHandle<R>>();
                        let _ = handle.release_staged_source(path_rel);
                    })
                    .await;
                    return Err(err);
                }
            }
        }
        #[cfg(not(target_os = "android"))]
        None
    } else if cfg!(windows) && is_packaged {
        #[cfg(windows)]
        {
            let window = app
                .get_webview_window("main")
                .ok_or_else(|| internal_err("Main window unavailable"))?;
            let hwnd = window.hwnd().map_err(|e| internal_err(e.to_string()))?;
            let hwnd_u64 = hwnd.0 as usize as u64;
            let root = state
                .support_root
                .lock()
                .map_err(|_| internal_err("Support root lock poisoned"))?
                .clone()
                .ok_or_else(|| internal_err("Support root unavailable"))?;
            let cache = root.join("authorized-sources");
            let ctrl_clone = controller.clone();
            tauri::async_runtime::spawn_blocking(
                move || -> Result<Option<(SelectionDto, Option<String>)>, GuiError> {
                    std::fs::create_dir_all(&cache).map_err(|e| internal_err(e.to_string()))?;
                    let Some(auth) =
                        hermod_gui_core::windows::files::pick_to_private(hwnd_u64, cache.clone())
                            .map_err(internal_err)?
                    else {
                        return Ok(None);
                    };
                    let staged_str = auth.path.to_string_lossy().into_owned();
                    match ctrl_clone.select_file_named(&auth.path, auth.name) {
                        Ok(sel) => Ok(Some((sel, Some(staged_str)))),
                        Err(err) => {
                            let _ = platform::release_private_file(&cache, &auth.path, false);
                            Err(err)
                        }
                    }
                },
            )
            .await
            .map_err(|e| internal_err(e.to_string()))??
        }
        #[cfg(not(windows))]
        None
    } else {
        #[cfg(not(target_os = "android"))]
        {
            let app_clone = app.clone();
            let picked = tauri::async_runtime::spawn_blocking(move || {
                app_clone.dialog().file().blocking_pick_file()
            })
            .await
            .map_err(|e| internal_err(e.to_string()))?;
            let Some(file_path) = picked else {
                return Ok(None);
            };
            let path = file_path.into_path().map_err(|e| GuiError {
                code: GuiErrorCode::Storage,
                message: e.to_string(),
                retryable: false,
            })?;
            let ctrl_clone = controller.clone();
            let sel = tauri::async_runtime::spawn_blocking(move || ctrl_clone.select_file(&path))
                .await
                .map_err(|e| internal_err(e.to_string()))??;
            Some((sel, None))
        }
        #[cfg(target_os = "android")]
        None
    };

    let Some((selection, staged_path)) = result else {
        return Ok(None);
    };

    state
        .staged_sources
        .lock()
        .map_err(|_| internal_err("Source lock poisoned"))?
        .insert(selection.id.clone(), staged_path);
    for old_id in previous {
        let _ = release_source(&app, &state, &old_id);
    }
    Ok(Some(selection))
}

#[tauri::command]
async fn start_transfer<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    request: StartRequest,
) -> Result<(), GuiError> {
    let controller = state.controller()?;
    #[cfg(target_os = "android")]
    {
        let op_id = state.next_op_id();
        *state
            .service_op
            .lock()
            .map_err(|_| internal_err("Service lock poisoned"))? = Some(op_id.clone());
        *state
            .pending_platform_op
            .lock()
            .map_err(|_| internal_err("Op lock poisoned"))? = Some(op_id.clone());
        let app_clone = app.clone();
        let op_clone = op_id.clone();
        let started = tauri::async_runtime::spawn_blocking(move || {
            let handle = app_clone.state::<android::HermodPlatformHandle<R>>();
            handle.start_transfer_service(op_clone)
        })
        .await
        .map_err(|e| internal_err(e.to_string()))?;
        {
            let mut pending = state
                .pending_platform_op
                .lock()
                .map_err(|_| internal_err("Op lock poisoned"))?;
            if pending.as_deref() == Some(op_id.as_str()) {
                *pending = None;
            }
        }
        match started {
            Ok(true) => {}
            _ => {
                stop_android_service(&app, &state, "failed");
                return Err(GuiError {
                    code: GuiErrorCode::PermissionDenied,
                    message: "Cannot start transfer service.".into(),
                    retryable: true,
                });
            }
        }
    }

    let result = tauri::async_runtime::spawn_blocking(move || controller.start(request))
        .await
        .map_err(|e| internal_err(e.to_string()))?;
    if let Err(err) = result {
        stop_android_service(&app, &state, "failed");
        return Err(err);
    }
    Ok(())
}

#[tauri::command]
async fn cancel_transfer<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<(), GuiError> {
    #[cfg(windows)]
    if state.is_packaged.load(Ordering::Acquire)
        && hermod_gui_core::windows::files::cancel_file_operation()
    {
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        let pending = state
            .pending_platform_op
            .lock()
            .map_err(|_| internal_err("Op lock poisoned"))?
            .clone();
        if let Some(op_id) = pending {
            let app_clone = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let handle = app_clone.state::<android::HermodPlatformHandle<R>>();
                let _ = handle.cancel_platform_operation(op_id);
            })
            .await;
        }
    }
    let _ = app;
    if let Ok(controller) = state.controller() {
        controller.cancel();
    }
    Ok(())
}

#[tauri::command]
async fn cancel_file_operation<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<(), GuiError> {
    cancel_transfer(app, state).await
}

#[tauri::command]
async fn list_devices(state: State<'_, AppState>) -> Result<Vec<GuiDeviceDto>, GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.devices())
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

#[tauri::command]
async fn rename_device(
    state: State<'_, AppState>,
    device_id: String,
    name: String,
) -> Result<(), GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.rename_device(&device_id, &name))
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

#[tauri::command]
async fn remove_device(state: State<'_, AppState>, device_id: String) -> Result<(), GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.remove_device(&device_id))
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

#[tauri::command]
async fn list_inbox(state: State<'_, AppState>) -> Result<Vec<ReceivedDto>, GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.list_received())
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

/// 系统目录选择器；Android 无对应能力，恒返回 None。
#[cfg(target_os = "android")]
async fn pick_folder_blocking<R: Runtime>(_app: AppHandle<R>) -> Result<Option<String>, GuiError> {
    let _ = _app;
    Ok(None)
}

#[cfg(not(target_os = "android"))]
async fn pick_folder_blocking<R: Runtime>(app: AppHandle<R>) -> Result<Option<String>, GuiError> {
    let picked =
        tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
            .await
            .map_err(|e| internal_err(e.to_string()))?;
    match picked {
        Some(dir) => {
            let path = dir.into_path().map_err(|e| GuiError {
                code: GuiErrorCode::Storage,
                message: e.to_string(),
                retryable: false,
            })?;
            Ok(Some(path.to_string_lossy().into_owned()))
        }
        None => Ok(None),
    }
}

/// 选择默认导出目录并持久化为设置里的 destination；取消返回 None。
#[tauri::command]
async fn choose_destination<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<Option<String>, GuiError> {
    let controller = state.controller()?;
    let Some(destination) = pick_folder_blocking(app).await? else {
        return Ok(None);
    };
    let destination_clone = destination.clone();
    tauri::async_runtime::spawn_blocking(move || {
        controller.set_destination(Some(destination_clone))
    })
    .await
    .map_err(|e| internal_err(e.to_string()))??;
    Ok(Some(destination))
}

/// 清除默认导出目录。
#[tauri::command]
async fn clear_destination(state: State<'_, AppState>) -> Result<(), GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.set_destination(None))
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

#[tauri::command]
async fn export_received<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    id: String,
) -> Result<bool, GuiError> {
    let controller = state.controller()?;
    let is_packaged = state.is_packaged.load(Ordering::Acquire);
    let item = {
        let ctrl = controller.clone();
        let id_clone = id.clone();
        tauri::async_runtime::spawn_blocking(move || ctrl.received(&id_clone))
            .await
            .map_err(|e| internal_err(e.to_string()))??
    };

    if cfg!(target_os = "android") {
        #[cfg(target_os = "android")]
        {
            let ctrl_clone = controller.clone();
            let id_clone = id.clone();
            let staged = tauri::async_runtime::spawn_blocking(move || {
                platform::prepare_export(&ctrl_clone, &id_clone)
            })
            .await
            .map_err(|e| internal_err(e.to_string()))??;
            let _scratch = platform::ExportScratch {
                path: staged.clone(),
                keep: false,
            };
            let op_id = state.next_op_id();
            *state
                .pending_platform_op
                .lock()
                .map_err(|_| internal_err("Op lock poisoned"))? = Some(op_id.clone());
            let app_clone = app.clone();
            let op_clone = op_id.clone();
            let source_str = staged.to_string_lossy().into_owned();
            let name = item.name;
            let exported = tauri::async_runtime::spawn_blocking(move || {
                let handle = app_clone.state::<android::HermodPlatformHandle<R>>();
                handle.export_file(op_clone, source_str, name)
            })
            .await
            .map_err(|e| internal_err(e.to_string()))?;
            let mut pending = state
                .pending_platform_op
                .lock()
                .map_err(|_| internal_err("Op lock poisoned"))?;
            if pending.as_deref() == Some(op_id.as_str()) {
                *pending = None;
            }
            return exported;
        }
        #[cfg(not(target_os = "android"))]
        return Ok(false);
    }

    if cfg!(windows) && is_packaged {
        #[cfg(windows)]
        {
            let window = app
                .get_webview_window("main")
                .ok_or_else(|| internal_err("Main window unavailable"))?;
            let hwnd = window.hwnd().map_err(|e| internal_err(e.to_string()))?;
            let hwnd_u64 = hwnd.0 as usize as u64;
            let ctrl_clone = controller.clone();
            return tauri::async_runtime::spawn_blocking(move || {
                let staged = platform::prepare_export(&ctrl_clone, &id)?;
                let _scratch = platform::ExportScratch {
                    path: staged.clone(),
                    keep: false,
                };
                hermod_gui_core::windows::files::export_from_private(hwnd_u64, staged, item.name)
                    .map_err(internal_err)
            })
            .await
            .map_err(|e| internal_err(e.to_string()))?;
        }
        #[cfg(not(windows))]
        return Ok(false);
    }

    #[cfg(not(target_os = "android"))]
    {
        let app_clone = app.clone();
        let file_name = item.name.clone();
        // 预填设置里保存的默认导出目录（如有）。
        let ctrl_dir = controller.clone();
        let default_dir =
            tauri::async_runtime::spawn_blocking(move || ctrl_dir.transfer_destination())
                .await
                .map_err(|e| internal_err(e.to_string()))?;
        let dest = tauri::async_runtime::spawn_blocking(move || {
            let mut dialog = app_clone.dialog().file().set_file_name(&file_name);
            if let Some(dir) = default_dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.blocking_save_file()
        })
        .await
        .map_err(|e| internal_err(e.to_string()))?;
        let Some(dest_path) = dest else {
            return Ok(false);
        };
        let path = dest_path.into_path().map_err(|e| GuiError {
            code: GuiErrorCode::Storage,
            message: e.to_string(),
            retryable: false,
        })?;
        tauri::async_runtime::spawn_blocking(move || controller.export_path(&id, &path, true))
            .await
            .map_err(|e| internal_err(e.to_string()))??;
        Ok(true)
    }
    #[cfg(target_os = "android")]
    Ok(false)
}

#[tauri::command]
async fn remove_received(state: State<'_, AppState>, id: String) -> Result<(), GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.remove_received(&id))
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

#[tauri::command]
async fn probe_server(state: State<'_, AppState>, server: String) -> Result<String, GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.probe_server(&server))
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

#[tauri::command]
async fn trust_server(
    state: State<'_, AppState>,
    server: String,
    fingerprint: String,
) -> Result<(), GuiError> {
    let controller = state.controller()?;
    tauri::async_runtime::spawn_blocking(move || controller.trust_server(&server, &fingerprint))
        .await
        .map_err(|e| internal_err(e.to_string()))?
}

#[tauri::command]
async fn save_settings<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    settings: ApiSettings,
) -> Result<(), GuiError> {
    let controller = state.controller()?;
    let theme = settings.theme.clone();
    let engine_settings = settings.to_engine()?;
    tauri::async_runtime::spawn_blocking(move || controller.save_settings(engine_settings))
        .await
        .map_err(|e| internal_err(e.to_string()))??;
    if let Some(window) = app.get_webview_window("main") {
        platform::apply_window_theme(&window, &theme);
    }
    Ok(())
}

#[tauri::command]
fn get_logs(state: State<'_, AppState>) -> Result<Vec<String>, GuiError> {
    Ok(state.controller()?.logs())
}

#[tauri::command]
fn sync_window_theme<R: Runtime>(app: AppHandle<R>, theme: String) {
    if let Some(window) = app.get_webview_window("main") {
        platform::apply_window_theme(&window, &theme);
    }
}

#[tauri::command]
async fn confirm_close<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
) -> Result<(), GuiError> {
    state.force_close.store(true, Ordering::Release);
    if let Ok(controller) = state.controller() {
        let _ = tauri::async_runtime::spawn_blocking(move || controller.shutdown()).await;
    }
    stop_android_service(&app, &state, "cancelled");
    release_all_sources(&app, &state);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.close();
    }
    Ok(())
}

#[tauri::command]
fn is_android_platform() -> bool {
    cfg!(target_os = "android")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init());

    #[cfg(target_os = "android")]
    let builder = builder.plugin(android::init());

    builder
        .setup(|app| {
            #[cfg(windows)]
            {
                if let Some(config) = app.config().app.windows.first() {
                    let mut builder =
                        tauri::WebviewWindowBuilder::from_config(app.handle(), config)?;
                    if let Ok(Some(local_folder)) =
                        hermod_gui_core::windows::files::packaged_support_directory()
                    {
                        builder = builder.data_directory(local_folder.join("EBWebView"));
                    }
                    let window = builder.build()?;
                    platform::apply_window_theme(&window, "system");
                }
            }
            #[cfg(not(windows))]
            if let Some(window) = app.get_webview_window("main") {
                platform::apply_window_theme(&window, "system");
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let app = window.app_handle();
                let state = app.state::<AppState>();
                if state.force_close.load(Ordering::Acquire) {
                    return;
                }
                if let Ok(controller) = state.controller() {
                    if controller.status().is_some_and(|s| !s.done) {
                        api.prevent_close();
                        let _ = window.emit("close-requested", ());
                        return;
                    }
                    state.force_close.store(true, Ordering::Release);
                    let _ = controller.shutdown();
                    stop_android_service(app, &state, "cancelled");
                    release_all_sources(app, &state);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            get_status,
            choose_source,
            start_transfer,
            cancel_transfer,
            cancel_file_operation,
            list_devices,
            rename_device,
            remove_device,
            list_inbox,
            choose_destination,
            clear_destination,
            export_received,
            remove_received,
            probe_server,
            trust_server,
            save_settings,
            get_logs,
            sync_window_theme,
            confirm_close,
            is_android_platform,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hermod");
}
