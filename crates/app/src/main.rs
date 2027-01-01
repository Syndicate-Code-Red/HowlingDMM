#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod actions;
mod canvas;
mod diagnostics;
mod documents;
#[cfg(feature = "gui-test")]
mod harness;
mod inspector;
mod jobs;
mod library;
mod loading;
mod maintenance;
mod overlay;
mod recovery;
mod responses;
mod review;
use eframe::{
    egui::{self, Color32, Stroke, StrokeKind},
    egui_wgpu,
};
use howling_assets::Atlas;
use howling_core::*;
use howling_editor::{Document, Snapshot};
use howling_environment::Environment;
use howling_formats::Source;
use howling_localization::Lang;
use howling_renderer::{Camera, Canvas};
use howling_search::Index;
use howling_tools::{Gesture, Room, Tool};
use howling_ui::{Action, Panels, View};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
};
fn main() -> eframe::Result {
    let size = if cfg!(feature = "gui-test")
        && ["HOWLING_STRESS", "HOWLING_DPI", "HOWLING_LATENCY"]
            .iter()
            .any(|key| std::env::var_os(key).is_some())
    {
        [1920., 1080.]
    } else {
        [1366., 768.]
    };
    let viewport = egui::ViewportBuilder::default();
    #[cfg(feature = "gui-test")]
    let viewport = if std::env::var_os("HOWLING_STRESS").is_some() {
        viewport
            .with_position([-4096., -4096.])
            .with_active(false)
            .with_taskbar(false)
            .with_resizable(false)
    } else {
        viewport
    };
    let defaults = howling_persistence::settings::Settings::read();
    let uncapped = defaults.as_ref().is_ok_and(|settings| settings.uncapped)
        || (cfg!(feature = "gui-test") && std::env::var_os("HOWLING_UNCAPPED").is_some());
    let options = eframe::NativeOptions {
        viewport: viewport
            .with_icon(egui::IconData {
                rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
                width: 64,
                height: 64,
            })
            .with_inner_size(size)
            .with_min_inner_size([850., 520.]),
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: egui_wgpu::WgpuConfiguration {
            present_mode: if uncapped {
                wgpu::PresentMode::AutoNoVsync
            } else {
                wgpu::PresentMode::AutoVsync
            },
            on_surface_error: Arc::new(|err| match err {
                wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated => {
                    egui_wgpu::SurfaceErrorAction::RecreateSurface
                }
                _ => egui_wgpu::SurfaceErrorAction::SkipFrame,
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    eframe::run_native(
        "HowlingDMM",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, defaults)))),
    )
}
struct Paint(Arc<Canvas>);
fn toggle(groups: &mut Vec<String>, name: String) {
    if let Some(idx) = groups.iter().position(|v| *v == name) {
        groups.remove(idx);
    } else {
        groups.push(name)
    }
}
impl egui_wgpu::CallbackTrait for Paint {
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &egui_wgpu::CallbackResources,
    ) {
        self.0.draw(pass)
    }
}
struct Tab {
    watch: howling_persistence::watch::Watch,
    next_poll: std::time::Instant,
    objects: Option<(u64, Arc<howling_search::Objects>)>,
    journal_id: usize,
    retry_after: Option<std::time::Instant>,
    comparison: Option<Map>,
    comparison_revision: u64,
    bookmarks: Vec<Pos>,
    past: Vec<Camera>,
    future: Vec<Camera>,
    extent: [f32; 2],
    id: usize,
    dme: Option<PathBuf>,
    missing: std::collections::HashSet<Atom>,
    highlights: overlay::Highlights,
    summary: Option<inspector::Summary>,
    hidden: Vec<String>,
    requested: std::collections::HashSet<Atom>,
    restored: Option<howling_persistence::journal::Receipt>,
    recovery_error: Option<std::io::Error>,
    pending: Vec<howling_persistence::journal::Recovery>,
    queued: Option<u64>,
    path: PathBuf,
    source: Arc<Source>,
    doc: Document,
    env: Arc<Environment>,
    index: Arc<Index>,
    atlas: Atlas,
    canvas: Option<Arc<Canvas>>,
    cam: Camera,
    hover: Option<Pos>,
    context_cell: Option<(Pos, Stack)>,
    gesture_revision: u64,
    prefab: Option<(String, Room)>,
    prefab_request: u64,
    prefab_image: Option<egui::TextureHandle>,
    prefab_refresh: bool,
    gesture: Gesture,
    tool: Tool,
}
impl Tab {
    #[cfg(feature = "gui-test")]
    fn load(path: PathBuf, dme: Option<PathBuf>) -> Result<Self, diagnostics::Failure> {
        Self::load_with(path, dme, &Default::default(), None)
    }
    fn load_with(
        path: PathBuf,
        dme: Option<PathBuf>,
        progress: &loading::Progress,
        cached: Option<Arc<Environment>>,
    ) -> Result<Self, diagnostics::Failure> {
        let source = Arc::new(Source::read(std::fs::read(&path)?)?);
        let (pending, recovery_error) = match recovery::pending(&path, &source) {
            Ok(items) => (items, None),
            Err(error) => (vec![], Some(error)),
        };
        let doc = Document::new(source.map.clone());
        let loading::Project { env, index, atlas } =
            loading::Project::build(dme.as_deref(), doc.map(), progress, cached)?;
        let size = doc.map().size();
        let cam = Camera::initial(doc.map());
        Ok(Self {
            watch: Default::default(),
            next_poll: std::time::Instant::now() + std::time::Duration::from_secs(2),
            objects: None,
            journal_id: 0,
            retry_after: None,
            comparison: None,
            comparison_revision: 0,
            bookmarks: vec![],
            past: vec![],
            future: vec![],
            extent: [0., 0.],
            id: 0,
            dme,
            missing: Default::default(),
            highlights: Default::default(),
            summary: None,
            hidden: vec![],
            requested: Default::default(),
            pending,
            restored: None,
            recovery_error,
            queued: Some(0),
            path,
            source,
            doc,
            env,
            index,
            atlas,
            cam,
            canvas: None,
            context_cell: None,
            hover: cam.pick([0., 0.], size),
            gesture_revision: 0,
            prefab: None,
            prefab_request: 0,
            prefab_image: None,
            prefab_refresh: false,
            gesture: Gesture::default(),
            tool: Tool::Pencil,
        })
    }
}
enum Message {
    Definition(String, PathBuf, usize, Vec<(usize, String)>),
    Maps(Box<howling_ui::ProjectMaps>),
    Disk(usize, Arc<Source>, howling_persistence::watch::Watch),
    Prepared(usize, howling_editor::Prepared),
    Replacement(Box<review::Replacement>),
    Large(usize, u64, usize, bool),
    Library(Vec<library::Item>, Option<(usize, String, Room)>),
    Room(usize, String, Room),
    PrefabImage(usize, u64, egui::ColorImage),
    Previews(usize, Vec<(Atom, howling_assets::Thumbnail)>),
    Attached(usize, u64, PathBuf, Box<loading::Project>),
    Mini((usize, u64, u32), howling_renderer::minimap::Mini),
    Notice(String),
    #[cfg(feature = "gui-test")]
    Checked(Box<Tab>),
    Report(usize, u64, howling_ui::Request, Box<review::Report>),
    Palette((usize, u64, String), Vec<(Atom, usize)>),
    Variants(Atom, Vec<howling_assets::Thumbnail>),
    Icons(u64, Vec<howling_assets::Thumbnail>),
    Resized(usize, u64, Map, u32),
    Created(PathBuf, Option<PathBuf>),
    Refreshed(usize, u64, Atlas, Arc<Index>),
    Loaded(Box<Tab>),
    Saved(usize, Snapshot, PathBuf, Arc<Source>, std::io::Result<()>),
    Results(u64, Vec<String>),
    Sprites(usize, howling_assets::Loaded),
    Failed(diagnostics::Failure),
    Panicked,
}
struct App {
    lost: Arc<std::sync::atomic::AtomicBool>,
    title: String,
    warning: Option<(usize, u64, usize, bool)>,
    approved: Option<(usize, u64)>,
    loading_previews: bool,
    preview_owner: usize,
    progress: Option<Arc<loading::Progress>>,
    pending_open: std::collections::VecDeque<documents::Open>,
    palette_key: Option<(usize, u64, String)>,
    mini_key: Option<(usize, u64, u32)>,
    next_id: usize,
    closing: Option<usize>,
    all_tabs: Option<bool>,
    save_queue: Vec<(usize, u64)>,
    pool: jobs::Pool,
    settings: howling_persistence::settings::Settings,
    persist: bool,
    report: review::Report,
    icon_seq: u64,
    room: Option<Room>,
    #[cfg(feature = "gui-test")]
    driver: harness::Driver,
    writer: recovery::Writer,
    tabs: Vec<Tab>,
    active: usize,
    panels: Panels,
    results: Vec<String>,
    status: String,
    rx: mpsc::Receiver<(bool, Message)>,
    seq: u64,
    choose_first: Option<u64>,
    shot: Option<PathBuf>,
    busy: bool,
    confirm: bool,
    allow_close: bool,
}
impl App {
    fn new(
        cc: &eframe::CreationContext<'_>,
        defaults: std::io::Result<howling_persistence::settings::Settings>,
    ) -> Self {
        let ctx = &cc.egui_ctx;
        #[cfg(feature = "gui-test")]
        if let Ok(value) = std::env::var("HOWLING_DPI") {
            ctx.set_pixels_per_point(value.parse().unwrap());
        }
        howling_ui::style(ctx);
        let (tx, rx) = mpsc::sync_channel(16);
        let args = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .collect::<Vec<_>>();
        let persist = defaults.is_ok()
            && if cfg!(feature = "gui-test") {
                std::env::var_os("HOWLING_TEST_SETTINGS").is_some()
                    && std::env::var_os("HOWLING_DATA")
                        .is_some_and(|p| PathBuf::from(p).is_absolute())
            } else {
                std::env::var_os("HOWLING_CAPTURE").is_none()
            };
        let settings = defaults.unwrap_or_default();
        let lang = std::env::var("HOWLING_LANG")
            .ok()
            .as_deref()
            .and_then(Lang::parse)
            .or_else(|| settings.language.as_deref().and_then(Lang::parse))
            .unwrap_or_else(Lang::system);
        let layout = howling_ui::Layout {
            uncapped: settings.uncapped,
            zone_icons: settings.zone_icons.unwrap_or(true),
            borders: settings.area_outlines.unwrap_or(true),
            link_camera: settings.link_camera,
            nudge: settings.nudge,
            pan_wheel: settings.pan_wheel,
            swapped: settings.swapped,
            hidden: settings.hidden,
            widths: settings.widths,
            pins: settings.pins.clone(),
            favorites: settings.favorites.clone(),
            brushes: settings.brushes.clone(),
            ..Default::default()
        };
        let lost = Arc::new(std::sync::atomic::AtomicBool::new(false));
        if let Some(gpu) = &cc.wgpu_render_state {
            let flag = lost.clone();
            let wake = ctx.clone();
            gpu.device.set_device_lost_callback(move |reason, _| {
                if matches!(reason, wgpu::DeviceLostReason::Unknown) {
                    flag.store(true, std::sync::atomic::Ordering::Release);
                    wake.request_repaint();
                }
            });
        }
        let mut app = Self {
            lost,
            title: String::new(),
            warning: None,
            approved: None,
            loading_previews: false,
            preview_owner: 0,
            progress: None,
            pending_open: Default::default(),
            palette_key: None,
            mini_key: None,
            next_id: 0,
            closing: None,
            all_tabs: None,
            save_queue: vec![],
            pool: jobs::Pool::start(tx, ctx.clone()),
            persist,
            report: Default::default(),
            icon_seq: 0,
            room: None,
            #[cfg(feature = "gui-test")]
            driver: Default::default(),
            writer: recovery::Writer::start(ctx.clone()),
            tabs: vec![],
            active: 0,
            panels: Panels {
                logo: ctx.load_texture(
                    "howlingvoid",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [192, 192],
                        include_bytes!(concat!(env!("OUT_DIR"), "/brand.rgba")),
                    ),
                    egui::TextureOptions::LINEAR,
                ),
                mark: ctx.load_texture(
                    "howlingvoid-small",
                    egui::ColorImage::from_rgba_unmultiplied(
                        [24, 24],
                        include_bytes!(concat!(env!("OUT_DIR"), "/mark.rgba")),
                    ),
                    egui::TextureOptions::LINEAR,
                ),
                library: Default::default(),
                variants: Default::default(),
                variables: Default::default(),
                expanded: Default::default(),
                previews: Default::default(),
                commands: howling_ui::Commands::new(settings.shortcuts.clone()),
                navigation: Default::default(),
                project_maps: None,
                layout,
                review: howling_ui::Review {
                    req: howling_ui::Request {
                        rules: [true; 4],
                        ..Default::default()
                    },
                    ..Default::default()
                },
                inspector: Default::default(),
                groups: ["/area", "/turf", "/obj", "/mob"]
                    .map(String::from)
                    .to_vec(),
                dimensions: None,
                lang,
                query: std::env::var("HOWLING_QUERY").unwrap_or_default(),
                brush: String::new(),
                sample: None,
                grid: settings.grid,
            },
            settings,
            results: vec![],
            status: String::new(),
            rx,
            seq: 0,
            choose_first: None,
            shot: std::env::var_os("HOWLING_CAPTURE").map(PathBuf::from),
            busy: false,
            confirm: false,
            allow_close: false,
        };
        for stored in &app.settings.variants {
            if !stored.path.starts_with('/')
                || stored
                    .path
                    .chars()
                    .any(|c| !(c == '/' || c == '_' || c.is_alphanumeric()))
                || stored
                    .vars
                    .iter()
                    .any(|(k, v)| !howling_formats::valid_override(k, v))
            {
                continue;
            }
            let mut a = Atom::new(stored.path.as_str());
            for (k, v) in &stored.vars {
                a.set(k, Some(v));
            }
            app.panels.variants.items.push(a);
        }
        app.panels.library.pinned = app.settings.pinned_rooms.clone();
        app.panels.library.recent = app.settings.recent_rooms.clone();
        app.panels.commands.legacy = app.settings.legacy_controls;
        app.panels.library.hidden = app.settings.hidden_rooms.clone();
        app.panels.library.sets = app.settings.sets.clone();
        for group in &app.settings.groups {
            if group.starts_with('/') && !app.panels.groups.contains(group) {
                app.panels.groups.push(group.clone());
            }
        }
        app.pool.submit(jobs::Kind::Library, library::read);
        app.pending_open.extend(documents::batch(args.into_iter()));
        app
    }
    fn job(&mut self, _ctx: &egui::Context, f: impl FnOnce() -> Message + Send + 'static) {
        if !self.pool.submit(jobs::Kind::Task, f) {
            self.busy = false;
            self.progress = None;
            self.status = self
                .panels
                .lang
                .text(
                    "Очередь заполнена. Повторите операцию.",
                    "Queue full. Try again.",
                )
                .into()
        }
    }
}
impl eframe::App for App {
    fn on_exit(&mut self) {
        self.finish_journals();
        #[cfg(feature = "gui-test")]
        eprintln!("eframe on_exit allow_close={}", self.allow_close);
        if !self.persist {
            return;
        }
        self.remember_panels();
        let p = &mut self.settings;
        p.grid = self.panels.grid;
        p.uncapped = self.panels.layout.uncapped;
        p.language = Some(self.panels.lang.code().into());
        let layout = &self.panels.layout;
        p.variants = self
            .panels
            .variants
            .items
            .iter()
            .map(|a| howling_persistence::settings::SavedBrush {
                path: a.path.to_string(),
                vars: a
                    .vars
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            })
            .collect();
        p.pins = layout.pins.clone();
        p.favorites = layout.favorites.clone();
        p.brushes = layout.brushes.clone();
        p.widths = layout.widths;
        p.hidden = layout.hidden;
        p.swapped = layout.swapped;
        p.groups = self.panels.groups.clone();
        p.pinned_rooms = self.panels.library.pinned.clone();
        p.recent_rooms = self.panels.library.recent.clone();
        p.hidden_rooms = self.panels.library.hidden.clone();
        p.sets = self.panels.library.sets.clone();
        p.zone_icons = Some(layout.zone_icons);
        p.area_outlines = Some(layout.borders);
        p.link_camera = layout.link_camera;
        p.nudge = layout.nudge;
        p.pan_wheel = layout.pan_wheel;
        p.legacy_controls = self.panels.commands.legacy;
        p.shortcuts = self.panels.commands.shortcuts.clone();
        for t in &self.tabs {
            let view = p.maps.entry(t.path.clone()).or_default();
            view.center = t.cam.center;
            view.zoom = t.cam.zoom;
            view.z = t.cam.z;
            view.environment = t.dme.clone();
            view.bookmarks = t.bookmarks.iter().map(|p| [p.x, p.y, p.z]).collect();
        }
        if let Err(e) = p.write() {
            eprintln!("{e}")
        }
    }
    // Capture a reproducible initial view independent of the desktop pointer.
    // Keep platform and GPU events, including the requested screenshot.
    #[cfg(not(feature = "gui-test"))]
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        if self.shot.is_some() {
            input.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::PointerMoved(_)
                        | egui::Event::PointerButton { .. }
                        | egui::Event::MouseMoved(_)
                        | egui::Event::MouseWheel { .. }
                        | egui::Event::Zoom(_)
                )
            });
        }
    }
    #[cfg(feature = "gui-test")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if !self.busy && !self.results.is_empty() {
            self.driver.feed(ctx, input, &self.tabs[self.active]);
        }
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(feature = "gui-test")]
        if ctx.input(|i| i.viewport().close_requested()) {
            eprintln!("viewport close requested")
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.pending_open.clear();
            if let Some(progress) = &self.progress {
                progress.cancel();
            }
        }
        self.receive(ctx);
        let simulate = cfg!(feature = "gui-test")
            && std::env::var_os("HOWLING_TEST_LOSS").is_some()
            && self.tabs.iter().any(|t| t.doc.dirty());
        if simulate || self.lost.load(std::sync::atomic::Ordering::Acquire) {
            let unconfirmed = self.finish_journals();
            if !self.allow_close {
                let lang = self.panels.lang;
                let mut message = lang.text("Потеряно графическое устройство. Перезапустите редактор и откройте карты для восстановления из журнала.","Graphics device lost. Restart the editor and reopen maps to recover from their journals.").to_owned();
                for path in unconfirmed {
                    let Some(t) = self.tabs.iter().find(|t| t.path == path) else {
                        continue;
                    };
                    message.push_str(&format!("\n{}\n", path.display()));
                    match howling_persistence::emergency_copy(&std::env::temp_dir(), t.doc.map()) {
                        Ok(file) => message.push_str(&format!(
                            "{} {}",
                            lang.text("Аварийная копия в формате DMM", "Emergency DMM copy"),
                            file.display()
                        )),
                        Err(e) => message.push_str(&format!(
                            "{} · {}",
                            lang.text(
                                "Последние правки не записаны",
                                "Latest changes were not saved"
                            ),
                            diagnostics::describe(lang, &e)
                        )),
                    }
                }
                if simulate {
                    eprintln!("{message}")
                } else {
                    rfd::MessageDialog::new()
                        .set_title("HowlingDMM")
                        .set_level(rfd::MessageLevel::Error)
                        .set_description(message)
                        .show();
                }
            }
            self.allow_close = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        ctx.input(|i| {
            if !i.raw.dropped_files.is_empty() {
                self.pending_open.extend(documents::batch(
                    i.raw.dropped_files.iter().filter_map(|f| f.path.clone()),
                ))
            }
        });
        let blocked = self.all_tabs.is_some()
            || self.confirm
            || self.closing.is_some()
            || self.warning.is_some()
            || self
                .tabs
                .get(self.active)
                .is_some_and(|t| !t.pending.is_empty());
        if !self.busy
            && !blocked
            && let Some(path) = self.pending_open.pop_front()
        {
            self.open_with(ctx, path)
        }
        if self.progress.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100))
        }
        if let Some(t) = self.tabs.get_mut(self.active) {
            if t.gesture
                .selection
                .is_some_and(|s| !t.doc.map().size().contains(s.max))
            {
                t.gesture = Default::default();
            }
            if t.tool != Tool::Paste {
                t.prefab = None;
                t.prefab_image = None;
            }
            let inspector = &mut self.panels.inspector;
            if let Some((pos, idx)) = inspector.target
                && let Some(previous) = &inspector.stack
                && t.doc.map().get(pos) != Some(previous)
            {
                if let Some(now) = t.doc.map().get(pos)
                    && now.len() == previous.len()
                    && now.get(idx).is_some()
                    && now
                        .iter()
                        .zip(previous.iter())
                        .all(|(a, b)| a.path == b.path)
                {
                    inspector.value = now[idx].get(&inspector.key).unwrap_or_default().into();
                    inspector.fields = t.env.variables(&now[idx]);
                    inspector.stack = Some(now.clone());
                } else {
                    *inspector = Default::default();
                }
            }
            inspector::summarize(t, inspector);
            inspector::sync_fields(t, &mut self.panels);
            let review = &mut self.panels.review;
            if review.revision != t.doc.revision()
                || !review.ready
                || !review.open
                || review.owner != self.active
                || !self.report.scope.matches(t)
            {
                review.clear();
                self.report = Default::default();
                t.highlights.clear();
                if t.comparison.take().is_some() {
                    t.canvas = None
                }
            }
            t.cam.z = t.cam.z.min(t.doc.map().size().z)
        }
        let tab = self.tabs.get(self.active);
        if let Some(t) = tab
            && !self.panels.brush.is_empty()
        {
            let key = (t.id, t.doc.revision(), self.panels.brush.clone());
            if self.palette_key.as_ref() != Some(&key) {
                if self
                    .palette_key
                    .as_ref()
                    .is_none_or(|old| old.0 != key.0 || old.2 != key.2)
                {
                    self.panels.variants.clear_palette();
                }
                let map = t.doc.map().clone();
                let request = key.clone();
                if self.pool.submit(jobs::Kind::Palette, move || {
                    let rows = map.prefabs(&request.2);
                    Message::Palette(request, rows)
                }) {
                    self.palette_key = Some(key);
                }
            }
        }
        if self.panels.navigation.show
            && let Some(t) = tab
        {
            let key = (t.id, t.doc.revision(), t.cam.z);
            if self.mini_key != Some(key) {
                let map = t.doc.snapshot().map;
                if self.pool.submit(jobs::Kind::Mini, move || {
                    Message::Mini(key, howling_renderer::minimap::Mini::build(&map, key.2))
                }) {
                    self.mini_key = Some(key);
                }
            }
        }
        let actions = self.panels.show(
            ctx,
            View {
                stats: tab.map(|t| howling_ui::ProjectStats {
                    files: t.env.files.len(),
                    types: t.env.types.len(),
                    missing: &t.env.missing,
                    errors: t.atlas.errors.len(),
                    tile: t.atlas.tile,
                    texture: t.atlas.data.len(),
                    gpu: t.canvas.as_ref().map_or(0, |c| c.cache_bytes()),
                }),
                disk_notice: tab.and_then(|t| {
                    use howling_persistence::watch::State;
                    match t.watch.state {
                        State::Current => None,
                        State::Modified => Some(
                            self.panels
                                .lang
                                .message(howling_localization::Key::External),
                        ),
                        State::Unavailable => Some(self.panels.lang.text(
                            "Файл недоступен. Сохраните копию.",
                            "File unavailable. Save a copy.",
                        )),
                    }
                }),
                comparison: tab.and_then(|t| t.comparison.as_ref()),
                tree: tab.map(|t| t.index.children()),
                progress: self.progress.as_ref().map(|p| p.state()),
                connected: tab.is_some_and(|t| t.dme.is_some()),
                bookmarks: tab.map_or(&[], |t| &t.bookmarks),
                center: tab.map_or([0., 0.], |t| t.cam.center),
                extent: tab.map_or([0., 0.], |t| t.extent),
                detail: tab.and_then(|t| inspector::detail(t, &self.panels.inspector)),
                hidden: tab.map_or(&[], |t| &t.hidden),
                tabs: self
                    .tabs
                    .iter()
                    .map(|t| {
                        format!(
                            "{}{}",
                            t.path.file_name().unwrap_or_default().to_string_lossy(),
                            if t.doc.dirty() { " *" } else { "" }
                        )
                    })
                    .collect(),
                selected: self.active,
                clipboard: self.room.is_some(),
                selection: tab.and_then(|t| t.gesture.selection),
                prefab_image: tab.and_then(|t| t.prefab_image.as_ref()),
                prefab: tab.and_then(|t| {
                    t.prefab
                        .as_ref()
                        .map(|(name, r)| (name.as_str(), r.width, r.height))
                }),
                tool: tab.map_or(Tool::Pencil, |t| t.tool),
                doc: tab.map(|t| &t.doc),
                pos: tab.and_then(|t| t.hover),
                zoom: tab.map_or(1., |t| t.cam.zoom / t.atlas.tile as f32),
                z: tab.map_or(1, |t| t.cam.z),
                results: &self.results,
                status: &self.status,
            },
        );
        if !blocked {
            for a in actions {
                self.action(ctx, a)
            }
        }
        let lang = self.panels.lang;
        #[cfg(feature = "gui-test")]
        self.stress(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(12, 16, 22)))
            .show(ctx, |ui| {
                if let Some(t) = self.tabs.get_mut(self.active) {
                    if let Some(action) = t.show(
                        ui,
                        frame.wgpu_render_state().unwrap(),
                        &mut self.panels,
                        self.room.as_ref(),
                        !cfg!(feature = "gui-test") && self.shot.is_some(),
                    ) {
                        self.action(ctx, action)
                    }
                } else {
                    if let Some(a) = howling_ui::welcome(
                        ui,
                        &self.panels.logo,
                        lang,
                        &self.settings.recent,
                        self.busy,
                    ) {
                        self.action(ctx, a)
                    }
                }
            });
        let title = self.tabs.get(self.active).map_or_else(
            || "HowlingDMM".to_string(),
            |t| {
                format!(
                    "{}{} — HowlingDMM",
                    t.path.file_name().unwrap_or_default().to_string_lossy(),
                    if t.doc.dirty() { " *" } else { "" }
                )
            },
        );
        if self.title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
        self.maintain(ctx);
        if let Some((id, rev, count, resized)) = self.warning {
            if self
                .tabs
                .get(self.active)
                .is_some_and(|t| t.id == id && t.doc.revision() == rev)
            {
                egui::Modal::new(egui::Id::new("large-save")).show(ctx, |ui| {
                    ui.heading(
                        lang.text("Проверьте объём изменений", "Review the extent of changes"),
                    );
                    if resized {
                        ui.label(lang.text(
                            "Изменились размеры карты или число уровней.",
                            "Map dimensions or level count changed.",
                        ));
                    } else {
                        ui.label(lang.changed_cells(count));
                    }
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(lang.text("Показать изменения", "Show changes"))
                            .clicked()
                        {
                            self.save_queue.clear();
                            self.warning = None;
                            self.panels.review.req.scope = 0;
                            self.panels.review.req.filter = 0;
                            self.action(ctx, Action::Review(howling_ui::Mode::Changes));
                        }
                        if ui.button(lang.text("Сохранить", "Save")).clicked() {
                            self.warning = None;
                            self.approved = Some((id, rev));
                            self.action(ctx, Action::Save);
                        }
                        if ui.button(lang.text("Отмена", "Cancel")).clicked() {
                            self.save_queue.clear();
                            self.warning = None
                        }
                    });
                });
            } else {
                self.save_queue.clear();
                self.warning = None;
                self.status = lang
                    .text(
                        "Карта изменилась. Повторите сохранение.",
                        "Map changed. Save again.",
                    )
                    .into();
            }
        }
        if let Some(save) = self.all_tabs {
            egui::Modal::new(egui::Id::new("batch-tabs")).show(ctx, |ui| {
                ui.heading(if save {
                    lang.text("Сохранить все изменённые карты?", "Save all modified maps?")
                } else {
                    lang.text("Закрыть все карты?", "Close all maps?")
                });
                let dirty = self
                    .tabs
                    .iter()
                    .filter(|t| t.doc.dirty())
                    .collect::<Vec<_>>();
                if !dirty.is_empty() {
                    ui.label(lang.text("Несохранённые изменения", "Unsaved changes"));
                    egui::ScrollArea::vertical()
                        .max_height(240.)
                        .show(ui, |ui| {
                            for t in &dirty {
                                ui.label(t.path.display().to_string());
                            }
                        });
                }
                let label = if save {
                    lang.text("Сохранить все", "Save all")
                } else if dirty.is_empty() {
                    lang.text("Закрыть все", "Close all")
                } else {
                    lang.text(
                        "Закрыть все без сохранения",
                        "Discard all changes and close",
                    )
                };
                if ui.button(lang.text("Отмена", "Cancel")).clicked()
                    || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    self.all_tabs = None;
                } else if ui
                    .add_enabled(!self.busy, egui::Button::new(label))
                    .clicked()
                {
                    self.all_tabs = None;
                    if save {
                        self.save_queue = dirty
                            .iter()
                            .rev()
                            .map(|t| (t.id, t.doc.revision()))
                            .collect();
                        self.save_next(ctx);
                    } else {
                        while !self.tabs.is_empty() {
                            self.close_tab(ctx, self.tabs.len() - 1);
                        }
                    }
                }
            });
        }
        if let Some(i) = self.closing {
            egui::Modal::new(egui::Id::new("tab-close")).show(ctx, |ui| {
                ui.heading(lang.text("Есть несохранённые изменения", "Unsaved changes"));
                ui.label(self.tabs[i].path.display().to_string());
                if ui.button(lang.text("Вернуться", "Back")).clicked() {
                    self.closing = None
                }
                if ui
                    .button(lang.text("Закрыть без сохранения", "Discard and close"))
                    .clicked()
                {
                    self.closing = None;
                    self.close_tab(ctx, i)
                }
            });
        }
        if self.busy && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.status = lang
                .text(
                    "Дождитесь окончания операции",
                    "Wait for the operation to finish",
                )
                .into();
        } else if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && self.tabs.iter().any(|t| t.doc.dirty())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = true
        }
        if self.confirm {
            egui::Modal::new(egui::Id::new("app-close")).show(ctx, |ui| {
                ui.heading(lang.text("Есть несохранённые изменения", "Unsaved changes"));
                if ui.button(lang.text("Вернуться", "Back")).clicked() {
                    self.confirm = false
                }
                if ui
                    .button(lang.text("Выйти без сохранения", "Discard and quit"))
                    .clicked()
                {
                    self.allow_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                }
            });
        }
        #[cfg(feature = "gui-test")]
        if self.panels.review.ready
            && self.panels.review.req.mode == howling_ui::Mode::Changes
            && self.shot.is_some()
        {
            eprintln!(
                "diff rows={} dirty={}",
                self.panels.review.rows.len(),
                self.tabs[self.active].doc.dirty()
            );
        }
        #[cfg(feature = "gui-test")]
        if !self.driver.ready() {
            return;
        }
        if let Some(path) = &self.shot
            && !self.loading_previews
            && (!self.results.is_empty() || self.tabs.is_empty())
            && !self.busy
        {
            if let Some(image) = ctx.input(|i| {
                i.events.iter().find_map(|e| {
                    if let egui::Event::Screenshot {
                        image, user_data, ..
                    } = e
                        && user_data.data.is_none()
                    {
                        Some(image.clone())
                    } else {
                        None
                    }
                })
            }) {
                if let Err(error) = howling_persistence::write_new(path, |file| {
                    let mut enc =
                        png::Encoder::new(file, image.width() as u32, image.height() as u32);
                    enc.set_color(png::ColorType::Rgba);
                    enc.set_depth(png::BitDepth::Eight);
                    let mut writer = enc.write_header()?;
                    writer.write_image_data(
                        &image
                            .pixels
                            .iter()
                            .flat_map(|p| p.to_array())
                            .collect::<Vec<_>>(),
                    )?;
                    writer.finish()?;
                    Ok(())
                }) {
                    eprintln!("{}: {error}", path.display());
                }
                self.shot = None;
                #[cfg(feature = "gui-test")]
                if std::env::var_os("HOWLING_CLICKS").is_some() {
                    self.allow_close = true
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                ctx.request_repaint()
            }
        }
    }
}
