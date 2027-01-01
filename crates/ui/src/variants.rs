use super::*;
#[derive(Default)]
pub struct Variants {
    pub open: bool,
    on_map: Vec<(Atom, usize)>,
    rows: Vec<(Atom, usize, Option<usize>)>,
    saved_snapshot: Vec<Atom>,
    last: Option<Atom>,
    clicked: Option<Atom>,
    pub items: Vec<Atom>,
    pub source: Option<Atom>,
    pub icons: Vec<(String, egui::TextureHandle)>,
    pub loading: bool,
    query: String,
}
impl Variants {
    pub fn clear_palette(&mut self) {
        self.on_map.clear();
        self.rows.clear();
        self.last = None;
        self.clicked = None;
    }
    pub fn update_palette(&mut self, rows: Vec<(Atom, usize)>) {
        self.on_map = rows;
        self.rows.clear();
    }
    pub fn palette(
        &mut self,
        ui: &mut egui::Ui,
        lang: Lang,
        current: &Atom,
        actions: &mut Vec<Action>,
        commands: &Commands,
        previews: &std::collections::HashMap<Atom, Option<egui::TextureHandle>>,
    ) {
        let t = |r, e| lang.text(r, e);
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong(t("Префабы", "Prefabs"));
            if ui
                .small_button(t("+ Новый", "+ New"))
                .on_hover_text(t(
                    "Настроить копию для размещения",
                    "Edit a copy for placement",
                ))
                .clicked()
            {
                actions.push(Action::Sample(current.clone()));
                actions.push(Action::OpenFields(true));
            }
            if ui
                .small_button(format!("{}  …", commands.binding("V")))
                .on_hover_text(t(
                    "Направления, состояния и сохранённые префабы",
                    "Directions, icon states and saved prefabs",
                ))
                .clicked()
            {
                actions.push(Action::Variants(Some(current.clone())));
            }
        });
        ui.add(egui::Label::new(RichText::new(current.path.as_ref()).color(MINT)).truncate())
            .on_hover_text(current.path.as_ref());
        let changed = self.last.as_ref() != Some(current) || self.rows.is_empty();
        if changed || self.saved_snapshot != self.items {
            let base = Atom::new(current.path.clone());
            let mut rows = vec![(&base, 0, None)];
            let mut by_atom = std::collections::HashMap::from([(&base, 0)]);
            for (a, n) in &self.on_map {
                let i = *by_atom.entry(a).or_insert_with(|| {
                    rows.push((a, 0, None));
                    rows.len() - 1
                });
                rows[i].1 = *n;
            }
            for (i, a) in self
                .items
                .iter()
                .enumerate()
                .filter(|(_, a)| a.path == current.path)
            {
                let j = *by_atom.entry(a).or_insert_with(|| {
                    rows.push((a, 0, None));
                    rows.len() - 1
                });
                rows[j].2 = Some(i);
            }
            if !by_atom.contains_key(current) {
                rows.push((current, 0, None));
            }
            self.last = Some(current.clone());
            self.saved_snapshot.clone_from(&self.items);
            self.rows = rows
                .into_iter()
                .map(|(a, n, i)| (a.clone(), n, i))
                .collect();
        }
        let rows = &self.rows;
        let mut missing = Vec::new();
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(("prefabs", &current.path))
            .auto_shrink([false, false]);
        if changed && let Some(i) = rows.iter().position(|(a, _, _)| a == current) {
            scroll = scroll.vertical_scroll_offset(
                (i.saturating_sub(1)) as f32 * (37. + ui.spacing().item_spacing.y),
            );
        }
        let mut remove = None;
        scroll.show_rows(ui, 37., rows.len(), |ui, range| {
            for &(ref a, count, slot) in &rows[range] {
                let name = if a.vars.is_empty() {
                    t("По умолчанию", "Default").to_owned()
                } else {
                    a.vars
                        .iter()
                        .map(|(k, v)| format!("{k} = {v}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let mut status = if count > 0 {
                    format!("{}  ×{count}", t("На карте", "On map"))
                } else {
                    String::new()
                };
                if let Some(i) = slot {
                    if count > 0 {
                        status.push_str("   ·   ");
                    }
                    status.push_str(t("Сохранён", "Saved"));
                    if let Some(key) = ["5", "6", "7", "8", "9"].get(i) {
                        status.push_str(&format!("  [{}]", commands.binding(key)));
                    }
                } else if count == 0 {
                    status = t("Для размещения", "Ready to place").into();
                }
                let (rect, row) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 37.),
                    egui::Sense::click(),
                );
                let selected = a == current;
                let paint = ui.painter_at(rect);
                if selected || row.hovered() {
                    paint.rect_filled(
                        rect,
                        4.,
                        ui.style().interact_selectable(&row, selected).bg_fill,
                    );
                }
                let icon = egui::Rect::from_center_size(
                    rect.left_center() + egui::vec2(20., 0.),
                    egui::Vec2::splat(32.),
                );
                paint.rect_filled(icon, 4., INK);
                if !previews.contains_key(a) {
                    missing.push(a.clone());
                }
                if let Some(Some(tex)) = previews.get(a) {
                    let size = tex.size_vec2();
                    paint.image(
                        tex.id(),
                        egui::Rect::from_center_size(icon.center(), size * (32. / size.max_elem())),
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::WHITE,
                    );
                } else {
                    paint.text(
                        icon.center(),
                        egui::Align2::CENTER_CENTER,
                        "+",
                        egui::FontId::proportional(17.),
                        MINT,
                    );
                }
                for (y, text, size, color) in [
                    (2., name.as_str(), 14., Color32::WHITE),
                    (
                        19.,
                        status.as_str(),
                        12.,
                        if selected { MINT } else { Color32::LIGHT_GRAY },
                    ),
                ] {
                    paint.text(
                        rect.min + egui::vec2(43., y),
                        egui::Align2::LEFT_TOP,
                        text,
                        egui::FontId::proportional(size),
                        color,
                    );
                }
                if row.clicked() {
                    actions.push(Action::Sample(a.clone()));
                    if row.double_clicked() && self.clicked.as_ref() == Some(a) {
                        actions.push(Action::OpenFields(true));
                    }
                    self.clicked = Some(a.clone());
                }
                row.context_menu(|ui| {
                    if ui.button(t("Переменные", "Variables")).clicked() {
                        actions.push(Action::Sample(a.clone()));
                        actions.push(Action::OpenFields(true));
                        ui.close();
                    }
                    if ui
                        .button(t("Направления и состояния", "Directions and icon states"))
                        .clicked()
                    {
                        actions.push(Action::Variants(Some(a.clone())));
                        ui.close();
                    }
                    if let Some(i) = slot {
                        if ui
                            .button(t("Убрать из сохранённых", "Remove from saved"))
                            .clicked()
                        {
                            remove = Some(i);
                            ui.close();
                        }
                    } else if ui.button(t("Сохранить префаб", "Save prefab")).clicked()
                    {
                        actions.push(Action::KeepBrush(a.clone()));
                        ui.close();
                    }
                    for (exact, label) in [
                        (true, t("Найти такие же", "Find matching prefabs")),
                        (false, t("Найти по типу", "Find by type")),
                    ] {
                        if ui.button(label).clicked() {
                            actions.push(Action::FindAtom(a.clone(), exact));
                            ui.close();
                        }
                    }
                    if ui.button(t("Копировать путь", "Copy path")).clicked() {
                        ui.ctx().copy_text(a.path.to_string());
                        ui.close();
                    }
                });
                row.on_hover_text(format!(
                    "{name}\n{}",
                    t(
                        "Двойной щелчок — переменные • ПКМ — меню",
                        "Double-click for variables • Right-click for menu"
                    )
                ));
            }
        });
        if !missing.is_empty() {
            actions.push(Action::Previews(missing));
        }
        if let Some(i) = remove {
            self.items.remove(i);
        }
    }
    pub fn keep(&mut self, atom: Atom) {
        if !self.items.contains(&atom) {
            self.items.push(atom);
        }
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        lang: Lang,
        actions: &mut Vec<Action>,
        commands: &Commands,
    ) {
        if !self.open {
            return;
        }
        let mut open = true;
        if !ctx.wants_keyboard_input() && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.open = false;
            return;
        }
        let t = |r, e| lang.text(r, e);
        let mut close = false;
        egui::Window::new(t("Префабы", "Prefabs"))
            .id(egui::Id::new("variants"))
            .open(&mut open)
            .default_width(472.)
            .min_width(355.)
            .default_pos(egui::pos2(274., 110.))
            .resizable(true)
            .show(ctx, |ui| {
                if let Some(base) = self.source.clone() {
                    ui.colored_label(MINT, base.path.as_ref());
                    ui.horizontal_wrapped(|ui| {
                        for (k, v) in base.vars.iter() {
                            ui.monospace(format!("{k} = {v}"));
                        }
                        if ui
                            .button(t("+ Сохранить префаб", "+ Save prefab"))
                            .clicked()
                        {
                            self.keep(base.clone());
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        for (d, x, y) in [
                            (1, 0, -1),
                            (5, 1, -1),
                            (4, 1, 0),
                            (6, 1, 1),
                            (2, 0, 1),
                            (10, -1, 1),
                            (8, -1, 0),
                            (9, -1, -1),
                        ] {
                            let selected =
                                base.get("dir").and_then(|v| v.parse::<i32>().ok()) == Some(d);
                            let row =
                                ui.add_sized([29., 28.], egui::Button::selectable(selected, ""));
                            let vec = egui::vec2(x as f32, y as f32).normalized() * 14.;
                            ui.painter().arrow(
                                row.rect.center() - vec * 0.5,
                                vec,
                                egui::Stroke::new(
                                    1.6f32,
                                    if selected { MINT } else { Color32::WHITE },
                                ),
                            );
                            if row.on_hover_text(format!("dir = {d}")).clicked() {
                                let mut a = base.clone();
                                a.set("dir", Some(&d.to_string()));
                                actions.push(Action::Sample(a));
                                close = true;
                            }
                        }
                        if ui.button(t("+ 8 направлений", "+ 8 directions")).clicked() {
                            for d in [1, 5, 4, 6, 2, 10, 8, 9] {
                                let mut a = base.clone();
                                a.set("dir", Some(&d.to_string()));
                                self.keep(a);
                            }
                        }
                    });
                    if self.loading {
                        ui.spinner();
                    } else if !self.icons.is_empty() {
                        ui.horizontal(|ui| {
                            ui.weak(format!("icon_state · {}", self.icons.len()));
                            if ui.button(t("+ Все состояния", "+ All states")).clicked()
                            {
                                for (name, _) in &self.icons {
                                    let mut a = base.clone();
                                    a.set("icon_state", Some(&format!("{name:?}")));
                                    if !self.items.contains(&a) {
                                        self.items.push(a);
                                    }
                                }
                            }
                        });
                        egui::ScrollArea::vertical()
                            .id_salt("states")
                            .max_height(105.)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    for (name, tex) in &self.icons {
                                        let button = egui::Button::image(
                                            egui::Image::new(tex)
                                                .fit_to_exact_size(egui::vec2(32., 32.)),
                                        );
                                        if ui.add(button).on_hover_text(name).clicked() {
                                            let mut a = base.clone();
                                            a.set("icon_state", Some(&format!("{name:?}")));
                                            actions.push(Action::Sample(a));
                                            close = true;
                                        }
                                    }
                                });
                            });
                    }
                } else {
                    ui.weak(t(
                        "Выберите тип или возьмите образец с карты клавишей S.",
                        "Choose a type or sample a tile with S.",
                    ));
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.strong(format!(
                        "{} · {}",
                        t("Сохранённые", "Saved"),
                        self.items.len()
                    ));
                    ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .hint_text(t("Тип или параметр", "Type or override")),
                    );
                });
                let needle = self.query.to_lowercase();
                let mut remove = None;
                let mut promote = None;
                egui::ScrollArea::vertical()
                    .id_salt("saved")
                    .max_height(262.)
                    .show(ui, |ui| {
                        for (i, a) in self.items.iter().enumerate() {
                            let mut label = a.path.to_string();
                            for (k, v) in a.vars.iter() {
                                label.push_str(&format!("  {k}={v}"));
                            }
                            if !needle.is_empty() && !label.to_lowercase().contains(&needle) {
                                continue;
                            }
                            ui.push_id(i, |ui| {
                                ui.horizontal(|ui| {
                                    let hot = ["5", "6", "7", "8", "9"]
                                        .get(i)
                                        .map_or("·", |k| commands.binding(k));
                                    ui.add_sized(
                                        [22., 25.],
                                        egui::Label::new(RichText::new(hot).color(MINT)),
                                    );
                                    if ui
                                        .small_button(t("Вверх", "First"))
                                        .on_hover_text(t("На первое место", "Move to first"))
                                        .clicked()
                                    {
                                        promote = Some(i);
                                    }
                                    if ui
                                        .small_button("×")
                                        .on_hover_text(t("Убрать из списка", "Remove from list"))
                                        .clicked()
                                    {
                                        remove = Some(i);
                                    }
                                    let response = ui
                                        .add(egui::Button::new(&label).truncate())
                                        .on_hover_text(&label);
                                    if response.clicked() {
                                        actions.push(Action::Sample(a.clone()));
                                        close = true;
                                    }
                                    response.context_menu(|ui| {
                                        if ui
                                            .button(t("Переменные префаба", "Prefab variables"))
                                            .clicked()
                                        {
                                            actions.push(Action::Sample(a.clone()));
                                            actions.push(Action::OpenFields(true));
                                            close = true;
                                            ui.close();
                                        }
                                        if ui
                                            .button(t("Найти такие же", "Find matching instances"))
                                            .clicked()
                                        {
                                            actions.push(Action::FindAtom(a.clone(), true));
                                            ui.close();
                                            close = true;
                                        }
                                        if ui
                                            .button(t(
                                                "Направления и состояния",
                                                "Directions and icon states",
                                            ))
                                            .clicked()
                                        {
                                            actions.push(Action::Variants(Some(a.clone())));
                                            ui.close();
                                        }
                                        if ui.button(t("Копировать путь", "Copy path")).clicked()
                                        {
                                            ui.ctx().copy_text(a.path.to_string());
                                            ui.close();
                                        }
                                    });
                                })
                            });
                        }
                    });
                if let Some(i) = remove {
                    self.items.remove(i);
                } else if let Some(i) = promote {
                    let a = self.items.remove(i);
                    self.items.insert(0, a);
                }
            });
        self.open = open && !close;
    }
}
