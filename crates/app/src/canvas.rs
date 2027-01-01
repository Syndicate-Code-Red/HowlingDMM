use super::*;
impl Tab {
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        gpu: &egui_wgpu::RenderState,
        panels: &mut Panels,
        room: Option<&Room>,
        capture_initial: bool,
    ) -> Option<Action> {
        let room = self.prefab.as_ref().map(|(_, r)| r).or(room);
        let (rect, r) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        self.extent = [rect.width() / self.cam.zoom, rect.height() / self.cam.zoom];
        let cam = &mut self.cam;
        let ctx = ui.ctx();
        let blocked = !self.pending.is_empty() || ctx.memory(|m| m.top_modal_layer().is_some());
        if blocked {
            self.gesture.cancel();
        }
        let (pan, scroll, mouse, down, released, esc) = ctx.input(|i| {
            (
                i.pointer.middle_down() || i.key_down(egui::Key::Space),
                if panels.layout.pan_wheel {
                    i.raw_scroll_delta.y + i.raw_scroll_delta.x
                } else {
                    i.smooth_scroll_delta.y
                },
                i.pointer.hover_pos(),
                i.pointer.primary_down(),
                i.pointer.primary_released(),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let mut action = None;
        // A background transaction may finish while the pointer is down.
        if self.gesture_revision != self.doc.revision() {
            self.gesture.cancel();
            self.gesture_revision = self.doc.revision();
        }
        if esc && !blocked && !ctx.wants_keyboard_input() {
            self.gesture.cancel();
            if self.tool == Tool::Paste {
                self.tool = Tool::Select
            }
        }
        let modifiers = ctx.input(|i| i.modifiers);
        let tool = self
            .gesture
            .drag_tool
            .unwrap_or_else(|| panels.commands.modified(self.tool, modifiers));
        let mut focus = None;
        let mut aim = None;
        if !blocked
            && (!r.context_menu_opened() || r.secondary_clicked())
            && r.hovered()
            && let Some(mouse) = mouse
        {
            let delta = mouse - rect.center();
            if pan && (down || ctx.input(|i| i.pointer.middle_down())) {
                let d = ctx.input(|i| i.pointer.delta());
                cam.center[0] -= d.x / cam.zoom;
                cam.center[1] += d.y / cam.zoom
            }
            if scroll != 0. {
                if panels.layout.pan_wheel && !ctx.input(|i| i.key_down(egui::Key::Space)) {
                    if modifiers.ctrl {
                        cam.center[0] -= scroll / cam.zoom;
                    } else {
                        cam.center[1] += scroll / cam.zoom;
                    }
                } else {
                    cam.zoom_at([delta.x, delta.y], (scroll * 0.004).exp())
                }
            }
            self.hover = cam.pick([delta.x, delta.y], self.doc.map().size());
            let pressed = ctx.input(|i| i.pointer.primary_pressed());
            if let Some(p) = self.hover
                && matches!(
                    tool,
                    Tool::Pick | Tool::Move | Tool::Erase | Tool::Replace | Tool::Clear
                )
                && !pan
                && self.comparison.is_none()
            {
                let mut locks = self.doc.locks.clone();
                locks.0.extend_from_slice(&self.hidden);
                if tool != Tool::Clear && (tool != Tool::Move || self.gesture.start.is_none()) {
                    aim = self.atlas.hit(
                        self.doc.map(),
                        p,
                        cam.world([delta.x, delta.y]),
                        ctx.input(|i| (i.time * 1000.) as u64),
                        |a| {
                            !locks.protects(a)
                                && (matches!(a.kind(), "obj" | "mob")
                                    || tool == Tool::Pick && a.kind() == "turf")
                        },
                    );
                }
                let q = aim.map_or(p, |(q, _)| q);
                if let Some(stack) = self.doc.map().get(q) {
                    let i = if tool == Tool::Pick && aim.is_some() {
                        aim.map(|(_, i)| i)
                    } else if tool == Tool::Replace
                        && matches!(panels.brush.split('/').nth(1), Some("area" | "turf"))
                    {
                        stack.iter().position(|a| {
                            Some(a.kind()) == panels.brush.split('/').nth(1) && !locks.protects(a)
                        })
                    } else {
                        howling_tools::erase_target(stack, q, aim, &locks)
                    };
                    focus = i.and_then(|i| stack.get(i)).map(|a| (q, a.clone()));
                }
            }
            if self.comparison.is_none()
                && self.tool == Tool::Paste
                && let Some(p) = self.hover
                && let Some(room) = room
            {
                if self.gesture.last != Some(p) {
                    (self.gesture.writes, self.gesture.outside) =
                        if let Some(sel) = self.gesture.moving {
                            room.relocate(self.doc.map(), sel, p, &self.doc.locks)
                        } else if self.prefab.is_some() && panels.library.objects_only {
                            room.furnish(self.doc.map(), p, &self.doc.locks)
                        } else {
                            room.paste(self.doc.map(), p, &self.doc.locks)
                        };
                    self.gesture.last = Some(p);
                }
                if pressed && !pan && self.gesture.outside.is_empty() {
                    self.gesture.start = Some(p)
                }
            } else if self.comparison.is_none()
                && !pan
                && (!panels.brush.is_empty()
                    || matches!(
                        tool,
                        Tool::Erase | Tool::Clear | Tool::Move | Tool::Select | Tool::Pick
                    ))
                && !esc
                && let Some(p) = self.hover
                && (pressed || self.gesture.start.is_some() && (down || released))
            {
                let brush = panels
                    .sample
                    .clone()
                    .unwrap_or_else(|| Atom::new(panels.brush.as_str()));
                let mut locks = self.doc.locks.clone();
                locks.0.extend_from_slice(&self.hidden);
                let mut p = p;
                if matches!(tool, Tool::Pick | Tool::Move | Tool::Erase | Tool::Replace)
                    && (tool != Tool::Move || pressed)
                {
                    let hit = aim;
                    self.gesture.preferred = hit;
                    if let Some((q, _)) = hit {
                        p = q;
                    }
                }
                if tool == Tool::Move {
                    if pressed {
                        self.gesture.grab_offset = Some([
                            p.x as i64 - self.hover.unwrap().x as i64,
                            p.y as i64 - self.hover.unwrap().y as i64,
                        ]);
                    } else if let Some([dx, dy]) = self.gesture.grab_offset {
                        p.x = (p.x as i64 + dx).clamp(0, u32::MAX as i64) as u32;
                        p.y = (p.y as i64 + dy).clamp(0, u32::MAX as i64) as u32;
                    }
                }
                if tool != Tool::Pick {
                    self.gesture.drag_tool = Some(tool);
                }
                if tool == Tool::Move {
                    if pressed && modifiers.shift {
                        self.gesture.offset_origin = Some([mouse.x, mouse.y]);
                        self.gesture.nudge = panels.layout.nudge;
                    }
                    let offset = self.gesture.offset_origin.map(|[x, y]| {
                        let scale = self.atlas.tile as f32 / cam.zoom;
                        [
                            ((mouse.x - x) * scale).round() as i32,
                            ((y - mouse.y) * scale).round() as i32,
                        ]
                    });
                    self.gesture
                        .move_object(self.doc.map(), p, &locks, offset, |a, key| {
                            self.env.value(a, key).map(str::to_owned)
                        });
                } else if matches!(tool, Tool::Erase | Tool::Clear) {
                    let defaults = self.env.default_cell();
                    self.missing.extend(
                        defaults
                            .iter()
                            .filter(|a| !self.atlas.sprites.contains_key(*a))
                            .cloned(),
                    );
                    self.gesture
                        .erase(self.doc.map(), &locks, &defaults, p, tool == Tool::Clear);
                } else if tool == Tool::Fill {
                    self.gesture.start.get_or_insert(p);
                } else if tool == Tool::Pick {
                    if let Some(a) = self.doc.map().get(p).and_then(|s| {
                        if let Some((_, i)) = self.gesture.preferred {
                            return s.get(i);
                        }
                        s.iter()
                            .rev()
                            .filter(|a| matches!(a.kind(), "obj" | "mob"))
                            .chain(s.iter().filter(|a| !matches!(a.kind(), "obj" | "mob")))
                            .find(|a| !locks.protects(a))
                    }) {
                        panels.brush = a.path.to_string();
                        panels.sample = Some(a.clone());
                        panels.library.open = false;
                        panels.variables.brush = true;
                        if self.tool == Tool::Pick {
                            self.tool = Tool::Pencil;
                        }
                    }
                    self.gesture.preferred = None;
                } else if tool != Tool::Select
                    || panels.commands.legacy
                    || !self.gesture.drag_region(self.doc.map(), p, &locks)
                {
                    self.gesture.drag(self.doc.map(), &locks, tool, &brush, p)
                }
            }
        }
        if self.prefab.is_some() && (!r.hovered() || self.hover.is_none()) {
            self.gesture.finish();
        }
        if self.comparison.is_none() && released && self.gesture.start.is_some() {
            if (self.gesture.region.is_some() || tool == Tool::Move)
                && (!r.hovered() || self.hover.is_none() || !self.gesture.outside.is_empty())
            {
                self.gesture.cancel();
            } else if tool == Tool::Fill {
                if let Some(p) = self.gesture.start {
                    action = Some(Action::Flood(
                        p,
                        panels
                            .sample
                            .clone()
                            .unwrap_or_else(|| Atom::new(panels.brush.as_str())),
                    ))
                }
            } else if self.gesture.outside.is_empty()
                && self.gesture.writes.len() >= 128
                && self.gesture.moving.is_none()
            {
                action = Some(Action::Stroke(std::mem::take(&mut self.gesture.writes)));
            } else if self.gesture.outside.is_empty() {
                let result = self.doc.commit(
                    self.doc.revision(),
                    std::mem::take(&mut self.gesture.writes),
                );
                self.gesture_revision = self.doc.revision();
                if result.is_ok()
                    && self.gesture.moving.take().is_some()
                    && let (Some(p), Some(room)) = (self.gesture.last, room)
                {
                    self.gesture.selection = Some(howling_tools::Selection::new(
                        p,
                        Pos::new(p.x + room.width - 1, p.y + room.height - 1, p.z),
                    ));
                    self.tool = Tool::Select;
                }
            }
            self.gesture.finish();
            ctx.request_repaint();
        }
        let canvas = self.canvas.get_or_insert_with(|| {
            Arc::new(Canvas::new(
                &gpu.device,
                &gpu.queue,
                gpu.target_format,
                &self.atlas,
            ))
        });
        let brush = self
            .hover
            .filter(|_| {
                self.comparison.is_none()
                    && r.hovered()
                    && tool == Tool::Pencil
                    && !panels.brush.is_empty()
            })
            .and_then(|pos| {
                let atom = panels
                    .sample
                    .clone()
                    .unwrap_or_else(|| Atom::new(panels.brush.as_str()));
                Some((
                    pos,
                    howling_tools::paint(self.doc.map().get(pos)?, &atom, &self.doc.locks),
                ))
            });
        if let Some(c) = Arc::get_mut(canvas) {
            c.show_below(panels.layout.below && cam.z > 1);
            let mut hidden = std::borrow::Cow::Borrowed(self.hidden.as_slice());
            if !panels.layout.zone_icons || cam.zoom < 10. {
                hidden.to_mut().push("/area".into());
            }
            c.update(
                (&gpu.device, &gpu.queue),
                (
                    self.comparison.as_ref().unwrap_or(self.doc.map()),
                    &self.atlas,
                    if self.comparison.is_some() {
                        u64::MAX - self.comparison_revision
                    } else {
                        self.doc.revision()
                    },
                ),
                howling_renderer::Preview {
                    writes: &self.gesture.writes,
                    brush,
                    hidden: &hidden,
                },
                *cam,
                [rect.width(), rect.height()],
            );
            let ms = if capture_initial {
                0
            } else {
                ctx.input(|i| (i.time * 1000.) as u64)
            };
            if let Some(delay) = c.animate(&gpu.queue, ms) {
                ctx.request_repaint_after(delay)
            }
        }
        painter.add(egui_wgpu::Callback::new_paint_callback(
            rect,
            Paint(canvas.clone()),
        ));
        let origin = rect.center() + egui::vec2(-cam.center[0], cam.center[1]) * cam.zoom;
        let dimensions = self.doc.map().size();
        let bounds = egui::Rect::from_min_max(
            origin - egui::vec2(0., dimensions.y as f32 * cam.zoom),
            origin + egui::vec2(dimensions.x as f32 * cam.zoom, 0.),
        );
        if !bounds.contains_rect(rect) {
            let mut dots = egui::Mesh::default();
            let step = 24.;
            let mut y = rect.top() + (origin.y - rect.top()).rem_euclid(step);
            while y < rect.bottom() {
                let mut x = rect.left() + (origin.x - rect.left()).rem_euclid(step);
                while x < rect.right() {
                    let point = egui::pos2(x, y);
                    if !bounds.expand(4.).contains(point) {
                        dots.add_colored_rect(
                            egui::Rect::from_center_size(point, egui::Vec2::splat(1.6)),
                            Color32::from_rgb(39, 48, 68),
                        );
                    }
                    x += step;
                }
                y += step;
            }
            painter.add(dots);
            painter.rect_stroke(
                bounds.expand(1.),
                1.,
                Stroke::new(1_f32, Color32::from_rgb(64, 78, 100)),
                StrokeKind::Outside,
            );
        }
        if panels.grid && cam.zoom >= 8. {
            let stroke = Stroke::new(1_f32, Color32::from_white_alpha(34));
            let mut x = rect.left() + (origin.x - rect.left()).rem_euclid(cam.zoom);
            while x < rect.right() {
                painter.vline(x, rect.y_range(), stroke);
                x += cam.zoom
            }
            let mut y = rect.top() + (origin.y - rect.top()).rem_euclid(cam.zoom);
            while y < rect.bottom() {
                painter.hline(rect.x_range(), y, stroke);
                y += cam.zoom
            }
        }
        let cell = |p: Pos| {
            egui::Rect::from_min_size(
                origin + egui::vec2(p.x as f32 - 1., -(p.y as f32)) * cam.zoom,
                egui::Vec2::splat(cam.zoom),
            )
        };
        overlay::draw(
            &painter,
            cam,
            self.comparison.as_ref().unwrap_or(self.doc.map()),
            &self.hidden,
            &panels.layout,
            cell,
        );
        if let Some(sel) = self.gesture.selection
            && self.prefab.is_none()
            && sel.min.z == cam.z
        {
            let bounds = cell(sel.min).union(cell(sel.max));
            painter.rect_filled(
                bounds,
                0.,
                Color32::from_rgba_unmultiplied(65, 145, 250, 42),
            );
            painter.rect_stroke(
                bounds,
                0.,
                Stroke::new(2_f32, Color32::LIGHT_BLUE),
                StrokeKind::Inside,
            );
        }
        for &p in &self.gesture.outside {
            painter.rect_filled(
                cell(p),
                0.,
                Color32::from_rgba_unmultiplied(255, 60, 55, 150),
            );
        }
        for &p in self.gesture.writes.keys() {
            painter.rect_filled(
                cell(p),
                0.,
                if matches!(tool, Tool::Erase | Tool::Clear) {
                    Color32::from_rgba_unmultiplied(255, 65, 81, 115)
                } else {
                    Color32::from_rgba_unmultiplied(
                        55,
                        235,
                        194,
                        if self.tool == Tool::Paste { 28 } else { 88 },
                    )
                },
            );
        }
        if self.tool == Tool::Paste
            && let Some(start) = self.gesture.last
            && let Some(room) = room
        {
            let end = Pos::new(start.x + room.width - 1, start.y + room.height - 1, start.z);
            let area = cell(start).union(cell(end));
            let bad = !self.gesture.outside.is_empty();
            let empty = self.gesture.writes.is_empty();
            let color = if bad || empty {
                Color32::from_rgb(255, 131, 116)
            } else {
                howling_ui::MINT
            };
            painter.rect_stroke(area, 1., Stroke::new(1.6_f32, color), StrokeKind::Inside);
            let label = if bad {
                panels.lang.text("За границей", "Out of bounds")
            } else if empty {
                panels.lang.text("Нет объектов", "No objects")
            } else if self.prefab.is_some() && panels.library.objects_only {
                panels.lang.text("Объекты", "Objects")
            } else {
                panels.lang.text("Вставка", "Paste")
            };
            let text = format!("{label}   {} × {}", room.width, room.height);
            let galley = painter.layout_no_wrap(
                text,
                egui::FontId::proportional(13.),
                Color32::from_rgb(8, 21, 29),
            );
            let size = galley.size() + egui::vec2(16., 8.);
            let anchor = egui::pos2(
                area.left()
                    .min(rect.right() - size.x - 3.)
                    .max(rect.left() + 3.),
                (area.top() - size.y - 5.).max(rect.top() + 4.),
            );
            painter.rect_filled(egui::Rect::from_min_size(anchor, size), 5., color);
            painter.galley(anchor + egui::vec2(8., 4.), galley, Color32::BLACK);
        }
        if panels.review.open {
            for (first, last) in self.highlights.visible(*cam, rect.size() * 0.5) {
                painter.rect_stroke(
                    cell(first).union(cell(last)),
                    0.,
                    Stroke::new(1.7_f32, Color32::GOLD),
                    StrokeKind::Inside,
                );
            }
        }
        if let Some(p) = self.hover
            && r.hovered()
            && !blocked
            && !pan
            && !r.context_menu_opened()
        {
            let at = focus.as_ref().map_or(p, |(q, _)| *q);
            let tint = match tool {
                Tool::Erase | Tool::Clear => Color32::from_rgb(255, 102, 117),
                Tool::Replace | Tool::PaintReplace => Color32::GOLD,
                Tool::Pick => Color32::LIGHT_BLUE,
                _ => howling_ui::MINT,
            };
            painter.rect_stroke(cell(at), 0., Stroke::new(2_f32, tint), StrokeKind::Inside);
            if let Some(a) = self
                .doc
                .map()
                .get(p)
                .and_then(|s| s.iter().find(|a| a.kind() == "area"))
                && !self.hidden.iter().any(|k| {
                    a.path
                        .strip_prefix(k)
                        .is_some_and(|s| s.is_empty() || s.starts_with('/'))
                })
            {
                let name = self.env.value(a, "name").unwrap_or("").trim_matches('"');
                overlay::badge(
                    &painter,
                    rect.left_top() + egui::vec2(10., 10.),
                    format!("{}  {}", a.path, name),
                    overlay::zone(&a.path),
                );
            }
            if matches!(
                tool,
                Tool::Erase
                    | Tool::Clear
                    | Tool::Pick
                    | Tool::Replace
                    | Tool::PaintReplace
                    | Tool::Move
            ) && let Some(mouse) = mouse
                && self.comparison.is_none()
            {
                let t = |r, e| panels.lang.text(r, e);
                let mut label = howling_ui::tool_name(panels.lang, tool).to_owned();
                if let Some(key) = panels.commands.held_binding() {
                    label = format!(
                        "{}{}  ·  {label}",
                        if tool == Tool::Clear { "Alt+" } else { "" },
                        key
                    );
                }
                if panels.commands.held_binding().is_none() && tool == Tool::Erase {
                    label = format!("{}  ·  {label}", panels.commands.binding("E"));
                }
                let detail = match tool {
                    Tool::Clear => t("Вся клетка", "Whole tile").to_owned(),
                    Tool::Replace | Tool::PaintReplace if panels.brush.is_empty() => {
                        t("Сначала выберите кисть", "Choose a brush first").into()
                    }
                    Tool::PaintReplace => panels.brush.clone(),
                    _ => match focus {
                        Some((_, a))
                            if (tool == Tool::Move
                                || tool == Tool::Replace
                                    && !matches!(
                                        panels.brush.split('/').nth(1),
                                        Some("turf" | "area")
                                    ))
                                && !matches!(a.kind(), "obj" | "mob") =>
                        {
                            t("Нет объекта", "No object").into()
                        }
                        Some((_, a))
                            if tool == Tool::Erase && matches!(a.kind(), "area" | "turf") =>
                        {
                            let defaults = self.env.default_cell();
                            let base = defaults.iter().find(|b| b.kind() == a.kind()).unwrap();
                            if self.doc.locks.protects(base) {
                                t("Слой защищён", "Layer locked").into()
                            } else if base == &a {
                                t("Уже по умолчанию", "Already default").into()
                            } else {
                                format!("{}  ->  {}", a.path, base.path)
                            }
                        }
                        Some((_, a)) => a.path.to_string(),
                        None => t("Нет цели", "No target").into(),
                    },
                };
                overlay::badge(
                    &painter,
                    mouse + egui::vec2(17., 21.),
                    format!("{label}   {detail}"),
                    tint,
                );
            }
        }
        if !r.context_menu_opened() {
            self.context_cell = None;
        }
        if r.secondary_clicked() {
            self.context_cell = self
                .hover
                .and_then(|p| self.doc.map().get(p).map(|s| (p, s.clone())));
        }
        if action.is_none()
            && let Some((p, ref snapshot)) = self.context_cell
            && self.comparison.is_none()
            && let Some(stack) = self
                .doc
                .map()
                .get(p)
                .filter(|s| *s == snapshot && p.z == cam.z)
        {
            r.context_menu(|ui| {
                ui.strong(format!("X {}   Y {}   Z {}", p.x, p.y, p.z));
                for (idx, a) in stack.iter().enumerate() {
                    ui.push_id(idx, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button(format!("{}  {}", idx + 1, a.path)).clicked() {
                                action = Some(Action::Inspect(p, idx));
                                ui.close();
                            }
                            ui.menu_button("•••", |ui| {
                                if let Some(op) = howling_ui::instance_menu(
                                    ui,
                                    panels.lang,
                                    p,
                                    idx,
                                    stack,
                                    self.doc.locks.protects(a),
                                ) {
                                    action = Some(op);
                                }
                            });
                        })
                    });
                }
                ui.separator();
                let t = |r, e| panels.lang.text(r, e);
                ui.horizontal(|ui| {
                    if ui.button(t("Отменить", "Undo")).clicked() {
                        action = Some(Action::Undo);
                    }
                    if ui.button(t("Вернуть", "Redo")).clicked() {
                        action = Some(Action::Redo);
                    }
                    if self.gesture.selection.is_some() {
                        if ui.button(t("Копировать", "Copy")).clicked() {
                            action = Some(Action::CopyRoom);
                        }
                        if ui.button(t("Вырезать", "Cut")).clicked() {
                            action = Some(Action::RemoveSelection(true));
                        }
                    }
                    if room.is_some()
                        && self.prefab.is_none()
                        && ui.button(t("Вставить", "Paste")).clicked()
                    {
                        action = Some(Action::Tool(Tool::Paste));
                    }
                });
                if action.is_some() {
                    ui.close();
                }
            });
        }
        action
    }
}
