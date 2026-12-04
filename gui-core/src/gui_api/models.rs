//! GUI 稳定数据模型；不暴露传输实现或私有存储路径。
use crate::app::{Bootstrap, Selection, Settings, Status, storage::Received};
use serde::{Deserialize, Serialize};

pub use crate::app::storage::Received as InboxItem;
pub use crate::app::worker::TransferPhase;
pub use crate::app::{
    Bootstrap as LegacyBootstrap, Selection as SourceSelection, Settings as GuiSettings,
};

/// GUI 可用于恢复页面状态的类型化任务快照。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferSnapshot {
    pub phase: TransferPhase,
    pub phase_message: String,
    pub code: Option<String>,
    pub bytes: u64,
    pub total: Option<u64>,
    pub elapsed: f64,
    pub done: bool,
    pub cancelled: bool,
    pub error: Option<String>,
    pub digest: Option<String>,
    pub rtt_ms: Option<f64>,
    /// 平滑瞬时速率（字节/秒）；仅发送/接收阶段有值。
    pub rate_bps: Option<f64>,
    pub transport: Option<String>,
    pub received_id: Option<String>,
}

impl TransferSnapshot {
    pub(crate) fn from_parts(phase: TransferPhase, status: Status) -> Self {
        Self {
            phase,
            phase_message: status.phase,
            code: status.code,
            bytes: status.bytes,
            total: status.total,
            elapsed: status.elapsed,
            done: status.done,
            cancelled: status.cancelled,
            error: status.error,
            digest: status.digest,
            rtt_ms: status.rtt_ms,
            rate_bps: status.rate_bps,
            transport: status.transport,
            received_id: status.received_id,
        }
    }
}

/// 启动传输时恰好设置一个字段。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct StartRequest {
    pub source_id: Option<String>,
    pub code: Option<String>,
    /// 已确认配对的规范设备 ID；不接受未经认证的新设备。
    pub from_device: Option<String>,
    pub pair: bool,
    /// 兼容旧绑定；GUI 始终拒绝文本，CLI 使用 Engine::start。
    pub text: Option<String>,
}
impl Default for StartRequest {
    fn default() -> Self {
        Self {
            source_id: None,
            code: None,
            from_device: None,
            pair: true,
            text: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferEvent {
    pub sequence: u64,
    pub status: Option<TransferSnapshot>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuiDeviceDto {
    pub device_id: String,
    pub name: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiConnection {
    pub transport: String,
    pub mtu: String,
    pub congestion: String,
    pub profile: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiSettings {
    pub version: u8,
    pub connection: ApiConnection,
    pub tuning: crate::app::tuning::TuningSettings,
    pub receive_transport: String,
    pub ip_family: String,
    pub server: String,
    pub words: u8,
    pub verbose: String,
    pub quiet: bool,
    pub theme: String,
    pub language: String,
    pub destination: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiBootstrap {
    pub device_id: String,
    pub version: String,
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
    pub platform: String,
    pub settings_saved: bool,
    pub is_packaged: bool,
    pub settings: ApiSettings,
}

impl ApiConnection {
    pub fn from_engine(connection: &hermod_core::options::ConnectionSettings) -> Self {
        use hermod_core::options::Congestion;
        Self {
            transport: connection.transport.clone(),
            mtu: connection.mtu.to_string(),
            congestion: match connection.congestion {
                Congestion::Auto => "auto",
                Congestion::Bbr => "bbr",
                Congestion::Cubic => "cubic",
                Congestion::Reno => "reno",
                Congestion::Newreno => "newreno",
            }
            .into(),
            profile: connection.profile.to_string(),
        }
    }

    pub fn to_engine(
        &self,
    ) -> Result<hermod_core::options::ConnectionSettings, super::error::GuiError> {
        use super::error::{GuiError, GuiErrorCode};
        use hermod_core::options::{Congestion, ConnectionSettings, LinkProfile, Mtu};

        let mtu = if self.mtu.trim().eq_ignore_ascii_case("auto") {
            Mtu::Auto
        } else {
            Mtu::Value(self.mtu.trim().parse::<u16>().map_err(|_| GuiError {
                code: GuiErrorCode::InvalidInput,
                message: "MTU must be auto or an integer".into(),
                retryable: false,
            })?)
        };
        let congestion = match self.congestion.trim().to_ascii_lowercase().as_str() {
            "auto" => Congestion::Auto,
            "bbr" => Congestion::Bbr,
            "cubic" => Congestion::Cubic,
            "reno" => Congestion::Reno,
            "newreno" => Congestion::Newreno,
            _ => {
                return Err(GuiError {
                    code: GuiErrorCode::InvalidInput,
                    message: "Choose auto, bbr, cubic, reno or newreno".into(),
                    retryable: false,
                });
            }
        };
        let profile = self
            .profile
            .trim()
            .parse::<LinkProfile>()
            .map_err(|_| GuiError {
                code: GuiErrorCode::InvalidInput,
                message: "Profile must be auto, lan or wan".into(),
                retryable: false,
            })?;
        Ok(ConnectionSettings {
            transport: self.transport.clone(),
            mtu,
            congestion,
            profile,
        })
    }
}

impl ApiSettings {
    pub fn from_engine(settings: &crate::app::Settings) -> Self {
        Self {
            version: settings.version,
            connection: ApiConnection::from_engine(&settings.connection),
            tuning: settings.tuning.clone(),
            receive_transport: settings.receive_transport.clone(),
            ip_family: settings.ip_family.clone(),
            server: settings.server.clone(),
            words: settings.words,
            verbose: settings.verbose.clone(),
            quiet: settings.quiet,
            theme: settings.theme.clone(),
            language: settings.language.clone(),
            destination: settings.destination.clone(),
        }
    }

    pub fn to_engine(&self) -> Result<crate::app::Settings, super::error::GuiError> {
        use super::error::GuiError;
        let settings = crate::app::Settings {
            version: self.version,
            connection: self.connection.to_engine()?,
            tuning: self.tuning.clone(),
            receive_transport: self.receive_transport.clone(),
            ip_family: self.ip_family.clone(),
            server: self.server.clone(),
            words: self.words,
            verbose: self.verbose.clone(),
            quiet: self.quiet,
            theme: self.theme.clone(),
            language: self.language.clone(),
            destination: self.destination.clone(),
        };
        settings.validate().map_err(GuiError::from_message)?;
        Ok(settings)
    }
}

impl ApiBootstrap {
    pub fn from_engine(engine: &Bootstrap, is_packaged: bool) -> Self {
        Self {
            device_id: engine.device_id.clone(),
            version: engine.version.clone(),
            ipv4: engine.ipv4.clone(),
            ipv6: engine.ipv6.clone(),
            platform: engine.platform.clone(),
            settings_saved: engine.settings_saved,
            is_packaged,
            settings: ApiSettings::from_engine(&engine.settings),
        }
    }
}

// 保留显式别名，桥接代码无需依赖 app 模块路径。
pub type BootstrapDto = Bootstrap;
pub type SettingsDto = Settings;
pub type SelectionDto = Selection;
pub type ReceivedDto = Received;
