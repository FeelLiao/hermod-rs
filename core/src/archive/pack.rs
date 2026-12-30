use super::{Budget, component, invalid, validate_level};
use crate::{
    orchestrate::PayloadSource,
    transfer::{Kind, TransferOffer},
};
use bytes::Bytes;
use futures_util::StreamExt;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tokio::sync::mpsc;
use tokio_util::io::StreamReader;

/// Check only the top-level selections before rendezvous. No recursive size pass.
pub fn prepare(paths: Vec<PathBuf>, level: i32) -> io::Result<(TransferOffer, PayloadSource)> {
    prepare_with_provider(
        paths,
        level,
        |_| Ok(()),
        |path| {
            #[cfg(unix)]
            let file = {
                use rustix::fs::{Mode, OFlags, open};
                File::from(open(
                    path,
                    OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
                    Mode::empty(),
                )?)
            };
            #[cfg(windows)]
            let file = {
                use std::os::windows::fs::OpenOptionsExt;
                // FILE_FLAG_OPEN_REPARSE_POINT prevents following a replaced path.
                File::options()
                    .read(true)
                    .custom_flags(0x0020_0000)
                    .open(path)?
            };
            #[cfg(not(any(unix, windows)))]
            let file = File::open(path)?;
            let meta = file.metadata()?;
            if !meta.is_file() {
                return Err(invalid("expected a regular file"));
            }
            Ok((meta.len(), file))
        },
    )
}

/// A document provider may populate each directory on demand and supply a
/// descriptor and TAR length instead of opening its placeholder (Android SAF).
/// Both callbacks run on the blocking worker after the peer is ready.
pub fn prepare_with_provider<L, F>(
    paths: Vec<PathBuf>,
    level: i32,
    list: L,
    open: F,
) -> io::Result<(TransferOffer, PayloadSource)>
where
    L: Fn(&Path) -> io::Result<()> + Send + 'static,
    F: Fn(&Path) -> io::Result<(u64, File)> + Send + 'static,
{
    validate_level(level)?;
    if paths.is_empty() || paths.len() > super::MAX_ENTRIES {
        return Err(invalid("invalid selection size"));
    }
    let mut inputs = Vec::new();
    let mut seen = HashSet::new();
    for path in paths {
        check_type(&path)?;
        let path = fs::canonicalize(path)?;
        if seen.insert(path.clone()) {
            inputs.push(path);
        }
    }
    // Parent selections subsume children, independent of the selection order.
    inputs.retain(|p| !p.ancestors().skip(1).any(|a| seen.contains(a)));
    let single_dir = inputs.len() == 1 && inputs[0].is_dir();
    let root = if single_dir {
        name(&inputs[0])?.to_owned()
    } else {
        let random = getrandom::u32().map_err(io::Error::other)?;
        format!("Hermod-{random:08x}")
    };
    let file_stem = if root.len() <= 176 { &root } else { "Hermod" };
    let offer = TransferOffer {
        kind: Kind::Archive,
        name: format!("{file_stem}.tar.zst"),
        size: None,
    };
    let blocks = futures_util::stream::once(async move {
        let (sender, receiver) = mpsc::channel::<Bytes>(4);
        let worker = tokio::task::spawn_blocking(move || {
            let mut encoder = zstd::Encoder::new(Output(sender), level)?;
            encoder.include_checksum(true)?;
            let mut pack = Package {
                writer: tar::Builder::new(encoder),
                budget: Budget::default(),
                list,
                open,
            };
            pack.directory(&root)?;
            // Put a real Zstd block on the wire before opening the first member.
            pack.writer.get_mut().flush()?;
            if single_dir {
                pack.children(&inputs[0], &root)?;
            } else {
                let mut taken = HashSet::new();
                for path in inputs {
                    let base = name(&path)?;
                    let mut candidate = base.to_owned();
                    let mut index = 1;
                    while !taken.insert(candidate.to_lowercase()) {
                        index += 1;
                        candidate = match path.extension().and_then(|s| s.to_str()) {
                            Some(ext) if path.is_file() => {
                                let stem = &base[..base.len() - ext.len() - 1];
                                format!("{stem} ({index}).{ext}")
                            }
                            _ => format!("{base} ({index})"),
                        };
                    }
                    component(&candidate)?;
                    pack.entry(&path, &format!("{root}/{candidate}"))?;
                }
            }
            pack.writer.into_inner()?.finish()?;
            Ok::<_, io::Error>(())
        });
        // Closing the channel alone is not success. Propagate any encoder
        // error or panic before the transport is allowed to send its trailer.
        futures_util::stream::try_unfold((receiver, worker), |(mut rx, worker)| async move {
            if let Some(block) = rx.recv().await {
                Ok::<_, io::Error>(Some((block, (rx, worker))))
            } else {
                worker.await.map_err(io::Error::other)??;
                Ok(None)
            }
        })
    })
    .flatten();
    Ok((
        offer,
        PayloadSource::Stream(Box::new(StreamReader::new(Box::pin(blocks)))),
    ))
}

fn name(path: &Path) -> io::Result<&str> {
    let n = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| invalid("select a named UTF-8 path"))?;
    component(n)?;
    Ok(n)
}

fn check_type(path: &Path) -> io::Result<bool> {
    let m = path.symlink_metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(invalid("reparse points cannot be archived"));
        }
    }
    if !m.is_file() && !m.is_dir() {
        return Err(invalid(format!(
            "cannot archive link or special file: {}",
            path.display()
        )));
    }
    Ok(m.is_dir())
}

// Backpressure reaches the directory walker. Dropping the receiver releases
// even a blocked writer, without ever retaining a whole compressed archive.
struct Output(mpsc::Sender<Bytes>);
impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if !buf.is_empty() {
            self.0
                .blocking_send(Bytes::copy_from_slice(buf))
                .map_err(|_| io::ErrorKind::BrokenPipe)?;
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct Package<L, F> {
    writer: tar::Builder<zstd::Encoder<'static, Output>>,
    budget: Budget,
    list: L,
    open: F,
}
impl<L: Fn(&Path) -> io::Result<()>, F: Fn(&Path) -> io::Result<(u64, File)>> Package<L, F> {
    fn directory(&mut self, member: &str) -> io::Result<()> {
        self.budget.add(member, 0)?;
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Directory);
        header.set_mode(0o755);
        header.set_size(0);
        self.writer.append_data(&mut header, member, io::empty())
    }
    fn children(&mut self, path: &Path, parent: &str) -> io::Result<()> {
        if !check_type(path)? {
            return Err(invalid("directory changed since selection"));
        }
        (self.list)(path)?;
        let mut taken = HashSet::new();
        for child in fs::read_dir(path)? {
            let path = child?.path();
            let n = name(&path)?;
            if !taken.insert(n.to_lowercase()) {
                return Err(invalid(format!("case-insensitive name collision: {n}")));
            }
            self.entry(&path, &format!("{parent}/{n}"))?;
        }
        Ok(())
    }
    fn entry(&mut self, path: &Path, member: &str) -> io::Result<()> {
        if self.writer.get_ref().get_ref().0.is_closed() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if check_type(path)? {
            self.directory(member)?;
            return self.children(path, member);
        }
        let (size, mut file) = (self.open)(path)?;
        self.budget.add(member, size)?;
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_mode(0o644);
        header.set_size(size);
        let mut content = (&mut file).take(size);
        self.writer.append_data(&mut header, member, &mut content)?;
        if content.limit() != 0 || file.read(&mut [0u8; 1])? != 0 {
            return Err(invalid(format!(
                "file size changed during transfer: {member}"
            )));
        }
        Ok(())
    }
}
