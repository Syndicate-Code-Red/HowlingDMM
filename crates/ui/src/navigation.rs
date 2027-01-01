use super::*;
pub struct Navigation {
    pub show: bool,
    pub excerpt: Vec<(usize, String)>,
    pub source: Option<(String, std::path::PathBuf, usize)>,
    pub jump: Option<String>,
    pub dest: Pos,
    pub mini: Option<egui::TextureHandle>,
}
impl Default for Navigation {
    fn default() -> Self {
        Self {
            show: false,
            source: None,
            excerpt: vec![],
            jump: None,
            dest: Pos::new(1, 1, 1),
            mini: None,
        }
    }
}
impl Navigation {
    pub fn jump_dialog(
        &mut self,
        ctx: &egui::Context,
        v: &View<'_>,
        lang: Lang,
        actions: &mut Vec<Action>,
    ) {
        if let Some((name, file, line)) = &self.source {
            let t = |r, e| lang.text(r, e);
            let mut close = false;
            egui::Modal::new(egui::Id::new("source")).show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 60.).clamp(280., 730.));
                ui.heading(t("Определение в DM", "DM definition"));
                ui.colored_label(MINT, name);
                ui.label(file.display().to_string());
                ui.monospace(format!("{} {line}", t("Строка", "Line")));
                egui::ScrollArea::both()
                    .max_height((ctx.content_rect().height() - 280.).clamp(95., 360.))
                    .show(ui, |ui| {
                        for (n, text) in &self.excerpt {
                            let color = if n == line { MINT } else { MUTED };
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("{n:5}   {text}"))
                                        .monospace()
                                        .color(color),
                                )
                                .extend(),
                            );
                        }
                    });
                ui.horizontal(|ui| {
                    if ui.button(t("Копировать путь", "Copy path")).clicked() {
                        ctx.copy_text(file.display().to_string());
                    }
                    if ui.button(t("Путь и строка", "Path and line")).clicked() {
                        ctx.copy_text(format!("{}:{line}", file.display()));
                    }
                    if ui.button(t("Закрыть", "Close")).clicked()
                        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                    {
                        close = true;
                    }
                });
            });
            if close {
                self.source = None;
            }
        }
        let Some(text) = &mut self.jump else { return };
        let Some(doc) = v.doc else {
            self.jump = None;
            return;
        };
        let mut close = false;
        egui::Modal::new(egui::Id::new("go_to")).show(ctx, |ui| {
            ui.heading(lang.text("Перейти к координатам", "Go to coordinates"));
            ui.label("X, Y, Z");
            ui.text_edit_singleline(text).request_focus();
            let parts = text
                .split([',', ' ', ';'])
                .filter(|x| !x.is_empty())
                .map(str::parse::<u32>)
                .collect::<Result<Vec<_>, _>>();
            let pos = parts
                .ok()
                .and_then(|xyz| match xyz.as_slice() {
                    [x, y] => Some(Pos::new(*x, *y, v.z)),
                    [x, y, z] => Some(Pos::new(*x, *y, *z)),
                    _ => None,
                })
                .filter(|p| doc.map().size().contains(*p));
            if (ui
                .add_enabled(pos.is_some(), egui::Button::new(lang.text("Перейти", "Go")))
                .clicked()
                || ctx.input(|i| i.key_pressed(egui::Key::Enter)))
                && let Some(p) = pos
            {
                actions.push(Action::Jump(p));
                close = true;
            }
            if ui.button(lang.text("Отмена", "Cancel")).clicked()
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                close = true;
            }
        });
        if close {
            self.jump = None;
        }
    }
    pub fn menu(&mut self, ui: &mut egui::Ui, v: &View<'_>, lang: Lang, actions: &mut Vec<Action>) {
        let Some(doc) = v.doc else { return };
        let size = doc.map().size();
        let t = |r, e| lang.text(r, e);
        ui.menu_button(t("Переход", "Navigate"), |ui| {
            ui.horizontal(|ui| {
                for (axis, n, limit) in [
                    ("X ", &mut self.dest.x, size.x),
                    ("Y ", &mut self.dest.y, size.y),
                    ("Z ", &mut self.dest.z, size.z),
                ] {
                    ui.add(egui::DragValue::new(n).prefix(axis).range(1..=limit));
                }
                if ui.button(t("Перейти", "Go")).clicked() {
                    actions.push(Action::Jump(self.dest));
                    ui.close()
                }
            });
            ui.checkbox(&mut self.show, t("Мини-карта", "Minimap"));
            ui.horizontal(|ui| {
                if ui.button(t("Назад", "Back")).clicked() {
                    actions.push(Action::History(false));
                    ui.close()
                }
                if ui.button(t("Вперёд", "Forward")).clicked() {
                    actions.push(Action::History(true));
                    ui.close()
                }
            });
            if ui
                .button(t("Закладка в центре", "Bookmark center"))
                .clicked()
            {
                actions.push(Action::Bookmark(None))
            }
            for &p in v.bookmarks {
                ui.horizontal(|ui| {
                    if ui
                        .button(format!("X {}   Y {}   Z {}", p.x, p.y, p.z))
                        .clicked()
                    {
                        actions.push(Action::Jump(p));
                        ui.close()
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text(t("Удалить закладку", "Remove bookmark"))
                        .clicked()
                    {
                        actions.push(Action::Bookmark(Some(p)))
                    }
                });
            }
        });
    }
    pub fn map(&self, ctx: &egui::Context, v: &View<'_>, lang: Lang, actions: &mut Vec<Action>) {
        let Some(tex) = self.mini.as_ref().filter(|_| self.show) else {
            return;
        };
        let Some(doc) = v.doc else { return };
        let size = doc.map().size();
        egui::Window::new(lang.text("Мини-карта", "Minimap"))
            .id(egui::Id::new("minimap"))
            .default_pos(egui::pos2(280., 135.))
            .resizable(false)
            .show(ctx, |ui| {
                let r = ui.add(
                    egui::Image::new(tex)
                        .fit_to_exact_size(tex.size_vec2() * (190. / tex.size_vec2().max_elem()))
                        .sense(egui::Sense::click()),
                );
                let x = r.rect.width() / size.x as f32;
                let y = r.rect.height() / size.y as f32;
                let origin = r.rect.left_bottom();
                let center = origin + egui::vec2(v.center[0] * x, -v.center[1] * y);
                let bounds = egui::Rect::from_center_size(
                    center,
                    egui::vec2(v.extent[0] * x, v.extent[1] * y),
                );
                ui.painter_at(r.rect).rect_stroke(
                    bounds,
                    0.,
                    egui::Stroke::new(1.5_f32, MINT),
                    egui::StrokeKind::Inside,
                );
                if r.clicked()
                    && let Some(p) = r.interact_pointer_pos()
                {
                    actions.push(Action::Jump(Pos::new(
                        (((p.x - origin.x) / x) as u32 + 1).min(size.x),
                        (((origin.y - p.y) / y) as u32 + 1).min(size.y),
                        v.z,
                    )));
                }
            });
    }
}
