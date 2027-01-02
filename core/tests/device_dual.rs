//! Isolation across targets, directions, and ordinary transfer codes.
use hermod_core::{
    contacts::{Contacts, Pairing},
    identity::Identity,
    options::IpFamily,
    session::{self, DeviceWaitStatus, SessionError},
    signal::{
        client,
        device::{DeviceControl, DeviceError, allocate_channel},
    },
};
use std::time::Duration;
use tokio::{sync::mpsc, time::timeout};

#[path = "support/device_relay.rs"]
mod relay;
use relay::Fixture;

fn save(store: &Contacts, other: &Identity, n: u8) -> Pairing {
    let id = format!("test-pair-{n}");
    store
        .stage_pairing(other.device_id(), other.public_key(), "", &id, [n; 32])
        .unwrap();
    store.confirm_pairing(other.device_id(), &id).unwrap();
    store.lookup(other.device_id()).unwrap()
}

async fn waiting(s: &mut mpsc::UnboundedReceiver<DeviceWaitStatus>) {
    timeout(Duration::from_secs(5), async {
        assert_eq!(s.recv().await, Some(DeviceWaitStatus::Connecting));
        assert_eq!(s.recv().await, Some(DeviceWaitStatus::Waiting));
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn code_does_not_match_waiters_and_only_targeted_peer_connects() {
    let fx = Fixture::new().await;
    let (a, ac) = fx.device("a");
    let (b, bc) = fx.device("b");
    let (c, cc) = fx.device("c");
    let ab = save(&ac, &b, 1);
    let ba = save(&bc, &a, 1);
    let ca = save(&cc, &a, 2);
    let _ac = save(&ac, &c, 2);
    let opts = relay::options();
    let (notify, mut events) = mpsc::unbounded_channel();
    let mut unrelated = Box::pin(session::receiver_device_session_with_status(
        &fx.config,
        &ca,
        &opts,
        &c,
        &cc,
        move |s| notify.send(s).unwrap(),
    ));
    tokio::select! {
        _=&mut unrelated=>panic!("unrelated wait completed"),
        _=waiting(&mut events)=>{},
    }
    let code = "2597-acid-acorn-acre";
    let (ready, started) = tokio::sync::oneshot::channel();
    let code_transfer = async {
        let (tx, rx) = tokio::join!(
            session::sender_dual_session(&fx.config, code, &opts, &a, &ac, || {
                ready.send(()).unwrap();
            }),
            async {
                started.await.unwrap();
                session::receiver_session_with(&fx.config, code, &opts).await
            },
        );
        assert_eq!(tx.unwrap().token, rx.unwrap().token);
    };
    let targeted = async {
        let (tx, rx) = tokio::join!(
            session::sender_targeted_session(&fx.config, &ab, &opts, &a, &ac, |_| {}),
            session::receiver_device_session(&fx.config, &ba, &opts, &b, &bc),
        );
        assert_eq!(tx.unwrap().token, rx.unwrap().token);
    };
    tokio::select! {
        biased;
        _=&mut unrelated=>panic!("unselected peer received a transfer"),
        _=events.recv()=>panic!("unselected wait was disturbed"),
        joined=timeout(Duration::from_secs(12),async{code_transfer.await; targeted.await;})=>joined.unwrap(),
    }
}

#[tokio::test]
async fn a_cancelled_wait_cannot_receive_and_old_registration_can_be_reused() {
    let fx = Fixture::new().await;
    let (a, ac) = fx.device("a");
    let (b, bc) = fx.device("b");
    let ab = save(&ac, &b, 3);
    let ba = save(&bc, &a, 3);
    let opts = relay::options();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut cancelled = Box::pin(session::receiver_device_session_with_status(
        &fx.config,
        &ba,
        &opts,
        &b,
        &bc,
        move |s| tx.send(s).unwrap(),
    ));
    tokio::select! { _=&mut cancelled=>panic!(),_ = waiting(&mut rx)=>{} }
    drop(cancelled);
    assert_eq!(rx.recv().await, None);
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut send = Box::pin(session::sender_targeted_session(
        &fx.config,
        &ab,
        &opts,
        &a,
        &ac,
        move |s| tx.send(s).unwrap(),
    ));
    tokio::select! { _=&mut send=>panic!(),_ = waiting(&mut rx)=>{} }
    let (tx, rx) = timeout(Duration::from_secs(10), async {
        tokio::join!(
            send,
            session::receiver_device_session(&fx.config, &ba, &opts, &b, &bc)
        )
    })
    .await
    .unwrap();
    assert_eq!(tx.unwrap().token, rx.unwrap().token);
}

#[tokio::test]
async fn dropping_either_session_at_match_reports_cancellation_without_retry() {
    let fx = Fixture::new().await;
    let (a, ac) = fx.device("a");
    let (b, bc) = fx.device("b");
    let ab = save(&ac, &b, 8);
    let ba = save(&bc, &a, 8);
    let opts = relay::options();
    for cancel_sender in [true, false] {
        let (notify, mut event) = mpsc::unbounded_channel();
        let notify_tx = notify.clone();
        let mut tx = Box::pin(session::sender_targeted_session(
            &fx.config,
            &ab,
            &opts,
            &a,
            &ac,
            move |s| {
                if cancel_sender && s == DeviceWaitStatus::Authenticating {
                    notify_tx.send(()).unwrap();
                }
            },
        ));
        let mut rx = Box::pin(session::receiver_device_session_with_status(
            &fx.config,
            &ba,
            &opts,
            &b,
            &bc,
            move |s| {
                if !cancel_sender && s == DeviceWaitStatus::Authenticating {
                    notify.send(()).unwrap();
                }
            },
        ));
        let error = timeout(Duration::from_secs(5), async {
            tokio::select! {
                biased;
                Some(()) = event.recv() => {}
                _ = &mut tx => panic!("unexpected sender completion"),
                _ = &mut rx => panic!("unexpected receiver completion"),
            }
            if cancel_sender {
                drop(tx);
                rx.await.err()
            } else {
                drop(rx);
                tx.await.err()
            }
        })
        .await
        .unwrap();
        assert!(
            matches!(error, Some(SessionError::Device(DeviceError::Cancelled))),
            "{error:?}"
        );
    }
}

#[tokio::test]
async fn peer_cancellation_after_channel_publication_wins_over_ws_disconnect() {
    let fx = Fixture::new().await;
    let (a, ac) = fx.device("a");
    let (b, bc) = fx.device("b");
    let ab = save(&ac, &b, 9);
    let ba = save(&bc, &a, 9);
    let opts = relay::options();
    let mut route = [0; 32];
    hkdf::Hkdf::<sha2::Sha256>::new(None, ab.secret())
        .expand_multi_info(
            &[b"hermod/paired-route/v2", &a.public_key(), &b.public_key()],
            &mut route,
        )
        .unwrap();
    let cancel = async {
        let mut tx = DeviceControl::connect(&fx.config, IpFamily::Auto, &a, true)
            .await
            .unwrap();
        tx.register_intent(&route, &[10; 16], 1).await.unwrap();
        let ticket = tx.wait_for_match().await.unwrap();
        let mut ws = client::connect_service(&fx.config, "/ws", IpFamily::Auto)
            .await
            .unwrap();
        let (_, token) = allocate_channel(&mut ws, 1200).await.unwrap();
        tx.publish(&ticket, 1200, token).await.unwrap();
        client::wait_ready(&mut ws).await.unwrap();
        drop(ws);
        tokio::time::sleep(Duration::from_millis(50)).await;
        tx.cancel().await.unwrap();
    };
    let receive = session::receiver_device_session(&fx.config, &ba, &opts, &b, &bc);
    let ((), received) = timeout(Duration::from_secs(5), async {
        tokio::join!(cancel, receive)
    })
    .await
    .unwrap();
    assert!(
        matches!(received, Err(SessionError::Device(DeviceError::Cancelled))),
        "{:?}",
        received.err()
    );
}

#[tokio::test]
async fn deleted_contact_is_not_authorized_after_waiting() {
    let fx = Fixture::new().await;
    let (a, ac) = fx.device("a");
    let (b, bc) = fx.device("b");
    let ab = save(&ac, &b, 4);
    let ba = save(&bc, &a, 4);
    let opts = relay::options();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut pending = Box::pin(session::receiver_device_session_with_status(
        &fx.config,
        &ba,
        &opts,
        &b,
        &bc,
        move |s| tx.send(s).unwrap(),
    ));
    tokio::select! { _=&mut pending=>panic!(),_ = waiting(&mut rx)=>{} }
    bc.remove(a.device_id()).unwrap();
    let offer = session::sender_targeted_session(&fx.config, &ab, &opts, &a, &ac, |_| {});
    tokio::select! {
        result=timeout(Duration::from_secs(8),pending)=>assert!(matches!(result,Ok(Err(SessionError::Device(DeviceError::PairingChanged))))),
        Ok(_)=offer=>panic!("unpaired transfer succeeded"),
    }
}

#[tokio::test]
#[ignore = "uses a real WSS heartbeat to observe revocation from another process"]
async fn removed_contact_ends_wait_even_if_no_offer_arrives() {
    let fx = Fixture::new().await;
    let (a, _) = fx.device("a");
    let (b, bc) = fx.device("b");
    let ba = save(&bc, &a, 7);
    let opts = relay::options();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut pending = Box::pin(session::receiver_device_session_with_status(
        &fx.config,
        &ba,
        &opts,
        &b,
        &bc,
        move |s| tx.send(s).unwrap(),
    ));
    tokio::select! {
        _ = &mut pending => panic!("waiting stopped prematurely"),
        _ = waiting(&mut rx) => {}
    }
    bc.remove(a.device_id()).unwrap();
    assert!(matches!(
        timeout(Duration::from_secs(32), pending).await,
        Ok(Err(SessionError::Device(DeviceError::PairingChanged)))
    ));
    assert_eq!(rx.recv().await, None);
}

#[tokio::test]
#[ignore = "uses real WSS heartbeats beyond the 90-second waiting lease"]
async fn heartbeats_keep_the_original_wait_alive_until_the_sender_appears() {
    let fx = Fixture::new().await;
    let (a, ac) = fx.device("a");
    let (b, bc) = fx.device("b");
    let ab = save(&ac, &b, 6);
    let ba = save(&bc, &a, 6);
    let opts = relay::options();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut receive = Box::pin(session::receiver_device_session_with_status(
        &fx.config,
        &ba,
        &opts,
        &b,
        &bc,
        move |s| tx.send(s).unwrap(),
    ));
    tokio::select! {
        _ = &mut receive => panic!("waiting stopped prematurely"),
        _ = waiting(&mut rx) => {}
    }
    tokio::select! {
        _ = &mut receive => panic!("waiting stopped prematurely"),
        event = rx.recv() => panic!("original registration changed: {event:?}"),
        _ = tokio::time::sleep(Duration::from_secs(95)) => {}
    }
    let (sent, received) = timeout(Duration::from_secs(12), async {
        tokio::join!(
            session::sender_targeted_session(&fx.config, &ab, &opts, &a, &ac, |_| {}),
            receive
        )
    })
    .await
    .unwrap();
    assert_eq!(sent.unwrap().token, received.unwrap().token);
    assert_eq!(rx.recv().await, Some(DeviceWaitStatus::Authenticating));
    assert_eq!(rx.recv().await, None);
}

#[tokio::test]
async fn dropped_wait_socket_reconnects_and_registers_again() {
    let fx = Fixture::new().await;
    let (a, _) = fx.device("a");
    let (b, bc) = fx.device("b");
    let ba = save(&bc, &a, 5);
    let opts = relay::options();
    let dest = fx
        .config
        .server_url
        .trim_start_matches("wss://")
        .to_string();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut proxied = fx.config.clone();
    let pin = proxied.trusted_servers[&proxied.server_url].clone();
    proxied
        .replace_trust(&format!("wss://{}", listener.local_addr().unwrap()), &pin)
        .unwrap();

    // Only this relay is interrupted. No external network changes.
    let (signal, mut cut) = mpsc::unbounded_channel();
    let relay = async move {
        loop {
            let (mut client, _) = listener.accept().await.unwrap();
            let mut origin = tokio::net::TcpStream::connect(&dest).await.unwrap();
            tokio::select! {
                _=cut.recv()=>{},
                _=tokio::io::copy_bidirectional(&mut client,&mut origin)=>{},
            }
        }
    };
    let (tx, mut rx) = mpsc::unbounded_channel();
    let pending =
        session::receiver_device_session_with_status(&proxied, &ba, &opts, &b, &bc, move |s| {
            tx.send(s).unwrap()
        });
    let confirm = async {
        waiting(&mut rx).await;
        signal.send(()).unwrap();
        assert!(matches!(
            rx.recv().await,
            Some(DeviceWaitStatus::Reconnecting { .. })
        ));
        assert_eq!(rx.recv().await, Some(DeviceWaitStatus::Waiting));
    };
    tokio::select! {
        _=relay=>unreachable!(),
        result=pending=>panic!("unexpected end of waiting: {:?}",result.err()),
        result=timeout(Duration::from_secs(8),confirm)=>result.unwrap(),
    }
}
