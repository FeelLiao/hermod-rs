//! Single-use, paired rendezvous. Identity claims do not own a global ID.
//! The rendezvous key is opaque, scoped to one direction of one pairing.
use super::{Server, WsStream};
use crate::{
    identity,
    signal::device::{self, DeviceMessage as Msg, REGISTER_DOMAIN, VERSION},
};
use futures_util::{SinkExt, StreamExt};
use std::{collections::HashMap, time::Duration};
use tokio::sync::{Mutex, Semaphore, mpsc};
use tokio::time::{Instant, timeout};
use tokio_tungstenite::tungstenite::Message as Frame;

const MAX_CONNECTIONS: usize = 4096;
const IO_TIMEOUT: Duration = Duration::from_secs(10);
const LEASE: Duration = Duration::from_secs(90);
const MATCH_TTL: Duration = Duration::from_secs(30);
type Route = [u8; 32];

struct Intent {
    conn: u64,
    device: identity::DeviceId,
    public: [u8; 33],
    sending: bool,
    task: [u8; 16],
    generation: u64,
    out: mpsc::Sender<Msg>,
}
enum Slot {
    Waiting(Intent),
    Matched {
        sender: Intent,
        receiver: Intent,
        id: String,
        until: Instant,
        published: bool,
    },
}
type Slots = HashMap<Route, Slot>;
pub(super) struct Devices {
    slots: Mutex<Slots>,
    connections: Semaphore,
}
impl Default for Devices {
    fn default() -> Self {
        Self {
            slots: Mutex::new(HashMap::new()),
            connections: Semaphore::new(MAX_CONNECTIONS),
        }
    }
}

impl Devices {
    async fn insert(&self, route: Route, new: Intent) -> Result<(), ()> {
        use std::collections::hash_map::Entry;
        let mut slots = self.slots.lock().await;
        let mut entry = match slots.entry(route) {
            Entry::Vacant(entry) => {
                entry.insert(Slot::Waiting(new));
                return Ok(());
            }
            Entry::Occupied(entry) => entry,
        };
        let Slot::Waiting(old) = entry.get() else {
            return Err(());
        };
        if old.sending == new.sending {
            // A delayed close from an obsolete socket must not remove a newer
            // registration. Replacements require the same signing key and task.
            if old.device == new.device
                && old.public == new.public
                && old.task == new.task
                && old.generation < new.generation
            {
                entry.insert(Slot::Waiting(new));
                return Ok(());
            }
            return Err(());
        }
        if old.device == new.device || old.public == new.public {
            return Err(());
        }
        let mut id = [0; 16];
        getrandom::fill(&mut id).map_err(|_| ())?;
        let id = device::hex(&id);
        let Slot::Waiting(old) = entry.remove() else {
            unreachable!()
        };
        let msg = Msg::Matched {
            match_id: id.clone(),
        };
        // At most three events per connection: matched, join, terminal.
        // Disconnecting either half drops its outbox and wakes the other half.
        if old.out.try_send(msg.clone()).is_err() {
            slots.insert(route, Slot::Waiting(new));
            return Ok(());
        }
        new.out.try_send(msg).map_err(|_| ())?;
        let (sender, receiver) = if new.sending { (new, old) } else { (old, new) };
        slots.insert(
            route,
            Slot::Matched {
                sender,
                receiver,
                id,
                until: Instant::now() + MATCH_TTL,
                published: false,
            },
        );
        Ok(())
    }

    async fn release(&self, route: Route, conn: u64, reason: Msg) {
        let mut slots = self.slots.lock().await;
        match slots.get(&route) {
            Some(Slot::Waiting(a)) if a.conn == conn => {}
            Some(Slot::Matched {
                sender, receiver, ..
            }) if sender.conn == conn => {
                let _ = receiver.out.try_send(reason);
            }
            Some(Slot::Matched {
                sender, receiver, ..
            }) if receiver.conn == conn => {
                let _ = sender.out.try_send(reason);
            }
            _ => return,
        }
        slots.remove(&route);
    }

    /// Only the matched sender with a live /ws allocation may publish it.
    /// Consume the capability once. Keep both controls until authentication
    /// finishes so either peer can still cancel after channel publication.
    async fn publish(
        &self,
        server: &Server,
        route: Route,
        conn: u64,
        match_id: &str,
        channel_id: u16,
        token: &str,
    ) -> bool {
        let mut waiters = server.waiters.lock().await;
        let Some(owner) = waiters
            .get_mut(&channel_id)
            .and_then(|w| w.iter_mut().find(|x| x.is_sender))
        else {
            return false;
        };
        if channel_id == 0
            || owner.device_call_token.as_deref() != Some(token)
            || !server.store.channel_exists(channel_id)
            || server.store.channel_owner(channel_id) != Some(owner.conn_id)
        {
            return false;
        }
        let mut slots = self.slots.lock().await;
        let Some(Slot::Matched {
            sender,
            receiver,
            id,
            until,
            published,
        }) = slots.get_mut(&route)
        else {
            return false;
        };
        if *published || sender.conn != conn || id != match_id || *until <= Instant::now() {
            return false;
        }
        if receiver
            .out
            .try_send(Msg::Join {
                match_id: id.clone(),
                channel_id,
            })
            .is_err()
        {
            return false;
        }
        owner.device_call_token.take();
        *published = true;
        true
    }

    pub(super) async fn serve(&self, server: &Server, mut ws: WsStream, conn: u64) {
        let Ok(_permit) = self.connections.try_acquire() else {
            let _ = send(
                &mut ws,
                Msg::Error {
                    code: "busy".into(),
                },
            )
            .await;
            return;
        };
        let Ok(Ok((device, public, sending))) = timeout(IO_TIMEOUT, authenticate(&mut ws)).await
        else {
            return;
        };
        let (route, task, generation) = match timeout(IO_TIMEOUT, receive(&mut ws)).await {
            Ok(Ok(Msg::Wait {
                route,
                task,
                generation,
            })) if !sending => (route, task, generation),
            Ok(Ok(Msg::Offer {
                route,
                task,
                generation,
            })) if sending => (route, task, generation),
            _ => return,
        };
        let (Some(route), Some(task)) = (device::unhex::<32>(&route), device::unhex::<16>(&task))
        else {
            return;
        };
        let (out, mut inbox) = mpsc::channel(3);
        if self
            .insert(
                route,
                Intent {
                    conn,
                    device,
                    public,
                    sending,
                    task,
                    generation,
                    out,
                },
            )
            .await
            .is_err()
        {
            let _ = send(
                &mut ws,
                Msg::Error {
                    code: "busy".into(),
                },
            )
            .await;
            return;
        }
        let mut reason = Msg::Disconnected {};
        if send(&mut ws, Msg::Waiting {}).await.is_ok() {
            let mut deadline = Instant::now() + LEASE;
            let mut matched = false;
            loop {
                tokio::select! {
                    biased;
                    _ = tokio::time::sleep_until(deadline) => break,
                    event = inbox.recv() => {
                        let Some(msg) = event else { break };
                        let terminal = !matches!(msg, Msg::Matched { .. } | Msg::Join { .. });
                        if matches!(msg, Msg::Matched { .. }) {
                            matched = true;
                            deadline = Instant::now() + MATCH_TTL;
                        }
                        if send(&mut ws, msg).await.is_err() || terminal {
                            break;
                        }
                    }
                    incoming = receive(&mut ws) => {
                        match incoming {
                            Ok(Msg::Renew {}) => {
                                if !matched {
                                    deadline = Instant::now() + LEASE;
                                }
                                if send(&mut ws, Msg::Renewed {}).await.is_err() {
                                    break;
                                }
                            }
                            Ok(Msg::Channel { match_id, channel_id, channel_token })
                                if matched && sending => {
                                if self
                                    .publish(server, route, conn, &match_id, channel_id, &channel_token)
                                    .await
                                {
                                    if send(&mut ws, Msg::Published {}).await.is_ok() {
                                        continue;
                                    }
                                    break;
                                }
                                // A cancellation can win the slot lock while
                                // publish is checking the channel capability.
                                let reply = inbox.try_recv().unwrap_or_else(|_| {
                                    Msg::Error { code: "channel_not_owned".into() }
                                });
                                let _ = send(&mut ws, reply).await;
                                break;
                            }
                            Ok(Msg::Cancel {}) => {
                                reason = Msg::Cancelled {};
                                break;
                            }
                            Ok(Msg::Decline {}) => {
                                reason = Msg::Declined {};
                                break;
                            }
                            _ => break,
                        }
                    }
                }
            }
        }
        self.release(route, conn, reason).await;
        let _ = timeout(IO_TIMEOUT, ws.close(None)).await;
    }
}

async fn authenticate(ws: &mut WsStream) -> Result<(identity::DeviceId, [u8; 33], bool), ()> {
    let mut nonce = [0; 32];
    getrandom::fill(&mut nonce).map_err(|_| ())?;
    send(
        ws,
        Msg::Challenge {
            version: VERSION,
            challenge: device::hex(&nonce),
        },
    )
    .await?;
    let Msg::Register {
        version: VERSION,
        id,
        pubkey,
        sig,
        sending,
    } = receive(ws).await?
    else {
        return Err(());
    };
    let public = device::unhex::<33>(&pubkey).ok_or(())?;
    let signature = device::unhex::<64>(&sig).ok_or(())?;
    identity::verify(
        &public,
        REGISTER_DOMAIN,
        &device::registration_message(&nonce, id, sending),
        &signature,
    )
    .map_err(|_| ())?;
    send(ws, Msg::Registered { version: VERSION }).await?;
    Ok((id, public, sending))
}

async fn send(ws: &mut WsStream, message: Msg) -> Result<(), ()> {
    let json = serde_json::to_string(&message).map_err(|_| ())?;
    timeout(IO_TIMEOUT, ws.send(Frame::text(json)))
        .await
        .map_err(|_| ())?
        .map_err(|_| ())
}

async fn receive(ws: &mut WsStream) -> Result<Msg, ()> {
    loop {
        match ws.next().await {
            Some(Ok(Frame::Text(text))) if text.len() <= device::MAX_MESSAGE_SIZE => {
                return serde_json::from_str(&text).map_err(|_| ());
            }
            Some(Ok(Frame::Ping(_) | Frame::Pong(_))) => {
                timeout(IO_TIMEOUT, ws.flush())
                    .await
                    .map_err(|_| ())?
                    .map_err(|_| ())?;
            }
            _ => return Err(()),
        }
    }
}
