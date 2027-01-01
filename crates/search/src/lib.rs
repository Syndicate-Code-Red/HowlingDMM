use howling_core::*;
mod objects;
use howling_environment::Environment;
pub use objects::*;
use std::collections::BTreeSet;
pub struct Index(
    Vec<(String, String)>,
    std::sync::Arc<std::collections::BTreeMap<String, Vec<String>>>,
);
impl Index {
    pub fn build(env: &Environment, map: &Map) -> Self {
        let mut paths = BTreeSet::new();
        for path in env.types.keys() {
            if matches!(
                path.split('/').nth(1),
                Some("obj" | "mob" | "area" | "turf")
            ) {
                paths.insert(path.clone());
            }
        }
        for (_, stack) in map.stacks() {
            for a in stack.iter() {
                paths.insert(a.path.to_string());
            }
        }
        let mut nodes = std::collections::BTreeMap::<String, BTreeSet<String>>::new();
        for path in &paths {
            let mut child = path.as_str();
            while let Some((parent, _)) = child.rsplit_once('/') {
                if !nodes
                    .entry(parent.to_owned())
                    .or_default()
                    .insert(child.to_owned())
                {
                    break;
                }
                child = parent;
            }
        }
        Self(
            paths
                .into_iter()
                .map(|p| {
                    let a = Atom::new(p.as_str());
                    let key = format!(
                        "{} {} {}",
                        p,
                        env.value(&a, "name").unwrap_or(""),
                        env.value(&a, "name_ru").unwrap_or("")
                    )
                    .to_lowercase();
                    (p, key)
                })
                .collect(),
            std::sync::Arc::new(
                nodes
                    .into_iter()
                    .map(|(p, children)| (p, children.into_iter().collect()))
                    .collect(),
            ),
        )
    }
    pub fn children(&self) -> &std::collections::BTreeMap<String, Vec<String>> {
        &self.1
    }
    pub fn visible(&self, text: &str, expanded: &BTreeSet<String>) -> Vec<String> {
        if !text.trim().is_empty() {
            return self.find(text);
        }
        let mut paths = Vec::new();
        let mut pending = vec![String::new()];
        while let Some(current) = pending.pop() {
            if (current.is_empty() || expanded.contains(&current))
                && let Some(children) = self.children().get(&current)
            {
                pending.extend(children.iter().rev().cloned())
            }
            if !current.is_empty() {
                paths.push(current)
            }
        }
        paths
    }
    pub fn find(&self, text: &str) -> Vec<String> {
        let query = text.to_lowercase();
        let mut matches: Vec<_> = self
            .0
            .iter()
            .filter(|(_, key)| key.contains(&query))
            .collect();
        if !query.is_empty() {
            matches.sort_by_key(|(p, _)| (!p.ends_with(&query), p.len()));
        }
        matches.into_iter().map(|(p, _)| p.clone()).collect()
    }
}
