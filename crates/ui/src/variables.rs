use super::*;
use std::collections::BTreeMap;

#[derive(Clone, PartialEq)]
pub struct FieldTarget {
    pub document: usize,
    pub instance: Option<(Pos, usize, Stack)>,
    pub atom: Atom,
}

#[derive(Default)]
pub struct Variables {
    pub open: bool,
    pub brush: bool,
    pub has_instance: bool,
    pub has_brush: bool,
    pub target: Option<FieldTarget>,
    pub error: String,
    fields: BTreeMap<String, (String, bool, bool)>,
    filters: [bool; 4],
    query: String,
    key: String,
    value: String,
}

impl Variables {
    pub fn bind(
        &mut self,
        target: Option<FieldTarget>,
        fields: BTreeMap<String, (String, bool, bool)>,
    ) {
        self.error.clear();
        let same = self
            .target
            .as_ref()
            .zip(target.as_ref())
            .is_some_and(|(a, b)| {
                a.document == b.document
                    && a.atom.path == b.atom.path
                    && a.instance.as_ref().map(|(p, i, _)| (p, i))
                        == b.instance.as_ref().map(|(p, i, _)| (p, i))
            });
        if !same {
            self.key = "name".into();
            self.query.clear();
            self.filters = [false; 4];
        }
        self.fields = fields;
        self.value = target
            .as_ref()
            .and_then(|t| t.atom.get(&self.key))
            .or_else(|| self.fields.get(&self.key).map(|v| v.0.as_str()))
            .unwrap_or_default()
            .into();
        self.target = target;
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        lang: Lang,
        pins: &mut Vec<String>,
        actions: &mut Vec<Action>,
    ) {
        if !self.open {
            return;
        }
        let t = |r, e| lang.text(r, e);
        let mut open = true;
        egui::Window::new(t("Переменные", "Variables"))
            .id(egui::Id::new("variables"))
            .open(&mut open)
            .default_pos(ctx.content_rect().left_top() + egui::vec2(270., 106.))
            .default_size([485., 485.])
            .min_size([285., 300.])
            .resizable(true)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (brush, enabled, title) in [
                        (false, self.has_instance, t("Объект карты", "Map instance")),
                        (true, self.has_brush, t("Префаб", "Prefab")),
                    ] {
                        if ui
                            .add_enabled(
                                enabled,
                                egui::Button::selectable(
                                    enabled
                                        && self
                                            .target
                                            .as_ref()
                                            .is_some_and(|x| x.instance.is_none() == brush),
                                    title,
                                ),
                            )
                            .clicked()
                        {
                            actions.push(Action::OpenFields(brush));
                        }
                    }
                });
                let Some(target) = &self.target else {
                    ui.separator();
                    ui.strong(t(
                        "Объект или префаб не выбраны",
                        "No instance or prefab selected",
                    ));
                    ui.weak(t(
                        "Выберите тип слева или нажмите ПКМ на карте и выберите объект.",
                        "Choose a type in the library or right-click a tile and pick an instance.",
                    ));
                    ui.allocate_space(ui.available_size());
                    return;
                };
                let a = &target.atom;
                let title = if let Some((p, i, _)) = &target.instance {
                    format!("{}  ·  {}, {}, {}  ·  #{}", a.path, p.x, p.y, p.z, i + 1)
                } else {
                    a.path.to_string()
                };
                ui.add(egui::Label::new(RichText::new(&title).color(MINT)).truncate())
                    .on_hover_text(&title);
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .desired_width(f32::INFINITY)
                        .hint_text(t("Поиск по имени и значению", "Find a name or value")),
                );
                let local_keys = ui.rect_contains_pointer(ui.max_rect());
                ui.horizontal_wrapped(|ui| {
                    for (i, (key, label)) in [
                        (egui::Key::Num1, t("Изменённые", "Modified")),
                        (egui::Key::Num2, t("Свой тип", "On type")),
                        (egui::Key::Num3, t("Закреплённые", "Pinned")),
                        (egui::Key::Num4, t("Показать tmp", "Show tmp")),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if local_keys && ui.input_mut(|v| v.consume_key(egui::Modifiers::CTRL, key))
                        {
                            self.filters[i] = !self.filters[i];
                        }
                        ui.toggle_value(&mut self.filters[i], label)
                            .on_hover_text(format!("Ctrl+{}", i + 1));
                    }
                });
                let needle = self.query.trim().to_lowercase();
                let mut rows = self
                    .fields
                    .iter()
                    .filter(|(k, (default, local, tmp))| {
                        let value = a.get(k);
                        (!self.filters[0] || value.is_some())
                            && (!self.filters[1] || *local)
                            && (!self.filters[2] || pins.contains(k))
                            && (self.filters[3] || !*tmp)
                            && (needle.is_empty()
                                || k.to_lowercase().contains(&needle)
                                || value.unwrap_or(default).to_lowercase().contains(&needle))
                    })
                    .collect::<Vec<_>>();
                rows.sort_by_key(|(key, (value, _, _))| {
                    (!pins.contains(key), a.get(key).is_none(), value.is_empty())
                });
                ui.weak(format!(
                    "{} / {}    ·    {}",
                    rows.len(),
                    self.fields.len(),
                    t("* изменено", "* modified")
                ));
                let height = (ui.available_height() - 170.).max(60.);
                egui::ScrollArea::vertical()
                    .id_salt("fields")
                    .max_height(height)
                    .auto_shrink([false, false])
                    .show_rows(ui, 24., rows.len(), |ui, range| {
                        ui.spacing_mut().interact_size.y = 24.;
                        for (key, (default, _, _)) in &rows[range] {
                            let actual = a.get(key);
                            ui.push_id(key, |ui| {
                                ui.horizontal(|ui| {
                                    let pinned = pins.contains(key);
                                    if ui
                                        .selectable_label(pinned, if pinned { "−" } else { "+" })
                                        .on_hover_text(t("Закрепить или убрать", "Toggle pin"))
                                        .clicked()
                                    {
                                        if pinned {
                                            pins.retain(|p| p != *key)
                                        } else {
                                            pins.push((*key).clone())
                                        }
                                    }
                                    let value = actual.unwrap_or(default);
                                    let name = if actual.is_some() {
                                        RichText::new(format!("* {key}")).color(MINT)
                                    } else {
                                        RichText::new(key.as_str())
                                    };
                                    let selected = self.key == **key;
                                    let left = ui
                                        .add_sized(
                                            [ui.available_width() * 0.43, 24.],
                                            egui::Button::selectable(selected, name).truncate(),
                                        )
                                        .on_hover_text(key.as_str());
                                    let right = ui
                                        .add_sized(
                                            [ui.available_width(), 24.],
                                            egui::Button::selectable(
                                                selected,
                                                if value.is_empty() { "—" } else { value },
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(value);
                                    if left.clicked() || right.clicked() {
                                        self.key = (*key).clone();
                                        self.value = value.into();
                                        self.error.clear();
                                    }
                                })
                            });
                        }
                    });
                ui.separator();
                if ui
                    .add(
                        egui::TextEdit::singleline(&mut self.key)
                            .desired_width(f32::INFINITY)
                            .hint_text(t("Имя переменной", "Variable name")),
                    )
                    .changed()
                {
                    self.value = a
                        .get(&self.key)
                        .or_else(|| self.fields.get(&self.key).map(|v| v.0.as_str()))
                        .unwrap_or_default()
                        .into();
                    self.error.clear();
                }
                let default = self.fields.get(&self.key).map_or("—", |v| v.0.as_str());
                let inherited = format!("{}  {default}", t("По умолчанию", "Default"));
                ui.add(egui::Label::new(RichText::new(&inherited).weak()).truncate())
                    .on_hover_text(&inherited);
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut self.value)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2),
                );
                let pending = self.value.trim() != a.get(&self.key).unwrap_or(default).trim();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(t("Применить", "Apply"))
                        .on_hover_text("Ctrl+Enter")
                        .clicked()
                        || edit.has_focus()
                            && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter))
                    {
                        actions.push(Action::SetField(
                            target.clone(),
                            self.key.clone(),
                            Some(self.value.clone()),
                        ));
                    }
                    if ui
                        .add_enabled(
                            a.get(&self.key).is_some(),
                            egui::Button::new(t("Сбросить", "Reset")),
                        )
                        .clicked()
                    {
                        actions.push(Action::SetField(target.clone(), self.key.clone(), None));
                    }
                    if target.instance.is_none()
                        && ui
                            .add_enabled(
                                !pending,
                                egui::Button::new(t("Сохранить префаб", "Save prefab")),
                            )
                            .on_disabled_hover_text(t(
                                "Сначала примените значение",
                                "Apply the value first",
                            ))
                            .clicked()
                    {
                        actions.push(Action::KeepBrush(a.clone()));
                    }
                });
                if !self.error.is_empty() {
                    ui.colored_label(Color32::GOLD, &self.error);
                } else if target.instance.is_none() {
                    ui.weak(t(
                        "Изменения префаба действуют при размещении.",
                        "Prefab edits apply to future placements.",
                    ));
                }
            });
        self.open = open;
    }
}
