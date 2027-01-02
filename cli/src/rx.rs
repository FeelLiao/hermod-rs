//! `hermod rx`：用传输码建立连接，拉取文件并落盘。

use crate::cli::{ExportArgs, RxArgs};
use crate::{progress, util, verbosity};
use hermod_core::TransportConnection;
use hermod_core::config;
use hermod_core::orchestrate;
use hermod_core::session;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tokio::sync::mpsc;

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(660);

/// Offline extraction never opens a connection or loads a device identity.
pub async fn export(
    args: ExportArgs,
    abort_slot: util::AbortSlot,
) -> Result<(), Box<dyn std::error::Error>> {
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    let abort = hermod_core::AbortHandle::new(move || flag.store(true, Ordering::Relaxed));
    *abort_slot
        .lock()
        .map_err(|_| "cannot register export cancellation")? = Some(abort);
    let destination = tokio::task::spawn_blocking(move || {
        hermod_core::archive::export_with_cancel(&args.archive, &args.output, || {
            cancelled.load(Ordering::Relaxed)
        })
    })
    .await??;
    verbosity::status(format!("Exported to {}", destination.display()));
    Ok(())
}

/// 执行 `rx`。
pub async fn run(
    args: RxArgs,
    opts: session::SessionOptions,
    abort_slot: util::AbortSlot,
) -> Result<(), Box<dyn std::error::Error>> {
    let cfg = config::load().map_err(util::boxed)?;

    verbosity::debug(format!("server_url={}", cfg.server_url));
    let limit = if args.from.is_some() {
        args.wait_timeout
    } else {
        Some(HANDSHAKE_TIMEOUT)
    };
    let mut rx = util::with_wait_limit(limit, async {
        if let Some(target) = &args.from {
            let dir = config::dir();
            let target = target.clone();
            let (identity, contacts, peer) = tokio::task::spawn_blocking(move || {
                let identity = util::paired_identity(&dir)?;
                let contacts = hermod_core::contacts::Contacts::open(&dir)?;
                let peer = contacts.resolve(&target)?;
                Ok::<_, hermod_core::identity::Error>((identity, contacts, peer))
            })
            .await??;
            Ok::<_, Box<dyn std::error::Error>>(
                session::receiver_device_session_with_status(
                    &cfg,
                    &peer,
                    &opts,
                    &identity,
                    &contacts,
                    util::wait_status,
                )
                .await?,
            )
        } else {
            let code = args.code.as_deref().ok_or("transfer code is required")?;
            if args.pair {
                let dir = config::dir();
                let (identity, contacts) = tokio::task::spawn_blocking(move || {
                    let identity = util::paired_identity(&dir)?;
                    let contacts = hermod_core::contacts::Contacts::open(&dir)?;
                    Ok::<_, hermod_core::identity::Error>((identity, contacts))
                })
                .await??;
                let session =
                    session::receiver_pairing_session(&cfg, code, &opts, &identity, &contacts)
                        .await?;
                verbosity::status("Device pairing confirmed.");
                Ok(session)
            } else {
                Ok(session::receiver_session_with(&cfg, code, &opts).await?)
            }
        }
    })
    .await??;
    // 连接已建立：把中止句柄交给 Ctrl+C 处理器（取消时对端立刻收到 RST）。
    if let Ok(mut s) = abort_slot.lock() {
        *s = Some(rx.conn.abort_handle());
    }
    verbosity::status("Establishing P2P connection...");

    let dest = args.output;
    std::fs::create_dir_all(&dest).map_err(util::boxed)?;

    let quiet = verbosity::is_quiet();
    let pb = match rx.offer.as_ref().and_then(|offer| offer.size) {
        Some(size) => progress::bar(size, quiet),
        None => progress::spinner(quiet),
    };
    let (tick_tx, tick_rx) = mpsc::channel(1);
    let received = Arc::new(AtomicU64::new(0));
    let pb2 = pb.clone();
    let got2 = received.clone();
    let mut show_path = progress::path_reporter(rx.conn.network_stats());
    let mut on_progress = move |n: u64| {
        show_path();
        pb2.set_position(n);
        // 多流定时回调可能重复同一累计值；只有真实字节进展才重置看门狗。
        if n > got2.fetch_max(n, Ordering::Relaxed) {
            let _ = tick_tx.try_send(());
        }
    };
    let fut = orchestrate::receive(
        &mut rx.conn,
        Path::new(&dest),
        orchestrate::ReceiveOptions {
            offer: rx.offer.as_ref(),
            progress: Some(&mut on_progress),
            profile: opts.profile,
            peer_multi_stream: rx.peer_multi_stream,
        },
    );
    let receipt = match progress::with_idle_timeout(fut, tick_rx, opts.tuning.idle_timeout).await {
        Ok(Ok(r)) => r,
        Ok(Err(e)) => return Err(Box::new(e)),
        Err(msg) => {
            return Err(format!(
                "{msg} (received {} bytes)",
                received.load(Ordering::Relaxed)
            )
            .into());
        }
    };
    pb.finish_and_clear();
    // 优雅关闭 rx 侧（排空后驱动退出）
    rx.conn.shutdown().await.map_err(util::boxed)?;

    // 对齐 Go：状态打到 stderr（--quiet 抑制）；sha256 放在 info 日志。
    verbosity::status(format!("Saved to {}", receipt.path.display()));
    if receipt.kind == hermod_core::transfer::Kind::Archive {
        verbosity::status("Archive saved. Use 'hermod export ARCHIVE -d DIR' to extract it.");
    }
    verbosity::info(format!(
        "sha256: {}, bytes: {}",
        receipt.sha256, receipt.size
    ));
    verbosity::status("Transfer complete.");
    Ok(())
}
