//! 通过公开 API 验证真实 QUIC 的载荷传输与两端调优不一致时的互通。

use hermod_core::{
    crypto::{cpace::Role, kdf::derive_wg_psk},
    options::{IpFamily, LinkProfile, TransferTuning as ConnectionTuning},
    orchestrate::{ReceiveOptions, receive, send_file, send_text},
    transfer::{Kind, TransferOffer, hash_bytes},
    transport::{QuicConnection, QuicTransport, Transport, TransportConnection},
};
use std::{
    net::{Ipv6Addr, SocketAddrV6},
    time::Duration,
};

/// 建一对已建立、可 listen/dial 的连接（QUIC 回环）。
async fn connected_pair() -> (QuicConnection, QuicConnection) {
    let mut tx = QuicTransport::new();
    let mut rx = QuicTransport::new();
    let bind: std::net::SocketAddr = SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0).into();
    tx.set_udp_bind(Some(bind));
    rx.set_udp_bind(Some(bind));
    tx.set_credential_fingerprint([0x66; 32]);
    rx.set_credential_fingerprint([0x66; 32]);
    let tx_ep = tx.prepare().await.unwrap();
    let rx_ep = rx.prepare().await.unwrap();
    let psk = derive_wg_psk(&[0x44u8; 32], 7);
    let tx_conn = tx.establish(Role::Sender, &psk, &rx_ep).await.unwrap();
    let rx_conn = rx.establish(Role::Receiver, &psk, &tx_ep).await.unwrap();
    (tx_conn, rx_conn)
}

/// cargo test --release -p hermod-core --test orchestrate archive_throughput -- --ignored --nocapture
/// Warm the page cache, then time the packer alone and the full verified QUIC
/// exchange separately. Setup, key exchange and extraction are outside the timers.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "manual directory transfer benchmark"]
async fn archive_throughput() {
    use hermod_core::{
        archive::{DEFAULT_LEVEL, prepare},
        orchestrate::{PayloadSource, ServeOptions, serve_file},
    };
    use std::{fs, time::Instant};
    use tokio::io::AsyncReadExt;

    const MIB: usize = 1024 * 1024;
    for (case, files, bytes) in [
        ("small", 2048, 4096),
        ("binary", 4, 16 * MIB),
        ("text", 4, 16 * MIB),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join(case);
        let out = tmp.path().join("received");
        fs::create_dir(&src).unwrap();
        let mut state = 12345u32;
        let mut data = vec![0u8; bytes];
        for i in 0..files {
            for (index, byte) in data.iter_mut().enumerate() {
                *byte = if case == "text" {
                    b"Hello Hermod!\n"[index % 14]
                } else {
                    state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (state >> 24) as u8
                };
            }
            fs::write(src.join(format!("file-{i:05}")), &data).unwrap();
        }
        drop(data);

        let mut buffer = vec![0; 128 * 1024];
        for round in 0..6 {
            let start = Instant::now();
            let (_, PayloadSource::Stream(mut reader)) =
                prepare(vec![src.clone()], DEFAULT_LEVEL).unwrap()
            else {
                unreachable!();
            };
            let mut compressed = reader.read(&mut buffer).await.unwrap();
            let first_us = start.elapsed().as_micros();
            let mut blocks = 1;
            loop {
                let n = reader.read(&mut buffer).await.unwrap();
                if n == 0 {
                    break;
                }
                compressed += n;
                blocks += 1;
            }
            let pack_ms = start.elapsed().as_secs_f64() * 1000.;

            let (mut tx, mut rx) = connected_pair().await;
            let start = Instant::now();
            let (offer, source) = prepare(vec![src.clone()], DEFAULT_LEVEL).unwrap();
            let (sent, received) = tokio::join!(
                serve_file(
                    &mut tx,
                    ServeOptions {
                        kind: offer.kind,
                        name: offer.name.clone(),
                        size: offer.size,
                        source,
                        progress: None,
                    }
                ),
                receive(
                    &mut rx,
                    &out,
                    ReceiveOptions {
                        offer: Some(&offer),
                        ..Default::default()
                    }
                )
            );
            let quic_ms = start.elapsed().as_secs_f64() * 1000.;
            let sent = sent.unwrap();
            let receipt = received.unwrap();
            assert!(sent.verified);
            assert_eq!(sent.sha256, receipt.sha256);
            assert_eq!(sent.size, compressed as u64);
            fs::remove_file(receipt.path).unwrap();
            tx.shutdown().await.unwrap();
            rx.shutdown().await.unwrap();
            if round > 0 {
                eprintln!(
                    "{case} round={round} pack_ms={pack_ms:.2} quic_ms={quic_ms:.2} first_us={first_us} blocks={blocks} bytes={compressed}"
                );
            }
        }
    }
}

/// 终极 e2e：两个 QuicTransport + 单流帧，完整搬运一段文本并裁决。
#[tokio::test]
async fn end_to_end_file_transfer() {
    let (mut tx_conn, mut rx_conn) = connected_pair().await;
    let data = "hermod end-to-end file transfer!".to_string();
    let offer = TransferOffer {
        kind: Kind::File,
        name: "hello.txt".into(),
        size: Some(data.len() as u64),
    };

    let dir = std::env::temp_dir().join(format!("hermod-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dest_dir = dir.join("out");

    let (serve_out, receipt) = tokio::join!(
        async { send_text(&mut tx_conn, &data, None).await.unwrap() },
        async {
            receive(
                &mut rx_conn,
                &dest_dir,
                ReceiveOptions {
                    offer: Some(&offer),
                    ..Default::default()
                },
            )
            .await
            .unwrap()
        },
    );

    assert!(serve_out.verified);
    for conn in [&tx_conn, &rx_conn] {
        assert_eq!(
            conn.network_stats().unwrap().snapshot().ip_family,
            Some("IPv6")
        );
    }
    assert_eq!(std::fs::read(&receipt.path).unwrap(), data.as_bytes());
    assert_eq!(receipt.sha256, hash_bytes(data.as_bytes()));
    assert_eq!(receipt.path.file_name().unwrap(), "hello.txt");
    let _ = std::fs::remove_dir_all(&dir);
    TransportConnection::shutdown(&mut tx_conn).await.unwrap();
    TransportConnection::shutdown(&mut rx_conn).await.unwrap();
}

/// 多流切片 e2e：真实文件源 + 局域网档，17 MiB 走多流路径，
/// 校验字节级一致与哈希一致。
#[tokio::test]
async fn end_to_end_multistream_transfer() {
    let (mut tx_conn, mut rx_conn) = connected_pair().await;
    // 17 MiB 确定性伪随机载荷（LCG，不引依赖）
    let mut data = Vec::with_capacity(17 * 1024 * 1024);
    let mut state = 0x1234_5678_u32;
    for _ in 0..data.capacity() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        data.push((state >> 24) as u8);
    }
    let dir = std::env::temp_dir().join(format!("hermod-e2e-multi-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("payload.bin");
    std::fs::write(&src, &data).unwrap();
    let offer = TransferOffer {
        kind: Kind::File,
        name: "payload.bin".into(),
        size: Some(data.len() as u64),
    };
    let dest_dir = dir.join("out");

    let (serve_out, receipt) = tokio::join!(
        async { send_file(&mut tx_conn, &src, None).await.unwrap() },
        async {
            receive(
                &mut rx_conn,
                &dest_dir,
                ReceiveOptions {
                    offer: Some(&offer),
                    profile: LinkProfile::Lan,
                    peer_multi_stream: true,
                    ..Default::default()
                },
            )
            .await
            .unwrap()
        },
    );

    assert!(serve_out.verified);
    assert_eq!(receipt.sha256, hash_bytes(&data));
    assert_eq!(std::fs::read(&receipt.path).unwrap(), data);
    let _ = std::fs::remove_dir_all(&dir);
    TransportConnection::shutdown(&mut tx_conn).await.unwrap();
    TransportConnection::shutdown(&mut rx_conn).await.unwrap();
}

#[tokio::test]
async fn quic_distinct_chunks_and_slice_windows_interoperate() {
    for (streams, slice_size) in [(2, 4 * 1024 * 1024 + 7), (8, 5 * 1024 * 1024 + 13)] {
        let mut tx = QuicTransport::new();
        let mut rx = QuicTransport::new();
        tx.set_transfer_options(
            IpFamily::V4,
            ConnectionTuning {
                streams: Some(1),
                chunk: 256 * 1024,
                prefetch: 4,
                ..Default::default()
            },
        );
        rx.set_transfer_options(
            IpFamily::V4,
            ConnectionTuning {
                streams: Some(streams),
                chunk: 1024 * 1024 + 53,
                slice_size,
                prefetch: 4,
                ..Default::default()
            },
        );
        tx.set_udp_bind(Some("127.0.0.1:0".parse().unwrap()));
        rx.set_udp_bind(Some("127.0.0.1:0".parse().unwrap()));
        tx.set_credential_fingerprint([0x71; 32]);
        rx.set_credential_fingerprint([0x71; 32]);
        let tx_ep = tx.prepare().await.unwrap();
        let rx_ep = rx.prepare().await.unwrap();
        let psk = derive_wg_psk(&[0x72; 32], 7);
        let mut tx = tx.establish(Role::Sender, &psk, &rx_ep).await.unwrap();
        let mut rx = rx.establish(Role::Receiver, &psk, &tx_ep).await.unwrap();
        let dir = std::env::temp_dir().join(format!(
            "hermod-quic-tuning-{}-{streams}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("source.bin");
        let data: Vec<u8> = (0..48 * 1024 * 1024 + 97)
            .map(|i| (i % 251) as u8)
            .collect();
        std::fs::write(&source, &data).unwrap();
        let offer = TransferOffer {
            kind: Kind::File,
            name: "received.bin".into(),
            size: Some(data.len() as u64),
        };
        let out = dir.join("out");
        let (sent, receipt) = tokio::time::timeout(Duration::from_secs(45), async {
            tokio::join!(
                send_file(&mut tx, &source, None),
                receive(
                    &mut rx,
                    &out,
                    ReceiveOptions {
                        offer: Some(&offer),
                        profile: LinkProfile::Wan,
                        peer_multi_stream: true,
                        ..Default::default()
                    }
                )
            )
        })
        .await
        .expect("QUIC stream credit must replenish without deadlock");
        let receipt = receipt.unwrap();
        assert!(sent.unwrap().verified);
        assert_eq!(receipt.sha256, hash_bytes(&data));
        assert_eq!(std::fs::read(&receipt.path).unwrap(), data);
        tx.shutdown().await.unwrap();
        rx.shutdown().await.unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
