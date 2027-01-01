use super::*;
use std::collections::BTreeSet;
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Find,
    Changes,
    Check,
    Cleanup,
    Merge,
}
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Request {
    pub mode: Mode,
    pub text: String,
    pub exact: bool,
    pub variant: Option<Atom>,
    pub scope: u8,
    pub filter: u8,
    pub rules: [bool; 4],
}
#[derive(Clone)]
pub struct Row {
    pub pos: Pos,
    pub index: usize,
    pub title: String,
    pub before: Stack,
    pub after: Stack,
    pub base: Option<Stack>,
}
#[derive(Default)]
pub struct Review {
    pub ready: bool,
    pub focus: bool,
    pub follow: bool,
    pub navigated: bool,
    pub deleting: bool,
    pub side: u8,
    pub auto_count: usize,
    pub open: bool,
    pub req: Request,
    pub rows: Vec<Row>,
    pub revision: u64,
    pub excluded: BTreeSet<usize>,
    pub current: usize,
    pub replacement: String,
    pub owner: usize,
}
impl Review {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        v: &View<'_>,
        lang: Lang,
        actions: &mut Vec<Action>,
    ) {
        let t = |r, e| lang.text(r, e);
        if !self.open {
            return;
        }
        let previous = self.req.clone();
        egui::TopBottomPanel::bottom("review")
            .resizable(true)
            .default_height(220.)
            .height_range(140.0..=420.)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (mode, label) in [
                        (Mode::Find, t("Поиск", "Search")),
                        (Mode::Changes, t("Изменения", "Changes")),
                        (Mode::Check, t("Проверка", "Validation")),
                        (Mode::Cleanup, t("Очистка", "Cleanup")),
                        (Mode::Merge, t("Слияние", "Merge")),
                    ] {
                        if ui
                            .selectable_value(&mut self.req.mode, mode, label)
                            .changed()
                        {
                            self.clear()
                        }
                    }
                    ui.separator();
                    match self.req.mode {
                        Mode::Cleanup => {
                            ui.label(t(
                                "Значения, совпадающие с унаследованными",
                                "Overrides equal to defaults",
                            ));
                        }
                        Mode::Find => {
                            let field=ui.add(
                                egui::TextEdit::singleline(&mut self.req.text)
                                    .desired_width(172.)
                                    .hint_text(t(
                                        "Тип, имя, ключ=значение",
                                        "Type, name, key=value",
                                    )),
                            );
                            if self.focus{field.request_focus();self.focus=false;}
                            if field.changed(){self.req.variant=None;}
                            if field.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)){actions.push(Action::Scan(self.req.clone()));}
                            if self.req.variant.is_some() && ui.button(t("Параметры ×","Overrides ×")).clicked(){self.req.variant=None;}
                            ui.checkbox(&mut self.req.exact, t("Точный путь", "Exact path")).on_hover_text(t("Без флажка путь с / включает подтипы. Для поиска переопределений введите ключ=значение.","Unchecked paths starting with / include subtypes. Use key=value for overrides."));
                        }
                        Mode::Changes => {
                            for (i, label) in [
                                t("Все", "All"),
                                t("Добавлено", "Added"),
                                t("Удалено", "Removed"),
                                t("Изменено", "Modified"),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                ui.selectable_value(&mut self.req.filter, i as u8, label);
                            }
                        }
                        Mode::Check => {
                            for (i, label) in [
                                t("Типы", "Types"),
                                t("Кадры", "Frames"),
                                t("Клетки", "Cells"),
                                t("Дубли", "Duplicates"),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                ui.checkbox(&mut self.req.rules[i], label);
                            }
                        }
                        Mode::Merge => {
                            ui.label(t(
                                "Текущая карта — наша версия",
                                "Current map is our version",
                            ));
                        }
                    }
                    if self.req.mode != Mode::Merge {
                        for (i, label) in [t("Карта", "Map"), "Z", t("Выделение", "Selection")]
                            .into_iter()
                            .enumerate()
                        {
                            ui.selectable_value(&mut self.req.scope, i as u8, label);
                        }
                    }
                    if ui
                        .button(if self.req.mode == Mode::Merge {
                            t("База и вторая версия…", "Base and theirs…")
                        } else {
                            t("Показать", "Run")
                        })
                        .clicked()
                    {
                        actions.push(Action::Scan(self.req.clone()))
                    }
                    if ui.button(t("Закрыть", "Close")).clicked() {
                        self.open = false;
                    }
                });
                if !self.req.exact{self.req.variant=None;}
                if previous != self.req {
                    self.clear()
                }
                if !self.ready
                    || self.owner != v.selected
                    || v.doc.is_none_or(|d| d.revision() != self.revision)
                {
                    ui.weak(t("Обновите результаты", "Refresh results"));
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} {}", t("Найдено", "Found"), self.rows.len()));
                    if self.req.mode == Mode::Merge && self.ready {
                        ui.label(format!(
                            "{} {}",
                            t("Автоматически", "Automatic"),
                            self.auto_count
                        ));
                        for (i, label) in [
                            t("Наша", "Ours"),
                            t("База", "Base"),
                            t("Вторая", "Theirs"),
                            t("Итог", "Result"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            if ui
                                .selectable_value(&mut self.side, i as u8, label)
                                .changed()
                            {
                                actions.push(Action::Side(self.side))
                            }
                        }
                        if ui
                            .button(t("Сохранить результат…", "Save result…"))
                            .clicked()
                        {
                            actions.push(Action::MergeCopy)
                        }
                    }
                    if self.rows.is_empty() {
                        return;
                    }
                    let mut go = None;
                    if ui.button(t("Назад", "Previous")).clicked() {
                        go = Some((self.current + self.rows.len() - 1) % self.rows.len())
                    }
                    if ui.button(t("Далее", "Next")).clicked() {
                        go = Some((self.current + 1) % self.rows.len())
                    }
                    if let Some(i) = go {
                        self.current = i;
                        self.navigated=true; self.follow=true;
                        actions.push(Action::Jump(self.rows[i].pos));
                    }
                    match self.req.mode {
                        Mode::Cleanup => {
                            if ui
                                .button(t(
                                    "Удалить отмеченные переопределения",
                                    "Remove selected overrides",
                                ))
                                .clicked()
                            {
                                actions.push(Action::Clean)
                            }
                        }
                        Mode::Changes => {
                            if ui.button(t("Откатить клетку", "Revert cell")).clicked()
                            {
                                actions.push(Action::Revert(self.current))
                            }
                        }
                        Mode::Find => {
                            ui.add_enabled(!self.deleting,
                                egui::TextEdit::singleline(&mut self.replacement)
                                    .desired_width(210.)
                                    .hint_text(t("Новый путь", "Replacement path")),
                            );
                            if ui.button(t("Предпросмотр", "Preview")).clicked() {
                                actions.push(Action::Preview)
                            }
                            if ui
                                .button(if self.deleting{t("Удалить отмеченные","Delete checked")}else{t("Применить замену", "Apply replacement")})
                                .clicked()
                            {
                                actions.push(Action::Replace)
                            }
                            if ui.checkbox(&mut self.deleting,t("Удаление","Delete mode")).changed(){
                                for row in &mut self.rows {row.after=row.before.clone();}
                            }
                            ui.menu_button(t("Отметки","Check"),|ui|{
                                if ui.button(t("Все","All")).clicked(){self.excluded.clear();ui.close();}
                                if ui.button(t("Ни одного","None")).clicked(){self.excluded=(0..self.rows.len()).collect();ui.close();}
                                if ui.button(t("Инвертировать","Invert")).clicked(){self.excluded=(0..self.rows.len()).filter(|i|!self.excluded.contains(i)).collect();ui.close();}
                            });
                        }
                        Mode::Merge => {
                            if ui.button(t("Оставить нашу", "Keep ours")).clicked() {
                                actions.push(Action::Resolve(false))
                            }
                            if ui.button(t("Взять вторую", "Use theirs")).clicked() {
                                actions.push(Action::Resolve(true))
                            }
                        }
                        Mode::Check => {
                            if ui
                                .button(t("Перейти к объекту", "Inspect object"))
                                .clicked()
                            {
                                let r = &self.rows[self.current];
                                actions.push(Action::Inspect(r.pos, r.index))
                            }
                        }
                    }
                });
                ui.columns(3, |cols| {
                    let mut scroll=egui::ScrollArea::vertical().id_salt("hits");
                    if std::mem::take(&mut self.follow){scroll=scroll.vertical_scroll_offset((self.current as f32*(22.+cols[0].spacing().item_spacing.y)-40.).max(0.));}
                    scroll.show_rows(
                        &mut cols[0],
                        22.,
                        self.rows.len(),
                        |ui, range| {
                            for i in range {
                                let r = &self.rows[i];
                                ui.horizontal(|ui| {
                                    if matches!(self.req.mode, Mode::Find | Mode::Cleanup) {
                                        let mut use_it = !self.excluded.contains(&i);
                                        if ui.checkbox(&mut use_it, "").changed() {
                                            if use_it {
                                                self.excluded.remove(&i);
                                            } else {
                                                self.excluded.insert(i);
                                            }
                                        }
                                    }
                                    let p = r.pos;
                                    let hit=ui.add(
                                            egui::Button::selectable(
                                                self.current == i,
                                                format!(
                                                    "{} · {} · {}   {}",
                                                    p.x, p.y, p.z, r.title
                                                ),
                                            )
                                            .truncate(),
                                        );
                                    if self.req.mode==Mode::Find {
                                        hit.context_menu(|ui|{if let Some(action)=instance_menu(ui,lang,p,r.index,&r.before,v.doc.is_none_or(|doc|doc.locks.protects(&r.before[r.index]))){actions.push(action);}});
                                    }
                                    if hit.clicked() {
                                        self.current = i;
                                        self.navigated=true;
                                        actions.push(Action::Jump(p))
                                    }
                                });
                            }
                        },
                    );
                    if let Some(r) = self.rows.get(self.current) {
                        for (i, (label, stack)) in [
                            (t("До", "Before"), &r.before),
                            (t("После", "After"), &r.after),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            egui::ScrollArea::vertical().id_salt(("side", i)).show(
                                &mut cols[i + 1],
                                |ui| {
                                    ui.strong(label);
                                    stack_text(ui, stack);
                                    if i == 0
                                        && let Some(base) = &r.base
                                    {
                                        ui.strong(t("База", "Base"));
                                        stack_text(ui, base)
                                    }
                                },
                            );
                        }
                    }
                });
            });
    }
    pub fn operation(&self) -> &str {
        if self.deleting {
            ""
        } else {
            self.replacement.trim()
        }
    }
    pub fn clear(&mut self) {
        self.ready = false;
        self.follow = false;
        self.navigated = false;
        self.deleting = false;
        self.side = 0;
        self.auto_count = 0;
        self.rows.clear();
        self.excluded.clear();
        self.current = 0
    }
}
fn stack_text(ui: &mut egui::Ui, stack: &Stack) {
    for a in stack.iter() {
        ui.label(a.path.as_ref());
        for (k, v) in a.vars.iter() {
            ui.weak(format!("  {k} = {v}"));
        }
    }
}
