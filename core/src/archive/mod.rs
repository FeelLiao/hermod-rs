//! Single-stream TAR + Zstandard packages. Encoding starts on first read.
//! Receivers only persist the compressed bytes. Extraction is a separate action.
mod export;
mod pack;
mod pipeline;
pub use pipeline::{PackProgress, PackStats};

pub use export::{export, export_with_cancel};
pub use pack::{
    ProviderListing, prepare, prepare_batched, prepare_paged, prepare_tracked, prepare_virtual,
    prepare_with_provider,
};

use std::io;

/// Zstandard's fast preset. Level zero is its implicit default, not "off".
pub const DEFAULT_LEVEL: i32 = 1;
pub(crate) const BLOCK: usize = 128 * 1024;
const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 64;
const MAX_PATH: usize = 4096;
const MAX_BYTES: u64 = 1 << 40;
// Allow for TAR headers, padding and incompressible input without accepting
// an unlimited stream from a peer that never sends its trailer.
pub(crate) const MAX_WIRE_BYTES: u64 = MAX_BYTES + MAX_BYTES / 16;

pub fn validate_level(level: i32) -> io::Result<()> {
    if !matches!(level, -5..=-1 | 1..=9) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "zstd level must be -5..-1 or 1..9",
        ));
    }
    Ok(())
}

fn invalid(reason: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason.into())
}

// Validate each component before constructing an OS path, even on Unix.
fn component(name: &str) -> io::Result<()> {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    if name.is_empty()
        || name.len() > 255
        || name.ends_with(['.', ' '])
        || name
            .chars()
            .any(|c| c.is_control() || r#"/\<>:"|?*"#.contains(c))
        || matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        || ["COM", "LPT"].iter().any(|prefix| {
            matches!(
                stem.strip_prefix(prefix),
                Some("1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            )
        })
    {
        return Err(invalid(format!(
            "unsafe or non-portable file name: {name:?}"
        )));
    }
    Ok(())
}

#[derive(Default)]
struct Budget {
    entries: usize,
    bytes: u64,
}
impl Budget {
    fn add(&mut self, path: &str, len: u64) -> io::Result<()> {
        if path.len() > MAX_PATH
            || path.split('/').count() > MAX_DEPTH
            || self.entries >= MAX_ENTRIES
            || len > MAX_BYTES - self.bytes
        {
            return Err(invalid("archive exceeds path, entry or total size limit"));
        }
        self.entries += 1;
        self.bytes += len;
        Ok(())
    }
}
