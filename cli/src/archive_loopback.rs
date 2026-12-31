//! Exercise the real CLI handlers in separate processes. Only the test peers
//! override the UDP bind address so packets cannot leave the loopback interface.
use crate::{
    cli::{Cli, Command},
    rx, tx,
};
use clap::Parser;
use hermod_core::{
    config,
    server::{self, cert},
};
use std::{
    fs,
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Command as Process, Stdio},
    sync::Arc,
    time::Duration,
};

struct Sandbox(PathBuf);
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const ROLE: &str = "HERMOD_TEST_LOOPBACK_ROLE";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_and_directory() {
    if let Ok(role) = std::env::var(ROLE) {
        tokio::time::timeout(Duration::from_secs(30), peer(&role))
            .await
            .expect("CLI peer timed out");
        return;
    }
    let base =
        std::env::temp_dir().join(format!("hermod-cli-loopback-{}", getrandom::u64().unwrap()));
    fs::create_dir(&base).unwrap();
    let temp = Sandbox(base);
    let certificate =
        cert::ensure(&temp.0.join("server"), cert::CERT_AUTO_RENEW_THRESHOLD).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let mut cfg = config::Config::default();
    cfg.replace_trust(
        &format!("wss://{addr}"),
        &hermod_core::transfer::hex(&certificate.spki_fingerprint),
    )
    .unwrap();
    let acceptor = server::tls_acceptor(&certificate).unwrap();
    let server = server::Server::new(
        server::ServerLimits {
            ttl: Duration::from_secs(30),
            max_blobs_per_channel: server::DEFAULT_MAX_BLOBS_PER_CHANNEL,
            max_cpace_failures: server::DEFAULT_MAX_CPACE_FAILURES,
        },
        Arc::new(server::MemoryStore::new(100)),
        1000.0,
        3000.0,
        certificate.cert_pem,
    );
    let service = tokio::spawn(async move {
        server.run(listener, acceptor, None).await.unwrap();
    });
    let command = |role: &str| {
        let root = temp.0.join(role);
        config::save_to(&cfg, &root.join("hermod/config.yaml")).unwrap();
        let mut child = Process::new(std::env::current_exe().unwrap());
        // Exercise IPv6-only P2P through an IPv4-only signaling listener where available.
        if std::net::UdpSocket::bind("[::1]:0").is_ok() {
            child.env("HERMOD_TEST_P2P_V6", "1");
        }
        child
            .args([
                "--exact",
                "archive_loopback::files_and_directory",
                "--nocapture",
            ])
            .env(ROLE, role)
            .env("APPDATA", &root)
            .env("XDG_CONFIG_HOME", &root)
            .current_dir(root)
            .stdout(Stdio::null());
        child
    };
    let mut sender = command("sender");
    let send = temp.0.join("sender");
    fs::create_dir_all(send.join("photos/empty")).unwrap();
    fs::write(send.join("a file.txt"), b"hello").unwrap();
    let mut bytes = vec![0; 300_000];
    getrandom::fill(&mut bytes).unwrap();
    fs::write(send.join("photos/原图.bin"), &bytes).unwrap();
    let mut sender = sender.stderr(Stdio::piped()).spawn().unwrap();
    let mut messages = BufReader::new(sender.stderr.take().unwrap()).lines();
    let code = messages
        .find_map(|line| {
            line.unwrap()
                .strip_prefix("Transfer code: ")
                .map(str::to_owned)
        })
        .expect("sender stopped before announcing the code");
    let receiver = command("receiver")
        .env("HERMOD_TEST_CODE", code)
        .output()
        .unwrap();
    let sent = sender.wait().unwrap();
    service.abort();
    assert!(
        sent.success(),
        "sender failed: {:?}",
        messages.collect::<Vec<_>>()
    );
    assert!(
        receiver.status.success(),
        "receiver failed: {}",
        String::from_utf8_lossy(&receiver.stderr)
    );
    let output = temp
        .0
        .join("receiver/output")
        .read_dir()
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_eq!(fs::read(output.join("a file.txt")).unwrap(), b"hello");
    assert_eq!(fs::read(output.join("photos/原图.bin")).unwrap(), bytes);
    assert!(output.join("photos/empty").is_dir());
}

async fn peer(role: &str) {
    let root = std::env::current_dir().unwrap();
    assert_eq!(config::dir().parent(), Some(root.as_path()));
    assert!(
        config::load()
            .unwrap()
            .server_url
            .starts_with("wss://127.0.0.1:")
    );
    #[cfg(windows)]
    hermod_core::identity::install_storage_permissions(Arc::new(crate::windows::NativePermissions))
        .unwrap();
    let code = std::env::var("HERMOD_TEST_CODE").unwrap_or_default();
    let ipv6 = std::env::var_os("HERMOD_TEST_P2P_V6").is_some();
    let family = if ipv6 { "-6" } else { "-4" };
    let args = match role {
        "sender" => Cli::parse_from([
            "hermod",
            family,
            "tx",
            "a file.txt",
            "photos",
            "--zstd-level",
            "-3",
        ]),
        "receiver" => Cli::parse_from(["hermod", family, "rx", &code, "-d", "inbox"]),
        _ => panic!("unexpected test role"),
    };
    args.validate().unwrap();
    let mut options = args
        .network
        .options(role == "receiver", args.family())
        .unwrap();
    options.udp_bind = Some(
        if ipv6 { "[::1]:0" } else { "127.0.0.1:0" }
            .parse()
            .unwrap(),
    );
    match args.cmd {
        Command::Tx(args) => tx::run(args, options, Default::default()).await.unwrap(),
        Command::Rx(args) => {
            rx::run(args, options, Default::default()).await.unwrap();
            let mut entries = fs::read_dir("inbox").unwrap();
            let package = entries.next().unwrap().unwrap().path();
            assert!(entries.next().is_none());
            assert!(package.is_file() && package.to_str().unwrap().ends_with(".tar.zst"));
            let args = Cli::parse_from([
                "hermod",
                "export",
                package.to_str().unwrap(),
                "-d",
                "output",
            ]);
            args.validate().unwrap();
            crate::run(args, Default::default()).await.unwrap();
            assert!(package.is_file());
        }
        _ => unreachable!(),
    }
}
