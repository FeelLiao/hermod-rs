//! The Store share target (windows-share/ShareTarget.cpp) hands over one-shot
//! StorageItem grants. Only unpackaged builds may use --share paths.
use super::picker;
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use windows::{Storage::AccessCache::StorageApplicationPermissions, core::Result as WinResult};

const PREFIX: &str = "hermod-share-v1/";
const MAX_ITEMS: u32 = 1000;
const EXPIRY: u64 = 300;
static ARGUMENTS: Mutex<VecDeque<Vec<String>>> = Mutex::new(VecDeque::new());

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn enqueue_arguments(mut args: impl Iterator<Item = String>) {
    if args.next().as_deref() != Some("--share") {
        return;
    }
    let paths: Vec<_> = args.take(MAX_ITEMS as usize + 1).collect();
    if !paths.is_empty()
        && paths.len() <= MAX_ITEMS as usize
        && paths.iter().all(|p| Path::new(p).is_absolute())
        && let Ok(mut queue) = ARGUMENTS.lock()
        && queue.len() < 16
    {
        queue.push_back(paths);
    }
}

fn entry(metadata: &str) -> Option<(&str, u32, u32, u64)> {
    let (key, index) = metadata.strip_prefix(PREFIX)?.rsplit_once('/')?;
    let (key_id, count) = key.rsplit_once('/')?;
    let (time, id) = key_id.split_once('/')?;
    let (count, index) = (count.parse().ok()?, index.parse().ok()?);
    if id.len() != 16
        || !id.bytes().all(|c| c.is_ascii_hexdigit())
        || count > MAX_ITEMS
        || index >= count
    {
        return None;
    }
    Some((key, count, index, time.parse().ok()?))
}

pub fn take() -> Result<Vec<String>, String> {
    if !picker::packaged() {
        return Ok(ARGUMENTS
            .lock()
            .map_err(|_| "SHARE_FAILED")?
            .pop_front()
            .unwrap_or_default());
    }
    let list = StorageApplicationPermissions::FutureAccessList().map_err(|_| "SHARE_FAILED")?;
    let entries = list.Entries().map_err(|_| "SHARE_FAILED")?;
    let mut batches = BTreeMap::new();
    let mut stale = Vec::new();
    for i in 0..entries.Size().map_err(|_| "SHARE_FAILED")? {
        let item = entries.GetAt(i).map_err(|_| "SHARE_FAILED")?;
        let meta = item.Metadata.to_string_lossy();
        let Some((key, count, index, created)) = entry(&meta) else {
            continue;
        };
        if now().abs_diff(created) > EXPIRY {
            stale.push(item.Token);
            continue;
        }
        let slots = batches
            .entry(key.to_owned())
            .or_insert_with(|| vec![None; count as usize]);
        slots[index as usize] = Some(item.Token);
    }
    let expired = !stale.is_empty();
    for token in stale {
        let _ = list.Remove(&token);
    }
    // A concurrent producer may still be adding this batch. Wait for its wake-up.
    let Some(batch) = batches
        .into_values()
        .find(|slots| slots.iter().all(Option::is_some))
    else {
        return if expired {
            Err("SHARE_FAILED".into())
        } else {
            Ok(Vec::new())
        };
    };
    let tokens: Vec<_> = batch.into_iter().flatten().collect();
    let items = tokens
        .iter()
        .map(|t| list.GetItemAsync(t)?.join())
        .collect::<WinResult<Vec<_>>>();
    let result = items
        .map_err(|_| "SHARE_UNREADABLE".to_string())
        .and_then(picker::shared);
    for token in tokens {
        let _ = list.Remove(&token);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unpackaged_share_requires_explicit_absolute_paths() {
        let args = |args: &[&str]| enqueue_arguments(args.iter().map(|s| s.to_string()));
        args(&["--other", r"C:\one.txt"]);
        args(&["--share", "relative", r"C:\two.txt"]);
        let expected = [r"C:\a file.txt", r"D:\照片"];
        args(&["--share", expected[0], expected[1]]);
        assert_eq!(take().unwrap(), expected);
        assert!(take().unwrap().is_empty());
    }

    #[test]
    fn never_consume_other_grants_or_invalid_indices() {
        assert!(entry("Hermod-export-folder").is_none());
        assert!(entry("hermod-share-v1/123/0123456789abcdef/1/1").is_none());
        assert!(entry("hermod-share-v1/123/0123456789abcdef/999999/2").is_none());
        let (_, count, index, time) = entry("hermod-share-v1/123/0123456789abcdef/2/1").unwrap();
        assert_eq!((count, index, time), (2, 1, 123));
    }
}
