use super::{
    Budget, component, invalid,
    pipeline::{self, PackProgress, Queue},
    validate_level,
};
use crate::{
    orchestrate::PayloadSource,
    transfer::{Kind, TransferOffer},
};
use bytes::Bytes;
use futures_util::StreamExt;
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tokio::sync::mpsc;
use tokio_util::io::StreamReader;

/// Check only the top-level selections before rendezvous. No recursive size pass.
pub fn prepare(paths: Vec<PathBuf>, level: i32) -> io::Result<(TransferOffer, PayloadSource)> {
    prepare_tracked(paths, level, PackProgress::default())
}

pub fn prepare_tracked(
    paths: Vec<PathBuf>,
    level: i32,
    progress: PackProgress,
) -> io::Result<(TransferOffer, PayloadSource)> {
    prepare_batched(
        paths,
        level,
        progress,
        |_| Ok(None),
        |paths| {
            paths
                .iter()
                .map(|path| {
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
                })
                .collect()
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
    let open = Mutex::new(open);
    prepare_batched(paths, level, PackProgress::default(), list, move |batch| {
        batch.iter().map(|p| open.lock().unwrap()(p)).collect()
    })
}

/// The batch opener returns independent descriptors in the requested order.
pub fn prepare_batched<L, F>(
    paths: Vec<PathBuf>,
    level: i32,
    progress: PackProgress,
    list: L,
    open: F,
) -> io::Result<(TransferOffer, PayloadSource)>
where
    L: Fn(&Path) -> io::Result<ProviderListing> + Send + 'static,
    F: Fn(&[PathBuf]) -> io::Result<Vec<(u64, File)>> + Send + Sync + 'static,
{
    let roots = paths.into_iter().map(|path| {
        // Retain an explicitly selected Windows alias as the archive name.
        // Its resolved path is pinned separately before the stream is created.
        #[cfg(windows)]
        if reparse(&path.symlink_metadata()?) {
            let target = fs::canonicalize(&path)?;
            return Ok((std::path::absolute(path)?, check_type(&target)?));
        }
        let directory = check_type(&path)?;
        Ok((fs::canonicalize(path)?, directory))
    });
    prepare_roots(
        roots,
        Origin::Local,
        level,
        progress,
        move |p, _| list(p),
        false,
        open,
    )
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
    let open = Mutex::new(open);
    prepare_paged(
        paths,
        level,
        PackProgress::default(),
        move |path, offset| {
            if offset == 0 {
                list(path)
            } else {
                Ok(Some(vec![]))
            }
        },
        move |p| open.lock().unwrap()(p),
    )
}

/// Paged virtual listings. Offset is the number of children already consumed.
/// A page shorter than 256 entries ends a folder.
pub fn prepare_paged<L, F>(
    paths: Vec<(PathBuf, bool)>,
    level: i32,
    progress: PackProgress,
    list: L,
    open: F,
) -> io::Result<(TransferOffer, PayloadSource)>
where
    L: Fn(&Path, usize) -> io::Result<ProviderListing> + Send + 'static,
    F: Fn(&Path) -> io::Result<(u64, File)> + Send + Sync + 'static,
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
    prepare_roots(
        roots,
        Origin::Virtual,
        level,
        progress,
        list,
        true,
        move |batch| batch.iter().map(|p| open(p)).collect(),
    )
}

fn prepare_roots<L, F>(
    paths: impl ExactSizeIterator<Item = io::Result<(PathBuf, bool)>>,
    origin: Origin,
    level: i32,
    progress: PackProgress,
    list: L,
    paged: bool,
    open: F,
) -> io::Result<(TransferOffer, PayloadSource)>
where
    L: Fn(&Path, usize) -> io::Result<ProviderListing> + Send + 'static,
    F: Fn(&[PathBuf]) -> io::Result<Vec<(u64, File)>> + Send + Sync + 'static,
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
    #[cfg(windows)]
    let links = LinkScope::new(&inputs, origin, progress.clone())?;
    let blocks = futures_util::stream::once(async move {
        let (sender, receiver) =
            mpsc::channel::<Bytes>(if cfg!(target_os = "android") { 32 } else { 64 });
        let worker = tokio::task::spawn_blocking(move || {
            pipeline::run(Output(sender), level, progress, open, &root, |queue| {
                let mut pack = Package {
                    queue,
                    budget: Budget::default(),
                    list,
                    paged,
                    #[cfg(windows)]
                    links,
                };
                pack.budget.add(&root, 0)?;
                if single_dir {
                    let path = &inputs[0].0;
                    #[cfg(windows)]
                    let path = &pack.links.resolve_root(path);
                    pack.children(path, &root, origin)?;
                } else {
                    let mut taken = HashSet::new();
                    for (path, directory) in inputs {
                        let base = name(&path)?.to_owned();
                        #[cfg(windows)]
                        let path = pack.links.resolve_root(&path);
                        if origin == Origin::Local && check_type(&path)? != directory {
                            return Err(invalid("file type changed since selection"));
                        }
                        let mut candidate = base.clone();
                        let mut index = 1;
                        while !taken.insert(candidate.to_lowercase()) {
                            index += 1;
                            candidate = match Path::new(&base).extension().and_then(|s| s.to_str())
                            {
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
                Ok(())
            })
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

#[cfg(windows)]
fn reparse(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0
}

#[cfg(windows)]
struct LinkScope {
    targets: HashMap<PathBuf, PathBuf>,
    directories: HashSet<PathBuf>,
    files: HashSet<PathBuf>,
    ancestors: Vec<PathBuf>,
    progress: PackProgress,
}

#[cfg(windows)]
impl LinkScope {
    fn new(inputs: &[(PathBuf, bool)], origin: Origin, progress: PackProgress) -> io::Result<Self> {
        let mut scope = Self {
            targets: HashMap::new(),
            directories: HashSet::new(),
            files: HashSet::new(),
            ancestors: Vec::new(),
            progress,
        };
        if origin == Origin::Local {
            for (path, directory) in inputs {
                let target = fs::canonicalize(path)?;
                if check_type(&target)? != *directory {
                    return Err(invalid("selected link target changed type"));
                }
                if *directory {
                    scope.directories.insert(target.clone());
                } else {
                    scope.files.insert(target.clone());
                }
                scope.targets.insert(path.clone(), target);
            }
        }
        Ok(scope)
    }
    fn resolve_root(&self, path: &Path) -> PathBuf {
        self.targets
            .get(path)
            .cloned()
            .unwrap_or_else(|| path.to_owned())
    }
    fn follow(&self, path: &Path) -> Option<(PathBuf, bool)> {
        let target = fs::canonicalize(path).ok()?;
        if self.ancestors.contains(&target)
            || !(self.files.contains(&target)
                || target.ancestors().any(|p| self.directories.contains(p)))
        {
            return None;
        }
        let dir = check_type(&target).ok()?;
        Some((target, dir))
    }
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
pub(super) struct Output(pub(super) mpsc::Sender<Bytes>);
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

struct Package<'a, L> {
    queue: &'a mut Queue,
    #[cfg(windows)]
    links: LinkScope,
    budget: Budget,
    list: L,
    paged: bool,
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

impl<L: Fn(&Path, usize) -> io::Result<ProviderListing>> Package<'_, L> {
    fn children(&mut self, path: &Path, parent: &str, origin: Origin) -> io::Result<()> {
        if origin == Origin::Local && !check_type(path)? {
            return Err(invalid("directory changed since selection"));
        }
        #[cfg(windows)]
        if origin == Origin::Local {
            self.links.ancestors.push(path.to_owned());
            let result = self.contents(path, parent, origin);
            self.links.ancestors.pop();
            return result;
        }
        self.contents(path, parent, origin)
    }

    fn contents(&mut self, path: &Path, parent: &str, origin: Origin) -> io::Result<()> {
        let mut taken = HashSet::new();
        let mut offset = 0;
        loop {
            if let Some(children) = (self.list)(path, offset)? {
                let count = children.len();
                if children.len() > super::MAX_ENTRIES - self.budget.entries {
                    return Err(invalid("archive exceeds entry limit"));
                }
                // Never resolve provider names on disk, even if a local file with
                // the same name happens to exist underneath the selected root.
                for (n, _) in &children {
                    component(n)?;
                    reserve(&mut taken, n)?;
                }

                for (n, dir) in children {
                    self.entry(
                        &path.join(&n),
                        &format!("{parent}/{n}"),
                        dir,
                        Origin::Virtual,
                    )?;
                }
                if !self.paged || count < 256 {
                    return Ok(());
                }
                offset += count;
                continue;
            }
            break;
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
            #[cfg(windows)]
            let dir = {
                let metadata = child.metadata()?;
                if reparse(&metadata) {
                    // Flatten links into ordinary entries, retaining their display names.
                    // A redirect must stay within the roots authorized for this send.
                    if let Some((target, dir)) = self.links.follow(&path) {
                        self.entry(&target, &format!("{parent}/{n}"), dir, Origin::Local)?;
                    } else {
                        self.links.progress.skip_link();
                    }
                    continue;
                }
                is_directory(&path, &metadata)?
            };
            #[cfg(not(windows))]
            let dir = {
                let ty = child.file_type()?;
                if !ty.is_dir() && !ty.is_file() {
                    return Err(invalid("cannot archive link or special file"));
                }
                ty.is_dir()
            };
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
        self.budget.add(member, 0)?;
        self.queue.push(path, member, directory)?;
        if directory {
            self.children(path, member, origin)?;
        }
        Ok(())
    }
}
