//! `hermod tx`：经同一会话发送文件、流式归档、文本或 stdin。

use crate::cli::TxArgs;
use crate::{progress, util, verbosity};
use hermod_core::TransportConnection;
use hermod_core::crypto::wordlist;
use hermod_core::orchestrate;
use hermod_core::orchestrate::{PayloadSource, ServeOptions};
use hermod_core::session;
use hermod_core::transfer::{self, Kind, TransferOffer};
use hermod_core::transport::NetworkStatsHandle;
use hermod_core::{archive, config};
use std::io::Seek;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(660);

#[derive(Debug, PartialEq)]
enum Input {
    Paths(Vec<PathBuf>),
    Text(String),
    Stdin,
}

fn input(args: &TxArgs, piped: bool) -> std::io::Result<Input> {
    if let [value] = args.input.as_slice() {
        if args.text {
            return Ok(Input::Text(value.clone()));
        }
        if !args.files && args.zstd_level.is_none() {
            if value == "-" || (value.is_empty() && piped) {
                return Ok(Input::Stdin);
            }
            // A single literal may contain characters that cannot occur in a path.
            // Preserve errors on inaccessible paths and broken links.
            match std::fs::symlink_metadata(value) {
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::NotFound
                            | std::io::ErrorKind::InvalidFilename
                            | std::io::ErrorKind::InvalidInput
                            | std::io::ErrorKind::NotADirectory
                    ) =>
                {
                    return Ok(Input::Text(value.clone()));
                }
                Err(e) => return Err(e),
                Ok(_) => {}
            }
        }
    }
    Ok(Input::Paths(args.input.iter().map(PathBuf::from).collect()))
}

fn prepare_paths(
    paths: Vec<PathBuf>,
    level: i32,
    progress: archive::PackProgress,
) -> std::io::Result<(TransferOffer, PayloadSource)> {
    if let [path] = paths.as_slice() {
        let metadata = std::fs::metadata(path).map_err(|e| {
            std::io::Error::new(e.kind(), format!("cannot open {}: {e}", path.display()))
        })?;
        if metadata.is_file() {
            let name = path.file_name().and_then(|s| s.to_str()).ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid file name")
            })?;
            return Ok((
                TransferOffer {
                    kind: Kind::File,
                    name: name.into(),
                    size: Some(metadata.len()),
                },
                PayloadSource::File(path.clone()),
            ));
        }
    }
    archive::prepare_tracked(paths, level, progress)
}

/// 执行 `tx`。
pub async fn run(
    args: TxArgs,
    mut opts: session::SessionOptions,
    abort_slot: util::AbortSlot,
) -> Result<(), Box<dyn std::error::Error>> {
    let cfg = config::load().map_err(util::boxed)?;

    // 0) 先确认 server 已信任，避免打印一个用不了的传输码
    hermod_core::signal::client::validate_service(&cfg).map_err(util::boxed)?;

    let mut staged = None;
    let pack = archive::PackProgress::default();
    let (offer, source) = match input(&args, crate::tty::stdin_is_piped())? {
        Input::Paths(paths) => {
            let level = args.zstd_level.unwrap_or(archive::DEFAULT_LEVEL);
            let progress = pack.clone();
            tokio::task::spawn_blocking(move || prepare_paths(paths, level, progress)).await??
        }
        Input::Text(text) => (
            TransferOffer {
                kind: Kind::Text,
                name: "message.txt".into(),
                size: Some(text.len() as u64),
            },
            PayloadSource::Stream(Box::new(std::io::Cursor::new(text.into_bytes()))),
        ),
        Input::Stdin => {
            // 临时文件守卫随阻塞任务的返回值移动；取消后返回值被丢弃也能清理。
            let (temporary, file, length) =
                tokio::task::spawn_blocking(|| -> std::io::Result<_> {
                    let mut random = [0u8; 16];
                    getrandom::fill(&mut random).map_err(std::io::Error::other)?;
                    let path = std::env::temp_dir()
                        .join(format!("hermod-stdin-{}", transfer::hex(&random)));
                    let mut options = std::fs::OpenOptions::new();
                    options.read(true).write(true).create_new(true);
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::OpenOptionsExt;
                        options.mode(0o600);
                    }
                    let mut file = options.open(&path).map_err(|error| {
                        // 不给路径与操作名时，用户只会看到一句「拒绝访问」，
                        // 无法判断是临时目录不可写还是别的问题。
                        std::io::Error::new(
                            error.kind(),
                            format!(
                                "staging standard input at {}: {error} \
                                 (the temporary directory must be writable; \
                                 set TMPDIR/TEMP to a writable directory)",
                                path.display()
                            ),
                        )
                    })?;
                    let temporary = StagedInput(path);
                    // Linux 发布版只保留已打开句柄，异常退出也不会留下标准输入内容。
                    #[cfg(unix)]
                    std::fs::remove_file(&temporary.0)?;
                    let length = std::io::copy(&mut std::io::stdin().lock(), &mut file)?;
                    file.rewind()?;
                    Ok((temporary, file, length))
                })
                .await??;
            staged = Some(temporary);
            (
                TransferOffer {
                    kind: Kind::Stream,
                    name: "stdin.bin".into(),
                    size: Some(length),
                },
                PayloadSource::Stream(Box::new(tokio::fs::File::from_std(file))),
            )
        }
    };
    let size = offer.size;
    offer.validate()?;
    opts.offer = Some(offer.clone());
    // 可 seek 的文件源经 bundle 声明，接收端才可能选择多流切片模式。
    opts.multi_stream_capable = matches!(&source, PayloadSource::File(_));
    let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
    let (_, code) = wordlist::generate_transfer_code(&mut rng, 3);
    let device_dir = config::dir();
    let (identity, contacts, _send_lease) = tokio::task::spawn_blocking(move || {
        let identity = hermod_core::identity::Identity::load_or_create(&device_dir)?;
        let contacts = hermod_core::contacts::Contacts::open(&device_dir)?;
        let lease = contacts.acquire_send_lease()?;
        Ok::<_, hermod_core::identity::Error>((identity, contacts, lease))
    })
    .await??;
    if let Some(id) = hermod_core::identity::DeviceId::local() {
        identity.bind_platform(id)?;
        verbosity::status(format!("Device ID: {id}"));
    } else if args.to.is_some() || args.pair {
        return Err("Device ID unavailable. Use a transfer code without pairing.".into());
    }
    let mut tx = if let Some(target) = args.to {
        let peer = contacts.resolve(&target)?;
        util::with_wait_limit(
            args.wait_timeout,
            session::sender_targeted_session(
                &cfg,
                &peer,
                &opts,
                &identity,
                &contacts,
                util::wait_status,
            ),
        )
        .await??
    } else {
        tokio::time::timeout(
            HANDSHAKE_TIMEOUT,
            session::sender_device_session(
                &cfg,
                &code,
                &opts,
                &identity,
                &contacts,
                args.pair,
                || eprintln!("Transfer code: {code}"),
            ),
        )
        .await
        .map_err(|_| "handshake timed out")??
    };
    if args.pair {
        verbosity::status("Device pairing confirmed.");
    }
    verbosity::status("Receiver authenticated.");
    if let Ok(mut s) = abort_slot.lock() {
        *s = Some(tx.conn.abort_handle());
    }
    verbosity::status("Establishing P2P connection...");
    let net = tx.conn.network_stats();
    let quiet = verbosity::is_quiet();
    let pb = match size {
        None => progress::spinner(quiet),
        Some(size) if net.is_some() => progress::bar_net(size, quiet),
        Some(size) => progress::bar(size, quiet),
    };
    let mut show_path = progress::path_reporter(net.clone());
    let _net = match size {
        Some(total) => spawn_net_progress(&pb, net, total),
        None if !pb.is_hidden() => spawn_archive_progress(&pb, pack.clone()),
        None => NetGuard(None),
    };
    let (tick_tx, tick_rx) = mpsc::channel(1);
    let sent = Arc::new(AtomicU64::new(0));
    let pb2 = pb.clone();
    let sent2 = sent.clone();
    let progress = Some(Box::new(move |n| {
        show_path();
        pb2.set_position(n);
        // 多流定时回调可能重复同一累计值；只有真实字节进展才重置看门狗。
        if n > sent2.fetch_max(n, Ordering::Relaxed) {
            let _ = tick_tx.try_send(());
        }
    }) as Box<dyn FnMut(u64) + Send>);
    let out = run_with_idle(
        orchestrate::serve_file(
            &mut tx.conn,
            ServeOptions {
                kind: offer.kind,
                name: offer.name,
                size,
                source,
                progress,
            },
        ),
        tick_rx,
        sent,
        opts.tuning.idle_timeout,
    )
    .await?;
    pb.finish_and_clear();
    if size.is_none() {
        let stats = pack.snapshot();
        if stats.skipped_links > 0 {
            eprintln!(
                "Skipped {} inaccessible, cyclic or out-of-selection links. Select external targets explicitly to include them.",
                stats.skipped_links
            );
        }
        verbosity::info(format!(
            "Archive: {} files, {} source bytes, {} compressed bytes",
            stats.files, stats.bytes, out.size
        ));
    }
    finish_and_shutdown(&mut tx, out.verified, out.size, &out.sha256).await?;
    drop(staged);
    Ok(())
}

/// 已知长度的标准输入私有缓存。
struct StagedInput(PathBuf);
impl Drop for StagedInput {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// 网络统计后台任务的 RAII 守卫：离开作用域时 abort。
struct NetGuard(Option<tokio::task::JoinHandle<()>>);

impl Drop for NetGuard {
    fn drop(&mut self) {
        if let Some(task) = self.0.take() {
            task.abort();
        }
    }
}

fn spawn_archive_progress(pb: &indicatif::ProgressBar, pack: archive::PackProgress) -> NetGuard {
    let pb = pb.clone();
    NetGuard(Some(tokio::spawn(async move {
        let mut previous = (Instant::now(), 0);
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let stats = pack.snapshot();
            let now = Instant::now();
            let rate = (stats.bytes - previous.1) as f64 / (now - previous.0).as_secs_f64();
            pb.set_message(format!(
                "· input {} · {} files",
                progress::format_rate(rate),
                stats.files
            ));
            previous = (now, stats.bytes);
        }
    })))
}

/// 每秒读取一次 QUIC 网络统计，把 `7.2 MiB/s (5m)` 写进进度条消息。
fn spawn_net_progress(
    pb: &indicatif::ProgressBar,
    handle: Option<NetworkStatsHandle>,
    total: u64,
) -> NetGuard {
    let Some(handle) = handle else {
        return NetGuard(None);
    };
    let pb = pb.clone();
    let task = tokio::spawn(async move {
        let mut last = handle.snapshot();
        let mut last_t = Instant::now();
        let mut rate = 0.0f64;
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tick.tick().await;
            let now = Instant::now();
            let stats = handle.snapshot();
            let dt = now.duration_since(last_t).as_secs_f64().max(0.001);
            let delta = stats.wire_bytes.saturating_sub(last.wire_bytes) as f64;
            let instant = delta / dt;
            rate = if rate == 0.0 {
                instant
            } else {
                0.3 * instant + 0.7 * rate
            };
            last = stats;
            last_t = now;

            let remaining = total.saturating_sub(pb.position());
            let eta = if remaining == 0 {
                "finishing".to_string()
            } else if rate > 1024.0 {
                progress::format_eta(remaining as f64 / rate)
            } else {
                "--".to_string()
            };
            pb.set_message(format!("{} ({})", progress::format_rate(rate), eta));
        }
    });
    NetGuard(Some(task))
}

async fn finish_and_shutdown(
    tx: &mut hermod_core::session::TxSession,
    verified: bool,
    size: u64,
    sha256: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    // 等驱动把最后的裁决/尾数据送达对端，再返回（否则进程退出会 abort 驱动）
    tx.conn.shutdown().await.map_err(util::boxed)?;
    finish(verified, size, sha256)
}

fn finish(verified: bool, size: u64, sha256: &str) -> Result<(), Box<dyn std::error::Error>> {
    if !verified {
        return Err("receiver digest not accepted (digest mismatch)".into());
    }
    verbosity::info(format!("sha256: {sha256}, bytes: {size}"));
    verbosity::status("Transfer complete.");
    Ok(())
}

async fn run_with_idle<F, T>(
    fut: F,
    ticks: mpsc::Receiver<()>,
    sent: Arc<AtomicU64>,
    idle_timeout: Duration,
) -> Result<T, Box<dyn std::error::Error>>
where
    F: std::future::Future<Output = Result<T, orchestrate::OrchestrateError>>,
{
    match progress::with_idle_timeout(fut, ticks, idle_timeout).await {
        Ok(Ok(v)) => Ok(v),
        Ok(Err(e)) => Err(Box::new(e)),
        Err(msg) => Err(format!(
            "{msg} ({} bytes written; for large files, check the peer; \
             try --mtu 1200 to rule out path MTU issues)",
            sent.load(Ordering::Relaxed)
        )
        .into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    fn parse(values: &[&str]) -> TxArgs {
        let cli = Cli::try_parse_from(["hermod", "tx"].into_iter().chain(values.iter().copied()))
            .unwrap();
        cli.validate().unwrap();
        assert!(!cli.ipv4 && !cli.ipv6);
        let Command::Tx(args) = cli.cmd else { panic!() };
        args
    }

    #[test]
    fn explicit_input_modes_disambiguate_literals_and_paths() {
        let dir = env!("CARGO_MANIFEST_DIR");
        assert_eq!(input(&parse(&["-"]), false).unwrap(), Input::Stdin);
        assert_eq!(input(&parse(&[""]), true).unwrap(), Input::Stdin);
        for literal in ["-", dir, ""] {
            assert_eq!(
                input(&parse(&["--text", literal]), true).unwrap(),
                Input::Text(literal.into())
            );
        }
        let missing = "a missing file.txt";
        assert_eq!(
            input(&parse(&[missing]), false).unwrap(),
            Input::Text(missing.into())
        );
        assert_eq!(
            input(&parse(&["--files", missing]), false).unwrap(),
            Input::Paths(vec![missing.into()])
        );
        assert_eq!(
            input(&parse(&[dir, missing]), false).unwrap(),
            Input::Paths(vec![dir.into(), missing.into()])
        );
    }

    #[test]
    fn regular_file_keeps_known_size_and_seekable_source() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        let (offer, source) = prepare_paths(
            vec![path.clone()],
            archive::DEFAULT_LEVEL,
            Default::default(),
        )
        .unwrap();
        assert_eq!(offer.kind, Kind::File);
        assert_eq!(offer.size, Some(path.metadata().unwrap().len()));
        assert_eq!(offer.name, "Cargo.toml");
        assert!(matches!(source, PayloadSource::File(p) if p == path));
    }

    #[test]
    fn directories_and_multiple_files_use_unknown_size_archives() {
        let dir = env!("CARGO_MANIFEST_DIR");
        for level in ["-5", "-4", "-1", "1", "9"] {
            let args = parse(&[dir, "--zstd-level", level, "--pair"]);
            assert_eq!(args.zstd_level, Some(level.parse().unwrap()));
            assert!(args.pair);
            assert_eq!(input(&args, false).unwrap(), Input::Paths(vec![dir.into()]));
        }
        let root = PathBuf::from(dir);
        for paths in [
            vec![root.join("src")],
            vec![root.join("Cargo.toml"), root.join("src/main.rs")],
        ] {
            let (offer, source) =
                prepare_paths(paths, archive::DEFAULT_LEVEL, Default::default()).unwrap();
            assert_eq!(offer.kind, Kind::Archive);
            assert!(offer.name.ends_with(".tar.zst"));
            assert_eq!(offer.size, None);
            assert!(!matches!(source, PayloadSource::File(_)));
        }
    }
}
