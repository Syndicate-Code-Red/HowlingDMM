use howling_core::*;
use howling_environment::Environment;
use std::collections::{BTreeMap, HashMap};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub pos: Pos,
    pub index: usize,
}
pub struct Objects {
    source: Map,
    positions: HashMap<Id, Vec<Pos>>,
    fields: HashMap<Id, Vec<std::sync::Arc<str>>>,
}
impl Objects {
    pub fn build(map: &Map, env: &Environment) -> Self {
        let mut positions = HashMap::<Id, Vec<Pos>>::new();
        for p in map.size().positions() {
            if let Some(id) = map.id(p) {
                positions.entry(id).or_default().push(p)
            }
        }
        let mut cache = HashMap::<&Atom, std::sync::Arc<str>>::new();
        let fields = map
            .stacks()
            .map(|(id, stack)| {
                let values = stack
                    .iter()
                    .map(|a| {
                        cache
                            .entry(a)
                            .or_insert_with(|| {
                                let mut text = format!(
                                    "{} {} {}",
                                    a.path,
                                    env.value(a, "name").unwrap_or(""),
                                    env.value(a, "name_ru").unwrap_or("")
                                );
                                for (k, v) in a.vars.iter() {
                                    text.push(' ');
                                    text.push_str(k);
                                    text.push('=');
                                    text.push_str(v)
                                }
                                text.to_lowercase().into()
                            })
                            .clone()
                    })
                    .collect();
                (id, values)
            })
            .collect();
        Self {
            source: map.clone(),
            positions,
            fields,
        }
    }
    pub fn query(&self, text: &str, exact: bool, min: Pos, max: Pos) -> Vec<Hit> {
        let query = text.trim().to_lowercase();
        let path = query.trim_end_matches('/');
        let subtree = !exact && query.starts_with('/') && !path.is_empty();
        let variable = (!exact)
            .then(|| query.split_once('='))
            .flatten()
            .filter(|(k, _)| {
                !k.trim().is_empty()
                    && k.trim()
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'_')
            });
        let mut hits = vec![];
        for (id, values) in &self.fields {
            let Some(points) = self.positions.get(id) else {
                continue;
            };
            for (index, value) in values.iter().enumerate() {
                let atom = || &self.source.get(points[0]).expect("indexed position")[index];
                let matches = if exact || subtree {
                    let candidate = &atom().path;
                    candidate.eq_ignore_ascii_case(path)
                        || (subtree
                            && candidate.as_bytes().get(path.len()) == Some(&b'/')
                            && candidate[..path.len()].eq_ignore_ascii_case(path))
                } else if let Some((key, wanted)) = variable {
                    atom().vars.iter().any(|(k, v)| {
                        k.eq_ignore_ascii_case(key.trim())
                            && v.trim().trim_matches('"').to_lowercase()
                                == wanted.trim().trim_matches('"')
                    })
                } else {
                    value.contains(&query)
                };
                if !matches {
                    continue;
                }
                for &pos in points {
                    if max.contains(pos) && pos.x >= min.x && pos.y >= min.y && pos.z >= min.z {
                        hits.push(Hit { pos, index })
                    }
                }
            }
        }
        hits.sort_by_key(|h| (h.pos.z, h.pos.y, h.pos.x, h.index));
        hits
    }
}
/// Group by cell so repeated instances are removed without shifting later indices.
pub fn removal(map: &Map, hits: &[Hit]) -> BTreeMap<Pos, Stack> {
    let mut groups = BTreeMap::<Pos, std::collections::BTreeSet<usize>>::new();
    for h in hits {
        groups.entry(h.pos).or_default().insert(h.index);
    }
    groups
        .into_iter()
        .filter_map(|(p, indices)| {
            let stack = map.get(p)?;
            let after: Vec<_> = stack
                .iter()
                .enumerate()
                .filter(|(i, a)| !indices.contains(i) || !matches!(a.kind(), "obj" | "mob"))
                .map(|(_, a)| a.clone())
                .collect();
            (after.len() != stack.len()).then(|| (p, after.into()))
        })
        .collect()
}
pub fn replacement(map: &Map, hits: &[Hit], path: &str) -> BTreeMap<Pos, Stack> {
    let mut changes = BTreeMap::<Pos, Vec<Atom>>::new();
    for h in hits {
        if let Some(stack) = map.get(h.pos)
            && let Some(a) = changes
                .entry(h.pos)
                .or_insert_with(|| stack.to_vec())
                .get_mut(h.index)
        {
            a.path = path.into();
        }
    }
    changes.into_iter().map(|(p, s)| (p, s.into())).collect()
}
#[test]
fn subtype_boundary_and_overrides() {
    let p = Pos::new(1, 1, 1);
    let mut chair = Atom::new("/obj/chair");
    chair.set("dir", Some("10"));
    chair.set("name", Some("\"Стул\""));
    let mut other = Atom::new("/obj/chairman");
    other.set("dir", Some("1"));
    other.set("type", Some("/obj/chair"));
    let stack = Stack::from([chair, other, Atom::new("/obj/chair/blue")]);
    let map = Map::new(Pos::new(1, 1, 2), stack).unwrap();
    let index = Objects::build(&map, &Environment::default());
    let query = |text: &str, exact| {
        index
            .query(text, exact, p, p)
            .into_iter()
            .map(|h| h.index)
            .collect::<Vec<_>>()
    };
    assert_eq!(query("/OBJ/CHAIR", false), [0, 2]);
    assert_eq!(query("/obj/chair", true), [0]);
    assert_eq!(query("type=/obj/chair", false), [1]);
    assert_eq!(query("dir = 1", false), [1]);
    assert_eq!(query("name=СТУЛ", false), [0]);
    let hit = index.query("dir=10", false, p, p);
    let changed = replacement(&map, &hit, "/obj/seat");
    assert_eq!(changed[&p][0].get("dir"), Some("10"));
    assert_eq!(changed[&p][1..], map.get(p).unwrap()[1..]);
}
#[test]
fn removal_is_index_stable_and_never_removes_ground() {
    let p = Pos::new(1, 1, 1);
    let s = Stack::from([
        Atom::new("/obj/a"),
        Atom::new("/obj/b"),
        Atom::new("/obj/c"),
        Atom::new("/turf"),
        Atom::new("/area"),
    ]);
    let map = Map::new(p, s.clone()).unwrap();
    let hits = [2, 0, 2, 3, 4].map(|index| Hit { pos: p, index });
    assert_eq!(
        &*removal(&map, &hits)[&p],
        &[s[1].clone(), s[3].clone(), s[4].clone()]
    );
}
