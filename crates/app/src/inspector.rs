use super::*;
use howling_ui::{Detail, Inspector};
pub(super) struct Summary {
    revision: u64,
    selection: howling_tools::Selection,
    target: (Pos, usize),
    key: String,
    count: usize,
    mixed: bool,
}
pub(super) fn summarize(tab: &mut Tab, ins: &Inspector) {
    let (true, Some(selection), Some(target)) = (ins.multiple, tab.gesture.selection, ins.target)
    else {
        tab.summary = None;
        return;
    };
    let revision = tab.doc.revision();
    if tab.summary.as_ref().is_some_and(|s| {
        s.revision == revision && s.selection == selection && s.target == target && s.key == ins.key
    }) {
        return;
    }
    let map = tab.doc.map();
    let Some(atom) = map.get(target.0).and_then(|s| s.get(target.1)) else {
        tab.summary = None;
        return;
    };
    let mut count = 0;
    let mut mixed = false;
    let mut first = None;
    for q in selection.positions() {
        if let Some(s) = map.get(q) {
            for a in s.iter().filter(|a| a.path == atom.path) {
                count += 1;
                let v = a.get(&ins.key);
                mixed |= *first.get_or_insert(v) != v;
            }
        }
    }
    tab.summary = Some(Summary {
        revision,
        selection,
        target,
        key: ins.key.clone(),
        count,
        mixed,
    });
}
pub fn detail<'a>(tab: &'a Tab, ins: &Inspector) -> Option<Detail<'a>> {
    let (p, idx) = ins.target?;
    let atom = tab.doc.map().get(p)?.get(idx)?;
    let original = tab
        .doc
        .baseline()
        .get(p)
        .and_then(|s| s.get(idx))
        .filter(|a| a.path == atom.path)
        .and_then(|a| a.get(&ins.key));
    let (count, mixed) = tab
        .summary
        .as_ref()
        .map_or((0, false), |s| (s.count, s.mixed));
    Some(Detail {
        original,
        inherited: tab.env.inherited(&atom.path, &ins.key),
        unknown: !tab.env.types.is_empty() && !tab.env.types.contains_key(&*atom.path),
        error: tab.atlas.errors.get(atom).map(String::as_str),
        count,
        mixed,
    })
}
impl App {
    pub(super) fn edit_override(&mut self, ctx: &egui::Context, value: Option<String>) {
        let t = &mut self.tabs[self.active];
        let ins = &self.panels.inspector;
        let lang = self.panels.lang;
        let Some(target) = ins.target else { return };
        if ins.stack.as_ref() != t.doc.map().get(target.0) {
            self.status = lang.message(howling_localization::Key::Stale).into();
            return;
        }
        let key = ins.key.trim().to_owned();
        let value = value.map(|v| v.trim().to_owned());
        if !howling_formats::valid_override(&key, value.as_deref().unwrap_or("0")) {
            self.status = lang.message(howling_localization::Key::Expression).into();
            return;
        }
        if ins.multiple {
            let Some(region) = t.gesture.selection else {
                self.status = lang.message(howling_localization::Key::Selection).into();
                return;
            };
            if self.busy {
                self.status = lang
                    .text(
                        "Дождитесь окончания операции",
                        "Wait for the current operation",
                    )
                    .into();
                return;
            }
            let draft = t.doc.draft();
            let id = t.id;
            let progress = Arc::new(loading::Progress::default());
            progress.edit(0);
            self.progress = Some(progress.clone());
            self.busy = true;
            self.job(ctx, move || {
                let Some(writes) = howling_tools::variable(
                    draft.map(),
                    target,
                    Some(region),
                    &key,
                    value.as_deref(),
                    |n| progress.edit(n),
                ) else {
                    return Message::Notice(String::new());
                };
                match draft.prepare(writes) {
                    Ok(prepared) => Message::Prepared(id, prepared),
                    Err(e) => Message::Failed(e.into()),
                }
            });
        } else if let Some(writes) =
            howling_tools::variable(t.doc.map(), target, None, &key, value.as_deref(), |_| true)
        {
            self.status = t
                .doc
                .commit(t.doc.revision(), writes)
                .err()
                .map(|e| diagnostics::describe(lang, &e))
                .unwrap_or_default();
        }
        ctx.request_repaint();
    }
}
fn field_target(tab: &Tab, panels: &Panels) -> Option<howling_ui::FieldTarget> {
    let selected = panels.inspector.target;
    if let Some((pos, idx)) = selected
        && (!panels.variables.brush || panels.brush.is_empty())
    {
        let stack = tab.doc.map().get(pos)?;
        return Some(howling_ui::FieldTarget {
            document: tab.id,
            atom: stack.get(idx)?.clone(),
            instance: Some((pos, idx, stack.clone())),
        });
    }
    if panels.brush.is_empty() {
        return None;
    }
    Some(howling_ui::FieldTarget {
        document: tab.id,
        atom: panels
            .sample
            .clone()
            .unwrap_or_else(|| Atom::new(panels.brush.as_str())),
        instance: None,
    })
}

pub(super) fn sync_fields(tab: &Tab, panels: &mut Panels) {
    if !panels.variables.open {
        return;
    }
    let target = field_target(tab, panels);
    panels.variables.has_brush = !panels.brush.is_empty();
    panels.variables.has_instance = panels.inspector.target.is_some();
    if panels.variables.target != target {
        let mut fields = target
            .as_ref()
            .map(|t| {
                if t.instance.is_some() {
                    panels.inspector.fields.clone()
                } else {
                    tab.env.variables(&t.atom)
                }
            })
            .unwrap_or_default();
        if target.is_some() {
            for name in [
                "name",
                "desc",
                "dir",
                "icon",
                "icon_state",
                "pixel_x",
                "pixel_y",
                "color",
                "alpha",
                "layer",
                "plane",
            ] {
                fields.entry(name.into()).or_default();
            }
        }
        panels.variables.bind(target, fields);
    }
}
impl App {
    pub(super) fn set_field(
        &mut self,
        ctx: &egui::Context,
        target: howling_ui::FieldTarget,
        key: String,
        value: Option<String>,
    ) {
        let t = &mut self.tabs[self.active];
        let lang = self.panels.lang;
        let key = key.trim();
        let value = value.as_deref().map(str::trim);
        self.panels.variables.error.clear();
        if field_target(t, &self.panels).as_ref() != Some(&target) {
            self.panels.variables.error = lang.message(howling_localization::Key::Stale).into();
            return;
        }
        if !howling_formats::valid_override(key, value.unwrap_or("0")) {
            self.panels.variables.error =
                lang.message(howling_localization::Key::Expression).into();
            return;
        }
        if let Some((pos, idx, _)) = target.instance {
            let Some(writes) =
                howling_tools::variable(t.doc.map(), (pos, idx), None, key, value, |_| true)
            else {
                return;
            };
            if let Err(e) = t.doc.commit(t.doc.revision(), writes) {
                self.panels.variables.error = diagnostics::describe(lang, &e);
            }
        } else {
            let mut a = target.atom;
            a.set(key, value);
            self.panels.sample = Some(a);
            t.gesture.cancel();
        }
        ctx.request_repaint();
    }
}
