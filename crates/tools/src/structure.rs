use howling_core::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Structure {
    Resize { size: Pos, anchor: [u32; 2] },
    Duplicate(u32),
    Delete(u32),
    Append,
}
pub fn empty_cell() -> Stack {
    Stack::from([Atom::new("/turf"), Atom::new("/area")])
}
impl Structure {
    pub fn build(self, map: &Map) -> Result<Map, Fault> {
        let old = map.size();
        let mut size = old;
        let mut origin = [0_i64; 2];
        match self {
            Self::Resize { size: new, anchor } => {
                size = new;
                origin = [
                    (old.x as i64 - size.x as i64) * anchor[0] as i64 / 2,
                    (old.y as i64 - size.y as i64) * anchor[1] as i64 / 2,
                ];
            }
            Self::Delete(z) if (1..=old.z).contains(&z) => size.z -= 1,
            Self::Duplicate(z) if (1..=old.z).contains(&z) => size.z += 1,
            Self::Append => size.z += 1,
            _ => return Err(Fault::Size(old)),
        }
        let mut new = Map::new(size, empty_cell())?;
        for p in size.positions() {
            let z = match self {
                Self::Delete(z) if p.z >= z => p.z + 1,
                Self::Duplicate(z) if p.z > z => p.z - 1,
                _ => p.z,
            };
            let q = Pos::new(
                (p.x as i64 + origin[0]) as u32,
                (p.y as i64 + origin[1]) as u32,
                z,
            );
            if let Some(stack) = map.get(q) {
                new.set(p, stack.clone())?
            }
        }
        Ok(new)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use howling_editor::Document;
    #[test]
    fn structure_history() {
        let mut map = Map::new(Pos::new(4, 3, 1), empty_cell()).unwrap();
        let p = Pos::new(4, 3, 1);
        let changed = Stack::from([Atom::new("/obj"), Atom::new("/turf"), Atom::new("/area")]);
        map.set(p, changed.clone()).unwrap();
        let mut doc = Document::new(map);
        let resized = Structure::Resize {
            size: Pos::new(6, 5, 1),
            anchor: [2, 2],
        }
        .build(doc.map())
        .unwrap();
        assert_eq!(resized.get(Pos::new(6, 5, 1)), Some(&changed));
        doc.restructure(0, resized).unwrap();
        doc.restructure(1, Structure::Duplicate(1).build(doc.map()).unwrap())
            .unwrap();
        assert_eq!(doc.map().get(Pos::new(6, 5, 2)), Some(&changed));
        doc.undo();
        doc.undo();
        assert!(!doc.dirty());
        assert_eq!(doc.map().get(p), Some(&changed));
        doc.redo();
        doc.redo();
        assert_eq!(doc.map().size(), Pos::new(6, 5, 2));
    }
}
