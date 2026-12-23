//! GUI 设置：版本化 JSON、原子替换；不读取 CLI 的 config.yaml，不迁移旧数据。
//!
//! 数据布局（GUI_IMPLEMENTATION_PLAN.md §2.3）：settings.json 含服务器信任与
//! 偏好/调优；设备身份/联系人/收件箱由各自目录管理，恢复默认只重置本文件。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use hermod_core::config::{DEFAULT_SERVER_FINGERPRINT, DEFAULT_SERVER_URL};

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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkSettings {
    /// auto | v4 | v6
    #[serde(default)]
    pub ip_family: String,
    /// auto | 576..=65488
    #[serde(default)]
    pub mtu: String,
    /// auto | bbr | cubic（对应 core Congestion）
    #[serde(default)]
    pub congestion: String,
    /// auto | lan | wan
    #[serde(default)]
    pub profile: String,
    /// auto | 1..=8
    #[serde(default)]
    pub streams: String,
    #[serde(default)]
    pub chunk: u64,
    #[serde(default)]
    pub window: u64,
    #[serde(default)]
    pub udp_buffer: u64,
    #[serde(default)]
    pub slice_size: u64,
    #[serde(default)]
    pub prefetch: u64,
    /// 秒
    #[serde(default)]
    pub keepalive_secs: u64,
    /// 秒
    #[serde(default)]
    pub idle_timeout_secs: u64,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            ip_family: "auto".into(),
            mtu: "auto".into(),
            congestion: "auto".into(),
            profile: "auto".into(),
            streams: "auto".into(),
            chunk: 1024 * 1024,
            window: 64 * 1024 * 1024,
            udp_buffer: 16 * 1024 * 1024,
            slice_size: 4 * 1024 * 1024,
            prefetch: 16,
            keepalive_secs: 10,
            idle_timeout_secs: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub version: u32,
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
            trust: TrustSettings {
                server: Some(DEFAULT_SERVER_URL.to_string()),
                fingerprint: Some(DEFAULT_SERVER_FINGERPRINT.to_string()),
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
                let default = Settings::default();
                if settings.trust.server.is_none() && settings.trust.fingerprint.is_none() {
                    settings.trust = default.trust;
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
        if !matches!(self.ip_family.as_str(), "auto" | "v4" | "v6") {
            return Err(format!("invalid ip_family: {}", self.ip_family));
        }
        if self.mtu != "auto"
            && self
                .mtu
                .parse::<u16>()
                .map(|v| !(576..=65488).contains(&v))
                .unwrap_or(true)
        {
            return Err(format!("invalid mtu: {}", self.mtu));
        }
        if !matches!(self.congestion.as_str(), "auto" | "bbr" | "cubic") {
            return Err(format!("invalid congestion: {}", self.congestion));
        }
        if !matches!(self.profile.as_str(), "auto" | "lan" | "wan") {
            return Err(format!("invalid profile: {}", self.profile));
        }
        if self.streams != "auto"
            && self
                .streams
                .parse::<u8>()
                .map(|v| !(1..=8).contains(&v))
                .unwrap_or(true)
        {
            return Err(format!("invalid streams: {}", self.streams));
        }
        let tuning = self.tuning();
        hermod_core::options::TransferTuning {
            streams: None,
            chunk: tuning.0 as usize,
            window: tuning.1,
            udp_buffer: tuning.2 as usize,
            slice_size: tuning.3,
            prefetch: tuning.4,
            keepalive: tuning.5,
            idle_timeout: tuning.6,
        }
        .validate()?;
        Ok(())
    }

    /// (chunk, window, udp_buffer, slice_size, prefetch, keepalive, idle_timeout)
    #[allow(clippy::type_complexity)]
    pub(crate) fn tuning(
        &self,
    ) -> (
        u64,
        u64,
        u64,
        u64,
        usize,
        std::time::Duration,
        std::time::Duration,
    ) {
        (
            self.chunk,
            self.window,
            self.udp_buffer,
            self.slice_size,
            self.prefetch as usize,
            std::time::Duration::from_secs(self.keepalive_secs),
            std::time::Duration::from_secs(self.idle_timeout_secs),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let settings = Settings::default();
        let json = serde_json::to_string(&settings).unwrap();
        let parsed: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, settings);
        assert!(parsed.trust.server.is_some());
        assert!(parsed.trust.fingerprint.is_some());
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
