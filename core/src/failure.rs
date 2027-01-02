//! Stable, non-sensitive failures for the CLI and GUI. Do not forward peer strings.
use crate::{
    orchestrate::OrchestrateError,
    session::SessionError,
    signal::{
        client::{ClientError, ProbeError},
        device::DeviceError,
    },
    transport::{QuicError, TransportError},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Failure {
    pub code: &'static str,
    pub message: &'static str,
}
impl Failure {
    pub const fn new(code: &'static str, message: &'static str) -> Self {
        Self { code, message }
    }
    pub const AUTH: Self = Self::new(
        "AUTH_FAILED",
        "Unable to verify this transfer. Check the code or pair the devices again.",
    );
    pub const PAIR: Self = Self::new(
        "PAIRING_CHANGED",
        "Device identity or pairing changed. Verify the other device and pair again.",
    );
    pub const SERVER: Self = Self::new(
        "SIGNAL_CONNECT",
        "Signaling is unavailable. Check your network and server address.",
    );
    pub const TIMEOUT: Self = Self::new(
        "SIGNAL_CONNECT_TIMEOUT",
        "Connecting to the signaling service timed out. Check both address families.",
    );
    pub const VERSION: Self = Self::new(
        "PROTOCOL_UNSUPPORTED",
        "Incompatible protocol. Update both devices and the signaling service.",
    );
    pub const DIRECT: Self = Self::new(
        "DIRECT_FAILED",
        "Unable to connect directly. Check local network access and UDP connectivity.",
    );
    pub const DIRECT_TIMEOUT: Self = Self::new(
        "DIRECT_TIMEOUT",
        "Direct connection timed out. Check UDP connectivity or try the same Wi-Fi.",
    );
    pub const FILE: Self = Self::new(
        "FILE_ACCESS",
        "Cannot access this file or folder. Check permissions and select it again.",
    );
    pub const INTERRUPTED: Self = Self::new(
        "TRANSFER_INTERRUPTED",
        "Transfer interrupted. Check your network and send again.",
    );
    pub const CANCELLED: Self =
        Self::new("PEER_CANCELLED", "The other device cancelled the transfer.");
    pub const DIGEST: Self = Self::new(
        "HASH_MISMATCH",
        "File verification failed. Send the original again.",
    );
    pub const ID: Self = Self::new(
        "DEVICE_ID_UNAVAILABLE",
        "Device ID unavailable. Use a code without pairing.",
    );
    fn signal(e: &ClientError) -> Self {
        use ProbeError as P;
        match e {
            ClientError::Service(p) => match p {
                P::Timeout => Self::TIMEOUT,
                P::Dns => Self::new(
                    "SIGNAL_DNS",
                    "Cannot resolve the server. Check DNS and the hostname.",
                ),
                P::Tls => Self::new(
                    "SIGNAL_CERT_INVALID",
                    "Server certificate check failed. Check the hostname, clock and certificate.",
                ),
                P::Identity | P::Fingerprint => Self::new(
                    "SIGNAL_IDENTITY_CHANGED",
                    "Server identity mismatch. Verify the server with its operator.",
                ),
                P::WebSocket => Self::new(
                    "SIGNAL_UPGRADE",
                    "WebSocket upgrade failed. Check the proxy and server paths.",
                ),
                P::Protocol => Self::VERSION,
                _ => Self::SERVER,
            },
            ClientError::Cpace(_) | ClientError::InvalidBlob(_) => Self::AUTH,
            ClientError::Server(_) => Self::new(
                "SIGNAL_CONNECT",
                "Channel unavailable. Check the transfer code and try again.",
            ),
            _ => Self::SERVER,
        }
    }
    pub fn session(e: &SessionError) -> Self {
        use DeviceError as D;
        use SessionError as S;
        match e {
            S::Signal(e) | S::Device(D::Client(e)) => Self::signal(e),
            S::Device(D::Timeout) => Self::TIMEOUT,
            S::Device(D::Busy) => Self::new("PEER_BUSY", "Device or server busy. Try again later."),
            S::Device(D::Cancelled) => Self::CANCELLED,
            S::Device(D::Declined) => {
                Self::new("PEER_DECLINED", "The other device declined this transfer.")
            }
            S::DeviceIdConflict => Self::new(
                "DEVICE_ID_CONFLICT",
                "Both devices have the same ID. Use a transfer code without pairing.",
            ),
            S::Device(D::PairingChanged) => Self::PAIR,
            S::Device(D::Protocol)
            | S::LegacyPeerTransport { .. }
            | S::BadEndpointHeader(_)
            | S::TransportMismatch { .. } => Self::VERSION,
            S::Device(D::AuthTimeout) | S::Authentication(_) | S::Aead(_) | S::Code(_) => {
                Self::AUTH
            }
            S::Transport(TransportError::Quic(QuicError::VersionMismatch { .. })) => Self::VERSION,
            S::Transport(TransportError::Quic(QuicError::Io(e)))
                if e.kind() == std::io::ErrorKind::AddrNotAvailable =>
            {
                Self::new(
                    "NO_COMMON_ADDRESS",
                    "No compatible address. Choose automatic P2P addressing on both devices.",
                )
            }
            S::Transport(_) => Self::DIRECT,
            _ => Self::SERVER,
        }
    }
    pub fn transfer(e: &OrchestrateError) -> Self {
        use OrchestrateError as O;
        match e {
            O::HandshakeTimeout => Self::DIRECT_TIMEOUT,
            O::Transport(_) => Self::DIRECT,
            O::DigestMismatch => Self::DIGEST,
            O::PeerCancelled => Self::CANCELLED,
            O::ReceiptUnknown => Self::new(
                "RECEIPT_UNKNOWN",
                "Missing receipt. Check the recipient's inbox before resending.",
            ),
            O::Io(e) if e.kind() == std::io::ErrorKind::StorageFull => Self::new(
                "NO_SPACE",
                "Not enough storage space. Free space and retry.",
            ),
            O::Io(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound
                ) =>
            {
                Self::FILE
            }
            O::Transfer(_) => Self::FILE,
            _ => Self::INTERRUPTED,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_failure_stage() {
        assert_eq!(
            Failure::session(&SessionError::Signal(ClientError::Service(
                ProbeError::Timeout
            )))
            .code,
            "SIGNAL_CONNECT_TIMEOUT"
        );
        assert_eq!(
            Failure::transfer(&OrchestrateError::HandshakeTimeout).code,
            "DIRECT_TIMEOUT"
        );
        let f = Failure::session(&SessionError::Signal(ClientError::Server("secret".into())));
        assert!(!f.message.contains("secret"));
    }
}
