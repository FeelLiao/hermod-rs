//! Integration tests use both production WSS routes on a temporary loopback server.
use hermod_core::config::Config;
use hermod_core::server::{self, Server, ServerLimits, cert};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};
use tokio::{net::TcpListener, task::JoinHandle};

/// 每个测试用例独立计数，避免临时目录冲突。
static COUNTER: AtomicU32 = AtomicU32::new(0);

pub async fn start_relay() -> (Config, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local = listener.local_addr().unwrap();
    let temp = tempfile::tempdir().unwrap();
    let cert = cert::ensure(temp.path(), cert::CERT_AUTO_RENEW_THRESHOLD).unwrap();
    let mut config = Config::default();
    config
        .replace_trust(
            &format!("wss://{local}"),
            &hermod_core::transfer::hex(&cert.spki_fingerprint),
        )
        .unwrap();
    let server = Server::new(
        ServerLimits {
            ttl: std::time::Duration::from_secs(60),
            max_blobs_per_channel: server::DEFAULT_MAX_BLOBS_PER_CHANNEL,
            max_cpace_failures: server::DEFAULT_MAX_CPACE_FAILURES,
        },
        std::sync::Arc::new(server::MemoryStore::new(100)),
        1000.,
        3000.,
    );
    let task = tokio::spawn(async move {
        server
            .run(listener, server::tls_acceptor(&cert).unwrap(), None)
            .await
            .unwrap();
    });
    (config, task)
}

/// 每个测试一个独立临时目录（放系统 temp 下，避免污染工作区）。
pub fn temp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!(
        "hermod-core-tests-{}-{tag}-{n}",
        std::process::id()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// 供个别测试对临时目录做收尾。
#[allow(dead_code)]
pub fn cleanup_dir(path: &Path) {
    let _ = std::fs::remove_dir_all(path);
}
