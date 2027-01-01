use super::*;
impl App {
    pub(super) fn action(&mut self, ctx: &egui::Context, a: Action) {
        if self
            .tabs
            .get(self.active)
            .is_some_and(|t| t.comparison.is_some())
            && matches!(
                a,
                Action::Save
                    | Action::Copy
                    | Action::Undo
                    | Action::Redo
                    | Action::Variable(_)
                    | Action::SetField(..)
                    | Action::Structure(_)
                    | Action::CopyRoom
                    | Action::StackEdit(..)
                    | Action::RemoveSelection(_)
                    | Action::MoveRoom
                    | Action::StoreRoom(_)
                    | Action::LoadRoom(_)
                    | Action::Slot(_)
                    | Action::ImportPrefab
                    | Action::Convert(_)
                    | Action::Export(_)
                    | Action::Inspect(..)
            )
        {
            self.status = self
                .panels
                .lang
                .text(
                    "Сравнение доступно только для просмотра",
                    "Comparison is read-only",
                )
                .into();
            return;
        }
        match &a {
            Action::Cancel => {
                if let Some(progress) = &self.progress {
                    progress.cancel();
                }
                return;
            }
            Action::ProjectMaps => {
                if let Some(path) = self
                    .tabs
                    .get(self.active)
                    .and_then(|t| t.dme.clone())
                    .or_else(|| {
                        rfd::FileDialog::new()
                            .add_filter("DME", &["dme"])
                            .pick_file()
                    })
                {
                    self.project_maps(ctx, path);
                }
                return;
            }
            Action::BrowseMaps(dme) => {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter("DMM", &["dmm"])
                    .pick_files()
                {
                    self.action(ctx, Action::OpenMaps(dme.clone(), files));
                }
                return;
            }
            Action::OpenMaps(dme, paths) => {
                let projects: Arc<[PathBuf]> = Arc::from([dme.clone()]);
                self.pending_open
                    .extend(paths.iter().map(|p| documents::Open {
                        path: p.clone(),
                        projects: projects.clone(),
                    }));
                ctx.request_repaint();
                return;
            }
            Action::Project => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("DME", &["dme"])
                    .pick_file()
                {
                    self.open(ctx, p)
                }
                return;
            }
            Action::NewDialog => {
                self.panels.dimensions = Some((true, Pos::new(32, 32, 1), [1, 1], true));
                return;
            }
            Action::Recent(path) => {
                self.open(ctx, path.clone());
                return;
            }
            _ => {}
        }
        if matches!(a, Action::New(..) | Action::Convert(..)) {
            if self.busy {
                return;
            }
            let Some(path) = rfd::FileDialog::new()
                .add_filter("DMM", &["dmm"])
                .save_file()
            else {
                return;
            };
            let project = self.tabs.get(self.active).and_then(|t| t.dme.clone());
            let existing = self.tabs.get(self.active).map(|t| t.doc.snapshot().map);
            self.busy = true;
            self.job(ctx, move || {
                let result = (|| -> Result<PathBuf, diagnostics::Failure> {
                    let (map, tgm) = match a {
                        Action::New(size, tgm) => {
                            (Map::new(size, howling_tools::empty_cell())?, tgm)
                        }
                        Action::Convert(tgm) => (existing.ok_or(Fault::Stale)?, tgm),
                        _ => unreachable!(),
                    };
                    use howling_formats::Format;
                    howling_persistence::create(
                        &path,
                        &map,
                        if tgm { Format::Tgm } else { Format::Dmm },
                    )?;
                    Ok(path)
                })();
                match result {
                    Ok(p) => Message::Created(p, project),
                    Err(e) => Message::Failed(e),
                }
            });
            return;
        }
        if matches!(a, Action::Open) {
            self.pick(ctx);
            return;
        }
        let i = self.active;
        let Some(t) = self.tabs.get_mut(i) else {
            return;
        };
        match a {
            Action::AllTabs(save) => {
                if !self.busy
                    && self
                        .tabs
                        .iter()
                        .all(|t| t.comparison.is_none() && t.pending.is_empty())
                {
                    self.all_tabs = Some(save);
                }
            }
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Action::CloseActive => self.action(ctx, Action::Close(i)),
            Action::FocusTypes => {
                self.panels.layout.hidden[0] = false;
                self.panels.layout.full = false;
                self.panels.layout.section = 0;
                self.panels.library.open = false;
                self.panels.commands.focus_types = true;
                ctx.request_repaint();
            }
            Action::GoTo => {
                self.panels.navigation.jump = Some(String::new());
                ctx.request_repaint();
            }
            Action::Below => self.panels.layout.below = !self.panels.layout.below,
            Action::ResetLayout => self.panels.layout.reset(),
            Action::Pan(x, y) => {
                let step = if ctx.input(|i| i.modifiers.shift) {
                    5.
                } else {
                    1.
                };
                t.cam.center[0] += x as f32 * step;
                t.cam.center[1] += y as f32 * step;
            }
            Action::Zoom(scale) => t.cam.zoom_at([0., 0.], scale),
            Action::Deselect => {
                t.gesture.cancel();
                t.gesture.selection = None;
                if t.tool == Tool::Paste {
                    t.tool = Tool::Select;
                    t.prefab = None;
                }
                self.panels.inspector.target = None;
            }
            Action::RemoveSelection(cut) => {
                let Some(sel) = t.gesture.selection.filter(|s| s.min.z == t.cam.z) else {
                    return;
                };
                if self.busy || !t.pending.is_empty() {
                    return;
                }
                t.gesture.cancel();
                let mut locks = t.doc.locks.clone();
                locks.0.extend_from_slice(&t.hidden);
                if cut {
                    self.room = Some(Room::copy(t.doc.map(), sel));
                }
                let defaults = t.env.default_cell();
                let writes = sel
                    .positions()
                    .filter_map(|p| {
                        t.doc
                            .map()
                            .get(p)
                            .map(|s| (p, howling_tools::clear_with(s, &locks, &defaults)))
                    })
                    .collect();
                self.action(ctx, Action::Stroke(writes));
            }
            Action::Prefabs(create) => {
                let hidden = self.panels.layout.hidden[0] || self.panels.layout.full;
                self.panels.layout.hidden[0] = false;
                self.panels.layout.full = false;
                let lib = &mut self.panels.library;
                lib.open = hidden || create || !lib.open;
                if create {
                    t.prefab = None;
                    t.gesture.cancel();
                    t.tool = Tool::Select;
                    if t.gesture.selection.is_some() {
                        lib.focus_name = true;
                    }
                }
            }
            Action::Slot(idx) => {
                if let Some(name) = self.panels.library.pinned.get(idx).cloned() {
                    self.action(ctx, Action::LoadRoom(name));
                } else {
                    self.panels.layout.hidden[0] = false;
                    self.panels.layout.full = false;
                    self.panels.library.open = true;
                    self.status = self
                        .panels
                        .lang
                        .text(
                            "Закрепите комнату через правую кнопку мыши",
                            "Right-click a room to pin it",
                        )
                        .into();
                }
            }
            Action::PrefabMode => {
                for tab in &mut self.tabs {
                    if tab.prefab.is_some() {
                        tab.refresh_prefab();
                        tab.gesture.finish()
                    }
                }
            }
            Action::ImportPrefab => {
                if self.busy {
                    return;
                }
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("DMM", &["dmm"])
                    .pick_file()
                else {
                    return;
                };
                let id = t.id;
                let env = t.env.clone();
                let lang = self.panels.lang;
                self.busy = true;
                self.job(ctx, move || {
                    let map = match howling_persistence::library::import(&path) {
                        Ok(map) => map,
                        Err(e) => return Message::Failed(e.into()),
                    };
                    if map.size().z != 1 {
                        return Message::Notice(
                            lang.text(
                                "Для нескольких Z откройте карту и выделите нужную область",
                                "For multiple levels, open the map and select a region",
                            )
                            .into(),
                        );
                    }
                    let name = howling_persistence::library::import_name(&path);
                    let room = Room::copy(
                        &map,
                        howling_tools::Selection::new(Pos::new(1, 1, 1), map.size()),
                    );
                    library::store(id, name, room, env)
                });
            }
            Action::ExportPrefab(name) => {
                if self.busy {
                    return;
                }
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("DMM", &["dmm"])
                    .set_file_name(format!("{name}.dmm"))
                    .save_file()
                else {
                    return;
                };
                self.busy = true;
                let lang = self.panels.lang;
                self.job(ctx, move || {
                    match howling_persistence::library::export(&name, &path) {
                        Ok(()) => {
                            Message::Notice(lang.text("Комната сохранена", "Room exported").into())
                        }
                        Err(e) => Message::Failed(e.into()),
                    }
                });
            }
            Action::StoreRoom(name) => {
                if self.busy {
                    return;
                }
                if let Some(sel) = t.gesture.selection {
                    let id = t.id;
                    let map = t.doc.snapshot().map;
                    let env = t.env.clone();
                    self.busy = true;
                    self.job(ctx, move || {
                        library::store(id, name, Room::copy(&map, sel), env)
                    });
                } else {
                    self.status = self
                        .panels
                        .lang
                        .text("Нужно выделить область", "Select a region first")
                        .into()
                }
            }
            Action::LoadRoom(name) => {
                if self.busy {
                    return;
                }
                self.busy = true;
                let id = t.id;
                self.job(ctx, move || {
                    match howling_persistence::library::restore(&name) {
                        Ok(map) => Message::Room(
                            id,
                            name,
                            Room::copy(
                                &map,
                                howling_tools::Selection::new(Pos::new(1, 1, 1), map.size()),
                            ),
                        ),
                        Err(e) => Message::Failed(e.into()),
                    }
                });
            }
            Action::Previews(paths) => {
                if !self.loading_previews {
                    let id = t.id;
                    let env = t.env.clone();
                    self.loading_previews = self.pool.submit(jobs::Kind::Previews, move || {
                        Message::Previews(id, howling_assets::previews(&env, paths))
                    });
                }
            }
            Action::Full => self.panels.layout.full = !self.panels.layout.full,
            Action::BrushSlot(n) => {
                if let Some(a) = self.panels.variants.items.get(n).cloned() {
                    self.panels.variants.open = false;
                    self.action(ctx, Action::Sample(a));
                } else {
                    self.action(ctx, Action::Variants(None));
                }
            }
            Action::Variants(value) => {
                let shelf = &mut self.panels.variants;
                if value.is_none() && shelf.open {
                    shelf.open = false;
                    return;
                }
                shelf.open = true;
                shelf.source = value.or_else(|| self.panels.sample.clone()).or_else(|| {
                    (!self.panels.brush.is_empty()).then(|| Atom::new(self.panels.brush.as_str()))
                });
                shelf.icons.clear();
                shelf.loading = false;
                if let Some(atom) = shelf.source.clone() {
                    let env = t.env.clone();
                    shelf.loading = self.pool.submit(jobs::Kind::Variants, move || {
                        let thumbs = howling_assets::thumbnails(&env, &atom);
                        Message::Variants(atom, thumbs)
                    });
                }
            }
            Action::Favorite(path) => toggle(&mut self.panels.layout.favorites, path),
            Action::ShowAll => {
                t.hidden.clear();
                t.gesture.cancel();
            }
            Action::CycleTab(back) => {
                let n = self.tabs.len();
                if n > 1 {
                    self.remember_panels();
                    self.activate(ctx, if back { (i + n - 1) % n } else { (i + 1) % n });
                }
            }
            Action::Definition(path) => {
                if let Some((file, line)) = t.env.locations.get(&path) {
                    if self.busy {
                        return;
                    }
                    let line = *line;
                    let file = file.to_path_buf();
                    let root = t.env.root.clone();
                    self.busy = true;
                    self.job(ctx, move || {
                        let text = file
                            .canonicalize()
                            .ok()
                            .filter(|f| f.starts_with(&root))
                            .and_then(|f| std::fs::read(f).ok());
                        let excerpt = text
                            .map(|bytes| {
                                String::from_utf8_lossy(&bytes)
                                    .lines()
                                    .enumerate()
                                    .skip(line.saturating_sub(4))
                                    .take(29)
                                    .map(|(n, text)| (n + 1, text.chars().take(500).collect()))
                                    .collect()
                            })
                            .unwrap_or_default();
                        Message::Definition(path, file, line, excerpt)
                    });
                } else {
                    self.status = self
                        .panels
                        .lang
                        .text("Определение не найдено", "Definition not found")
                        .into();
                }
            }
            Action::NextHit(back) => {
                let r = &mut self.panels.review;
                if !r.ready
                    || r.revision != t.doc.revision()
                    || r.owner != i
                    || r.rows.is_empty()
                    || !self.report.scope.matches(t)
                {
                    return;
                }
                let n = r.rows.len();
                r.current = if back {
                    (r.current + n - 1) % n
                } else if !r.navigated {
                    0
                } else {
                    (r.current + 1) % n
                };
                r.open = true;
                r.follow = true;
                r.navigated = true;
                let p = r.rows[r.current].pos;
                let index = r.rows[r.current].index;
                let inspect = r.req.mode == howling_ui::Mode::Find;
                self.action(ctx, Action::Jump(p));
                if inspect {
                    self.action(ctx, Action::Inspect(p, index));
                }
            }
            Action::FindAtom(a, exact) => {
                let r = &mut self.panels.review;
                r.clear();
                r.open = true;
                r.focus = false;
                r.req.mode = howling_ui::Mode::Find;
                r.req.scope = 0;
                r.req.text = a.path.to_string();
                r.req.exact = true;
                r.req.variant = exact.then_some(a);
                let req = r.req.clone();
                self.scan(ctx, req);
            }
            Action::StackEdit(p, index, before, op) => {
                if t.doc.map().get(p) != Some(&before) {
                    return;
                }
                let brush = self.panels.sample.clone().or_else(|| {
                    (!self.panels.brush.is_empty()).then(|| Atom::new(self.panels.brush.as_str()))
                });
                let mut locks = t.doc.locks.clone();
                locks.0.extend_from_slice(&t.hidden);
                let Some((after, next)) =
                    howling_tools::edit_stack(&before, index, op, brush.as_ref(), &locks)
                else {
                    self.status = self
                        .panels
                        .lang
                        .text(
                            "Проверьте кисть, видимость и защиту слоя",
                            "Check brush, layer visibility and locks",
                        )
                        .into();
                    return;
                };
                t.gesture.cancel();
                for a in after.iter() {
                    if !t.atlas.sprites.contains_key(a) {
                        t.missing.insert(a.clone());
                    }
                }
                match t.doc.commit(t.doc.revision(), [(p, after)].into()) {
                    Ok(_) => {
                        if op == howling_tools::StackEdit::Delete {
                            self.panels.inspector = Default::default();
                        } else {
                            self.action(ctx, Action::Inspect(p, next));
                        }
                    }
                    Err(e) => self.status = diagnostics::describe(self.panels.lang, &e),
                }
            }
            Action::Review(mode) => {
                let r = &mut self.panels.review;
                r.open = true;
                r.clear();
                r.req.mode = mode;
                r.focus = mode == howling_ui::Mode::Find;
                let req = r.req.clone();
                if mode != howling_ui::Mode::Find {
                    self.scan(ctx, req)
                }
            }
            Action::Close(j) => {
                if !self.busy && j < self.tabs.len() {
                    if self.tabs[j].doc.dirty() {
                        self.closing = Some(j)
                    } else {
                        self.close_tab(ctx, j)
                    }
                }
            }
            Action::Cancel
            | Action::ProjectMaps
            | Action::BrowseMaps(_)
            | Action::OpenMaps(..)
            | Action::Project
            | Action::NewDialog
            | Action::Recent(_) => {
                unreachable!()
            }
            Action::Export(scope) => {
                if self.busy {
                    return;
                }
                let lang = self.panels.lang;
                let mut min = Pos::new(1, 1, 1);
                let mut max = t.doc.map().size();
                if scope == 1 {
                    min.z = t.cam.z;
                    max.z = t.cam.z
                }
                if scope == 2 {
                    let Some(s) = t.gesture.selection else {
                        self.status = lang
                            .text("Сначала выделите область", "Select a region first")
                            .into();
                        return;
                    };
                    min = s.min;
                    max = s.max;
                }
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("PNG", &["png"])
                    .save_file()
                else {
                    return;
                };
                let env = t.env.clone();
                let map = t.doc.snapshot().map;
                let hidden = t.hidden.clone();
                self.busy = true;
                self.status = lang.text("Экспорт…", "Exporting…").into();
                let progress = Arc::new(loading::Progress::default());
                progress.enter(5);
                self.progress = Some(progress.clone());
                self.job(ctx, move || {
                    let Some(atlas) = Atlas::build_with(&env, &map, &|| progress.tick()) else {
                        return Message::Notice(String::new());
                    };
                    match howling_persistence::write_new(&path, |file| {
                        howling_renderer::export_with(file, &map, &atlas, min, max, &hidden, || {
                            progress.tick()
                        })
                    }) {
                        Ok(()) => Message::Notice(path.display().to_string()),
                        Err(e) => Message::Failed(e.into()),
                    }
                })
            }
            Action::Jump(p) => {
                if !t.doc.map().size().contains(p) {
                    return;
                }
                t.past.push(t.cam);
                t.future.clear();
                t.cam.center = [p.x as f32 - 0.5, p.y as f32 - 0.5];
                t.gesture.cancel();
                t.cam.z = p.z;
                t.hover = Some(p);
                self.panels.inspector = Default::default();
            }
            Action::History(forward) => {
                let (from, to) = if forward {
                    (&mut t.future, &mut t.past)
                } else {
                    (&mut t.past, &mut t.future)
                };
                if let Some(cam) = from.pop() {
                    to.push(t.cam);
                    t.cam = cam;
                    t.gesture.cancel();
                    t.hover = None
                }
            }
            Action::Bookmark(target) => {
                if let Some(p) = target {
                    t.bookmarks.retain(|q| *q != p)
                } else if let Some(p) = t.cam.pick([0., 0.], t.doc.map().size())
                    && !t.bookmarks.contains(&p)
                {
                    t.bookmarks.push(p)
                }
            }
            Action::Scan(req) => self.scan(ctx, req),
            Action::Revert(_)
            | Action::Preview
            | Action::Replace
            | Action::Resolve(_)
            | Action::Clean
            | Action::Side(_)
            | Action::MergeCopy => self.review_action(ctx, a),
            Action::Variables => {
                self.panels.variables.open = !self.panels.variables.open;
                ctx.request_repaint();
            }
            Action::KeepBrush(atom) => {
                self.panels.variants.keep(atom);
                self.status = self
                    .panels
                    .lang
                    .text("Префаб сохранён · V", "Prefab saved · V")
                    .into();
            }
            Action::OpenFields(brush) => {
                self.panels.variables.open = true;
                self.panels.variables.brush = brush;
                ctx.request_repaint();
            }
            Action::SetField(target, key, value) => self.set_field(ctx, target, key, value),
            Action::Inspect(p, idx) => {
                self.panels.variables.brush = false;
                if let Some(a) = t.doc.map().get(p).and_then(|s| s.get(idx)).cloned() {
                    self.panels.inspector = howling_ui::Inspector {
                        fields: t.env.variables(&a),
                        target: Some((p, idx)),
                        stack: t.doc.map().get(p).cloned(),
                        key: "name".into(),
                        value: a.get("name").unwrap_or_default().into(),
                        ..Default::default()
                    };
                    let env = t.env.clone();
                    self.icon_seq += 1;
                    let seq = self.icon_seq;
                    self.pool.submit(jobs::Kind::Icons, move || {
                        Message::Icons(seq, howling_assets::thumbnails(&env, &a))
                    });
                }
            }
            Action::Variable(value) => self.edit_override(ctx, value),
            Action::New(..) | Action::Convert(..) => unreachable!(),
            Action::Structure(op) => {
                if self.busy {
                    return;
                }
                let id = t.id;
                let snap = t.doc.snapshot();
                let z = t.cam.z;
                self.busy = true;
                self.job(ctx, move || match op.build(&snap.map) {
                    Ok(map) => {
                        let level = match op {
                            howling_tools::Structure::Append => map.size().z,
                            howling_tools::Structure::Duplicate(_) => z + 1,
                            _ => z.min(map.size().z),
                        };
                        Message::Resized(id, snap.revision, map, level)
                    }
                    Err(e) => Message::Failed(e.into()),
                });
            }
            Action::Hide(group) => {
                if !self.panels.groups.contains(&group) {
                    self.panels.groups.push(group.clone());
                }
                toggle(&mut t.hidden, group);
                t.gesture.cancel();
                ctx.request_repaint()
            }
            Action::Lock(group) => {
                toggle(&mut t.doc.locks.0, group);
                t.gesture.cancel()
            }
            Action::Level(z) => {
                t.cam.z = z;
                t.hover = None;
                t.gesture.cancel()
            }
            Action::Tool(tool) => {
                if tool != Tool::Paste || self.room.is_some() {
                    t.gesture.cancel();
                    t.prefab = None;
                    t.tool = tool
                }
            }
            Action::CopyRoom | Action::MoveRoom => {
                if let Some(sel) = t.gesture.selection {
                    t.prefab = None;
                    self.room = Some(Room::copy(t.doc.map(), sel));
                    t.gesture.cancel();
                    if matches!(a, Action::MoveRoom) {
                        t.gesture.moving = Some(sel);
                        t.tool = Tool::Paste
                    }
                } else {
                    self.status = self
                        .panels
                        .lang
                        .text("Нужно выделить область", "Select a region first")
                        .into()
                }
            }
            Action::Transform(transform) => {
                if let Some(room) = t
                    .prefab
                    .as_mut()
                    .map(|(_, room)| room)
                    .or(self.room.as_mut())
                {
                    room.transform_with(transform, |a, key| {
                        if key != "dir" {
                            return t.env.value(a, key).map(str::to_owned);
                        }
                        t.atlas
                            .sprites
                            .get(a)
                            .filter(|s| s.directional)
                            .map(|_| t.env.value(a, "dir").unwrap_or("2").to_owned())
                    });
                    t.tool = Tool::Paste;
                    t.refresh_prefab();
                    t.gesture.finish();
                }
            }
            Action::Open => {}
            Action::Stroke(writes) => {
                if self.busy || t.comparison.is_some() {
                    self.status = self
                        .panels
                        .lang
                        .text(
                            "Дождитесь окончания операции и повторите штрих",
                            "Wait for the current operation and repeat the stroke",
                        )
                        .into();
                    return;
                }
                let draft = t.doc.draft();
                let id = t.id;
                let progress = Arc::new(loading::Progress::default());
                progress.edit(writes.len());
                self.progress = Some(progress);
                self.busy = true;
                self.job(ctx, move || match draft.prepare(writes) {
                    Ok(prepared) => Message::Prepared(id, prepared),
                    Err(e) => Message::Failed(e.into()),
                })
            }
            Action::Flood(pos, brush) => {
                if self.busy || t.comparison.is_some() {
                    return;
                }
                let draft = t.doc.draft();
                let id = t.id;
                let progress = Arc::new(loading::Progress::default());
                progress.edit(0);
                self.progress = Some(progress.clone());
                self.busy = true;
                self.job(ctx, move || {
                    let Some(edits) =
                        howling_tools::fill(draft.map(), &draft.locks, &brush, pos, |n| {
                            progress.edit(n)
                        })
                    else {
                        return Message::Notice(String::new());
                    };
                    match draft.prepare(edits) {
                        Ok(prepared) => Message::Prepared(id, prepared),
                        Err(e) => Message::Failed(e.into()),
                    }
                })
            }
            Action::Undo | Action::Redo => {
                t.gesture.cancel();
                let redo = matches!(a, Action::Redo);
                if let Err(e) = t.doc.check_history(redo) {
                    self.status = diagnostics::describe(self.panels.lang, &e)
                } else if redo {
                    t.doc.redo();
                } else {
                    t.doc.undo();
                }
            }
            Action::ChooseFirst => {
                self.query(ctx);
                self.choose_first = Some(self.seq);
            }
            Action::Query => self.query(ctx),
            Action::Grid => self.panels.grid = !self.panels.grid,
            Action::Tab(j) => {
                if j != i && j < self.tabs.len() {
                    self.remember_panels();
                    self.activate(ctx, j)
                }
            }
            Action::Sample(atom) => {
                self.panels.library.open = false;
                t.prefab = None;
                self.panels.variables.brush = true;
                t.gesture.cancel();
                t.tool = Tool::Pencil;
                self.panels.brush = atom.path.to_string();
                self.panels.sample = Some(atom);
            }
            Action::Choose(path) => {
                t.prefab = None;
                self.panels.variables.brush = true;
                self.panels.sample = None;
                let recent = &mut self.panels.layout.brushes;
                recent.retain(|p| p != &path);
                recent.insert(0, path.clone());
                recent.truncate(32);
                t.tool = Tool::Pencil;
                t.gesture.cancel();
                self.panels.brush = path.clone();
            }
            Action::Save | Action::Copy => {
                let overwrite = matches!(a, Action::Save);
                if overwrite && !t.doc.dirty() {
                    return;
                }
                if !self.busy
                    && let Some(path) = if overwrite {
                        Some(t.path.clone())
                    } else if cfg!(feature = "gui-test")
                        && std::env::var_os("HOWLING_TEST_COPY").is_some()
                    {
                        std::env::var_os("HOWLING_TEST_COPY").map(PathBuf::from)
                    } else {
                        rfd::FileDialog::new()
                            .add_filter("DMM", &["dmm"])
                            .save_file()
                    }
                {
                    let snap = t.doc.snapshot();
                    let source = t.source.clone();
                    let id = t.id;
                    let baseline = t.doc.baseline().clone();
                    let restored = t.restored.clone();
                    let approved = self.approved.take() == Some((id, snap.revision));
                    self.busy = true;
                    let lang = self.panels.lang;
                    self.status = lang.text("Сохранение…", "Saving…").into();
                    self.job(ctx, move || {
                        if overwrite && !approved {
                            let resized = baseline.size() != snap.map.size();
                            let count = if resized {
                                0
                            } else {
                                baseline.differences(&snap.map).len()
                            };
                            if resized || count >= 128 {
                                return Message::Large(id, snap.revision, count, resized);
                            }
                        }
                        let writer = if overwrite {
                            howling_persistence::replace
                        } else {
                            howling_persistence::save_copy
                        };
                        match writer(&path, &source, &snap.map) {
                            Ok(source) => Message::Saved(
                                id,
                                snap,
                                path,
                                Arc::new(source),
                                restored.map_or(Ok(()), |r| r.acknowledge()),
                            ),
                            Err(e) => Message::Failed(e.into()),
                        }
                    });
                }
            }
        }
    }
}
