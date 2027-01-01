use super::*;
use egui::{Response, Stroke, Ui, vec2};

/// Icons share a 16-point grid. Labels remain visible at desktop widths.
pub fn button(ui: &mut Ui, tool: Tool, selected: bool, lang: Lang, key: &str) -> Response {
    let name = tool_name(lang, tool);
    let compact = ui.ctx().content_rect().width() < 950.;
    let res = ui.selectable_label(
        selected,
        if compact {
            "     ".into()
        } else if key.len() == 1 {
            format!("      {name}  {key}")
        } else {
            format!("      {name}")
        },
    );
    let origin = egui::pos2(
        if compact {
            res.rect.center().x - 8.
        } else {
            res.rect.left() + 7.
        },
        res.rect.center().y - 8.,
    );
    let p = ui.painter();
    let at = |x: i8, y: i8| origin + vec2(f32::from(x), f32::from(y));
    let color = if selected || res.hovered() {
        MINT
    } else {
        ui.visuals().text_color()
    };
    let pen = Stroke::new(1.4_f32, color);
    let path = |points: &[(i8, i8)]| {
        for ab in points.windows(2) {
            let [(a, b), (c, d)] = [ab[0], ab[1]];
            p.line_segment([at(a, b), at(c, d)], pen);
        }
    };
    match tool {
        Tool::Pencil => {
            path(&[(2, 14), (3, 10), (11, 2), (14, 5), (6, 13), (2, 14)]);
            path(&[(9, 4), (12, 7)]);
        }
        Tool::Erase => {
            path(&[(5, 14), (1, 10), (9, 2), (14, 7), (7, 14), (15, 14)]);
            path(&[(5, 6), (10, 11)]);
        }
        Tool::Pick => {
            path(&[(2, 14), (3, 10), (9, 4), (12, 7), (6, 13), (2, 14)]);
            path(&[(7, 2), (14, 9)]);
            p.line_segment([at(11, 5), at(14, 2)], Stroke::new(3_f32, color));
        }
        Tool::Line => {
            path(&[(3, 13), (13, 3)]);
            for v in [at(3, 13), at(13, 3)] {
                p.circle_filled(v, 2., color);
            }
        }
        Tool::Rect => path(&[(2, 3), (14, 3), (14, 13), (2, 13), (2, 3)]),
        Tool::Fill => {
            path(&[(1, 9), (7, 3), (13, 9), (7, 15), (1, 9), (13, 9)]);
            path(&[(3, 1), (8, 6)]);
            p.circle_filled(at(14, 13), 1.6, color);
        }
        Tool::Select => {
            for (x, y, dx, dy) in [
                (2, 2, 4, 4),
                (14, 2, -4, 4),
                (14, 14, -4, -4),
                (2, 14, 4, -4),
            ] {
                path(&[(x + dx, y), (x, y), (x, y + dy)]);
            }
        }
        Tool::Move => {
            path(&[(2, 8), (14, 8), (11, 5)]);
            path(&[(8, 2), (8, 14), (5, 11)])
        }
        Tool::PaintReplace | Tool::Replace => {
            path(&[(2, 5), (14, 5), (11, 2), (14, 5), (2, 11), (14, 11)])
        }
        Tool::BoxFill | Tool::BoxReplace | Tool::BorderReplace => {
            path(&[(2, 3), (14, 3), (14, 13), (2, 13), (2, 3), (14, 13)])
        }
        Tool::Clear => path(&[(2, 2), (14, 14), (8, 8), (14, 2), (2, 14)]),
        Tool::Paste => {
            path(&[(5, 3), (3, 3), (3, 14), (13, 14), (13, 3), (11, 3)]);
            path(&[(5, 2), (11, 2), (11, 5), (5, 5), (5, 2)]);
            path(&[(6, 9), (10, 9)]);
        }
    }
    let hint = match tool {
        Tool::Erase => lang.text(
            "Удерживайте временно или нажмите кнопку для постоянного режима. Alt очищает клетку.",
            "Hold for temporary use or click to keep active. Alt clears the tile.",
        ),
        Tool::Pick | Tool::Replace => lang.text(
            "Удерживайте клавишу и нажмите ЛКМ",
            "Hold the key and click",
        ),
        _ => "",
    };
    res.on_hover_text(format!("{name}  ·  {key}  {hint}"))
}

pub fn language_button(ui: &mut Ui, lang: &mut Lang) {
    let hint = format!("{} · {}", lang.text("Язык", "Language"), lang.name());
    let response = ui.add(egui::Button::new(" ").min_size(vec2(40., 0.)));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &hint)
    });
    flag(ui, response.rect.center(), *lang);
    egui::Popup::menu(&response).show(|ui| {
        ui.set_min_width(166.);
        for choice in Lang::ALL {
            let item = ui.add_sized(
                [166., 29.],
                egui::Button::selectable(choice == *lang, choice.name()),
            );
            flag(ui, item.rect.left_center() + vec2(23., 0.), choice);
            if item.clicked() {
                *lang = choice;
                ui.close();
                ui.ctx().request_repaint();
            }
        }
    });
    response.on_hover_text(hint);
}
fn flag(ui: &Ui, center: egui::Pos2, lang: Lang) {
    let size = vec2(if lang == Lang::En { 34. } else { 27. }, 18.);
    let flag = egui::Rect::from_center_size(center, size);
    let p = ui.painter_at(flag);
    let band = |y: f32, h: f32, c| {
        p.rect_filled(
            egui::Rect::from_min_size(flag.min + vec2(0., y), vec2(size.x, h)),
            0.,
            c,
        );
    };
    let red = Color32::from_rgb(215, 20, 45);
    band(0., 18., Color32::WHITE);
    match lang {
        Lang::De => {
            band(0., 6., Color32::BLACK);
            band(6., 6., red);
            band(12., 6., Color32::GOLD);
        }
        Lang::Pl => band(9., 9., red),
        Lang::It => {
            for (x, c) in [(0., Color32::from_rgb(0, 146, 70)), (18., red)] {
                p.rect_filled(
                    egui::Rect::from_min_size(flag.min + vec2(x, 0.), vec2(9., 18.)),
                    0.,
                    c,
                );
            }
        }
        Lang::Es => {
            band(0., 18., red);
            band(4.5, 9., Color32::from_rgb(255, 195, 0));
        }
        Lang::Tr => {
            band(0., 18., red);
            p.circle_filled(flag.min + vec2(10., 9.), 4.6, Color32::WHITE);
            p.circle_filled(flag.min + vec2(11.5, 9.), 3.75, red);
            let star = flag.min + vec2(16.7, 9.);
            for i in 0..5 {
                let point = |k: i32| {
                    star + egui::Vec2::angled(
                        std::f32::consts::PI + k as f32 * std::f32::consts::TAU / 5.,
                    ) * 2.6
                };
                p.add(egui::Shape::convex_polygon(
                    vec![star, point(i), point(i + 2)],
                    Color32::WHITE,
                    Stroke::NONE,
                ));
            }
        }
        Lang::Ru => {
            band(6., 6., Color32::from_rgb(0, 57, 166));
            band(12., 6., red);
        }
        Lang::En => {
            let stripe = size.y / 13.;
            p.rect_filled(flag, 0., Color32::WHITE);
            for row in (0..13).step_by(2) {
                let top = flag.min + vec2(0., row as f32 * stripe);
                p.rect_filled(
                    egui::Rect::from_min_size(top, vec2(size.x, stripe)),
                    0.,
                    Color32::from_rgb(178, 34, 52),
                );
            }
            let canton = vec2(size.x * 0.4, stripe * 7.);
            p.rect_filled(
                egui::Rect::from_min_size(flag.min, canton),
                0.,
                Color32::from_rgb(38, 57, 105),
            );
            for row in 0..9 {
                for col in 0..(6 - row % 2) {
                    let x = (2 * col + 1 + row % 2) as f32 / 12.;
                    let y = (row + 1) as f32 / 10.;
                    p.circle_filled(flag.min + vec2(x, y) * canton, 0.42, Color32::WHITE);
                }
            }
        }
    }
}

pub fn project_links(ui: &mut Ui, lang: Lang) {
    let t = |r, e| lang.text(r, e);
    for (name, url, hint, color) in [
        (
            "♥  Boosty",
            "https://boosty.to/alohadawn",
            t("Поддержать на Boosty", "Support on Boosty"),
            Color32::from_rgb(255, 144, 99),
        ),
        (
            "Discord",
            "https://discord.gg/qVHJ4AuW4C",
            t(
                "Присоединиться к Discord HowlingVoid",
                "Join the HowlingVoid Discord",
            ),
            Color32::from_rgb(165, 178, 255),
        ),
        (
            "HowlingVoid",
            "https://howlingvoid.org",
            t("Сайт HowlingVoid", "HowlingVoid website"),
            MINT,
        ),
    ] {
        let button = ui
            .add(egui::Button::new(RichText::new(name).color(color)).frame_when_inactive(false))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("{hint}\n{url}"));
        if button.clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(url));
        }
    }
}
