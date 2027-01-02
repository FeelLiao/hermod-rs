//! GUI 设置：版本化 JSON、原子替换；不读取 CLI 的 config.yaml，不迁移旧数据。
//!
//! 数据布局：settings.json 含服务器信任与
//! 偏好/调优；设备身份/联系人/收件箱由各自目录管理，恢复默认只重置本文件。

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use hermod_core::TransportKind;
#[cfg(test)]
use hermod_core::config::DEFAULT_SERVER_FINGERPRINT;
use hermod_core::config::{DEFAULT_SERVER_URL, is_previous_default};
use hermod_core::options::{IpFamily, Mtu, TransferTuning};
use hermod_core::session::SessionOptions;

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustSettings {
    /// 规范化后的服务器 URL；None = 尚未信任任何服务器。
    #[serde(default)]
    pub server: Option<String>,
    /// 64 位小写十六进制 SPKI 指纹。
    #[serde(default)]
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkSettings {
    /// auto | v4 | v6
    pub ip_family: String,
    /// auto | 1200..=1452 (QUIC UDP payload cap in bytes)
    pub mtu: String,
    /// auto | bbr | cubic | newreno
    pub congestion: String,
    /// auto | lan | wan
    pub profile: String,
    /// auto | 1..=8
    pub streams: String,
    pub chunk: u64,
    pub window: u64,
    pub udp_buffer: u64,
    pub slice_size: u64,
    pub prefetch: u64,
    /// 秒
    pub keepalive_secs: u64,
    /// 秒
    pub idle_timeout_secs: u64,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        let defaults = TransferTuning::default();
        Self {
            ip_family: "auto".into(),
            mtu: "auto".into(),
            congestion: "bbr".into(),
            profile: "auto".into(),
            streams: "auto".into(),
            chunk: defaults.chunk as u64,
            window: defaults.window,
            udp_buffer: defaults.udp_buffer as u64,
            slice_size: defaults.slice_size,
            prefetch: defaults.prefetch as u64,
            keepalive_secs: defaults.keepalive.as_secs(),
            idle_timeout_secs: defaults.idle_timeout.as_secs(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default)]
    pub log_level: super::logs::LogLevel,
    #[serde(default)]
    pub reduce_motion: bool,
    #[serde(default)]
    pub hide_network: bool,
    #[serde(default)]
    pub quiet: bool,
    #[serde(default)]
    pub export_directory: Option<PathBuf>,
    #[serde(default)]
    pub trust: TrustSettings,
    /// None = 跟随系统；"zh-CN" | "en" = 手动覆盖并持久化。
    #[serde(default)]
    pub locale: Option<String>,
    #[serde(default)]
    pub network: NetworkSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            theme: ThemePreference::System,
            log_level: super::logs::LogLevel::default(),
            reduce_motion: false,
            hide_network: false,
            quiet: false,
            export_directory: None,
            trust: TrustSettings {
                server: Some(DEFAULT_SERVER_URL.to_string()),
                fingerprint: None,
            },
            locale: None,
            network: NetworkSettings::default(),
        }
    }
}

impl Settings {
    /// 加载或创建默认；不迁移旧版本数据（版本不匹配直接报错，由上层决定）。
    pub fn load_or_default(path: &Path) -> Result<Self, String> {
        match std::fs::read(path) {
            Ok(bytes) => {
                let mut settings: Settings = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("invalid settings.json: {e}"))?;
                if settings.version != SETTINGS_VERSION {
                    return Err(format!(
                        "unsupported settings version {} (expected {SETTINGS_VERSION})",
                        settings.version
                    ));
                }
                // 缺省字段兜底（旧文件可能缺新字段）。
                if settings.trust.server.is_none() && settings.trust.fingerprint.is_none() {
                    settings.trust = Settings::default().trust;
                } else if let (Some(server), Some(pin)) = (
                    settings.trust.server.as_deref(),
                    settings.trust.fingerprint.as_deref(),
                ) && is_previous_default(server, pin)
                {
                    settings.trust = Settings::default().trust;
                }
                Ok(settings)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let settings = Settings::default();
                settings.save(path)?;
                Ok(settings)
            }
            Err(error) => Err(format!("read settings.json: {error}")),
        }
    }

    /// 原子替换：写临时文件 → rename。
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        atomic_write(path, &bytes)
    }
}

/// 跨平台原子写入：同目录临时文件 + flush + rename。
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    let mut rnd = [0u8; 8];
    {
        use rand_core::Rng;
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        rng.fill_bytes(&mut rnd);
    }
    let tmp = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        u64::from_le_bytes(rnd)
    ));
    {
        let mut file = std::fs::File::create(&tmp).map_err(|e| format!("create tmp: {e}"))?;
        file.write_all(bytes)
            .map_err(|e| format!("write tmp: {e}"))?;
        file.sync_all().map_err(|e| format!("sync tmp: {e}"))?;
    }
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("rename {}: {e}", path.display())
    })
}

/// 校验网络设置并映射为 core 侧值；非法值直接报错，不静默忽略。
impl NetworkSettings {
    pub(crate) fn validate(&self) -> Result<(), String> {
        self.session_options(true).map(|_| ())
    }

    pub(crate) fn family(&self) -> Result<IpFamily, String> {
        match self.ip_family.to_ascii_lowercase().as_str() {
            "auto" => Ok(IpFamily::Auto),
            "v4" => Ok(IpFamily::V4),
            "v6" => Ok(IpFamily::V6),
            _ => Err("IP family must be auto, v4 or v6".into()),
        }
    }

    /// 保存与任务启动共用同一条转换路径，QUIC 的限制交给 core 校验。
    pub(crate) fn session_options(&self, sender: bool) -> Result<SessionOptions, String> {
        let streams = if self.streams.eq_ignore_ascii_case("auto") {
            None
        } else {
            Some(
                self.streams
                    .parse()
                    .map_err(|_| "streams must be auto or 1..=8")?,
            )
        };
        let options = SessionOptions {
            transport: sender.then_some(TransportKind::Quic),
            // GUI 仅发送可随机访问的普通文件，接收端选择流计划。
            multi_stream_capable: sender,
            family: self.family()?,
            mtu: match self.mtu.parse::<Mtu>()? {
                Mtu::Auto => None,
                Mtu::Value(value) => Some(usize::from(value)),
            },
            congestion: self.congestion.parse()?,
            profile: self.profile.parse()?,
            tuning: TransferTuning {
                streams,
                chunk: self.chunk.try_into().map_err(|_| "chunk too large")?,
                window: self.window,
                udp_buffer: self
                    .udp_buffer
                    .try_into()
                    .map_err(|_| "udp-buffer too large")?,
                slice_size: self.slice_size,
                prefetch: self.prefetch.try_into().map_err(|_| "prefetch too large")?,
                keepalive: Duration::from_secs(self.keepalive_secs),
                idle_timeout: Duration::from_secs(self.idle_timeout_secs),
            },
            ..SessionOptions::default()
        };
        options.validate_for(TransportKind::Quic)?;
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hermod_core::options::{Congestion, LinkProfile};

    #[test]
    fn rename_requires_both_the_builtin_server_and_pin() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.json");
        let previous = "wss://oracle.stariverfeel.eu.org:4376";
        let mut settings = Settings {
            hide_network: true,
            ..Settings::default()
        };
        settings.trust.server = Some(previous.into());
        settings.trust.fingerprint = Some(DEFAULT_SERVER_FINGERPRINT.into());
        settings.save(&path).unwrap();
        let renamed = Settings::load_or_default(&path).unwrap();
        assert_eq!(renamed.trust.server.as_deref(), Some(DEFAULT_SERVER_URL));
        assert!(renamed.hide_network);
        assert_eq!(renamed.trust.fingerprint, None);
        for (server, pin) in [
            (previous, Some("ab".repeat(32))),
            (previous, None),
            (
                "wss://own.example:4376",
                Some(DEFAULT_SERVER_FINGERPRINT.into()),
            ),
        ] {
            settings.trust.server = Some(server.into());
            settings.trust.fingerprint = pin;
            settings.save(&path).unwrap();
            assert_eq!(Settings::load_or_default(&path).unwrap(), settings);
        }
    }

    #[test]
    fn partial_network_settings_inherit_cli_defaults() {
        let network: NetworkSettings = serde_json::from_str(r#"{"ipFamily":"v4"}"#).unwrap();
        let options = network.session_options(false).unwrap();
        assert_eq!(options.family, IpFamily::V4);
        assert_eq!(options.tuning, TransferTuning::default());
        assert_eq!(options.congestion, Congestion::Bbr);
        assert_eq!(options.profile, LinkProfile::Auto);
        assert_eq!(options.mtu, None);
    }

    #[test]
    fn maps_all_network_options_for_sender_and_receiver() {
        let network: NetworkSettings = serde_json::from_str(
            r#"{
            "ipFamily":"v6", "mtu":"1280", "congestion":"NewReno", "profile":"LAN",
            "streams":"8", "chunk":262144, "window":8388608, "udpBuffer":1048576,
            "sliceSize":8388608, "prefetch":4, "keepaliveSecs":0, "idleTimeoutSecs":10
        }"#,
        )
        .unwrap();
        for sender in [true, false] {
            let options = network.session_options(sender).unwrap();
            assert_eq!(options.family, IpFamily::V6);
            assert_eq!(options.transport, sender.then_some(TransportKind::Quic));
            assert_eq!(options.multi_stream_capable, sender);
            assert_eq!(options.mtu, Some(1280));
            assert_eq!(options.congestion, Congestion::Newreno);
            assert_eq!(options.profile, LinkProfile::Lan);
            assert_eq!(
                options.tuning,
                TransferTuning {
                    streams: Some(8),
                    chunk: 256 * 1024,
                    window: 8 * 1024 * 1024,
                    udp_buffer: 1024 * 1024,
                    slice_size: 8 * 1024 * 1024,
                    prefetch: 4,
                    keepalive: Duration::ZERO,
                    idle_timeout: Duration::from_secs(10),
                }
            );
        }
    }

    #[test]
    fn validates_quic_limits_before_connecting() {
        for mtu in ["1200", "1452", "auto"] {
            assert!(
                NetworkSettings {
                    mtu: mtu.into(),
                    ..Default::default()
                }
                .validate()
                .is_ok()
            );
        }
        for invalid in [
            r#"{"mtu":"1199"}"#,
            r#"{"mtu":"1453"}"#,
            r#"{"congestion":"reno"}"#,
            r#"{"ipFamily":"unknown"}"#,
            r#"{"profile":"unknown"}"#,
            r#"{"streams":"0"}"#,
            r#"{"keepaliveSecs":30,"idleTimeoutSecs":30}"#,
            r#"{"prefetch":18446744073709551615}"#,
        ] {
            let network: NetworkSettings = serde_json::from_str(invalid).unwrap();
            assert!(network.validate().is_err(), "{invalid}");
            assert!(network.session_options(false).is_err(), "{invalid}");
        }
    }

    #[test]
    fn roundtrip_and_defaults() {
        let settings = Settings::default();
        let json = serde_json::to_string(&settings).unwrap();
        let parsed: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, settings);
        assert!(parsed.trust.server.is_some());
        assert!(parsed.trust.fingerprint.is_none());
    }

    #[test]
    fn validates_network() {
        let mut settings = Settings::default();
        assert!(settings.network.validate().is_ok());
        settings.network.streams = "9".into();
        assert!(settings.network.validate().is_err());
        settings.network = NetworkSettings::default();
        settings.network.chunk = 1024; // 低于 256 KiB 下限
        assert!(settings.network.validate().is_err());
    }
}
