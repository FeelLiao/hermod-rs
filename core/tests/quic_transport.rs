//! QUIC 公开 API 集成测试：端点、凭证、证书钉扎和手动吞吐验证。

use hermod_core::{
    crypto::cpace::Role,
    transport::{
        Transport, TransportConnection,
        quic::{
            bundle::{QUIC_ENDPOINT_VERSION, QuicEndpoint},
            transport::{QuicError, QuicTransport},
        },
    },
};
use std::{
    net::{Ipv6Addr, SocketAddrV6},
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn loopback_transport() -> QuicTransport {
    let mut transport = QuicTransport::new();
    transport.set_udp_bind(Some(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0).into()));
    transport
}

/// prepare 产出的 endpoint 是 QUIC 类型，带证书指纹和可用端口。
#[tokio::test]
async fn prepare_produces_quic_endpoint() {
    let mut t = loopback_transport();
    t.set_credential_fingerprint([0x42; 32]);
    let bytes = t.prepare().await.unwrap();
    let b = QuicEndpoint::decode(&bytes).unwrap();
    assert_eq!(b.version, QUIC_ENDPOINT_VERSION);
    assert_eq!(b.credential_fingerprint, [0x42; 32]);
    assert_ne!(b.cert_fingerprint, [0u8; 32]);
    assert_ne!(b.udp_port, 0);
    assert!(b.ipv6_candidates.contains(&Ipv6Addr::LOCALHOST));
}

/// 凭证指纹不一致必须在握手前拒绝。
#[tokio::test]
async fn credential_mismatch_is_rejected() {
    let mut tx = loopback_transport();
    let mut rx = loopback_transport();
    tx.set_credential_fingerprint([0x01; 32]);
    rx.set_credential_fingerprint([0x02; 32]);
    let _tx_ep = tx.prepare().await.unwrap();
    let rx_ep = rx.prepare().await.unwrap();
    let psk = hermod_core::crypto::kdf::derive_wg_psk(&[0x88; 32], 3);
    let err = tx.establish(Role::Sender, &psk, &rx_ep).await.err();
    assert!(matches!(err, Some(QuicError::CredentialMismatch)));
}

/// 错误的对端证书指纹必须让握手失败（钉扎生效）。
#[tokio::test]
async fn wrong_certificate_fingerprint_fails_handshake() {
    let mut tx = loopback_transport();
    let mut rx = loopback_transport();
    tx.set_credential_fingerprint([0x33; 32]);
    rx.set_credential_fingerprint([0x33; 32]);
    let tx_ep = tx.prepare().await.unwrap();
    let mut rx_ep = QuicEndpoint::decode(&rx.prepare().await.unwrap()).unwrap();
    // 客户端只试 ::1，避免在测试里等不可达候选的超时。
    rx_ep.ipv6_candidates = vec![Ipv6Addr::LOCALHOST];
    // 把 rx（QUIC server）公布的证书指纹改坏；tx（client）必须拒绝它。
    rx_ep.cert_fingerprint = [0x00; 32];
    let rx_ep = rx_ep.encode().unwrap();
    let psk = hermod_core::crypto::kdf::derive_wg_psk(&[0x99; 32], 4);

    let mut tx_conn = tx.establish(Role::Sender, &psk, &rx_ep).await.unwrap();
    let _rx_conn = rx.establish(Role::Receiver, &psk, &tx_ep).await.unwrap();
    let result = tokio::time::timeout(Duration::from_secs(10), tx_conn.listen()).await;
    assert!(
        matches!(result, Ok(Err(_))),
        "握手必须因为证书指纹不匹配而失败"
    );
}

/// 手动吞吐基准：`cargo test -p hermod-core --release -- --ignored quic_throughput`。
#[tokio::test]
#[ignore = "throughput benchmark; run manually in release mode"]
async fn quic_throughput() {
    let mut tx = loopback_transport();
    let mut rx = loopback_transport();
    tx.set_credential_fingerprint([0x44; 32]);
    rx.set_credential_fingerprint([0x44; 32]);
    let tx_ep = tx.prepare().await.unwrap();
    let rx_ep = rx.prepare().await.unwrap();
    let psk = hermod_core::crypto::kdf::derive_wg_psk(&[0xaa; 32], 1);
    let mut tx_conn = tx.establish(Role::Sender, &psk, &rx_ep).await.unwrap();
    let rx_conn = rx.establish(Role::Receiver, &psk, &tx_ep).await.unwrap();

    const TOTAL: usize = 256 * 1024 * 1024;
    let data = vec![0xa5_u8; 1024 * 1024];
    let start = std::time::Instant::now();
    let client_task = tokio::spawn(async move {
        let mut client_conn = rx_conn;
        let mut client = client_conn.dial().await.unwrap();
        for _ in 0..(TOTAL / data.len()) {
            client.write_all(&data).await.unwrap();
        }
        client.shutdown().await.unwrap();
        client_conn
    });

    let mut server = tx_conn.listen().await.unwrap();
    let mut buf = vec![0u8; 1024 * 1024];
    let mut total = 0usize;
    loop {
        let n = server.read(&mut buf).await.unwrap();
        if n == 0 {
            break;
        }
        total += n;
    }
    let mut rx_conn = client_task.await.unwrap();
    let secs = start.elapsed().as_secs_f64();
    println!(
        "QUIC throughput: {:.1} MiB/s ({total} bytes in {secs:.3}s)",
        total as f64 / 1_048_576.0 / secs
    );
    assert_eq!(total, TOTAL);
    tx_conn.shutdown().await.unwrap();
    rx_conn.shutdown().await.unwrap();
}

/// A loopback router drops traffic until a receiver-side outbound probe creates
/// state. Only probes from the announced port may open that return path.
#[tokio::test]
async fn delayed_return_path_uses_the_advertised_port() {
    for blocked_ms in [250, 500] {
        let mut tx = loopback_transport();
        let mut rx = loopback_transport();
        let mut sender = QuicEndpoint::decode(&tx.prepare().await.unwrap()).unwrap();
        let mut receiver = QuicEndpoint::decode(&rx.prepare().await.unwrap()).unwrap();
        assert!(sender.backup_port.is_none() && receiver.backup_port.is_none());
        let router = tokio::net::UdpSocket::bind("[::1]:0").await.unwrap();
        let src = SocketAddrV6::new(Ipv6Addr::LOCALHOST, sender.udp_port, 0, 0);
        let dst = SocketAddrV6::new(Ipv6Addr::LOCALHOST, receiver.udp_port, 0, 0);
        let port = router.local_addr().unwrap().port();
        sender.udp_port = port;
        receiver.udp_port = port;
        let route = tokio::spawn(async move {
            let mut bytes = [0u8; 65535];
            let mut first_probe = None;
            let mut opened = false;
            loop {
                let (len, addr) = router.recv_from(&mut bytes).await.unwrap();
                let packet = &bytes[..len];
                if addr == dst.into() && packet == b"hermod-quic-pinhole" {
                    let first = first_probe.get_or_insert_with(std::time::Instant::now);
                    opened |= first.elapsed() >= Duration::from_millis(blocked_ms);
                } else if opened && addr == src.into() {
                    router.send_to(packet, dst).await.unwrap();
                } else if opened && addr == dst.into() {
                    router.send_to(packet, src).await.unwrap();
                }
            }
        });
        let mut tx_conn = tx
            .establish(Role::Sender, &[0; 32], &receiver.encode().unwrap())
            .await
            .unwrap();
        let mut rx_conn = rx
            .establish(Role::Receiver, &[0; 32], &sender.encode().unwrap())
            .await
            .unwrap();
        let (server, client) = tokio::time::timeout(Duration::from_secs(10), async {
            tokio::join!(tx_conn.listen(), rx_conn.dial())
        })
        .await
        .expect("delayed probe did not restore the return path");
        server.unwrap();
        client.unwrap();
        route.abort();
    }
}

#[tokio::test]
async fn blocked_primary_uses_only_the_mutually_reserved_ports() {
    let mut tx = loopback_transport();
    let mut rx = loopback_transport();
    tx.enable_backup_port(true);
    rx.enable_backup_port(true);
    let mut sender = QuicEndpoint::decode(&tx.prepare().await.unwrap()).unwrap();
    let mut receiver = QuicEndpoint::decode(&rx.prepare().await.unwrap()).unwrap();
    let blocked = std::net::UdpSocket::bind("[::1]:0").unwrap();
    assert_ne!(sender.backup_port.unwrap(), sender.udp_port);
    assert_ne!(receiver.backup_port.unwrap(), receiver.udp_port);
    sender.udp_port = blocked.local_addr().unwrap().port();
    receiver.udp_port = sender.udp_port;
    let start = std::time::Instant::now();
    let mut tx_conn = tx
        .establish(Role::Sender, &[0; 32], &receiver.encode().unwrap())
        .await
        .unwrap();
    let mut rx_conn = rx
        .establish(Role::Receiver, &[0; 32], &sender.encode().unwrap())
        .await
        .unwrap();
    let (server, client) = tokio::time::timeout(Duration::from_secs(12), async {
        tokio::join!(tx_conn.listen(), rx_conn.dial())
    })
    .await
    .expect("negotiated fallback did not connect");
    let mut server = server.unwrap();
    let mut client = client.unwrap();
    assert!(start.elapsed() >= Duration::from_secs(6));
    assert_eq!(
        tx_conn.peer_addr().unwrap().port(),
        receiver.backup_port.unwrap()
    );
    assert_eq!(
        rx_conn.peer_addr().unwrap().port(),
        sender.backup_port.unwrap()
    );
    server.write_all(b"ok").await.unwrap();
    let mut got = [0; 2];
    tokio::time::timeout(Duration::from_secs(2), client.read_exact(&mut got))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&got, b"ok");
}

#[tokio::test]
async fn one_sided_backup_does_not_redirect_traffic() {
    for (sender_opt, receiver_opt) in [(true, false), (false, true), (true, true)] {
        let mut tx = loopback_transport();
        let mut rx = loopback_transport();
        tx.enable_backup_port(sender_opt);
        rx.enable_backup_port(receiver_opt);
        let sender = tx.prepare().await.unwrap();
        let receiver = rx.prepare().await.unwrap();
        let mut tx_conn = tx
            .establish(Role::Sender, &[0; 32], &receiver)
            .await
            .unwrap();
        let mut rx_conn = rx
            .establish(Role::Receiver, &[0; 32], &sender)
            .await
            .unwrap();
        let (server, client) = tokio::time::timeout(Duration::from_secs(4), async {
            tokio::join!(tx_conn.listen(), rx_conn.dial())
        })
        .await
        .expect("healthy primary must not wait for fallback");
        server.unwrap();
        client.unwrap();
        assert_eq!(
            tx_conn.peer_addr().unwrap().port(),
            QuicEndpoint::decode(&receiver).unwrap().udp_port
        );
        assert_eq!(
            rx_conn.peer_addr().unwrap().port(),
            QuicEndpoint::decode(&sender).unwrap().udp_port
        );
    }
}

#[tokio::test]
async fn cancelled_handshake_stops_probes_even_if_the_owner_is_alive() {
    let blocked = tokio::net::UdpSocket::bind("[::1]:0").await.unwrap();
    let mut rx = loopback_transport();
    let mut peer = QuicEndpoint::decode(&rx.prepare().await.unwrap()).unwrap();
    peer.udp_port = blocked.local_addr().unwrap().port();
    let conn = rx
        .establish(Role::Receiver, &[0; 32], &peer.encode().unwrap())
        .await
        .unwrap();
    let mut bytes = [0; 128];
    tokio::time::timeout(Duration::from_secs(2), blocked.recv_from(&mut bytes))
        .await
        .unwrap()
        .unwrap();
    conn.abort_handle().abort();
    assert!(
        tokio::time::timeout(Duration::from_millis(600), blocked.recv_from(&mut bytes))
            .await
            .is_err()
    );
}
