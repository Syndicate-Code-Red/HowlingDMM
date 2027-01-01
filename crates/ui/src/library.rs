use super::*;
use egui::{Align2, FontId, Rect, Sense, Stroke, StrokeKind, vec2};
use std::collections::BTreeMap;
pub struct Card {
    pub name: String,
    pub size: Option<[u32; 2]>,
    pub tex: Option<egui::TextureHandle>,
}
#[derive(Default)]
pub struct Library {
    pub rooms: Vec<Card>,
    pub sets: BTreeMap<String, Vec<String>>,
    pub open: bool,
    pub pinned: Vec<String>,
    pub recent: Vec<String>,
    pub hidden: Vec<String>,
    pub objects_only: bool,
    pub focus_name: bool,
    filter: usize,
    name: String,
    query: String,
    set_name: String,
}
impl Library {
    pub fn saved(&mut self) {
        self.open = true;
        self.filter = 0;
        self.name.clear();
        self.query.clear();
    }
    pub fn menu(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        layout: &mut Layout,
        actions: &mut Vec<Action>,
    ) {
        let t = |r, e| lang.text(r, e);
        ui.menu_button(t("Наборы", "Presets"), |ui| {
            if ui.button(t("Комнаты…", "Rooms…")).clicked() {
                actions.push(Action::Prefabs(false));
                ui.close();
            }
            ui.separator();
            ui.strong(t("Наборы кистей", "Brush sets"));
            ui.add(egui::TextEdit::singleline(&mut self.set_name).hint_text(t("Название", "Name")));
            let name = self.set_name.trim();
            if ui
                .add_enabled(
                    !name.is_empty()
                        && !layout.favorites.is_empty()
                        && !self.sets.contains_key(name),
                    egui::Button::new(t("Сохранить избранные кисти", "Save favorite brushes")),
                )
                .clicked()
            {
                self.sets.insert(name.into(), layout.favorites.clone());
                self.set_name.clear();
            }
            egui::ScrollArea::vertical()
                .max_height(280.)
                .show(ui, |ui| {
                    for (name, paths) in &self.sets {
                        ui.menu_button(name, |ui| {
                            for path in paths {
                                if ui.button(path).clicked() {
                                    actions.push(Action::Choose(path.clone()));
                                    ui.close()
                                }
                            }
                        });
                    }
                });
        });
    }
    pub fn panel(
        &mut self,
        ui: &mut egui::Ui,
        v: &View<'_>,
        lang: Lang,
        actions: &mut Vec<Action>,
        commands: &Commands,
    ) {
        let t = |r, e| lang.text(r, e);
        let width = ui.available_width();
        let scroll = egui::ScrollArea::vertical()
            .id_salt("prefab-grid")
            .auto_shrink([false, false]);
        ui.add_space(4.);
        if let Some(sel) = v.selection.filter(|_| v.prefab.is_none()) {
            ui.horizontal_wrapped(|ui| {
                ui.strong(t("Из выделения", "From selection"));
                ui.colored_label(
                    MINT,
                    format!(
                        "{} × {}  ·  Z{}",
                        sel.max.x - sel.min.x + 1,
                        sel.max.y - sel.min.y + 1,
                        sel.min.z
                    ),
                );
            });
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .desired_width(f32::INFINITY)
                    .hint_text(t("Название комнаты", "Room name")),
            );
            if self.focus_name {
                field.request_focus();
                self.focus_name = false;
            }
            let name = self.name.trim();
            let valid = !name.is_empty()
                && name.len() <= 160
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '_' | '-'));
            let duplicate = self
                .rooms
                .iter()
                .any(|r| r.name.to_lowercase() == name.to_lowercase());
            if !name.is_empty() && (!valid || duplicate) {
                ui.colored_label(
                    Color32::GOLD,
                    if duplicate {
                        t("Это имя уже занято", "Name already in use")
                    } else {
                        t(
                            "Буквы, цифры, пробел, - и _",
                            "Letters, digits, spaces, - and _",
                        )
                    },
                );
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let btn = egui::Button::new(
                RichText::new(t("+   Создать комнату", "+   Create room"))
                    .color(Color32::from_rgb(12, 28, 34))
                    .strong(),
            )
            .fill(MINT)
            .min_size(vec2(width, 30.));
            if (ui.add_enabled(valid && !duplicate, btn).clicked() || enter) && valid && !duplicate
            {
                field.surrender_focus();
                actions.push(Action::StoreRoom(name.into()));
            }
        } else if v.prefab.is_none()
            && ui
                .add_sized(
                    [width, 31.],
                    egui::Button::new(t("+   Выделить на карте    M", "+   Select on map    M"))
                        .selected(v.tool == Tool::Select),
                )
                .clicked()
        {
            actions.push(Action::Tool(Tool::Select))
        }
        ui.add_space(3.);
        if ui
            .add_sized(
                [width, 25.],
                egui::Button::new(t("Импорт из DMM…", "Import DMM…")),
            )
            .on_hover_text(t(
                "Добавить одноуровневую карту в библиотеку",
                "Add a single-level map to the library",
            ))
            .clicked()
        {
            actions.push(Action::ImportPrefab);
        }
        let search = ui.add(
            egui::TextEdit::singleline(&mut self.query)
                .hint_text(t("Найти комнату…", "Search rooms…"))
                .desired_width(f32::INFINITY),
        );
        let query = self.query.trim().to_lowercase();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = vec2(6., 4.);
            for (i, label) in [
                t("Все", "All"),
                t("Закрепл.", "Pinned"),
                t("Недавние", "Recent"),
                t("Архив", "Archive"),
            ]
            .iter()
            .enumerate()
            {
                if i == 3 && self.hidden.is_empty() {
                    continue;
                }
                ui.selectable_value(&mut self.filter, i, *label);
            }
        });
        let mut cards = self
            .rooms
            .iter()
            .filter(|c| {
                let name = &c.name;
                self.hidden.contains(name) == (self.filter == 3)
                    && (query.is_empty() || name.to_lowercase().contains(&query))
                    && match self.filter {
                        1 => self.pinned.contains(name),
                        2 => self.recent.contains(name),
                        _ => true,
                    }
            })
            .collect::<Vec<_>>();
        if self.filter == 2 {
            cards.sort_by_key(|r| self.recent.iter().position(|v| v == &r.name));
        } else {
            cards.sort_by_key(|r| {
                self.pinned
                    .iter()
                    .position(|n| n == &r.name)
                    .unwrap_or(usize::MAX)
            });
        }
        if self.filter != 3
            && search.lost_focus()
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            && let Some(c) = cards.first()
        {
            actions.push(Action::LoadRoom(c.name.clone()));
        }
        ui.separator();
        let cols = ((width + 8.) / 117.).floor().max(1.) as usize;
        let w = (width - 8. * (cols - 1) as f32 - 9.) / cols as f32;
        let empty_hint = t(
            "Выделите участок карты мышью. Задайте имя и нажмите Enter. Готовый фрагмент можно ставить и на других картах.",
            "Drag a selection on the map. Give it a name and press Enter. Place your room on any map.",
        );
        scroll.show(ui, |ui| {
            if cards.is_empty() {
                ui.add_space(12.);
                ui.strong(if self.rooms.is_empty() {
                    t("Соберите первую комнату", "Build your first room")
                } else {
                    t("Нет совпадений", "No matches")
                });
                if self.rooms.is_empty() {
                    ui.add_space(4.);
                    ui.label(empty_hint);
                }
            }
            for row in cards.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.;
                    for c in row {
                        let name = &c.name;
                        let pinned = self.pinned.contains(name);
                        let active = v.prefab.is_some_and(|(n, _, _)| n == name);
                        let key = self.pinned.iter().position(|v| v == name).map(|index| {
                            ["Alt+1", "Alt+2", "Alt+3", "Alt+4"]
                                .get(index)
                                .map_or_else(|| t("Закр.", "Pin"), |key| commands.binding(key))
                        });
                        let res = c.draw(ui, w, active, key);
                        if self.filter != 3 && res.clicked() {
                            actions.push(Action::LoadRoom(name.clone()));
                        }
                        res.context_menu(|ui| {
                            ui.strong(name);
                            if ui.button(t("Экспорт DMM…", "Export DMM…")).clicked() {
                                actions.push(Action::ExportPrefab(name.clone()));
                                ui.close();
                            }
                            if self.filter != 3
                                && ui
                                    .button(if pinned {
                                        t("Открепить", "Unpin")
                                    } else {
                                        t("Закрепить", "Pin")
                                    })
                                    .clicked()
                            {
                                if pinned {
                                    self.pinned.retain(|v| v != name)
                                } else {
                                    self.pinned.push(name.clone())
                                }
                                ui.close();
                            }
                            if ui
                                .button(if self.filter == 3 {
                                    t("Восстановить", "Restore")
                                } else {
                                    t("В архив", "Archive")
                                })
                                .clicked()
                            {
                                if self.filter == 3 {
                                    self.hidden.retain(|v| v != name);
                                    self.filter = 0;
                                } else {
                                    if active {
                                        actions.push(Action::Tool(Tool::Select));
                                    }
                                    self.pinned.retain(|v| v != name);
                                    self.hidden.push(name.clone());
                                }
                                ui.close();
                            }
                        });
                        res.on_hover_ui(|ui| {
                            ui.strong(name);
                            if let Some(tex) = &c.tex {
                                let size = tex.size_vec2();
                                ui.add(
                                    egui::Image::new(tex)
                                        .fit_to_exact_size(size * (198. / size.max_elem())),
                                );
                            }
                            ui.weak(if self.filter == 3 {
                                t("ПКМ  Восстановить", "Right-click to restore")
                            } else {
                                t(
                                    "ЛКМ  Разместить     ПКМ  Управление",
                                    "Click to place  ·  Right-click to manage",
                                )
                            });
                        });
                    }
                });
            }
        });
    }
    pub fn placement(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        (name, w, h): (&str, u32, u32),
        image: Option<&egui::TextureHandle>,
        actions: &mut Vec<Action>,
    ) {
        let t = |r, e| lang.text(r, e);
        egui::ScrollArea::vertical()
            .id_salt("placing")
            .show(ui, |ui| {
                ui.add_space(6.);
                ui.small(t("РАЗМЕЩЕНИЕ КОМНАТЫ", "PLACE ROOM"));
                ui.colored_label(MINT, RichText::new(name).size(18.));
                ui.horizontal_wrapped(|ui| {
                    ui.monospace(format!("{w} × {h}"));
                    if ui
                        .small_button(if self.pinned.iter().any(|n| n == name) {
                            t("Открепить", "Unpin")
                        } else {
                            t("Закрепить", "Pin")
                        })
                        .clicked()
                    {
                        if self.pinned.iter().any(|n| n == name) {
                            self.pinned.retain(|n| n != name);
                        } else {
                            self.pinned.push(name.into());
                        }
                    }
                });
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(vec2(width, 108.), Sense::hover());
                ui.painter().rect_filled(rect, 7., INK);
                if let Some(texture) = image {
                    let s = texture.size_vec2();
                    ui.painter().image(
                        texture.id(),
                        Rect::from_center_size(
                            rect.center(),
                            s * ((width - 12.) / s.x).min(96. / s.y),
                        ),
                        Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                ui.separator();
                ui.strong(t("Режим вставки", "Placement mode"));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().button_padding = vec2(7., 6.);
                    for (b, label) in [
                        (false, t("Комната", "Room")),
                        (true, t("Только объекты", "Objects only")),
                    ] {
                        if ui
                            .selectable_value(&mut self.objects_only, b, label)
                            .changed()
                        {
                            actions.push(Action::PrefabMode);
                        }
                    }
                });
                ui.weak(if self.objects_only {
                    t(
                        "Добавляет предметы и мобов. Пол и зоны сохраняются.",
                        "Adds objects and mobs. Floors and areas stay intact.",
                    )
                } else {
                    t(
                        "Заменяет клетки целиком, кроме заблокированных слоёв.",
                        "Replaces entire tiles except locked layers.",
                    )
                });
                ui.separator();
                ui.strong(t("Ориентация", "Orientation"));
                for (tr, label) in [
                    (Transform::Right, t("Повернуть на 90°", "Rotate 90°")),
                    (Transform::FlipX, t("Отразить по X", "Flip X")),
                    (Transform::FlipY, t("Отразить по Y", "Flip Y")),
                ] {
                    if ui
                        .add_sized([ui.available_width(), 29.], egui::Button::new(label))
                        .clicked()
                    {
                        actions.push(Action::Transform(tr));
                    }
                }
                ui.add_space(6.);
                ui.label(t(
                    "Щёлкайте для повторной вставки. Каждый щелчок отменяется отдельно.",
                    "Click repeatedly to place copies. Undo each placement separately.",
                ));
                if ui.button(t("Завершить    Esc", "Done    Esc")).clicked() {
                    actions.push(Action::Tool(Tool::Select));
                }
            });
    }
}
impl Card {
    fn draw(
        &self,
        ui: &mut egui::Ui,
        w: f32,
        active: bool,
        shortcut: Option<&str>,
    ) -> egui::Response {
        let (rect, res) = ui.allocate_exact_size(vec2(w, 122.), Sense::click());
        if !ui.is_rect_visible(rect) {
            return res;
        }
        let p = ui.painter_at(rect);
        let high = active || res.hovered();
        p.rect_filled(
            rect,
            7.,
            if high {
                Color32::from_rgb(40, 57, 79)
            } else {
                SURFACE
            },
        );
        p.rect_stroke(
            rect,
            7.,
            Stroke::new(1_f32, if high { MINT } else { LINE }),
            StrokeKind::Inside,
        );
        let art = Rect::from_min_max(rect.min + vec2(5., 5.), rect.right_top() + vec2(-5., 76.));
        p.rect_filled(art, 5., INK);
        if let Some(tex) = &self.tex {
            let size = tex.size_vec2();
            let scale = ((art.width() - 8.) / size.x).min((art.height() - 8.) / size.y);
            p.image(
                tex.id(),
                Rect::from_center_size(art.center(), size * scale),
                Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                Color32::WHITE,
            );
        } else {
            p.text(
                art.center(),
                Align2::CENTER_CENTER,
                "DMM",
                FontId::monospace(14.),
                MINT,
            );
        }
        let mut job = egui::text::LayoutJob::simple_singleline(
            self.name.clone(),
            FontId::proportional(14.),
            if active { MINT } else { Color32::WHITE },
        );
        job.wrap.max_width = w - 16.;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        p.galley(rect.min + vec2(8., 81.), p.layout_job(job), Color32::WHITE);
        let size = self
            .size
            .map_or_else(|| "DMM".to_owned(), |[x, y]| format!("{x} × {y}"));
        p.text(
            rect.min + vec2(8., 100.),
            Align2::LEFT_TOP,
            size,
            FontId::monospace(11.),
            MUTED,
        );
        if let Some(key) = shortcut {
            let g = p.layout_no_wrap(key.to_owned(), FontId::monospace(11.), Color32::GOLD);
            let area = Rect::from_min_size(art.min, g.size() + vec2(8., 4.));
            p.rect_filled(area, 4., INK);
            p.galley(area.min + vec2(4., 2.), g, Color32::GOLD);
        }
        res.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}
