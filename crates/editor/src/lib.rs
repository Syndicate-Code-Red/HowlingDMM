use howling_core::*;
use std::collections::{BTreeMap, VecDeque};
#[derive(Clone)]
pub struct Snapshot {
    owner: std::sync::Arc<()>,
    pub map: Map,
    pub revision: u64,
    state: u64,
}
#[derive(Default, Clone, PartialEq, Eq)]
pub struct Locks(pub Vec<String>);
impl Locks {
    pub fn protects(&self, a: &Atom) -> bool {
        self.0.iter().any(|k| {
            a.path
                .strip_prefix(k)
                .is_some_and(|s| s.is_empty() || s.starts_with('/'))
        })
    }
}
struct Record {
    structure: Option<(Map, Map)>,
    changes: ChangeSet,
    from: u64,
    to: u64,
    cost: usize,
}
pub struct Draft {
    owner: std::sync::Arc<()>,
    snapshot: Snapshot,
    pub locks: Locks,
}
pub struct Prepared {
    owner: std::sync::Arc<()>,
    revision: u64,
    locks: Locks,
    map: Map,
    changes: ChangeSet,
    cost: usize,
}
impl Prepared {
    pub fn map(&self) -> &Map {
        &self.map
    }
}
impl Draft {
    pub fn map(&self) -> &Map {
        &self.snapshot.map
    }
    pub fn prepare(self, writes: BTreeMap<Pos, Stack>) -> Result<Prepared, Fault> {
        let mut staging = Document::new(self.snapshot.map);
        staging.locks = self.locks;
        let changes = staging.plan(writes)?;
        staging.apply(&changes, 1, true);
        let cost = change_cost(&changes);
        Ok(Prepared {
            owner: self.owner,
            revision: self.snapshot.revision,
            locks: staging.locks,
            map: staging.current.map,
            changes,
            cost,
        })
    }
}
fn change_cost(changes: &ChangeSet) -> usize {
    changes
        .iter()
        .map(|c| {
            std::mem::size_of::<Change>()
                + (c.before.len() + c.after.len()) * std::mem::size_of::<Atom>()
        })
        .sum()
}
pub struct Document {
    owner: std::sync::Arc<()>,
    current: Snapshot,
    saved: Snapshot,
    past: VecDeque<Record>,
    future: Vec<Record>,
    pub locks: Locks,
    pub limit: usize,
    cost: usize,
}
impl Document {
    pub fn new(map: Map) -> Self {
        let saved = Snapshot {
            owner: std::sync::Arc::new(()),
            map,
            revision: 0,
            state: 0,
        };
        Self {
            owner: saved.owner.clone(),
            current: saved.clone(),
            saved,
            past: VecDeque::new(),
            future: vec![],
            locks: Locks::default(),
            limit: 128 << 20,
            cost: 0,
        }
    }
    pub fn map(&self) -> &Map {
        &self.current.map
    }
    pub fn snapshot(&self) -> Snapshot {
        self.current.clone()
    }
    pub fn revision(&self) -> u64 {
        self.current.revision
    }
    pub fn baseline(&self) -> &Map {
        &self.saved.map
    }
    pub fn dirty(&self) -> bool {
        self.saved.state != self.current.state
    }
    pub fn saved(&mut self, snapshot: Snapshot) -> Result<(), Fault> {
        if !std::sync::Arc::ptr_eq(&self.owner, &snapshot.owner) {
            return Err(Fault::Stale);
        }
        self.saved = snapshot;
        Ok(())
    }
    pub fn restructure(&mut self, revision: u64, map: Map) -> Result<(), Fault> {
        if revision != self.revision() {
            return Err(Fault::Stale);
        }
        if !self.locks.0.is_empty() {
            for p in self.map().size().positions().chain(map.size().positions()) {
                let protected = |a: &&Atom| self.locks.protects(a);
                if !self
                    .map()
                    .get(p)
                    .into_iter()
                    .flat_map(|s| s.iter())
                    .filter(protected)
                    .eq(map
                        .get(p)
                        .into_iter()
                        .flat_map(|s| s.iter())
                        .filter(protected))
                {
                    return Err(Fault::Locked(p));
                }
            }
        }
        let cost = [self.map().size(), map.size()]
            .iter()
            .map(|p| p.x as usize * p.y as usize * p.z as usize * 4)
            .sum();
        let from = self.current.state;
        let to = revision + 1;
        let before = std::mem::replace(&mut self.current.map, map.clone());
        self.current.state = to;
        self.current.revision = to;
        self.future.clear();
        self.past.push_back(Record {
            structure: Some((before, map)),
            changes: ChangeSet::default(),
            from,
            to,
            cost,
        });
        self.cost += cost;
        self.evict();
        Ok(())
    }
    pub fn plan(&self, writes: BTreeMap<Pos, Stack>) -> Result<ChangeSet, Fault> {
        let mut changes = vec![];
        for (pos, after) in writes {
            let before = self.map().get(pos).ok_or(Fault::Bounds(pos))?;
            if &after == before {
                continue;
            }
            if !before
                .iter()
                .filter(|a| self.locks.protects(a))
                .eq(after.iter().filter(|a| self.locks.protects(a)))
            {
                return Err(Fault::Locked(pos));
            }
            changes.push(Change {
                pos,
                before: before.clone(),
                after,
            })
        }
        Ok(changes.into())
    }
    pub fn draft(&self) -> Draft {
        Draft {
            owner: self.owner.clone(),
            snapshot: self.snapshot(),
            locks: self.locks.clone(),
        }
    }
    pub fn accept(&mut self, prepared: Prepared) -> Result<ChangeSet, Fault> {
        if !std::sync::Arc::ptr_eq(&self.owner, &prepared.owner)
            || self.revision() != prepared.revision
            || self.locks != prepared.locks
        {
            return Err(Fault::Stale);
        }
        if prepared.changes.is_empty() {
            return Ok(prepared.changes);
        }
        let from = self.current.state;
        let to = self.current.revision + 1;
        self.current = Snapshot {
            owner: self.owner.clone(),
            map: prepared.map,
            state: to,
            revision: to,
        };
        Ok(self.remember(prepared.changes, from, to, prepared.cost))
    }
    pub fn commit(
        &mut self,
        revision: u64,
        writes: BTreeMap<Pos, Stack>,
    ) -> Result<ChangeSet, Fault> {
        if revision != self.revision() {
            return Err(Fault::Stale);
        }
        let changes = self.plan(writes)?;
        if changes.is_empty() {
            return Ok(changes);
        }
        let from = self.current.state;
        let to = revision + 1;
        self.apply(&changes, to, true);
        let cost = change_cost(&changes);
        Ok(self.remember(changes, from, to, cost))
    }
    fn remember(&mut self, changes: ChangeSet, from: u64, to: u64, cost: usize) -> ChangeSet {
        self.future.clear();
        self.past.push_back(Record {
            structure: None,
            changes: changes.clone(),
            from,
            to,
            cost,
        });
        self.cost += cost;
        self.evict();
        changes
    }
    fn evict(&mut self) {
        while self.cost > self.limit {
            if let Some(r) = self.past.pop_front() {
                self.cost -= r.cost
            } else {
                break;
            }
        }
    }
    fn apply(&mut self, changes: &ChangeSet, state: u64, forward: bool) {
        for c in changes.iter() {
            let stack = if forward { &c.after } else { &c.before };
            self.current
                .map
                .set(c.pos, stack.clone())
                .expect("validated position");
        }
        self.current.state = state;
        self.current.revision += 1
    }
    pub fn check_history(&self, redo: bool) -> Result<(), Fault> {
        if self.locks.0.is_empty() {
            return Ok(());
        }
        let Some(r) = (if redo {
            self.future.last()
        } else {
            self.past.back()
        }) else {
            return Ok(());
        };
        let same = |a: &Stack, b: &Stack| {
            a.iter()
                .filter(|v| self.locks.protects(v))
                .eq(b.iter().filter(|v| self.locks.protects(v)))
        };
        if let Some((a, b)) = &r.structure {
            let empty = Stack::default();
            for p in a
                .size()
                .positions()
                .chain(b.size().positions().filter(|p| !a.size().contains(*p)))
            {
                if !same(a.get(p).unwrap_or(&empty), b.get(p).unwrap_or(&empty)) {
                    return Err(Fault::Locked(p));
                }
            }
        }
        for c in r.changes.iter() {
            if !same(&c.before, &c.after) {
                return Err(Fault::Locked(c.pos));
            }
        }
        Ok(())
    }
    pub fn undo(&mut self) -> Option<ChangeSet> {
        self.check_history(false).ok()?;
        let r = self.past.pop_back()?;
        if let Some((before, _)) = &r.structure {
            self.current.map = before.clone()
        }
        self.apply(&r.changes, r.from, false);
        self.cost -= r.cost;
        let changes = r
            .changes
            .iter()
            .map(|c| Change {
                pos: c.pos,
                before: c.after.clone(),
                after: c.before.clone(),
            })
            .collect::<Vec<_>>()
            .into();
        self.future.push(r);
        Some(changes)
    }
    pub fn redo(&mut self) -> Option<ChangeSet> {
        self.check_history(true).ok()?;
        let r = self.future.pop()?;
        if let Some((_, after)) = &r.structure {
            self.current.map = after.clone()
        }
        self.apply(&r.changes, r.to, true);
        let changes = r.changes.clone();
        self.cost += r.cost;
        self.past.push_back(r);
        Some(changes)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prepared_edits_and_late_locks() {
        let p = Pos::new(1, 1, 1);
        let mut d = Document::new(Map::new(p, Stack::default()).unwrap());
        let build = |d: &Document| {
            d.draft()
                .prepare([(p, Stack::from([Atom::new("/obj/door")]))].into())
                .unwrap()
        };
        let other = Document::new(d.map().clone());
        assert!(d.accept(build(&other)).is_err());
        let stale = build(&d);
        d.locks.0.push("/obj".into());
        assert!(d.accept(stale).is_err());
        d.locks.0.clear();
        let stale = build(&d);
        d.accept(build(&d)).unwrap();
        assert!(d.accept(stale).is_err());
        d.locks.0.push("/obj".into());
        assert!(d.undo().is_none());
        d.locks.0.clear();
        d.undo().unwrap();
        assert!(!d.dirty());
        d.locks.0.push("/obj".into());
        assert!(d.redo().is_none());
    }
    #[test]
    fn property_history_branches_and_eviction() {
        for seed in 1..=24u32 {
            let mut rng = seed;
            let size = Pos::new(7, 3, 2);
            let mut doc = Document::new(Map::new(size, Stack::default()).unwrap());
            let mut states = vec![doc.map().clone()];
            let mut cursor = 0;
            let mut saved = 0;
            for step in 1..=160 {
                rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                match (rng >> 16) % 8 {
                    0 | 1 if cursor > 0 => {
                        doc.undo().unwrap();
                        cursor -= 1
                    }
                    2 if cursor + 1 < states.len() => {
                        doc.redo().unwrap();
                        cursor += 1
                    }
                    3 => {
                        doc.saved(doc.snapshot()).unwrap();
                        saved = doc.revision();
                        states[cursor] = doc.map().clone()
                    }
                    _ => {
                        let p = Pos::new(1 + rng % 7, 1 + (rng >> 4) % 3, 1 + (rng >> 10) % 2);
                        let next = Stack::from([Atom::new(format!("/obj/n{step}"))]);
                        let mut reference = states[cursor].clone();
                        reference.set(p, next.clone()).unwrap();
                        doc.commit(doc.revision(), [(p, next)].into()).unwrap();
                        states.truncate(cursor + 1);
                        states.push(reference);
                        cursor += 1;
                    }
                }
                assert!(doc.map().equivalent(&states[cursor]));
                assert_eq!(
                    doc.dirty(),
                    !doc.map().equivalent(doc.baseline()),
                    "seed={seed} saved={saved}"
                );
            }
            doc.limit = 0;
            doc.commit(
                doc.revision(),
                [(size, Stack::from([Atom::new("/obj/end")]))].into(),
            )
            .unwrap();
            assert!(doc.undo().is_none());
        }
    }
    #[test]
    fn history() {
        let p = Pos::new(1, 1, 1);
        let mut d = Document::new(Map::new(p, Stack::default()).unwrap());
        let change = || BTreeMap::from([(p, Stack::from([Atom::new("/obj/chair")]))]);
        d.locks.0.push("/obj".into());
        assert!(d.commit(0, change()).is_err());
        assert!(!d.dirty());
        d.locks.0.clear();
        d.commit(0, change()).unwrap();
        let a = d.snapshot();
        d.undo();
        let other = Document::new(a.map.clone());
        assert!(matches!(d.saved(other.snapshot()), Err(Fault::Stale)));
        d.saved(a).unwrap();
        assert!(d.dirty());
        d.redo();
        assert!(!d.dirty());
        d.undo();
        d.commit(4, change()).unwrap();
        assert!(d.redo().is_none());
        assert_eq!(d.revision(), 5);
    }
}
