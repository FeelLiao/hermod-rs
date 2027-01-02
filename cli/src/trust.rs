//! Validate both WSS routes before changing the active server.
use crate::{cli::TrustArgs, util, verbosity};
use hermod_core::{config, signal::client};

pub async fn run(args: TrustArgs) -> Result<(), Box<dyn std::error::Error>> {
    let mut cfg = config::load().map_err(util::boxed)?;
    if args.fingerprint.as_deref() == Some(config::HTTPS_TRUST) {
        return Err(config::ConfigError::InvalidFingerprint.into());
    }
    let mode = args.fingerprint.as_deref().unwrap_or(config::HTTPS_TRUST);
    cfg.replace_trust(&args.server, mode).map_err(util::boxed)?;
    cfg.ca_pem = if let Some(path) = args.ca_cert {
        let pem = std::fs::read_to_string(path)?;
        if pem.trim().is_empty() {
            return Err("empty CA certificate bundle".into());
        }
        pem
    } else {
        String::new()
    };
    cfg.service_fingerprint = args.service_fingerprint;
    let report = client::probe_service(&cfg).await.map_err(util::boxed)?;
    config::save(&cfg).map_err(util::boxed)?;
    verbosity::status(format!(
        "Verified {} ({}, protocol {}, {} ms)",
        cfg.server_url, report.version, report.protocol, report.latency_ms
    ));
    verbosity::status(if report.https_verified {
        "HTTPS certificate verified"
    } else {
        "Pinned TLS fingerprint verified"
    });
    if report.identity_verified {
        verbosity::status("Service signing identity verified");
    }
    Ok(())
}
