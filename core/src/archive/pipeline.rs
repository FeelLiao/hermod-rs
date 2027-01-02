//! A bounded, ordered read-ahead window. Only the writer owns TAR and Zstd.
//! Dropping the reader closes Output and unwinds the scoped workers.
use super::{BLOCK, Budget, invalid, pack::Output};
use std::{
    fs::File,
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, SyncSender},
    },
    thread,
};

#[derive(Clone, Default)]
pub struct PackProgress(Arc<Mutex<PackStats>>);

#[derive(Clone, Debug, Default)]
pub struct PackStats {
    pub bytes: u64,
    pub files: u64,
    pub folders: u64,
    /// Links outside the selection, inaccessible links and directory cycles.
    pub skipped_links: u64,
    pub current: String,
    pub level: i32,
    pub workers: u32,
}
impl PackProgress {
    #[cfg(windows)]
    pub fn skip_link(&self) {
        self.0.lock().unwrap().skipped_links += 1;
    }

    pub fn snapshot(&self) -> PackStats {
        self.0.lock().unwrap().clone()
    }
}

// Count original bytes as they enter TAR, independently of compressed output.
// Place the counter below BufReader so large files update once per read-ahead.
struct TrackedRead<'a, R>(R, &'a PackProgress);
impl<R: Read> Read for TrackedRead<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(buf)?;
        self.1.0.lock().unwrap().bytes += n as u64;
        Ok(n)
    }
}

const MOBILE: bool = cfg!(target_os = "android");
const BATCH: usize = 4;
const WINDOW: usize = if MOBILE { 6 } else { 16 };
const READ: usize = if MOBILE { 128 * 1024 } else { 256 * 1024 };

struct Entry {
    member: String,
    path: Option<PathBuf>,
}
struct Prepared {
    member: String,
    header: tar::Header,
    bytes: Vec<u8>,
    tail: Option<File>,
    size: u64,
}
type Response = io::Result<Vec<Prepared>>;
type Job = (Vec<Entry>, SyncSender<Response>);
pub(super) struct Queue {
    jobs: SyncSender<Job>,
    order: SyncSender<Receiver<Response>>,
    batch: Vec<Entry>,
}
fn stopped<T>(_: T) -> io::Error {
    io::ErrorKind::BrokenPipe.into()
}
impl Queue {
    pub(super) fn push(&mut self, path: &Path, member: &str, directory: bool) -> io::Result<()> {
        self.batch.push(Entry {
            member: member.into(),
            path: (!directory).then(|| path.to_owned()),
        });
        if self.batch.len() == BATCH {
            self.flush()?
        }
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.batch.is_empty() {
            return Ok(());
        }
        let (tx, rx) = mpsc::sync_channel(1);
        self.order.send(rx).map_err(stopped)?;
        self.jobs
            .send((std::mem::take(&mut self.batch), tx))
            .map_err(stopped)
    }
}
fn header(directory: bool, size: u64) -> tar::Header {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(if directory {
        tar::EntryType::Directory
    } else {
        tar::EntryType::Regular
    });
    h.set_mode(if directory { 0o755 } else { 0o644 });
    h.set_size(size);
    h
}
fn checked_end(file: &mut File, member: &str) -> io::Result<()> {
    if file.read(&mut [0; 1])? != 0 {
        return Err(invalid(format!(
            "file size changed during transfer: {member}"
        )));
    }
    Ok(())
}
fn read_batch(
    batch: Vec<Entry>,
    open: &impl Fn(&[PathBuf]) -> io::Result<Vec<(u64, File)>>,
    pool: &Mutex<Vec<Vec<u8>>>,
) -> Response {
    let paths: Vec<_> = batch.iter().filter_map(|e| e.path.clone()).collect();
    let opened = if paths.is_empty() {
        Vec::new()
    } else {
        open(&paths)?
    };
    if opened.len() != paths.len() {
        return Err(invalid("provider returned wrong file count"));
    }
    let mut files = opened.into_iter();
    batch
        .into_iter()
        .map(|entry| {
            let member = entry.member;
            let Some(_) = entry.path else {
                return Ok(Prepared {
                    member,
                    header: header(true, 0),
                    size: 0,
                    bytes: vec![],
                    tail: None,
                });
            };
            let (size, mut file) = files.next().unwrap();
            if size > super::MAX_BYTES {
                return Err(invalid("archive exceeds size limit"));
            }
            let mut bytes = pool.lock().unwrap().pop().unwrap_or_default();
            bytes.resize(size.min(READ as u64) as usize, 0);
            if let Err(err) = file.read_exact(&mut bytes) {
                return Err(if err.kind() == io::ErrorKind::UnexpectedEof {
                    invalid(format!("file size changed during transfer: {member}"))
                } else {
                    err
                });
            }
            let tail = if size == bytes.len() as u64 {
                checked_end(&mut file, &member)?;
                None
            } else {
                Some(file)
            };
            Ok(Prepared {
                member,
                header: header(false, size),
                size,
                bytes,
                tail,
            })
        })
        .collect()
}

pub(super) fn run(
    output: Output,
    level: i32,
    stats: PackProgress,
    open: impl Fn(&[PathBuf]) -> io::Result<Vec<(u64, File)>> + Sync,
    root: &str,
    walk: impl FnOnce(&mut Queue) -> io::Result<()> + Send,
) -> io::Result<()> {
    let cores = thread::available_parallelism().map_or(2, usize::from);
    let readers = cores.clamp(2, if MOBILE { 4 } else { 8 });
    let workers = if MOBILE {
        u32::from(cores >= 6)
    } else {
        (cores / 3).min(3) as u32
    };
    let closed = output.0.clone();
    let mut zstd = zstd::Encoder::with_writer(zstd::stream::zio::Writer::new_with_capacity(
        output,
        zstd::stream::raw::Encoder::new(level)?,
        BLOCK,
    ));
    zstd.include_checksum(true)?;
    if workers > 0 {
        zstd.multithread(workers)?
    }
    let mut tar = tar::Builder::new(BufWriter::with_capacity(2 * BLOCK, zstd));
    let mut budget = Budget::default();
    budget.add(root, 0)?;
    tar.append_data(&mut header(true, 0), root, io::empty())?;
    // Send the header before any provider calls. Only flush at frame boundaries.
    tar.get_mut().flush()?;
    *stats.0.lock().unwrap() = PackStats {
        folders: 1,
        workers,
        level,
        ..Default::default()
    };
    let pool = Mutex::new(Vec::new());
    let (jobs, work) = mpsc::sync_channel::<Job>(WINDOW);
    let work = Mutex::new(work);
    let (order, results) = mpsc::sync_channel(WINDOW);
    thread::scope(|scope| -> io::Result<()> {
        for i in 0..readers {
            thread::Builder::new()
                .name(format!("archive-read-{i}"))
                .spawn_scoped(scope, || {
                    loop {
                        let next = work.lock().unwrap().recv();
                        let Ok((batch, reply)) = next else { break };
                        if closed.is_closed() {
                            break;
                        }
                        let result = read_batch(batch, &open, &pool);
                        let _ = reply.send(result);
                    }
                })?;
        }
        let walker = thread::Builder::new()
            .name("archive-walk".into())
            .spawn_scoped(scope, move || {
                let mut queue = Queue {
                    jobs,
                    order,
                    batch: Vec::new(),
                };
                walk(&mut queue)?;
                queue.flush()
            })?;

        // The order channel bounds in-flight jobs, including completed out-of-order
        // batches. At most (WINDOW+1)*BATCH files are retained, even on a slow disk.
        for reply in results {
            for mut item in reply.recv().map_err(stopped)?? {
                if closed.is_closed() {
                    return Err(stopped(()));
                }
                budget.add(&item.member, item.size)?;
                let directory = item.header.entry_type().is_dir();
                if !directory {
                    let mut s = stats.0.lock().unwrap();
                    s.current.clone_from(&item.member);
                    s.bytes += item.bytes.len() as u64;
                }
                let mut input = item.bytes.as_slice();
                if let Some(mut file) = item.tail {
                    let left = item.size - item.bytes.len() as u64;
                    let mut rest = (&mut file).take(left);
                    let mut buffered = (&mut input).chain(io::BufReader::with_capacity(
                        READ,
                        TrackedRead(&mut rest, &stats),
                    ));
                    tar.append_data(&mut item.header, &item.member, &mut buffered)?;
                    if rest.limit() != 0 {
                        return Err(invalid("file shortened during transfer"));
                    }
                    checked_end(&mut file, &item.member)?;
                } else {
                    tar.append_data(&mut item.header, &item.member, input)?;
                }
                if item.bytes.capacity() > 0 {
                    pool.lock().unwrap().push(item.bytes)
                }
                let mut s = stats.0.lock().unwrap();
                if directory {
                    s.folders += 1
                } else {
                    s.files += 1;
                }
            }
        }
        walker
            .join()
            .map_err(|_| io::Error::other("archive walk failed"))?
    })?;
    let buf = tar.into_inner()?;
    buf.into_inner().map_err(|err| err.into_error())?.finish()?;
    stats.0.lock().unwrap().current.clear();
    Ok(())
}
