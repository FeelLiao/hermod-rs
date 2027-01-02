//! WSS /device v2 registration, owner token, leases, and terminal events.
use futures_util::{SinkExt, StreamExt};
use hermod_core::{
    identity::Identity,
    options::IpFamily,
    signal::{
        client,
        device::{
            DeviceControl, DeviceError, DeviceMessage, REGISTER_DOMAIN, VERSION, allocate_channel,
            registration_message,
        },
    },
    transfer::hex,
};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Frame;
#[path = "support/device_relay.rs"]
mod relay;
use relay::Fixture;

async fn control(fx: &Fixture, id: &Identity, sending: bool) -> DeviceControl {
    DeviceControl::connect(&fx.config, IpFamily::Auto, id, sending)
        .await
        .unwrap()
}

#[tokio::test]
async fn registration_is_bound_to_both_nonce_and_role() {
    let fx = Fixture::new().await;
    let (a, _) = fx.device("a");
    for replay in [false, true] {
        let mut ws = client::connect_service(&fx.config, "/device", IpFamily::Auto)
            .await
            .unwrap();
        let msg: DeviceMessage =
            serde_json::from_str(ws.next().await.unwrap().unwrap().to_text().unwrap()).unwrap();
        let DeviceMessage::Challenge { challenge, .. } = msg else {
            panic!("missing challenge")
        };
        let mut nonce = [0; 32];
        for (index, b) in nonce.iter_mut().enumerate() {
            *b = u8::from_str_radix(&challenge[2 * index..2 * index + 2], 16).unwrap();
        }
        if replay {
            nonce[0] ^= 1;
        }
        let sig = a
            .sign(
                REGISTER_DOMAIN,
                &registration_message(&nonce, a.device_id(), true),
            )
            .unwrap();
        let msg = DeviceMessage::Register {
            version: VERSION,
            id: a.device_id(),
            pubkey: hex(&a.public_key()),
            sig: hex(&sig),
            sending: replay,
        };
        ws.send(Frame::text(serde_json::to_string(&msg).unwrap()))
            .await
            .unwrap();
        assert!(!matches!(
            tokio::time::timeout(Duration::from_secs(2), ws.next())
                .await
                .unwrap(),
            Some(Ok(Frame::Text(_)))
        ));
    }
}

async fn matched(
    fx: &Fixture,
    a: &Identity,
    b: &Identity,
    n: u8,
) -> (DeviceControl, DeviceControl, [u8; 16]) {
    let mut tx = control(fx, a, true).await;
    let mut rx = control(fx, b, false).await;
    rx.register_intent(&[n; 32], &[1; 16], 1).await.unwrap();
    tx.register_intent(&[n; 32], &[2; 16], 1).await.unwrap();
    let ticket = tx.wait_for_match().await.unwrap();
    assert_eq!(rx.wait_for_match().await.unwrap(), ticket);
    (tx, rx, ticket)
}

#[tokio::test]
async fn only_current_matched_sender_can_use_a_valid_channel_capability_once() {
    let fx = Fixture::new().await;
    let (a, _) = fx.device("a");
    let (b, _) = fx.device("b");
    let mut ws = client::connect_service(&fx.config, "/ws", IpFamily::Auto)
        .await
        .unwrap();
    let (_, token) = allocate_channel(&mut ws, 1200).await.unwrap();
    let (mut tx, _rx, ticket) = matched(&fx, &a, &b, 1).await;
    assert!(matches!(
        tx.publish(&ticket, 1200, "00".repeat(32)).await,
        Err(DeviceError::Rejected(_))
    ));
    let (mut tx, _rx, _) = matched(&fx, &a, &b, 2).await;
    assert!(matches!(
        tx.publish(&ticket, 1200, token.clone()).await,
        Err(DeviceError::Rejected(_))
    ));
    let (mut tx, mut rx, ticket) = matched(&fx, &a, &b, 3).await;
    tx.publish(&ticket, 1200, token.clone()).await.unwrap();
    assert_eq!(rx.channel(&ticket).await.unwrap(), 1200);
    let (mut tx, _rx, ticket) = matched(&fx, &a, &b, 4).await;
    assert!(matches!(
        tx.publish(&ticket, 1200, token).await,
        Err(DeviceError::Rejected(_))
    ));
}

#[tokio::test]
async fn explicit_rejection_and_disconnect_are_distinct() {
    let fx = Fixture::new().await;
    let (a, _) = fx.device("a");
    let (b, _) = fx.device("b");
    let (mut tx, mut rx, ticket) = matched(&fx, &a, &b, 5).await;
    tx.decline().await.unwrap();
    assert!(matches!(
        rx.channel(&ticket).await,
        Err(DeviceError::Declined)
    ));
    let (mut tx, mut rx, ticket) = matched(&fx, &a, &b, 6).await;
    tx.cancel().await.unwrap();
    assert!(matches!(
        rx.channel(&ticket).await,
        Err(DeviceError::Cancelled)
    ));
    let (tx, mut rx, ticket) = matched(&fx, &a, &b, 7).await;
    drop(tx);
    assert!(matches!(
        rx.channel(&ticket).await,
        Err(DeviceError::Disconnected)
    ));
}

#[tokio::test]
async fn stale_registration_cannot_reclaim_or_remove_the_latest_wait() {
    let fx = Fixture::new().await;
    let (a, _) = fx.device("a");
    let (b, _) = fx.device("b");
    let (other, _) = fx.device("other");
    other.bind_platform(b.device_id()).unwrap();
    let mut old = control(&fx, &b, false).await;
    old.register_intent(&[1; 32], &[2; 16], 1).await.unwrap();
    let mut fresh = control(&fx, &b, false).await;
    fresh.register_intent(&[1; 32], &[2; 16], 2).await.unwrap();
    drop(old);
    let mut changed_key = control(&fx, &other, true).await;
    assert!(matches!(
        changed_key.register_intent(&[1; 32], &[5; 16], 3).await,
        Err(DeviceError::Busy)
    ));
    for (identity, generation) in [(&b, 1), (&other, 3)] {
        let mut stale = control(&fx, identity, false).await;
        assert!(matches!(
            stale.register_intent(&[1; 32], &[2; 16], generation).await,
            Err(DeviceError::Busy)
        ));
    }
    let mut tx = control(&fx, &a, true).await;
    tx.register_intent(&[1; 32], &[5; 16], 1).await.unwrap();
    let ticket = tx.wait_for_match().await.unwrap();
    assert_eq!(fresh.wait_for_match().await.unwrap(), ticket);
    let mut changed_key = control(&fx, &other, false).await;
    assert!(matches!(
        changed_key.register_intent(&[1; 32], &[2; 16], 3).await,
        Err(DeviceError::Busy)
    ));
    tx.cancel().await.unwrap();
    assert!(matches!(
        fresh.channel(&ticket).await,
        Err(DeviceError::Cancelled)
    ));
}
