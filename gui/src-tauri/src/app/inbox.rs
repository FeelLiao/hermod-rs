//! 收件箱：inbox/ 目录 + inbox.json 索引。
//! 已验证条目可删除（同时删除文件）。复制或解包导出均保留原件。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use hermod_core::orchestrate::Receipt;

use super::settings::atomic_write;

const INDEX_VERSION: u32 = 1;
const INDEX_NAME: &str = "inbox.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InboxEntry {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archive: bool,
    pub id: String,
    pub file_name: String,
    /// 相对 inbox 目录的文件名（safe_destination_path 已去重）。
    pub stored_name: String,
    pub size: u64,
    pub sha256: String,
    /// Unix 秒。
    pub received_at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct IndexFile {
    version: u32,
    entries: Vec<InboxEntry>,
}

/// 可 Clone 的收件箱句柄；索引在内存持有，磁盘为唯一权威（每次变更立即落盘）。
#[derive(Debug, Clone)]
pub struct Inbox {
    dir: PathBuf,
    entries: Arc<Mutex<Vec<InboxEntry>>>,
}

fn random_id() -> String {
    let mut bytes = [0u8; 8];
    {
        use rand_core::Rng;
        let mut rng = rand_core::UnwrapErr(getrandom::SysRng);
        rng.fill_bytes(&mut bytes);
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl Inbox {
    pub fn open(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("create inbox dir: {e}"))?;
        let index_path = dir.join(INDEX_NAME);
        let entries = match std::fs::read(&index_path) {
            Ok(bytes) => {
                let parsed: IndexFile = serde_json::from_slice(&bytes)
                    .map_err(|e| format!("invalid {INDEX_NAME}: {e}"))?;
                if parsed.version != INDEX_VERSION {
                    return Err(format!(
                        "unsupported {INDEX_NAME} version {}",
                        parsed.version
                    ));
                }
                parsed.entries
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(format!("read {INDEX_NAME}: {error}")),
        };
        Ok(Self {
            dir: dir.to_path_buf(),
            entries: Arc::new(Mutex::new(entries)),
        })
    }

    fn save_index(&self, entries: &[InboxEntry]) -> Result<(), String> {
        let file = IndexFile {
            version: INDEX_VERSION,
            entries: entries.to_vec(),
        };
        let bytes =
            serde_json::to_vec_pretty(&file).map_err(|e| format!("serialize index: {e}"))?;
        atomic_write(&self.dir.join(INDEX_NAME), &bytes)
    }

    /// 已验证的接收结果登记进索引（文件已由 orchestrate::receive 落入 inbox/）。
    pub fn register(&self, receipt: &Receipt) -> Result<InboxEntry, String> {
        let entry = InboxEntry {
            archive: receipt.kind == hermod_core::transfer::Kind::Archive,
            id: random_id(),
            file_name: receipt
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string(),
            stored_name: receipt
                .path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string(),
            size: receipt.size,
            sha256: receipt.sha256.clone(),
            received_at: unix_now(),
        };
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| "inbox lock poisoned".to_string())?;
        entries.push(entry.clone());
        self.save_index(&entries)?;
        Ok(entry)
    }

    pub fn list(&self) -> Vec<InboxEntry> {
        self.entries
            .lock()
            .map(|entries| entries.clone())
            .unwrap_or_default()
    }

    pub fn path_of(&self, entry: &InboxEntry) -> PathBuf {
        self.dir.join(&entry.stored_name)
    }

    /// 删除条目并删除对应文件；索引不变时跳过落盘。
    pub fn remove(&self, id: &str) -> Result<bool, String> {
        let mut entries = self
            .entries
            .lock()
            .map_err(|_| "inbox lock poisoned".to_string())?;
        let Some(position) = entries.iter().position(|entry| entry.id == id) else {
            return Ok(false);
        };
        let entry = entries.remove(position);
        let path = self.path_of(&entry);
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("remove {}: {e}", path.display()))?;
        }
        self.save_index(&entries)?;
        Ok(true)
    }

    /// 普通文件和原包按原样复制，传输包仅在用户选择导出时解开。
    pub fn export(&self, id: &str, dest_dir: &Path, raw: bool) -> Result<PathBuf, String> {
        let entries = self.list();
        let entry = entries
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| "inbox entry not found".to_string())?;
        let source = self.path_of(entry);
        if !source.exists() {
            return Err(format!("file missing: {}", source.display()));
        }
        if entry.archive && !raw {
            return hermod_core::archive::export(&source, dest_dir)
                .map_err(|e| format!("unpack archive: {e}"));
        }
        std::fs::create_dir_all(dest_dir).map_err(|e| format!("create dest: {e}"))?;
        let file_name = source
            .file_name()
            .ok_or_else(|| "invalid source path".to_string())?;
        let mut dest = dest_dir.join(file_name);
        if dest.exists() {
            // 重名：追加序号，不静默覆盖
            let stem = dest
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("file")
                .to_string();
            let ext = dest
                .extension()
                .and_then(|n| n.to_str())
                .map(|e| format!(".{e}"))
                .unwrap_or_default();
            for i in 1.. {
                let candidate = dest_dir.join(format!("{stem} ({i}){ext}"));
                if !candidate.exists() {
                    dest = candidate;
                    break;
                }
            }
        }
        std::fs::copy(&source, &dest).map_err(|e| format!("copy: {e}"))?;
        Ok(dest)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hermod-inbox-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn old_index_and_ordinary_tar_zst_are_always_copied() {
        let dir = tempfile::tempdir().unwrap();
        let inbox = Inbox::open(dir.path()).unwrap();
        let path = dir.path().join("data.tar.zst");
        std::fs::write(&path, b"plain").unwrap();
        let entry = inbox
            .register(&Receipt {
                path,
                sha256: "abc".into(),
                size: 5,
                kind: hermod_core::transfer::Kind::File,
            })
            .unwrap();
        let index = std::fs::read_to_string(dir.path().join(INDEX_NAME)).unwrap();
        assert!(!index.contains("\"archive\""));
        let inbox = Inbox::open(dir.path()).unwrap();
        assert!(!inbox.list()[0].archive);
        let path = inbox
            .export(&entry.id, &dir.path().join("out"), false)
            .unwrap();
        assert_eq!(std::fs::read(path).unwrap(), b"plain");
    }

    #[tokio::test]
    async fn archive_survives_restart_and_allows_separate_raw_and_unpacked_exports() {
        use hermod_core::{archive, orchestrate::PayloadSource, transfer::Kind};
        use tokio::io::AsyncReadExt;
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("photos");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a"), b"123").unwrap();
        let (offer, PayloadSource::Stream(mut stream)) = archive::prepare(vec![folder], 1).unwrap()
        else {
            panic!("expected an archive source")
        };
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).await.unwrap();
        let inbox_dir = dir.path().join("inbox");
        let inbox = Inbox::open(&inbox_dir).unwrap();
        let path = inbox_dir.join(&offer.name);
        std::fs::write(&path, &bytes).unwrap();
        let entry = inbox
            .register(&Receipt {
                path: path.clone(),
                sha256: hermod_core::transfer::hash_bytes(&bytes),
                size: bytes.len() as u64,
                kind: Kind::Archive,
            })
            .unwrap();
        let inbox = Inbox::open(&inbox_dir).unwrap();
        assert!(inbox.list()[0].archive);
        assert_eq!(inbox_dir.read_dir().unwrap().count(), 2);
        let dest = dir.path().join("out");
        let raw = inbox.export(&entry.id, &dest, true).unwrap();
        assert_eq!(std::fs::read(raw).unwrap(), bytes);
        assert!(!dest.join("photos").exists());
        let root = inbox.export(&entry.id, &dest, false).unwrap();
        assert_eq!(std::fs::read(root.join("a")).unwrap(), b"123");
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn register_list_remove_roundtrip() {
        let dir = temp_dir("roundtrip");
        let inbox = Inbox::open(&dir).unwrap();
        let receipt = Receipt {
            path: dir.join("hello.txt"),
            sha256: "abc".into(),
            size: 5,
            kind: hermod_core::transfer::Kind::File,
        };
        std::fs::write(dir.join("hello.txt"), b"hello").unwrap();
        let entry = inbox.register(&receipt).unwrap();
        assert_eq!(inbox.list().len(), 1);
        assert!(inbox.remove(&entry.id).unwrap());
        assert!(!dir.join("hello.txt").exists());
        assert!(!inbox.remove(&entry.id).unwrap());
        assert!(inbox.list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_copies_without_delete_and_dedups() {
        let dir = temp_dir("export");
        let inbox = Inbox::open(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"data").unwrap();
        let receipt = Receipt {
            path: dir.join("a.txt"),
            sha256: "x".into(),
            size: 4,
            kind: hermod_core::transfer::Kind::File,
        };
        let entry = inbox.register(&receipt).unwrap();
        let dest = dir.join("out");
        std::fs::create_dir_all(&dest).unwrap();
        let copied = inbox.export(&entry.id, &dest, false).unwrap();
        assert!(copied.exists());
        assert!(dir.join("a.txt").exists());
        let copied2 = inbox.export(&entry.id, &dest, false).unwrap();
        assert_ne!(copied, copied2);
        assert!(copied2.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
