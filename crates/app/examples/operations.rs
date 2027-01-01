use howling_core::*;
use howling_editor::Document;
use howling_search::{Index, Objects};
use std::time::Instant;

fn measure(label: &str, n: usize, mut f: impl FnMut(usize)) {
    let mut samples = Vec::new();
    for i in 0..n {
        let at = Instant::now();
        f(i);
        samples.push(at.elapsed().as_micros());
    }
    samples.sort_unstable();
    let p = |v: usize| samples[(n * v).div_ceil(100) - 1];
    println!("{label} n={n} us p50={} p95={} p99={}", p(50), p(95), p(99));
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let project = std::path::PathBuf::from(args.next().unwrap());
    let start = Instant::now();
    let env = howling_environment::Environment::read(&project)?;
    println!(
        "files={} initial_parse_ms={}",
        env.files.len(),
        start.elapsed().as_millis()
    );
    if std::env::var_os("HOWLING_MEASURE_CACHE").is_some() {
        measure("parse_project", 5, |_| {
            let other = howling_environment::Environment::read(&project).unwrap();
            assert_eq!(other.types.len(), env.types.len());
        });
        measure("validate_shared_project", 5, |_| {
            assert!(env.current(&project, &|| true).unwrap());
        });
    }
    let source = howling_formats::Source::read(std::fs::read(args.next().unwrap())?)?;
    let map = &source.map;
    let paths = Index::build(&env, map);
    let mut doc = Document::new(map.clone());
    let objects = Objects::build(map, &env);
    let p = Pos::new(1, 1, 1);
    let query = "/obj/structure/chair";
    let hits = objects.query(query, true, p, map.size());
    assert!(!hits.is_empty());
    println!("exact_hits={}", hits.len());
    measure("types", 100, |_| {
        std::hint::black_box(paths.find("chair"));
    });
    measure("full_index", 10, |_| {
        std::hint::black_box(Objects::build(map, &env));
    });
    measure("objects", 100, |_| {
        assert_eq!(objects.query(query, true, p, map.size()), hits);
    });
    measure("commit_undo_redo", 100, |i| {
        let pos = hits[i % hits.len()].pos;
        let mut atom = Atom::new(query);
        atom.set("name", Some(&format!("\"Test {i}\"")));
        let stack = howling_tools::paint(doc.map().get(pos).unwrap(), &atom, &doc.locks);
        doc.commit(doc.revision(), [(pos, stack)].into()).unwrap();
        doc.undo().unwrap();
        doc.redo().unwrap();
    });
    let dir = tempfile::tempdir()?;
    measure("verified_copy", 10, |i| {
        howling_persistence::save_copy(&dir.path().join(format!("{i}.dmm")), &source, doc.map())
            .unwrap();
    });
    Ok(())
}
