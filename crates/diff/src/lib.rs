use howling_core::*;
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Added,
    Removed,
    Modified,
}
pub fn kind(old: &Stack, new: &Stack) -> Kind {
    match old.len().cmp(&new.len()) {
        std::cmp::Ordering::Less => Kind::Added,
        std::cmp::Ordering::Greater => Kind::Removed,
        _ => Kind::Modified,
    }
}
pub fn compare(old: &Map, new: &Map) -> Vec<Change> {
    let mut changes: Vec<_> = old
        .differences(new)
        .into_iter()
        .filter_map(|(pos, after)| {
            let before = old.get(pos).cloned().unwrap_or_default();
            (before != after).then_some(Change { pos, before, after })
        })
        .collect();
    if new.size() != old.size() {
        for pos in old.size().positions().filter(|p| !new.size().contains(*p)) {
            changes.push(Change {
                pos,
                before: old.get(pos).unwrap().clone(),
                after: Stack::default(),
            })
        }
    }
    changes
}
#[derive(Clone, Debug)]
pub struct Conflict {
    pub pos: Pos,
    pub base: Stack,
    pub ours: Stack,
    pub theirs: Stack,
}
pub struct Merge {
    pub automatic: BTreeMap<Pos, Stack>,
    pub conflicts: Vec<Conflict>,
}
fn choose<'a, T: PartialEq>(base: &T, ours: &'a T, theirs: &'a T) -> Option<&'a T> {
    if ours == base {
        Some(theirs)
    } else if theirs == base || ours == theirs {
        Some(ours)
    } else {
        None
    }
}
// Represent one contiguous edit by its half-open interval in the base.
// Combining disjoint intervals preserves the original relative order, including
// repeated instances. Competing insertions into the same gap need a decision.
fn splice<'a>(base: &Stack, side: &'a Stack) -> (usize, usize, &'a [Atom]) {
    let start = base
        .iter()
        .zip(side.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let tail = base[start..]
        .iter()
        .rev()
        .zip(side[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    (start, base.len() - tail, &side[start..side.len() - tail])
}
fn combine(base: &Stack, ours: &Stack, theirs: &Stack) -> Option<Stack> {
    let mut parts = [splice(base, ours), splice(base, theirs)];
    parts.sort_by_key(|(start, end, _)| (*start, *end));
    let [(a, b, x), (c, d, y)] = parts;
    if b > c || (a == b && b == c && c == d) {
        return None;
    }
    let merged = [&base[..a], x, &base[b..c], y, &base[d..]].concat();
    for kind in ["turf", "area"] {
        let count = |s: &[Atom]| s.iter().filter(|v| v.kind() == kind).count();
        if count(&merged) > count(base).max(1) {
            return None;
        }
    }
    Some(merged.into())
}
fn stack(base: &Stack, ours: &Stack, theirs: &Stack) -> Option<Stack> {
    if let Some(v) = choose(base, ours, theirs) {
        return Some(v.clone());
    }
    if base.len() != ours.len() || base.len() != theirs.len() {
        return combine(base, ours, theirs);
    }
    let mut items = Vec::new();
    for ((b, o), t) in base.iter().zip(ours.iter()).zip(theirs.iter()) {
        if let Some(a) = choose(b, o, t) {
            items.push(a.clone());
            continue;
        }
        if b.path != o.path || b.path != t.path {
            return None;
        }
        for atom in [b, o, t] {
            let mut keys = std::collections::HashSet::new();
            if !atom.vars.iter().all(|(k, _)| keys.insert(k)) {
                return None;
            }
        }
        let mut merged = o.clone();
        for (key, _) in b.vars.iter().chain(o.vars.iter()).chain(t.vars.iter()) {
            let left = o.get(key);
            let right = t.get(key);
            let value = choose(&b.get(key), &left, &right)?;
            if left != *value {
                merged.set(key, *value)
            }
        }
        items.push(merged)
    }
    Some(items.into())
}
pub fn merge(base: &Map, ours: &Map, theirs: &Map) -> Result<Merge, Fault> {
    if base.size() != ours.size() || base.size() != theirs.size() {
        return Err(Fault::Size(base.size()));
    }
    let mut automatic = BTreeMap::new();
    let mut conflicts = vec![];
    for pos in base.size().positions() {
        let b = base.get(pos).unwrap();
        let o = ours.get(pos).unwrap();
        let t = theirs.get(pos).unwrap();
        if let Some(s) = stack(b, o, t) {
            if &s != o {
                automatic.insert(pos, s);
            }
        } else {
            conflicts.push(Conflict {
                pos,
                base: b.clone(),
                ours: o.clone(),
                theirs: t.clone(),
            })
        }
    }
    Ok(Merge {
        automatic,
        conflicts,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_insert_and_modification() {
        let a = Atom::new("/obj/box");
        let b = Atom::new("/turf/deck");
        let c = Atom::new("/area");
        let x = Atom::new("/obj/seat");
        let y = Atom::new("/turf/wall");
        let base = Stack::from([a.clone(), b.clone(), c.clone()]);
        let ours = Stack::from([a.clone(), x.clone(), b.clone(), c.clone()]);
        let theirs = Stack::from([a.clone(), y.clone(), c.clone()]);
        let expected = Stack::from([a.clone(), x, y, c.clone()]);
        assert_eq!(stack(&base, &ours, &theirs).unwrap(), expected);
        assert_eq!(stack(&base, &theirs, &ours).unwrap(), expected);
        let conflict = Stack::from([a, Atom::new("/obj/other"), b, c]);
        assert!(stack(&base, &ours, &conflict).is_none());
    }
    #[test]
    fn independent_and_conflicting() {
        let p = Pos::new(1, 1, 1);
        let q = Pos::new(2, 1, 1);
        let a = Atom::new("/obj");
        let base = Map::new(q, Stack::from([a.clone(), a.clone()])).unwrap();
        let mut ours = base.clone();
        let mut theirs = base.clone();
        let mut x = a.clone();
        x.set("dir", Some("1"));
        let mut y = a.clone();
        y.set("name", Some("\"a\""));
        for pos in [p, q] {
            ours.set(pos, Stack::from([a.clone(), x.clone()])).unwrap();
        }
        theirs.set(p, Stack::from([a.clone(), y.clone()])).unwrap();
        y.set("dir", Some("2"));
        theirs.set(q, Stack::from([a.clone(), y])).unwrap();
        let m = merge(&base, &ours, &theirs).unwrap();
        assert_eq!(m.conflicts.len(), 1);
        assert_eq!(m.conflicts[0].pos, q);
        assert_eq!(m.automatic[&p][1].get("dir"), Some("1"));
        assert_eq!(m.automatic[&p][1].get("name"), Some("\"a\""));
        assert_eq!(m.automatic[&p][0], a);
    }
}
