use super::*;
const TGM_HEADER: &str =
    "//MAP CONVERTED BY dmm2tgm.py THIS HEADER COMMENT PREVENTS RECONVERSION, DO NOT REMOVE";
const KEYS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
pub fn serialize(map: &Map, format: Format, nl: &str) -> Result<Vec<u8>> {
    let mut body = String::new();
    let tgm = format == Format::Tgm;
    if tgm {
        body.push_str(TGM_HEADER);
        body.push_str(nl)
    }
    let mut keys = HashMap::new();
    let mut width = 1;
    let mut limit = KEYS.len();
    let count = map.stacks().count();
    while count > limit {
        width += 1;
        limit = limit.checked_mul(KEYS.len()).ok_or(Error::Exhausted)?
    }
    let size = map.size();
    let mut sparse = false;
    let mut extent = Pos::new(0, 0, 0);
    for p in size.positions() {
        let id = map.id(p).ok_or(Error::Layout)?;
        let stack = map.get(p).ok_or(Error::Layout)?;
        if stack.is_empty() {
            sparse = true;
            continue;
        }
        extent.x = extent.x.max(p.x);
        extent.y = extent.y.max(p.y);
        extent.z = extent.z.max(p.z);
        if keys.contains_key(&id) {
            continue;
        }
        let mut n = keys.len();
        let mut key = String::new();
        for _ in 0..width {
            key.insert(0, KEYS[n % KEYS.len()] as char);
            n /= KEYS.len()
        }
        dictionary_entry(&mut body, &key, stack, nl, tgm);
        keys.insert(id, key);
    }
    if extent != size {
        return Err(Error::Layout);
    }
    body.push_str(nl);
    if sparse {
        // A missing stack means that this coordinate was not declared.
        // Keep holes outside of coordinate blocks, including skipped levels.
        for z in 1..=size.z {
            for x in 1..=size.x {
                let mut y = 1;
                while y <= size.y {
                    let start = y;
                    while y <= size.y
                        && map
                            .id(Pos::new(x, y, z))
                            .is_some_and(|id| keys.contains_key(&id))
                    {
                        y += 1;
                    }
                    if start < y {
                        body.push_str(&format!("({x},{start},{z}) = {{\"{nl}"));
                        for row in (start..y).rev() {
                            let id = map.id(Pos::new(x, row, z)).ok_or(Error::Layout)?;
                            body.push_str(&keys[&id]);
                            body.push_str(nl);
                        }
                        body.push_str("\"}");
                        body.push_str(nl);
                    }
                    y += 1;
                }
            }
        }
        return Ok(body.into_bytes());
    }
    for z in 1..=size.z {
        for x in 1..=if tgm { size.x } else { 1 } {
            body.push_str(&format!("({x},1,{z}) = {{\"{nl}"));
            for y in (1..=size.y).rev() {
                for col in x..=if tgm { x } else { size.x } {
                    let id = map.id(Pos::new(col, y, z)).ok_or(Error::Layout)?;
                    body.push_str(&keys[&id]);
                }
                body.push_str(nl);
            }
            body.push_str("\"}");
            body.push_str(nl);
        }
    }
    Ok(body.into_bytes())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sparse_roundtrip() {
        let size = Pos::new(3, 5, 3);
        let mut map = Map::new(size, Stack::default()).unwrap();
        for p in [
            size,
            Pos::new(1, 1, 1),
            Pos::new(1, 2, 1),
            Pos::new(1, 4, 1),
        ] {
            map.set(
                p,
                vec![Atom::new(format!("/turf/t{}", p.y)), Atom::new("/area")].into(),
            )
            .unwrap();
        }
        for f in [Format::Dmm, Format::Tgm] {
            let bytes = serialize(&map, f, "\r\n").unwrap();
            let src = Source::read(bytes).unwrap();
            assert!(src.map.equivalent(&map));
        }
    }
    #[test]
    fn exhausted() {
        let text = KEYS
            .iter()
            .map(|&c| format!("\"{}\" = (/turf/{},/area)\n", c as char, c as char))
            .collect::<String>()
            + "(1,1,1) = {\"a\"}";
        let src = Source::read(text.into_bytes()).unwrap();
        let mut map = src.map.clone();
        map.set(
            Pos::new(1, 1, 1),
            Arc::from([Atom::new("/turf/new"), Atom::new("/area")]),
        )
        .unwrap();
        assert!(matches!(src.encode(&map), Err(Error::Exhausted)));
    }
    #[test]
    fn roundtrip_property() {
        for seed in 1..=35u32 {
            let size = Pos::new(seed, seed % 9 + 1, seed % 3 + 1);
            let mut map = Map::new(size, Arc::default()).unwrap();
            for p in size.positions() {
                let stack = Arc::from([
                    Atom::new(format!(
                        "/obj/variant_{}",
                        (p.x * 31 + p.y * 17 + p.z * 3) % 79
                    )),
                    Atom::new("/turf"),
                    Atom::new("/area"),
                ]);
                map.set(p, stack).unwrap();
            }
            for fmt in [Format::Dmm, Format::Tgm] {
                for nl in ["\r\n", "\n"] {
                    let bytes = serialize(&map, fmt, nl).unwrap();
                    let src = Source::read(bytes.clone()).unwrap();
                    assert!(map.equivalent(&src.map));
                    assert_eq!(src.format(), fmt);
                    assert_eq!(src.encode(&src.map).unwrap(), bytes);
                }
            }
        }
    }
}
