//! Paired sends and receives meet via a private route on /device. No /ws
//! channel, transport endpoint or file metadata is created while waiting.
use super::*;
use crate::{
    contacts::{Contacts, Pairing},
    identity::Identity,
    signal::device::{self as control, DeviceControl, DeviceError},
};
use futures_util::FutureExt;
use hkdf::Hkdf;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceWaitStatus {
    Connecting,
    Waiting,
    Reconnecting { attempt: u32, retry_after_ms: u64 },
    Authenticating,
}

/// Code-only sends do not accept a competing paired receiver. Retain the
/// previous API as a thin wrapper for callers which supply a transfer code.
pub async fn sender_dual_session(
    config: &Config,
    code: &str,
    opts: &SessionOptions,
    _identity: &Identity,
    _contacts: &Contacts,
    on_ready: impl FnOnce() + Send,
) -> Result<TxSession, SessionError> {
    sender_session_with_ready(config, code, opts, on_ready).await
}

/// Give exactly this paired receiver access to one transfer, in either order.
pub async fn sender_targeted_session(
    config: &Config,
    peer: &Pairing,
    opts: &SessionOptions,
    identity: &Identity,
    contacts: &Contacts,
    on_status: impl FnMut(DeviceWaitStatus) + Send,
) -> Result<TxSession, SessionError> {
    let session = targeted_session(
        config,
        peer,
        opts,
        identity,
        contacts,
        Role::Sender,
        on_status,
    )
    .await?;
    Ok(TxSession {
        conn: session.conn,
        token: session.token,
    })
}

pub async fn receiver_device_session(
    config: &Config,
    peer: &Pairing,
    opts: &SessionOptions,
    identity: &Identity,
    contacts: &Contacts,
) -> Result<RxSession, SessionError> {
    receiver_device_session_with_status(config, peer, opts, identity, contacts, |_| {}).await
}

/// Drop this future to cancel the reservation, including during reconnect.
pub async fn receiver_device_session_with_status(
    config: &Config,
    peer: &Pairing,
    opts: &SessionOptions,
    identity: &Identity,
    contacts: &Contacts,
    on_status: impl FnMut(DeviceWaitStatus) + Send,
) -> Result<RxSession, SessionError> {
    targeted_session(
        config,
        peer,
        opts,
        identity,
        contacts,
        Role::Receiver,
        on_status,
    )
    .await
}

/// Pairing secrets are random and shared only by the two devices. A routing
/// capability has a separate purpose from the end-to-end PAKE password.
/// Binding the ordered public keys yields disjoint routes for A→B and B→A.
fn route(peer: &Pairing, identity: &Identity, role: Role) -> [u8; 32] {
    let local = identity.public_key();
    let other = peer.contact().public_key;
    let (sender, receiver) = match role {
        Role::Sender => (local, other),
        Role::Receiver => (other, local),
    };
    let mut route = [0u8; 32];
    Hkdf::<Sha256>::new(None, peer.secret())
        .expand_multi_info(&[b"hermod/paired-route/v2", &sender, &receiver], &mut route)
        .expect("32-byte HKDF output");
    route
}

fn retry_delay(attempt: u32) -> Duration {
    if attempt <= 1 {
        return Duration::ZERO;
    }
    let mut jitter = [0u8; 2];
    let _ = getrandom::fill(&mut jitter);
    let jitter = u64::from(u16::from_be_bytes(jitter)) % 401;
    let base = 1_u64 << (attempt - 2).min(5);
    Duration::from_millis(base.min(30) * (800 + jitter)).min(Duration::from_secs(30))
}

async fn pairing_current(contacts: &Contacts, peer: &Pairing) -> bool {
    let store = contacts.clone();
    let expected = peer.contact().device_id;
    let active = tokio::task::spawn_blocking(move || store.lookup(expected)).await;
    matches!(active, Ok(Ok(ref current))
        if current.contact().pairing_id == peer.contact().pairing_id
            && current.contact().public_key == peer.contact().public_key
            && current.secret() == peer.secret())
}

/// The CLI and GUI cancel setup by dropping its future. Only that path should
/// send Cancel: a network error must remain eligible for automatic reconnect.
struct CancelOnDrop(Option<DeviceControl>);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        let (Some(mut conn), Ok(runtime)) = (self.0.take(), tokio::runtime::Handle::try_current())
        else {
            return;
        };
        // Try to flush before returning, even when the CLI runtime is exiting.
        // Under backpressure the only deferred work is this bounded write.
        let mut cancel = Box::pin(async move {
            let _ = tokio::time::timeout(Duration::from_millis(500), conn.cancel()).await;
        });
        if cancel.as_mut().now_or_never().is_none() {
            runtime.spawn(cancel);
        }
    }
}

async fn targeted_session(
    config: &Config,
    peer: &Pairing,
    opts: &SessionOptions,
    identity: &Identity,
    contacts: &Contacts,
    role: Role,
    mut on_status: impl FnMut(DeviceWaitStatus) + Send,
) -> Result<RxSession, SessionError> {
    opts.validate_for(opts.transport.unwrap_or(TransportKind::Quic))
        .map_err(SessionError::Options)?;
    let mut task = [0; 16];
    getrandom::fill(&mut task).map_err(|_| DeviceError::Protocol)?;
    let route = route(peer, identity, role);
    let mut attempt = 0u32;
    let mut generation = 0u64;
    on_status(DeviceWaitStatus::Connecting);
    loop {
        generation += 1;
        let result = async {
            if !pairing_current(contacts, peer).await {
                return Err(DeviceError::PairingChanged.into());
            }
            let conn = DeviceControl::connect(
                config,
                crate::options::IpFamily::Auto,
                identity,
                role == Role::Sender,
            )
            .await?;
            let mut guard = CancelOnDrop(Some(conn));
            let conn = guard.0.as_mut().expect("armed control");
            let result = async {
                conn.register_intent(&route, &task, generation).await?;
                on_status(DeviceWaitStatus::Waiting);
                let matched = loop {
                    let event = conn.wait_or_renew().await?;
                    // A separate process may revoke or replace pairing while we wait.
                    if !pairing_current(contacts, peer).await {
                        let _ = conn.decline().await;
                        return Err(DeviceError::PairingChanged.into());
                    }
                    if let Some(matched) = event {
                        break matched;
                    }
                };
                on_status(DeviceWaitStatus::Authenticating);
                let establish = async {
                    let (channel, sender) = if role == Role::Sender {
                        let (ws, channel, observed, token) = tokio::select! {
                            biased;
                            error = conn.terminal() => return Err(error.into()),
                            allocation = allocate(config) => allocation?,
                        };
                        conn.publish(&matched, channel, token).await?;
                        (channel, Some((ws, observed)))
                    } else {
                        (conn.channel(&matched).await?, None)
                    };
                    monitor_cancel(conn, async {
                        let (mut ws, observed, key) =
                            handshake(config, peer, channel, sender, &matched).await?;
                        let candidate = super::device::authenticate_device_candidate(
                            &mut ws,
                            channel,
                            &key,
                            observed,
                            role,
                            opts,
                            identity,
                            contacts,
                            Some(peer),
                        )
                        .await?;
                        candidate.finish(&mut ws, channel, &key, contacts).await
                    })
                    .await
                };
                tokio::time::timeout(Duration::from_secs(25), establish)
                    .await
                    .map_err(|_| DeviceError::AuthTimeout)?
            }
            .await;
            guard.0.take();
            result
        }
        .await;
        match &result {
            Err(SessionError::Device(error)) if error.is_retryable() => {}
            Err(SessionError::Signal(error)) if error.is_retryable() => {}
            _ => return result,
        }
        attempt = attempt.saturating_add(1);
        let delay = retry_delay(attempt);
        on_status(DeviceWaitStatus::Reconnecting {
            attempt,
            retry_after_ms: delay.as_millis() as u64,
        });
        tokio::time::sleep(delay).await;
    }
}

/// After publication the /ws connection is sufficient to finish setup even
/// if /device goes away. An explicit peer cancellation still takes priority.
async fn monitor_cancel(
    conn: &mut DeviceControl,
    setup: impl Future<Output = Result<RxSession, SessionError>>,
) -> Result<RxSession, SessionError> {
    tokio::pin!(setup);
    let result = tokio::select! {
        biased;
        error = conn.terminal() => return match error {
            DeviceError::Cancelled | DeviceError::Declined => Err(error.into()),
            _ => setup.await,
        },
        result = &mut setup => result,
    };
    // Dropping setup closes /ws too. Its failure may arrive a little earlier
    // than the peer's cancellation on the independent control socket.
    if result.is_err()
        && let Ok(error @ (DeviceError::Cancelled | DeviceError::Declined)) =
            tokio::time::timeout(Duration::from_millis(500), conn.terminal()).await
    {
        return Err(error.into());
    }
    result
}

async fn handshake(
    config: &Config,
    peer: &Pairing,
    channel: u16,
    sender: Option<(WsStream, ObservedAddrs)>,
    matched: &[u8; 16],
) -> Result<(WsStream, ObservedAddrs, [u8; 32]), SessionError> {
    // Bind the channel handshake to this particular match. The route alone
    // never authorizes a transfer or supplies enough material to join it.
    let mut session_secret = [0; 32];
    Hkdf::<Sha256>::new(Some(matched), peer.secret())
        .expand(b"hermod/paired-channel/v2", &mut session_secret)
        .expect("32-byte HKDF output");
    let password = control::hex(&session_secret);
    let Some((mut ws, observed)) = sender else {
        let mut ws = open(config).await?;
        let (key, observed) = client::receiver_handshake(&mut ws, channel, &password).await?;
        return Ok((ws, observed, key));
    };
    client::wait_ready(&mut ws).await?;
    let (session, public) = crate::crypto::cpace::init(&password, channel, Role::Sender)
        .map_err(client::ClientError::from)?;
    client::send_blob(&mut ws, channel, &public).await?;
    let remote = client::recv_blob(&mut ws).await?;
    let point: [u8; 65] = remote
        .as_slice()
        .try_into()
        .map_err(|_| client::ClientError::InvalidBlob(remote.len()))?;
    let key = session.finish(&point).map_err(client::ClientError::from)?;
    Ok((ws, observed, key))
}

async fn allocate(config: &Config) -> Result<(WsStream, u16, ObservedAddrs, String), SessionError> {
    // Allocate only after matching. The server consumes the channel capability
    // before delivering it to the reserved receiver.
    for _ in 0..8 {
        let mut random = [0; 2];
        getrandom::fill(&mut random).map_err(|_| DeviceError::Protocol)?;
        let channel = u16::from_be_bytes(random).max(1);
        let mut ws = open(config).await?;
        let (observed, token) = match control::allocate_channel(&mut ws, channel).await {
            Ok(value) => value,
            Err(DeviceError::Busy) => continue,
            Err(error) => return Err(error.into()),
        };
        return Ok((ws, channel, observed, token));
    }
    Err(DeviceError::Busy.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconnect_is_immediate_then_backed_off_and_capped() {
        assert!(retry_delay(1).is_zero());
        for attempt in 2..=12 {
            let delay = retry_delay(attempt);
            assert!(delay >= Duration::from_millis(800));
            assert!(delay <= Duration::from_secs(30));
        }
    }
}
