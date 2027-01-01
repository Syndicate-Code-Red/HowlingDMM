use super::*;
use howling_search::{Hit, Objects};
use howling_ui::{Mode, Request, Row};
use howling_validation::{Issue, Rules, Validator};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default, Clone, Copy)]
pub enum Scope {
    #[default]
    All,
    Level(u32),
    Region(howling_tools::Selection),
}
impl Scope {
    pub(super) fn matches(self, t: &Tab) -> bool {
        match self {
            Self::All => true,
            Self::Level(z) => t.cam.z == z,
            Self::Region(s) => t.gesture.selection == Some(s),
        }
    }
}
pub struct Replacement {
    pub id: usize,
    pub revision: u64,
    pub req: Request,
    pub path: String,
    pub excluded: BTreeSet<usize>,
    pub prepared: howling_editor::Prepared,
}
#[derive(Default)]
pub struct Report {
    pub scope: Scope,
    pub hits: Arc<[Hit]>,
    pub highlights: overlay::Highlights,
    pub objects: Option<Arc<Objects>>,
    pub sides: Option<(Map, Map, Document)>,
    pub candidates: std::collections::HashSet<Atom>,
    pub rows: Vec<Row>,
    pub automatic: BTreeMap<Pos, Stack>,
    pub decisions: BTreeSet<usize>,
    pub preview: Option<Box<Replacement>>,
}
fn load(path: PathBuf) -> Result<Map, diagnostics::Failure> {
    Ok(Source::read(std::fs::read(path)?)?.map)
}
impl App {
    pub fn scan(&mut self, ctx: &egui::Context, req: Request) {
        if self.busy {
            return;
        }
        let i = self.active;
        let tab = &self.tabs[i];
        let lang = self.panels.lang;
        let snap = tab.doc.snapshot();
        let cached = tab
            .objects
            .as_ref()
            .filter(|(rev, _)| *rev == snap.revision)
            .map(|(_, index)| index.clone());
        let baseline = tab.doc.baseline().clone();
        let env = tab.env.clone();
        let errors = tab.atlas.errors.clone();
        let z = tab.cam.z;
        let size = snap.map.size();
        let id = tab.id;
        let (min, max, scope) = match req.scope {
            1 if req.mode != Mode::Merge => (
                Pos::new(1, 1, z),
                Pos::new(size.x, size.y, z),
                Scope::Level(z),
            ),
            2 if req.mode != Mode::Merge => {
                let Some(s) = tab.gesture.selection else {
                    self.status = lang
                        .text("Сначала выделите область", "Select a region first")
                        .into();
                    return;
                };
                (s.min, s.max, Scope::Region(s))
            }
            _ => (Pos::new(1, 1, 1), size, Scope::All),
        };
        let pick = |title, key| {
            if cfg!(feature = "gui-test")
                && let Some(path) = std::env::var_os(key)
            {
                return Some(PathBuf::from(path));
            }

            rfd::FileDialog::new()
                .set_title(title)
                .add_filter("DMM", &["dmm"])
                .pick_file()
        };
        let paths = if req.mode == Mode::Merge {
            let Some(base) = pick(lang.text("Базовая карта", "Base map"), "HOWLING_TEST_BASE")
            else {
                return;
            };
            let Some(theirs) = pick(
                lang.text("Вторая версия", "Their version"),
                "HOWLING_TEST_THEIRS",
            ) else {
                return;
            };
            Some((base, theirs))
        } else {
            None
        };
        self.busy = true;
        let progress = Arc::new(loading::Progress::default());
        progress.enter(6);
        self.progress = Some(progress.clone());
        self.status = lang.text("Анализ…", "Analyzing…").into();
        self.job(ctx, move || {
            if progress.cancelled() {
                return Message::Notice(String::new());
            }
            let map = &snap.map;
            let mut result = Report {
                scope,
                ..Default::default()
            };
            let matches = |p: Pos| max.contains(p) && p.x >= min.x && p.y >= min.y && p.z >= min.z;
            let row = |pos, index, title| {
                let stack = map.get(pos).cloned().unwrap_or_default();
                Row {
                    pos,
                    index,
                    title,
                    before: stack.clone(),
                    after: stack,
                    base: None,
                }
            };
            match req.mode {
                Mode::Cleanup => {
                    let clean: std::collections::HashMap<_, _> = map
                        .stacks()
                        .filter_map(|(id, s)| howling_validation::clean(s, &env).map(|v| (id, v)))
                        .collect();
                    for pos in map.size().positions().filter(|p| matches(*p)) {
                        if !progress.tick() {
                            return Message::Notice(String::new());
                        }
                        if let Some(after) = map.id(pos).and_then(|id| clean.get(&id)) {
                            let mut entry = row(
                                pos,
                                0,
                                lang.text("Лишние значения", "Redundant overrides").into(),
                            );
                            entry.after = after.clone();
                            result.rows.push(entry)
                        }
                    }
                }
                Mode::Find => {
                    let index = cached.unwrap_or_else(|| Arc::new(Objects::build(map, &env)));
                    result.objects = Some(index.clone());
                    let mut hits = index.query(&req.text, req.exact, min, max);
                    if let Some(variant) = &req.variant {
                        hits.retain(|h| {
                            map.get(h.pos).and_then(|s| s.get(h.index)) == Some(variant)
                        });
                    }
                    result.hits = hits.into();
                    for hit in result.hits.iter() {
                        if !progress.tick() {
                            return Message::Notice(String::new());
                        }
                        let title = map.get(hit.pos).unwrap()[hit.index].path.to_string();
                        result.rows.push(row(hit.pos, hit.index, title))
                    }
                }
                Mode::Changes => {
                    for change in howling_diff::compare(&baseline, map) {
                        if !progress.tick() {
                            return Message::Notice(String::new());
                        }
                        let (kind, title) = match howling_diff::kind(&change.before, &change.after)
                        {
                            howling_diff::Kind::Added => (1, lang.text("+ Добавлено", "+ Added")),
                            howling_diff::Kind::Removed => (2, lang.text("− Удалено", "− Removed")),
                            howling_diff::Kind::Modified => {
                                (3, lang.text("~ Изменено", "~ Modified"))
                            }
                        };
                        if (matches(change.pos) || req.scope == 0)
                            && (req.filter == 0 || req.filter == kind)
                        {
                            result.rows.push(Row {
                                pos: change.pos,
                                index: 0,
                                title: title.into(),
                                before: change.before,
                                after: change.after,
                                base: None,
                            })
                        }
                    }
                }
                Mode::Check => {
                    let [types, frames, cell, duplicates] = req.rules;
                    for item in Validator::build(
                        map,
                        &env,
                        &errors,
                        &Rules {
                            types,
                            frames,
                            cell,
                            duplicates,
                        },
                    )
                    .check(map)
                    {
                        if !progress.tick() {
                            return Message::Notice(String::new());
                        }
                        if !matches(item.pos) {
                            continue;
                        }
                        let title = match item.issue {
                            Issue::Duplicate => {
                                lang.text("? Возможный дубликат", "? Possible duplicate")
                            }
                            Issue::MissingType => lang.text("! Неизвестный тип", "! Unknown type"),
                            Issue::MissingFrame => lang.text("! Не найден кадр", "! Missing frame"),
                            Issue::InvalidCell => lang.text("! Неверная клетка", "! Invalid cell"),
                        };
                        result.rows.push(row(item.pos, item.index, title.into()))
                    }
                }
                Mode::Merge => {
                    let (a, b) = paths.unwrap();
                    let (base, theirs) = match (load(a), load(b)) {
                        (Ok(a), Ok(b)) => (a, b),
                        (Err(e), _) | (_, Err(e)) => return Message::Failed(e),
                    };
                    let merged = match howling_diff::merge(&base, map, &theirs) {
                        Ok(v) => v,
                        Err(Fault::Size(_)) => {
                            return Message::Notice(
                                lang.message(howling_localization::Key::MergeSize).into(),
                            );
                        }
                        Err(e) => return Message::Failed(e.into()),
                    };
                    result.automatic = merged.automatic;
                    let mut combined = Document::new(map.clone());
                    combined.limit = 0;
                    if let Err(e) = combined.commit(0, result.automatic.clone()) {
                        return Message::Failed(e.into());
                    }
                    for side in [&base, &theirs, combined.map()] {
                        for (_, stack) in side.stacks() {
                            result.candidates.extend(stack.iter().cloned());
                        }
                    }
                    result.sides = Some((base, theirs, combined));
                    for c in merged.conflicts {
                        result.rows.push(Row {
                            pos: c.pos,
                            index: 0,
                            title: lang.text("Конфликт", "Conflict").into(),
                            before: c.ours,
                            after: c.theirs,
                            base: Some(c.base),
                        })
                    }
                }
            }
            result.highlights = overlay::Highlights::build(
                result
                    .rows
                    .iter()
                    .map(|r| r.pos)
                    .chain(result.automatic.keys().copied()),
            );
            Message::Report(id, snap.revision, req, Box::new(result))
        });
    }
    pub fn review_action(&mut self, ctx: &egui::Context, a: Action) {
        let r = &mut self.panels.review;
        let i = self.active;
        let t = &mut self.tabs[i];
        let lang = self.panels.lang;
        if !r.ready
            || r.owner != i
            || r.revision != t.doc.revision()
            || !self.report.scope.matches(t)
        {
            return;
        }
        let mut writes = BTreeMap::new();
        match a {
            Action::Clean => {
                for (j, row) in r.rows.iter().enumerate() {
                    if !r.excluded.contains(&j) {
                        writes.insert(row.pos, row.after.clone());
                    }
                }
            }
            Action::Side(which) => {
                self.panels.inspector = Default::default();
                let Some((base, theirs, combined)) = &self.report.sides else {
                    return;
                };
                t.comparison = match which {
                    1 => Some(base.clone()),
                    2 => Some(theirs.clone()),
                    3 => Some(combined.map().clone()),
                    _ => None,
                };
                t.gesture.cancel();
                t.comparison_revision += 1;
                return;
            }
            Action::Revert(j) => {
                if let Some(row) = r.rows.get(j) {
                    if row.before.is_empty() || !t.doc.map().size().contains(row.pos) {
                        self.status = lang
                            .text(
                                "Для изменения размеров используйте отмену",
                                "Undo the resize first",
                            )
                            .into();
                        return;
                    }
                    writes.insert(row.pos, row.before.clone());
                }
            }
            Action::Replace | Action::Preview => {
                let path = r.operation();
                if !r.deleting && (!t.env.types.contains_key(path) || !path.starts_with('/')) {
                    self.status = lang
                        .text("Выберите существующий тип", "Choose an existing type")
                        .into();
                    return;
                }
                if self.busy || r.req.mode != Mode::Find {
                    return;
                }
                if matches!(a, Action::Preview) {
                    let id = t.id;
                    let revision = r.revision;
                    let req = r.req.clone();
                    let draft = t.doc.draft();
                    let excluded = r.excluded.clone();
                    let path = path.to_owned();
                    let all = self.report.hits.clone();
                    self.report.preview = None;
                    self.busy = true;
                    let progress = Arc::new(loading::Progress::default());
                    progress.edit(all.len());
                    self.progress = Some(progress.clone());
                    self.job(ctx, move || {
                        let hits = all
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| !excluded.contains(i))
                            .map(|(_, h)| *h)
                            .collect::<Vec<_>>();
                        let writes = if path.is_empty() {
                            howling_search::removal(draft.map(), &hits)
                        } else {
                            howling_search::replacement(draft.map(), &hits, &path)
                        };
                        if progress.cancelled() {
                            return Message::Notice(String::new());
                        }
                        match draft.prepare(writes) {
                            Ok(prepared) => Message::Replacement(Box::new(Replacement {
                                id,
                                revision,
                                req,
                                path,
                                excluded,
                                prepared,
                            })),
                            Err(e) => Message::Failed(e.into()),
                        }
                    });
                    return;
                }
                let Some(preview) = self.report.preview.take().filter(|p| {
                    p.path == path
                        && p.excluded == r.excluded
                        && p.req == r.req
                        && p.id == t.id
                        && p.revision == r.revision
                }) else {
                    self.status = lang
                        .text(
                            "Сначала проверьте предпросмотр",
                            "Preview the changes first",
                        )
                        .into();
                    return;
                };
                match t.doc.accept(preview.prepared) {
                    Ok(changes) => {
                        for change in changes.iter() {
                            for a in change.after.iter() {
                                if !t.atlas.sprites.contains_key(a) {
                                    t.missing.insert(a.clone());
                                }
                            }
                        }
                        r.clear();
                        ctx.request_repaint();
                    }
                    Err(e) => self.status = diagnostics::describe(lang, &e),
                }
                return;
            }
            Action::Resolve(theirs) => {
                if let Some(row) = r.rows.get_mut(r.current) {
                    let Some((_, _, combined)) = &mut self.report.sides else {
                        return;
                    };
                    let value = if theirs {
                        row.after.clone()
                    } else {
                        row.before.clone()
                    };
                    if let Err(e) = combined.commit(combined.revision(), [(row.pos, value)].into())
                    {
                        self.status = diagnostics::describe(lang, &e);
                        return;
                    }
                    self.report.decisions.insert(r.current);
                    if theirs {
                        self.report.automatic.insert(row.pos, row.after.clone());
                        row.title = lang.text("Вторая", "Theirs").into()
                    } else {
                        self.report.automatic.remove(&row.pos);
                        row.title = lang.text("Наша", "Ours").into()
                    }
                }
                r.side = 3;
                self.review_action(ctx, Action::Side(3));
                return;
            }
            Action::MergeCopy => {
                if self.busy || self.report.decisions.len() != r.rows.len() {
                    self.status = lang
                        .text("Разрешите все конфликты", "Resolve all conflicts")
                        .into();
                    return;
                }
                let output = if cfg!(feature = "gui-test") {
                    std::env::var_os("HOWLING_TEST_COPY").map(PathBuf::from)
                } else {
                    None
                };
                let Some(path) = output.or_else(|| {
                    rfd::FileDialog::new()
                        .add_filter("DMM", &["dmm"])
                        .save_file()
                }) else {
                    return;
                };
                let mut doc = Document::new(t.doc.snapshot().map);
                doc.locks.0 = t.doc.locks.0.clone();
                let source = t.source.clone();
                let edits = self.report.automatic.clone();
                let project = t.dme.clone();
                self.busy = true;
                self.job(ctx, move || {
                    if let Err(e) = doc.commit(0, edits) {
                        return Message::Failed(e.into());
                    }
                    match howling_persistence::save_copy(&path, &source, doc.map()) {
                        Ok(_) => Message::Created(path, project),
                        Err(e) => Message::Failed(e.into()),
                    }
                });
                return;
            }
            _ => return,
        }
        if writes.len() >= 128 {
            self.action(ctx, Action::Stroke(writes));
            return;
        }
        match t.doc.commit(r.revision, writes) {
            Err(e) => self.status = diagnostics::describe(self.panels.lang, &e),
            Ok(changes) => {
                for c in changes.iter() {
                    for atom in c.after.iter() {
                        if !t.atlas.sprites.contains_key(atom) {
                            t.missing.insert(atom.clone());
                        }
                    }
                }
                self.status.clear();
                r.clear();
                ctx.request_repaint();
            }
        }
    }
}
