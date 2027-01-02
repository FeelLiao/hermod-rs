//! 应用状态：Rust 侧是唯一状态拥有者（设置、任务、收件箱、设备、颜色）。

use std::path::PathBuf;
use std::sync::Arc;

use hermod_core::contacts::Contacts;
use hermod_core::identity::Identity;
use hermod_core::{config::Config, session::SessionOptions};

use super::settings::Settings;
use super::transfer::TransferManager;

/// Tauri managed state；所有字段仅 Rust 内部访问。
pub struct AppState {
    /// GUI 应用数据目录（settings.json / device-state / inbox / outgoing）。
    pub data_dir: PathBuf,
    pub settings: std::sync::Mutex<Settings>,
    /// 设备身份；密钥永远不离开 Rust。
    pub identity: Arc<Identity>,
    pub contacts: Contacts,
    pub inbox: super::inbox::Inbox,
    pub transfer: Arc<TransferManager>,
}

impl AppState {
    pub fn new(
        data_dir: PathBuf,
        settings: Settings,
        identity: Arc<Identity>,
        contacts: Contacts,
        inbox: super::inbox::Inbox,
    ) -> Self {
        #[cfg(target_os = "android")]
        let transfer = TransferManager::with_wait_marker(data_dir.join("interrupted-wait"));
        #[cfg(not(target_os = "android"))]
        let transfer = TransferManager::default();
        Self {
            data_dir,
            settings: std::sync::Mutex::new(settings),
            identity,
            contacts,
            inbox,
            transfer: Arc::new(transfer),
        }
    }

    /// 从同一份设置快照取得信任和传输选项，后续设置变更不影响本任务。
    pub fn transfer_snapshot(&self, sender: bool) -> Result<(Config, SessionOptions), String> {
        let settings = self
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?
            .clone();
        Ok((
            super::trust::build_config(&settings)?,
            settings.network.session_options(sender)?,
        ))
    }
}
