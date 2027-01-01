use super::*;
use std::collections::BTreeMap;
#[derive(Default)]
pub struct Commands {
    pub shortcuts: BTreeMap<String, String>,
    pub open: bool,
    pub legacy: bool,
    pub focus_types: bool,
    held: Option<(egui::Key, Tool)>,
    query: String,
    rebind: Option<&'static str>,
    error: bool,
}
fn key(event: &egui::Event) -> Option<String> {
    match event {
        egui::Event::Cut => Some("Ctrl+X".into()),
        egui::Event::Copy => Some("Ctrl+C".into()),
        egui::Event::Paste(_) => Some("Ctrl+V".into()),
        egui::Event::Key {
            key,
            physical_key,
            pressed: true,
            modifiers,
            repeat,
            ..
        } => {
            let code = physical_key.unwrap_or(*key);
            if *repeat
                && (!matches!(
                    code,
                    egui::Key::ArrowUp
                        | egui::Key::ArrowDown
                        | egui::Key::ArrowLeft
                        | egui::Key::ArrowRight
                        | egui::Key::Equals
                        | egui::Key::Plus
                        | egui::Key::Minus
                ) || modifiers.ctrl
                    || modifiers.alt)
            {
                return None;
            }
            let mut s = String::new();
            if modifiers.ctrl || modifiers.command {
                s.push_str("Ctrl+")
            }
            if modifiers.alt {
                s.push_str("Alt+")
            }
            if modifiers.shift {
                s.push_str("Shift+")
            }
            s.push_str(match code {
                egui::Key::ArrowUp => "ArrowUp",
                egui::Key::ArrowDown => "ArrowDown",
                egui::Key::ArrowLeft => "ArrowLeft",
                egui::Key::ArrowRight => "ArrowRight",
                egui::Key::Plus => "Equals",
                _ => code.name(),
            });
            Some(s)
        }
        _ => None,
    }
}
impl Commands {
    fn released(&self, ctx: &egui::Context) -> bool {
        let Some((held, _)) = self.held else {
            return false;
        };
        ctx.input(|i| {
            !i.focused
                || i.events.iter().any(|e| match e {
                    egui::Event::Key {
                        key,
                        physical_key,
                        pressed: false,
                        ..
                    } => held == physical_key.unwrap_or(*key),
                    _ => false,
                })
        })
    }
    pub fn effective(&self, tool: Tool) -> Tool {
        if tool == Tool::Paste {
            tool
        } else {
            self.held.map_or(tool, |(_, t)| t)
        }
    }
    pub fn clear_held(&mut self) {
        self.held = None;
    }
    pub fn modified(&self, base: Tool, modifiers: egui::Modifiers) -> Tool {
        match self.effective(base) {
            Tool::Erase if modifiers.alt => Tool::Clear,
            Tool::Pencil if modifiers.alt => Tool::PaintReplace,
            Tool::BoxFill if modifiers.ctrl && modifiers.alt => Tool::BorderReplace,
            Tool::BoxFill if modifiers.ctrl => Tool::Rect,
            Tool::BoxFill if modifiers.alt => Tool::BoxReplace,
            tool => tool,
        }
    }
    pub fn held_binding(&self) -> Option<&str> {
        Some(self.binding(match self.held?.1 {
            Tool::Pick => "HoldPick",
            Tool::Erase => "HoldDelete",
            Tool::Replace => "HoldReplace",
            _ => return None,
        }))
    }
    pub fn binding<'a>(&'a self, id: &'a str) -> &'a str {
        if let Some(key) = self.shortcuts.get(id) {
            return key;
        }
        if self.legacy {
            return id;
        }
        match id {
            "R" => "Shift+R",
            "F" => "Shift+F",
            "Ctrl+D" => "Ctrl+Shift+D",
            "HoldPick" => "S",
            "HoldDelete" => "D",
            "HoldReplace" => "R",
            "Types" => "F",
            "Deselect" => "Ctrl+D",
            "Ctrl+Shift+S" => "Ctrl+Alt+S",
            "SaveAll" => "Ctrl+Shift+S",
            _ => id,
        }
    }
    pub fn new(shortcuts: BTreeMap<String, String>) -> Self {
        Self {
            shortcuts,
            ..Default::default()
        }
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        lang: Lang,
        z: u32,
        max_z: u32,
        actions: &mut Vec<Action>,
        layout: &mut Layout,
    ) {
        let blocked = self.open
            || ctx.wants_keyboard_input()
            || ctx.memory(|m| m.top_modal_layer().is_some());
        if blocked || self.released(ctx) {
            self.held = None;
        }
        let shortcut = ctx.input(|i| i.events.iter().find_map(key));
        if !self.open && (blocked || shortcut.is_none()) {
            return;
        }
        let t = |r, e| lang.text(r, e);
        let mut rows = vec![
            (
                "Ctrl+Shift+O",
                t("Карты проекта", "Project maps"),
                Action::ProjectMaps,
            ),
            ("Ctrl+O", t("Открыть файл", "Open file"), Action::Open),
            ("Ctrl+N", t("Создать карту", "New map"), Action::NewDialog),
            ("Ctrl+S", t("Сохранить", "Save"), Action::Save),
            (
                "Ctrl+Shift+S",
                t("Сохранить копию", "Save copy"),
                Action::Copy,
            ),
            (
                "Ctrl+I",
                t(
                    "Переменные объекта или префаба",
                    "Object or prefab variables",
                ),
                Action::Variables,
            ),
            ("V", t("Префабы", "Prefabs"), Action::Variants(None)),
            ("5", t("Префаб 1", "Prefab 1"), Action::BrushSlot(0)),
            ("6", t("Префаб 2", "Prefab 2"), Action::BrushSlot(1)),
            ("7", t("Префаб 3", "Prefab 3"), Action::BrushSlot(2)),
            ("8", t("Префаб 4", "Prefab 4"), Action::BrushSlot(3)),
            ("9", t("Префаб 5", "Prefab 5"), Action::BrushSlot(4)),
            ("P", t("Комнаты", "Rooms"), Action::Prefabs(false)),
            (
                "Ctrl+Shift+B",
                t("Создать комнату", "Create room"),
                Action::Prefabs(true),
            ),
            ("Alt+1", t("Комната 1", "Room 1"), Action::Slot(0)),
            ("Alt+2", t("Комната 2", "Room 2"), Action::Slot(1)),
            ("Alt+3", t("Комната 3", "Room 3"), Action::Slot(2)),
            ("Alt+4", t("Комната 4", "Room 4"), Action::Slot(3)),
            ("Ctrl+Z", t("Отменить", "Undo"), Action::Undo),
            ("Ctrl+Y", t("Вернуть", "Redo"), Action::Redo),
            (
                "Ctrl+C",
                t("Копировать область", "Copy selection"),
                Action::CopyRoom,
            ),
            (
                "Ctrl+V",
                tool_name(lang, Tool::Paste),
                Action::Tool(Tool::Paste),
            ),
            (
                "B",
                tool_name(lang, Tool::Pencil),
                Action::Tool(Tool::Pencil),
            ),
            ("E", tool_name(lang, Tool::Erase), Action::Tool(Tool::Erase)),
            ("I", tool_name(lang, Tool::Pick), Action::Tool(Tool::Pick)),
            ("L", tool_name(lang, Tool::Line), Action::Tool(Tool::Line)),
            ("R", tool_name(lang, Tool::Rect), Action::Tool(Tool::Rect)),
            ("F", tool_name(lang, Tool::Fill), Action::Tool(Tool::Fill)),
            (
                "M",
                tool_name(lang, Tool::Select),
                Action::Tool(Tool::Select),
            ),
            ("G", t("Сетка", "Grid"), Action::Grid),
            (
                "PageUp",
                t("Уровень выше", "Level up"),
                Action::Level((z + 1).min(max_z)),
            ),
            (
                "PageDown",
                t("Уровень ниже", "Level down"),
                Action::Level(z.saturating_sub(1).max(1)),
            ),
            ("Alt+ArrowLeft", t("Назад", "Back"), Action::History(false)),
            (
                "Alt+ArrowRight",
                t("Вперёд", "Forward"),
                Action::History(true),
            ),
            (
                "Ctrl+B",
                t("Добавить закладку", "Add bookmark"),
                Action::Bookmark(None),
            ),
            (
                "Ctrl+R",
                t("Повернуть фрагмент", "Rotate room"),
                Action::Transform(Transform::Right),
            ),
            (
                "Ctrl+F",
                t("Поиск по карте", "Find on map"),
                Action::Review(Mode::Find),
            ),
            (
                "Ctrl+D",
                t("Показать изменения", "Show changes"),
                Action::Review(Mode::Changes),
            ),
            (
                "F8",
                t("Проверить карту", "Validate map"),
                Action::Review(Mode::Check),
            ),
            (
                "F3",
                t("Следующий результат", "Next match"),
                Action::NextHit(false),
            ),
            (
                "Shift+F3",
                t("Предыдущий результат", "Previous match"),
                Action::NextHit(true),
            ),
            (
                "Ctrl+Tab",
                t("Следующая карта", "Next map"),
                Action::CycleTab(false),
            ),
            (
                "Ctrl+Shift+Tab",
                t("Предыдущая карта", "Previous map"),
                Action::CycleTab(true),
            ),
            (
                "Ctrl+Shift+0",
                t("Показать все слои", "Show all layers"),
                Action::ShowAll,
            ),
            ("F11", t("Полный холст", "Full canvas"), Action::Full),
        ];
        rows.extend([
            (
                "Ctrl+Shift+Z",
                t("Повторить правку", "Redo edit"),
                Action::Redo,
            ),
            (
                "Ctrl+X",
                t("Вырезать область", "Cut selection"),
                Action::RemoveSelection(true),
            ),
            (
                "Delete",
                t("Удалить выделенное", "Delete selection"),
                Action::RemoveSelection(false),
            ),
            (
                "Ctrl+W",
                t("Закрыть карту", "Close map"),
                Action::CloseActive,
            ),
            ("Ctrl+Q", t("Выйти", "Quit"), Action::Quit),
            (
                "Ctrl+G",
                t("Перейти к координатам", "Go to coordinates"),
                Action::GoTo,
            ),
            (
                "F5",
                t("Вернуть раскладку", "Reset layout"),
                Action::ResetLayout,
            ),
            (
                "1",
                t("1 · Размещение", "1 · Place"),
                Action::Tool(Tool::Pencil),
            ),
            (
                "2",
                t("2 · Залить прямоугольник", "2 · Fill rectangle"),
                Action::Tool(Tool::BoxFill),
            ),
            (
                "3",
                t("3 · Выделить и переместить", "3 · Select and drag"),
                Action::Tool(Tool::Select),
            ),
            (
                "4",
                t("4 · Переместить объект", "4 · Move object"),
                Action::Tool(Tool::Move),
            ),
            (
                "Ctrl+0",
                t("Показать нижний Z", "Show level below"),
                Action::Below,
            ),
            (
                "Ctrl+1",
                t("Показать или скрыть зоны", "Toggle areas"),
                Action::Hide("/area".into()),
            ),
            (
                "Ctrl+2",
                t("Показать или скрыть полы", "Toggle turfs"),
                Action::Hide("/turf".into()),
            ),
            (
                "Ctrl+3",
                t("Показать или скрыть объекты", "Toggle objects"),
                Action::Hide("/obj".into()),
            ),
            (
                "Ctrl+4",
                t("Показать или скрыть мобов", "Toggle mobs"),
                Action::Hide("/mob".into()),
            ),
            (
                "Ctrl+ArrowUp",
                t("Следующий Z", "Next Z"),
                Action::Level((z + 1).min(max_z)),
            ),
            (
                "Ctrl+ArrowDown",
                t("Предыдущий Z", "Previous Z"),
                Action::Level(z.saturating_sub(1).max(1)),
            ),
            ("ArrowUp", t("Камера вверх", "Pan up"), Action::Pan(0, 1)),
            (
                "ArrowDown",
                t("Камера вниз", "Pan down"),
                Action::Pan(0, -1),
            ),
            (
                "ArrowLeft",
                t("Камера влево", "Pan left"),
                Action::Pan(-1, 0),
            ),
            (
                "ArrowRight",
                t("Камера вправо", "Pan right"),
                Action::Pan(1, 0),
            ),
            ("Equals", t("Приблизить", "Zoom in"), Action::Zoom(1.25)),
            ("Minus", t("Отдалить", "Zoom out"), Action::Zoom(0.8)),
        ]);
        if !self.legacy {
            rows.extend([
                (
                    "SaveAll",
                    t("Сохранить все карты", "Save all maps"),
                    Action::AllTabs(true),
                ),
                (
                    "Ctrl+Shift+W",
                    t("Закрыть все карты", "Close all maps"),
                    Action::AllTabs(false),
                ),
                (
                    "HoldPick",
                    t("Удерживать · Пипетка", "Hold · Pick"),
                    Action::Tool(Tool::Pick),
                ),
                (
                    "HoldDelete",
                    t("Удерживать · Ластик", "Hold · Erase"),
                    Action::Tool(Tool::Erase),
                ),
                (
                    "HoldReplace",
                    t("Удерживать · Замена", "Hold · Replace"),
                    Action::Tool(Tool::Replace),
                ),
                (
                    "Types",
                    t("Поиск по типам", "Find type"),
                    Action::FocusTypes,
                ),
                (
                    "Deselect",
                    t("Снять выделение", "Deselect"),
                    Action::Deselect,
                ),
            ]);
        }

        if !self.open {
            let Some(ref shortcut) = shortcut else { return };
            if shortcut == "Ctrl+Shift+P" {
                self.open = true;
                self.query.clear()
            } else {
                rows.sort_by_key(|(id, _, _)| !self.shortcuts.contains_key(*id));
                for (id, _, action) in rows {
                    let matched = shortcut == self.binding(id)
                        || shortcut.starts_with("Alt+")
                            && shortcut.strip_prefix("Alt+") == Some(self.binding(id))
                            && id.starts_with("Hold")
                        || matches!(
                            shortcut.as_str(),
                            "Shift+Equals"
                                | "Shift+ArrowUp"
                                | "Shift+ArrowDown"
                                | "Shift+ArrowLeft"
                                | "Shift+ArrowRight"
                        ) && shortcut.strip_prefix("Shift+") == Some(self.binding(id));
                    if matched {
                        ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
                        if id.starts_with("Hold")
                            && let Action::Tool(tool) = action
                        {
                            self.held = ctx.input(|i| {
                                i.events.iter().find_map(|e| match e {
                                    egui::Event::Key {
                                        key,
                                        physical_key,
                                        pressed: true,
                                        repeat: false,
                                        ..
                                    } => Some((physical_key.unwrap_or(*key), tool)),
                                    _ => None,
                                })
                            });
                            if self.released(ctx) {
                                self.held = None;
                            }
                            break;
                        }
                        if id == "F11" {
                            layout.full = !layout.full
                        } else {
                            actions.push(action)
                        }
                        break;
                    }
                }
                return;
            }
        }
        if shortcut.as_deref() == Some("Escape") {
            if self.rebind.take().is_none() {
                self.open = false
            }
            self.error = false;
            return;
        }
        if let Some(id) = self.rebind
            && let Some(s) = shortcut
        {
            self.error = s == "Ctrl+Shift+P"
                || rows
                    .iter()
                    .any(|(other, _, _)| *other != id && self.binding(other) == s);
            if !self.error {
                self.shortcuts.insert(id.to_string(), s);
                self.rebind = None;
                return;
            }
        }
        egui::Modal::new(egui::Id::new("commands")).show(ctx, |ui| {
            ui.set_width(460.);
            ui.heading(t("Команды и сочетания", "Commands and shortcuts"));
            ui.horizontal(|ui| {
                ui.label(t("Управление", "Controls"));
                ui.selectable_value(&mut self.legacy, false, "StrongDMM");
                ui.selectable_value(&mut self.legacy, true, "HowlingDMM");
            });
            if !self.legacy {
                ui.weak(t(
                    "1–4  Инструменты   ·   S / D / R  Удерживать   ·   Alt+D  Очистить",
                    "1–4  Tools   ·   Hold S / D / R   ·   Alt+D  Clear tile",
                ));
            }
            if self.rebind.is_some() {
                ui.label(t(
                    "Нажмите новое сочетание или Esc",
                    "Press a shortcut or Esc",
                ));
                if self.error {
                    ui.colored_label(
                        Color32::LIGHT_RED,
                        t("Сочетание занято", "Shortcut already in use"),
                    );
                }
            } else {
                ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .desired_width(f32::INFINITY)
                        .hint_text(t("Поиск команды", "Find command")),
                )
                .request_focus();
            }
            let mut first = true;
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 250.).max(100.))
                .show(ui, |ui| {
                    for (id, name, action) in rows {
                        if !name.to_lowercase().contains(&self.query.to_lowercase()) {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            if ui.add_sized([300., 26.], egui::Button::new(name)).clicked()
                                || first
                                    && self.rebind.is_none()
                                    && ctx.input(|i| i.key_pressed(egui::Key::Enter))
                            {
                                actions.push(action);
                                self.open = false;
                            }
                            if ui
                                .button(self.binding(id))
                                .on_hover_text(t("Изменить сочетание", "Reassign shortcut"))
                                .clicked()
                            {
                                self.rebind = Some(id)
                            }
                        });
                        first = false;
                    }
                });
            ui.horizontal(|ui| {
                if ui
                    .button(t("Сбросить сочетания", "Reset shortcuts"))
                    .clicked()
                {
                    self.shortcuts.clear();
                    self.rebind = None
                }
                if ui.button(t("Закрыть", "Close")).clicked() {
                    self.open = false;
                    self.rebind = None
                }
            });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn temporary_keys_restore_the_tool_and_respect_text_focus() {
        let ctx = egui::Context::default();
        let mut commands = Commands::default();
        let mut run = |pressed: bool, focus: bool| {
            let mut input = egui::RawInput::default();
            input.events.push(egui::Event::Key {
                key: egui::Key::X,
                physical_key: Some(egui::Key::S),
                pressed,
                repeat: false,
                modifiers: Default::default(),
            });
            let _ = ctx.run(input, |ctx| {
                if focus {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::new("text")));
                }
                commands.show(ctx, Lang::Ru, 1, 1, &mut vec![], &mut Layout::default());
            });
            commands.effective(Tool::Move)
        };
        assert_eq!(run(true, false), Tool::Pick);
        assert_eq!(run(false, false), Tool::Move);
        assert_eq!(run(true, true), Tool::Move);
    }
    #[test]
    fn physical() {
        assert_eq!(
            key(&egui::Event::Key {
                key: egui::Key::X,
                physical_key: Some(egui::Key::S),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::CTRL
            })
            .as_deref(),
            Some("Ctrl+S")
        );
    }
}
