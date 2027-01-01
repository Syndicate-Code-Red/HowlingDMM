use super::*;
impl App {
    pub(super) fn maintain(&mut self, ctx: &egui::Context) {
        let lang = self.panels.lang;
        if let Some(t) = self.tabs.get_mut(self.active)
            && !self.busy
            && !t.pending.is_empty()
        {
            let rows = t
                .pending
                .iter()
                .map(|r| {
                    (
                        r.revision,
                        r.torn,
                        r.conflict,
                        r.modified
                            .and_then(|m| m.elapsed().ok())
                            .map(|d| d.as_secs() / 60),
                    )
                })
                .collect::<Vec<_>>();
            if let Some(choice) = howling_ui::recovery(ctx, lang, &rows) {
                if let Some(i) = choice {
                    let r = t.pending.swap_remove(i);
                    if let Err(e) = t.doc.restructure(t.doc.revision(), r.map) {
                        self.status = diagnostics::describe(self.panels.lang, &e)
                    } else {
                        t.restored = Some(r.receipt);
                        t.cam = Camera::initial(t.doc.map());
                        let env = t.env.clone();
                        let map = t.doc.snapshot().map;
                        let idx = t.id;
                        let revision = t.doc.revision();
                        self.busy = true;
                        self.job(ctx, move || {
                            Message::Refreshed(
                                idx,
                                revision,
                                Atlas::build(&env, &map),
                                Arc::new(Index::build(&env, &map)),
                            )
                        });
                    }
                }
                self.tabs[self.active].pending.clear();
                ctx.request_repaint();
            }
        }
        if let Some(t) = self.tabs.get_mut(self.active)
            && t.requested.is_empty()
        {
            t.request_preview(&self.pool, self.panels.library.objects_only);
            let brush = self
                .panels
                .sample
                .clone()
                .unwrap_or_else(|| Atom::new(self.panels.brush.as_str()));
            for atom in t.missing.iter().take(32) {
                t.requested.insert(atom.clone());
            }
            t.missing.retain(|a| !t.requested.contains(a));
            let extras = t
                .prefab
                .as_ref()
                .map(|(_, room)| room)
                .or(self.room.as_ref())
                .into_iter()
                .filter(|_| t.tool == Tool::Paste)
                .flat_map(|r| r.cells.iter())
                .flat_map(|(_, _, s)| s.iter());
            let editing = self
                .panels
                .inspector
                .target
                .and_then(|(p, _)| t.doc.map().get(p))
                .into_iter()
                .flat_map(|s| s.iter());
            for atom in std::iter::once(&brush).chain(extras).chain(editing) {
                if !atom.path.is_empty() && !t.atlas.sprites.contains_key(atom) {
                    t.requested.insert(atom.clone());
                    if t.requested.len() >= 32 {
                        break;
                    }
                }
            }
            if !t.requested.is_empty() {
                let atoms = t.requested.iter().cloned().collect();
                let env = t.env.clone();
                let idx = t.id;
                if !self.pool.submit(jobs::Kind::Sprites(idx), move || {
                    Message::Sprites(idx, howling_assets::Loaded::fetch(&env, atoms))
                }) {
                    t.missing.extend(t.requested.drain());
                    ctx.request_repaint()
                }
            }
        }
        while let Ok((id, rev, res)) = self.writer.rx.try_recv() {
            if let Err(e) = res {
                if let Some(t) = self
                    .tabs
                    .iter_mut()
                    .find(|t| t.journal_id == id && t.queued == Some(rev))
                {
                    t.queued = None;
                    t.retry_after =
                        Some(std::time::Instant::now() + std::time::Duration::from_secs(2));
                }
                self.status = format!(
                    "{} · {}",
                    lang.text("Ошибка журнала", "Journal error"),
                    diagnostics::describe(lang, &e)
                )
            }
        }
        for t in self.tabs.iter_mut() {
            let now = std::time::Instant::now();
            if t.next_poll <= now {
                let (id, source, path, watch) = (t.id, t.source.clone(), t.path.clone(), t.watch);
                self.pool.submit(jobs::Kind::Watch(id), move || {
                    let update = watch.poll(&path, &source);
                    Message::Disk(id, source, update)
                });
                t.next_poll = now + std::time::Duration::from_secs(2);
            }
            ctx.request_repaint_after(t.next_poll.saturating_duration_since(now));
            if t.queued != Some(t.doc.revision()) {
                if let Some(delay) = t
                    .retry_after
                    .and_then(|at| at.checked_duration_since(std::time::Instant::now()))
                {
                    ctx.request_repaint_after(delay);
                    continue;
                }
                t.retry_after = None;
                let job = recovery::Request {
                    tab: t.journal_id,
                    started: std::time::Instant::now(),
                    path: t.path.clone(),
                    source: t.source.clone(),
                    snap: t.doc.snapshot(),
                    dirty: t.doc.dirty(),
                };
                if self.writer.submit(job) {
                    t.queued = Some(t.doc.revision())
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(20))
                }
            }
        }
    }
}
