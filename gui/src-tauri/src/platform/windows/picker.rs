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
            HAO_READ, HO_SEQUENTIAL_SCAN, HSO_SHARE_READ, IStorageItemHandleAccess,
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
            let props = f
                .resolve()
                .and_then(|s| s.GetBasicPropertiesAsync())
                .and_then(|op| op.join())
                .map_err(message)?;
            Ok((false, Some(props.Size().map_err(message)?)))
        }
        Some(Item::Folder(folder)) => {
            let folder = folder.resolve().map_err(message)?;
            check_item(
                path,
                Path::new(&folder.Path().map_err(message)?.to_string_lossy()),
                folder.Attributes().map_err(message)?.0,
            )
            .map_err(message)?;
            Ok((true, None))
        }
        None => Err("WINDOWS_PICKER_REQUIRED".into()),
    }
}

// WinRT can mask reparse flags. Verify the actual opened handle as well as
// the directory entry so an intervening junction cannot redirect a read.
fn check_handle(handle: HANDLE, expected: &Path) -> io::Result<()> {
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
        let path = if let Some(unc) = path.strip_prefix(r"\\?\UNC\") {
            PathBuf::from(format!(r"\\{unc}"))
        } else {
            PathBuf::from(path.strip_prefix(r"\\?\").unwrap_or(&path))
        };
        return check_item(expected, &path, 0);
    }
}

fn check_item(expected: &Path, actual: &Path, attrs: u32) -> io::Result<()> {
    if expected != actual || attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Cannot send a link or redirected folder entry",
        ));
    }
    Ok(())
}

fn read_file(grant: &AgileReference<StorageFile>, expected: &Path) -> io::Result<File> {
    let item = grant.resolve().map_err(io_error)?;
    check_item(
        expected,
        Path::new(&item.Path().map_err(io_error)?.to_string_lossy()),
        item.Attributes().map_err(io_error)?.0,
    )?;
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
    check_handle(handle, expected)?;
    Ok(file)
}

fn list(
    grants: &Mutex<Grants>,
    path: &Path,
    offset: usize,
) -> io::Result<archive::ProviderListing> {
    let Some(Item::Folder(folder)) = grants.lock().map_err(io_error)?.get(path).cloned() else {
        return Err(io::ErrorKind::PermissionDenied.into());
    };
    let folder = folder.resolve().map_err(io_error)?;
    check_item(
        path,
        Path::new(&folder.Path().map_err(io_error)?.to_string_lossy()),
        folder.Attributes().map_err(io_error)?.0,
    )?;
    let mut names = Vec::new();
    {
        let batch = folder
            .GetItemsAsync(offset as u32, 256)
            .and_then(|operation| operation.join())
            .map_err(|e| io_error(format!("Windows cannot list the selected folder ({e})")))?;
        let count = batch.Size().map_err(io_error)?;

        if offset + count as usize > 100_000 {
            return Err(io::Error::other("too many entries"));
        }
        let mut page = Vec::with_capacity(count as usize);
        for i in 0..count {
            let item = batch.GetAt(i).map_err(io_error)?;
            let name = item.Name().map_err(io_error)?.to_string_lossy();
            let child_path = path.join(&name);
            check_item(
                &child_path,
                Path::new(&item.Path().map_err(io_error)?.to_string_lossy()),
                item.Attributes().map_err(io_error)?.0,
            )?;
            let is_dir = item.IsOfType(StorageItemTypes::Folder).map_err(io_error)?;
            let child = if is_dir {
                Item::Folder(
                    AgileReference::new(&item.cast().map_err(io_error)?).map_err(io_error)?,
                )
            } else {
                Item::File(AgileReference::new(&item.cast().map_err(io_error)?).map_err(io_error)?)
            };
            page.push((child_path, child));
            names.push((name, is_dir));
        }
        let mut state = grants.lock().map_err(io_error)?;
        for (child_path, child) in page {
            if state.insert(child_path, child).is_some() {
                return Err(io::Error::other("duplicate folder entry"));
            }
        }
        if count < 256 {
            state.remove(path);
        }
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
        let size = read_file(&file, path)
            .and_then(|f| f.metadata())
            .map_err(message)?
            .len();
        let expected = path.clone();
        return Ok((
            TransferOffer {
                kind: Kind::File,
                name,
                size: Some(size),
            },
            PayloadSource::Reopen(Arc::new(move || read_file(&file, &expected))),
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
    let files = Arc::new(Mutex::new(items));
    let folders = files.clone();
    archive::prepare_paged(
        roots,
        level,
        progress,
        move |p, offset| list(&folders, p, offset),
        move |p| {
            let Some(Item::File(grant)) = files.lock().map_err(io_error)?.remove(p) else {
                return Err(io::ErrorKind::PermissionDenied.into());
            };
            let f = read_file(&grant, p)?;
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

    #[test]
    fn reject_redirected_entries_and_mismatched_handles() {
        let file = tempfile::NamedTempFile::new().unwrap();
        let path = file.path();
        let handle = HANDLE(file.as_raw_handle());
        check_handle(handle, path).unwrap();
        assert!(check_handle(handle, &path.with_extension("different")).is_err());
        assert!(check_item(path, path, FILE_ATTRIBUTE_REPARSE_POINT.0).is_err());
    }
}
