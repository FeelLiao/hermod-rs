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
        |_| Ok(()),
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
