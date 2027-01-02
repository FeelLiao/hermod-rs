//! WSS trust is explicit: HTTPS by default or a user-confirmed self-signed TLS key.
use super::settings::{Settings, TrustSettings};
use hermod_core::config::{self, Config};
use hermod_core::signal::client::{ProbeError, ServiceReport, probe_service};
use hermod_core::signal::tls::fetch_server_spki;

pub fn build_config(settings: &Settings) -> Result<Config, String> {
    let mut config = Config::default();
    let server = settings
        .trust
        .server
        .as_deref()
        .ok_or("no trusted signaling server configured")?;
    let mode = settings
        .trust
        .fingerprint
        .as_deref()
        .unwrap_or(config::HTTPS_TRUST);
    config
        .replace_trust(server, mode)
        .map_err(|e| format!("invalid trust config: {e}"))?;
    Ok(config)
}

pub async fn check_signaling(settings: &Settings) -> Result<ServiceReport, ProbeError> {
    let config = build_config(settings).map_err(|_| ProbeError::Configuration)?;
    probe_service(&config).await
}

pub async fn fetch_fingerprint(server: &str) -> Result<String, String> {
    let url = config::normalize_server_url(server).map_err(|e| e.to_string())?;
    if !url.starts_with("wss://") {
        return Err("expected WSS".into());
    }
    let spki = tokio::time::timeout(
        std::time::Duration::from_secs(15),
        fetch_server_spki(&format!("{url}/ws")),
    )
    .await
    .map_err(|_| "certificate check timed out")?
    .map_err(|e| format!("fetch server fingerprint: {e}"))?;
    Ok(hermod_core::transfer::hex(&spki))
}

pub fn save(settings: &mut Settings, server: &str, fingerprint: &str) -> Result<(), String> {
    let fingerprint = fingerprint.trim();
    if fingerprint == config::HTTPS_TRUST {
        return Err(config::ConfigError::InvalidFingerprint.to_string());
    }
    let mode = if fingerprint.is_empty() {
        config::HTTPS_TRUST
    } else {
        fingerprint
    };
    let mut candidate = Config::default();
    candidate
        .replace_trust(server.trim(), mode)
        .map_err(|e| format!("invalid trust: {e}"))?;
    settings.trust = TrustSettings {
        server: Some(candidate.server_url),
        fingerprint: (mode != config::HTTPS_TRUST).then(|| mode.to_ascii_lowercase()),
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
    fn no_pin_requires_web_pki_on_443() {
        let mut settings = Settings::default();
        save(&mut settings, "example.org", "").unwrap();
        let cfg = build_config(&settings).unwrap();
        assert_eq!(cfg.server_url, "wss://example.org:443");
        assert!(settings.trust.fingerprint.is_none());
        assert_eq!(cfg.trusted_servers.get(&cfg.server_url).unwrap(), "https");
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
