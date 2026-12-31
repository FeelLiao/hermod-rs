//! Archive mode: one bidirectional stream. Body = (u32 LE length, data)*,
//! zero length, SHA-256 of compressed bytes, u64 LE count, FIN. The reply
//! uses the existing verdict format. An early FIN is never a valid trailer.

use super::*;
use crate::{archive::BLOCK, transport::TransportConnection};

pub(super) async fn send<S: AsyncRead + AsyncWrite + Unpin>(
    summary: Summary,
    mut stream: S,
    opts: ServeOptions,
) -> Result<ServeOutcome, OrchestrateError> {
    let PayloadSource::Stream(mut source) = opts.source else {
        return Err(OrchestrateError::Protocol(
            "archive requires a sequential source".into(),
        ));
    };
    let mut progress = opts.progress;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buf = vec![0; 4 + BLOCK];
    loop {
        // The peer is silent between its mode byte and our trailer. Watching
        // its read half also detects a disconnect while a provider is stalled.
        let count = tokio::select! {
            read = source.read(&mut buf[4..]) => read.map_err(OrchestrateError::Io)?,
            early = stream.read_u8() => {
                early.map_err(classify_io)?;
                return Err(OrchestrateError::Protocol("unexpected early reply".into()));
            }
        };
        if count == 0 {
            break;
        }
        size = add_bytes(size, count)?;
        let frame = &mut buf[..4 + count];
        frame[..4].copy_from_slice(&(count as u32).to_le_bytes());
        hash.update(&frame[4..]);
        stream.write_all(frame).await.map_err(classify_io)?;
        if let Some(report) = &mut progress {
            report(size);
        }
    }
    let digest: [u8; 32] = hash.finalize().into();
    stream.write_u32_le(0).await.map_err(classify_io)?;
    stream.write_all(&digest).await.map_err(classify_io)?;
    stream.write_u64_le(size).await.map_err(classify_io)?;
    stream.shutdown().await.map_err(classify_io)?;
    let verified = read_verdict(&mut stream, &digest, size).await?;
    summary.finish("archive", 1, size);
    Ok(ServeOutcome {
        size,
        verified,
        sha256: hex(&digest),
    })
}

fn add_bytes(size: u64, count: usize) -> Result<u64, OrchestrateError> {
    size.checked_add(count as u64)
        .filter(|&n| n <= crate::archive::MAX_WIRE_BYTES)
        .ok_or_else(|| OrchestrateError::Protocol("archive too large".into()))
}

pub(super) async fn receive<C: TransportConnection>(
    conn: &mut C,
    summary: Summary,
    offer: &TransferOffer,
    guard: TempGuard,
    dest_dir: &std::path::Path,
    mut progress: Option<&mut (dyn FnMut(u64) + Send)>,
) -> Result<Receipt, OrchestrateError> {
    let mut stream = conn
        .dial()
        .await
        .map_err(|e| OrchestrateError::Transport(e.to_string()))?;
    stream.write_u8(MODE_ARCHIVE).await.map_err(classify_io)?;
    // Backpressure caps the receive queue. Both futures are dropped together on
    // cancellation, so no detached writer can outlive the temporary file guard.
    let mut dest = open_temp_rw(&guard.0).await?;
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(2);
    let writer = async {
        while let Some(bytes) = rx.recv().await {
            dest.write_all(&bytes).await.map_err(classify_io)?;
        }
        dest.flush().await.map_err(classify_io)?;
        dest.sync_all().await.map_err(classify_io)
    };
    let reader = async {
        let mut pending = Vec::with_capacity(8 * BLOCK);
        let mut hash = Sha256::new();
        let mut size = 0u64;
        let mut buf = vec![0; BLOCK];
        loop {
            let count = stream.read_u32_le().await.map_err(classify_io)? as usize;
            if count == 0 {
                break;
            }
            if count > BLOCK {
                return Err(OrchestrateError::Protocol("oversized archive block".into()));
            }
            size = add_bytes(size, count)?;
            stream
                .read_exact(&mut buf[..count])
                .await
                .map_err(classify_io)?;
            hash.update(&buf[..count]);
            if pending.len() + count > 8 * BLOCK {
                tx.send(std::mem::replace(
                    &mut pending,
                    Vec::with_capacity(8 * BLOCK),
                ))
                .await
                .map_err(|_| classify_io(io::ErrorKind::BrokenPipe.into()))?;
            }
            pending.extend_from_slice(&buf[..count]);
            if let Some(report) = &mut progress {
                report(size);
            }
        }
        let mut digest = [0; 32];
        stream.read_exact(&mut digest).await.map_err(classify_io)?;
        let count = stream.read_u64_le().await.map_err(classify_io)?;
        if size == 0 || count != size || digest[..] != hash.finalize()[..] {
            return Err(OrchestrateError::DigestMismatch);
        }
        if stream.read(&mut buf[..1]).await.map_err(classify_io)? != 0 {
            return Err(OrchestrateError::Protocol("trailing archive data".into()));
        }
        if !pending.is_empty() {
            tx.send(pending)
                .await
                .map_err(|_| classify_io(io::ErrorKind::BrokenPipe.into()))?;
        }
        drop(tx);
        Ok((size, digest))
    };
    let ((size, digest), ()) = tokio::try_join!(reader, writer)?;
    drop(dest);
    let path = crate::transfer::safe_destination_path(dest_dir, &offer.name)?;
    std::fs::rename(&guard.0, &path).map_err(classify_io)?;
    drop(guard);
    let mut verdict = [VERDICT_OK; VERDICT_LEN];
    verdict[1..33].copy_from_slice(&digest);
    verdict[33..].copy_from_slice(&size.to_le_bytes());
    // Local commit has succeeded. Even if the sender disconnects now, the
    // caller still needs a Receipt to index and export the verified package.
    let reply = async {
        stream.write_all(&verdict).await?;
        stream.shutdown().await
    };
    if let Err(error) = reply.await {
        crate::log_warn!(error = %error, "archive saved, but receipt delivery failed");
    }
    summary.finish("archive", 1, size);
    Ok(Receipt {
        path,
        sha256: hex(&digest),
        size,
        kind: offer.kind,
    })
}
