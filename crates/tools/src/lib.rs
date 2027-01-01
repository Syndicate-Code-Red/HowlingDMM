mod stack;
pub use stack::*;
mod variable;
use howling_core::*;
use howling_editor::Locks;
pub use variable::variable;
mod gesture;
mod room;
mod structure;
pub use gesture::*;
pub use room::*;
pub use structure::*;
pub fn paint(stack: &Stack, brush: &Atom, locks: &Locks) -> Stack {
    if locks.protects(brush) {
        return stack.clone();
    }
    let mut items = stack.to_vec();
    let kind = brush.kind();
    if matches!(kind, "area" | "turf")
        && let Some(item) = items.iter_mut().find(|a| a.kind() == kind)
    {
        if !locks.protects(item) {
            *item = brush.clone()
        }
    } else {
        let at = items
            .iter()
            .position(|a| a.kind() == "area" || (kind != "area" && a.kind() == "turf"))
            .unwrap_or(items.len());
        items.insert(at, brush.clone())
    }
    items.into()
}
pub fn line(start: Pos, end: Pos) -> Vec<Pos> {
    let dx = end.x as i64 - start.x as i64;
    let dy = end.y as i64 - start.y as i64;
    let steps = dx.abs().max(dy.abs());
    let n = steps.max(1);
    (0..=steps)
        .map(|i| {
            Pos::new(
                (start.x as i64 + dx * i / n) as u32,
                (start.y as i64 + dy * i / n) as u32,
                start.z,
            )
        })
        .collect()
}
