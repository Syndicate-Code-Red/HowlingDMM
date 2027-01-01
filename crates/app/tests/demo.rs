use howling_assets::Atlas;
use howling_core::*;
use howling_environment::Environment;
use howling_formats::Source;
use howling_validation::{Issue, Rules, Validator, clean};
use std::path::Path;

fn demo() -> (Environment, Map) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo");
    let env = Environment::read(&root.join("Relay.dme")).unwrap();
    let map = Source::read(include_bytes!("../../../demo/Relay.dmm").to_vec())
        .unwrap()
        .map;
    (env, map)
}

#[test]
fn export_relay() {
    fn pixels(bytes: &[u8]) -> Vec<u8> {
        let mut reader = png::Decoder::new(bytes).read_info().unwrap();
        let mut buf = vec![0; reader.output_buffer_size()];
        let frame = reader.next_frame(&mut buf).unwrap();
        assert_eq!((frame.width, frame.height), (23 * 32, 15 * 32));
        buf
    }
    let (env, map) = demo();
    let atlas = Atlas::build(&env, &map);
    assert!(atlas.errors.is_empty());
    let mut bytes = Vec::new();
    howling_renderer::export_png(
        &mut bytes,
        &map,
        &atlas,
        Pos::new(1, 1, 1),
        Pos::new(23, 15, 1),
        &[],
    )
    .unwrap();
    assert!(pixels(&bytes) == pixels(include_bytes!("../../../demo/Relay.png")));
}
#[test]
fn project_rules_and_cleanup() {
    let (mut env, mut map) = demo();
    let mut a = Atom::new("/obj/relay/seat");
    let pos = Pos::new(3, 4, 2);
    a.set("name", Some("\"Pilot chair\""));
    for (key, value) in [("effect", "rand(1,5)"), ("label", "\"[world.time]\"")] {
        env.types
            .get_mut("/obj/relay/seat")
            .unwrap()
            .insert(key.into(), value.into());
        a.set(key, Some(value));
    }
    let stack: Stack = vec![a.clone(), a.clone(), Atom::new("/obj/missing")].into();
    let cleaned = clean(&stack, &env).unwrap();
    assert_eq!(stack[0].vars.len(), 3);
    assert_eq!(cleaned[0].vars.len(), 2);
    assert!(clean(&cleaned, &env).is_none());
    map.set(pos, stack).unwrap();
    let mut rules = Rules {
        types: true,
        cell: true,
        frames: true,
        duplicates: true,
    };
    let errors = std::collections::HashMap::from([(a, String::new())]);
    let check = |r: &Rules| {
        Validator::build(&map, &env, &errors, r)
            .check(&map)
            .into_iter()
            .map(|p| {
                assert_eq!(p.pos, pos);
                (p.index, p.issue)
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        check(&rules),
        [
            (0, Issue::MissingFrame),
            (1, Issue::MissingFrame),
            (1, Issue::Duplicate),
            (2, Issue::MissingType),
            (0, Issue::InvalidCell)
        ]
    );
    rules.frames = false;
    rules.duplicates = false;
    assert_eq!(
        check(&rules),
        [(2, Issue::MissingType), (0, Issue::InvalidCell)]
    );
}

#[test]
fn export_is_cancellable_and_never_replaces_existing_files() {
    let (env, map) = demo();
    let atlas = Atlas::build(&env, &map);
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Relay.png");
    let write = |cancel: bool| {
        howling_persistence::write_new(&path, |file| {
            howling_renderer::export_with(
                file,
                &map,
                &atlas,
                Pos::new(1, 1, 1),
                map.size(),
                &[],
                || !cancel,
            )
        })
    };
    assert_eq!(
        write(true).unwrap_err().kind(),
        std::io::ErrorKind::Interrupted
    );
    assert!(std::fs::read_dir(temp.path()).unwrap().next().is_none());
    write(false).unwrap();
    let saved = std::fs::read(&path).unwrap();
    let reader = png::Decoder::new(saved.as_slice()).read_info().unwrap();
    assert_eq!(reader.info().height, 2 * 15 * 32);
    assert_eq!(
        write(false).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert!(saved == std::fs::read(&path).unwrap());
}
#[test]
fn shared_environment_checks_transitive_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let entry = root.join("a.dme");
    let file = root.join("nested.dm");
    std::fs::write(&entry, "#include \"types.dm\"").unwrap();
    std::fs::write(root.join("types.dm"), "#include \"nested.dm\"").unwrap();
    std::fs::write(&file, "/obj/foo").unwrap();
    let env = Environment::read(&entry).unwrap();
    assert!(env.current(&entry, &|| true).unwrap());
    assert_eq!(
        env.current(&entry, &|| false).unwrap_err().kind(),
        std::io::ErrorKind::Interrupted
    );
    std::fs::write(file, "/obj/bar").unwrap();
    assert!(!env.current(&entry, &|| true).unwrap());
    assert!(env.types.contains_key("/obj/foo"));
}
#[test]
fn resources_require_a_project_and_stay_under_its_root() {
    let (env, _) = demo();
    assert!(Environment::default().resource("demo/relay.dmi").is_none());
    assert!(env.resource("./relay.dmi").is_some());
    assert!(env.resource("../Cargo.lock").is_none());
    assert!(
        env.resource(&env.root.join("relay.dmi").to_string_lossy())
            .is_none()
    );
    assert!(env.resource("relay.dmi:stream").is_none());
}
