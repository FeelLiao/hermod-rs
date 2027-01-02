//! Authenticated WSS signaling. Race address families through the complete
//! handshake before allocating a channel or sending device metadata.
use crate::config::{self, Config};
use crate::options::IpFamily;
use crate::signal::protocol::{Message, MsgType};
use crate::signal::service::{Query, Reply};
use crate::signal::tls::pinned_client_config;
use crate::transport::network::{self, connect_tcp_with_family};
use futures_util::{SinkExt, StreamExt};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::{Error as WsError, Message as WsMessage};
use tokio_tungstenite::{Connector, MaybeTlsStream, WebSocketStream, client_async_tls_with_config};

pub type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("websocket error: {0}")]
    Ws(#[from] WsError),
    #[error(transparent)]
    Service(#[from] ProbeError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("cpace error: {0}")]
    Cpace(#[from] crate::crypto::cpace::CpaceError),
    #[error("server error: {0}")]
    Server(String),
    #[error("invalid blob: expected a 65-byte CPace point, got {0} bytes")]
    InvalidBlob(usize),
    #[error("connection closed unexpectedly")]
    Closed,
    #[error("unexpected binary websocket message")]
    Binary,
}
impl ClientError {
    pub fn is_retryable(&self) -> bool {
        match self{
            Self::Service(error)=>error.is_retryable(),
            Self::Closed|Self::Ws(WsError::ConnectionClosed|WsError::AlreadyClosed|WsError::Protocol(tokio_tungstenite::tungstenite::error::ProtocolError::ResetWithoutClosingHandshake))=>true,
            Self::Ws(WsError::Io(error))=> !matches!(error.kind(),std::io::ErrorKind::InvalidData|std::io::ErrorKind::PermissionDenied),
            _=>false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
pub enum ProbeError {
    #[error("invalid or untrusted WSS configuration")]
    Configuration,
    #[error("signaling connection timed out after 15s")]
    Timeout,
    #[error("cannot resolve signaling server")]
    Dns,
    #[error("cannot reach signaling server")]
    Network,
    #[error("server fingerprint mismatch")]
    Fingerprint,
    #[error("server TLS certificate verification failed")]
    Tls,
    #[error("server refused WebSocket upgrade")]
    WebSocket,
    #[error("server identity verification failed")]
    Identity,
    #[error("incompatible signaling protocol")]
    Protocol,
    #[error("device control endpoint unavailable")]
    DeviceControl,
}
impl ProbeError {
    pub fn is_retryable(self) -> bool {
        matches!(self, Self::Timeout | Self::Dns | Self::Network)
    }
    fn classify(error: WsError) -> Self {
        match error {
            WsError::Io(e) => {
                if let Some(tls) = e.get_ref().and_then(|e| e.downcast_ref::<rustls::Error>()) {
                    if matches!(tls,rustls::Error::General(s) if s=="server fingerprint mismatch") {
                        return Self::Fingerprint;
                    }
                    return Self::Tls;
                }
                if e.kind() == std::io::ErrorKind::TimedOut {
                    Self::Timeout
                } else {
                    Self::Network
                }
            }
            WsError::ConnectionClosed
            | WsError::AlreadyClosed
            | WsError::Protocol(
                tokio_tungstenite::tungstenite::error::ProtocolError::ResetWithoutClosingHandshake,
            ) => Self::Network,
            WsError::Tls(_) => Self::Tls,
            WsError::Url(_) | WsError::HttpFormat(_) => Self::Configuration,
            _ => Self::WebSocket,
        }
    }
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceReport {
    pub latency_ms: u64,
    pub name: String,
    pub version: String,
    pub protocol: u8,
    pub identity_verified: bool,
    pub https_verified: bool,
    pub device_control: bool,
}

struct Policy {
    url: String,
    tls: Arc<rustls::ClientConfig>,
    https: bool,
    required_spki: Option<String>,
}

fn policy(config: &Config) -> Result<Policy, ProbeError> {
    let url =
        config::normalize_server_url(&config.server_url).map_err(|_| ProbeError::Configuration)?;
    if !url.starts_with("wss://") {
        return Err(ProbeError::Configuration);
    }
    let trust = config
        .trusted_servers
        .get(&url)
        .ok_or(ProbeError::Configuration)?;
    let https = trust == config::HTTPS_TRUST;
    if url == config::DEFAULT_SERVER_URL && (!https || !config.ca_pem.is_empty()) {
        return Err(ProbeError::Configuration);
    }
    let tls = if https {
        let roots = if config.ca_pem.is_empty() {
            rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned())
        } else {
            use rustls::pki_types::{CertificateDer, pem::PemObject};
            if config.ca_pem.contains("PRIVATE KEY") || config.ca_pem.len() > 1024 * 1024 {
                return Err(ProbeError::Configuration);
            }
            let mut roots = rustls::RootCertStore::empty();
            for der in CertificateDer::pem_slice_iter(config.ca_pem.as_bytes()) {
                roots
                    .add(der.map_err(|_| ProbeError::Configuration)?)
                    .map_err(|_| ProbeError::Configuration)?;
            }
            if roots.is_empty() {
                return Err(ProbeError::Configuration);
            }
            roots
        };
        Arc::new(
            rustls::ClientConfig::builder_with_provider(crate::transport::quic::auth::provider())
                .with_safe_default_protocol_versions()
                .map_err(|_| ProbeError::Configuration)?
                .with_root_certificates(roots)
                .with_no_client_auth(),
        )
    } else {
        if !config.ca_pem.is_empty() {
            return Err(ProbeError::Configuration);
        }
        let (_, pin) =
            crate::session::expected_spki(config).map_err(|_| ProbeError::Configuration)?;
        pinned_client_config(pin)
    };
    let mut required_spki = config.service_fingerprint.clone();
    if required_spki
        .as_ref()
        .is_some_and(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err(ProbeError::Configuration);
    }
    if url == config::DEFAULT_SERVER_URL {
        if required_spki
            .as_ref()
            .is_some_and(|s| !s.eq_ignore_ascii_case(config::DEFAULT_SERVER_FINGERPRINT))
        {
            return Err(ProbeError::Identity);
        }
        required_spki = Some(config::DEFAULT_SERVER_FINGERPRINT.to_owned());
    }
    Ok(Policy {
        url,
        tls,
        https,
        required_spki,
    })
}

pub fn validate_service(config: &Config) -> Result<(), ProbeError> {
    policy(config).map(|_| ())
}

async fn open_service(
    policy: &Policy,
    path: &str,
    family: IpFamily,
    probe: bool,
) -> Result<(WsStream, Reply), ProbeError> {
    if !matches!(path, "/ws" | "/device") {
        return Err(ProbeError::Configuration);
    }
    let endpoint = format!("{}{path}", policy.url);
    let uri = endpoint
        .parse::<tokio_tungstenite::tungstenite::http::Uri>()
        .map_err(|_| ProbeError::Configuration)?;
    let host = uri.host().ok_or(ProbeError::Configuration)?;
    let port = uri.port_u16().ok_or(ProbeError::Configuration)?;
    let dial = async {
        let addresses = network::signal_candidates(host, port, family)
            .await
            .map_err(|_| ProbeError::Dns)?;
        network::race_candidates(addresses, |addr| {
            let endpoint = &endpoint;
            async move {
                let tcp = TcpStream::connect(addr)
                    .await
                    .map_err(|_| ProbeError::Network)?;
                let _ = tcp.set_nodelay(true);
                let mut conf = tokio_tungstenite::tungstenite::protocol::WebSocketConfig::default();
                conf.max_message_size = Some(64 * 1024);
                conf.max_frame_size = Some(64 * 1024);
                let (mut ws, _) = client_async_tls_with_config(
                    endpoint.as_str(),
                    tcp,
                    Some(conf),
                    Some(Connector::Rustls(policy.tls.clone())),
                )
                .await
                .map_err(ProbeError::classify)?;
                let query = Query::new(host, path, probe)?;
                ws.send(WsMessage::text(
                    serde_json::to_string(&query).map_err(|_| ProbeError::Protocol)?,
                ))
                .await
                .map_err(ProbeError::classify)?;
                let frame = ws
                    .next()
                    .await
                    .ok_or(ProbeError::Network)?
                    .map_err(ProbeError::classify)?;
                let WsMessage::Text(text) = frame else {
                    return Err(ProbeError::Protocol);
                };
                let answer: Reply =
                    serde_json::from_str(&text).map_err(|_| ProbeError::Protocol)?;
                answer.verify(&query, policy.required_spki.as_deref())?;
                Ok((ws, answer))
            }
        })
        .await
    };
    let result = tokio::time::timeout(Duration::from_secs(15), dial)
        .await
        .unwrap_or(Err(ProbeError::Timeout));
    if result.is_err() {
        network::forget_signal_candidates(host, port, family);
    }
    result
}

pub async fn connect_service(
    config: &Config,
    path: &str,
    family: IpFamily,
) -> Result<WsStream, ClientError> {
    let p = policy(config)?;
    Ok(open_service(&p, path, family, false).await?.0)
}

/// Probes both WSS routes without opening a transfer or exposing device identity.
pub async fn probe_service(config: &Config) -> Result<ServiceReport, ProbeError> {
    let p = policy(config)?;
    let now = Instant::now();
    let (signal, device) = tokio::join!(
        open_service(&p, "/ws", IpFamily::Auto, true),
        open_service(&p, "/device", IpFamily::Auto, true)
    );
    let (_, s) = signal?;
    let (_, d) = device.map_err(|error| match error {
        ProbeError::Network | ProbeError::WebSocket => ProbeError::DeviceControl,
        other => other,
    })?;
    if s.public_key != d.public_key {
        return Err(ProbeError::Identity);
    }
    Ok(ServiceReport {
        latency_ms: now.elapsed().as_millis().max(1) as u64,
        name: s.name,
        version: s.version,
        protocol: s.protocol,
        identity_verified: p.required_spki.is_some(),
        https_verified: p.https,
        device_control: true,
    })
}

pub async fn connect_pinned(url: &str, pin: [u8; 32]) -> Result<WsStream, ClientError> {
    connect_pinned_with_family(url, pin, IpFamily::Auto).await
}

pub async fn connect_pinned_with_family(
    url: &str,
    pin: [u8; 32],
    family: IpFamily,
) -> Result<WsStream, ClientError> {
    connect_endpoint_pinned_with_family(&ws_endpoint(url), pin, family).await
}

pub async fn connect_endpoint_pinned_with_family(
    url: &str,
    pin: [u8; 32],
    family: IpFamily,
) -> Result<WsStream, ClientError> {
    let path = if url.ends_with("/device") {
        "/device"
    } else {
        "/ws"
    };
    let mut config = Config::default();
    config
        .replace_trust(url, &crate::transfer::hex(&pin))
        .map_err(|_| ProbeError::Configuration)?;
    connect_service(&config, path, family).await
}
/// 保留原始请求 URI，TLS 连接器据此取 SNI，不能替换成 DNS 解析出的 IP。
pub(crate) async fn connect_request_tcp(
    request: &tokio_tungstenite::tungstenite::handshake::client::Request,
    family: IpFamily,
) -> Result<TcpStream, tokio_tungstenite::tungstenite::Error> {
    use tokio_tungstenite::tungstenite::{Error, error::UrlError};
    let uri = request.uri();
    let host = uri.host().ok_or(Error::Url(UrlError::NoHostName))?;
    let port = match uri.scheme_str() {
        Some("wss") => uri.port_u16().unwrap_or(443),
        Some("ws") => uri.port_u16().unwrap_or(80),
        _ => return Err(Error::Url(UrlError::UnsupportedUrlScheme)),
    };
    connect_tcp_with_family(host, port, family)
        .await
        .map_err(Error::Io)
}

/// 补 `/ws` 路径（对应 Go `signaling.go` 的行为）：server 的 WebSocket 端点在 `/ws`。
fn ws_endpoint(url: &str) -> String {
    let base = url.trim_end_matches('/');
    if base.ends_with("/ws") {
        base.to_string()
    } else {
        format!("{base}/ws")
    }
}

/// 发送一条信令消息（JSON 文本帧，对应 Go `conn.WriteJSON`）。
pub async fn send_message(stream: &mut WsStream, msg: &Message) -> Result<(), ClientError> {
    let json = serde_json::to_string(msg)?;
    stream.send(WsMessage::text(json)).await?;
    Ok(())
}

/// 接收并解析一条信令消息。
///
/// - 跳过 Ping/Pong；
/// - 服务器只会发文本帧（JSON），收到二进制帧视为协议错误；
/// - 连接关闭返回 [`ClientError::Closed`]。
pub async fn recv_message(stream: &mut WsStream) -> Result<Message, ClientError> {
    loop {
        match stream.next().await {
            Some(Ok(WsMessage::Text(t))) => {
                return serde_json::from_str(t.as_str()).map_err(ClientError::from);
            }
            Some(Ok(WsMessage::Ping(_) | WsMessage::Pong(_))) => continue,
            Some(Ok(WsMessage::Binary(_))) => return Err(ClientError::Binary),
            Some(Ok(WsMessage::Close(_))) | None => return Err(ClientError::Closed),
            Some(Ok(WsMessage::Frame(_))) => continue,
            Some(Err(e)) => return Err(ClientError::Ws(e)),
        }
    }
}

/// server 观测到的源地址（ok 应答 payload 的 JSON 解码）。
///
/// Go 版会同时给 public_ipv4/public_ipv6；Rust 版只采纳 IPv6（D7，
/// 与传输层候选地址规则一致），v4 字段保留以兼容 Go server。
#[derive(Debug, Default, PartialEq, Eq, serde::Deserialize)]
pub struct ObservedAddrs {
    #[serde(default)]
    pub public_ipv4: String,
    #[serde(default)]
    pub public_ipv6: String,
}

/// 创建频道（tx → server）。处理 ok / ready（竞态）/ error 三种应答
/// （对应 Go `SignalingClient.Allocate`）。
pub async fn allocate(
    stream: &mut WsStream,
    channel_id: u16,
) -> Result<ObservedAddrs, ClientError> {
    send_message(stream, &Message::allocate(channel_id)).await?;
    loop {
        let resp = recv_message(stream).await?;
        match resp.msg_type {
            MsgType::Ok => return parse_observed(&resp.payload),
            // 竞态：receiver 先 join 了，server 直接回 ready
            MsgType::Ready => return Ok(ObservedAddrs::default()),
            MsgType::Error => return Err(ClientError::Server(resp.error)),
            _ => continue,
        }
    }
}

/// 加入频道（rx → server）。对应 Go `SignalingClient.Join`。
pub async fn join(stream: &mut WsStream, channel_id: u16) -> Result<ObservedAddrs, ClientError> {
    send_message(stream, &Message::join(channel_id)).await?;
    let resp = recv_message(stream).await?;
    if resp.msg_type == MsgType::Error {
        return Err(ClientError::Server(resp.error));
    }
    parse_observed(&resp.payload)
}

/// 等待 ready（server 通知 tx：对端已加入）。对应 Go `WaitReady`。
pub async fn wait_ready(stream: &mut WsStream) -> Result<(), ClientError> {
    loop {
        let msg = recv_message(stream).await?;
        match msg.msg_type {
            MsgType::Ready => return Ok(()),
            MsgType::Error => return Err(ClientError::Server(msg.error)),
            _ => continue,
        }
    }
}

/// 经中继发送一个二进制 blob（对应 Go `SendBlob`）。
pub async fn send_blob(
    stream: &mut WsStream,
    channel_id: u16,
    blob: &[u8],
) -> Result<(), ClientError> {
    send_message(stream, &Message::blob(channel_id, blob.to_vec())).await
}

/// 等待中继转发来的 blob（跳过 ready，error 报错；对应 Go `RecvBlob`）。
pub async fn recv_blob(stream: &mut WsStream) -> Result<Vec<u8>, ClientError> {
    loop {
        let msg = recv_message(stream).await?;
        match msg.msg_type {
            MsgType::Blob => return Ok(msg.payload),
            MsgType::Ready => continue,
            MsgType::Error => return Err(ClientError::Server(msg.error)),
            _ => continue,
        }
    }
}

/// 发起方（tx）经中继完成 CPace（M2.3）：
/// allocate → 等 ready → 发 blob1（CPace 公钥）→ 收 blob2 → 得到共享密钥 K。
///
/// `password` 是传输码去掉 `channelID-` 前缀后的单词部分（如 `acid-acorn-acre`）。
pub async fn sender_handshake(
    stream: &mut WsStream,
    channel_id: u16,
    password: &str,
) -> Result<([u8; 32], ObservedAddrs), ClientError> {
    sender_handshake_with_ready(stream, channel_id, password, || {}).await
}

/// 频道创建成功回调；不在网络尚未连接时显示可用传输码。
pub async fn sender_handshake_with_ready(
    stream: &mut WsStream,
    channel_id: u16,
    password: &str,
    on_ready: impl FnOnce() + Send,
) -> Result<([u8; 32], ObservedAddrs), ClientError> {
    let observed = allocate(stream, channel_id).await?;
    on_ready();
    wait_ready(stream).await?;

    let (session, my_pub) =
        crate::crypto::cpace::init(password, channel_id, crate::crypto::cpace::Role::Sender)?;
    // blob1：本端 CPace 公钥（只发一次；多发会污染后续的 bundle 交换）
    send_blob(stream, channel_id, &my_pub).await?;

    // blob2：对端 CPace 公钥 → 得到 K
    let peer_pub = recv_blob(stream).await?;
    let peer = blob_to_point(&peer_pub)?;
    Ok((session.finish(&peer)?, observed))
}

/// 接收方（rx）经中继完成 CPace（M2.3）：
/// join → 收 blob1 → 发 blob2（CPace 公钥）→ 得到共享密钥 K。
pub async fn receiver_handshake(
    stream: &mut WsStream,
    channel_id: u16,
    password: &str,
) -> Result<([u8; 32], ObservedAddrs), ClientError> {
    let observed = join(stream, channel_id).await?;

    let (session, my_pub) =
        crate::crypto::cpace::init(password, channel_id, crate::crypto::cpace::Role::Receiver)?;

    // blob1：对端 CPace 公钥；blob2：本端 CPace 公钥 → 得到 K
    let peer_pub = recv_blob(stream).await?;
    send_blob(stream, channel_id, &my_pub).await?;

    let peer = blob_to_point(&peer_pub)?;
    Ok((session.finish(&peer)?, observed))
}

/// 把 blob 转成 65 字节 CPace 未压缩点。
fn blob_to_point(blob: &[u8]) -> Result<[u8; 65], ClientError> {
    blob.try_into()
        .map_err(|_| ClientError::InvalidBlob(blob.len()))
}

/// 解析 ok 应答里的观测地址 JSON。
fn parse_observed(payload: &[u8]) -> Result<ObservedAddrs, ClientError> {
    serde_json::from_slice(payload).map_err(ClientError::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::protocol::MsgType;

    #[test]
    fn official_identity_requires_public_https_and_the_builtin_service_key() {
        let mut config = Config::default();
        validate_service(&config).unwrap();
        config.service_fingerprint = Some("ff".repeat(32));
        assert_eq!(validate_service(&config), Err(ProbeError::Identity));
        config.service_fingerprint = None;
        config
            .replace_trust(config::DEFAULT_SERVER_URL, &"ff".repeat(32))
            .unwrap();
        assert_eq!(validate_service(&config), Err(ProbeError::Configuration));
    }

    #[tokio::test]
    async fn probe_rejects_plaintext_and_untrusted_routes() {
        let c = Config {
            server_url: "ws://localhost:4376".into(),
            ..Default::default()
        };
        assert_eq!(probe_service(&c).await, Err(ProbeError::Configuration));
    }

    /// 本地起一个 WebSocket echo server，验证消息收发往返（不涉及 TLS，
    /// TLS pinning 的正确性已在 `signal::tls` 的测试里覆盖）。
    #[tokio::test]
    async fn message_roundtrip_over_ws() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(tcp).await.unwrap();
            while let Some(Ok(msg)) = ws.next().await {
                if let WsMessage::Text(t) = msg {
                    ws.send(WsMessage::Text(t)).await.unwrap();
                }
            }
        });

        let url = format!("ws://{addr}");
        let (mut client, _) = tokio_tungstenite::connect_async(&url).await.unwrap();

        // 带 base64 payload 的 blob 消息
        let m = Message::blob(42, vec![0xde, 0xad, 0xbe, 0xef]);
        send_message(&mut client, &m).await.unwrap();
        assert_eq!(recv_message(&mut client).await.unwrap(), m);

        // allocate 消息（无 payload）
        let m = Message::allocate(7);
        send_message(&mut client, &m).await.unwrap();
        let got = recv_message(&mut client).await.unwrap();
        assert_eq!(got.msg_type, MsgType::Allocate);
        assert_eq!(got, m);

        client.close(None).await.unwrap();
        server.await.unwrap();
    }

    /// 最小中继：照 Go server 的 allocate/join/ready/blob 语义实现，
    /// 让两个客户端在本地完成 CPace 会合（M2.3）。
    /// 服务端 accept 出的是 `WebSocketStream<TcpStream>`（无 TLS 包装）。
    type ServerWs = tokio_tungstenite::WebSocketStream<tokio::net::TcpStream>;

    async fn run_test_relay(mut tx: ServerWs, mut rx: ServerWs) {
        // tx 的 allocate → 回 ok
        let alloc: Message =
            serde_json::from_str(tx.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
        let channel_id = alloc.channel_id;
        let ok_json = serde_json::to_string(&Message::ok(channel_id, b"{}".to_vec())).unwrap();
        tx.send(WsMessage::text(ok_json)).await.unwrap();

        // rx 的 join → 回 ok，并通知 tx ready
        let join: Message =
            serde_json::from_str(rx.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
        assert_eq!(join.channel_id, channel_id);
        let ok_json = serde_json::to_string(&Message::ok(join.channel_id, b"{}".to_vec())).unwrap();
        rx.send(WsMessage::text(ok_json)).await.unwrap();
        let ready_json = serde_json::to_string(&Message::ready(join.channel_id)).unwrap();
        tx.send(WsMessage::text(ready_json)).await.unwrap();

        // 转发 blob（双向）
        loop {
            tokio::select! {
                Some(Ok(msg)) = tx.next() => { rx.send(msg).await.unwrap(); }
                Some(Ok(msg)) = rx.next() => { tx.send(msg).await.unwrap(); }
                else => break,
            }
        }
    }

    /// 两个客户端经本地中继跑完整 CPace，双方得到同一个 K。
    #[tokio::test]
    async fn cpace_rendezvous_through_relay() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let relay = tokio::spawn(async move {
            let (tcp_tx, _) = listener.accept().await.unwrap();
            let tx = tokio_tungstenite::accept_async(tcp_tx).await.unwrap();
            let (tcp_rx, _) = listener.accept().await.unwrap();
            let rx = tokio_tungstenite::accept_async(tcp_rx).await.unwrap();
            run_test_relay(tx, rx).await;
        });

        let url = format!("ws://{addr}");
        let (mut tx_client, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
        let (mut rx_client, _) = tokio_tungstenite::connect_async(&url).await.unwrap();

        let channel_id = 0x1234;
        let password = "acid-acorn-acre";
        let (k_tx, k_rx) = tokio::join!(
            sender_handshake(&mut tx_client, channel_id, password),
            receiver_handshake(&mut rx_client, channel_id, password),
        );
        let (k_tx, _) = k_tx.unwrap();
        let (k_rx, _) = k_rx.unwrap();
        assert_eq!(k_tx, k_rx, "双方 CPace 密钥必须一致");

        // 关闭客户端连接，让中继循环退出（否则 relay.await 永远等不到流关闭）
        drop(tx_client);
        drop(rx_client);
        relay.await.unwrap();
    }
}
