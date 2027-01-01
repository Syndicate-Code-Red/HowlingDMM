use howling_core::*;
use howling_editor::Locks;
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub min: Pos,
    pub max: Pos,
}
impl Selection {
    pub fn new(a: Pos, b: Pos) -> Self {
        Self {
            min: Pos::new(a.x.min(b.x), a.y.min(b.y), a.z),
            max: Pos::new(a.x.max(b.x), a.y.max(b.y), a.z),
        }
    }
    pub fn positions(self) -> impl Iterator<Item = Pos> {
        (self.min.y..=self.max.y)
            .flat_map(move |y| (self.min.x..=self.max.x).map(move |x| Pos::new(x, y, self.min.z)))
    }
    pub fn border(self) -> impl Iterator<Item = Pos> {
        self.positions().filter(move |p| {
            p.x == self.min.x || p.y == self.min.y || p.x == self.max.x || p.y == self.max.y
        })
    }
}
#[derive(Clone)]
pub struct Room {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<(u32, u32, Stack)>,
    defaults: BTreeMap<(usize, usize, &'static str), String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Right,
    FlipX,
    FlipY,
}
impl Transform {
    fn vector(self, x: i32, y: i32) -> (i32, i32) {
        match self {
            Self::Right => (y, x.saturating_neg()),
            Self::FlipX => (x.saturating_neg(), y),
            Self::FlipY => (x, y.saturating_neg()),
        }
    }
    fn dir(self, d: u8) -> u8 {
        let mut result = d & !15;
        for (bit, x, y) in [(1, 0, 1), (2, 0, -1), (4, 1, 0), (8, -1, 0)] {
            if d & bit != 0 {
                result |= match self.vector(x, y) {
                    (1, 0) => 4,
                    (-1, 0) => 8,
                    (0, 1) => 1,
                    _ => 2,
                }
            }
        }
        result
    }
    pub fn atom(self, atom: &Atom) -> Atom {
        let mut a = atom.clone();
        if let Some(dir) = a.get("dir") {
            let symbols = [
                "",
                "NORTH",
                "SOUTH",
                "",
                "EAST",
                "NORTHEAST",
                "SOUTHEAST",
                "",
                "WEST",
                "NORTHWEST",
                "SOUTHWEST",
            ];
            let rotated = if let Ok(d) = dir.parse::<u8>() {
                Some(self.dir(d).to_string())
            } else {
                symbols
                    .iter()
                    .position(|v| *v == dir)
                    .map(|d| symbols[self.dir(d as u8) as usize].to_string())
            };
            if let Some(value) = rotated {
                a.set("dir", Some(&value))
            }
        }
        for (kx, ky) in [
            ("pixel_x", "pixel_y"),
            ("step_x", "step_y"),
            ("pixel_w", "pixel_z"),
        ] {
            let x = a.get(kx);
            let y = a.get(ky);
            if x.is_none() && y.is_none() {
                continue;
            }
            if let (Ok(x), Ok(y)) = (x.unwrap_or("0").parse(), y.unwrap_or("0").parse()) {
                let (x, y) = self.vector(x, y);
                a.set(kx, Some(&x.to_string()));
                a.set(ky, Some(&y.to_string()));
            }
        }
        a
    }
}
impl Room {
    pub fn relocate(
        &self,
        map: &Map,
        from: Selection,
        to: Pos,
        locks: &Locks,
    ) -> (BTreeMap<Pos, Stack>, Vec<Pos>) {
        let (mut writes, outside) = self.paste(map, to, locks);
        if !outside.is_empty() {
            return (writes, outside);
        }
        for p in from.positions() {
            if let Some(s) = map.get(p) {
                writes.entry(p).or_insert_with(|| {
                    let mut empty = s
                        .iter()
                        .filter(|a| locks.protects(a))
                        .cloned()
                        .collect::<Vec<_>>();
                    for atom in crate::empty_cell().iter() {
                        if !empty.iter().any(|a| a.kind() == atom.kind()) {
                            let at = if atom.kind() == "turf" {
                                empty
                                    .iter()
                                    .position(|a| a.kind() == "area")
                                    .unwrap_or(empty.len())
                            } else {
                                empty.len()
                            };
                            empty.insert(at, atom.clone())
                        }
                    }
                    empty.into()
                });
            }
        }
        (writes, outside)
    }
    pub fn map(&self) -> Result<Map, Fault> {
        let mut map = Map::new(Pos::new(self.width, self.height, 1), Stack::default())?;
        for (x, y, s) in &self.cells {
            map.set(Pos::new(x + 1, y + 1, 1), s.clone())?
        }
        Ok(map)
    }
    pub fn copy(map: &Map, sel: Selection) -> Self {
        let cells = sel
            .positions()
            .filter_map(|p| Some((p.x - sel.min.x, p.y - sel.min.y, map.get(p)?.clone())))
            .collect();
        Self {
            width: sel.max.x - sel.min.x + 1,
            height: sel.max.y - sel.min.y + 1,
            cells,
            defaults: BTreeMap::new(),
        }
    }
    pub fn transform(&mut self, how: Transform) {
        self.transform_with(how, |_, _| None)
    }
    pub fn transform_with(
        &mut self,
        how: Transform,
        inherited: impl Fn(&Atom, &str) -> Option<String>,
    ) {
        for (cell, (x, y, stack)) in self.cells.iter_mut().enumerate() {
            (*x, *y) = match how {
                Transform::Right => (*y, self.width - 1 - *x),
                Transform::FlipX => (self.width - 1 - *x, *y),
                Transform::FlipY => (*x, self.height - 1 - *y),
            };
            *stack = stack
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    const KEYS: [&str; 7] = [
                        "dir", "pixel_x", "pixel_y", "step_x", "step_y", "pixel_w", "pixel_z",
                    ];
                    let mut input = a.clone();
                    for k in KEYS {
                        if a.get(k).is_some() {
                            continue;
                        }
                        let key = (cell, i, k);
                        if !self.defaults.contains_key(&key)
                            && let Some(v) = inherited(a, k)
                            && (k == "dir" || v != "0")
                        {
                            self.defaults.insert(key, v);
                        }
                        if let Some(v) = self.defaults.get(&key) {
                            input.set(k, Some(v));
                        }
                    }
                    let mut out = how.atom(&input);
                    for k in KEYS {
                        if let Some(v) = out.get(k) {
                            let key = (cell, i, k);
                            if k != "dir" && a.get(k).is_none() {
                                self.defaults.entry(key).or_insert_with(|| "0".into());
                            }
                            if self.defaults.get(&key).is_some_and(|d| d == v) {
                                out.set(k, None);
                            }
                        }
                    }
                    out
                })
                .collect::<Vec<_>>()
                .into()
        }
        if how == Transform::Right {
            std::mem::swap(&mut self.width, &mut self.height)
        }
    }
    /// Stamp furniture without clearing the destination or touching its floors.
    pub fn furnish(&self, map: &Map, at: Pos, locks: &Locks) -> (BTreeMap<Pos, Stack>, Vec<Pos>) {
        let mut writes = BTreeMap::new();
        let mut outside = vec![];
        for (x, y, stack) in &self.cells {
            let mut items = stack
                .iter()
                .filter(|a| matches!(a.kind(), "obj" | "mob") && !locks.protects(a))
                .peekable();
            if items.peek().is_none() {
                continue;
            }
            let p = Pos::new(at.x + x, at.y + y, at.z);
            let Some(dest) = map.get(p) else {
                outside.push(p);
                continue;
            };
            let mut cell = dest.to_vec();
            let index = cell
                .iter()
                .position(|a| matches!(a.kind(), "turf" | "area"))
                .unwrap_or(cell.len());
            cell.splice(index..index, items.cloned());
            writes.insert(p, cell.into());
        }
        (writes, outside)
    }
    pub fn paste(&self, map: &Map, at: Pos, locks: &Locks) -> (BTreeMap<Pos, Stack>, Vec<Pos>) {
        let mut writes = BTreeMap::new();
        let mut outside = vec![];
        for (x, y, stack) in &self.cells {
            let p = Pos::new(at.x + x, at.y + y, at.z);
            if let Some(current) = map.get(p) {
                let mut merged = stack
                    .iter()
                    .filter(|a| {
                        !locks.protects(a)
                            && !current.iter().any(|b| {
                                matches!(b.kind(), "area" | "turf")
                                    && a.kind() == b.kind()
                                    && locks.protects(b)
                            })
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                for (index, a) in current.iter().enumerate() {
                    if locks.protects(a)
                        || matches!(a.kind(), "area" | "turf")
                            && !merged.iter().any(|b| a.kind() == b.kind())
                    {
                        let rank = |a: &Atom| match a.kind() {
                            "area" => 2,
                            "turf" => 1,
                            _ => 0,
                        };
                        let low = merged.iter().take_while(|v| rank(v) < rank(a)).count();
                        let high = merged
                            .iter()
                            .position(|v| rank(v) > rank(a))
                            .unwrap_or(merged.len());
                        merged.insert(index.clamp(low.min(high), high), a.clone())
                    }
                }
                writes.insert(p, merged.into());
            } else {
                outside.push(p)
            }
        }
        (writes, outside)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn implicit_direction_and_paste_order() {
        let p = Pos::new(1, 1, 1);
        let s = Stack::from([
            Atom::new("/obj/seat"),
            Atom::new("/turf/deck"),
            Atom::new("/area"),
        ]);
        let m = Map::new(p, s.clone()).unwrap();
        let mut room = Room::copy(&m, Selection::new(p, p));
        room.transform_with(Transform::Right, |a, key| {
            (key == "dir" && a.kind() == "obj").then(|| "2".to_owned())
        });
        assert_eq!(room.cells[0].2[0].get("dir"), Some("8"));
        for _ in 0..3 {
            room.transform(Transform::Right)
        }
        assert_eq!(room.cells[0].2, s);
        let s = Stack::from([
            Atom::new("/obj/a"),
            Atom::new("/obj/b"),
            Atom::new("/obj/locked"),
            Atom::new("/turf"),
            Atom::new("/area"),
        ]);
        let m = Map::new(p, s).unwrap();
        let (writes, _) = room.paste(&m, p, &Locks(vec!["/obj/locked".into()]));
        assert_eq!(
            writes[&p].iter().map(Atom::kind).collect::<Vec<_>>(),
            ["obj", "obj", "turf", "area"]
        );
    }
    #[test]
    fn inherited_offsets_are_reversible() {
        let p = Pos::new(1, 1, 1);
        let mut a = Atom::new("/obj/seat");
        a.set("pixel_y", Some("7"));
        a.set("step_x", Some("offset()"));
        let m = Map::new(p, Stack::from([a.clone()])).unwrap();
        let mut room = Room::copy(&m, Selection::new(p, p));
        room.transform_with(Transform::Right, |_, key| match key {
            "pixel_x" => Some("-3".into()),
            "step_y" => Some("2".into()),
            _ => None,
        });
        let result = &room.cells[0].2[0];
        assert_eq!(result.get("pixel_x"), Some("7"));
        assert_eq!(result.get("pixel_y"), Some("3"));
        assert_eq!(result.get("step_x"), Some("offset()"));
        assert_eq!(result.get("step_y"), None);
        for _ in 0..3 {
            room.transform(Transform::Right)
        }
        assert_eq!(room.cells[0].2[0], a);
    }
    #[test]
    fn furniture_keeps_existing_content_and_obeys_locks() {
        let p = Pos::new(1, 1, 1);
        let mut src = Map::new(Pos::new(2, 1, 1), crate::empty_cell()).unwrap();
        src.set(
            p,
            Stack::from([
                Atom::new("/obj/a"),
                Atom::new("/mob/b"),
                Atom::new("/turf"),
                Atom::new("/area"),
            ]),
        )
        .unwrap();
        let room = Room::copy(&src, Selection::new(p, src.size()));
        let dest = Map::new(
            p,
            Stack::from([
                Atom::new("/obj/c"),
                Atom::new("/turf/f"),
                Atom::new("/area/g"),
            ]),
        )
        .unwrap();
        let (writes, out) = room.furnish(&dest, p, &Locks(vec!["/mob".into()]));
        assert!(out.is_empty());
        assert_eq!(
            writes[&p]
                .iter()
                .map(|a| a.path.as_ref())
                .collect::<Vec<_>>(),
            ["/obj/c", "/obj/a", "/turf/f", "/area/g"]
        );
        assert!(
            room.furnish(&dest, p, &Locks(vec!["/mob".into(), "/obj".into()]))
                .0
                .is_empty()
        );
    }
    #[test]
    fn overlap() {
        let p = Pos::new(1, 1, 1);
        let q = Pos::new(2, 1, 1);
        let end = Pos::new(3, 1, 1);
        let mut map = Map::new(end, crate::empty_cell()).unwrap();
        let locks = Locks::default();
        for pos in [p, q] {
            map.set(
                pos,
                crate::paint(
                    map.get(pos).unwrap(),
                    &Atom::new(format!("/obj/n{}", pos.x)),
                    &locks,
                ),
            )
            .unwrap()
        }
        let sel = Selection::new(p, q);
        let room = Room::copy(&map, sel);
        let (writes, outside) = room.relocate(&map, sel, q, &locks);
        assert!(outside.is_empty());
        assert_eq!(writes[&p], crate::empty_cell());
        assert_eq!(&writes[&q], map.get(p).unwrap());
        assert_eq!(&writes[&end], map.get(q).unwrap());
        let (writes, outside) = room.relocate(&map, sel, end, &locks);
        assert!(!writes.contains_key(&p));
        assert_eq!(outside.len(), 1);
    }
    #[test]
    fn clockwise() {
        let mut a = Atom::new("/obj");
        a.set("dir", Some("5"));
        a.set("pixel_x", Some("-3"));
        a.set("pixel_y", Some("4"));
        let mut b = Transform::Right.atom(&a);
        assert_eq!(b.get("dir"), Some("6"));
        assert_eq!(b.get("pixel_x"), Some("4"));
        assert_eq!(b.get("pixel_y"), Some("3"));
        for _ in 0..3 {
            b = Transform::Right.atom(&b)
        }
        assert_eq!(a, b);
    }
}
