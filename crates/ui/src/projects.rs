use super::*;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Default)]
pub struct ProjectMaps {
    pub dme: PathBuf,
    pub files: Vec<(String, PathBuf)>,
    pub skipped: usize,
    query: String,
    checked: BTreeSet<usize>,
    focused: bool,
    confirm: Option<BTreeSet<usize>>,
    visible: Vec<usize>,
}
impl ProjectMaps {
    pub fn show(&mut self, ctx: &egui::Context, lang: Lang, actions: &mut Vec<Action>) -> bool {
        let t = |r, e| lang.text(r, e);
        let mut close = false;
        egui::Modal::new(egui::Id::new("project_maps")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 60.).clamp(280., 730.));
            ui.heading(t("Карты проекта", "Project maps"));
            ui.colored_label(
                MINT,
                self.dme.file_name().unwrap_or_default().to_string_lossy(),
            );
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .desired_width(f32::INFINITY)
                    .hint_text(t("Название или часть пути", "Name or path")),
            );
            if !self.focused || field.changed() {
                self.focused = true;
                field.request_focus();
                let q = self.query.to_lowercase();
                self.visible = self
                    .files
                    .iter()
                    .enumerate()
                    .filter(|(_, pair)| pair.0.to_lowercase().contains(&q))
                    .map(|(i, _)| i)
                    .collect();
            }
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!("{} / {}", self.visible.len(), self.files.len()));
                if ui
                    .button(t("Выбрать найденные", "Select matches"))
                    .clicked()
                    || ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::A))
                {
                    self.checked.extend(self.visible.iter().copied());
                }
                if ui.button(t("Снять выбор", "Clear selection")).clicked()
                    || ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::D))
                {
                    self.checked.clear();
                }
                if self.skipped > 0 {
                    ui.weak(format!("{} {}", t("Пропущено", "Skipped"), self.skipped));
                }
            });
            let mut launch = false;
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 270.).clamp(100., 450.))
                .show_rows(ui, 25., self.visible.len(), |ui, range| {
                    for &i in &self.visible[range] {
                        let path = &self.files[i].0;
                        let response = ui
                            .add_sized(
                                [ui.available_width(), 25.],
                                egui::Button::selectable(self.checked.contains(&i), path)
                                    .truncate(),
                            )
                            .on_hover_text(path);
                        if response.double_clicked() {
                            self.checked.clear();
                            self.checked.insert(i);
                            launch = true;
                        } else if response.clicked() && !self.checked.remove(&i) {
                            self.checked.insert(i);
                        }
                    }
                });
            if self.visible.is_empty() {
                ui.weak(t("Нет подходящих карт", "No matching maps"));
            }
            if self.confirm.as_ref().is_some_and(|set| set != &self.checked) {
                self.confirm = None;
            }
            ui.separator();
            if self.confirm.is_some() {
                ui.colored_label(ui.visuals().warn_fg_color, t(
                    "Много карт. Проверьте количество и подтвердите открытие. Esc остановит очередь.",
                    "Many maps selected. Check the count and confirm. Esc stops the queue."
                ));
            }
            ui.horizontal_wrapped(|ui| {
                let count = self.checked.len();
                let label = if self.confirm.is_some() {
                    format!("{} · {count}", t("Подтвердить", "Confirm"))
                } else if count == 0 {
                    t("Открыть первую", "Open first").to_owned()
                } else {
                    format!("{} · {count}", t("Открыть", "Open"))
                };
                if ui
                    .add_enabled(
                        count > 0 || !self.visible.is_empty(),
                        egui::Button::new(label),
                    )
                    .clicked()
                    || ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, repeat: false, .. })))
                {
                    launch = true;
                }
                if ui.button(t("Другие файлы…", "Browse…")).clicked() {
                    actions.push(Action::BrowseMaps(self.dme.clone()));
                    close = true;
                }
                if ui.button(t("Отмена", "Cancel")).clicked()
                    || ctx.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    close = true;
                }
            });
            if launch && !close {
                if self.checked.len() > 8 && self.confirm.is_none() {
                    self.confirm = Some(self.checked.clone());
                    return;
                }
                if self.checked.is_empty() {
                    self.checked.extend(self.visible.first().copied());
                }
                if !self.checked.is_empty() {
                    let files = self
                        .checked
                        .iter()
                        .map(|&i| self.files[i].1.clone())
                        .collect();
                    actions.push(Action::OpenMaps(self.dme.clone(), files));
                    close = true;
                }
            }
        });
        close
    }
}
