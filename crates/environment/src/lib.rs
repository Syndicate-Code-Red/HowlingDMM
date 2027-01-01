mod directives;
use howling_core::Atom;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};
#[derive(Default)]
pub struct Environment {
    pub temporary: HashMap<String, HashSet<String>>,
    pub locations: HashMap<String, (std::sync::Arc<Path>, usize)>,
    pub root: PathBuf,
    entry: PathBuf,
    fingerprints: Vec<(PathBuf, [u8; 32])>,
    includes: Vec<(PathBuf, PathBuf)>,
    pub types: HashMap<String, HashMap<String, String>>,
    pub files: HashSet<PathBuf>,
    pub missing: Vec<PathBuf>,
    pub defines: HashMap<String, String>,
}
impl Environment {
    pub fn read(path: &Path) -> io::Result<Self> {
        Self::read_with(path, &|| true)
    }
    pub fn read_with(path: &Path, progress: &dyn Fn() -> bool) -> io::Result<Self> {
        let path = path.canonicalize()?;
        let mut env = Self {
            entry: path.clone(),
            root: path.parent().unwrap_or(Path::new(".")).into(),
            ..Self::default()
        };
        env.include(path, 0, progress)?;
        Ok(env)
    }
    /// Verify every active source and include target before sharing an
    /// immutable environment across tabs. File timestamps may be preserved
    /// by version control, so cache validity is based on the actual bytes.
    pub fn current(&self, path: &Path, progress: &dyn Fn() -> bool) -> io::Result<bool> {
        if !self.missing.is_empty() || path.canonicalize()? != self.entry {
            return Ok(false);
        }
        for (requested, resolved) in &self.includes {
            if !progress() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if requested.canonicalize().as_ref().ok() != Some(resolved) {
                return Ok(false);
            }
        }
        for (path, expected) in &self.fingerprints {
            if !progress() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let Ok(bytes) = fs::read(path) else {
                return Ok(false);
            };
            if Sha256::digest(&bytes)[..] != *expected {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Resolve a project-relative resource without probing absolute or
    /// network paths supplied by a map, including in structure-only mode.
    pub fn resource(&self, name: &str) -> Option<PathBuf> {
        let path = self.relative(&self.root, name)?.canonicalize().ok()?;
        path.starts_with(&self.root).then_some(path)
    }
    fn relative(&self, base: &Path, name: &str) -> Option<PathBuf> {
        use std::path::Component;
        if self.root.as_os_str().is_empty()
            || name.is_empty()
            || name.contains(':')
            || !base.starts_with(&self.root)
        {
            return None;
        }
        let mut path = base.to_owned();
        for part in Path::new(&name.replace('\\', "/")).components() {
            match part {
                Component::Normal(s) => path.push(s),
                Component::CurDir => {}
                Component::ParentDir if path != self.root => {
                    path.pop();
                }
                _ => return None,
            }
        }
        Some(path)
    }
    fn include(
        &mut self,
        path: PathBuf,
        depth: usize,
        progress: &dyn Fn() -> bool,
    ) -> io::Result<()> {
        if !progress() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if depth > 128 || !self.files.insert(path.clone()) {
            return Ok(());
        }
        let bytes = fs::read(&path)?;
        self.fingerprints
            .push((path.clone(), Sha256::digest(&bytes).into()));
        let mut scopes: Vec<(usize, Option<String>)> = vec![];
        let mut block = false;
        let mut branches = directives::Branches::default();
        let source: std::sync::Arc<Path> = path.clone().into();
        for (number, line) in String::from_utf8_lossy(&bytes).lines().enumerate() {
            let text = line.trim_start_matches('\u{feff}').trim();
            if block || text.starts_with("/*") {
                block = !text.contains("*/");
                continue;
            }
            if text.is_empty() || text.starts_with("//") {
                continue;
            }
            let text = directives::uncomment(text).trim_end();
            if branches.skip(text, self) {
                continue;
            }
            if let Some(include) = text
                .strip_prefix("#include")
                .and_then(|v| v.split('"').nth(1))
            {
                let name = include.replace('\\', "/");
                if !Path::new(&name)
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("dm") || s.eq_ignore_ascii_case("dme"))
                {
                    continue;
                }
                let Some(target) = self.relative(path.parent().unwrap_or(&self.root), &name) else {
                    self.missing.push(PathBuf::from(name));
                    continue;
                };
                if let Ok(p) = target.canonicalize()
                    && p.starts_with(&self.root)
                {
                    self.includes.push((target, p.clone()));
                    if let Err(e) = self.include(p.clone(), depth + 1, progress) {
                        if e.kind() == io::ErrorKind::Interrupted {
                            return Err(e);
                        }
                        self.missing.push(p)
                    }
                } else {
                    self.missing.push(target)
                }
                continue;
            }
            if text.starts_with('#') {
                continue;
            }
            let indent = line
                .bytes()
                .take_while(|c| c.is_ascii_whitespace())
                .map(|b| if b == 9 { 4 } else { 1 })
                .sum::<usize>();
            while scopes.last().is_some_and(|(level, _)| *level >= indent) {
                scopes.pop();
            }
            if scopes.last().is_some_and(|(_, s)| s.is_none()) {
                continue;
            }
            let parent = scopes.last().and_then(|(_, s)| s.as_deref()).unwrap_or("");
            let head = text.trim_end_matches([';', '{', '\\']).trim();
            if let Some((left, value)) = head.split_once('=') {
                let left = left.trim();
                let mut typ = parent;
                if left.starts_with('/')
                    && let Some((p, _)) = left.rsplit_once('/')
                {
                    typ = left.split_once("/var/").map_or(p, |(owner, _)| owner);
                }
                let key = left.rsplit('/').next().unwrap_or("");
                if !typ.is_empty() && ident(key) && !value.trim().is_empty() {
                    if left.split('/').any(|p| p == "tmp") {
                        self.temporary
                            .entry(typ.into())
                            .or_default()
                            .insert(key.into());
                    }
                    self.types
                        .entry(typ.into())
                        .or_default()
                        .insert(key.into(), value.trim().into());
                }
            } else if head.trim_matches('/').split('/').all(ident)
                && (!parent.is_empty()
                    || head.starts_with('/')
                    || matches!(head, "obj" | "turf" | "mob" | "area" | "world" | "atom"))
            {
                let full = if head.starts_with('/') {
                    head.to_string()
                } else {
                    format!("{parent}/{head}")
                };
                self.locations
                    .entry(full.clone())
                    .or_insert_with(|| (source.clone(), number + 1));
                self.types.entry(full.clone()).or_default();
                scopes.push((indent, Some(full)))
            } else {
                scopes.push((indent, None))
            }
        }
        Ok(())
    }
    pub fn variables(&self, a: &Atom) -> std::collections::BTreeMap<String, (String, bool, bool)> {
        let mut result = std::collections::BTreeMap::new();
        let mut path = a.path.as_ref();
        for _ in 0..64 {
            let fields = self.types.get(path);
            if let Some(values) = fields {
                for (key, value) in values {
                    let tmp = self
                        .temporary
                        .get(path)
                        .is_some_and(|set| set.contains(key));
                    result
                        .entry(key.clone())
                        .or_insert_with(|| (value.clone(), path == a.path.as_ref(), tmp));
                }
            }
            path = if let Some(p) = fields.and_then(|m| m.get("parent_type")) {
                p
            } else {
                match path {
                    "/obj" | "/mob" => "/atom/movable",
                    "/turf" | "/area" => "/atom",
                    _ => match path.rsplit_once('/') {
                        Some((p, _)) => p,
                        None => break,
                    },
                }
            };
        }
        for (k, _) in a.vars.iter() {
            result.entry(k.to_string()).or_default();
        }
        result
    }
    pub fn inherited<'a>(&'a self, mut path: &'a str, key: &str) -> Option<&'a str> {
        for _ in 0..64 {
            let fields = self.types.get(path);
            if let Some(v) = fields.and_then(|m| m.get(key)) {
                return Some(v);
            }
            path = if let Some(p) = fields.and_then(|m| m.get("parent_type")) {
                p
            } else {
                match path {
                    "/obj" | "/mob" => "/atom/movable",
                    "/turf" | "/area" => "/atom",
                    _ => path.rsplit_once('/')?.0,
                }
            };
        }
        None
    }
    pub fn default_cell(&self) -> howling_core::Stack {
        let world = Atom::new("/world");
        let defaults = [("turf", "/turf"), ("area", "/area")].map(|(key, base)| {
            let path = self
                .value(&world, key)
                .map(str::trim)
                .filter(|v| {
                    v.strip_prefix(base).is_some_and(|tail| {
                        tail.starts_with('/') && tail[1..].split('/').all(ident)
                    })
                })
                .unwrap_or(base);
            Atom::new(path)
        });
        defaults.into()
    }
    pub fn value<'a>(&'a self, a: &'a Atom, key: &str) -> Option<&'a str> {
        let v = a.get(key).or_else(|| self.inherited(&a.path, key))?;
        self.resolve(v, true)
    }
    pub fn alternate<'a>(&'a self, a: &'a Atom, key: &str) -> Option<&'a str> {
        let v = a.get(key).or_else(|| self.inherited(&a.path, key))?;
        if v.starts_with("MAP_SWITCH(") {
            self.resolve(v, false)
        } else {
            None
        }
    }
    fn resolve<'a>(&'a self, mut v: &'a str, preview: bool) -> Option<&'a str> {
        for _ in 0..8 {
            if let Some(next) = self.defines.get(v)
                && next != v
            {
                v = next;
            } else if let Some(args) = v
                .strip_prefix("MAP_SWITCH(")
                .and_then(|s| s.strip_suffix(')'))
                && let Some((compiled, mapped)) = directives::pair(args)
            {
                v = if preview { mapped } else { compiled };
            } else if v.starts_with('/')
                && let Some((path, key)) = v.rsplit_once("::")
                && ident(key)
            {
                v = self.inherited(path.trim_end_matches('/'), key)?;
            } else {
                break;
            }
        }
        Some(v.trim_matches(['"', '\'']))
    }
    pub fn tile(&self) -> u32 {
        self.value(&Atom::new("/world"), "icon_size")
            .and_then(|v| v.parse().ok())
            .filter(|v| (1..=512).contains(v))
            .unwrap_or(32)
    }
}
fn ident(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
pub fn candidates(map: &Path) -> Vec<PathBuf> {
    for dir in map.ancestors().skip(1) {
        if let Ok(entries) = fs::read_dir(dir) {
            let mut v: Vec<_> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("dme")))
                .collect();
            if !v.is_empty() {
                v.sort();
                return v;
            }
        }
    }
    vec![]
}
