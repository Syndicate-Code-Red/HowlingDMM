use super::*;
use std::collections::{BTreeMap, HashSet};
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tool {
    #[default]
    Pencil,
    Erase,
    Pick,
    Line,
    Rect,
    Fill,
    Select,
    Paste,
    BoxFill,
    BoxReplace,
    PaintReplace,
    BorderReplace,
    Move,
    Replace,
    Clear,
}
#[derive(Default)]
pub struct Gesture {
    pub grab_offset: Option<[i64; 2]>,
    pub preferred: Option<(Pos, usize)>,
    pub nudge: u8,
    pub drag_tool: Option<Tool>,
    pub offset_origin: Option<[f32; 2]>,
    pub region: Option<(Selection, Room, Pos)>,
    pub writes: BTreeMap<Pos, Stack>,
    pub start: Option<Pos>,
    pub last: Option<Pos>,
    pub selection: Option<Selection>,
    previous: Option<Option<Selection>>,
    pub moving: Option<Selection>,
    pub outside: Vec<Pos>,
}
fn editable(
    stack: &Stack,
    p: Pos,
    preferred: Option<(Pos, usize)>,
    locks: &Locks,
) -> Option<usize> {
    let allowed = |a: &Atom| matches!(a.kind(), "obj" | "mob") && !locks.protects(a);
    if let Some((q, index)) = preferred
        && q == p
    {
        return stack.get(index).filter(|a| allowed(a)).map(|_| index);
    }
    stack.iter().rposition(allowed)
}
impl Gesture {
    pub fn cancel(&mut self) {
        if let Some(sel) = self.previous.take() {
            self.selection = sel
        }
        self.moving = None;
        self.finish();
    }
    pub fn finish(&mut self) {
        self.previous = None;
        self.grab_offset = None;
        self.preferred = None;
        self.drag_tool = None;
        self.offset_origin = None;
        self.region = None;
        self.writes.clear();
        self.start = None;
        self.last = None;
        self.outside.clear()
    }
    pub fn drag_region(&mut self, map: &Map, p: Pos, locks: &Locks) -> bool {
        if self.start.is_none()
            && let Some(s) = self.selection
            && p.z == s.min.z
            && p.x >= s.min.x
            && p.x <= s.max.x
            && p.y >= s.min.y
            && p.y <= s.max.y
        {
            self.previous = Some(self.selection);
            self.start = Some(p);
            self.region = Some((s, Room::copy(map, s), p));
        }
        let Some((from, room, anchor)) = &self.region else {
            return false;
        };
        if self.last.replace(p) == Some(p) {
            return true;
        }
        let at = Pos::new(
            p.x.saturating_sub(anchor.x - from.min.x),
            p.y.saturating_sub(anchor.y - from.min.y),
            p.z,
        );
        if at.x == 0 || at.y == 0 {
            self.outside = vec![at];
            self.writes.clear();
            return true;
        }
        (self.writes, self.outside) = room.relocate(map, *from, at, locks);
        if self.outside.is_empty() {
            self.selection = Some(Selection::new(
                at,
                Pos::new(at.x + room.width - 1, at.y + room.height - 1, at.z),
            ));
        }
        true
    }
    pub fn move_object(
        &mut self,
        map: &Map,
        p: Pos,
        locks: &Locks,
        offset: Option<[i32; 2]>,
        value: impl Fn(&Atom, &str) -> Option<String>,
    ) {
        let start = *self.start.get_or_insert(p);
        self.writes.clear();
        let Some(src) = map.get(start) else { return };
        let Some(i) = editable(src, start, self.preferred, locks) else {
            return;
        };
        let mut items = src.to_vec();
        if let Some(delta) = offset {
            let axes = match self.nudge {
                1 => ["step_x", "step_y"],
                2 => ["pixel_w", "pixel_z"],
                _ => ["pixel_x", "pixel_y"],
            };
            for (key, change) in axes.into_iter().zip(delta) {
                if change == 0 {
                    continue;
                }
                let Some(n) = value(&items[i], key)
                    .as_deref()
                    .unwrap_or("0")
                    .parse::<i32>()
                    .ok()
                    .and_then(|n| n.checked_add(change))
                else {
                    return;
                };
                items[i].set(key, Some(&n.to_string()));
            }
        } else {
            if start == p {
                return;
            }
            let Some(dest) = map.get(p) else { return };
            self.writes.insert(p, paint(dest, &items.remove(i), locks));
        }
        self.writes.insert(start, items.into());
    }
    pub fn erase(&mut self, map: &Map, locks: &Locks, defaults: &Stack, p: Pos, all: bool) {
        self.start.get_or_insert(p);
        let last = self.last.replace(p);
        if last == Some(p) {
            return;
        }
        for pos in line(last.unwrap_or(p), p) {
            if self.writes.contains_key(&pos) {
                continue;
            }
            let Some(stack) = map.get(pos) else { continue };
            let next = if all {
                clear_with(stack, locks, defaults)
            } else {
                let Some(i) = erase_target(stack, pos, self.preferred, locks) else {
                    continue;
                };
                let mut next = stack.to_vec();
                if let Some(base) = defaults.iter().find(|a| a.kind() == stack[i].kind()) {
                    if locks.protects(base) {
                        continue;
                    }
                    next[i] = base.clone();
                } else {
                    next.remove(i);
                }
                next.into()
            };
            if &next != stack {
                self.writes.insert(pos, next);
            }
        }
    }
    pub fn drag(&mut self, map: &Map, locks: &Locks, tool: Tool, brush: &Atom, p: Pos) {
        if matches!(tool, Tool::Erase | Tool::Clear) {
            return self.erase(map, locks, &empty_cell(), p, tool == Tool::Clear);
        }
        if tool == Tool::Select && self.start.is_none() {
            self.previous = Some(self.selection)
        }
        let a = *self.start.get_or_insert(p);
        let last = self.last.replace(p);
        if last == Some(p) {
            return;
        }
        if matches!(
            tool,
            Tool::Line | Tool::Rect | Tool::BoxFill | Tool::BoxReplace | Tool::BorderReplace
        ) {
            self.writes.clear()
        }
        let draw = |pos: Pos| {
            if let Some(stack) = map.get(pos) {
                let new = if matches!(
                    tool,
                    Tool::PaintReplace | Tool::Replace | Tool::BoxReplace | Tool::BorderReplace
                ) {
                    let mut v = stack.to_vec();
                    if !locks.protects(brush) {
                        if matches!(brush.kind(), "area" | "turf") {
                            v = paint(stack, brush, locks).to_vec();
                        } else if let Some(i) = editable(stack, pos, self.preferred, locks) {
                            v[i] = brush.clone();
                        }
                    }
                    if tool != Tool::Replace
                        && !v.iter().any(|a| matches!(a.kind(), "obj" | "mob"))
                        && matches!(brush.kind(), "obj" | "mob")
                    {
                        paint(stack, brush, locks)
                    } else {
                        v.into()
                    }
                } else {
                    paint(stack, brush, locks)
                };
                if &new != stack {
                    self.writes.insert(pos, new);
                }
            }
        };
        match tool {
            Tool::BoxFill | Tool::BoxReplace => Selection::new(a, p).positions().for_each(draw),
            Tool::Pencil | Tool::PaintReplace | Tool::Replace => {
                line(last.unwrap_or(p), p).into_iter().for_each(draw)
            }
            Tool::Line => line(a, p).into_iter().for_each(draw),
            Tool::Rect | Tool::BorderReplace => Selection::new(a, p).border().for_each(draw),
            Tool::Fill if last.is_none() => {
                self.writes = fill(map, locks, brush, p, |_| true).unwrap_or_default()
            }
            Tool::Select => self.selection = Some(Selection::new(a, p)),
            _ => {}
        }
    }
}
pub fn erase_target(
    stack: &Stack,
    pos: Pos,
    preferred: Option<(Pos, usize)>,
    locks: &Locks,
) -> Option<usize> {
    editable(stack, pos, preferred, locks).or_else(|| {
        ["turf", "area"].into_iter().find_map(|kind| {
            stack
                .iter()
                .position(|a| a.kind() == kind && !locks.protects(a))
        })
    })
}
pub fn cleared(stack: &Stack, locks: &Locks) -> Stack {
    clear_with(stack, locks, &empty_cell())
}
pub fn clear_with(stack: &Stack, locks: &Locks, defaults: &Stack) -> Stack {
    let mut result: Vec<_> = stack
        .iter()
        .filter(|a| {
            locks.protects(a)
                || defaults
                    .iter()
                    .any(|base| a.kind() == base.kind() && locks.protects(base))
        })
        .cloned()
        .collect();
    for a in defaults.iter() {
        if !result.iter().any(|b| b.kind() == a.kind()) {
            let i = result
                .iter()
                .position(|b| b.kind() == "area")
                .unwrap_or(result.len());
            result.insert(i, a.clone());
        }
    }
    result.into()
}
pub fn fill(
    map: &Map,
    locks: &Locks,
    brush: &Atom,
    p: Pos,
    mut progress: impl FnMut(usize) -> bool,
) -> Option<BTreeMap<Pos, Stack>> {
    let source = map.get(p)?;
    let target = map.id(p)?;
    let after = paint(source, brush, locks);
    let mut edits = BTreeMap::new();
    if &after == source {
        return Some(edits);
    }
    let mut pending = vec![p];
    let mut visited = HashSet::from([p]);
    while let Some(q) = pending.pop() {
        if edits.len().is_multiple_of(1024) && !progress(edits.len()) {
            return None;
        }
        edits.insert(q, after.clone());
        for (x, y) in [
            (q.x - 1, q.y),
            (q.x + 1, q.y),
            (q.x, q.y - 1),
            (q.x, q.y + 1),
        ] {
            let next = Pos::new(x, y, q.z);
            if map.id(next) == Some(target) && visited.insert(next) {
                pending.push(next)
            }
        }
    }
    Some(edits)
}
#[test]
fn cancel_fill_and_respect_locks() {
    let p = Pos::new(1, 1, 1);
    let map = Map::new(Pos::new(40, 40, 2), Stack::default()).unwrap();
    let brush = Atom::new("/obj/door");
    assert!(fill(&map, &Locks::default(), &brush, p, |count| count < 1024).is_none());
    assert_eq!(
        fill(&map, &Locks::default(), &brush, p, |_| true)
            .unwrap()
            .len(),
        1600
    );
    assert!(
        fill(&map, &Locks(vec!["/obj".into()]), &brush, p, |_| true)
            .unwrap()
            .is_empty()
    );
}
#[test]
fn drag_moves_visible_objects_and_keeps_offsets() {
    let p = Pos::new(1, 1, 1);
    let q = Pos::new(2, 1, 1);
    let mut map = Map::new(q, empty_cell()).unwrap();
    let mut a = Atom::new("/obj/seat");
    a.set("pixel_x", Some("4"));
    map.set(
        p,
        Stack::from([
            a,
            Atom::new("/obj/locked"),
            Atom::new("/turf"),
            Atom::new("/area"),
        ]),
    )
    .unwrap();
    let locks = Locks(vec!["/obj/locked".into()]);
    let mut g = Gesture::default();
    g.move_object(&map, p, &locks, Some([3, -5]), |a, k| {
        a.get(k).map(str::to_owned)
    });
    assert_eq!(g.writes[&p][0].get("pixel_x"), Some("7"));
    assert_eq!(g.writes[&p][0].get("pixel_y"), Some("-5"));
    g.move_object(&map, q, &locks, None, |_, _| None);
    assert_eq!(g.writes[&q][0].get("pixel_x"), Some("4"));
    assert_eq!(g.writes[&p][0].path.as_ref(), "/obj/locked");
    g.cancel();
    assert!(g.writes.is_empty());
}
#[test]
fn erase_uses_project_defaults_and_skips_hidden_layers() {
    let p = Pos::new(1, 1, 1);
    let cell: Stack = [
        Atom::new("/obj/seat"),
        Atom::new("/turf/wall"),
        Atom::new("/area/lobby"),
    ]
    .into();
    let map = Map::new(p, cell.clone()).unwrap();
    let base: Stack = [Atom::new("/turf/deck"), Atom::new("/area/default")].into();
    let mut g = Gesture::default();
    for (hidden, expected) in [
        (vec![], vec!["/turf/wall", "/area/lobby"]),
        (vec!["/obj"], vec!["/obj/seat", "/turf/deck", "/area/lobby"]),
        (
            vec!["/obj", "/turf"],
            vec!["/obj/seat", "/turf/wall", "/area/default"],
        ),
    ] {
        g.cancel();
        g.erase(
            &map,
            &Locks(hidden.into_iter().map(String::from).collect()),
            &base,
            p,
            false,
        );
        assert_eq!(
            g.writes[&p]
                .iter()
                .map(|a| a.path.as_ref())
                .collect::<Vec<_>>(),
            expected
        );
    }
    g.cancel();
    g.erase(
        &map,
        &Locks(vec!["/obj".into(), "/area".into(), "/turf".into()]),
        &base,
        p,
        true,
    );
    assert!(g.writes.is_empty());
    g.cancel();
    g.erase(&map, &Locks::default(), &base, p, true);
    assert_eq!(g.writes[&p], base);
}
