use super::{BLOCK, Budget, component, invalid, validate_level};
use crate::{
    orchestrate::PayloadSource,
    transfer::{Kind, TransferOffer},
};
use bytes::Bytes;
use futures_util::StreamExt;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
};
use tokio::sync::mpsc;
use tokio_util::io::StreamReader;

/// Check only the top-level selections before rendezvous. No recursive size pass.
pub fn prepare(paths: Vec<PathBuf>, level: i32) -> io::Result<(TransferOffer, PayloadSource)> {
    prepare_with_provider(
        paths,
        level,
        |_| Ok(None),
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
            if is_directory(path, &meta)? {
                return Err(invalid("expected a regular file"));
            }
            Ok((meta.len(), file))
        },
    )
}

/// Virtual children as (single name, is_directory). An empty directory must
/// return `Some(vec![])`. Only `None` delegates to the local filesystem.
pub type ProviderListing = Option<Vec<(String, bool)>>;

/// A document provider can list a physical selection's virtual descendants
/// and supply a descriptor and TAR length without creating child placeholders.
/// Each directory beneath a virtual listing must also have a virtual listing.
/// Both callbacks run on the blocking worker after the peer is ready.
pub fn prepare_with_provider<L, F>(
    paths: Vec<PathBuf>,
    level: i32,
    list: L,
    open: F,
) -> io::Result<(TransferOffer, PayloadSource)>
where
    L: Fn(&Path) -> io::Result<ProviderListing> + Send + 'static,
    F: Fn(&Path) -> io::Result<(u64, File)> + Send + 'static,
{
    let roots = paths.into_iter().map(|path| {
        let directory = check_type(&path)?;
        Ok((fs::canonicalize(path)?, directory))
    });
    prepare_roots(roots, Origin::Local, level, list, open)
}

/// Archive picker-authorized virtual roots as (absolute path, is_directory).
/// The caller must validate authorization and reject links at the provider.
/// Paths are identifiers only. No filesystem access or fallback is performed
/// for roots or descendants, even when the listing callback returns `None`.
pub fn prepare_virtual<L, F>(
    paths: Vec<(PathBuf, bool)>,
    level: i32,
    list: L,
    open: F,
) -> io::Result<(TransferOffer, PayloadSource)>
where
    L: Fn(&Path) -> io::Result<ProviderListing> + Send + 'static,
    F: Fn(&Path) -> io::Result<(u64, File)> + Send + 'static,
{
    let roots = paths.into_iter().map(|(path, directory)| {
        if !path.is_absolute()
            || path.to_str().is_none_or(|s| {
                s.split(std::path::is_separator)
                    .any(|part| matches!(part, "." | ".."))
            })
        {
            return Err(invalid("expected a normalized absolute provider path"));
        }
        name(&path)?;
        Ok((path, directory))
    });
    prepare_roots(roots, Origin::Virtual, level, list, open)
}

fn prepare_roots<L, F>(
    paths: impl ExactSizeIterator<Item = io::Result<(PathBuf, bool)>>,
    origin: Origin,
    level: i32,
    list: L,
    open: F,
) -> io::Result<(TransferOffer, PayloadSource)>
where
    L: Fn(&Path) -> io::Result<ProviderListing> + Send + 'static,
    F: Fn(&Path) -> io::Result<(u64, File)> + Send + 'static,
{
    validate_level(level)?;
    if paths.len() == 0 || paths.len() > super::MAX_ENTRIES {
        return Err(invalid("invalid selection size"));
    }
    let mut inputs = Vec::new();
    let mut seen = HashMap::new();
    for item in paths {
        let (path, directory) = item?;
        match seen.insert(path.clone(), directory) {
            Some(previous) if previous != directory => {
                return Err(invalid("conflicting root types"));
            }
            Some(_) => (),
            None => inputs.push((path, directory)),
        }
    }
    // Parent selections subsume children, independent of the selection order.
    inputs.retain(|(p, _)| !p.ancestors().skip(1).any(|a| seen.get(a) == Some(&true)));
    let single_dir = inputs.len() == 1 && inputs[0].1;
    let root = if single_dir {
        name(&inputs[0].0)?.to_owned()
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
        let (sender, receiver) = mpsc::channel::<Bytes>(2);
        let worker = tokio::task::spawn_blocking(move || {
            // Match the wire block size instead of splitting each Zstd block
            // across multiple 32 KiB messages and waking the sender for each.
            let mut encoder =
                zstd::Encoder::with_writer(zstd::stream::zio::Writer::new_with_capacity(
                    Output(sender),
                    zstd::stream::raw::Encoder::new(level)?,
                    BLOCK,
                ));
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
                pack.children(&inputs[0].0, &root, origin)?;
            } else {
                let mut taken = HashSet::new();
                for (path, directory) in inputs {
                    if origin == Origin::Local && check_type(&path)? != directory {
                        return Err(invalid("file type changed since selection"));
                    }
                    let base = name(&path)?;
                    let mut candidate = base.to_owned();
                    let mut index = 1;
                    while !taken.insert(candidate.to_lowercase()) {
                        index += 1;
                        candidate = match path.extension().and_then(|s| s.to_str()) {
                            Some(ext) if !directory => {
                                let stem = &base[..base.len() - ext.len() - 1];
                                format!("{stem} ({index}).{ext}")
                            }
                            _ => format!("{base} ({index})"),
                        };
                    }
                    component(&candidate)?;
                    pack.entry(&path, &format!("{root}/{candidate}"), directory, origin)?;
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
    is_directory(path, &path.symlink_metadata()?)
}

fn is_directory(path: &Path, m: &fs::Metadata) -> io::Result<bool> {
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

#[derive(Clone, Copy, PartialEq)]
enum Origin {
    Local,
    Virtual,
}

fn reserve(taken: &mut HashSet<String>, name: &str) -> io::Result<()> {
    if !taken.insert(name.to_lowercase()) {
        return Err(invalid(format!("case-insensitive name collision: {name}")));
    }
    Ok(())
}

impl<L: Fn(&Path) -> io::Result<ProviderListing>, F: Fn(&Path) -> io::Result<(u64, File)>>
    Package<L, F>
{
    fn directory(&mut self, member: &str) -> io::Result<()> {
        self.budget.add(member, 0)?;
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Directory);
        header.set_mode(0o755);
        header.set_size(0);
        self.writer.append_data(&mut header, member, io::empty())
    }
    fn children(&mut self, path: &Path, parent: &str, origin: Origin) -> io::Result<()> {
        if origin == Origin::Local && !check_type(path)? {
            return Err(invalid("directory changed since selection"));
        }
        let mut taken = HashSet::new();
        if let Some(children) = (self.list)(path)? {
            if children.len() > super::MAX_ENTRIES - self.budget.entries {
                return Err(invalid("archive exceeds entry limit"));
            }
            // Never resolve provider names on disk, even if a local file with
            // the same name happens to exist underneath the selected root.
            for (n, _) in &children {
                component(n)?;
                reserve(&mut taken, n)?;
            }
            drop(taken);
            for (n, dir) in children {
                self.entry(
                    &path.join(&n),
                    &format!("{parent}/{n}"),
                    dir,
                    Origin::Virtual,
                )?;
            }
            return Ok(());
        }
        if origin == Origin::Virtual {
            return Err(invalid("missing virtual directory listing"));
        }
        for child in fs::read_dir(path)? {
            let child = child?;
            let path = child.path();
            let n = name(&path)?;
            reserve(&mut taken, n)?;
            // DirEntry caches the file attributes returned by FindNextFile
            // on Windows. Still recheck directories and opened file handles.
            let dir = is_directory(&path, &child.metadata()?)?;
            self.entry(&path, &format!("{parent}/{n}"), dir, Origin::Local)?;
        }
        Ok(())
    }
    fn entry(
        &mut self,
        path: &Path,
        member: &str,
        directory: bool,
        origin: Origin,
    ) -> io::Result<()> {
        if self.writer.get_ref().get_ref().0.is_closed() {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if directory {
            self.directory(member)?;
            return self.children(path, member, origin);
        }
        let (size, mut file) = (self.open)(path)?;
        self.budget.add(member, size)?;
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_mode(0o644);
        header.set_size(size);
        let mut content = (&mut file).take(size);
        // tar copies via a small dyn Read buffer. Read ahead only on larger
        // members, keeping the size guard beneath the buffer for provider FDs.
        if size >= BLOCK as u64 {
            self.writer.append_data(
                &mut header,
                member,
                BufReader::with_capacity(BLOCK, &mut content),
            )?;
        } else {
            self.writer.append_data(&mut header, member, &mut content)?;
        }
        if content.limit() != 0 || file.read(&mut [0u8; 1])? != 0 {
            return Err(invalid(format!(
                "file size changed during transfer: {member}"
            )));
        }
        Ok(())
    }
}
