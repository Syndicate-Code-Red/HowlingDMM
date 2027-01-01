use super::*;
impl App {
    pub(super) fn save_next(&mut self, ctx: &egui::Context) {
        while let Some((id, rev)) = self.save_queue.pop() {
            let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
                continue;
            };
            let t = &self.tabs[i];
            if t.doc.revision() != rev || t.comparison.is_some() || !t.pending.is_empty() {
                self.status = self
                    .panels
                    .lang
                    .text(
                        "Карта изменилась. Сохраните её отдельно.",
                        "Map changed. Save it separately.",
                    )
                    .into();
                self.save_queue.clear();
                return;
            }
            if !t.doc.dirty() {
                continue;
            }
            if self.active != i {
                self.activate(ctx, i);
            }
            self.action(ctx, Action::Save);
            break;
        }
    }
    pub(super) fn receive(&mut self, ctx: &egui::Context) {
        while let Ok((foreground, msg)) = self.rx.try_recv() {
            if foreground {
                if !matches!(msg, Message::Saved(..) | Message::Large(..)) {
                    self.save_queue.clear();
                }
                self.busy = false;
                self.status.clear();
                if self.progress.take().is_some_and(|p| p.cancelled()) {
                    continue;
                }
            }
            match msg {
                Message::Definition(name, path, line, excerpt) => {
                    self.panels.navigation.source = Some((name, path, line));
                    self.panels.navigation.excerpt = excerpt;
                }
                Message::Maps(maps) => {
                    self.panels.project_maps = Some(*maps);
                }
                Message::Disk(id, src, watch) => {
                    if let Some(t) = self
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == id && Arc::ptr_eq(&src, &t.source))
                    {
                        t.watch = watch;
                    }
                }
                Message::Prepared(id, prepared) => {
                    if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                        match t.doc.accept(prepared) {
                            Ok(changes) => {
                                for change in changes.iter() {
                                    for a in change.after.iter() {
                                        if !t.atlas.sprites.contains_key(a) {
                                            t.missing.insert(a.clone());
                                        }
                                    }
                                }
                            }
                            Err(e) => self.status = diagnostics::describe(self.panels.lang, &e),
                        }
                    }
                }
                Message::Large(id, rev, count, resized) => {
                    self.warning = Some((id, rev, count, resized))
                }
                Message::PrefabImage(id, seq, image) => {
                    if let Some(t) = self
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == id && t.prefab_request == seq && t.prefab.is_some())
                    {
                        t.prefab_image =
                            Some(ctx.load_texture("prefab", image, egui::TextureOptions::NEAREST));
                    }
                }
                Message::Library(items, created) => {
                    self.panels.library.rooms = items
                        .into_iter()
                        .map(|item| {
                            let name = item.name;
                            let tex = item
                                .image
                                .map(|v| ctx.load_texture(&name, v, egui::TextureOptions::NEAREST));
                            howling_ui::Card {
                                name,
                                tex,
                                size: item.size,
                            }
                        })
                        .collect();
                    if let Some((id, name, room)) = created {
                        self.panels.library.saved();
                        self.select_prefab(id, name, room);
                    }
                }
                Message::Room(id, name, room) => self.select_prefab(id, name, room),
                Message::Previews(id, previews) => {
                    self.loading_previews = false;
                    if self.preview_owner == id {
                        if self.panels.previews.len() > 256 {
                            self.panels.previews.clear()
                        }
                        for (atom, item) in previews {
                            let tex = (!item.rgba.is_empty()).then(|| {
                                ctx.load_texture(
                                    &item.name,
                                    egui::ColorImage::from_rgba_unmultiplied(item.size, &item.rgba),
                                    egui::TextureOptions::NEAREST,
                                )
                            });
                            self.panels.previews.insert(atom, tex);
                        }
                    }
                }
                Message::Attached(id, rev, path, project) => {
                    let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
                        continue;
                    };
                    self.remember_panels();
                    let t = &mut self.tabs[i];
                    if t.doc.revision() != rev {
                        self.status = self
                            .panels
                            .lang
                            .text(
                                "Карта изменилась. Подключите проект повторно.",
                                "Map changed. Attach the project again.",
                            )
                            .into();
                        continue;
                    }
                    self.palette_key = None;
                    t.dme = Some(path);
                    t.refresh_prefab();
                    t.objects = None;
                    t.env = project.env;
                    t.index = project.index;
                    t.atlas = project.atlas;
                    t.canvas = None;
                    t.requested.clear();
                    t.id = self.next_id + 1;
                    self.next_id = t.id;
                    if self.active == i {
                        self.activate(ctx, i)
                    }
                }
                Message::Mini(key, mini) => {
                    if self.mini_key == Some(key) {
                        self.panels.navigation.mini = Some(ctx.load_texture(
                            "minimap",
                            egui::ColorImage::from_rgb(mini.size, &mini.rgb),
                            egui::TextureOptions::NEAREST,
                        ))
                    }
                }
                Message::Notice(text) => self.status = text,
                #[cfg(feature = "gui-test")]
                Message::Checked(t) => {
                    self.driver.stress.as_mut().unwrap().verified();
                    self.tabs[0] = *t;
                    self.query(ctx);
                }
                Message::Replacement(p) => {
                    let r = &mut self.panels.review;
                    if let Some(t) = self.tabs.get(self.active)
                        && t.id == p.id
                        && t.doc.revision() == p.revision
                        && r.ready
                        && r.open
                        && r.req == p.req
                        && r.excluded == p.excluded
                        && r.operation() == p.path
                        && self.report.scope.matches(t)
                    {
                        for row in &mut r.rows {
                            row.after = p
                                .prepared
                                .map()
                                .get(row.pos)
                                .cloned()
                                .unwrap_or_else(|| row.before.clone());
                        }
                        self.report.preview = Some(p);
                    }
                }
                Message::Report(id, rev, req, mut report) => {
                    let i = self.active;
                    if self.tabs.get(i).is_some_and(|t| {
                        t.id == id && t.doc.revision() == rev && report.scope.matches(t)
                    }) && self.panels.review.req == req
                        && self.panels.review.open
                    {
                        let r = &mut self.panels.review;
                        r.clear();
                        r.owner = i;
                        r.ready = true;
                        if let Some(index) = report.objects.take() {
                            self.tabs[i].objects = Some((rev, index));
                        }
                        r.auto_count = report.automatic.len();
                        if self.tabs[i].comparison.take().is_some() {
                            self.tabs[i].canvas = None
                        }
                        r.revision = rev;
                        r.rows = std::mem::take(&mut report.rows);
                        self.tabs[i].highlights = std::mem::take(&mut report.highlights);
                        let t = &mut self.tabs[i];
                        for a in report.candidates.drain() {
                            if !t.atlas.sprites.contains_key(&a) {
                                t.missing.insert(a);
                            }
                        }
                        self.report = *report;
                    }
                }
                Message::Palette(key, rows) => {
                    if self.palette_key.as_ref() == Some(&key) {
                        self.panels.variants.update_palette(rows);
                    }
                }
                Message::Variants(atom, icons) => {
                    let shelf = &mut self.panels.variants;
                    if shelf.source.as_ref() == Some(&atom) {
                        shelf.loading = false;
                        shelf.icons = icons
                            .into_iter()
                            .map(|icon| {
                                let tex = ctx.load_texture(
                                    &icon.name,
                                    egui::ColorImage::from_rgba_unmultiplied(icon.size, &icon.rgba),
                                    egui::TextureOptions::NEAREST,
                                );
                                (icon.name, tex)
                            })
                            .collect();
                        shelf.icons.sort_by(|a, b| a.0.cmp(&b.0));
                    }
                }
                Message::Icons(seq, icons) => {
                    if self.icon_seq == seq {
                        self.panels.inspector.icons = icons
                            .into_iter()
                            .map(|icon| {
                                let tex = ctx.load_texture(
                                    &icon.name,
                                    egui::ColorImage::from_rgba_unmultiplied(icon.size, &icon.rgba),
                                    egui::TextureOptions::NEAREST,
                                );
                                (icon.name, tex)
                            })
                            .collect()
                    }
                }
                Message::Created(path, project) => {
                    if let Some(project) = project {
                        let key = std::path::absolute(&path).unwrap_or_else(|_| path.clone());
                        self.settings.maps.entry(key).or_default().environment = Some(project);
                    }
                    self.open(ctx, path)
                }
                Message::Resized(id, rev, map, z) => {
                    let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) else {
                        continue;
                    };
                    match t.doc.restructure(rev, map) {
                        Err(e) => self.status = diagnostics::describe(self.panels.lang, &e),
                        Ok(()) => {
                            t.cam.z = z;
                            t.gesture = Default::default();
                            t.hover = None;
                        }
                    }
                }
                Message::Refreshed(id, revision, atlas, index) => {
                    let Some(t) = self
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == id && t.doc.revision() == revision)
                    else {
                        continue;
                    };
                    t.canvas = None;
                    t.atlas = atlas;
                    t.index = index;
                    self.query(ctx)
                }
                Message::Loaded(mut t) => {
                    if let Some(error) = t.recovery_error.take() {
                        let lang = self.panels.lang;
                        self.status = format!(
                            "{} · {}",
                            lang.text(
                                "Журнал восстановления недоступен",
                                "Recovery journal unavailable"
                            ),
                            diagnostics::describe(lang, &error)
                        );
                    }
                    if std::env::var_os("HOWLING_BENCH").is_some() {
                        t.cam.zoom = t.atlas.tile as f32;
                    }
                    self.next_id += 1;
                    t.id = self.next_id;
                    t.journal_id = t.id;
                    if let Some(view) = self.settings.maps.get(&t.path)
                        && view.zoom > 0.
                    {
                        t.bookmarks = view
                            .bookmarks
                            .iter()
                            .map(|&[x, y, z]| Pos::new(x, y, z))
                            .collect();
                        t.cam = Camera {
                            center: view.center,
                            zoom: view.zoom.clamp(0.5, 160.),
                            z: view.z.clamp(1, t.doc.map().size().z),
                        };
                    }
                    self.settings.visit(t.path.clone());
                    self.remember_panels();
                    self.tabs.push(*t);
                    self.activate(ctx, self.tabs.len() - 1)
                }
                Message::Results(seq, v) => {
                    if seq == self.seq {
                        self.results = v;
                        if self.choose_first.take() == Some(seq)
                            && let Some(path) = self.results.first().cloned()
                        {
                            self.action(ctx, Action::Choose(path));
                        }
                        if cfg!(feature = "gui-test")
                            && std::env::var_os("HOWLING_QUERY").is_some()
                            && self.panels.brush.is_empty()
                            && let Some(path) = self.results.iter().find(|p| {
                                p.starts_with("/obj/")
                                    && self.tabs[self.active]
                                        .atlas
                                        .sprites
                                        .contains_key(&Atom::new(p.as_str()))
                            })
                        {
                            self.panels.brush = path.clone();
                        }
                    }
                }
                Message::Failed(e) => {
                    self.status = diagnostics::describe(self.panels.lang, e.as_ref())
                }
                Message::Panicked => {
                    self.status = self
                        .panels
                        .lang
                        .message(howling_localization::Key::Background)
                        .into()
                }
                Message::Saved(id, snap, path, src, receipt) => {
                    let Some(i) = self.tabs.iter().position(|t| t.id == id) else {
                        continue;
                    };
                    self.settings.visit(path.clone());
                    let t = &mut self.tabs[i];
                    if let Err(e) = t.doc.saved(snap) {
                        self.status = diagnostics::describe(self.panels.lang, &e);
                        continue;
                    }
                    match receipt {
                        Ok(()) => t.restored = None,
                        Err(error) => {
                            let lang = self.panels.lang;
                            self.status = format!(
                                "{} · {}",
                                lang.text(
                                    "Карта сохранена. Не удалось отметить восстановленную версию",
                                    "Map saved. Could not acknowledge recovery"
                                ),
                                diagnostics::describe(lang, &error)
                            );
                        }
                    }
                    t.queued = None;
                    t.path = path;
                    t.source = src;
                    t.watch = Default::default();
                    // A save changes the diff baseline even when revision is unchanged.
                    if self.active == i
                        && self.panels.review.open
                        && self.panels.review.req.mode == howling_ui::Mode::Changes
                    {
                        self.panels.review.clear();
                        self.scan(ctx, self.panels.review.req.clone());
                    }
                    self.save_next(ctx);
                }
                Message::Sprites(i, loaded) => {
                    let Some(t) = self.tabs.iter_mut().find(|t| t.id == i) else {
                        continue;
                    };
                    t.atlas.extend(&t.env, loaded);
                    t.requested.clear();
                    t.canvas = None;
                }
            }
        }
    }
}
