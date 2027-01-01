//! 服务器信任：获取指纹（不自动信任）与用户确认后落盘。

use hermod_core::config::Config;
use hermod_core::signal::client::{ProbeError, probe_pinned};
use hermod_core::signal::tls::fetch_server_spki;

use super::settings::{Settings, TrustSettings};

/// 由设置构建 core Config（用于会话连接）。未信任任何服务器时返回错误。
pub fn build_config(settings: &Settings) -> Result<Config, String> {
    let mut config = Config::default();
    let trust = &settings.trust;
    if let (Some(server), Some(fingerprint)) =
        (trust.server.as_deref(), trust.fingerprint.as_deref())
    {
        config
            .replace_trust(server, fingerprint)
            .map_err(|e| format!("invalid trust config: {e}"))?;
    } else {
        return Err("no trusted signaling server configured".into());
    }
    Ok(config)
}

/// The probe uses the saved trust snapshot, never the unconfirmed editor fields.
pub async fn check_signaling(settings: &Settings) -> Result<u64, ProbeError> {
    let config = build_config(settings).map_err(|_| ProbeError::Configuration)?;
    let (url, pin) =
        hermod_core::session::expected_spki(&config).map_err(|_| ProbeError::Configuration)?;
    let elapsed = probe_pinned(&url, pin).await?;
    Ok(elapsed.as_millis().max(1) as u64)
}

/// 抓取服务器 SPKI 指纹（hex 小写）。抓取本身不落盘，由用户确认后保存。
pub async fn fetch_fingerprint(server: &str) -> Result<String, String> {
    let spki = fetch_server_spki(server)
        .await
        .map_err(|e| format!("fetch server fingerprint: {e}"))?;
    Ok(spki.iter().map(|b| format!("{b:02x}")).collect())
}

/// 保存信任（64 位十六进制指纹校验由 core 完成）。失败保留原配置。
pub fn save(settings: &mut Settings, server: &str, fingerprint: &str) -> Result<(), String> {
    // 先用 core 校验（规范化 + 指纹格式），失败不动原值。
    let mut candidate = Config::default();
    candidate
        .replace_trust(server, fingerprint)
        .map_err(|e| format!("invalid trust: {e}"))?;
    settings.trust = TrustSettings {
        server: Some(candidate.server_url.clone()),
        fingerprint: Some(fingerprint.to_ascii_lowercase()),
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn check_requires_saved_trust_and_never_falls_back_to_plain_ws() {
        let mut settings = Settings::default();
        for server in [None, Some("ws://localhost:4376".to_owned())] {
            settings.trust.server = server;
            let original = settings.clone();
            assert_eq!(
                check_signaling(&settings).await,
                Err(ProbeError::Configuration)
            );
            assert_eq!(settings, original);
        }
    }

    #[test]
    fn build_config_requires_trust() {
        let mut settings = Settings::default();
        assert!(build_config(&settings).is_ok());
        settings.trust = TrustSettings {
            server: None,
            fingerprint: None,
        };
        assert!(build_config(&settings).is_err());
    }

    #[test]
    fn save_rejects_bad_fingerprint_and_keeps_original() {
        let mut settings = Settings::default();
        let original = settings.trust.clone();
        assert!(save(&mut settings, "wss://example.com:1", "zz").is_err());
        assert_eq!(settings.trust, original);
        let fp = "a".repeat(64);
        assert!(save(&mut settings, "wss://example.com:1", &fp).is_ok());
        assert_eq!(settings.trust.fingerprint.as_deref(), Some(fp.as_str()));
    }
}
