use super::*;
use howling_tools::StackEdit;

pub fn instance_menu(
    ui: &mut egui::Ui,
    lang: Lang,
    p: Pos,
    index: usize,
    stack: &Stack,
    locked: bool,
) -> Option<Action> {
    let a = stack.get(index)?;
    let t = |r, e| lang.text(r, e);
    let mut action = None;
    ui.set_min_width(188.);
    ui.colored_label(MINT, a.path.rsplit('/').next().unwrap_or_default());
    if ui.button(t("Префабы", "Prefabs")).clicked() {
        action = Some(Action::Variants(Some(a.clone())));
    }
    if ui
        .button(t("Взять с параметрами", "Sample with overrides"))
        .clicked()
    {
        action = Some(Action::Sample(a.clone()));
    }
    if ui.button(t("Копировать путь", "Copy path")).clicked() {
        ui.ctx().copy_text(a.path.to_string());
        ui.close();
    }
    if ui
        .button(t("Найти тип на карте", "Find type on map"))
        .clicked()
    {
        action = Some(Action::FindAtom(a.clone(), false));
    }
    if ui
        .button(t("Найти с теми же параметрами", "Find matching overrides"))
        .clicked()
    {
        action = Some(Action::FindAtom(a.clone(), true));
    }
    if ui.button(t("Определение в DM", "DM definition")).clicked() {
        action = Some(Action::Definition(a.path.to_string()));
    }
    ui.separator();
    if locked {
        ui.weak(t("Слой защищён", "Layer locked"));
    }
    for (op, title) in [
        (StackEdit::Duplicate, t("Дублировать", "Duplicate")),
        (StackEdit::Top, t("Наверх стека", "Move to top")),
        (StackEdit::Bottom, t("Вниз стека", "Move to bottom")),
        (
            StackEdit::Replace,
            t("Заменить кистью", "Replace with brush"),
        ),
        (StackEdit::Reset, t("Сбросить параметры", "Reset overrides")),
        (StackEdit::Delete, t("Удалить объект", "Delete object")),
    ] {
        let allowed = match op {
            StackEdit::Reset => !a.vars.is_empty(),
            StackEdit::Replace => true,
            _ => matches!(a.kind(), "obj" | "mob"),
        };
        if ui
            .add_enabled(!locked && allowed, egui::Button::new(title))
            .clicked()
        {
            action = Some(Action::StackEdit(p, index, stack.clone(), op));
        }
    }
    ui.separator();
    if ui
        .button(t("Скрыть / показать этот тип", "Hide / show this type"))
        .clicked()
    {
        action = Some(Action::Hide(a.path.to_string()));
    }
    if action.is_some() {
        ui.close();
    }
    action
}
