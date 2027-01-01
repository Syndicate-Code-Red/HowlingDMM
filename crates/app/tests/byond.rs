//! Interoperability test with the owner's local BYOND compiler. Only uses Relay.
use howling_core::*;
use howling_formats::{Format, Source};
use std::{fs, path::Path, process::Command};

#[test]
#[ignore = "requires an installed BYOND DM compiler"]
fn dm_loads_edited_relay_in_both_formats() {
    let compiler = std::env::var_os("BYOND_DM").unwrap_or_else(|| "dm".into());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let source = Source::read(fs::read(root.join("Relay.dmm")).unwrap()).unwrap();
    let mut map = source.map.clone();
    let mut chair = Atom::new("/obj/relay/seat");
    chair.set("dir", Some("8"));
    chair.set("name", Some(r#""Relay 09, seat; west""#));
    let p = Pos::new(4, 8, 2);
    let mut cell = map.get(p).unwrap().to_vec();
    cell.insert(0, chair);
    map.set(p, cell.into()).unwrap();
    for format in [Format::Dmm, Format::Tgm] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        for file in ["Relay.dme", "relay.dm", "relay.dmi"] {
            fs::copy(root.join(file), dir.join(file)).unwrap();
        }
        let output = dir.join("Relay.dmm");
        if format == source.format() {
            howling_persistence::save_copy(&output, &source, &map).unwrap();
        } else {
            howling_persistence::create(&output, &map, format).unwrap();
        }
        let result = Command::new(&compiler)
            .arg("Relay.dme")
            .current_dir(dir)
            .env("USERPROFILE", dir)
            .env("APPDATA", dir)
            .env("LOCALAPPDATA", dir)
            .output()
            .unwrap();
        eprintln!(
            "{format:?}: {}{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.status.success() && dir.join("Relay.dmb").is_file());
        let saved = Source::read(fs::read(output).unwrap()).unwrap();
        assert_eq!(saved.format(), format);
        assert!(saved.map.equivalent(&map));
    }
}
