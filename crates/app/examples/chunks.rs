use howling_core::*;
use howling_editor::Document;
use howling_formats::Source;
use std::{hint::black_box, sync::Arc, time::Instant};
fn main() {
    let bytes = std::fs::read(std::env::args_os().nth(1).unwrap()).unwrap();
    let start = Instant::now();
    let src = Source::read(bytes).unwrap();
    let load = start.elapsed();
    let mut doc = Document::new(src.map.clone());
    let size = doc.map().size();
    let mut times = vec![];
    let mut elapsed = vec![];
    for n in 1..=600u32 {
        let p = Pos::new(1 + n * 73 % size.x, 1 + n * 59 % size.y, 1 + n % size.z);
        let mut atoms = doc.map().get(p).unwrap().to_vec();
        let mut a = Atom::new("/obj/structure/chair");
        a.set("name", Some(&format!("\"{n}\"")));
        atoms.insert(0, a);
        let start = Instant::now();
        let old = doc.snapshot();
        doc.commit(old.revision, [(p, Arc::from(atoms))].into())
            .unwrap();
        times.push(start.elapsed().as_nanos());
        let diff = old.map.differences(doc.map());
        assert_eq!(black_box(diff.len()), 1);
        elapsed.push(start.elapsed().as_nanos());
    }
    times.sort_unstable();
    elapsed.sort_unstable();
    println!(
        "side={SIDE} load_ms={} snapshot+edit_ns p50={} p95={} p99={} with_delta_ns p50={} p95={} p99={}",
        load.as_millis(),
        times[299],
        times[569],
        times[593],
        elapsed[299],
        elapsed[569],
        elapsed[593]
    );
}
