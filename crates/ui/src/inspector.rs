use super::*;
#[derive(Default)]
pub struct Inspector {
    pub quick: [Option<i32>; 3],
    pub fields: std::collections::BTreeMap<String, (String, bool, bool)>,
    pub stack: Option<Stack>,
    pub target: Option<(Pos, usize)>,
    pub key: String,
    pub value: String,
    pub multiple: bool,
    pub icons: Vec<(String, egui::TextureHandle)>,
}
pub struct Detail<'a> {
    pub original: Option<&'a str>,
    pub inherited: Option<&'a str>,
    pub unknown: bool,
    pub error: Option<&'a str>,
    pub count: usize,
    pub mixed: bool,
}
impl Inspector {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        v: &View<'_>,
        lang: Lang,
        nudge: u8,
        actions: &mut Vec<Action>,
    ) {
        let t = |r, e| lang.text(r, e);
        let Some(doc) = v.doc else { return };
        let Some(p) = self.target.map(|v| v.0).or(v.pos) else {
            return;
        };
        let Some(stack) = v.comparison.unwrap_or(doc.map()).get(p) else {
            self.target = None;
            return;
        };
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("X {}   Y {}   Z {}", p.x, p.y, p.z))
                    .monospace()
                    .color(MINT),
            );
            if self.target.is_some() && ui.small_button(t("Отпустить", "Unpin")).clicked()
            {
                self.target = None
            }
        });
        if v.comparison.is_some() {
            ui.small(t("СРАВНЕНИЕ · ПРОСМОТР", "COMPARISON · READ ONLY"));
            egui::ScrollArea::vertical().show(ui, |ui| {
                for a in stack.iter() {
                    ui.label(a.path.as_ref());
                    for (key, value) in a.vars.iter() {
                        ui.weak(format!("{key} = {value}"));
                    }
                }
            });
            return;
        }
        ui.label(
            RichText::new(format!(
                "{}    {}",
                t("СОДЕРЖИМОЕ", "CONTENTS"),
                stack.len()
            ))
            .size(11.)
            .color(MUTED),
        );
        egui::ScrollArea::vertical()
            .id_salt(("inspect", self.target))
            .show(ui, |ui| {
                let pinned = self
                    .target
                    .map(|(_, idx)| idx)
                    .filter(|idx| *idx < stack.len());
                for idx in pinned
                    .into_iter()
                    .chain((0..stack.len()).filter(|idx| Some(*idx) != pinned))
                {
                    let a = &stack[idx];
                    ui.push_id(idx, |ui| {
                        let selected = self.target == Some((p, idx));
                        let color = match a.kind() {
                            "area" => Color32::from_rgb(181, 156, 246),
                            "turf" => Color32::from_rgb(125, 185, 247),
                            "mob" => Color32::from_rgb(252, 193, 111),
                            _ => MINT,
                        };
                        let (rect, res) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 30.),
                            egui::Sense::click(),
                        );
                        let pnt = ui.painter_at(rect);
                        pnt.rect_filled(
                            rect,
                            5.,
                            if selected || res.hovered() {
                                ui.visuals().selection.bg_fill
                            } else {
                                SURFACE
                            },
                        );
                        pnt.rect_filled(
                            egui::Rect::from_min_size(
                                rect.min + egui::vec2(0., 5.),
                                egui::vec2(3., 20.),
                            ),
                            2.,
                            color,
                        );
                        pnt.text(
                            rect.left_center() + egui::vec2(10., 0.),
                            egui::Align2::LEFT_CENTER,
                            (idx + 1).to_string(),
                            egui::FontId::monospace(12.),
                            color,
                        );
                        let mut job = egui::text::LayoutJob::simple_singleline(
                            a.path.to_string(),
                            egui::FontId::proportional(13.),
                            Color32::WHITE,
                        );
                        job.wrap.max_width = (rect.width() - 37.).max(10.);
                        job.wrap.max_rows = 1;
                        job.wrap.break_anywhere = true;
                        let g = pnt.layout_job(job);
                        pnt.galley(
                            rect.left_center() + egui::vec2(30., -g.size().y * 0.5),
                            g,
                            Color32::WHITE,
                        );
                        res.context_menu(|ui| {
                            if let Some(action) =
                                instance_menu(ui, lang, p, idx, stack, doc.locks.protects(a))
                            {
                                actions.push(action);
                            }
                        });
                        if res.on_hover_text(a.path.as_ref()).clicked() {
                            actions.push(Action::Inspect(p, idx));
                        }
                        if !selected {
                            return;
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button(t("Взять тип", "Use type")).clicked() {
                                actions.push(Action::Choose(a.path.to_string()))
                            }
                            if ui
                                .small_button(t("Переменные…", "Variables…"))
                                .on_hover_text("Ctrl+I")
                                .clicked()
                            {
                                actions.push(Action::OpenFields(false));
                            }
                        });
                        if !a.vars.is_empty()
                            && ui
                                .small_button(t("Взять с параметрами", "Sample with overrides"))
                                .clicked()
                        {
                            actions.push(Action::Sample(a.clone()))
                        }
                        if v.detail.as_ref().is_some_and(|d| d.unknown) {
                            ui.colored_label(
                                Color32::GOLD,
                                t("Тип не найден в проекте", "Type not found in project"),
                            );
                        }
                        if let Some(detail) = &v.detail
                            && let Some(message) = detail.error
                        {
                            ui.colored_label(
                                Color32::LIGHT_RED,
                                format!("{} {message}", t("Нет кадра", "Missing frame")),
                            );
                        }
                        ui.add_enabled_ui(!doc.locks.protects(a), |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for key in [
                                    "name",
                                    "dir",
                                    "icon_state",
                                    "pixel_x",
                                    "pixel_y",
                                    "color",
                                    "alpha",
                                ] {
                                    if ui.selectable_label(self.key == key, key).clicked() {
                                        self.key = key.into();
                                        self.value = a.get(key).unwrap_or_default().into()
                                    }
                                }
                            });
                            for (k, val) in a.vars.iter() {
                                if ui.link(format!("{k} = {val}")).clicked() {
                                    self.key = k.to_string();
                                    self.value = val.to_string()
                                }
                            }
                            ui.separator();
                            ui.text_edit_singleline(&mut self.key);
                            if let Some(d) = &v.detail {
                                for (label, value) in [
                                    (t("На диске", "On disk"), d.original),
                                    (t("По умолчанию", "Default"), d.inherited),
                                    (t("На карте", "Override"), a.get(&self.key)),
                                ] {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.weak(label);
                                        ui.label(value.unwrap_or("—"));
                                    });
                                }
                                ui.checkbox(
                                    &mut self.multiple,
                                    t(
                                        "Все этого типа в выделении",
                                        "All of this type in selection",
                                    ),
                                );
                                if self.multiple {
                                    ui.label(format!(
                                        "{} {} {}",
                                        t("Объектов", "Objects"),
                                        d.count,
                                        if d.mixed {
                                            t("Разные значения", "Mixed values")
                                        } else {
                                            ""
                                        }
                                    ));
                                }
                            }
                            if self.key == "dir" {
                                egui::Grid::new("dir").spacing([2., 2.]).show(ui, |ui| {
                                    for (y, row) in
                                        [[9, 1, 5], [8, 0, 4], [10, 2, 6]].into_iter().enumerate()
                                    {
                                        for (x, d) in row.into_iter().enumerate() {
                                            if d == 0 {
                                                ui.label("·");
                                            } else {
                                                let selected = self.value == d.to_string();
                                                let row = ui.add_sized(
                                                    [34., 26.],
                                                    egui::Button::selectable(selected, ""),
                                                );
                                                let vector =
                                                    egui::vec2(x as f32 - 1., y as f32 - 1.)
                                                        .normalized()
                                                        * 14.;
                                                ui.painter().arrow(
                                                    row.rect.center() - vector * 0.5,
                                                    vector,
                                                    egui::Stroke::new(
                                                        1.6f32,
                                                        if selected {
                                                            MINT
                                                        } else {
                                                            Color32::WHITE
                                                        },
                                                    ),
                                                );
                                                if row.on_hover_text(format!("dir = {d}")).clicked()
                                                {
                                                    self.value = d.to_string()
                                                }
                                            }
                                        }
                                        ui.end_row();
                                    }
                                });
                            }
                            if self.key == "icon_state" {
                                egui::ScrollArea::vertical()
                                    .max_height(105.)
                                    .id_salt("icons")
                                    .show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            for (name, tex) in &self.icons {
                                                let img = egui::Image::new(tex)
                                                    .fit_to_exact_size(egui::vec2(28., 28.));
                                                if ui
                                                    .add(egui::Button::image(img))
                                                    .on_hover_text(name)
                                                    .clicked()
                                                {
                                                    self.value = format!("\"{name}\"")
                                                }
                                            }
                                        });
                                    });
                            }
                            let input = ui.text_edit_multiline(&mut self.value);
                            if input.has_focus()
                                && ui.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Enter))
                            {
                                actions.push(Action::Variable(Some(self.value.trim().into())));
                            }
                            ui.horizontal_wrapped(|ui| {
                                if ui.button(t("Применить", "Apply")).clicked() {
                                    actions.push(Action::Variable(Some(self.value.clone())))
                                }
                                if ui.button(t("Сбросить", "Reset")).clicked() {
                                    actions.push(Action::Variable(None))
                                }
                            });
                            if !self.multiple {
                                ui.separator();
                                ui.weak(t("Быстрая правка", "Quick edit"));
                                let axes = match nudge {
                                    1 => ["step_x", "step_y"],
                                    2 => ["pixel_w", "pixel_z"],
                                    _ => ["pixel_x", "pixel_y"],
                                };
                                for (i, key) in [axes[0], axes[1], "dir"].into_iter().enumerate() {
                                    let old = a
                                        .get(key)
                                        .or_else(|| self.fields.get(key).map(|v| v.0.as_str()))
                                        .unwrap_or(if key == "dir" { "2" } else { "0" });
                                    let Ok(initial) = old.parse::<i32>() else {
                                        continue;
                                    };
                                    let val = self.quick[i].unwrap_or(initial);
                                    ui.horizontal(|ui| {
                                        ui.add_sized([67., 24.], egui::Label::new(key));
                                        let mut step = 0;
                                        if ui.small_button("−").clicked() {
                                            step = -1
                                        }
                                        let response = ui.add_sized(
                                            [52., 24.],
                                            egui::Label::new(
                                                RichText::new(val.to_string())
                                                    .monospace()
                                                    .color(MINT),
                                            ),
                                        );
                                        if ui.small_button("+").clicked() {
                                            step = 1
                                        }
                                        if response
                                            .on_hover_text(t(
                                                "Колесо меняет значение, затем нажмите OK",
                                                "Scroll to adjust, then press OK",
                                            ))
                                            .hovered()
                                        {
                                            ui.input_mut(|input| {
                                                let dy = input.raw_scroll_delta.y;
                                                if dy != 0. {
                                                    step = if dy > 0. { 1 } else { -1 };
                                                    input.smooth_scroll_delta.y = 0.;
                                                }
                                            });
                                        }
                                        if step != 0 {
                                            let next = if key == "dir" {
                                                let dirs = [1, 5, 4, 6, 2, 10, 8, 9];
                                                let j = dirs
                                                    .iter()
                                                    .position(|v| *v == val)
                                                    .unwrap_or(4);
                                                dirs[(j as i32 + step).rem_euclid(8) as usize]
                                            } else {
                                                val.saturating_add(step)
                                            };
                                            self.quick[i] = Some(next);
                                        }
                                        if let Some(value) = self.quick[i]
                                            && ui.small_button("OK").clicked()
                                        {
                                            self.key = key.into();
                                            self.value = value.to_string();
                                            self.quick[i] = None;
                                            actions
                                                .push(Action::Variable(Some(self.value.clone())));
                                        }
                                    });
                                }
                            }
                        });
                        ui.separator();
                    });
                }
            });
    }
}
