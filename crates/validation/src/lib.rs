use howling_core::*;
use howling_environment::Environment;
use std::collections::{HashMap, HashSet};
// Runtime expressions and interpolated strings can differ even with identical source.
fn constant(value: &str) -> bool {
    if value == "null" || value.parse::<f64>().is_ok_and(f64::is_finite) {
        return true;
    }
    ['"', '\''].into_iter().any(|q| {
        value
            .strip_prefix(q)
            .and_then(|v| v.strip_suffix(q))
            .is_some_and(|s| !s.contains([q, '[', '\\', '\r', '\n']))
    })
}
pub fn clean(stack: &Stack, env: &Environment) -> Option<Stack> {
    let mut result = stack.to_vec();
    let mut changed = false;
    for (a, original) in result.iter_mut().zip(stack.iter()) {
        for (k, v) in original.vars.iter() {
            if constant(v)
                && env.types.contains_key(&*a.path)
                && env.inherited(&a.path, k) == Some(v)
                && original.vars.iter().filter(|(key, _)| key == k).count() == 1
            {
                a.set(k, None);
                changed = true
            }
        }
    }
    changed.then(|| result.into())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Issue {
    MissingType,
    MissingFrame,
    InvalidCell,
    Duplicate,
}
#[derive(Clone)]
pub struct Problem {
    pub pos: Pos,
    pub index: usize,
    pub issue: Issue,
}
pub struct Rules {
    pub duplicates: bool,
    pub frames: bool,
    pub types: bool,
    pub cell: bool,
}
pub struct Validator {
    issues: HashMap<Id, Vec<(usize, Issue)>>,
}
impl Validator {
    pub fn build(
        map: &Map,
        env: &Environment,
        errors: &HashMap<Atom, String>,
        rules: &Rules,
    ) -> Self {
        let mut issues = HashMap::new();
        for (id, s) in map.stacks() {
            let mut list = vec![];
            let mut seen = HashSet::new();
            for (i, a) in s.iter().enumerate() {
                if rules.types && !env.types.is_empty() && !env.types.contains_key(&*a.path) {
                    list.push((i, Issue::MissingType))
                }
                if rules.frames && errors.contains_key(a) {
                    list.push((i, Issue::MissingFrame))
                }
                if rules.duplicates && !seen.insert(a) {
                    list.push((i, Issue::Duplicate))
                }
            }
            if rules.cell
                && ["turf", "area"]
                    .iter()
                    .any(|k| s.iter().filter(|a| a.kind() == *k).count() != 1)
            {
                list.push((0, Issue::InvalidCell))
            }
            if !list.is_empty() {
                issues.insert(id, list);
            }
        }
        Self { issues }
    }
    pub fn check(&self, map: &Map) -> Vec<Problem> {
        let mut result = vec![];
        for pos in map.size().positions() {
            if let Some(problems) = map.id(pos).and_then(|id| self.issues.get(&id)) {
                for &(index, issue) in problems {
                    result.push(Problem { pos, index, issue })
                }
            }
        }
        result
    }
}
