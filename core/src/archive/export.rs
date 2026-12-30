use super::{Budget, MAX_PATH, component, invalid};
use std::{
    fs::{self, File},
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
};

pub fn export(path: &Path, destination: &Path) -> io::Result<PathBuf> {
    export_with_cancel(path, destination, || false)
}

/// Only unpack into an isolated, empty directory. Never merge or overwrite.
/// The original archive remains available even on cancellation or malformed input.
pub fn export_with_cancel(
    path: &Path,
    destination: &Path,
    cancelled: impl Fn() -> bool,
) -> io::Result<PathBuf> {
    let input = File::open(path)?;
    if !input.metadata()?.is_file() {
        return Err(invalid("expected an archive file"));
    }
    let mut decoder = zstd::Decoder::new(input)?.single_frame();
    decoder.window_log_max(26)?;
    fs::create_dir_all(destination)?;
    let stage = tempfile::Builder::new()
        .prefix(".hermod-export-")
        .tempdir_in(destination)?;
    let mut stream = BufReader::with_capacity(128 * 1024, decoder);
    let root = extract(&mut stream, stage.path(), &cancelled)?;
    let mut input = stream.into_inner().finish();
    if input.read(&mut [0; 1])? != 0 {
        return Err(invalid("extra Zstandard frames or trailing bytes"));
    }
    if cancelled() {
        return Err(io::ErrorKind::Interrupted.into());
    }
    for n in 1..=9999 {
        let target = destination.join(if n == 1 {
            root.clone()
        } else {
            format!("{root} ({n})")
        });
        if target.try_exists()? {
            continue;
        }
        let result = publish(&stage.path().join(&root), &target);
        match result {
            Ok(()) => return Ok(target),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(err),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn publish(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)?;
    Ok(())
}
#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn publish(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

// Use raw TAR entries so long-name metadata cannot allocate unbounded memory,
// and so sparse files, PAX overrides and links cannot alter path semantics.
fn extract(
    stream: &mut impl Read,
    dest: &Path,
    cancelled: &impl Fn() -> bool,
) -> io::Result<String> {
    let mut budget = Budget::default();
    let mut root = None;
    let mut long = None;
    let mut buf = vec![0; 128 * 1024];
    let mut tar = tar::Archive::new(&mut *stream);
    for item in tar.entries()?.raw(true) {
        if cancelled() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let mut item = item?;
        let ty = item.header().entry_type();
        if ty.is_gnu_longname() {
            if long.is_some() || item.size() > MAX_PATH as u64 + 1 {
                return Err(invalid("invalid long path"));
            }
            let mut name = String::new();
            item.read_to_string(&mut name)?;
            if name.pop() != Some('\0') {
                return Err(invalid("unterminated long path"));
            }
            long = Some(name);
            continue;
        }
        if !(ty.is_file() || ty.is_dir()) || (ty.is_dir() && item.size() != 0) {
            return Err(invalid("unsupported archive entry"));
        }
        let name = match long.take() {
            Some(value) => value,
            None => String::from_utf8(item.path_bytes().into_owned())
                .map_err(|_| invalid("invalid UTF-8 path"))?,
        };
        let name = if ty.is_dir() {
            name.strip_suffix('/').unwrap_or(&name)
        } else {
            &name
        };
        budget.add(name, item.size())?;
        for segment in name.split('/') {
            component(segment)?;
        }
        let first = name.split('/').next().unwrap();
        if let Some(folder) = &root {
            if first != folder {
                return Err(invalid("multiple archive roots"));
            }
        } else {
            if name != first || !ty.is_dir() {
                return Err(invalid("missing Hermod root directory"));
            }
            root = Some(name.to_owned());
        }
        let target = dest.join(name);
        if ty.is_dir() {
            fs::create_dir(&target)?;
        } else {
            let mut file = crate::transfer::create_temp(&target)?;
            let mut remaining = item.size();
            while remaining != 0 {
                if cancelled() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let n = remaining.min(buf.len() as u64) as usize;
                item.read_exact(&mut buf[..n])?;
                file.write_all(&buf[..n])?;
                remaining -= n as u64;
            }
            file.flush()?;
        }
    }
    // The iterator consumes the first zero block. Require the second, the
    // decoder's checksum and EOF before committing the recovered directory.
    let mut end = [0; 512];
    stream.read_exact(&mut end)?;
    if long.is_some() || end != [0; 512] || stream.read(&mut [0; 1])? != 0 {
        return Err(invalid("invalid TAR terminator"));
    }
    root.ok_or_else(|| invalid("empty archive"))
}
