use crate::Selection;
use howling_core::*;
use std::collections::BTreeMap;

/// With no selection the index identifies a single occurrence, including duplicates.
pub fn variable(
    map: &Map,
    target: (Pos, usize),
    region: Option<Selection>,
    key: &str,
    value: Option<&str>,
    mut progress: impl FnMut(usize) -> bool,
) -> Option<BTreeMap<Pos, Stack>> {
    let (p, idx) = target;
    let atom = map.get(p)?.get(idx)?;
    let mut writes = BTreeMap::new();
    for (n, q) in region
        .unwrap_or_else(|| Selection::new(p, p))
        .positions()
        .enumerate()
    {
        if n.is_multiple_of(512) && !progress(n) {
            return None;
        }
        let Some(stack) = map.get(q) else { continue };
        if !stack.iter().any(|a| a.path == atom.path) {
            continue;
        }
        let mut items = stack.to_vec();
        for (i, a) in items.iter_mut().enumerate() {
            if (region.is_some() || i == idx) && a.path == atom.path {
                a.set(key, value)
            }
        }
        if items.as_slice() != stack.as_ref() {
            writes.insert(q, items.into());
        }
    }
    Some(writes)
}
#[test]
fn duplicates_scope_and_cancellation() {
    let p = Pos::new(1, 1, 1);
    let s = Pos::new(32, 32, 1);
    let a = Atom::new("/obj/a");
    let map = Map::new(s, vec![a.clone(), a.clone()].into()).unwrap();
    let single = variable(&map, (p, 1), None, "dir", Some("4"), |_| true).unwrap();
    assert_eq!(single[&p][0], a);
    assert_eq!(single[&p][1].get("dir"), Some("4"));
    let area = Some(Selection::new(p, s));
    assert!(variable(&map, (p, 1), area, "dir", Some("4"), |n| n < 512).is_none());
    let writes = variable(&map, (p, 1), area, "dir", Some("4"), |_| true).unwrap();
    assert_eq!(writes.len(), 1024);
    assert_eq!(writes[&s][0].get("dir"), Some("4"));
    let mut doc = howling_editor::Document::new(map);
    doc.locks.0.push("/obj".into());
    assert!(doc.draft().prepare(writes).is_err());
    assert!(!doc.dirty());
}
