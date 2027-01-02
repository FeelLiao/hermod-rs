//! WSS /device v2. A single connection carries one authenticated, cancellable
//! intent, and never carries file contents or plaintext endpoint addresses.
use super::client::{self, ObservedAddrs, WsStream};
use crate::{
    config::Config,
    identity::{DeviceId, Identity},
    options::IpFamily,
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Frame;

pub const VERSION: u8 = 2;
pub const MAX_MESSAGE_SIZE: usize = 64 * 1024;
pub const REGISTER_DOMAIN: &[u8] = b"hermod/device/register/v2";
const IO_TIMEOUT: Duration = Duration::from_secs(10);
const HEARTBEAT: Duration = Duration::from_secs(25);

/// No Debug implementation: these messages can carry pairing-specific routing
/// tags and one-time channel capabilities.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum DeviceMessage {
    Challenge {
        version: u8,
        challenge: String,
    },
    Register {
        version: u8,
        id: DeviceId,
        pubkey: String,
        sig: String,
        sending: bool,
    },
    Registered {
        version: u8,
    },
    Wait {
        route: String,
        task: String,
        generation: u64,
    },
    Offer {
        route: String,
        task: String,
        generation: u64,
    },
    Waiting {},
    Renew {},
    Renewed {},
    Matched {
        match_id: String,
    },
    Channel {
        match_id: String,
        channel_id: u16,
        channel_token: String,
    },
    Join {
        match_id: String,
        channel_id: u16,
    },
    Published {},
    Cancel {},
    Cancelled {},
    Decline {},
    Declined {},
    Disconnected {},
    Error {
        code: String,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error(transparent)]
    Client(#[from] client::ClientError),
    #[error("incompatible device control protocol")]
    Protocol,
    #[error("device operation rejected: {0}")]
    Rejected(String),
    #[error("device control timed out")]
    Timeout,
    #[error("device control disconnected")]
    Disconnected,
    #[error("the peer declined this transfer")]
    Declined,
    #[error("the peer cancelled this transfer")]
    Cancelled,
    #[error("device or signaling service busy")]
    Busy,
    #[error("device pairing is no longer valid")]
    PairingChanged,
    #[error("device authentication timed out")]
    AuthTimeout,
}

impl DeviceError {
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Client(e) => e.is_retryable(),
            Self::Timeout | Self::Disconnected | Self::Busy => true,
            _ => false,
        }
    }
}

/// Key possession for this challenge and role. A public device ID alone grants
/// no registration ownership or access to any other device.
pub fn registration_message(challenge: &[u8; 32], id: DeviceId, sending: bool) -> Vec<u8> {
    let mut message = b"/device\0".to_vec();
    message.push(VERSION);
    message.push(u8::from(sending));
    message.extend_from_slice(id.to_string().as_bytes());
    message.push(0);
    message.extend_from_slice(challenge);
    message
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn unhex<const N: usize>(value: &str) -> Option<[u8; N]> {
    if value.len() != N * 2 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut result = [0; N];
    for (i, byte) in result.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(result)
}

/// No background reader survives dropping the parent transfer future.
pub struct DeviceControl {
    stream: WsStream,
    sending: bool,
}

impl DeviceControl {
    pub async fn connect(
        config: &Config,
        family: IpFamily,
        identity: &Identity,
        sending: bool,
    ) -> Result<Self, DeviceError> {
        tokio::time::timeout(
            Duration::from_secs(15),
            Self::connect_inner(config, family, identity, sending),
        )
        .await
        .map_err(|_| DeviceError::Timeout)?
    }

    async fn connect_inner(
        config: &Config,
        family: IpFamily,
        identity: &Identity,
        sending: bool,
    ) -> Result<Self, DeviceError> {
        let stream = client::connect_service(config, "/device", family).await?;
        let mut control = Self { stream, sending };
        let challenge = match control.next_event().await? {
            DeviceMessage::Challenge {
                version: VERSION,
                challenge,
            } => unhex::<32>(&challenge).ok_or(DeviceError::Protocol)?,
            _ => return Err(DeviceError::Protocol),
        };
        let id = identity.device_id();
        let sig = identity
            .sign(
                REGISTER_DOMAIN,
                &registration_message(&challenge, id, sending),
            )
            .map_err(|_| DeviceError::Protocol)?;
        control
            .send(DeviceMessage::Register {
                version: VERSION,
                id,
                pubkey: hex(&identity.public_key()),
                sig: hex(&sig),
                sending,
            })
            .await?;
        match control.next_event().await? {
            DeviceMessage::Registered { version: VERSION } => Ok(control),
            _ => Err(DeviceError::Protocol),
        }
    }

    async fn send(&mut self, message: DeviceMessage) -> Result<(), DeviceError> {
        let json = serde_json::to_string(&message).map_err(|_| DeviceError::Protocol)?;
        if json.len() > MAX_MESSAGE_SIZE {
            return Err(DeviceError::Protocol);
        }
        tokio::time::timeout(IO_TIMEOUT, self.stream.send(Frame::text(json)))
            .await
            .map_err(|_| DeviceError::Timeout)?
            .map_err(client::ClientError::from)?;
        Ok(())
    }

    pub async fn register_intent(
        &mut self,
        route: &[u8; 32],
        task: &[u8; 16],
        generation: u64,
    ) -> Result<(), DeviceError> {
        let route = hex(route);
        let task = hex(task);
        self.send(if self.sending {
            DeviceMessage::Offer {
                route,
                task,
                generation,
            }
        } else {
            DeviceMessage::Wait {
                route,
                task,
                generation,
            }
        })
        .await?;
        match tokio::time::timeout(IO_TIMEOUT, self.next_event())
            .await
            .map_err(|_| DeviceError::Timeout)??
        {
            DeviceMessage::Waiting {} => Ok(()),
            _ => Err(DeviceError::Protocol),
        }
    }

    /// Waiting has no user deadline here. Only an outstanding heartbeat does.
    pub async fn wait_for_match(&mut self) -> Result<[u8; 16], DeviceError> {
        loop {
            if let Some(matched) = self.wait_or_renew().await? {
                return Ok(matched);
            }
        }
    }

    /// None indicates a successful renewal, when we can recheck authorization.
    pub(crate) async fn wait_or_renew(&mut self) -> Result<Option<[u8; 16]>, DeviceError> {
        let (message, renewed) = match tokio::time::timeout(HEARTBEAT, self.next_event()).await {
            Ok(event) => (event?, false),
            Err(_) => {
                self.send(DeviceMessage::Renew {}).await?;
                let message = tokio::time::timeout(IO_TIMEOUT, self.next_event())
                    .await
                    .map_err(|_| DeviceError::Timeout)??;
                (message, true)
            }
        };
        match message {
            DeviceMessage::Matched { match_id } => {
                unhex(&match_id).map(Some).ok_or(DeviceError::Protocol)
            }
            DeviceMessage::Renewed {} if renewed => Ok(None),
            _ => Err(DeviceError::Protocol),
        }
    }

    pub async fn publish(
        &mut self,
        matched: &[u8; 16],
        channel_id: u16,
        channel_token: String,
    ) -> Result<(), DeviceError> {
        self.send(DeviceMessage::Channel {
            match_id: hex(matched),
            channel_id,
            channel_token,
        })
        .await?;
        loop {
            match self.next_event().await? {
                DeviceMessage::Renewed {} => continue,
                DeviceMessage::Published {} => return Ok(()),
                _ => return Err(DeviceError::Protocol),
            }
        }
    }

    pub async fn channel(&mut self, matched: &[u8; 16]) -> Result<u16, DeviceError> {
        loop {
            match self.next_event().await? {
                DeviceMessage::Renewed {} => continue,
                DeviceMessage::Join {
                    match_id,
                    channel_id,
                } if match_id == hex(matched) && channel_id != 0 => return Ok(channel_id),
                _ => return Err(DeviceError::Protocol),
            }
        }
    }

    pub async fn cancel(&mut self) -> Result<(), DeviceError> {
        self.send(DeviceMessage::Cancel {}).await
    }
    pub async fn decline(&mut self) -> Result<(), DeviceError> {
        self.send(DeviceMessage::Decline {}).await
    }

    /// Monitor the control plane during the short /ws authentication window.
    /// A heartbeat reply may already be in flight when the match arrives.
    pub(crate) async fn terminal(&mut self) -> DeviceError {
        loop {
            match self.next_event().await {
                Ok(DeviceMessage::Renewed {}) => continue,
                Ok(_) => return DeviceError::Protocol,
                Err(error) => return error,
            }
        }
    }

    async fn next_event(&mut self) -> Result<DeviceMessage, DeviceError> {
        loop {
            match self.stream.next().await {
                Some(Ok(Frame::Text(text))) if text.len() <= MAX_MESSAGE_SIZE => {
                    let message = serde_json::from_str(&text).map_err(|_| DeviceError::Protocol)?;
                    return match message {
                        DeviceMessage::Error { code } => Err(match code.as_str() {
                            "busy" => DeviceError::Busy,
                            "channel_not_owned" => DeviceError::Rejected(code),
                            _ => DeviceError::Protocol,
                        }),
                        DeviceMessage::Cancelled {} => Err(DeviceError::Cancelled),
                        DeviceMessage::Declined {} => Err(DeviceError::Declined),
                        DeviceMessage::Disconnected {} => Err(DeviceError::Disconnected),
                        other => Ok(other),
                    };
                }
                Some(Ok(Frame::Ping(_) | Frame::Pong(_))) => {
                    self.stream
                        .flush()
                        .await
                        .map_err(client::ClientError::from)?;
                }
                Some(Err(e)) => return Err(client::ClientError::from(e).into()),
                Some(Ok(Frame::Close(_))) | None => return Err(DeviceError::Disconnected),
                _ => return Err(DeviceError::Protocol),
            }
        }
    }
}

/// Only the owner of the corresponding /ws allocation receives the token.
pub async fn allocate_channel(
    stream: &mut WsStream,
    channel_id: u16,
) -> Result<(ObservedAddrs, String), DeviceError> {
    client::send_message(stream, &super::protocol::Message::allocate(channel_id)).await?;
    let response = client::recv_message(stream).await?;
    if response.msg_type == super::protocol::MsgType::Error {
        return Err(DeviceError::Busy);
    }
    if response.msg_type != super::protocol::MsgType::Ok {
        return Err(DeviceError::Protocol);
    }
    let value: serde_json::Value =
        serde_json::from_slice(&response.payload).map_err(|_| DeviceError::Protocol)?;
    let token = value
        .get("device_call_token")
        .and_then(|v| v.as_str())
        .filter(|v| unhex::<32>(v).is_some())
        .ok_or(DeviceError::Protocol)?
        .to_owned();
    let observed = serde_json::from_value(value).map_err(|_| DeviceError::Protocol)?;
    Ok((observed, token))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_hex_and_unknown_fields() {
        assert_eq!(unhex::<2>("01ff"), Some([1, 255]));
        assert_eq!(unhex::<2>("01fg"), None);
        assert_eq!(unhex::<2>("01"), None);
        assert!(serde_json::from_str::<DeviceMessage>(r#"{"type":"renew","extra":1}"#).is_err());
    }
}
