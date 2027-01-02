//! Store AppContainer files are accessed through the items granted by the
//! system picker. A display path alone is never an authorization.
use hermod_core::{
    archive,
    orchestrate::PayloadSource,
    transfer::{Kind, TransferOffer},
};
use std::{
    collections::HashMap,
    fs::File,
    io,
    os::windows::io::FromRawHandle,
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, OnceLock},
};
use tauri::WebviewWindow;
use windows::{
    Storage::{
        AccessCache::StorageApplicationPermissions,
        CreationCollisionOption, NameCollisionOption,
        Pickers::{FileOpenPicker, FolderPicker, PickerLocationId},
        StorageDeleteOption, StorageFile, StorageFolder, StorageItemTypes,
    },
    Win32::{
        Foundation::{HANDLE, HWND},
        Storage::FileSystem::{
            FILE_ATTRIBUTE_REPARSE_POINT, FILE_NAME_NORMALIZED, GetFinalPathNameByHandleW,
        },
        System::WinRT::Storage::{
            HAO_READ, HAO_READ_ATTRIBUTES, HO_NONE, HO_SEQUENTIAL_SCAN, HSO_SHARE_DELETE,
            HSO_SHARE_READ, HSO_SHARE_WRITE, IStorageItemHandleAccess,
        },
        UI::Shell::IInitializeWithWindow,
    },
    core::{AgileReference, HSTRING, Interface, Result as WinResult, h},
};

static PACKAGED: OnceLock<bool> = OnceLock::new();
pub(super) fn set_packaged(value: bool) {
    let _ = PACKAGED.set(value);
}
pub fn packaged() -> bool {
    PACKAGED.get().copied().unwrap_or(false)
}

type Folder = AgileReference<StorageFolder>;
#[derive(Clone)]
enum Item {
    File(AgileReference<StorageFile>),
    Folder(Folder),
}
type Grants = HashMap<PathBuf, Item>;
static SELECTION: LazyLock<Mutex<Grants>> = LazyLock::new(Default::default);
fn message(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn io_error(e: impl std::fmt::Display) -> io::Error {
    io::Error::other(e.to_string())
}

// Start on the window thread, return control to its message pump immediately.
// Completion can run in a different COM apartment.
async fn show<T: Send + 'static>(
    window: &WebviewWindow,
    begin: impl FnOnce(HWND, tokio::sync::oneshot::Sender<WinResult<T>>) -> WinResult<()>
    + Send
    + 'static,
) -> Result<T, String> {
    let owner = window.clone();
    let (tx, rx) = tokio::sync::oneshot::channel();
    window
        .run_on_main_thread(move || {
            let result = owner.hwnd().map_err(message).and_then(|hwnd| {
                let (done, result) = tokio::sync::oneshot::channel();
                begin(HWND(hwnd.0), done).map_err(message)?;
                Ok(result)
            });
            let _ = tx.send(result);
        })
        .map_err(message)?;
    let pending = rx.await.map_err(message)??;
    pending.await.map_err(message)?.map_err(message)
}

pub async fn files(window: &WebviewWindow) -> Result<Vec<String>, String> {
    let items = show(window, |hwnd, done| {
        let picker = FileOpenPicker::new()?;
        // SAFETY: HWND is the live owning Tauri window on this UI thread.
        unsafe {
            picker.cast::<IInitializeWithWindow>()?.Initialize(hwnd)?;
        }
        picker.SetSuggestedStartLocation(PickerLocationId::Downloads)?;
        picker.FileTypeFilter()?.Append(h!("*"))?;
        picker.PickMultipleFilesAsync()?.when(move |result| {
            let _ = done.send(result.and_then(|files| {
                let mut items = Vec::new();
                for i in 0..files.Size()? {
                    let file = files.GetAt(i)?;
                    items.push((
                        file.Path()?.to_string_lossy(),
                        Item::File(AgileReference::new(&file)?),
                    ));
                }
                Ok(items)
            }));
        })
    })
    .await?;
    remember(items)
}

async fn folder(window: &WebviewWindow) -> Result<Option<Folder>, String> {
    show(window, |hwnd, done| {
        let picker = FolderPicker::new()?;
        // SAFETY: Same live window ownership as FileOpenPicker.
        unsafe {
            picker.cast::<IInitializeWithWindow>()?.Initialize(hwnd)?;
        }
        picker.SetSuggestedStartLocation(PickerLocationId::Downloads)?;
        picker.FileTypeFilter()?.Append(h!("*"))?;
        picker.PickSingleFolderAsync()?.when(move |result| {
            // A cancelled WinRT picker returns a null item with S_OK.
            let _ = done.send(match result {
                Ok(folder) => AgileReference::new(&folder).map(Some),
                Err(e) if e.code().is_ok() => Ok(None),
                Err(e) => Err(e),
            });
        })
    })
    .await
}

pub(super) fn shared(items: Vec<windows::Storage::IStorageItem>) -> Result<Vec<String>, String> {
    let mut grants = Vec::with_capacity(items.len());
    for item in items {
        let path = item.Path().map_err(message)?.to_string_lossy();
        let grant = if item.IsOfType(StorageItemTypes::Folder).map_err(message)? {
            Item::Folder(AgileReference::new(&item.cast().map_err(message)?).map_err(message)?)
        } else {
            Item::File(AgileReference::new(&item.cast().map_err(message)?).map_err(message)?)
        };
        grants.push((path, grant));
    }
    remember(grants)
}

fn remember(items: Vec<(String, Item)>) -> Result<Vec<String>, String> {
    if items.iter().any(|(p, _)| !Path::new(p).is_absolute()) {
        return Err("Choose a file or folder with a local path".into());
    }
    let mut grants = SELECTION.lock().map_err(message)?;
    Ok(items
        .into_iter()
        .map(|(p, item)| {
            grants.insert(PathBuf::from(&p), item);
            p
        })
        .collect())
}

pub async fn send_folder(window: &WebviewWindow) -> Result<Option<String>, String> {
    let Some(dir) = folder(window).await? else {
        return Ok(None);
    };
    let path = dir
        .resolve()
        .and_then(|f| f.Path())
        .map_err(message)?
        .to_string_lossy();
    Ok(remember(vec![(path, Item::Folder(dir))])?.pop())
}

pub fn forget(paths: &[PathBuf]) {
    if let Ok(mut grants) = SELECTION.lock() {
        for path in paths {
            grants.remove(path);
        }
    }
}

pub fn info(path: &Path) -> Result<(bool, Option<u64>), String> {
    let item = SELECTION.lock().map_err(message)?.get(path).cloned();
    match item {
        Some(Item::File(f)) => {
            // Shell properties can describe a link itself (zero bytes). Use
            // the same brokered handle as the actual transfer to size the target.
            let (_, file) = open_grant(&f).map_err(|_| "WINDOWS_LINK_UNAVAILABLE")?;
            Ok((false, Some(file.metadata().map_err(message)?.len())))
        }
        Some(Item::Folder(folder)) => {
            let folder = folder.resolve().map_err(message)?;
            if Path::new(&folder.Path().map_err(message)?.to_string_lossy()) != path {
                return Err("WINDOWS_LINK_UNAVAILABLE".into());
            }
            folder_target(&folder).map_err(|_| "WINDOWS_LINK_UNAVAILABLE")?;
            Ok((true, None))
        }
        None => Err("WINDOWS_PICKER_REQUIRED".into()),
    }
}

// WinRT can mask reparse flags. Verify the actual opened handle as well as
// the directory entry so an intervening junction cannot redirect a read.
fn final_path(handle: HANDLE) -> io::Result<PathBuf> {
    let mut buf = vec![0; 512];
    loop {
        // SAFETY: the owning File remains alive and the slice is writable.
        let n =
            unsafe { GetFinalPathNameByHandleW(handle, &mut buf, FILE_NAME_NORMALIZED) } as usize;
        if n == 0 {
            return Err(io::Error::last_os_error());
        }
        if n >= buf.len() {
            buf.resize(n + 1, 0);
            continue;
        }
        let path = String::from_utf16(&buf[..n]).map_err(io_error)?;
        return Ok(normalize(&path));
    }
}
fn normalize(path: &str) -> PathBuf {
    if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else {
        PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(path))
    }
}

fn folder_target(folder: &StorageFolder) -> io::Result<PathBuf> {
    // Authorization always comes from the StorageFolder, including when Windows
    // hides the REPARSE_POINT attribute on an item returned by the broker.
    if let Ok(access) = folder.cast::<IStorageItemHandleAccess>() {
        // SAFETY: only request metadata and take sole ownership of a valid handle.
        let handle = unsafe {
            access.Create(
                HAO_READ_ATTRIBUTES,
                HSO_SHARE_READ | HSO_SHARE_WRITE | HSO_SHARE_DELETE,
                HO_NONE,
                None,
            )
        };
        if let Ok(handle) = handle
            && !handle.is_invalid()
        {
            let _owner = unsafe { File::from_raw_handle(handle.0) };
            return final_path(handle);
        }
    }
    let path = PathBuf::from(folder.Path().map_err(io_error)?.to_string_lossy());
    match path.canonicalize() {
        Ok(path) => Ok(normalize(&path.to_string_lossy())),
        Err(_)
            if folder.Attributes().map_err(io_error)?.0 & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 =>
        {
            Ok(path)
        }
        Err(e) => Err(e),
    }
}

fn open_grant(grant: &AgileReference<StorageFile>) -> io::Result<(PathBuf, File)> {
    let item = grant.resolve().map_err(io_error)?;
    let access: IStorageItemHandleAccess = item.cast().map_err(io_error)?;
    // SAFETY: Create transfers ownership of a fresh synchronous file handle.
    // File is its only owner and closes it on all return paths.
    let handle = unsafe { access.Create(HAO_READ, HSO_SHARE_READ, HO_SEQUENTIAL_SCAN, None) }
        .map_err(io_error)?;
    if handle.is_invalid() {
        return Err(io::Error::other("invalid Windows file handle"));
    }
    // SAFETY: the valid handle returned by Create has no other owner.
    let file = unsafe { File::from_raw_handle(handle.0) };
    Ok((final_path(handle)?, file))
}

// Keep virtual member paths separate from their resolved NTFS targets.
// A grant for an alias can never widen the scope of its containing folder.
#[derive(Default)]
struct Scope {
    roots: Vec<(PathBuf, bool)>,
}
impl Scope {
    fn allows(&self, actual: &Path) -> bool {
        self.roots
            .iter()
            .any(|(root, directory)| actual == root || (*directory && actual.starts_with(root)))
    }
}

// StorageFolder.GetItemsAsync silently omits file symlinks on NTFS. Query
// only missing names on the user's directory handle. Open every such item
// through StorageFolder again so the OS still enforces the picker grant.
fn file_links(
    folder: &StorageFolder,
    expected: &Path,
) -> io::Result<std::collections::BTreeSet<String>> {
    use std::mem::offset_of;
    use windows::Win32::Storage::FileSystem::{
        FILE_ID_BOTH_DIR_INFO as Entry, FileIdBothDirectoryInfo, GetFileInformationByHandleEx,
    };
    let mut links = std::collections::BTreeSet::new();
    let Ok(access) = folder.cast::<IStorageItemHandleAccess>() else {
        return Ok(links);
    };
    // SAFETY: a fresh read-only directory handle is exclusively owned here.
    let Ok(handle) = (unsafe {
        access.Create(
            HAO_READ,
            HSO_SHARE_READ | HSO_SHARE_WRITE | HSO_SHARE_DELETE,
            HO_NONE,
            None,
        )
    }) else {
        // Non-filesystem providers only support their WinRT listing.
        return Ok(links);
    };
    if handle.is_invalid() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let _owner = unsafe { File::from_raw_handle(handle.0) };
    if final_path(handle)? != expected {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut data = vec![0u8; 32768];
    let mut scanned = 0;
    loop {
        // SAFETY: writable buffer sized in bytes, valid until the synchronous call returns.
        if let Err(e) = unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileIdBothDirectoryInfo,
                data.as_mut_ptr().cast(),
                data.len() as u32,
            )
        } {
            if e.code() == windows::Win32::Foundation::ERROR_NO_MORE_FILES.to_hresult() {
                break;
            }
            if scanned == 0 {
                return Ok(links);
            }
            return Err(io_error(e));
        }
        let mut record = &data[..];
        loop {
            scanned += 1;
            if scanned > 100_002 || record.len() < offset_of!(Entry, FileName) {
                return Err(io::ErrorKind::InvalidData.into());
            }
            // Read scalar fields from byte slices, without casting variable-length
            // records to aligned Rust structs.
            let field = |at| u32::from_le_bytes(record[at..at + 4].try_into().unwrap());
            let attr = field(offset_of!(Entry, FileAttributes));
            if attr & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && attr & 0x10 == 0 {
                let len = field(offset_of!(Entry, FileNameLength)) as usize;
                let raw = record[offset_of!(Entry, FileName)..]
                    .get(..len)
                    .ok_or(io::ErrorKind::InvalidData)?;
                if !len.is_multiple_of(2) {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let wide = raw
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(u16::from_le_bytes)
                    .collect::<Vec<_>>();
                let name = String::from_utf16(&wide).map_err(io_error)?;
                hermod_core::transfer::validate_filename(&name).map_err(io_error)?;
                links.insert(name);
            }
            let next = field(offset_of!(Entry, NextEntryOffset)) as usize;
            if next == 0 {
                break;
            }
            record = record.get(next..).ok_or(io::ErrorKind::InvalidData)?;
        }
    }
    Ok(links)
}

struct PendingFolder {
    folder: Folder,
    ancestors: Vec<PathBuf>,
    cursor: u32,
    missing: Option<std::collections::BTreeSet<String>>,
}

#[derive(Default)]
struct Tree {
    files: HashMap<PathBuf, (AgileReference<StorageFile>, PathBuf)>,
    folders: HashMap<PathBuf, PendingFolder>,
}

fn list(
    tree: &Mutex<Tree>,
    scope: &Scope,
    progress: &archive::PackProgress,
    path: &Path,
) -> io::Result<archive::ProviderListing> {
    let mut pending = tree
        .lock()
        .map_err(io_error)?
        .folders
        .remove(path)
        .ok_or(io::ErrorKind::PermissionDenied)?;
    let folder = pending.folder.resolve().map_err(io_error)?;
    let parent = folder_target(&folder)?;
    if pending.ancestors.last() != Some(&parent) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    if pending.missing.is_none() {
        pending.missing = Some(file_links(&folder, &parent)?);
    }
    let missing = pending.missing.as_mut().unwrap();
    let mut names = Vec::new();
    // A skipped entry advances the provider cursor, not the number of emitted
    // TAR members. Fill the page so a skipped link never truncates the directory.
    while names.len() < 256 {
        let request = 256 - names.len() as u32;
        let batch = folder
            .GetItemsAsync(pending.cursor, request)
            .and_then(|op| op.join())
            .map_err(io_error)?;
        let count = batch.Size().map_err(io_error)?;
        pending.cursor += count;
        if pending.cursor > 100_000 {
            return Err(io::Error::other("too many entries"));
        }
        for i in 0..count {
            let item = batch.GetAt(i).map_err(io_error)?;
            let name = item.Name().map_err(io_error)?.to_string_lossy();
            hermod_core::transfer::validate_filename(&name).map_err(io_error)?;
            let child = path.join(&name);
            let directory = item.IsOfType(StorageItemTypes::Folder).map_err(io_error)?;
            let attributes = item.Attributes().map_err(io_error)?.0;
            let reparse = missing.remove(&name) || attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
            let expected = parent.join(&name);
            if directory {
                let sub: StorageFolder = item.cast().map_err(io_error)?;
                let target = match folder_target(&sub) {
                    Ok(target) if scope.allows(&target) && !pending.ancestors.contains(&target) => {
                        target
                    }
                    Err(e) if !reparse => return Err(e),
                    _ => {
                        progress.skip_link();
                        continue;
                    }
                };
                let mut ancestors = pending.ancestors.clone();
                ancestors.push(target);
                let sub = PendingFolder {
                    folder: AgileReference::new(&sub).map_err(io_error)?,
                    ancestors,
                    cursor: 0,
                    missing: None,
                };
                if tree
                    .lock()
                    .map_err(io_error)?
                    .folders
                    .insert(child, sub)
                    .is_some()
                {
                    return Err(io::Error::other("duplicate folder entry"));
                }
            } else {
                let grant =
                    AgileReference::new(&item.cast().map_err(io_error)?).map_err(io_error)?;
                let actual = PathBuf::from(item.Path().map_err(io_error)?.to_string_lossy());
                let target = if reparse || (actual != expected && actual != child) {
                    match open_grant(&grant) {
                        Ok((resolved, _)) if scope.allows(&resolved) => resolved,
                        _ => {
                            progress.skip_link();
                            continue;
                        }
                    }
                } else {
                    expected
                };
                if tree
                    .lock()
                    .map_err(io_error)?
                    .files
                    .insert(child, (grant, target))
                    .is_some()
                {
                    return Err(io::Error::other("duplicate file entry"));
                }
            }
            names.push((name, directory));
        }
        if count < request {
            break;
        }
    }
    while names.len() < 256 {
        let Some(name) = missing.pop_first() else {
            break;
        };
        let grant = folder
            .GetFileAsync(&HSTRING::from(&name))
            .and_then(|op| op.join())
            .and_then(|file| AgileReference::new(&file));
        let Ok(grant) = grant else {
            progress.skip_link();
            continue;
        };
        let Ok((target, _)) = open_grant(&grant) else {
            progress.skip_link();
            continue;
        };
        if !scope.allows(&target) {
            progress.skip_link();
            continue;
        }
        if tree
            .lock()
            .map_err(io_error)?
            .files
            .insert(path.join(&name), (grant, target))
            .is_some()
        {
            return Err(io::Error::other("duplicate linked file"));
        }
        names.push((name, false));
    }
    if names.len() == 256 {
        tree.lock()
            .map_err(io_error)?
            .folders
            .insert(path.to_owned(), pending);
    }
    Ok(Some(names))
}

pub fn prepare(
    paths: &[PathBuf],
    level: i32,
    progress: archive::PackProgress,
) -> Result<(TransferOffer, PayloadSource), String> {
    let selected = SELECTION.lock().map_err(message)?;
    let mut items = Grants::new();
    for p in paths {
        let item = selected
            .get(p)
            .ok_or("Select this item with the Windows picker to grant access")?;
        items.insert(p.clone(), item.clone());
    }
    drop(selected);
    if let [path] = paths
        && let Some(Item::File(file)) = items.get(path).cloned()
    {
        let name = file
            .resolve()
            .and_then(|f| f.Name())
            .map_err(message)?
            .to_string_lossy();
        let (expected, original) = open_grant(&file).map_err(message)?;
        let size = original.metadata().map_err(message)?.len();
        return Ok((
            TransferOffer {
                kind: Kind::File,
                name,
                size: Some(size),
            },
            PayloadSource::Reopen(Arc::new(move || {
                let (actual, file) = open_grant(&file)?;
                if actual != expected {
                    return Err(io::ErrorKind::PermissionDenied.into());
                }
                Ok(file)
            })),
        ));
    }
    let roots = paths
        .iter()
        .map(|p| (p.clone(), matches!(items.get(p), Some(Item::Folder(_)))))
        .collect();
    // A selected parent supplies its children, including explicitly selected descendants.
    let dirs: std::collections::HashSet<_> = items
        .iter()
        .filter(|(_, item)| matches!(item, Item::Folder(_)))
        .map(|(path, _)| path.clone())
        .collect();
    items.retain(|path, _| !path.ancestors().skip(1).any(|a| dirs.contains(a)));
    let mut scope = Scope::default();
    let mut tree = Tree::default();
    for (path, item) in items {
        match item {
            Item::Folder(folder) => {
                let target = folder_target(&folder.resolve().map_err(message)?).map_err(message)?;
                scope.roots.push((target.clone(), true));
                tree.folders.insert(
                    path,
                    PendingFolder {
                        folder,
                        ancestors: vec![target],
                        cursor: 0,
                        missing: None,
                    },
                );
            }
            Item::File(file) => {
                let (target, _) = open_grant(&file).map_err(message)?;
                scope.roots.push((target.clone(), false));
                tree.files.insert(path, (file, target));
            }
        }
    }
    let tree = Arc::new(Mutex::new(tree));
    let folders = tree.clone();
    let scope = Arc::new(scope);

    let stats = progress.clone();
    archive::prepare_paged(
        roots,
        level,
        progress,
        move |p, _| list(&folders, &scope, &stats, p),
        move |p| {
            let (grant, expected) = tree
                .lock()
                .map_err(io_error)?
                .files
                .remove(p)
                .ok_or(io::ErrorKind::PermissionDenied)?;
            let (actual, f) = open_grant(&grant)?;
            if actual != expected {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok((f.metadata()?.len(), f))
        },
    )
    .map_err(message)
}

fn token() -> &'static HSTRING {
    h!("HermodExportFolder")
}

pub fn forget_default() {
    if packaged()
        && let Ok(list) = StorageApplicationPermissions::FutureAccessList()
    {
        let _ = list.Remove(token());
    }
}

pub async fn default_folder(window: &WebviewWindow) -> Result<Option<PathBuf>, String> {
    let Some(grant) = folder(window).await? else {
        return Ok(None);
    };
    let dir = grant.resolve().map_err(message)?;
    let path = PathBuf::from(dir.Path().map_err(message)?.to_string_lossy());
    if !path.is_absolute() {
        return Err("Choose a local export folder".into());
    }
    StorageApplicationPermissions::FutureAccessList()
        .and_then(|list| list.AddOrReplaceOverloadDefaultMetadata(token(), &dir))
        .map_err(message)?;
    Ok(Some(path))
}

fn saved_folder(path: &Path) -> WinResult<Option<Folder>> {
    let list = StorageApplicationPermissions::FutureAccessList()?;
    if !list.ContainsItem(token())? {
        return Ok(None);
    }
    let dir = list.GetFolderAsync(token())?.join()?;
    if Path::new(&dir.Path()?.to_string_lossy()) != path {
        return Ok(None);
    }
    Ok(Some(AgileReference::new(&dir)?))
}

pub async fn export_folder(
    window: &WebviewWindow,
    default: Option<PathBuf>,
) -> Result<Option<Folder>, String> {
    if let Some(path) = default
        && let Some(saved) =
            tauri::async_runtime::spawn_blocking(move || saved_folder(&path).ok().flatten())
                .await
                .map_err(message)?
    {
        return Ok(Some(saved));
    }
    // Legacy path-only settings or a revoked grant: ask for a fresh selection.
    folder(window).await
}

fn copy_file(
    path: &Path,
    dir: &StorageFolder,
    collision: NameCollisionOption,
) -> io::Result<StorageFile> {
    let source = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))
        .and_then(|op| op.join())
        .map_err(io_error)?;
    source
        .CopyOverload(dir, &HSTRING::from(path.file_name().unwrap()), collision)
        .and_then(|op| op.join())
        .map_err(io_error)
}

fn copy_children(path: &Path, dir: &StorageFolder) -> io::Result<()> {
    for child in std::fs::read_dir(path)? {
        let child = child?;
        if child.file_type()?.is_dir() {
            let folder = dir
                .CreateFolderAsync(
                    &HSTRING::from(child.file_name()),
                    CreationCollisionOption::FailIfExists,
                )
                .and_then(|op| op.join())
                .map_err(io_error)?;
            copy_children(&child.path(), &folder)?;
        } else if child.file_type()?.is_file() {
            copy_file(&child.path(), dir, NameCollisionOption::FailIfExists)?;
        } else {
            return Err(io::Error::other("unexpected export entry"));
        }
    }
    Ok(())
}

pub fn export(grant: Folder, source: &Path, unpack: bool, cache: &Path) -> Result<String, String> {
    let dir = grant.resolve().map_err(message)?;
    if !unpack {
        return copy_file(source, &dir, NameCollisionOption::GenerateUniqueName)
            .map_err(message)?
            .Path()
            .map(|p| p.to_string_lossy())
            .map_err(message);
    }
    // Validate the complete untrusted archive in app-private storage. Only
    // publish after the final checksum, and never merge into existing trees.
    let stage = tempfile::Builder::new()
        .prefix(".export-")
        .tempdir_in(cache)
        .map_err(message)?;
    let root = archive::export(source, stage.path()).map_err(message)?;
    let temp_name = format!("Hermod-{:016x}.partial", getrandom::u64().map_err(message)?);
    let dest = dir
        .CreateFolderAsync(
            &HSTRING::from(temp_name),
            CreationCollisionOption::FailIfExists,
        )
        .and_then(|op| op.join())
        .map_err(message)?;
    let result = copy_children(&root, &dest).map_err(message).and_then(|()| {
        dest.RenameAsync(
            &HSTRING::from(root.file_name().unwrap()),
            NameCollisionOption::GenerateUniqueName,
        )
        .and_then(|op| op.join())
        .map_err(message)
    });
    if let Err(err) = result {
        let _ = dest
            .DeleteAsync(StorageDeleteOption::Default)
            .and_then(|op| op.join());
        return Err(err);
    }
    dest.Path().map(|p| p.to_string_lossy()).map_err(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;

    #[test]
    fn a_path_alone_does_not_authorize_a_file() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert_eq!(info(file.path()).unwrap_err(), "WINDOWS_PICKER_REQUIRED");
        assert!(prepare(&[file.path().to_owned()], 1, Default::default()).is_err());
    }

    #[tokio::test]
    async fn winrt_shared_folder_follows_internal_links_and_skips_cycles() {
        use std::os::windows::fs::{symlink_dir, symlink_file};
        use tokio::io::AsyncReadExt;
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("Source");
        let inside = path.join("files");
        let outside = tmp.path().join("private");
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::create_dir(&outside).unwrap();
        std::fs::write(inside.join("a.txt"), b"hello").unwrap();
        std::fs::write(outside.join("outside.txt"), b"no").unwrap();
        if let Err(e) = symlink_dir(&inside, path.join("copy")) {
            if e.raw_os_error() == Some(1314) {
                return;
            }
            panic!("{e}");
        }
        symlink_dir(&path, path.join("cycle")).unwrap();
        symlink_dir(&outside, path.join("outside")).unwrap();
        symlink_file(inside.join("a.txt"), path.join("file.txt")).unwrap();
        symlink_file(outside.join("outside.txt"), path.join("private.txt")).unwrap();
        let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(path.as_path()))
            .unwrap()
            .join()
            .unwrap();
        // The page boundary must not truncate the last item or omit a file
        // symlink that GetItemsAsync does not include in the directory list.
        for i in 0..260 {
            std::fs::write(path.join(format!("entry-{i}.bin")), b"page").unwrap();
        }
        let linked = folder.GetFileAsync(h!("file.txt")).unwrap().join().unwrap();
        let selected = shared(vec![linked.cast().unwrap()]).unwrap();
        let linked_path = PathBuf::from(&selected[0]);
        assert_eq!(info(&linked_path).unwrap(), (false, Some(5)));
        let (offer, PayloadSource::Reopen(open)) =
            prepare(std::slice::from_ref(&linked_path), 1, Default::default()).unwrap()
        else {
            panic!()
        };
        let mut content = Vec::new();
        std::io::Read::read_to_end(&mut open().unwrap(), &mut content).unwrap();
        assert_eq!(offer.size, Some(5));
        assert_eq!(content, b"hello");
        forget(&[linked_path]);
        let grants = shared(vec![folder.cast().unwrap()]).unwrap();
        assert_eq!(grants[0], path.to_string_lossy());
        let stats = archive::PackProgress::default();
        let (_, PayloadSource::Stream(mut stream)) =
            prepare(std::slice::from_ref(&path), 1, stats.clone()).unwrap()
        else {
            panic!()
        };
        forget(&[path]);
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).await.unwrap();
        let package = tmp.path().join("test.tar.zst");
        std::fs::write(&package, bytes).unwrap();
        let output = archive::export(&package, &tmp.path().join("out")).unwrap();
        for name in ["files/a.txt", "copy/a.txt", "file.txt"] {
            assert_eq!(std::fs::read(output.join(name)).unwrap(), b"hello");
        }
        assert!(!output.join("cycle").exists());
        assert!(!output.join("private.txt").exists());
        assert!(!output.join("outside").exists());
        assert_eq!(stats.snapshot().skipped_links, 3);
        assert_eq!(stats.snapshot().files, 263);
    }
    #[test]
    fn reject_redirected_entries_and_mismatched_handles() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path();
        let handle = HANDLE(file.as_raw_handle());
        let actual = final_path(handle).unwrap();
        assert_eq!(actual, path);
        let allow = Scope {
            roots: vec![(path.to_owned(), false)],
        };
        assert!(allow.allows(&actual));
        assert!(!allow.allows(&path.with_extension("different")));
        assert!(!allow.allows(&path.join("child")));
    }
}
