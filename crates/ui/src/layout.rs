use super::*;
#[derive(Default)]
pub struct Layout {
    pub uncapped: bool,
    pub borders: bool,
    pub zone_icons: bool,
    pub link_camera: bool,
    pub nudge: u8,
    pub pan_wheel: bool,
    pub below: bool,
    pub mark_hidden: bool,
    pub swapped: bool,
    pub hidden: [bool; 2],
    pub widths: [f32; 2],
    pub full: bool,
    pub generation: u32,
    pub pins: Vec<String>,
    pub favorites: Vec<String>,
    pub brushes: Vec<String>,
    pub section: u8,
}
impl Layout {
    pub fn reset(&mut self) {
        self.hidden = [false; 2];
        self.widths = [264., 250.];
        self.full = false;
        self.swapped = false;
        self.generation += 1;
    }
    pub fn menu(&mut self, ui: &mut egui::Ui, lang: Lang) {
        ui.menu_button(lang.text("Вид", "View"), |ui| {
            for (i, label) in [
                lang.text("Библиотека", "Library"),
                lang.text("Инспектор", "Inspector"),
            ]
            .into_iter()
            .enumerate()
            {
                let mut visible = !self.hidden[i];
                if ui.checkbox(&mut visible, label).changed() {
                    self.hidden[i] = !visible
                }
            }
            ui.checkbox(
                &mut self.swapped,
                lang.text("Поменять панели местами", "Swap panels"),
            );
            ui.checkbox(
                &mut self.full,
                lang.text("Полный холст · F11", "Full canvas · F11"),
            );
            ui.checkbox(&mut self.link_camera,lang.text("Связать камеры вкладок","Link tab cameras")).on_hover_text(lang.text("Сохранять центр и масштаб при переходе между картами","Keep center and zoom across tabs"));
            ui.checkbox(&mut self.pan_wheel,lang.text("Колесо прокручивает карту","Wheel pans map")).on_hover_text(lang.text("Ctrl — горизонтально, пробел — масштаб","Ctrl for horizontal, Space for zoom"));
            ui.menu_button(lang.text("Сдвиг объекта с Shift","Shift drag offsets"),|ui|{
                for (i,label) in ["pixel_x / pixel_y","step_x / step_y","pixel_w / pixel_z"].into_iter().enumerate(){ui.selectable_value(&mut self.nudge,i as u8,label);}
            });
            ui.checkbox(&mut self.uncapped,lang.text("Без VSync после перезапуска","Disable VSync on restart")).on_hover_text(lang.text("Снижает задержку на некоторых дисплеях. Возможны разрывы кадра и рост нагрузки на GPU.","Can reduce latency on some displays. May cause tearing and increase GPU usage."));
            if ui
                .button(lang.text("Вернуть раскладку", "Reset layout"))
                .clicked()
            {
                self.reset();
                ui.close()
            }
        });
    }
    pub fn panel(&self, i: usize) -> egui::SidePanel {
        let id = egui::Id::new(("dock", i, self.generation, self.swapped));
        let panel = if (i == 0) ^ self.swapped {
            egui::SidePanel::left(id)
        } else {
            egui::SidePanel::right(id)
        };
        let width = if self.widths[i] >= 180. {
            self.widths[i]
        } else {
            [264., 250.][i]
        };
        panel.default_width(width).width_range(180.0..=500.)
    }
    pub fn header(&mut self, ui: &mut egui::Ui, i: usize, title: &str, lang: Lang) {
        let (grip, r) = ui.allocate_exact_size(egui::vec2(13., 20.), egui::Sense::drag());
        let color = if r.hovered() || r.dragged() {
            MINT
        } else {
            MUTED
        };
        for x in [-2.4, 2.4] {
            for y in [-5., 0., 5.] {
                ui.painter()
                    .circle_filled(grip.center() + egui::vec2(x, y), 1.25, color);
            }
        }
        if !title.is_empty() {
            ui.label(RichText::new(title).heading());
        }
        let r = r
            .on_hover_cursor(egui::CursorIcon::Grab)
            .on_hover_text(lang.text("Перетащите на другую сторону", "Drag to the opposite side"));
        if r.drag_stopped()
            && let Some(p) = ui.ctx().input(|i| i.pointer.latest_pos())
        {
            self.swapped = (p.x > ui.ctx().content_rect().center().x) ^ (i == 1)
        }
    }
}
pub fn welcome(
    ui: &mut egui::Ui,
    logo: &egui::TextureHandle,
    lang: Lang,
    paths: &[std::path::PathBuf],
    busy: bool,
) -> Option<Action> {
    let mut action = None;
    let t = |r, e| lang.text(r, e);
    let width = ui.available_width();
    let h = ui.available_height();
    let painter = ui.painter();
    let rect = ui.max_rect();
    for x in (0..width as i32).step_by(25) {
        for y in (0..h as i32).step_by(25) {
            painter.circle_filled(rect.min + egui::vec2(x as f32, y as f32), 1., LINE);
        }
    }
    let card_width = (width - 40.).clamp(280., 670.);
    let inner = card_width - 48.;
    let visible = paths.len().min(4) as f32;
    let top = ((h - 262. - visible * 34.) / 2.).max(8.);
    ui.add_space(top);
    ui.horizontal(|ui| {
        ui.add_space(((width - card_width) / 2. - 7.).max(0.));
        egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .stroke(egui::Stroke::new(1_f32, LINE))
            .corner_radius(14.)
            .inner_margin(24.)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(inner);
                    let (hero, _) =
                        ui.allocate_exact_size(egui::vec2(inner, 96.), egui::Sense::hover());
                    let painter = ui.painter_at(hero);
                    let at = hero.left_top();
                    painter.text(
                        at,
                        egui::Align2::LEFT_TOP,
                        t("РЕДАКТОР КАРТ    /    BYOND", "MAP EDITOR    /    BYOND"),
                        egui::FontId::monospace(12.),
                        MINT,
                    );
                    painter.text(
                        at + egui::vec2(0., 18.),
                        egui::Align2::LEFT_TOP,
                        "HowlingDMM",
                        egui::FontId::proportional(37.),
                        Color32::WHITE,
                    );
                    painter.text(
                        at + egui::vec2(0., 72.),
                        egui::Align2::LEFT_TOP,
                        t(
                            "Перетащите сюда файлы .dme и .dmm",
                            "Drop .dme and .dmm files here",
                        ),
                        egui::FontId::proportional(14.),
                        MUTED,
                    );
                    if inner > 505. {
                        painter.image(
                            logo.id(),
                            egui::Rect::from_min_size(
                                hero.right_top() - egui::vec2(96., 0.),
                                egui::Vec2::splat(96.),
                            ),
                            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                            Color32::WHITE,
                        );
                    }
                    ui.add_space(12.);
                    ui.horizontal_wrapped(|ui| {
                        for (primary, label, a) in [
                            (true, t("Открыть карту", "Open map"), Action::Open),
                            (
                                false,
                                t("Выбрать проект", "Choose project"),
                                Action::Project,
                            ),
                            (false, t("+  Новая карта", "+  New map"), Action::NewDialog),
                        ] {
                            let b = if primary {
                                egui::Button::new(RichText::new(label).color(INK).strong())
                                    .fill(MINT)
                            } else {
                                egui::Button::new(label)
                            };
                            if ui
                                .add_enabled(!busy, b.min_size(egui::vec2((inner - 15.) / 3., 40.)))
                                .clicked()
                            {
                                action = Some(a);
                            }
                        }
                    });
                    ui.add_space(9.);
                    ui.separator();
                    if busy {
                        ui.spinner();
                    } else if paths.is_empty() {
                        ui.weak(t(
                            "Комнаты    ·    M  Выделить область     Ctrl+Shift+B  Сохранить",
                            "Rooms    ·    M  Select a region     Ctrl+Shift+B  Save room",
                        ));
                    } else {
                        ui.small(t("НЕДАВНИЕ КАРТЫ", "RECENT MAPS"));
                        egui::ScrollArea::vertical()
                            .max_height((h - top - 264.).clamp(40., 150.))
                            .show(ui, |ui| {
                                for path in paths {
                                    let name =
                                        path.file_name().unwrap_or_default().to_string_lossy();
                                    if ui
                                        .add(
                                            egui::Button::new(name)
                                                .truncate()
                                                .min_size(egui::vec2(inner - 12., 28.)),
                                        )
                                        .on_hover_text(path.display().to_string())
                                        .clicked()
                                    {
                                        action = Some(Action::Recent(path.clone()));
                                    }
                                }
                            });
                    }
                });
            });
    });
    action
}
