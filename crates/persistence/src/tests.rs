use super::*;
#[test]
fn interrupted_log() {
    let (dir, _, src, map) = setup();
    let mut log = journal::Journal::new(dir.path().into());
    log.write(&src, &map, 1).unwrap();
    let mut next = map.clone();
    next.set(
        Pos::new(2, 1, 1),
        map.get(Pos::new(1, 1, 1)).unwrap().clone(),
    )
    .unwrap();
    log.write(&src, &next, 2).unwrap();
    let found = journal::discover(dir.path(), &src).unwrap().pop().unwrap();
    assert!(found.map.equivalent(&next));
    assert_eq!(found.revision, 2);
    log.write(&src, &map, 3).unwrap();
    drop(log);
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&found.file)
        .unwrap();
    file.set_len(file.metadata().unwrap().len() - 3).unwrap();
    let other = Source::read(INPUT.replace("turf", "turf/changed").into_bytes()).unwrap();
    let recovered = journal::read(&found.file, &other).unwrap();
    assert!(recovered.torn && recovered.conflict && recovered.map.equivalent(&next));
    assert_eq!(recovered.revision, 2);
}
use howling_core::*;
use std::sync::Arc;
const INPUT: &str = "\"a\" = (/turf,/area)\n(1,1,1) = {\"\naa\n\"}\n";
fn setup() -> (tempfile::TempDir, std::path::PathBuf, Source, Map) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Пробная карта.dmm");
    fs::write(&path, INPUT).unwrap();
    let src = Source::read(INPUT.as_bytes().to_vec()).unwrap();
    let mut map = src.map.clone();
    map.set(
        Pos::new(1, 1, 1),
        Arc::from([
            Atom::new("/obj/test"),
            Atom::new("/turf"),
            Atom::new("/area"),
        ]),
    )
    .unwrap();
    (dir, path, src, map)
}
#[test]
fn replace_twice() {
    let (_dir, path, src, map) = setup();
    let saved = replace(&path, &src, &map).unwrap();
    assert!(saved.map.equivalent(&map));
    assert!(matches!(replace(&path, &src, &map), Err(Error::External)));
    assert!(
        replace(&path, &saved, &src.map)
            .unwrap()
            .map
            .equivalent(&src.map)
    );
}
#[test]
fn race() {
    let (_dir, path, src, map) = setup();
    let other = INPUT.replace("/turf", "/turf/external");
    let Err(Error::Race(backup)) = replace_checked(&path, &src, &map, || fs::write(&path, &other))
    else {
        panic!("race not reported")
    };
    assert_eq!(fs::read_to_string(backup).unwrap(), other);
}
#[test]
fn failure() {
    let (dir, path, src, map) = setup();
    for kind in [io::ErrorKind::StorageFull, io::ErrorKind::PermissionDenied] {
        let result = prepare(&path, &src, &map, |f, b| {
            f.write_all(&b[..8])?;
            Err(kind.into())
        });
        assert!(matches!(result,Err(Error::Io(e)) if e.kind()==kind));
        assert_eq!(fs::read_to_string(&path).unwrap(), INPUT);
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }
}
#[cfg(windows)]
#[test]
fn locked() {
    use std::os::windows::fs::OpenOptionsExt;
    let (_dir, path, src, map) = setup();
    let handle = fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&path)
        .unwrap();
    assert!(replace(&path, &src, &map).is_err());
    drop(handle);
    assert_eq!(fs::read_to_string(&path).unwrap(), INPUT);
}
#[test]
fn journal_rotation_and_source_version() {
    let (dir, _, src, mut map) = setup();
    let mut log = journal::Journal::new(dir.path().into());
    let p = Pos::new(1, 1, 1);
    for rev in 1..=162 {
        let mut stack = map.get(p).unwrap().to_vec();
        stack[0].set("number", Some(&rev.to_string()));
        map.set(p, stack.into()).unwrap();
        log.write(&src, &map, rev).unwrap();
    }
    let found = journal::discover(dir.path(), &src).unwrap();
    assert_eq!(found.len(), 5);
    assert_eq!(found[0].revision, 162);
    assert!(found[0].map.equivalent(&map));
    assert!(!found[0].conflict);
    assert_eq!(
        dir.path()
            .read_dir()
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().is_some_and(|s| s == "hdj"))
            .count(),
        5
    );
    log.clean().unwrap();
    assert!(journal::discover(dir.path(), &src).unwrap().is_empty());
}
#[test]
fn legacy_checkpoint_is_discoverable() {
    let (dir, path, src, map) = setup();
    let dir = dir.path().join(format!(
        "{:08x}",
        crc32fast::hash(path.canonicalize().unwrap().as_os_str().as_encoded_bytes())
    ));
    let mut log = journal::Journal::new(dir.clone());
    log.write(&src, &map, 1).unwrap();
    drop(log);
    let p = dir.read_dir().unwrap().next().unwrap().unwrap().path();
    let bytes = fs::read(&p).unwrap();
    let mut old = b"HDMMLOG1".to_vec();
    old.extend(crc32fast::hash(src.raw.as_bytes()).to_le_bytes());
    old.extend(&bytes[40..]);
    fs::write(&p, old).unwrap();
    let list = journal::discover_for(dir.parent().unwrap(), &path, &src).unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].conflict);
    assert!(list[0].map.equivalent(&map));
}
#[test]
fn saved_recovery_keeps_archive_and_does_not_hide_future_edits() {
    let (dir, _, src, map) = setup();
    let mut log = journal::Journal::new(dir.path().into());
    log.write(&src, &map, 1).unwrap();
    let restored = journal::discover(dir.path(), &src).unwrap().pop().unwrap();
    restored.receipt.acknowledge().unwrap();
    restored.receipt.acknowledge().unwrap();
    assert!(journal::discover(dir.path(), &src).unwrap().is_empty());
    assert!(
        journal::read(&restored.file, &src)
            .unwrap()
            .map
            .equivalent(&map)
    );
    log.write(&src, &map, 2).unwrap();
    assert_eq!(journal::discover(dir.path(), &src).unwrap()[0].revision, 2);
}
#[test]
fn emergency_copy_uses_a_fresh_directory() {
    let (dir, path, _, map) = setup();
    let a = emergency_copy(dir.path(), &map).unwrap();
    let b = emergency_copy(dir.path(), &map).unwrap();
    assert_ne!(a, b);
    for f in [a, b] {
        assert!(
            Source::read(fs::read(f).unwrap())
                .unwrap()
                .map
                .equivalent(&map)
        );
    }
    assert_eq!(fs::read_to_string(path).unwrap(), INPUT);
}
