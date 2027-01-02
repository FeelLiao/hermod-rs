//! QUIC 传输实现（可选数据面）。
//!
//! ## 为什么用 QUIC
//!
//! 对比经典 loss-based TCP 拥塞控制（如 CUBIC 在丢包时窗口打塌、重传等 RTO）：
//! QUIC 自带 RFC 9002 的 ACK 驱动丢包检测 + PTO、包级 pacing、PMTUD
//! 和可插拔拥塞控制（这里默认 BBR），在高 BDP/有丢包的链路上更不容易掉速。
//!
//! 连接方向：tx（Sender）是 QUIC client、主动出站；rx（Receiver）是 QUIC server、
//! 监听。载荷 HTTP/1.1 放在**一条 QUIC 双向流**上：tx 侧 `accept_bi`，rx 侧
//! `open_bi`（QUIC 允许 server 发起双向流），与
//! [TransportConnection::listen] / [TransportConnection::dial] 的语义一一对应。
//! 流开头先传 32 字节 session 指纹（SHA-256(token)）；server 只把匹配的流交给
//! HTTP，未授权连接无法占住唯一的 listen 流。
//!
//! ## 独立性
//!
//! 传输实现之间类型完全解耦：endpoint 格式见
//! [crate::transport::quic::bundle]，IPv6 候选见 [crate::transport::quic::addr]，
//! IPv4 候选与双栈 socket 见 [crate::transport::network]，
//! 证书/握手见 [crate::transport::quic::auth]。

use crate::crypto::cpace::Role;
use crate::transport::iface::{
    AbortHandle, NetworkStats, NetworkStatsHandle, Transport, TransportConnection,
    peer_cancelled_io,
};
use crate::transport::quic::addr;
use crate::transport::quic::auth::{self, Identity};
use crate::transport::quic::bundle::{QUIC_ENDPOINT_VERSION, QuicEndpoint};
use futures_util::stream::{FuturesUnordered, StreamExt};
use quinn::VarInt;
use std::future::Future;
use std::io;
use std::net::{Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use subtle::ConstantTimeEq;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// 数据面连接建立超时（并行尝试全部候选地址的总预算）。
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
/// 等待合法 client 发送 session 指纹前导的超时；防止未授权连接占住 listen。
const PREAMBLE_TIMEOUT: Duration = Duration::from_secs(5);
/// session 指纹前导长度（SHA-256(token)）。
const PREAMBLE_LEN: usize = 32;
/// QUIC 正常完成关闭码。
const CLOSE_DONE: u32 = 0;
/// QUIC 主动取消关闭码；对端据此显示 "peer cancelled the transfer"。
const CLOSE_CANCEL: u32 = 1;
/// 初始 RTT（比 quinn 默认 333 ms 更贴近常见网络）。
const INITIAL_RTT: Duration = Duration::from_millis(100);
/// 局域网档的初始 RTT：实际 RTT 通常 < 5 ms，过高的估计会拖慢 BBR 启动爬坡。
const LAN_INITIAL_RTT: Duration = Duration::from_millis(25);
/// 八条数据流加一条控制流；与本端并发偏好无关，避免阻断合法对端。
const MAX_CONCURRENT_BIDI: u32 = 9;
/// QUIC 初始 UDP payload 下限（RFC 9000 要求至少 1200）。
const DEFAULT_MTU: u16 = 1200;
/// 以太网内常见 IPv6 UDP payload 上限（1500 - 40 - 8）。
const MAX_MTU: u16 = 1452;

/// QUIC 拥塞控制算法。
///
/// BBR 不把丢包当作拥塞信号，而是估计瓶颈带宽和最小 RTT；在有随机丢包、
/// 浅缓冲的链路上通常比 CUBIC 更能跑满带宽。CUBIC/NewReno 保留作对照。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CongestionControl {
    /// BBR（默认）。
    #[default]
    Bbr,
    /// CUBIC。
    Cubic,
    /// NewReno（最保守）。
    NewReno,
}

impl CongestionControl {
    /// 字符串值。
    pub fn as_str(self) -> &'static str {
        match self {
            CongestionControl::Bbr => "bbr",
            CongestionControl::Cubic => "cubic",
            CongestionControl::NewReno => "newreno",
        }
    }

    /// 解析字符串；非法输入返回 `None`。
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "bbr" => Some(CongestionControl::Bbr),
            "cubic" => Some(CongestionControl::Cubic),
            "newreno" | "new_reno" => Some(CongestionControl::NewReno),
            _ => None,
        }
    }
}

impl std::fmt::Display for CongestionControl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// QUIC 传输错误。
#[derive(Debug, thiserror::Error)]
pub enum QuicError {
    #[error("udp/io: {0}")]
    Io(#[from] io::Error),
    #[error("peer endpoint: {0}")]
    Bundle(#[from] serde_json::Error),
    #[error("peer endpoint version mismatch: got {got}, expected {expected}")]
    VersionMismatch { got: u8, expected: u8 },
    #[error("peer credential fingerprint does not match this session token")]
    CredentialMismatch,
    #[error("certificate generation: {0}")]
    Certificate(#[from] rcgen::Error),
    #[error("tls: {0}")]
    Tls(#[from] rustls::Error),
    #[error("quic config: {0}")]
    Config(String),
    #[error("quic handshake: {0}")]
    Handshake(String),
    #[error("quic handshake timed out after {0:?}")]
    HandshakeTimeout(Duration),
    #[error("quic connection: {0}")]
    Connection(String),
    #[error("transport not prepared")]
    NotPrepared,
    #[error("quic driver closed")]
    Closed,
}

/// QUIC 传输：prepare 后持有 UDP socket / 临时身份，establish 后交给驱动任务。
pub struct QuicTransport {
    socket: Option<std::net::UdpSocket>,
    backup_enabled: bool,
    reserved: Option<std::net::UdpSocket>,
    identity: Option<Identity>,
    credential_fingerprint: [u8; 32],
    bind: Option<SocketAddr>,
    server_hint: Option<Ipv6Addr>,
    congestion: CongestionControl,
    /// 链路档位：决定初始 RTT 等启动参数。
    profile: crate::options::LinkProfile,
    initial_mtu: u16,
    mtu_limit: u16,
    family: crate::options::IpFamily,
    tuning: crate::options::TransferTuning,
}

impl QuicTransport {
    /// 新建（尚未 prepare）。
    pub fn new() -> Self {
        Self {
            socket: None,
            backup_enabled: false,
            reserved: None,
            identity: None,
            credential_fingerprint: [0u8; 32],
            bind: None,
            server_hint: None,
            congestion: CongestionControl::Bbr,
            profile: crate::options::LinkProfile::Auto,
            initial_mtu: DEFAULT_MTU,
            mtu_limit: MAX_MTU,
            family: crate::options::IpFamily::Auto,
            tuning: crate::options::TransferTuning::default(),
        }
    }

    /// 设置本次会话地址族与非持久化传输预算。
    pub fn set_transfer_options(
        &mut self,
        family: crate::options::IpFamily,
        tuning: crate::options::TransferTuning,
    ) {
        // 已准备的 socket 的地址族和缓冲预算不可事后改变；修改后须重新 prepare。
        if self.family != family || self.tuning != tuning {
            self.socket = None;
            self.reserved = None;
            self.identity = None;
        }
        self.family = family;
        self.tuning = tuning;
    }

    /// 双方都显式启用才会使用一个额外的协商端口。
    pub fn enable_backup_port(&mut self, enabled: bool) {
        if self.backup_enabled != enabled {
            self.reserved = None;
            self.socket = None;
            self.identity = None;
        }
        self.backup_enabled = enabled;
    }

    /// 设置 UDP 绑定地址（内部测试用；默认 `[::]:0`）。
    pub fn set_udp_bind(&mut self, addr: Option<SocketAddr>) {
        self.bind = addr;
    }

    /// 注入信令服务器观测到的本端出口 IPv6 地址（仅作候选提示）。
    pub fn set_server_hint(&mut self, hint: Option<Ipv6Addr>) {
        self.server_hint = hint;
    }

    /// 设置拥塞控制。
    pub fn set_congestion(&mut self, congestion: CongestionControl) {
        self.congestion = congestion;
    }

    /// 设置链路档位（局域网档用更低的初始 RTT 加快 BBR 启动）。
    pub fn set_link_profile(&mut self, profile: crate::options::LinkProfile) {
        self.profile = profile;
    }

    /// 设置已校验的 UDP 载荷上限，限制初始值和路径 MTU 探测。
    pub fn set_mtu_limit(&mut self, mtu: u16) {
        self.mtu_limit = mtu;
    }

    pub fn set_initial_mtu(&mut self, mtu: u16) {
        self.initial_mtu = mtu.clamp(DEFAULT_MTU, MAX_MTU);
    }
}

impl Default for QuicTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for QuicTransport {
    type Error = QuicError;
    type Connection = QuicConnection;

    fn set_credential_fingerprint(&mut self, fingerprint: [u8; 32]) {
        self.credential_fingerprint = fingerprint;
    }

    async fn prepare(&mut self) -> Result<Vec<u8>, QuicError> {
        self.tuning.validate().map_err(QuicError::Config)?;
        let socket = crate::transport::network::bind_udp_with_options(
            self.bind,
            self.family,
            self.tuning.udp_buffer,
        )?;
        let bound = socket.local_addr()?;
        let udp_port = bound.port();
        let identity = Identity::generate()?;
        let (mut candidates, ipv4_candidates) = crate::transport::network::candidates_with_family(
            bound,
            addr::enumerate_local_ipv6(),
            self.family,
        );
        // A proxy can report a different egress IP. Only prioritize an address we actually own.
        if let Some(hint) = self.server_hint
            && let Some(index) = candidates.iter().position(|ip| *ip == hint)
        {
            candidates.swap(0, index);
        }
        self.reserved = if self.backup_enabled {
            crate::transport::network::bind_udp_with_options(
                Some(SocketAddr::new(bound.ip(), 0)),
                self.family,
                self.tuning.udp_buffer,
            )
            .ok()
        } else {
            None
        };
        let bundle = QuicEndpoint {
            backup_port: self
                .reserved
                .as_ref()
                .and_then(|s| s.local_addr().ok())
                .map(|a| a.port()),
            version: QUIC_ENDPOINT_VERSION,
            udp_port,
            ipv6_candidates: candidates.clone(),
            ipv4_candidates: ipv4_candidates.clone(),
            cert_fingerprint: identity.fingerprint,
            credential_fingerprint: self.credential_fingerprint,
            // 能力标志由 session 层按载荷来源注入；传输层恒为 false。
            multi_stream: false,
        };

        crate::log_info!(
            udp_port,
            congestion = %self.congestion,
            initial_mtu = self.initial_mtu,
            candidates = ?candidates,
            ipv4_candidates = ?ipv4_candidates,
            cert_fingerprint = %identity.fingerprint_hex(),
            "QUIC transport prepared"
        );

        self.socket = Some(socket);
        self.identity = Some(identity);
        Ok(bundle.encode()?)
    }

    async fn establish(
        &mut self,
        role: Role,
        _psk: &[u8; 32],
        peer_endpoint: &[u8],
    ) -> Result<QuicConnection, QuicError> {
        self.tuning.validate().map_err(QuicError::Config)?;
        let peer = QuicEndpoint::decode(peer_endpoint)?;
        if peer.version != QUIC_ENDPOINT_VERSION {
            return Err(QuicError::VersionMismatch {
                got: peer.version,
                expected: QUIC_ENDPOINT_VERSION,
            });
        }
        if peer.credential_fingerprint != self.credential_fingerprint {
            return Err(QuicError::CredentialMismatch);
        }

        let socket = self.socket.take().ok_or(QuicError::NotPrepared)?;
        let identity = self.identity.take().ok_or(QuicError::NotPrepared)?;
        let peer_fingerprint = peer.cert_fingerprint;
        let credential_fingerprint = self.credential_fingerprint;
        let mut peer_addrs = crate::transport::network::peer_addresses_with_family(
            &peer.ipv6_candidates,
            &peer.ipv4_candidates,
            peer.udp_port,
            socket.local_addr()?,
            self.family,
        )?;

        let mut seen = std::collections::HashSet::new();
        peer_addrs.retain(|a| seen.insert(*a));
        let initial_rtt = match self.profile {
            crate::options::LinkProfile::Lan => LAN_INITIAL_RTT,
            crate::options::LinkProfile::Auto
                if peer_addrs.iter().all(|addr| {
                    crate::transport::network::classify_link(*addr)
                        == crate::transport::network::LinkKind::Lan
                }) =>
            {
                LAN_INITIAL_RTT
            }
            _ => INITIAL_RTT,
        };
        let transport = transport_config(
            self.congestion,
            initial_rtt,
            self.initial_mtu,
            self.mtu_limit,
            self.tuning,
        );
        // 同时向对端声明接收上限，避免只有接收端配置 MTU 时发送端仍使用更大的报文。
        let mut endpoint_config = quinn::EndpointConfig::default();
        endpoint_config
            .max_udp_payload_size(self.mtu_limit)
            .map_err(|e| QuicError::Config(e.to_string()))?;
        let runtime: Arc<dyn quinn::Runtime> = Arc::new(quinn::TokioRuntime);
        crate::log_info!(
            role = ?role,
            peer_udp_port = peer.udp_port,
            peer_candidates = ?peer.ipv6_candidates,
            congestion = %self.congestion,
            "establishing QUIC transport"
        );

        // The sender pins the receiver's ephemeral certificate. Only the winning
        // connection sends a selection preamble, even if several finish TLS at once.
        let (client, server) = match role {
            Role::Sender => {
                let crypto = quinn::crypto::rustls::QuicClientConfig::try_from(
                    auth::client_config(peer_fingerprint)?,
                )
                .map_err(|e| QuicError::Config(e.to_string()))?;
                let mut client = quinn::ClientConfig::new(Arc::new(crypto));
                client.transport_config(transport);
                (Some(client), None)
            }
            Role::Receiver => {
                let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(
                    auth::server_config(&identity)?,
                )
                .map_err(|e| QuicError::Config(e.to_string()))?;
                let mut server = quinn::ServerConfig::with_crypto(Arc::new(crypto));
                server.transport_config(transport);
                (None, Some(server))
            }
        };
        let make_path = |socket: std::net::UdpSocket, peers| -> Result<PortPath, QuicError> {
            // Quinn is the only reader. Probes share the exact advertised source port.
            let probes = if server.is_some() {
                Some(socket.try_clone()?)
            } else {
                None
            };
            let endpoint = quinn::Endpoint::new(
                endpoint_config.clone(),
                server.clone(),
                socket,
                runtime.clone(),
            )?;
            Ok(PortPath {
                endpoint: Arc::new(endpoint),
                peers,
                probes,
            })
        };
        let backup = self
            .reserved
            .take()
            .zip(peer.backup_port)
            .filter(|(_, port)| *port != 0 && *port != peer.udp_port);
        let mut paths = Vec::with_capacity(2);
        paths.push(make_path(socket, peer_addrs)?);
        if let Some((socket, port)) = backup {
            let peers = paths[0]
                .peers
                .iter()
                .map(|a| SocketAddr::new(a.ip(), port))
                .collect();
            paths.push(make_path(socket, peers)?);
        }
        Ok(QuicConnection::new(
            paths,
            client,
            credential_fingerprint,
            self.tuning,
            self.congestion,
        ))
    }
}

/// 已建立的 QUIC 连接。握手在后台进行；`listen`/`dial` 等待它完成。
pub struct QuicConnection {
    endpoint: Option<Arc<quinn::Endpoint>>,
    handshake: tokio::task::JoinHandle<Result<SelectedPath, QuicError>>,
    abort: AbortHandle,
    conn: Arc<std::sync::OnceLock<quinn::Connection>>,
    /// 本会话的 SHA-256(token)；QUIC 流开头的 32 字节前导，用于在 server 侧
    /// 拒绝未通过 session 认证的连接（TLS 只认证 server）。
    credential_fingerprint: [u8; 32],
    /// 后台采样的网络层统计；CLI 用它显示实际 UDP 发送速率。
    stats: NetworkStatsHandle,
    congestion: CongestionControl,
    closed: bool,
    tuning: crate::options::TransferTuning,
}

impl QuicConnection {
    fn new(
        paths: Vec<PortPath>,
        client: Option<quinn::ClientConfig>,
        credential_fingerprint: [u8; 32],
        tuning: crate::options::TransferTuning,
        congestion: CongestionControl,
    ) -> Self {
        let endpoints: Vec<_> = paths.iter().map(|p| Arc::downgrade(&p.endpoint)).collect();
        let handshake = tokio::spawn(async move {
            tokio::time::timeout(
                CONNECT_TIMEOUT,
                race_paths(paths, client, credential_fingerprint),
            )
            .await
            .unwrap_or(Err(QuicError::HandshakeTimeout(CONNECT_TIMEOUT)))
        });
        let driver = handshake.abort_handle();
        // Weak handles allow losing sockets to be released before the file transfer.
        let conn = Arc::new(std::sync::OnceLock::<quinn::Connection>::new());
        let active = Arc::downgrade(&conn);
        let abort = AbortHandle::new(move || {
            // Close an established connection directly. Endpoint::close queues
            // behind incoming datagrams, which can be a long queue on a busy LAN.
            if let Some(slot) = active.upgrade()
                && let Some(connection) = slot.get()
            {
                connection.close(VarInt::from_u32(CLOSE_CANCEL), b"cancelled");
                return;
            }
            for endpoint in endpoints.iter().filter_map(std::sync::Weak::upgrade) {
                endpoint.close(VarInt::from_u32(CLOSE_CANCEL), b"cancelled");
            }
            driver.abort();
        });
        Self {
            endpoint: None,
            handshake,
            abort,
            conn,
            credential_fingerprint,
            stats: NetworkStatsHandle::new(),
            congestion,
            closed: false,
            tuning,
        }
    }

    async fn connection(&mut self) -> Result<quinn::Connection, QuicError> {
        if self.closed {
            return Err(QuicError::Closed);
        }
        if let Some(conn) = self.conn.get() {
            return Ok(conn.clone());
        }
        let (endpoint, conn) = match (&mut self.handshake)
            .await
            .unwrap_or(Err(QuicError::Closed))
        {
            Ok(path) => path,
            Err(error) => {
                self.closed = true;
                return Err(error);
            }
        };
        self.endpoint = Some(endpoint);
        let _ = self.conn.set(conn.clone());
        // Set this synchronously: small files can finish before the first stats tick.
        self.stats.update(path_stats(
            &conn,
            self.endpoint.as_ref().and_then(|e| e.local_addr().ok()),
            self.congestion,
        ));
        self.start_stats_task(conn.clone());
        Ok(conn)
    }

    /// 当前平滑 RTT（握手完成后立即可用；未完成时返回 None）。
    pub async fn rtt(&mut self) -> Option<Duration> {
        let conn = self.connection().await.ok()?;
        Some(conn.rtt())
    }

    /// 每 500ms 采样一次 quinn 的网络统计，供发送端进度条读取。
    fn start_stats_task(&self, conn: quinn::Connection) {
        let stats = self.stats.clone();
        let bound = self.endpoint.as_ref().and_then(|e| e.local_addr().ok());
        let congestion = self.congestion;
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(Duration::from_millis(500));
            let mut path = stats.snapshot();
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                tokio::select! {
                    _ = tick.tick() => {
                        let s = conn.stats(); if path.peer_ip!=Some(conn.remote_address().ip().to_canonical()){path=path_stats(&conn,bound,congestion); }
                        stats.update(NetworkStats {

                            wire_bytes: s.udp_tx.bytes,
                            sent_packets: s.path.sent_packets,
                            lost_bytes: s.path.lost_bytes,
                            lost_packets: s.path.lost_packets,
                            rtt: s.path.rtt,
                            cwnd: s.path.cwnd,
                            mtu: s.path.current_mtu,
                            ..path
                        });
                    }
                    _ = conn.closed() => break,
                }
            }
        });
    }
}

fn path_stats(
    conn: &quinn::Connection,
    bound: Option<SocketAddr>,
    congestion: CongestionControl,
) -> NetworkStats {
    let peer = crate::transport::network::canonical(conn.remote_address());
    let local_ip = conn
        .local_ip()
        .or_else(|| bound.map(|a| a.ip()))
        .map(|ip| ip.to_canonical())
        .filter(|ip| !ip.is_unspecified() && ip.is_ipv4() == peer.is_ipv4());
    // On some clients Quinn cannot observe the local IP. Ask the OS for a route
    // without sending a packet. Keep this separate from confirmed endpoints.
    let route_hint = if local_ip.is_none() {
        try_route(peer).ok()
    } else {
        None
    };
    NetworkStats {
        peer_ip: Some(peer.ip()),
        local_ip,
        route_hint,
        ip_family: Some(peer_family(peer)),
        congestion: Some(congestion.as_str()),
        streams: 1,
        rtt: conn.rtt(),
        ..Default::default()
    }
}
fn try_route(peer: SocketAddr) -> std::io::Result<std::net::IpAddr> {
    let sock = std::net::UdpSocket::bind(if peer.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })?;
    sock.connect(peer)?;
    Ok(sock.local_addr()?.ip().to_canonical())
}

fn peer_family(peer: SocketAddr) -> &'static str {
    if crate::transport::network::canonical(peer).is_ipv4() {
        "IPv4"
    } else {
        "IPv6"
    }
}

impl TransportConnection for QuicConnection {
    type Error = QuicError;
    type Stream = QuicStream;

    fn peer_addr(&self) -> Option<SocketAddr> {
        self.conn
            .get()
            .map(|conn| crate::transport::network::canonical(conn.remote_address()))
    }

    fn transfer_tuning(&self) -> crate::options::TransferTuning {
        self.tuning
    }

    fn http_port(&self) -> u16 {
        0
    }

    fn peer_http_port(&self) -> u16 {
        0
    }

    async fn listen(&mut self) -> Result<Self::Stream, QuicError> {
        let conn = self.connection().await?;
        loop {
            let (mut send, mut recv) = conn
                .accept_bi()
                .await
                .map_err(|e| QuicError::Connection(e.to_string()))?;
            let mut preamble = [0u8; PREAMBLE_LEN];
            let authenticated = match tokio::time::timeout(
                PREAMBLE_TIMEOUT,
                recv.read_exact(&mut preamble),
            )
            .await
            {
                Ok(Ok(())) => bool::from(preamble.ct_eq(&self.credential_fingerprint)),
                _ => false,
            };
            if authenticated {
                crate::log_info!("accepted authenticated QUIC bidirectional stream");
                return Ok(QuicStream::new(send, recv));
            }
            crate::log_warn!("rejected QUIC stream with missing/invalid session preamble");
            let _ = send.reset(VarInt::from_u32(0));
        }
    }

    async fn dial(&mut self) -> Result<Self::Stream, QuicError> {
        let conn = self.connection().await?;
        let (mut send, recv) = conn
            .open_bi()
            .await
            .map_err(|e| QuicError::Connection(e.to_string()))?;
        // 先发 32 字节 session 指纹；server 只把这个前缀匹配的流交给 HTTP。
        send.write_all(&self.credential_fingerprint)
            .await
            .map_err(|e| QuicError::Connection(e.to_string()))?;
        crate::log_info!("opened authenticated QUIC bidirectional stream");
        Ok(QuicStream::new(send, recv))
    }

    fn abort_handle(&self) -> AbortHandle {
        self.abort.clone()
    }

    fn network_stats(&self) -> Option<NetworkStatsHandle> {
        Some(self.stats.clone())
    }

    async fn shutdown(&mut self) -> Result<(), QuicError> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        if let Some(conn) = self.conn.get() {
            // 流级 FIN 已经在 QuicStream::poll_shutdown 里等到 ACK；这里只收尾连接。
            conn.close(VarInt::from_u32(CLOSE_DONE), b"done");
        } else {
            self.abort.abort();
        }
        if let Some(endpoint) = self.endpoint.take() {
            let _ = tokio::time::timeout(Duration::from_secs(1), endpoint.wait_idle()).await;
        }
        Ok(())
    }
}

impl Drop for QuicConnection {
    fn drop(&mut self) {
        if !self.closed {
            self.abort.abort();
        }
    }
}

/// 一条 QUIC 双向流，拼成 tokio 的 `AsyncRead + AsyncWrite`。
///
/// `poll_shutdown` 会先 `finish()` 再等待 `stopped()` —— 即等到对端 ACK 完
/// 所有流数据。这样 `orchestrate` 最后的裁决（POST /done 的 200/409）不会被
/// 进程退出/连接关闭截断。
type StoppedFuture =
    Pin<Box<dyn Future<Output = Result<Option<VarInt>, quinn::StoppedError>> + Send>>;

pub struct QuicStream {
    send: quinn::SendStream,
    recv: quinn::RecvStream,
    stopped: Option<StoppedFuture>,
}

impl QuicStream {
    fn new(send: quinn::SendStream, recv: quinn::RecvStream) -> Self {
        Self {
            send,
            recv,
            stopped: None,
        }
    }
}

fn is_cancel_code(code: VarInt) -> bool {
    code == VarInt::from_u32(CLOSE_CANCEL)
}

fn connection_is_cancelled(error: &quinn::ConnectionError) -> bool {
    match error {
        quinn::ConnectionError::ApplicationClosed(close) => is_cancel_code(close.error_code),

        _ => false,
    }
}

fn map_read_error(error: quinn::ReadError) -> io::Error {
    let cancelled = match &error {
        quinn::ReadError::Reset(code) => is_cancel_code(*code),
        quinn::ReadError::ConnectionLost(inner) => connection_is_cancelled(inner),
        _ => false,
    };
    if cancelled {
        peer_cancelled_io()
    } else {
        error.into()
    }
}

fn map_write_error(error: quinn::WriteError) -> io::Error {
    let cancelled = match &error {
        quinn::WriteError::Stopped(code) => is_cancel_code(*code),
        quinn::WriteError::ConnectionLost(inner) => connection_is_cancelled(inner),
        _ => false,
    };
    if cancelled {
        peer_cancelled_io()
    } else {
        error.into()
    }
}

fn stopped_is_cancelled(error: &quinn::StoppedError) -> bool {
    match error {
        quinn::StoppedError::ConnectionLost(inner) => connection_is_cancelled(inner),
        _ => false,
    }
}

impl AsyncRead for QuicStream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut().recv.poll_read_buf(cx, buf) {
            Poll::Ready(Ok(())) => Poll::Ready(Ok(())),
            Poll::Ready(Err(error)) => Poll::Ready(Err(map_read_error(error))),
            Poll::Pending => Poll::Pending,
        }
    }
}

impl AsyncWrite for QuicStream {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match Pin::new(&mut self.get_mut().send).poll_write(cx, buf) {
            Poll::Ready(Ok(written)) => Poll::Ready(Ok(written)),
            Poll::Ready(Err(error)) => Poll::Ready(Err(map_write_error(error))),
            Poll::Pending => Poll::Pending,
        }
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.stopped.is_none() {
            // 已经 finish 过（ClosedStream）也继续等 stopped；重复调用是幂等的。
            let _ = this.send.finish();
            this.stopped = Some(Box::pin(this.send.stopped()));
        }
        match this
            .stopped
            .as_mut()
            .expect("stopped future must exist")
            .as_mut()
            .poll(cx)
        {
            // None = 对端确认收完所有流数据；Some(1) = 对端主动取消。
            // 其他 reset/连接错误通常意味着上层已经因错误结束，shutdown 不再二次报错。
            Poll::Ready(Ok(Some(code))) if is_cancel_code(code) => {
                Poll::Ready(Err(peer_cancelled_io()))
            }
            Poll::Ready(Ok(_)) => Poll::Ready(Ok(())),
            Poll::Ready(Err(error)) if stopped_is_cancelled(&error) => {
                Poll::Ready(Err(peer_cancelled_io()))
            }
            Poll::Ready(Err(_)) => Poll::Ready(Ok(())),
            Poll::Pending => Poll::Pending,
        }
    }
}

const BACKUP_DELAY: Duration = Duration::from_secs(6);
struct PortPath {
    endpoint: Arc<quinn::Endpoint>,
    peers: Vec<SocketAddr>,
    probes: Option<std::net::UdpSocket>,
}
type SelectedPath = (Arc<quinn::Endpoint>, quinn::Connection);

/// A single winner for all ports and all IPs. Only the winning client sends
/// the proof, so a slower competing connection cannot claim the listener.
async fn race_paths(
    paths: Vec<PortPath>,
    client: Option<quinn::ClientConfig>,
    proof: [u8; 32],
) -> Result<SelectedPath, QuicError> {
    let mut attempts = FuturesUnordered::new();
    for (index, path) in paths.into_iter().enumerate() {
        let client = client.clone();
        attempts.push(async move {
            if index != 0 {
                tokio::time::sleep(BACKUP_DELAY).await;
            }
            let PortPath {
                endpoint,
                peers,
                probes,
            } = path;
            let connection = match (client, probes) {
                (Some(config), None) => connect_candidates(&endpoint, config, peers).await,
                (None, Some(probes)) => accept_selected(&endpoint, probes, peers, proof).await,
                _ => unreachable!("inconsistent QUIC role"),
            };
            connection.map(|conn| (endpoint, conn))
        });
    }
    while let Some(result) = attempts.next().await {
        let (endpoint, conn) = match result {
            Ok(path) => path,
            Err(error) if attempts.is_empty() => return Err(error),
            Err(_) => continue,
        };
        drop(attempts);
        if client.is_some() {
            let mut stream = conn
                .open_uni()
                .await
                .map_err(|e| QuicError::Handshake(e.to_string()))?;
            stream
                .write_all(&proof)
                .await
                .map_err(|e| QuicError::Handshake(e.to_string()))?;
            stream
                .finish()
                .map_err(|e| QuicError::Handshake(e.to_string()))?;
        }
        crate::log_info!(rtt_ms = conn.rtt().as_millis(), "QUIC path selected");
        return Ok((endpoint, conn));
    }
    Err(QuicError::Closed)
}

async fn connect_candidates(
    endpoint: &quinn::Endpoint,
    config: quinn::ClientConfig,
    addrs: Vec<SocketAddr>,
) -> Result<quinn::Connection, QuicError> {
    let mut attempts = FuturesUnordered::new();
    for addr in addrs {
        match endpoint.connect_with(config.clone(), addr, auth::SERVER_NAME) {
            Ok(connecting) => attempts.push(connecting),
            Err(e) => crate::log_warn!(error = %e, "QUIC connect setup failed"),
        }
    }
    while let Some(result) = attempts.next().await {
        match result {
            Ok(conn) => return Ok(conn),
            Err(e) => crate::log_warn!(error=%e,"QUIC candidate failed"),
        }
    }
    Err(QuicError::Handshake(
        "all IPv4/IPv6 candidates failed".into(),
    ))
}

const PROBE_DELAYS_MS: [u64; 7] = [0, 100, 250, 500, 1000, 2000, 4000];

/// Send a bounded series from the exact port advertised in the encrypted offer.
/// Time is relative to the first probe. Never catch up missed timers in a burst.
async fn probe_peer(socket: std::net::UdpSocket, peers: Vec<SocketAddr>) {
    let Ok(bound) = socket.local_addr() else {
        return;
    };
    let mut previous = 0;
    for ms in PROBE_DELAYS_MS {
        if ms > previous {
            tokio::time::sleep(Duration::from_millis(ms - previous)).await;
        }
        previous = ms;
        for peer in &peers {
            let _ = socket.send_to(
                b"hermod-quic-pinhole",
                crate::transport::network::for_socket(*peer, bound.is_ipv6()),
            );
        }
    }
}

/// The server's TLS certificate authenticates it to the client. A TLS handshake
/// alone does not authenticate the client, so keep accepting until a matching
/// session proof arrives on the selected connection.
async fn selected_connection(
    connecting: quinn::Connecting,
    proof: [u8; 32],
) -> Option<quinn::Connection> {
    let conn = connecting.await.ok()?;
    let mut stream = conn.accept_uni().await.ok()?;
    let marker = stream.read_to_end(PREAMBLE_LEN).await.ok()?;
    bool::from(marker.ct_eq(&proof)).then_some(conn)
}

async fn accept_selected(
    endpoint: &quinn::Endpoint,
    socket: std::net::UdpSocket,
    peers: Vec<SocketAddr>,
    proof: [u8; 32],
) -> Result<quinn::Connection, QuicError> {
    let mut incoming = FuturesUnordered::new();
    let probes = probe_peer(socket, peers);
    tokio::pin!(probes);
    let mut probing = true;
    loop {
        tokio::select! {
            conn = endpoint.accept(), if incoming.len()<16 => {
                let Some(conn)=conn else {return Err(QuicError::Closed)};
                if let Ok(connecting)=conn.accept(){
                    incoming.push(tokio::time::timeout(PREAMBLE_TIMEOUT,selected_connection(connecting,proof)));
                }
            }
            Some(result) = incoming.next(), if !incoming.is_empty() => {
                if let Ok(Some(conn))=result {return Ok(conn);}
            }
            _=&mut probes, if probing=>probing=false,
        }
    }
}

/// 构造高吞吐 QUIC transport 配置：BBR + 大窗口 + PMTUD + 低 ACK 延迟。
fn transport_config(
    congestion: CongestionControl,
    initial_rtt: Duration,
    initial_mtu: u16,
    mtu_limit: u16,
    tuning: crate::options::TransferTuning,
) -> Arc<quinn::TransportConfig> {
    let mut config = quinn::TransportConfig::default();
    config.max_idle_timeout(Some(
        tuning
            .idle_timeout
            .try_into()
            .expect("validated idle timeout fits QUIC VarInt"),
    ));
    config.stream_receive_window(
        VarInt::from_u64(tuning.window).expect("validated window fits QUIC VarInt"),
    );
    config.receive_window(
        VarInt::from_u64(tuning.connection_window())
            .expect("validated connection window fits QUIC VarInt"),
    );
    config.send_window(tuning.connection_window());
    config.keep_alive_interval((!tuning.keepalive.is_zero()).then_some(tuning.keepalive));
    crate::log_debug!(
        ?tuning,
        connection_window = tuning.connection_window(),
        "QUIC tuning applied"
    );
    config.initial_rtt(initial_rtt);
    // 八条数据流加一条控制流；不按发送端偏好降低对端的合法并发额度。
    config.max_concurrent_uni_streams(VarInt::from_u32(1));
    config.max_concurrent_bidi_streams(VarInt::from_u32(MAX_CONCURRENT_BIDI));
    config.min_mtu(DEFAULT_MTU);
    config.initial_mtu(initial_mtu.clamp(DEFAULT_MTU, mtu_limit));
    let mut discovery = quinn::MtuDiscoveryConfig::default();
    discovery.upper_bound(mtu_limit);
    config.mtu_discovery_config(Some(discovery));

    // ACK 频率扩展：更快反馈带宽/RTT 样本，代价是多一点 ACK 流量。
    let mut ack = quinn::AckFrequencyConfig::default();
    ack.max_ack_delay(Some(Duration::from_millis(5)));
    config.ack_frequency_config(Some(ack));

    match congestion {
        CongestionControl::Bbr => {
            config.congestion_controller_factory(Arc::new(quinn::congestion::BbrConfig::default()));
        }
        CongestionControl::Cubic => {
            config
                .congestion_controller_factory(Arc::new(quinn::congestion::CubicConfig::default()));
        }
        CongestionControl::NewReno => {
            config.congestion_controller_factory(Arc::new(
                quinn::congestion::NewRenoConfig::default(),
            ));
        }
    }
    Arc::new(config)
}

#[cfg(test)]
mod tests {
    #[test]
    fn family_uses_actual_peer_and_normalizes_mapped_ipv4() {
        for (ip, family) in [
            ("127.0.0.1:42", "IPv4"),
            ("[::ffff:127.0.0.1]:42", "IPv4"),
            ("[::1]:42", "IPv6"),
        ] {
            assert_eq!(super::peer_family(ip.parse().unwrap()), family);
        }
    }

    use super::*;
    use std::net::SocketAddrV6;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn loopback_transport() -> QuicTransport {
        let mut t = QuicTransport::new();
        t.set_udp_bind(Some(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 0, 0, 0).into()));
        t
    }

    #[tokio::test]
    async fn changing_prepared_options_requires_prepare_and_revalidates() {
        use crate::options::{IpFamily, TransferTuning};
        let mut transport = loopback_transport();
        let endpoint = transport.prepare().await.unwrap();
        transport.set_transfer_options(IpFamily::V6, TransferTuning::default());
        assert!(transport.socket.is_none());
        let error = transport
            .establish(Role::Receiver, &[0; 32], &endpoint)
            .await
            .err();
        assert!(matches!(error, Some(QuicError::NotPrepared)));
        transport.set_transfer_options(
            IpFamily::V6,
            TransferTuning {
                window: u64::MAX,
                ..Default::default()
            },
        );
        let error = transport
            .establish(Role::Receiver, &[0; 32], &endpoint)
            .await
            .err();
        assert!(matches!(error, Some(QuicError::Config(_))));
    }

    /// 两个 QUICTransport 在本机回环完成 TLS 握手 + 双向流传输。
    #[tokio::test]
    async fn end_to_end_stream() {
        for (tx_cap, rx_cap) in [(1452, 1200), (1280, 1452), (1452, 1452)] {
            transfer_at_mtu_cap(tx_cap, rx_cap).await;
        }
    }
    async fn transfer_at_mtu_cap(tx_cap: u16, rx_cap: u16) {
        let cap = tx_cap.min(rx_cap);
        let mut tx = loopback_transport();
        let mut rx = loopback_transport();
        tx.set_mtu_limit(tx_cap);
        rx.set_mtu_limit(rx_cap);
        tx.set_credential_fingerprint([0x11; 32]);
        rx.set_credential_fingerprint([0x11; 32]);
        let tx_ep = tx.prepare().await.unwrap();
        let rx_ep = rx.prepare().await.unwrap();
        let psk = crate::crypto::kdf::derive_wg_psk(&[0x77; 32], 9);

        let mut tx_conn = tx.establish(Role::Sender, &psk, &rx_ep).await.unwrap();
        let rx_conn = rx.establish(Role::Receiver, &psk, &tx_ep).await.unwrap();

        // QUIC 的 accept_bi 在收到第一条 STREAM 帧时才会返回；因此客户端必须在
        // listen 的同时就开始写，不能先 join(listen, dial) 再写。
        let data = vec![0x5a_u8; 2 * 1024 * 1024];
        let expected = data.clone();
        let client_task = tokio::spawn(async move {
            let mut client_conn = rx_conn;
            let mut client = client_conn.dial().await.unwrap();
            client.write_all(&data).await.unwrap();
            client.shutdown().await.unwrap();
            client_conn
        });

        let mut server = tokio::time::timeout(Duration::from_secs(20), tx_conn.listen())
            .await
            .expect("QUIC 握手/建流超时")
            .unwrap();
        let mut got = Vec::with_capacity(expected.len());
        tokio::time::timeout(Duration::from_secs(30), server.read_to_end(&mut got))
            .await
            .expect("QUIC 数据传输超时")
            .unwrap();
        assert_eq!(got.len(), expected.len());
        assert_eq!(got, expected);

        let mut rx_conn = client_task.await.unwrap();
        for connection in [&mut tx_conn, &mut rx_conn] {
            let mtu = connection
                .connection()
                .await
                .unwrap()
                .stats()
                .path
                .current_mtu;
            assert!((1200..=cap).contains(&mtu), "MTU {mtu} exceeds cap {cap}");
        }
        tx_conn.shutdown().await.unwrap();
        rx_conn.shutdown().await.unwrap();
    }

    #[test]
    fn a_stateless_reset_does_not_prove_the_peer_cancelled() {
        let err = map_read_error(quinn::ReadError::ConnectionLost(
            quinn::ConnectionError::Reset,
        ));
        assert!(!crate::transport::iface::is_peer_cancelled(&err));
    }

    /// 对端主动取消时，流上的 io error 必须带 peer-cancelled marker。
    #[tokio::test]
    async fn peer_cancel_maps_to_marker() {
        let mut tx = loopback_transport();
        let mut rx = loopback_transport();
        tx.set_credential_fingerprint([0x12; 32]);
        rx.set_credential_fingerprint([0x12; 32]);
        let tx_ep = tx.prepare().await.unwrap();
        let rx_ep = rx.prepare().await.unwrap();
        let psk = crate::crypto::kdf::derive_wg_psk(&[0x34; 32], 12);
        let mut tx_conn = tx.establish(Role::Sender, &psk, &rx_ep).await.unwrap();
        let mut rx_conn = rx.establish(Role::Receiver, &psk, &tx_ep).await.unwrap();

        let (server, client) = tokio::time::timeout(Duration::from_secs(20), async {
            tokio::join!(tx_conn.listen(), rx_conn.dial())
        })
        .await
        .expect("QUIC 建流超时");
        let _server = server.unwrap();
        let mut client = client.unwrap();

        tx_conn.abort_handle().abort();
        let mut buf = [0u8; 1];
        let error = tokio::time::timeout(Duration::from_secs(10), client.read(&mut buf))
            .await
            .expect("取消后读应返回")
            .expect_err("取消后读应报错");
        assert!(
            crate::transport::iface::is_peer_cancelled(&error),
            "取消错误必须带 peer-cancelled marker: {error}"
        );
    }
}
