use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
pub const SIDE: usize = if cfg!(feature = "chunk64") { 64 } else { 32 };
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub x: u32,
    pub y: u32,
    pub z: u32,
}
impl Pos {
    pub const fn new(x: u32, y: u32, z: u32) -> Self {
        Self { x, y, z }
    }
    pub fn contains(self, p: Self) -> bool {
        (1..=self.x).contains(&p.x) && (1..=self.y).contains(&p.y) && (1..=self.z).contains(&p.z)
    }
    pub fn positions(self) -> impl Iterator<Item = Self> {
        (1..=self.z).flat_map(move |z| {
            (1..=self.y)
                .rev()
                .flat_map(move |y| (1..=self.x).map(move |x| Self { x, y, z }))
        })
    }
}
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub struct Atom {
    pub path: Arc<str>,
    pub vars: Overrides,
}
impl Atom {
    pub fn set(&mut self, key: &str, value: Option<&str>) {
        let mut vars = self.vars.to_vec();
        if let Some(v) = value {
            if let Some((_, prev)) = vars.iter_mut().rev().find(|(k, _)| &**k == key) {
                *prev = v.into()
            } else {
                vars.push((key.into(), v.into()))
            }
        } else {
            vars.retain(|(k, _)| &**k != key)
        }
        self.vars = vars.into();
    }
    pub fn new(path: impl Into<Arc<str>>) -> Self {
        Self {
            path: path.into(),
            vars: Arc::default(),
        }
    }
    pub fn get(&self, key: &str) -> Option<&str> {
        self.vars
            .iter()
            .rev()
            .find(|(k, _)| &**k == key)
            .map(|(_, v)| v.as_ref())
    }
    pub fn kind(&self) -> &str {
        self.path.split('/').nth(1).unwrap_or("")
    }
}
pub type Stack = Arc<[Atom]>;
pub type Overrides = Arc<[(Arc<str>, Arc<str>)]>;
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct Id(u32);
#[derive(Default, Clone)]
struct Shard {
    stacks: Vec<Stack>,
    index: HashMap<Stack, Id>,
}
const SHARDS: usize = 128;
#[derive(Clone)]
struct Pool {
    shards: Vec<Arc<Shard>>,
    paths: Vec<Arc<HashSet<Arc<str>>>>,
    overrides: Vec<Arc<HashSet<Overrides>>>,
}
impl Default for Pool {
    fn default() -> Self {
        let empty = Arc::new(Shard::default());
        Self {
            shards: vec![empty; SHARDS],
            paths: vec![Arc::default(); SHARDS],
            overrides: vec![Arc::default(); SHARDS],
        }
    }
}
impl Pool {
    fn shard(value: &impl std::hash::Hash) -> usize {
        use std::hash::{DefaultHasher, Hasher};
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        h.finish() as usize % SHARDS
    }
    fn share<T: Clone + Eq + std::hash::Hash>(sets: &mut [Arc<HashSet<T>>], value: &mut T) {
        let set = &mut sets[Self::shard(value)];
        if let Some(item) = set.get(value) {
            *value = item.clone()
        } else {
            Arc::make_mut(set).insert(value.clone());
        }
    }
    fn intern(pool: &mut Arc<Self>, mut s: Stack) -> Id {
        let n = Self::shard(&s);
        if let Some(&v) = pool.shards[n].index.get(&s) {
            return v;
        }
        let pool = Arc::make_mut(pool);
        for atom in Arc::make_mut(&mut s) {
            Self::share(&mut pool.paths, &mut atom.path);
            Self::share(&mut pool.overrides, &mut atom.vars);
        }
        let shard = Arc::make_mut(&mut pool.shards[n]);
        let id = Id((shard.stacks.len() * SHARDS + n) as u32);
        shard.stacks.push(s.clone());
        shard.index.insert(s, id);
        id
    }
}
#[derive(Debug, thiserror::Error)]
pub enum Fault {
    #[error("invalid dimensions {0:?}")]
    Size(Pos),
    #[error("outside map {0:?}")]
    Bounds(Pos),
    #[error("locked {0:?}")]
    Locked(Pos),
    #[error("stale revision")]
    Stale,
}
#[derive(Clone)]
pub struct Map {
    size: Pos,
    chunks: Vec<Arc<[Id; SIDE * SIDE]>>,
    pool: Arc<Pool>,
}
impl Map {
    /// Compare only chunks that are not shared by the two snapshots.
    pub fn differences(&self, other: &Self) -> Vec<(Pos, Stack)> {
        let mut out = vec![];
        if self.size != other.size {
            return other
                .size
                .positions()
                .filter_map(|p| Some((p, other.get(p)?.clone())))
                .collect();
        }
        let width = (self.size.x as usize).div_ceil(SIDE);
        let height = (self.size.y as usize).div_ceil(SIDE);
        for (i, (a, b)) in self.chunks.iter().zip(&other.chunks).enumerate() {
            if Arc::ptr_eq(a, b) {
                continue;
            }
            for j in 0..SIDE * SIDE {
                let p = Pos::new(
                    ((i % width) * SIDE + j % SIDE + 1) as u32,
                    (((i / width) % height) * SIDE + j / SIDE + 1) as u32,
                    (i / width / height + 1) as u32,
                );
                if let Some(after) = other.get(p)
                    && self.get(p) != Some(after)
                {
                    out.push((p, after.clone()))
                }
            }
        }
        out
    }
    pub fn new(size: Pos, fill: Stack) -> Result<Self, Fault> {
        let n = [size.x, size.y, size.z].map(|v| (v as usize).div_ceil(SIDE));
        let count = n[0].saturating_mul(n[1]).saturating_mul(size.z as usize);
        if count == 0 || count > 65536 {
            return Err(Fault::Size(size));
        }
        let mut pool = Arc::new(Pool::default());
        let id = Pool::intern(&mut pool, fill);
        Ok(Self {
            size,
            chunks: {
                let fill_chunk = Arc::new([id; SIDE * SIDE]);
                vec![fill_chunk; count]
            },
            pool,
        })
    }
    pub fn size(&self) -> Pos {
        self.size
    }
    fn index(&self, p: Pos) -> Option<(usize, usize)> {
        if !self.size.contains(p) {
            return None;
        }
        let (x, y, z) = ((p.x - 1) as usize, (p.y - 1) as usize, (p.z - 1) as usize);
        let row = (self.size.x as usize).div_ceil(SIDE);
        Some((
            (z * (self.size.y as usize).div_ceil(SIDE) + y / SIDE) * row + x / SIDE,
            (y % SIDE) * SIDE + x % SIDE,
        ))
    }
    pub fn id(&self, p: Pos) -> Option<Id> {
        let (c, i) = self.index(p)?;
        Some(self.chunks[c][i])
    }
    pub fn get(&self, p: Pos) -> Option<&Stack> {
        let n = self.id(p)?.0 as usize;
        self.pool.shards[n % SHARDS].stacks.get(n / SHARDS)
    }
    pub fn stacks(&self) -> impl Iterator<Item = (Id, &Stack)> {
        self.pool.shards.iter().enumerate().flat_map(|(n, shard)| {
            shard
                .stacks
                .iter()
                .enumerate()
                .map(move |(i, s)| (Id((i * SHARDS + n) as u32), s))
        })
    }
    /// Count live instances, excluding chunk padding and unused dictionary entries.
    pub fn prefabs(&self, path: &str) -> Vec<(Atom, usize)> {
        let mut counts = self
            .pool
            .shards
            .iter()
            .map(|s| vec![0usize; s.stacks.len()])
            .collect::<Vec<_>>();
        let nx = (self.size.x as usize).div_ceil(SIDE);
        let ny = (self.size.y as usize).div_ceil(SIDE);
        for (i, chunk) in self.chunks.iter().enumerate() {
            let w = SIDE.min(self.size.x as usize - i % nx * SIDE);
            let h = SIDE.min(self.size.y as usize - i / nx % ny * SIDE);
            for row in chunk.as_chunks::<SIDE>().0.iter().take(h) {
                for &Id(id) in &row[..w] {
                    counts[id as usize % SHARDS][id as usize / SHARDS] += 1;
                }
            }
        }
        let mut totals = std::collections::BTreeMap::new();
        for (Id(id), stack) in self.stacks() {
            let n = counts[id as usize % SHARDS][id as usize / SHARDS];
            if n > 0 {
                for a in stack.iter().filter(|a| a.path.as_ref() == path) {
                    *totals.entry(a.vars.clone()).or_insert(0) += n;
                }
            }
        }
        totals
            .into_iter()
            .map(|(vars, n)| {
                (
                    Atom {
                        path: path.into(),
                        vars,
                    },
                    n,
                )
            })
            .collect()
    }
    pub fn set(&mut self, p: Pos, s: Stack) -> Result<(), Fault> {
        let (c, i) = self.index(p).ok_or(Fault::Bounds(p))?;
        let id = Pool::intern(&mut self.pool, s);
        Arc::make_mut(&mut self.chunks[c])[i] = id;
        Ok(())
    }
    pub fn equivalent(&self, other: &Self) -> bool {
        self.size == other.size && self.size.positions().all(|p| self.get(p) == other.get(p))
    }
}
#[derive(Clone, Debug)]
pub struct Change {
    pub pos: Pos,
    pub before: Stack,
    pub after: Stack,
}
pub type ChangeSet = Arc<[Change]>;

#[test]
fn share_atoms_across_distinct_stacks() {
    let make = || {
        let mut a = Atom::new("/obj/door");
        a.set("dir", Some("4"));
        a
    };
    let p = Pos::new(1, 1, 1);
    let q = Pos::new(2, 1, 1);
    let mut m = Map::new(q, vec![make()].into()).unwrap();
    let old = m.clone();
    m.set(q, vec![make(), make()].into()).unwrap();
    let a = &m.get(p).unwrap()[0];
    let b = &m.get(q).unwrap()[1];
    assert!(Arc::ptr_eq(&a.path, &b.path));
    assert!(Arc::ptr_eq(&a.vars, &b.vars));
    assert_eq!(old.get(q).unwrap().len(), 1);
}
#[test]
fn prefab_counts_ignore_padding_and_removed_variants() {
    let a = Atom::new("/obj/seat");
    let mut b = a.clone();
    b.set("dir", Some("8"));
    let p = Pos::new(33, 3, 2);
    let mut map = Map::new(p, vec![a.clone(), Atom::new("/obj/seat/sub")].into()).unwrap();
    map.set(p, vec![b.clone(), b.clone()].into()).unwrap();
    assert_eq!(map.prefabs("/obj/seat"), vec![(a.clone(), 197), (b, 2)]);
    map.set(p, vec![a.clone()].into()).unwrap();
    assert_eq!(map.prefabs("/obj/seat"), vec![(a, 198)]);
}
