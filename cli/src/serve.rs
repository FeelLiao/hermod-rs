//! WSS-only signaling server. TLS and the origin signing key have separate lifetimes.

use crate::cli::ServeArgs;
use crate::{util, verbosity};
use hermod_core::options::IpFamily;
use hermod_core::server::{self, MemoryStore, Server, ServerLimits, cert};
use hermod_core::transport::network::bind_tcp;
use std::time::Duration;

/// 执行 `serve`。
pub async fn run(args: ServeArgs, family: IpFamily) -> Result<(), Box<dyn std::error::Error>> {
    let port = args.resolved_port()?;

    let cert_dir = hermod_core::config::dir().join("server");
    let service = server::ServiceOptions::load(
        &cert_dir,
        args.service_key.as_deref(),
        args.service_name,
        args.trusted_proxy,
    )?;
    verbosity::status(format!(
        "Service signing key fingerprint: {}",
        service.fingerprint()?
    ));
    let acceptor = match (args.tls_cert, args.tls_key) {
        (Some(cert), Some(key)) => server::origin_tls_acceptor(&cert, &key)?,
        (None, None) => {
            let cert =
                cert::ensure(&cert_dir, cert::CERT_AUTO_RENEW_THRESHOLD).map_err(util::boxed)?;
            verbosity::status(format!(
                "Server public key fingerprint: {}",
                hex(&cert.spki_fingerprint)
            ));
            server::tls_acceptor(&cert).map_err(util::boxed)?
        }
        _ => return Err("supply both --tls-cert and --tls-key".into()),
    };
    let store = std::sync::Arc::new(MemoryStore::new(args.max_channels_per_ip));
    let server = Server::new(
        ServerLimits {
            ttl: Duration::from_secs(args.ttl),
            max_blobs_per_channel: args.max_blobs_per_channel,
            max_cpace_failures: args.max_cpace_failures,
        },
        store,
        args.rate_limit,
        args.rate_burst,
    );

    let listener = bind_tcp(port, family)?;
    let addr = listener.local_addr()?;
    verbosity::status(format!("Listening on {addr}"));
    verbosity::info(format!(
        "channel_ttl={}s rate_limit={}/s rate_burst={} max_blobs_per_channel={} max_cpace_failures={} max_channels_per_ip={}",
        args.ttl,
        args.rate_limit,
        args.rate_burst,
        args.max_blobs_per_channel,
        args.max_cpace_failures,
        args.max_channels_per_ip,
    ));

    // Ctrl+C 由 main 的全局处理器接管（打印 interrupted 并以 130 退出）。
    server.run(listener, acceptor, Some(service)).await?;
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
