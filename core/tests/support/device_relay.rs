//! A real loopback-only TLS relay, without server-side UDP reflection.
use hermod_core::{
    config::Config,
    contacts::Contacts,
    identity::Identity,
    options::IpFamily,
    server::{self, MemoryStore, Server, ServerLimits, cert},
    session::SessionOptions,
};
use std::{sync::Arc, time::Duration};

#[path = "storage_permissions.rs"]
mod storage_permissions;

pub struct Fixture {
    pub dir: tempfile::TempDir,
    pub config: Config,
    task: tokio::task::JoinHandle<()>,
}
impl Fixture {
    pub async fn new() -> Self {
        storage_permissions::install();
        let dir = tempfile::tempdir().unwrap();
        let cert =
            cert::ensure(&dir.path().join("server"), cert::CERT_AUTO_RENEW_THRESHOLD).unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("wss://{}", listener.local_addr().unwrap());
        let mut config = Config::default();
        config
            .replace_trust(&url, &hermod_core::transfer::hex(&cert.spki_fingerprint))
            .unwrap();
        let server = Server::new(
            ServerLimits {
                ttl: Duration::from_secs(60),
                max_blobs_per_channel: server::DEFAULT_MAX_BLOBS_PER_CHANNEL,
                max_cpace_failures: 3,
            },
            Arc::new(MemoryStore::new(100)),
            1000.0,
            3000.0,
        );
        let acceptor = server::tls_acceptor(&cert).unwrap();
        let task = tokio::spawn(async move { server.run(listener, acceptor, None).await.unwrap() });
        Self { dir, config, task }
    }

    pub fn device(&self, label: &str) -> (Identity, Contacts) {
        let root = self.dir.path().join(label);
        let identity = Identity::load_or_create(&root).unwrap();
        let contacts = Contacts::open(&root).unwrap();
        (identity, contacts)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        self.task.abort()
    }
}

#[allow(dead_code)]
pub fn options() -> SessionOptions {
    SessionOptions {
        family: IpFamily::V4,
        udp_bind: Some("127.0.0.1:0".parse().unwrap()),
        ..Default::default()
    }
}
