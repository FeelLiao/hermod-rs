use hermod_core::{
    archive::{self, DEFAULT_LEVEL, export, export_with_cancel, prepare, prepare_with_provider},
    orchestrate::PayloadSource,
    transfer::{Kind, TransferOffer},
};
use std::{fs, io, path::Path, time::Duration};
use tokio::io::AsyncReadExt;

#[test]
fn unknown_size_is_reserved_for_archives() {
    let mut offer = TransferOffer {
        kind: Kind::File,
        name: "a".into(),
        size: Some(0),
    };
    offer.validate().unwrap();
    assert_eq!(
        serde_json::to_string(&offer).unwrap(),
        r#"{"kind":"file","name":"a","size":0}"#
    );
    offer.size = None;
    for kind in [Kind::File, Kind::Stream, Kind::Text] {
        offer.kind = kind;
        assert!(offer.validate().is_err());
    }
    offer.kind = Kind::Archive;
    offer.validate().unwrap();
    let wire = r#"{"kind":"archive","name":"a"}"#;
    assert_eq!(serde_json::to_string(&offer).unwrap(), wire);
    assert_eq!(serde_json::from_str::<TransferOffer>(wire).unwrap(), offer);
    offer.size = Some(0);
    assert!(offer.validate().is_err());
    assert_eq!(DEFAULT_LEVEL, 1);
    for level in [-6, 0, 10] {
        assert!(archive::validate_level(level).is_err());
    }
}

#[tokio::test]
async fn first_compressed_bytes_arrive_before_the_first_file_is_read() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("file"), b"x").unwrap();
    let (release, gate) = std::sync::mpsc::channel();
    let (_, PayloadSource::Stream(mut reader)) = prepare_with_provider(
        vec![dir.path().into()],
        -3,
        |_| Ok(None),
        move |_| {
            // A provider may block while fetching data or fail to open a member.
            gate.recv_timeout(Duration::from_secs(5)).unwrap();
            Err(io::ErrorKind::PermissionDenied.into())
        },
    )
    .unwrap() else {
        panic!("expected a sequential source")
    };
    let mut magic = [0; 4];
    tokio::time::timeout(Duration::from_secs(3), reader.read_exact(&mut magic))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(magic, [0x28, 0xb5, 0x2f, 0xfd]);
    release.send(()).unwrap();
    let error = reader.read_to_end(&mut Vec::new()).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
}

#[tokio::test]
async fn virtual_folders_stream_without_creating_child_placeholders() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("selection");
    fs::create_dir(&root).unwrap();
    let doc = tmp.path().join("provider-content");
    let data = vec![42; 256 * 1024 + 17];
    fs::write(&doc, &data).unwrap();
    let (_, PayloadSource::Stream(mut reader)) = prepare_with_provider(
        vec![root.clone()],
        DEFAULT_LEVEL,
        |path| match path.file_name().unwrap().to_str().unwrap() {
            "selection" => Ok(Some(vec![("照片".into(), true), ("empty".into(), true)])),
            "照片" => Ok(Some(vec![("原图.bin".into(), false)])),
            "empty" => Ok(Some(vec![])),
            _ => panic!("unexpected provider path {path:?}"),
        },
        move |path| {
            assert!(path.ends_with("selection/照片/原图.bin"));
            let file = fs::File::open(&doc)?;
            Ok((file.metadata()?.len(), file))
        },
    )
    .unwrap() else {
        panic!("expected a sequential source")
    };
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.unwrap();
    assert_eq!(root.read_dir().unwrap().count(), 0);
    let package = tmp.path().join("selection.tar.zst");
    fs::write(&package, bytes).unwrap();
    let exported = export(&package, &tmp.path().join("out")).unwrap();
    assert!(exported.join("empty").is_dir());
    assert_eq!(fs::read(exported.join("照片/原图.bin")).unwrap(), data);
}

#[tokio::test]
async fn virtual_roots_merge_selected_children_without_reading_the_filesystem() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("virtual");
    let doc = tmp.path().join("provider-content");
    fs::write(&doc, b"tree").unwrap();
    let (offer, PayloadSource::Stream(mut reader)) = archive::prepare_virtual(
        vec![
            (root.join("child.txt"), false),
            (root.clone(), true),
            (root.clone(), true),
        ],
        DEFAULT_LEVEL,
        |path| {
            assert!(path.ends_with("virtual"));
            Ok(Some(vec![("child.txt".into(), false)]))
        },
        move |path| {
            assert!(path.ends_with("virtual/child.txt"));
            Ok((4, fs::File::open(&doc)?))
        },
    )
    .unwrap() else {
        panic!("expected a sequential source")
    };
    assert_eq!(offer.name, "virtual.tar.zst");
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.unwrap();
    assert!(!root.exists());
    let package = tmp.path().join(offer.name);
    fs::write(&package, bytes).unwrap();
    let exported = export(&package, &tmp.path().join("out")).unwrap();
    assert_eq!(fs::read(exported.join("child.txt")).unwrap(), b"tree");
    assert_eq!(exported.read_dir().unwrap().count(), 1);
}

#[tokio::test]
async fn virtual_roots_require_absolute_ids_and_explicit_listings() {
    let tmp = tempfile::tempdir().unwrap();
    let selected = tmp.path().join("selected");
    fs::create_dir(&selected).unwrap();
    fs::write(selected.join("secret"), b"private").unwrap();
    let prepare = |paths| {
        archive::prepare_virtual(
            paths,
            DEFAULT_LEVEL,
            |_| Ok(None),
            |_| panic!("virtual provider fell back to a local path"),
        )
    };
    for roots in [
        vec![("relative".into(), true)],
        vec![(selected.join("../escape"), true)],
        vec![(selected.join("./dot"), true)],
        vec![(selected.clone(), false), (selected.clone(), true)],
    ] {
        assert!(prepare(roots).is_err());
    }
    let (_, PayloadSource::Stream(mut reader)) = prepare(vec![(selected, true)]).unwrap() else {
        panic!("expected a sequential source")
    };
    let error = reader.read_to_end(&mut Vec::new()).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
}

#[tokio::test]
async fn reject_invalid_virtual_lists_before_opening_children() {
    let tmp = tempfile::tempdir().unwrap();
    // Even if a same-named directory exists on disk, None below a virtual
    // directory is an error. Never fall back to reading its local contents.
    fs::create_dir(tmp.path().join("nested")).unwrap();
    fs::write(tmp.path().join("nested/private"), b"local data").unwrap();
    for children in [
        vec![("../escape".into(), false)],
        vec![(r"parent\child".into(), true)],
        vec![("CON.txt".into(), false)],
        vec![("name".into(), false), ("NAME".into(), true)],
        vec![("nested".into(), true)],
    ] {
        let (_, PayloadSource::Stream(mut reader)) = prepare_with_provider(
            vec![tmp.path().into()],
            DEFAULT_LEVEL,
            move |path| Ok((!path.ends_with("nested")).then(|| children.clone())),
            |_| panic!("invalid provider list allowed a file to be opened"),
        )
        .unwrap() else {
            panic!("expected a sequential source")
        };
        let error = reader.read_to_end(&mut Vec::new()).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}

#[tokio::test]
async fn provider_cannot_mask_a_changed_root_or_incorrect_file_length() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("selected");
    fs::create_dir(&root).unwrap();
    let (_, PayloadSource::Stream(mut reader)) = prepare_with_provider(
        vec![root.clone()],
        DEFAULT_LEVEL,
        |_| panic!("root was replaced"),
        |_| panic!("root was replaced"),
    )
    .unwrap() else {
        panic!("expected a sequential source")
    };
    fs::remove_dir(&root).unwrap();
    fs::write(&root, vec![0; 256 * 1024]).unwrap();
    let error = reader.read_to_end(&mut Vec::new()).await.unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    for size in [256 * 1024 - 1, 256 * 1024 + 1] {
        let (_, PayloadSource::Stream(mut reader)) = prepare_with_provider(
            vec![root.clone()],
            DEFAULT_LEVEL,
            |_| panic!("selected a file"),
            move |path| Ok((size, fs::File::open(path)?)),
        )
        .unwrap() else {
            panic!("expected a sequential source")
        };
        let error = reader.read_to_end(&mut Vec::new()).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }
}

#[tokio::test]
async fn mixed_roots_preserve_long_names_empty_items_and_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    let copies = dir.path().join("other");
    fs::create_dir_all(&source).unwrap();
    fs::create_dir_all(&copies).unwrap();
    let file = source.join("a.txt");
    let duplicate = copies.join("a.txt");
    fs::write(&file, b"one").unwrap();
    fs::write(&duplicate, b"two").unwrap();
    let folder = source.join("文档");
    fs::create_dir(&folder).unwrap();
    let long = "照片".repeat(28);
    fs::write(folder.join(&long), []).unwrap();
    let (_, PayloadSource::Stream(mut reader)) = prepare(
        vec![
            file.clone(),
            duplicate,
            folder.join(&long),
            folder.clone(),
            file,
        ],
        9,
    )
    .unwrap() else {
        panic!("expected a sequential source")
    };
    // Added after preparation, before the stream is polled.
    fs::create_dir(folder.join("empty")).unwrap();
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.unwrap();
    let archive = dir.path().join("test.tar.zst");
    fs::write(&archive, &bytes).unwrap();
    let dest = dir.path().join("export");
    let root = export(&archive, &dest).unwrap();
    assert_eq!(fs::read(root.join("a.txt")).unwrap(), b"one");
    assert_eq!(fs::read(root.join("a (2).txt")).unwrap(), b"two");
    assert_eq!(root.read_dir().unwrap().count(), 3);
    assert!(root.join("文档/empty").is_dir());
    assert_eq!(root.join("文档").join(&long).metadata().unwrap().len(), 0);
    assert_ne!(root, export(&archive, &dest).unwrap());
    assert_eq!(fs::read(&archive).unwrap(), bytes);
    let cancelled = || true;
    assert_eq!(
        export_with_cancel(&archive, &dest, cancelled)
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
    let mut corrupt = bytes.clone();
    *corrupt.last_mut().unwrap() ^= 1;
    for broken in [
        &bytes[..bytes.len() - 1],
        &corrupt,
        &[bytes.clone(), bytes.clone()].concat(),
    ] {
        fs::write(&archive, broken).unwrap();
        assert!(export(&archive, &dest).is_err());
        assert_eq!(dest.read_dir().unwrap().count(), 2);
    }
}

fn malformed(path: &Path, member: &str, ty: tar::EntryType) {
    let mut tar = tar::Builder::new(Vec::new());
    for (name, kind) in [("folder", tar::EntryType::Directory), (member, ty)] {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(kind);
        header.set_size(0);
        // Deliberately bypass tar::Builder's path validation.
        header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
        header.set_cksum();
        tar.append(&header, io::empty()).unwrap();
    }
    let data = tar.into_inner().unwrap();
    fs::write(path, zstd::encode_all(data.as_slice(), 1).unwrap()).unwrap();
}

#[test]
fn export_rejects_unsafe_members_without_leaving_partial_output() {
    use tar::EntryType::{Directory, Link, Regular, Symlink};
    let dir = tempfile::tempdir().unwrap();
    let archive = dir.path().join("source");
    let dest = dir.path().join("out");
    for (name, kind) in [
        ("folder/../../escape", Regular),
        ("folder/CON.txt", Regular),
        ("folder/file:ads", Regular),
        ("folder/link", Link),
        ("folder/symlink", Symlink),
        ("folder", Directory),
        ("another", Directory),
        ("/absolute", Directory),
        ("folder/trailing.", Regular),
    ] {
        malformed(&archive, name, kind);
        assert!(export(&archive, &dest).is_err(), "{name}");
        assert!(archive.exists());
        assert_eq!(dest.read_dir().unwrap().count(), 0);
    }
}

#[tokio::test]
async fn paginated_reads_are_concurrent_ordered_and_measured() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let tmp = tempfile::tempdir().unwrap();
    let doc = tmp.path().join("fixture");
    fs::write(&doc, b"hello").unwrap();
    let live = Arc::new(AtomicUsize::new(0));
    let peak = Arc::new(AtomicUsize::new(0));
    let maximum = peak.clone();
    let stats = archive::PackProgress::default();
    let (_, PayloadSource::Stream(mut r)) = archive::prepare_paged(
        vec![(tmp.path().join("photos"), true)],
        1,
        stats.clone(),
        |_, offset| {
            Ok(Some(
                (offset..(offset + 256).min(269))
                    .map(|i| (format!("{i}.txt"), false))
                    .collect(),
            ))
        },
        move |_| {
            let n = live.fetch_add(1, Ordering::SeqCst) + 1;
            maximum.fetch_max(n, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(2));
            live.fetch_sub(1, Ordering::SeqCst);
            Ok((5, fs::File::open(&doc)?))
        },
    )
    .unwrap() else {
        panic!()
    };
    let mut bytes = vec![];
    r.read_to_end(&mut bytes).await.unwrap();
    assert!(peak.load(Ordering::SeqCst) > 1);
    let snapshot = stats.snapshot();
    assert_eq!(
        (snapshot.files, snapshot.folders, snapshot.bytes),
        (269, 1, 1345)
    );
    let mut tar = tar::Archive::new(zstd::Decoder::new(bytes.as_slice()).unwrap());
    let names: Vec<_> = tar
        .entries()
        .unwrap()
        .skip(1)
        .map(|e| e.unwrap().path().unwrap().into_owned())
        .collect();
    assert_eq!(names.len(), 269);
    for (i, n) in names.iter().enumerate() {
        assert_eq!(n, &Path::new("photos").join(format!("{i}.txt")));
    }
}
#[tokio::test]
async fn partial_batches_never_commit_an_archive() {
    let tmp = tempfile::tempdir().unwrap();
    let (_, PayloadSource::Stream(mut r)) = archive::prepare_batched(
        vec![tmp.path().into()],
        1,
        Default::default(),
        |_| Ok(Some((0..300).map(|i| (i.to_string(), false)).collect())),
        |_| Ok(vec![]),
    )
    .unwrap() else {
        panic!()
    };
    let err = tokio::time::timeout(Duration::from_secs(5), r.read_to_end(&mut vec![]))
        .await
        .unwrap()
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::InvalidData);
}

#[cfg(windows)]
fn junction(link: &Path, target: &Path) {
    // Directory junctions require no symlink privilege on Windows CI.
    let status=std::process::Command::new("powershell.exe")
        .args(["-NoProfile","-NonInteractive","-Command","New-Item -ItemType Junction -Path $env:HERMOD_TEST_LINK -Target $env:HERMOD_TEST_TARGET -ErrorAction Stop | Out-Null"])
        .env("HERMOD_TEST_LINK",link)
        .env("HERMOD_TEST_TARGET",target)
        .status().unwrap();
    assert!(status.success());
}

#[cfg(windows)]
#[tokio::test]
async fn windows_junctions_keep_names_and_exclude_cycles_and_external_content() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("selected");
    let data = root.join("data");
    let outside = tmp.path().join("private");
    fs::create_dir_all(&data).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(data.join("hello.txt"), b"hello").unwrap();
    fs::write(outside.join("private.txt"), b"private").unwrap();
    let alias = tmp.path().join("renamed");
    junction(&alias, &root);
    junction(&root.join("copy"), &data);
    junction(&root.join("cycle"), &root);
    junction(&root.join("outside"), &outside);
    let stats = archive::PackProgress::default();
    let (offer, PayloadSource::Stream(mut reader)) =
        archive::prepare_tracked(vec![alias], 1, stats.clone()).unwrap()
    else {
        panic!()
    };
    assert_eq!(offer.name, "renamed.tar.zst");
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.unwrap();
    let package = tmp.path().join(offer.name);
    fs::write(&package, bytes).unwrap();
    let output = export(&package, &tmp.path().join("out")).unwrap();
    assert_eq!(fs::read(output.join("copy/hello.txt")).unwrap(), b"hello");
    assert_eq!(fs::read(output.join("data/hello.txt")).unwrap(), b"hello");
    assert!(!output.join("copy").is_symlink());
    assert!(!output.join("cycle").exists());
    assert!(!output.join("outside").exists());
    assert_eq!(stats.snapshot().skipped_links, 2);
}

#[cfg(windows)]
#[tokio::test]
async fn windows_file_link_is_exported_as_plain_data() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("original.txt");
    let alias = tmp.path().join("alias.txt");
    fs::write(&source, b"content").unwrap();
    if let Err(err) = std::os::windows::fs::symlink_file(&source, &alias) {
        if err.raw_os_error() == Some(1314) {
            eprintln!("File symlinks require Developer Mode or SeCreateSymbolicLinkPrivilege");
            return;
        }
        panic!("{err}");
    }
    let (_, PayloadSource::Stream(mut reader)) = prepare(vec![source, alias], 1).unwrap() else {
        panic!()
    };
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.unwrap();
    let package = tmp.path().join("links.tar.zst");
    fs::write(&package, bytes).unwrap();
    let output = export(&package, &tmp.path().join("out")).unwrap();
    for name in ["alias.txt", "original.txt"] {
        assert_eq!(fs::read(output.join(name)).unwrap(), b"content");
        assert!(!output.join(name).is_symlink());
    }
}
