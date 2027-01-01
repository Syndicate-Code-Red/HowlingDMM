use howling_assets::Atlas;
use howling_core::*;
use howling_editor::Document;
use howling_environment::Environment;
use howling_formats::Source;
use howling_persistence::save_copy;
use howling_search::Index;
use howling_tools::paint;
use std::path::Path;
#[test]
#[ignore = "local project copy required"]
fn howling_void() {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../local/project");
    let env = Environment::read(&base.join("tgstation.dme")).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    for name in [
        "templates/machine_party/waiting_room.dmm",
        "map_files/generic/CentCom_nova_z2.dmm",
        "map_files/NebulaStation/NebulaStation.dmm",
    ] {
        let bytes = std::fs::read(base.join("_maps").join(name)).unwrap();
        let source = Source::read(bytes.clone()).unwrap();
        assert_eq!(source.encode(&source.map).unwrap(), bytes);
        let mut doc = Document::new(source.map.clone());
        let idx = Index::build(&env, doc.map());
        let brush = Atom::new(
            idx.find("chair")
                .into_iter()
                .find(|p| p == "/obj/structure/chair")
                .unwrap(),
        );
        let mut atlas = Atlas::build(&env, doc.map());
        atlas.add(&env, brush.clone());
        assert!(!atlas.errors.contains_key(&brush));
        let size = doc.map().size();
        let p = Pos::new(size.x.div_ceil(2), size.y.div_ceil(2), 1);
        let after = paint(doc.map().get(p).unwrap(), &brush, &doc.locks);
        doc.commit(0, [(p, after.clone())].into()).unwrap();
        assert!(doc.dirty());
        doc.undo().unwrap();
        assert!(!doc.dirty());
        assert_eq!(source.encode(doc.map()).unwrap(), bytes);
        doc.redo().unwrap();
        assert_eq!(doc.map().get(p).unwrap(), &after);
        let path = tmp.path().join(Path::new(name).file_name().unwrap());
        let saved = save_copy(&path, &source, doc.map()).unwrap();
        doc.saved(doc.snapshot()).unwrap();
        assert!(!doc.dirty());
        let copy = std::fs::read(&path).unwrap();
        let reopened = Source::read(copy.clone()).unwrap();
        assert!(reopened.map.equivalent(doc.map()));
        assert_eq!(
            size.positions()
                .filter(|&q| source.map.get(q) != reopened.map.get(q))
                .collect::<Vec<_>>(),
            [p]
        );
        assert!(save_copy(&path, &source, &source.map).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), copy);
        doc.undo();
        assert!(doc.dirty());
        let again = save_copy(&path.with_extension("second.dmm"), &saved, doc.map()).unwrap();
        assert!(again.map.equivalent(&source.map));
        println!(
            "{name} changed {p:?}, added {} bytes",
            copy.len() - bytes.len()
        );
    }
}
