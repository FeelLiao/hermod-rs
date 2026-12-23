//! 应用状态：Rust 侧是唯一状态拥有者（设置、任务、收件箱、设备、颜色）。

use std::path::PathBuf;
use std::sync::Arc;

use hermod_core::contacts::Contacts;
use hermod_core::identity::Identity;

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
        Self {
            data_dir,
            settings: std::sync::Mutex::new(settings),
            identity,
            contacts,
            inbox,
            transfer: Arc::new(TransferManager::default()),
        }
    }

    /// 由当前信任设置构建 core Config；未信任任何服务器时报错。
    pub fn core_config(&self) -> Result<hermod_core::config::Config, String> {
        let settings = self
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        super::trust::build_config(&settings)
    }

    /// 当前网络/调优选项（每次任务开始时取快照；运行中修改只影响后续任务）。
    pub fn session_options(
        &self,
        offer: Option<hermod_core::transfer::TransferOffer>,
        sender: bool,
        multi_stream: bool,
    ) -> Result<hermod_core::session::SessionOptions, String> {
        use hermod_core::options::{Congestion, IpFamily, LinkProfile};

        let settings = self
            .settings
            .lock()
            .map_err(|_| "settings lock poisoned".to_string())?;
        let network = &settings.network;
        let (chunk, window, udp_buffer, slice_size, prefetch, keepalive, idle_timeout) =
            network.tuning();
        let mut options = if sender {
            hermod_core::session::SessionOptions::sender_default()
        } else {
            hermod_core::session::SessionOptions::receiver_default()
        };
        options.offer = offer;
        options.multi_stream_capable = multi_stream;
        options.family = match network.ip_family.as_str() {
            "v4" => IpFamily::V4,
            "v6" => IpFamily::V6,
            _ => IpFamily::Auto,
        };
        options.congestion = match network.congestion.as_str() {
            "bbr" => Congestion::Bbr,
            "cubic" => Congestion::Cubic,
            _ => Congestion::Auto,
        };
        options.profile = match network.profile.as_str() {
            "lan" => LinkProfile::Lan,
            "wan" => LinkProfile::Wan,
            _ => LinkProfile::Auto,
        };
        options.mtu = if network.mtu == "auto" {
            None
        } else {
            Some(network.mtu.parse::<usize>().map_err(|_| "invalid mtu")?)
        };
        options.tuning = hermod_core::options::TransferTuning {
            streams: if network.streams == "auto" {
                None
            } else {
                Some(
                    network
                        .streams
                        .parse::<usize>()
                        .map_err(|_| "invalid streams")?,
                )
            },
            chunk: chunk as usize,
            window,
            udp_buffer: udp_buffer as usize,
            slice_size,
            prefetch,
            keepalive,
            idle_timeout,
        };
        Ok(options)
    }
}
