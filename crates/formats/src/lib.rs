use howling_core::*;
use std::{collections::HashMap, sync::Arc};
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("syntax at byte {0}")]
    Syntax(usize),
    #[error("invalid UTF-8 at {0}")]
    Encoding(usize),
    #[error("dictionary exhausted")]
    Exhausted,
    #[error("unmapped position {0:?}")]
    Unmapped(Pos),
    #[error("layout changed")]
    Layout,
    #[error(transparent)]
    Model(#[from] Fault),
}
type Result<T> = std::result::Result<T, Error>;
pub fn valid_override(key: &str, value: &str) -> bool {
    key.as_bytes()
        .first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        && !value.trim().is_empty()
        && !value.contains('\0')
        && !value.lines().any(|line| line.trim_start().starts_with('#'))
        && boundary(value, 0, b';').is_ok_and(|i| i == value.len())
        && boundary(value, 0, b',').is_ok_and(|i| i == value.len())
}
pub struct Source {
    used: std::collections::HashSet<String>,
    pub raw: Arc<str>,
    pub map: Map,
    keys: HashMap<Stack, String>,
    offsets: Vec<(Pos, usize)>,
    insert: usize,
    width: usize,
    tgm: bool,
}
fn boundary(s: &str, start: usize, sep: u8) -> Result<usize> {
    let mut stack = Vec::new();
    let mut quote = 0;
    let mut escape = false;
    for (i, &c) in s.as_bytes().iter().enumerate().skip(start) {
        if escape {
            escape = false;
            continue;
        }
        if c == b'\\' {
            escape = true;
            continue;
        }
        if quote != 0 {
            if quote == c {
                quote = 0
            } else if quote == b'"' && c == b'[' {
                // In a DM interpolation, nested strings and function arguments are expressions.
                stack.push(0);
                quote = 0;
            }
            continue;
        }
        if c == sep && stack.is_empty() {
            return Ok(i);
        }
        match c {
            b']' if stack.last() == Some(&0) => {
                stack.pop();
                quote = b'"';
            }
            b'/' if matches!(s.as_bytes().get(i + 1), Some(b'/' | b'*')) => {
                return Err(Error::Syntax(i));
            }
            b'"' | b'\'' => quote = c,
            b'(' => stack.push(b')'),
            b'{' => stack.push(b'}'),
            b'[' => stack.push(b']'),
            b')' | b'}' | b']' if stack.pop() != Some(c) => {
                return Err(Error::Syntax(i));
            }
            _ => {}
        }
    }
    if stack.is_empty() && quote == 0 && !escape {
        Ok(s.len())
    } else {
        Err(Error::Syntax(start))
    }
}
fn split(mut s: &str, delim: u8) -> Result<Vec<&str>> {
    let mut res = vec![];
    while !s.trim().is_empty() {
        let i = boundary(s, 0, delim)?;
        res.push(s[..i].trim());
        if i == s.len() {
            break;
        }
        s = &s[i + 1..]
    }
    Ok(res)
}
#[derive(Default)]
struct Strings<'a>(HashMap<&'a str, Arc<str>>);
impl<'a> Strings<'a> {
    fn intern(&mut self, s: &'a str) -> Arc<str> {
        self.0.entry(s).or_insert_with(|| Arc::from(s)).clone()
    }
}
fn atoms<'a>(s: &'a str, pool: &mut Strings<'a>) -> Result<Stack> {
    let mut items = vec![];
    for entry in split(s, b',')? {
        let (path, vars) = entry.split_once('{').unwrap_or((entry, "}"));
        if !path.trim().starts_with('/') {
            return Err(Error::Syntax(0));
        }
        let mut atom = Atom::new(pool.intern(path.trim()));
        let mut list = vec![];
        for var in split(vars.strip_suffix('}').ok_or(Error::Syntax(0))?, b';')? {
            let (k, v) = var.split_once('=').ok_or(Error::Syntax(0))?;
            if k.trim().is_empty() || v.trim().is_empty() {
                return Err(Error::Syntax(0));
            }
            list.push((pool.intern(k.trim()), pool.intern(v.trim())));
        }
        atom.vars = list.into();
        items.push(atom)
    }
    if items.is_empty() {
        return Err(Error::Syntax(0));
    }
    Ok(items.into())
}
fn skip(s: &str, i: &mut usize) {
    loop {
        let rest = s[*i..].trim_start();
        *i = s.len() - rest.len();
        if rest.starts_with("//") {
            *i += rest.find('\n').unwrap_or(rest.len())
        } else {
            break;
        }
    }
}
fn eat(s: &str, i: &mut usize, t: &str) -> Result<()> {
    skip(s, i);
    if !s[*i..].starts_with(t) {
        return Err(Error::Syntax(*i));
    }
    *i += t.len();
    Ok(())
}
impl Source {
    pub fn read(bytes: Vec<u8>) -> Result<Self> {
        let s =
            String::from_utf8(bytes).map_err(|e| Error::Encoding(e.utf8_error().valid_up_to()))?;
        let mut i = if s.starts_with('\u{feff}') { 3 } else { 0 };
        let mut dict = HashMap::new();
        let mut keys = HashMap::new();
        let mut pool = Strings::default();
        let mut width = 0;
        let mut tgm = false;
        skip(&s, &mut i);
        while s[i..].starts_with('"') {
            i += 1;
            let end = i + s[i..].find('"').ok_or(Error::Syntax(i))?;
            let key = &s[i..end];
            if width == 0 {
                width = key.len()
            }
            if width == 0
                || key.len() != width
                || !key.bytes().all(|c| c.is_ascii_alphabetic())
                || dict.contains_key(key)
            {
                return Err(Error::Syntax(i));
            }
            i = end + 1;
            eat(&s, &mut i, "=")?;
            eat(&s, &mut i, "(")?;
            let end = boundary(&s, i, b')')?;
            if end == s.len() {
                return Err(Error::Syntax(i));
            }
            tgm |= s[i..end].contains('\n');
            let stack = atoms(&s[i..end], &mut pool).map_err(|_| Error::Syntax(i))?;
            keys.entry(stack.clone()).or_insert_with(|| key.to_owned());
            dict.insert(key, stack);
            i = end + 1;
            skip(&s, &mut i)
        }
        let insert = i;
        if width == 0 {
            return Err(Error::Syntax(i));
        }
        let mut offsets = vec![];
        let mut size = Pos::new(0, 0, 0);
        while i < s.len() {
            eat(&s, &mut i, "(")?;
            let end = i + s[i..].find(')').ok_or(Error::Syntax(i))?;
            let coords = s[i..end]
                .split(',')
                .map(|v| v.trim().parse::<u32>())
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(|_| Error::Syntax(i))?;
            let &[x, y, z] = coords.as_slice() else {
                return Err(Error::Syntax(i));
            };
            i = end + 1;
            eat(&s, &mut i, "=")?;
            eat(&s, &mut i, "{\"")?;
            let end = i + s[i..].find('"').ok_or(Error::Syntax(i))?;
            let rows = s[i..end].trim().lines().collect::<Vec<_>>();
            let cols = rows.first().ok_or(Error::Syntax(i))?.len();
            for (dy, row) in rows.iter().rev().enumerate() {
                let base = row.as_ptr() as usize - s.as_ptr() as usize;
                if row.len() != cols || cols % width != 0 || !row.is_ascii() {
                    return Err(Error::Syntax(base));
                }
                for dx in 0..cols / width {
                    let off = base + dx * width;
                    let p = Pos::new(
                        x.checked_add(dx as u32).ok_or(Error::Syntax(off))?,
                        y.checked_add(dy as u32).ok_or(Error::Syntax(off))?,
                        z,
                    );
                    size.x = size.x.max(p.x);
                    size.y = size.y.max(p.y);
                    size.z = size.z.max(z);
                    offsets.push((p, off));
                }
            }
            i = end + 1;
            eat(&s, &mut i, "}")?;
            skip(&s, &mut i)
        }
        let mut map = Map::new(size, Arc::default())?;
        for &(p, off) in &offsets {
            if map.get(p).is_none_or(|v| !v.is_empty()) {
                return Err(Error::Syntax(off));
            }
            map.set(
                p,
                dict.get(&s[off..off + width])
                    .ok_or(Error::Syntax(off))?
                    .clone(),
            )?
        }
        let used = dict.keys().map(|s| s.to_string()).collect();
        Ok(Self {
            used,
            raw: s.into(),
            map,
            keys,
            offsets,
            insert,
            width,
            tgm,
        })
    }
    pub fn encode(&self, map: &Map) -> Result<Vec<u8>> {
        if self.map.size() != map.size() {
            let bytes = serialize(map, self.format(), self.newline())?;
            if self.raw.starts_with('\u{feff}') {
                return Ok([b"\xef\xbb\xbf".as_slice(), &bytes].concat());
            }
            return Ok(bytes);
        }
        let size = map.size();
        if self.offsets.len() != size.x as usize * size.y as usize * size.z as usize {
            for p in size.positions() {
                if self.map.get(p).is_some_and(|s| s.is_empty()) && map.get(p) != self.map.get(p) {
                    return Err(Error::Unmapped(p));
                }
            }
        }
        let mut out = self.raw.as_bytes().to_vec();
        let mut keys = self.keys.clone();
        let mut extra = String::new();
        let nl = if self.raw.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut used = self.used.clone();
        let mut next = 0usize;
        for &(p, i) in &self.offsets {
            let stack = map.get(p).ok_or(Error::Layout)?;
            if self.map.get(p) == Some(stack) {
                continue;
            }
            if !keys.contains_key(stack) {
                let key = loop {
                    let mut n = next;
                    let mut data = vec![0; self.width];
                    for digit in data.iter_mut().rev() {
                        *digit = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ"[n % 52];
                        n /= 52;
                    }
                    let k = String::from_utf8(data).expect("ASCII key");
                    if n > 0 {
                        return Err(Error::Exhausted);
                    }
                    next += 1;
                    if used.insert(k.clone()) {
                        break k;
                    }
                };
                dictionary_entry(&mut extra, &key, stack, nl, self.tgm);
                keys.insert(stack.clone(), key);
            }
            out[i..i + self.width].copy_from_slice(keys[stack].as_bytes());
        }
        out.splice(self.insert..self.insert, extra.bytes());
        Ok(out)
    }
    pub fn format(&self) -> Format {
        if self.tgm { Format::Tgm } else { Format::Dmm }
    }
    pub fn newline(&self) -> &'static str {
        if self.raw.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Dmm,
    Tgm,
}
fn dictionary_entry(extra: &mut String, key: &str, stack: &Stack, nl: &str, tgm: bool) {
    extra.push_str(&format!("\"{key}\" = ("));
    for (idx, a) in stack.iter().enumerate() {
        if idx > 0 {
            extra.push(',')
        }
        if tgm {
            extra.push_str(nl)
        }
        extra.push_str(&a.path);
        if !a.vars.is_empty() {
            extra.push('{');
            for (j, (k, v)) in a.vars.iter().enumerate() {
                if j > 0 {
                    extra.push(';')
                }
                if tgm {
                    extra.push_str(nl);
                    extra.push('\t')
                }
                extra.push_str(&format!("{k} = {v}"))
            }
            if tgm {
                extra.push_str(nl);
                extra.push('\t')
            }
            extra.push('}')
        }
    }
    extra.push(')');
    extra.push_str(nl);
}
mod serialize;
pub use serialize::serialize;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners() {
        let text = "\"ab\" = (/obj{x=list(1,\"x;y\",list(2,3))},/turf,/area)\r\n\"bb\" = (/turf,/area)\r\n(2,1,2) = {\"\r\nabbbbb\r\nbbbbab\r\n\"}\r\n";
        let src = Source::read(text.as_bytes().to_vec()).unwrap();
        assert_eq!(src.encode(&src.map).unwrap(), text.as_bytes());
        let p = Pos::new(2, 2, 2);
        let mut m = src.map.clone();
        assert_eq!(m.get(p).unwrap().len(), 3);
        m.set(p, Arc::from([Atom::new("/turf/new"), Atom::new("/area")]))
            .unwrap();
        let b = src.encode(&m).unwrap();
        assert!(Source::read(b).unwrap().map.equivalent(&m));
        assert_eq!(m.get(Pos::new(4, 1, 2)).unwrap().len(), 3);
    }
    #[test]
    fn reject_unmapped_and_keep_bom() {
        let text = "\u{feff}\"a\" = (/turf,/area)\r\n(2,1,1) = {\"a\"}\r\n";
        let src = Source::read(text.as_bytes().to_vec()).unwrap();
        assert_eq!(src.encode(&src.map).unwrap(), text.as_bytes());
        let mut m = src.map.clone();
        let p = Pos::new(1, 1, 1);
        let stack = m.get(Pos::new(2, 1, 1)).unwrap().clone();
        m.set(p, stack.clone()).unwrap();
        assert!(matches!(src.encode(&m),Err(Error::Unmapped(q)) if p==q));
        let resized = Map::new(p, stack).unwrap();
        let bytes = src.encode(&resized).unwrap();
        assert!(bytes.starts_with(b"\xef\xbb\xbf"));
        assert!(bytes.windows(2).any(|s| s == b"\r\n"));
        assert!(Source::read(bytes).unwrap().map.equivalent(&resized));
    }
    #[test]
    fn expressions_and_interpolation() {
        for value in [
            r#""[pick("a,b", "c;d")]""#,
            r#""https://example.test/a;b""#,
            r#""escaped \[ and \"quotes\"""#,
            r#"list(1, list("x" = 'a.dmi'))"#,
        ] {
            assert!(valid_override("name", value), "{value}");
            let text = format!(
                "\"a\" = (/obj{{name = {value};dir = 1}},/turf,/area)\n(1,1,1) = {{\"a\"}}\n"
            );
            let src = Source::read(text.as_bytes().to_vec()).unwrap();
            assert_eq!(
                src.map.get(Pos::new(1, 1, 1)).unwrap()[0].get("name"),
                Some(value)
            );
            assert_eq!(src.encode(&src.map).unwrap(), text.as_bytes());
        }
        for value in [
            "1 // trailing",
            "1 /*",
            "1;dir=4",
            "list(2, 3",
            "1\n#define X 1",
        ] {
            assert!(!valid_override("name", value));
        }
        assert!(!valid_override("123", "4"));
    }
    #[test]
    fn invalid() {
        for s in ["", "\"a\" = (/turf", "\"a\" = (/turf)\n(1,1,1) = {\"b\"}"] {
            assert!(Source::read(s.as_bytes().to_vec()).is_err())
        }
    }
}
pub mod dmi;
