mod variables;
pub use variables::{FieldTarget, Variables};
mod projects;
pub use projects::ProjectMaps;
mod variants;
pub use variants::Variants;
mod context;
pub use context::instance_menu;
mod commands;
mod icons;
mod inspector;
pub use commands::Commands;
mod navigation;
pub use navigation::Navigation;
mod layout;
mod library;
pub use layout::*;
pub use library::{Card, Library};
mod review;
use egui::{Color32, RichText};
use howling_core::*;
use howling_editor::Document;
use howling_localization::Lang;
use howling_tools::{Tool, Transform};
pub use inspector::*;
pub use review::*;
pub fn tool_name(lang: Lang, tool: Tool) -> &'static str {
    match tool {
        Tool::Pencil => lang.text("Карандаш", "Pencil"),
        Tool::Erase => lang.text("Ластик", "Erase"),
        Tool::Pick => lang.text("Пипетка", "Pick"),
        Tool::Line => lang.text("Линия", "Line"),
        Tool::Rect => lang.text("Рамка", "Rectangle"),
        Tool::Fill => lang.text("Заливка", "Fill"),
        Tool::Select => lang.text("Выделить", "Select"),
        Tool::BoxFill | Tool::BoxReplace | Tool::BorderReplace => lang.text("Область", "Box fill"),
        Tool::Move => lang.text("Сдвиг", "Move"),
        Tool::PaintReplace | Tool::Replace => lang.text("Замена", "Replace"),
        Tool::Clear => lang.text("Очистка", "Clear"),
        Tool::Paste => lang.text("Вставить", "Paste"),
    }
}
pub fn recovery(
    ctx: &egui::Context,
    lang: Lang,
    rows: &[(u64, bool, bool, Option<u64>)],
) -> Option<Option<usize>> {
    let mut choice = None;
    egui::Modal::new(egui::Id::new("recover")).show(ctx, |ui| {
        ui.heading(lang.text("Восстановление карты", "Recover map"));
        ui.label(lang.text(
            "Выберите версию. Файл на диске останется без изменений.",
            "Choose a version. The original file stays unchanged.",
        ));
        for (i, (rev, torn, conflict, minutes)) in rows.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui
                    .button(format!("{} {rev}", lang.text("Версия", "Revision")))
                    .clicked()
                {
                    choice = Some(Some(i))
                }
                if let Some(minutes) = minutes {
                    ui.weak(format!("{minutes} {}", lang.text("мин назад", "min ago")));
                }
                if *torn {
                    ui.label(lang.text("Оборванная запись пропущена", "Incomplete record skipped"));
                }
                if *conflict {
                    ui.label(lang.text("Исходник изменился", "Source changed"));
                }
            });
        }
        if ui
            .button(lang.text("Открыть файл с диска", "Open from disk"))
            .clicked()
        {
            choice = Some(None)
        }
    });
    choice
}
pub enum Action {
    StackEdit(Pos, usize, Stack, howling_tools::StackEdit),
    FindAtom(Atom, bool),
    Definition(String),
    NextHit(bool),
    ShowAll,
    Favorite(String),
    Variants(Option<Atom>),
    BrushSlot(usize),
    CycleTab(bool),
    Deselect,
    RemoveSelection(bool),
    Pan(i32, i32),
    Zoom(f32),
    GoTo,
    FocusTypes,
    ResetLayout,
    Below,
    CloseActive,
    AllTabs(bool),
    Quit,
    Sample(Atom),
    Flood(Pos, Atom),
    Stroke(std::collections::BTreeMap<Pos, Stack>),
    Clean,
    Side(u8),
    Prefabs(bool),
    PrefabMode,
    Slot(usize),
    ImportPrefab,
    ExportPrefab(String),
    StoreRoom(String),
    LoadRoom(String),
    Previews(Vec<Atom>),
    Cancel,
    Full,
    Review(Mode),
    History(bool),
    Bookmark(Option<Pos>),
    Close(usize),
    Recent(std::path::PathBuf),
    Project,
    ProjectMaps,
    Variables,
    OpenFields(bool),
    KeepBrush(Atom),
    SetField(FieldTarget, String, Option<String>),
    BrowseMaps(std::path::PathBuf),
    OpenMaps(std::path::PathBuf, Vec<std::path::PathBuf>),
    NewDialog,
    Export(u8),
    Scan(Request),
    Jump(Pos),
    Revert(usize),
    Preview,
    Replace,
    Resolve(bool),
    MergeCopy,
    Inspect(Pos, usize),
    Variable(Option<String>),
    New(Pos, bool),
    Convert(bool),
    Structure(howling_tools::Structure),
    Hide(String),
    Lock(String),
    Tool(Tool),
    Level(u32),
    CopyRoom,
    MoveRoom,
    Transform(Transform),
    Open,
    Save,
    Copy,
    Undo,
    Redo,
    Choose(String),
    Query,
    ChooseFirst,
    Tab(usize),
    Grid,
}
pub struct ProjectStats<'a> {
    pub files: usize,
    pub types: usize,
    pub missing: &'a [std::path::PathBuf],
    pub errors: usize,
    pub tile: u32,
    pub texture: usize,
    pub gpu: u64,
}
pub struct View<'a> {
    pub stats: Option<ProjectStats<'a>>,
    pub disk_notice: Option<&'static str>,
    pub comparison: Option<&'a Map>,
    pub tree: Option<&'a std::collections::BTreeMap<String, Vec<String>>>,
    pub progress: Option<(usize, usize)>,
    pub connected: bool,
    pub bookmarks: &'a [Pos],
    pub center: [f32; 2],
    pub extent: [f32; 2],
    pub detail: Option<Detail<'a>>,
    pub hidden: &'a [String],
    pub tabs: Vec<String>,
    pub selected: usize,
    pub doc: Option<&'a Document>,
    pub pos: Option<Pos>,
    pub zoom: f32,
    pub z: u32,
    pub tool: Tool,
    pub clipboard: bool,
    pub prefab_image: Option<&'a egui::TextureHandle>,
    pub prefab: Option<(&'a str, u32, u32)>,
    pub selection: Option<howling_tools::Selection>,
    pub results: &'a [String],
    pub status: &'a str,
}
pub struct Panels {
    pub logo: egui::TextureHandle,
    pub mark: egui::TextureHandle,
    pub library: Library,
    pub variants: Variants,
    pub expanded: std::collections::BTreeSet<String>,
    pub previews: std::collections::HashMap<Atom, Option<egui::TextureHandle>>,
    pub commands: Commands,
    pub navigation: Navigation,
    pub project_maps: Option<ProjectMaps>,
    pub layout: Layout,
    pub review: Review,
    pub inspector: Inspector,
    pub variables: Variables,
    pub dimensions: Option<(bool, Pos, [u32; 2], bool)>,
    pub groups: Vec<String>,
    pub lang: Lang,
    pub query: String,
    pub brush: String,
    pub sample: Option<Atom>,
    pub grid: bool,
}
pub const MINT: Color32 = Color32::from_rgb(89, 232, 198);
const INK: Color32 = Color32::from_rgb(12, 16, 25);
const SURFACE: Color32 = Color32::from_rgb(33, 41, 58);
const LINE: Color32 = Color32::from_rgb(48, 58, 77);
const MUTED: Color32 = Color32::from_rgb(155, 172, 198);
pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = Color32::from_rgb(22, 28, 41);
    v.window_fill = Color32::from_rgb(26, 33, 48);
    v.extreme_bg_color = INK;
    v.faint_bg_color = SURFACE;
    v.selection.bg_fill = Color32::from_rgb(24, 78, 79);
    v.selection.stroke = egui::Stroke::new(1_f32, MINT);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1_f32, LINE);
    v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(214, 224, 242);
    v.widgets.inactive.fg_stroke.color = Color32::from_rgb(191, 205, 227);
    v.widgets.inactive.weak_bg_fill = SURFACE;
    v.widgets.inactive.bg_fill = LINE;
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(47, 61, 83);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1_f32, Color32::from_rgb(86, 109, 144));
    v.widgets.active.weak_bg_fill = Color32::from_rgb(30, 91, 92);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = 5.into();
    }
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.button_padding = egui::vec2(10., 6.);
        s.spacing.item_spacing = egui::vec2(7., 6.);
    });
}
impl Panels {
    pub fn show(&mut self, ctx: &egui::Context, mut v: View<'_>) -> Vec<Action> {
        let mut actions = vec![];
        let lang = self.lang;
        let t = |r, e| lang.text(r, e);
        if let Some((new, mut size, mut anchor, mut tgm)) = self.dimensions {
            let mut close = false;
            egui::Modal::new(egui::Id::new("dimensions")).show(ctx, |ui| {
                ui.heading(if new {
                    t("Новая карта", "New map")
                } else {
                    t("Размер карты", "Map dimensions")
                });
                ui.horizontal(|ui| {
                    for (axis, n) in [
                        ("X ", &mut size.x),
                        ("Y ", &mut size.y),
                        ("Z ", &mut size.z),
                    ] {
                        ui.add(egui::DragValue::new(n).range(1..=4096).prefix(axis));
                    }
                });
                if new {
                    ui.checkbox(&mut tgm, "TGM");
                } else {
                    ui.label(t("Якорь", "Anchor"));
                    for y in (0..3).rev() {
                        ui.horizontal(|ui| {
                            for x in 0..3 {
                                let label = if anchor == [x, y] { "●" } else { "○" };
                                ui.selectable_value(&mut anchor, [x, y], label);
                            }
                        });
                    }
                    if let Some(doc) = v.doc
                        && !size.contains(doc.map().size())
                    {
                        ui.colored_label(
                            Color32::LIGHT_RED,
                            t(
                                "Содержимое за границами будет удалено.",
                                "Content outside the new bounds will be removed.",
                            ),
                        );
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button(t("Применить", "Apply")).clicked() {
                        actions.push(if new {
                            Action::New(size, tgm)
                        } else {
                            Action::Structure(howling_tools::Structure::Resize { size, anchor })
                        });
                        close = true
                    }
                    if ui.button(t("Отмена", "Cancel")).clicked() {
                        close = true
                    }
                });
            });
            self.dimensions = (!close).then_some((new, size, anchor, tgm));
        }
        let picking = self.project_maps.is_some();
        if self
            .project_maps
            .as_mut()
            .is_some_and(|picker| picker.show(ctx, lang, &mut actions))
        {
            self.project_maps = None;
        }
        self.navigation.jump_dialog(ctx, &v, lang, &mut actions);
        if v.doc.is_some() {
            self.variables
                .show(ctx, lang, &mut self.layout.pins, &mut actions);
        }
        if !picking && self.dimensions.is_none() && self.navigation.jump.is_none() {
            self.commands.show(
                ctx,
                lang,
                v.z,
                v.doc.map_or(1, |d| d.map().size().z),
                &mut actions,
                &mut self.layout,
            )
        } else {
            self.commands.clear_held();
        }
        if v.tool == Tool::Paste && self.commands.held_binding().is_some() {
            actions.push(Action::Tool(Tool::Pencil));
            v.tool = Tool::Pencil;
        }
        v.tool = self.commands.modified(v.tool, ctx.input(|i| i.modifiers));
        self.variants.show(ctx, lang, &mut actions, &self.commands);
        let compact = ctx.content_rect().width() < 1350.;
        egui::TopBottomPanel::top("bar")
            .frame(
                egui::Frame::new()
                    .fill(INK)
                    .inner_margin(egui::Margin::symmetric(8, 0)),
            )
            .show(ctx, |ui| {
                ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                ui.add_space(5.);
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::Image::new(&self.mark).fit_to_exact_size(egui::Vec2::splat(23.)));
                    ui.label(
                        RichText::new("HowlingDMM")
                            .strong()
                            .size(17.)
                            .color(Color32::WHITE),
                    );
                    ui.separator();
                    if v.doc.is_none() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            icons::language_button(ui, &mut self.lang);
                            ui.weak(format!("v{}", env!("CARGO_PKG_VERSION")));
                            ui.separator();
                            icons::project_links(ui, lang);
                        });
                        return;
                    }
                    self.layout.menu(ui, lang);
                    if v.doc.is_some() {
                        self.library.menu(ui, lang, &mut self.layout, &mut actions)
                    }
                    if ui
                        .button(t("Команды", "Commands"))
                        .on_hover_text(self.commands.binding("Ctrl+Shift+P"))
                        .clicked()
                    {
                        self.commands.open = true
                    }
                    self.navigation.menu(ui, &v, lang, &mut actions);
                    if ui
                        .selectable_label(self.review.open, t("Анализ", "Review"))
                        .clicked()
                    {
                        self.review.open = !self.review.open;
                    }
                    ui.menu_button(t("Карта", "Map"), |ui| {
                        if ui
                            .button(t("Карты проекта…", "Project maps…"))
                            .on_hover_text(self.commands.binding("Ctrl+Shift+O"))
                            .clicked()
                        {
                            actions.push(Action::ProjectMaps);
                            ui.close();
                        }
                        if ui.button(t("Создать…", "Create…")).clicked() {
                            self.dimensions = Some((true, Pos::new(32, 32, 1), [1, 1], true));
                            ui.close()
                        }
                        if let Some(doc) = v.doc {
                            if ui
                                .button(t("Подключить окружение…", "Attach environment…"))
                                .clicked()
                            {
                                actions.push(Action::Project);
                                ui.close()
                            }
                            if let Some(stats) = &v.stats {
                                ui.menu_button(
                                    t("Сведения о проекте", "Project details"),
                                    |ui| {
                                        ui.label(format!(
                                            "{} {}   ·   {} {}",
                                            t("Файлы", "Files"),
                                            stats.files,
                                            t("Типы", "Types"),
                                            stats.types
                                        ));
                                        ui.label(format!(
                                            "{} {} × {} px",
                                            t("Тайл", "Tile"),
                                            stats.tile,
                                            stats.tile
                                        ));
                                        ui.label(format!(
                                            "{} {:.1} MiB",
                                            t("Атлас CPU", "CPU atlas"),
                                            stats.texture as f64 / 1048576.
                                        ));
                                        ui.label(format!(
                                            "{} {:.1} MiB",
                                            t("Атлас и геометрия GPU", "GPU atlas and geometry"),
                                            stats.gpu as f64 / 1048576.
                                        ));
                                        ui.label(format!(
                                            "{} {}",
                                            t("Подстановки кадров", "Fallback sprites"),
                                            stats.errors
                                        ));
                                        if !stats.missing.is_empty() {
                                            ui.colored_label(
                                                Color32::GOLD,
                                                t(
                                                    "Не удалось открыть include",
                                                    "Unreadable includes",
                                                ),
                                            );
                                            egui::ScrollArea::vertical().max_height(180.).show(
                                                ui,
                                                |ui| {
                                                    for path in stats.missing {
                                                        ui.label(path.display().to_string());
                                                    }
                                                },
                                            );
                                        }
                                    },
                                );
                            }
                            ui.menu_button(t("Экспорт PNG", "Export PNG"), |ui| {
                                for (i, label) in [
                                    t("Вся карта", "Whole map"),
                                    t("Текущий Z", "Current Z"),
                                    t("Выделение", "Selection"),
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    if ui.button(label).clicked() {
                                        actions.push(Action::Export(i as u8));
                                        ui.close()
                                    }
                                }
                            });
                            if ui.button(t("Размер…", "Resize…")).clicked() {
                                self.dimensions = Some((false, doc.map().size(), [1, 1], true));
                                ui.close()
                            }
                            use howling_tools::Structure;
                            if ui.button(t("Добавить Z", "Add Z")).clicked() {
                                actions.push(Action::Structure(Structure::Append));
                                ui.close()
                            }
                            if ui.button(t("Дублировать Z", "Duplicate Z")).clicked() {
                                actions.push(Action::Structure(Structure::Duplicate(v.z)));
                                ui.close()
                            }
                            if doc.map().size().z > 1 {
                                ui.menu_button(t("Удалить Z…", "Delete Z…"), |ui| {
                                    if ui
                                        .button(t(
                                            "Удалить уровень с содержимым",
                                            "Remove level and all its contents",
                                        ))
                                        .clicked()
                                    {
                                        actions.push(Action::Structure(Structure::Delete(v.z)));
                                        ui.close()
                                    }
                                });
                            }
                            ui.separator();
                            for (title, tgm) in [
                                (t("Копия в DMM…", "Convert to DMM…"), false),
                                (t("Копия в TGM…", "Convert to TGM…"), true),
                            ] {
                                if ui.button(title).clicked() {
                                    actions.push(Action::Convert(tgm));
                                    ui.close()
                                }
                            }
                        }
                    });
                    if let Some(doc) = v.doc {
                        ui.menu_button(t("Слои", "Layers"), |ui| {
                            ui.checkbox(
                                &mut self.layout.below,
                                t("Показать нижний Z", "Show level below"),
                            )
                            .on_hover_text(self.commands.binding("Ctrl+0"));
                            if ui
                                .button(t("Показать все слои", "Show all layers"))
                                .clicked()
                            {
                                actions.push(Action::ShowAll);
                                ui.close();
                            }
                            ui.checkbox(
                                &mut self.layout.zone_icons,
                                t("Значки зон из DMI", "DMI area icons"),
                            );
                            ui.checkbox(&mut self.layout.borders, t("Границы зон", "Area borders"));
                            ui.checkbox(
                                &mut self.layout.mark_hidden,
                                t("Отметить скрытые объекты", "Mark hidden objects"),
                            );
                            ui.separator();
                            egui::Grid::new("layers").show(ui, |ui| {
                                ui.label(t("Тип", "Type"));
                                ui.label(t("Виден", "Visible"));
                                ui.label(t("Защита", "Locked"));
                                ui.end_row();
                                for group in &self.groups {
                                    ui.label(group);
                                    if ui.checkbox(&mut !v.hidden.contains(group), "").changed() {
                                        actions.push(Action::Hide(group.clone()))
                                    }
                                    if ui.checkbox(&mut doc.locks.0.contains(group), "").changed() {
                                        actions.push(Action::Lock(group.clone()))
                                    }
                                    ui.end_row();
                                }
                            });
                            if !self.brush.is_empty()
                                && !self.groups.contains(&self.brush)
                                && ui
                                    .button(t("Добавить тип кисти", "Add brush type"))
                                    .clicked()
                            {
                                self.groups.push(self.brush.clone())
                            }
                        });
                    }
                    ui.separator();
                    let mut file_edit = |ui: &mut egui::Ui| {
                        if ui
                            .button(t("Открыть…", "Open…"))
                            .on_hover_text(self.commands.binding("Ctrl+O"))
                            .clicked()
                        {
                            actions.push(Action::Open)
                        }
                        ui.add_enabled_ui(v.doc.is_some(), |ui| {
                            if ui
                                .add_enabled(
                                    v.doc.is_some_and(Document::dirty),
                                    egui::Button::new(t("Сохранить", "Save")),
                                )
                                .on_hover_text(self.commands.binding("Ctrl+S"))
                                .clicked()
                            {
                                actions.push(Action::Save)
                            }
                            if ui
                                .button(t("Сохранить копию", "Save copy"))
                                .on_hover_text(self.commands.binding("Ctrl+Shift+S"))
                                .clicked()
                            {
                                actions.push(Action::Copy)
                            }
                            ui.separator();
                            if ui
                                .button(t("Отменить", "Undo"))
                                .on_hover_text(self.commands.binding("Ctrl+Z"))
                                .clicked()
                            {
                                actions.push(Action::Undo)
                            }
                            if ui
                                .button(t("Вернуть", "Redo"))
                                .on_hover_text(self.commands.binding("Ctrl+Y"))
                                .clicked()
                            {
                                actions.push(Action::Redo)
                            }
                            if ui.selectable_label(self.grid, t("Сетка", "Grid")).clicked() {
                                actions.push(Action::Grid)
                            }
                        });
                    };
                    if compact {
                        ui.menu_button(t("Файл и правка", "File and edit"), file_edit);
                    } else {
                        file_edit(ui)
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        icons::language_button(ui, &mut self.lang);
                    });
                });
                ui.add_space(4.);
            });
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            if let Some((stage, n)) = v.progress {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(match stage {
                        0 => t("Чтение карты", "Reading map"),
                        1 => t("Загрузка окружения", "Loading environment"),
                        2 => t("Построение индекса", "Building index"),
                        5 => t("Экспорт PNG", "Exporting PNG"),
                        6 => t("Анализ карты", "Analyzing map"),
                        4 => t("Подготовка изменений", "Preparing changes"),
                        _ => t("Декодирование DMI", "Decoding DMI"),
                    });
                    if n > 0 {
                        ui.label(n.to_string());
                    }
                    if ui.button(t("Отмена", "Cancel")).clicked() {
                        actions.push(Action::Cancel)
                    }
                });
                return;
            }
            if let Some(notice) = v.disk_notice {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(Color32::GOLD, notice);
                    if ui.button(t("Сохранить копию", "Save copy")).clicked() {
                        actions.push(Action::Copy)
                    }
                });
            }
            if !v.connected
                && v.doc.is_some()
                && ui
                    .button(t(
                        "Без окружения · Подключить DME",
                        "No environment · Attach DME",
                    ))
                    .clicked()
            {
                actions.push(Action::Project)
            }
            if v.doc.is_none() {
                ui.label(v.status);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if let Some(p) = v.pos {
                    ui.colored_label(MINT, format!("X {}    Y {}    Z {}", p.x, p.y, p.z));
                } else {
                    ui.label(format!("Z {}", v.z));
                }
                ui.separator();
                ui.label(format!("{:.0}%", v.zoom * 100.));
                ui.separator();
                ui.colored_label(MINT, tool_name(lang, v.tool));
                ui.separator();
                let hint = if v.prefab.is_some() && v.status.is_empty() {
                    t(
                        "ЛКМ  Разместить   ·   Ctrl+R  Повернуть   ·   Esc  Завершить",
                        "Click  Place   ·   Ctrl+R  Rotate   ·   Esc  Done",
                    )
                } else if v.status.is_empty() {
                    let gesture = match v.tool {
                        Tool::Pencil if !self.commands.legacy => t(
                            "S — пипетка   D — стереть   R — заменить",
                            "S pick   D erase   R replace",
                        ),
                        Tool::Pencil => t("ЛКМ — рисовать", "LMB paint"),
                        Tool::Erase => t(
                            "ЛКМ — стереть  ·  Alt — всю клетку",
                            "Click to erase  ·  Alt for the whole tile",
                        ),
                        Tool::Pick => t("ЛКМ — взять образец", "LMB sample"),
                        Tool::Line => t("Протяните линию", "Drag a line"),
                        Tool::Rect => t("Растяните рамку", "Drag a rectangle"),
                        Tool::Fill => t("ЛКМ — залить область", "LMB fill region"),
                        Tool::Select => t("Протяните выделение", "Drag to select"),
                        Tool::BoxFill | Tool::BoxReplace | Tool::BorderReplace => t(
                            "Протяните область · Ctrl — контур · Alt — заменить",
                            "Drag area · Ctrl border · Alt replace",
                        ),
                        Tool::Move => t(
                            "Перетащите объект · Shift — сдвиг по пикселям",
                            "Drag object · Shift for pixel offset",
                        ),
                        Tool::PaintReplace | Tool::Replace => {
                            t("ЛКМ — заменить объект", "LMB replace object")
                        }
                        Tool::Clear => t("ЛКМ — очистить клетку", "LMB clear tile"),
                        Tool::Paste => t("ЛКМ — вставить", "LMB paste"),
                    };
                    ui.label(gesture);
                    t(
                        "·    СКМ — панорама    ·    Колесо — масштаб    ·    Esc — отмена",
                        "·    MMB pan    ·    Wheel zoom    ·    Esc cancel",
                    )
                } else {
                    v.status
                };
                ui.label(hint);
            });
        });
        let Some(doc) = v.doc else { return actions };
        self.navigation.map(ctx, &v, lang, &mut actions);
        self.review.show(ctx, &v, lang, &mut actions);
        egui::TopBottomPanel::top("tools").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for tool in [
                    Tool::Pencil,
                    Tool::BoxFill,
                    Tool::Select,
                    Tool::Move,
                    Tool::Pick,
                    Tool::Erase,
                    Tool::Replace,
                    Tool::Line,
                    Tool::Rect,
                    Tool::Fill,
                ] {
                    if self.commands.legacy && tool == Tool::Replace {
                        continue;
                    }
                    if icons::button(
                        ui,
                        tool,
                        v.tool == tool || v.tool == Tool::Clear && tool == Tool::Erase,
                        lang,
                        self.commands.binding(match tool {
                            Tool::Pencil if !self.commands.legacy => "1",
                            Tool::Pencil => "B",
                            Tool::Erase if !self.commands.legacy => "HoldDelete",
                            Tool::Pick if !self.commands.legacy => "HoldPick",
                            Tool::Erase => "E",
                            Tool::Pick => "I",
                            Tool::Line => "L",
                            Tool::Rect => "R",
                            Tool::Fill => "F",
                            Tool::Select if !self.commands.legacy => "3",
                            Tool::Select => "M",
                            Tool::BoxFill | Tool::BoxReplace | Tool::BorderReplace => "2",
                            Tool::Move => "4",
                            Tool::Clear => "Alt+D",
                            Tool::PaintReplace | Tool::Replace => "HoldReplace",
                            Tool::Paste => "Ctrl+V",
                        }),
                    )
                    .clicked()
                    {
                        actions.push(Action::Tool(tool))
                    }
                }
                ui.separator();
                if !compact || ctx.content_rect().width() > 1010. {
                    let create = v.selection.is_some() && v.prefab.is_none();
                    let title = if create {
                        t("+ Комната", "+ Room")
                    } else {
                        t("Комнаты", "Rooms")
                    };
                    let key = if create { "Ctrl+Shift+B" } else { "P" };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(title).color(MINT))
                                .selected(self.library.open),
                        )
                        .on_hover_text(self.commands.binding(key))
                        .clicked()
                    {
                        actions.push(Action::Prefabs(create));
                    }
                }
                let mut room_tools = |ui: &mut egui::Ui| {
                    if v.selection.is_some() && v.prefab.is_none() {
                        if ui
                            .button(t("Копировать", "Copy"))
                            .on_hover_text(self.commands.binding("Ctrl+C"))
                            .clicked()
                        {
                            actions.push(Action::CopyRoom)
                        }
                        if ui
                            .button(t("Перенести", "Move"))
                            .on_hover_text(t(
                                "Перенести выделение. Esc — отмена",
                                "Move selection. Esc cancels",
                            ))
                            .clicked()
                        {
                            actions.push(Action::MoveRoom)
                        }
                    }
                    if v.clipboard || v.prefab.is_some() {
                        if v.prefab.is_none()
                            && icons::button(
                                ui,
                                Tool::Paste,
                                v.tool == Tool::Paste,
                                lang,
                                self.commands.binding("Ctrl+V"),
                            )
                            .clicked()
                        {
                            actions.push(Action::Tool(Tool::Paste))
                        }
                        for (transform, title) in [
                            (Transform::Right, t("Повернуть", "Rotate")),
                            (Transform::FlipX, t("Отразить по X", "Flip X")),
                            (Transform::FlipY, t("Отразить по Y", "Flip Y")),
                        ] {
                            if ui.button(title).clicked() {
                                actions.push(Action::Transform(transform))
                            }
                        }
                    }
                };
                if (ctx.content_rect().width() < 1540.
                    || (v.clipboard || v.prefab.is_some()) && ctx.content_rect().width() < 1830.)
                    && (v.clipboard || v.selection.is_some() || v.prefab.is_some())
                {
                    ui.menu_button(t("Фрагмент", "Room"), room_tools);
                } else {
                    room_tools(ui)
                }
                ui.separator();
                if ctx.content_rect().width() > 1540.
                    && v.selection.is_none()
                    && v.prefab.is_none()
                    && !v.clipboard
                {
                    ui.weak(t("M   Выделить для комнаты", "M   Select a room area"));
                    ui.separator();
                }
                let mut z = v.z;
                if ui
                    .add(
                        egui::DragValue::new(&mut z)
                            .range(1..=doc.map().size().z)
                            .prefix("Z "),
                    )
                    .changed()
                {
                    actions.push(Action::Level(z))
                }
            });
        });
        if !self.layout.full && !self.layout.hidden[0] {
            let response = self.layout.panel(0).show(ctx, |ui| {
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    self.layout.header(ui, 0, "", lang);
                    let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
                    ui.spacing_mut().button_padding = egui::vec2(4., 5.);
                    for (open, label) in [
                        (false, t("Объекты", "Objects")),
                        (true, t("Комнаты", "Rooms")),
                    ] {
                        let b = egui::Button::new(RichText::new(label).strong().size(14.))
                            .selected(self.library.open == open);
                        if ui
                            .add_sized([w, 30.], b)
                            .on_hover_text(self.commands.binding(if open { "P" } else { "F" }))
                            .clicked()
                        {
                            self.library.open = open;
                        }
                    }
                });
                ui.add_space(3.);
                if self.library.open {
                    self.library
                        .panel(ui, &v, lang, &mut actions, &self.commands);
                    return;
                }
                let search = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .desired_width(f32::INFINITY)
                        .hint_text(t("Путь или имя…", "Type path or name…")),
                );
                if self.commands.focus_types {
                    search.request_focus();
                    self.commands.focus_types = false;
                }
                if search.changed() {
                    actions.push(Action::Query)
                }
                if search.lost_focus()
                    && !self.query.trim().is_empty()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                {
                    actions.push(Action::ChooseFirst);
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in [
                        t("Типы", "Types"),
                        t("Избранное", "Favorites"),
                        t("Недавние", "Recent"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        ui.selectable_value(&mut self.layout.section, i as u8, name);
                    }
                });
                if !self.brush.is_empty() {
                    let favorite = self.layout.favorites.contains(&self.brush);
                    if ui
                        .small_button(if favorite {
                            t("Убрать из избранного", "Remove favorite")
                        } else {
                            t("+ В избранное", "+ Favorite")
                        })
                        .clicked()
                    {
                        if favorite {
                            self.layout.favorites.retain(|p| p != &self.brush)
                        } else {
                            self.layout.favorites.push(self.brush.clone())
                        }
                    }
                }
                let palette = !self.brush.is_empty() && v.doc.is_some();
                let height = ui.available_height();
                let reserve = if palette {
                    (height * 0.42).clamp(98., 262.)
                } else {
                    0.
                };
                let paths = match self.layout.section {
                    1 => self.layout.favorites.as_slice(),
                    2 => self.layout.brushes.as_slice(),
                    _ => v.results,
                };
                let tree = self.layout.section == 0 && self.query.trim().is_empty();
                egui::ScrollArea::vertical()
                    .max_height((height - reserve).max(40.))
                    .id_salt(("types", &self.query, self.layout.section))
                    .auto_shrink([false, false])
                    .show_rows(ui, 39., paths.len(), |ui, range| {
                        let mut missing = vec![];
                        for path in &paths[range] {
                            let (parent, title) = path.rsplit_once('/').unwrap_or(("", path));
                            let selected = self.brush == *path;
                            let (mut rect, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 39.),
                                egui::Sense::hover(),
                            );
                            if tree {
                                rect.min.x += (parent.matches('/').count() as f32 * 10.).min(60.);
                                if v.tree.is_some_and(|t| t.contains_key(path)) {
                                    let expanded = self.expanded.contains(path);
                                    let toggle = egui::Rect::from_min_size(
                                        rect.min + egui::vec2(0., 7.),
                                        egui::vec2(21., 24.),
                                    );
                                    let response = ui.interact(
                                        toggle,
                                        ui.id().with(("expand", path)),
                                        egui::Sense::click(),
                                    );
                                    ui.painter().rect_filled(
                                        toggle,
                                        4.,
                                        ui.style().interact(&response).bg_fill,
                                    );
                                    ui.painter().text(
                                        toggle.center(),
                                        egui::Align2::CENTER_CENTER,
                                        if expanded { "−" } else { "+" },
                                        egui::FontId::proportional(14.),
                                        Color32::WHITE,
                                    );
                                    if response
                                        .on_hover_text(if expanded {
                                            t("Свернуть", "Collapse")
                                        } else {
                                            t("Раскрыть", "Expand")
                                        })
                                        .clicked()
                                    {
                                        if expanded {
                                            self.expanded.remove(path);
                                        } else {
                                            self.expanded.insert(path.clone());
                                        }
                                        actions.push(Action::Query);
                                    }
                                }
                                rect.min.x += 23.;
                            }
                            let row = ui.interact(rect, ui.id().with(path), egui::Sense::click());
                            let visuals = ui.style().interact_selectable(&row, selected);
                            let painter = ui.painter_at(rect);
                            if selected || row.hovered() {
                                painter.rect_filled(rect, 4., visuals.bg_fill);
                            }
                            let icon = egui::Rect::from_center_size(
                                rect.left_center() + egui::vec2(20., 0.),
                                egui::vec2(32., 32.),
                            );
                            painter.rect_filled(icon, 6., INK);
                            let atom = Atom::new(path.as_str());
                            match self.previews.get(&atom) {
                                Some(Some(tex)) => {
                                    let size = tex.size_vec2();
                                    let bounds = egui::Rect::from_center_size(
                                        icon.center(),
                                        size * (32. / size.max_elem()),
                                    );
                                    painter.image(
                                        tex.id(),
                                        bounds,
                                        egui::Rect::from_min_max(
                                            egui::Pos2::ZERO,
                                            egui::pos2(1., 1.),
                                        ),
                                        Color32::WHITE,
                                    );
                                }
                                item => {
                                    if item.is_none() {
                                        missing.push(atom)
                                    }
                                    painter.rect_filled(
                                        icon.shrink(4.),
                                        4.,
                                        Color32::from_rgb(44, 59, 73),
                                    );
                                    painter.text(
                                        icon.center(),
                                        egui::Align2::CENTER_CENTER,
                                        path.chars().nth(1).unwrap_or('?').to_ascii_uppercase(),
                                        egui::FontId::monospace(14.),
                                        MINT,
                                    );
                                }
                            }
                            let base = rect.left_top() + egui::vec2(42., 3.);
                            painter.text(
                                base,
                                egui::Align2::LEFT_TOP,
                                title,
                                egui::FontId::proportional(14.),
                                if selected { MINT } else { Color32::WHITE },
                            );
                            painter.text(
                                base + egui::vec2(0., 18.),
                                egui::Align2::LEFT_TOP,
                                parent,
                                egui::FontId::proportional(11.),
                                Color32::from_rgb(157, 176, 195),
                            );
                            row.context_menu(|ui| {
                                if ui
                                    .button(t("Переменные префаба", "Prefab variables"))
                                    .clicked()
                                {
                                    actions.push(Action::Choose(path.clone()));
                                    actions.push(Action::OpenFields(true));
                                    ui.close();
                                }
                                let label = if v.hidden.contains(path) {
                                    t("Показать тип", "Show type")
                                } else {
                                    t("Скрыть тип", "Hide type")
                                };
                                if ui.button(label).clicked() {
                                    actions.push(Action::Hide(path.clone()));
                                    ui.close();
                                }
                                if ui.button(t("Префабы", "Prefabs")).clicked() {
                                    actions.push(Action::Variants(Some(Atom::new(path.as_str()))));
                                    ui.close();
                                }
                                if ui.button(t("Найти на карте", "Find on map")).clicked()
                                {
                                    actions.push(Action::FindAtom(Atom::new(path.as_str()), false));
                                    ui.close();
                                }
                                if ui.button(t("Копировать путь", "Copy path")).clicked()
                                {
                                    ui.ctx().copy_text(path.clone());
                                    ui.close();
                                }
                                if ui.button(t("Определение в DM", "DM definition")).clicked()
                                {
                                    actions.push(Action::Definition(path.clone()));
                                    ui.close();
                                }
                                let fav = &self.layout.favorites;
                                let has = fav.contains(path);
                                if ui
                                    .button(if has {
                                        t("Из избранного", "Remove favorite")
                                    } else {
                                        t("В избранное", "Add favorite")
                                    })
                                    .clicked()
                                {
                                    actions.push(Action::Favorite(path.clone()));
                                    ui.close();
                                }
                            });
                            if row.on_hover_text(path).clicked() {
                                actions.push(Action::Choose(path.clone()))
                            }
                        }
                        if !missing.is_empty() {
                            actions.push(Action::Previews(missing))
                        }
                    });
                if palette {
                    let current = self
                        .sample
                        .clone()
                        .unwrap_or_else(|| Atom::new(self.brush.as_str()));
                    self.variants.palette(
                        ui,
                        lang,
                        &current,
                        &mut actions,
                        &self.commands,
                        &self.previews,
                    );
                }
            });
            self.layout.widths[0] = response.response.rect.width();
        }
        if !self.layout.full && !self.layout.hidden[1] {
            let response = self.layout.panel(1).show(ctx, |ui| {
                ui.add_space(8.);
                ui.horizontal_wrapped(|ui| {
                    self.layout.header(ui, 1, t("Инспектор", "Inspector"), lang);
                    if ui
                        .add(
                            egui::Button::selectable(
                                self.variables.open,
                                t("Переменные", "Variables"),
                            )
                            .small(),
                        )
                        .on_hover_text(self.commands.binding("Ctrl+I"))
                        .clicked()
                    {
                        actions.push(Action::Variables);
                    }
                });
                if let Some(active) = v.prefab {
                    self.library
                        .placement(ui, lang, active, v.prefab_image, &mut actions);
                    return;
                }
                ui.add_space(3.);
                let erasing = matches!(v.tool, Tool::Erase | Tool::Clear);
                ui.horizontal(|ui| {
                    if erasing {
                        let key = self
                            .commands
                            .held_binding()
                            .unwrap_or_else(|| self.commands.binding("E"));
                        ui.colored_label(
                            Color32::from_rgb(255, 117, 131),
                            format!("{}  ·  {}", tool_name(lang, v.tool), key),
                        );
                        return;
                    }
                    ui.label(
                        RichText::new(t("АКТИВНАЯ КИСТЬ", "ACTIVE BRUSH"))
                            .size(11.)
                            .color(MUTED),
                    );
                    if ui
                        .small_button(t("Префабы", "Prefabs"))
                        .on_hover_text(self.commands.binding("V"))
                        .clicked()
                    {
                        actions.push(Action::Variants(None));
                    }
                });
                ui.colored_label(
                    MINT,
                    if v.tool == Tool::Clear {
                        t("ЛКМ · Очистить клетку", "Click · Clear tile")
                    } else if erasing {
                        t("ЛКМ · Стереть цель", "Click · Erase target")
                    } else if self.brush.is_empty() {
                        t("Выберите тип слева", "Choose a type on the left")
                    } else {
                        &self.brush
                    },
                );
                if let Some(sample) = &self.sample
                    && !erasing
                    && !sample.vars.is_empty()
                {
                    ui.small(lang.overrides(sample.vars.len())).on_hover_text(
                        sample
                            .vars
                            .iter()
                            .map(|(k, v)| format!("{k} = {v}"))
                            .collect::<Vec<_>>()
                            .join("\n"),
                    );
                }
                ui.separator();
                self.inspector
                    .show(ui, &v, lang, self.layout.nudge, &mut actions);
            });
            self.layout.widths[1] = response.response.rect.width();
        }
        egui::TopBottomPanel::top("tabs").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.available_width() > 495. {
                    let narrow = ui.available_width() < 750.;
                    for (group, title, id) in [
                        ("/area", t("Зоны", "Areas"), "Ctrl+1"),
                        ("/turf", t("Пол и стены", "Turfs"), "Ctrl+2"),
                        ("/obj", t("Объекты", "Objects"), "Ctrl+3"),
                        ("/mob", t("Мобы", "Mobs"), "Ctrl+4"),
                    ] {
                        let mut visible = !v.hidden.iter().any(|g| g == group);
                        let label = if narrow { &group[1..] } else { title };
                        if ui
                            .checkbox(&mut visible, label)
                            .on_hover_text(format!("{title}  ·  {}", self.commands.binding(id)))
                            .changed()
                        {
                            actions.push(Action::Hide(group.to_owned()));
                        }
                    }
                    if !v.hidden.is_empty()
                        && ui
                            .small_button(format!("{} +{}", t("Все", "All"), v.hidden.len()))
                            .on_hover_text(format!(
                                "{}\n{}",
                                self.commands.binding("Ctrl+Shift+0"),
                                v.hidden.join("\n")
                            ))
                            .clicked()
                    {
                        actions.push(Action::ShowAll);
                    }
                    ui.separator();
                }
                egui::ScrollArea::horizontal()
                    .id_salt("tab-strip")
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (i, name) in v.tabs.iter().enumerate() {
                                if ui.selectable_label(i == v.selected, name).clicked() {
                                    actions.push(Action::Tab(i))
                                }
                                if ui
                                    .small_button("×")
                                    .on_hover_text(lang.text("Закрыть карту", "Close map"))
                                    .clicked()
                                {
                                    actions.push(Action::Close(i))
                                }
                            }
                        });
                    });
            });
        });
        actions
    }
}
