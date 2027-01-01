use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StackEdit {
    Delete,
    Duplicate,
    Replace,
    Reset,
    Top,
    Bottom,
}

pub fn edit_stack(
    stack: &Stack,
    index: usize,
    edit: StackEdit,
    brush: Option<&Atom>,
    locks: &Locks,
) -> Option<(Stack, usize)> {
    let atom = stack.get(index)?;
    if locks.protects(atom) {
        return None;
    }
    let movable = |a: &Atom| matches!(a.kind(), "obj" | "mob");
    let mut result = stack.to_vec();
    let mut target = index;
    match edit {
        StackEdit::Replace => {
            let brush = brush?;
            if locks.protects(brush)
                || !(brush.kind() == atom.kind() || movable(brush) && movable(atom))
            {
                return None;
            }
            result[index] = brush.clone();
        }
        StackEdit::Reset => result[index] = Atom::new(atom.path.clone()),
        _ if !movable(atom) => return None,
        StackEdit::Delete => {
            result.remove(index);
            target = index.min(result.len().saturating_sub(1));
        }
        StackEdit::Duplicate => {
            target += 1;
            result.insert(target, atom.clone());
        }
        StackEdit::Top | StackEdit::Bottom => {
            let up = edit == StackEdit::Top;
            while let Some(next) = target.checked_add_signed(if up { 1 } else { -1 }) {
                let Some(other) = result.get(next) else { break };
                if !movable(other) || locks.protects(other) {
                    break;
                }
                result.swap(target, next);
                target = next;
            }
        }
    }
    (result.as_slice() != stack.as_ref()).then(|| (result.into(), target))
}
#[test]
fn targeted_edits_keep_ground_and_locks() {
    let a = Atom::new("/obj/a");
    let b = Atom::new("/obj/b");
    let ground = Atom::new("/turf");
    let stack = Stack::from([a.clone(), b.clone(), ground.clone(), Atom::new("/area")]);
    let locked = Locks(vec!["/obj/b".into()]);
    assert!(edit_stack(&stack, 1, StackEdit::Delete, None, &locked).is_none());
    assert!(edit_stack(&stack, 0, StackEdit::Top, None, &locked).is_none());
    assert!(edit_stack(&stack, 2, StackEdit::Delete, None, &locked).is_none());
    assert!(edit_stack(&stack, 0, StackEdit::Replace, Some(&ground), &locked).is_none());
    let (out, i) = edit_stack(&stack, 0, StackEdit::Top, None, &Locks::default()).unwrap();
    assert_eq!(i, 1);
    assert_eq!(&out[..2], &[b, a]);
    assert_eq!(&out[2..], &stack[2..]);
}
