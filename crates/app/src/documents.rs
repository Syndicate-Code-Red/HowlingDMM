use super::*;
pub(super) struct Open {
    pub path: PathBuf,
    pub projects: Arc<[PathBuf]>,
}
// A dropped DME and map form one request regardless of Explorer's file order.
pub(super) fn batch(files: impl Iterator<Item = PathBuf>) -> Vec<Open> {
    let mut maps = Vec::new();
    let mut projects = Vec::new();
    for path in files {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dme"))
        {
            projects.push(std::path::absolute(&path).unwrap_or(path))
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("dmm"))
        {
            maps.push(path)
        }
    }
    if maps.is_empty() && projects.len() == 1 {
        maps.append(&mut projects)
    }
    let projects: Arc<[PathBuf]> = projects.into();
    maps.into_iter()
        .map(|path| Open {
            path,
            projects: projects.clone(),
        })
        .collect()
}
impl App {
    pub(super) fn project_maps(&mut self, ctx: &egui::Context, path: PathBuf) {
        if self.busy {
            return;
        }
        self.busy = true;
        let progress = Arc::new(loading::Progress::default());
        self.progress = Some(progress.clone());
        self.job(ctx, move || {
            let mut out = howling_ui::ProjectMaps::default();
            let root = path.parent().unwrap_or(std::path::Path::new("."));
            let mut dirs = vec![root.to_path_buf()];
            while let Some(dir) = dirs.pop() {
                let Ok(entries) = std::fs::read_dir(dir) else {
                    out.skipped += 1;
                    continue;
                };
                for item in entries {
                    if !progress.tick() {
                        return Message::Notice(String::new());
                    }
                    let Ok(entry) = item else {
                        out.skipped += 1;
                        continue;
                    };
                    let Ok(kind) = entry.file_type() else {
                        out.skipped += 1;
                        continue;
                    };
                    let file = entry.path();
                    if kind.is_dir() {
                        #[cfg(windows)]
                        {
                            use std::os::windows::fs::MetadataExt;
                            if entry
                                .metadata()
                                .map_or(true, |m| m.file_attributes() & 0x400 != 0)
                            {
                                continue;
                            }
                        }
                        if !matches!(
                            entry.file_name().to_str(),
                            Some(".git" | "target" | ".howling-backups" | "node_modules")
                        ) {
                            dirs.push(file);
                        }
                    } else if kind.is_file()
                        && file
                            .extension()
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("dmm"))
                    {
                        out.files.push((
                            file.strip_prefix(root)
                                .unwrap_or(&file)
                                .to_string_lossy()
                                .to_string(),
                            file,
                        ));
                    }
                }
            }
            out.files.sort_unstable();
            out.dme = path;
            Message::Maps(Box::new(out))
        });
    }
    pub(super) fn remember_panels(&mut self) {
        let Some(t) = self.tabs.get(self.active) else {
            return;
        };
        let l = &self.panels.layout;
        self.settings.maps.entry(t.path.clone()).or_default().layout =
            Some(howling_persistence::settings::Dock {
                widths: l.widths,
                swapped: l.swapped,
                hidden: l.hidden,
            });
        if let Some(project) = &t.dme {
            self.settings
                .rules
                .insert(project.clone(), self.panels.review.req.rules);
        }
    }
    pub(super) fn activate(&mut self, ctx: &egui::Context, index: usize) {
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if i != index {
                t.comparison = None;
                t.canvas = None;
                t.objects = None;
                t.highlights.clear();
                t.gesture.cancel();
            }
        }
        if self.panels.layout.link_camera
            && let Some(camera) = self.tabs.get(self.active).map(|t| t.cam)
            && let Some(t) = self.tabs.get_mut(index)
        {
            let limit = t.doc.map().size();
            t.cam.center = [
                camera.center[0].clamp(0., limit.x as f32),
                camera.center[1].clamp(0., limit.y as f32),
            ];
            t.cam.zoom = camera.zoom;
        }
        self.active = index;
        self.panels.review.clear();
        self.report = Default::default();
        self.panels.inspector = Default::default();
        self.icon_seq += 1;
        self.seq += 1;
        self.panels.brush.clear();
        self.panels.sample = None;
        self.results.clear();
        if let Some(t) = self.tabs.get_mut(index) {
            t.gesture.cancel();
            t.highlights.clear();
            if t.comparison.take().is_some() {
                t.canvas = None
            }
            if let Some(dock) = self.settings.maps.get(&t.path).and_then(|v| v.layout) {
                let l = &mut self.panels.layout;
                l.widths = dock.widths;
                l.swapped = dock.swapped;
                l.hidden = dock.hidden;
                l.generation += 1;
            }
            self.panels.review.req.rules = t
                .dme
                .as_ref()
                .and_then(|p| self.settings.rules.get(p))
                .copied()
                .unwrap_or([true; 4]);
        }
        self.query(ctx);
        ctx.request_repaint();
    }
    pub(super) fn close_tab(&mut self, ctx: &egui::Context, i: usize) {
        self.remember_panels();
        let t = self.tabs.remove(i);
        self.writer.close(t.journal_id);
        self.pool.close(t.id);
        let view = self.settings.maps.entry(t.path).or_default();
        view.center = t.cam.center;
        view.zoom = t.cam.zoom;
        view.z = t.cam.z;
        view.environment = t.dme;
        view.bookmarks = t.bookmarks.iter().map(|p| [p.x, p.y, p.z]).collect();
        if self.active > i {
            self.active -= 1
        }
        self.activate(ctx, self.active.min(self.tabs.len().saturating_sub(1)));
    }
    pub(super) fn open(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.open_with(
            ctx,
            Open {
                path,
                projects: Arc::default(),
            },
        )
    }
    pub(super) fn open_with(&mut self, ctx: &egui::Context, Open { path, projects }: Open) {
        let path = std::path::absolute(&path).unwrap_or(path);
        if self.busy {
            return;
        }
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("dme"))
        {
            if let Some(t) = self.tabs.get(self.active) {
                let i = t.id;
                let snap = t.doc.snapshot();
                let progress = Arc::new(loading::Progress::default());
                self.progress = Some(progress.clone());
                self.busy = true;
                self.job(ctx, move || {
                    match loading::Project::build(Some(&path), &snap.map, &progress, None) {
                        Ok(project) => Message::Attached(i, snap.revision, path, Box::new(project)),
                        Err(e) => Message::Failed(e.into()),
                    }
                });
            } else {
                self.project_maps(ctx, path);
            }
            return;
        }
        let resolved = path.canonicalize().ok();
        if let Some(i) = self.tabs.iter().position(|t| {
            t.path == path
                || resolved
                    .as_ref()
                    .is_some_and(|target| t.path.canonicalize().as_ref().ok() == Some(target))
        }) {
            self.remember_panels();
            self.activate(ctx, i);
            return;
        }
        let mut dme = if projects.is_empty() {
            self.settings
                .maps
                .get(&path)
                .and_then(|v| v.environment.clone())
                .filter(|p| p.exists())
        } else {
            None
        };
        if dme.is_none() {
            let choices = if projects.is_empty() {
                howling_environment::candidates(&path)
            } else {
                projects.to_vec()
            };
            dme = match choices.len() {
                0 => None,
                1 => choices.into_iter().next(),
                _ => rfd::FileDialog::new()
                    .set_directory(
                        choices[0]
                            .parent()
                            .unwrap_or_else(|| std::path::Path::new(".")),
                    )
                    .add_filter("BYOND", &["dme"])
                    .pick_file(),
            }
        }
        self.status = self.panels.lang.text("Загрузка…", "Loading…").into();
        self.busy = true;
        let progress = Arc::new(loading::Progress::default());
        self.progress = Some(progress.clone());
        let cached = dme.as_ref().and_then(|p| {
            self.tabs
                .iter()
                .rev()
                .find(|tab| tab.dme.as_ref() == Some(p))
                .map(|tab| tab.env.clone())
        });
        self.job(ctx, move || {
            match Tab::load_with(path, dme, &progress, cached) {
                Ok(tab) => Message::Loaded(Box::new(tab)),
                Err(e) => Message::Failed(e),
            }
        });
    }
    pub(super) fn pick(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter("BYOND", &["dme", "dmm"])
            .pick_file()
        {
            self.open(ctx, p)
        }
    }
    pub(super) fn query(&mut self, ctx: &egui::Context) {
        if let Some(t) = self.tabs.get(self.active) {
            self.seq += 1;
            let seq = self.seq;
            let index = t.index.clone();
            let q = self.panels.query.clone();
            let expanded = self.panels.expanded.clone();
            if self.preview_owner != t.id {
                self.panels.previews.clear();
                self.preview_owner = t.id;
            }
            if !self.pool.submit(jobs::Kind::Search, move || {
                Message::Results(seq, index.visible(&q, &expanded))
            }) {
                ctx.request_repaint()
            }
        }
    }
}
#[test]
fn dragged_project_is_scoped_to_its_maps() {
    let input = |v: &[&str]| batch(v.iter().map(PathBuf::from));
    let jobs = input(&["a.DMM", "b.dmm", "project.DME", "ignore.png"]);
    assert_eq!(jobs.len(), 2);
    assert!(
        jobs.iter()
            .all(|job| job.projects.len() == 1 && job.projects[0].ends_with("project.DME"))
    );
    assert!(input(&["new.dmm"])[0].projects.is_empty());
    assert_eq!(
        input(&["alone.dme"])[0].path,
        std::path::absolute("alone.dme").unwrap()
    );
    assert_eq!(
        input(&["one.dme", "two.dme", "map.dmm"])[0].projects.len(),
        2
    );
}
