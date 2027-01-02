//! Pair once, then send via a private route in either order.
use hermod_core::{
    contacts::Contacts,
    identity::Identity,
    orchestrate::{self, ReceiveOptions},
    session::{self, DeviceWaitStatus, SessionError, SessionOptions},
    signal::device::DeviceError,
    transfer::{Kind, TransferOffer, hash_bytes},
    transport::TransportConnection,
};
use std::{path::Path, time::Duration};
#[path = "support/device_relay.rs"]
mod relay;

async fn transfer(mut tx: session::TxSession, mut rx: session::RxSession, data: &[u8], out: &Path) {
    let (sent, receipt) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(
            orchestrate::send_text(&mut tx.conn, std::str::from_utf8(data).unwrap(), None),
            orchestrate::receive(
                &mut rx.conn,
                out,
                ReceiveOptions {
                    offer: rx.offer.as_ref(),
                    ..Default::default()
                }
            )
        )
    })
    .await
    .unwrap();
    assert!(sent.unwrap().verified);
    let receipt = receipt.unwrap();
    assert_eq!(receipt.sha256, hash_bytes(data));
    assert_eq!(std::fs::read(receipt.path).unwrap(), data);
    tx.conn.shutdown().await.unwrap();
    rx.conn.shutdown().await.unwrap();
}

async fn pair(
    fixture: &relay::Fixture,
    code: &str,
    opts: &SessionOptions,
    (a, ac): (&Identity, &Contacts),
    (b, bc): (&Identity, &Contacts),
) -> (
    Result<session::TxSession, SessionError>,
    Result<session::RxSession, SessionError>,
) {
    let rxopts = relay::options();
    let (ready, wait) = tokio::sync::oneshot::channel();
    tokio::time::timeout(Duration::from_secs(15), async {
        tokio::join!(
            session::sender_device_session(&fixture.config, code, opts, a, ac, true, || {
                let _ = ready.send(());
            }),
            async {
                wait.await.unwrap();
                session::receiver_pairing_session(&fixture.config, code, &rxopts, b, bc).await
            }
        )
    })
    .await
    .unwrap()
}

#[tokio::test]
async fn pair_then_transfer_in_both_orders_preserves_pairing_secret() {
    let fixture = relay::Fixture::new().await;
    let (a, ac) = fixture.device("a");
    let (b, bc) = fixture.device("b");
    a.bind_platform("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".parse().unwrap())
        .unwrap();
    b.bind_platform("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".parse().unwrap())
        .unwrap();
    let data = b"device pairing and ID receive";
    let opts = SessionOptions {
        offer: Some(TransferOffer {
            kind: Kind::Text,
            name: "message.txt".into(),
            size: Some(data.len() as u64),
        }),
        ..relay::options()
    };
    let rxopts = relay::options();
    let (tx, rx) = pair(
        &fixture,
        "1234-acid-acorn-acre",
        &opts,
        (&a, &ac),
        (&b, &bc),
    )
    .await;
    transfer(
        tx.unwrap(),
        rx.unwrap(),
        data,
        &fixture.dir.path().join("paired-out"),
    )
    .await;
    let peer_a = bc.lookup(a.device_id()).unwrap();
    let first_secret = *peer_a.secret();
    assert_eq!(ac.lookup(b.device_id()).unwrap().secret(), &first_secret);
    bc.rename(a.device_id(), "My laptop").unwrap();
    assert_eq!(
        bc.resolve("My laptop").unwrap().contact().device_id,
        a.device_id()
    );
    let peer_b = ac.lookup(b.device_id()).unwrap();
    for (sender_first, reverse, output_dir) in [
        (true, false, "tx-first"),
        (false, false, "rx-first"),
        (true, true, "reverse"),
    ] {
        let (sender, receiver, to, from, sender_contacts, receiver_contacts) = if reverse {
            (&b, &a, &peer_a, &peer_b, &bc, &ac)
        } else {
            (&a, &b, &peer_b, &peer_a, &ac, &bc)
        };
        let (tx_status, mut tx_events) = tokio::sync::mpsc::unbounded_channel();
        let (rx_status, mut rx_events) = tokio::sync::mpsc::unbounded_channel();
        let mut tx = Box::pin(session::sender_targeted_session(
            &fixture.config,
            to,
            &opts,
            sender,
            sender_contacts,
            move |s| tx_status.send(s).unwrap(),
        ));
        let mut rx = Box::pin(session::receiver_device_session_with_status(
            &fixture.config,
            from,
            &rxopts,
            receiver,
            receiver_contacts,
            move |s| rx_status.send(s).unwrap(),
        ));
        let (tx, rx) = tokio::time::timeout(Duration::from_secs(15), async {
            if sender_first {
                tokio::select! {
                    _=&mut tx=>panic!("sender returned without selected receiver"),
                    _=await_wait(&mut tx_events)=>{},
                }
            } else {
                tokio::select! {
                    _=&mut rx=>panic!("receiver returned without a sender"),
                    _=await_wait(&mut rx_events)=>{},
                }
            }
            tokio::join!(tx, rx)
        })
        .await
        .unwrap();
        transfer(
            tx.unwrap(),
            rx.unwrap(),
            data,
            &fixture.dir.path().join(output_dir),
        )
        .await;
        assert_eq!(bc.lookup(a.device_id()).unwrap().secret(), &first_secret);
        assert_eq!(
            bc.lookup(a.device_id()).unwrap().contact().name,
            "My laptop"
        );
    }
}

#[tokio::test]
async fn same_id_after_reinstall_cannot_replace_a_contact_without_removal() {
    let fx = relay::Fixture::new().await;
    let (a, ac) = fx.device("a");
    let (b, bc) = fx.device("b");
    let (fresh, fresh_contacts) = fx.device("reinstalled-b");
    fresh.bind_platform(b.device_id()).unwrap();
    assert_eq!(fresh.device_id(), b.device_id());
    assert_ne!(fresh.public_key(), b.public_key());
    let opts = relay::options();
    let (tx, rx) = pair(&fx, "1234-acid-acorn-acre", &opts, (&a, &ac), (&b, &bc)).await;
    drop((tx.unwrap(), rx.unwrap()));
    let old = ac.lookup(b.device_id()).unwrap();
    let fresh_device = (&fresh, &fresh_contacts);
    let (tx, rx) = pair(&fx, "1235-acid-acorn-acre", &opts, (&a, &ac), fresh_device).await;
    assert!(matches!(
        tx,
        Err(SessionError::Device(DeviceError::PairingChanged))
    ));
    assert!(rx.is_err());
    assert!(fresh_contacts.find_any(a.device_id()).unwrap().is_none());
    let unchanged = ac.lookup(b.device_id()).unwrap();
    assert_eq!(unchanged.contact().public_key, b.public_key());
    assert_eq!(unchanged.secret(), old.secret());

    ac.remove(b.device_id()).unwrap();
    let (tx, rx) = pair(&fx, "1236-acid-acorn-acre", &opts, (&a, &ac), fresh_device).await;
    drop((tx.unwrap(), rx.unwrap()));
    let replacement = ac.lookup(b.device_id()).unwrap();
    assert_eq!(replacement.contact().public_key, fresh.public_key());
    assert_ne!(replacement.secret(), old.secret());
    assert!(matches!(
        session::sender_targeted_session(&fx.config, &old, &opts, &a, &ac, |_| {}).await,
        Err(SessionError::Device(DeviceError::PairingChanged))
    ));
}

async fn await_wait(events: &mut tokio::sync::mpsc::UnboundedReceiver<DeviceWaitStatus>) {
    assert_eq!(events.recv().await, Some(DeviceWaitStatus::Connecting));
    assert_eq!(events.recv().await, Some(DeviceWaitStatus::Waiting));
}

#[tokio::test]
async fn same_platform_id_rejects_pairing_without_saving_a_contact() {
    let fixture = relay::Fixture::new().await;
    let (a, ac) = fixture.device("same-id-a");
    let (b, bc) = fixture.device("same-id-b");
    b.bind_platform(a.device_id()).unwrap();
    let (tx, rx) = pair(
        &fixture,
        "1234-acid-acorn-acre",
        &relay::options(),
        (&a, &ac),
        (&b, &bc),
    )
    .await;
    assert!(matches!(tx, Err(SessionError::DeviceIdConflict)));
    assert!(matches!(rx, Err(SessionError::DeviceIdConflict)));
    assert!(ac.list().unwrap().is_empty() && bc.list().unwrap().is_empty());
}
