use super::{Links, View, button, section_action};
use crate::app::{Event, Model};
use axiolog::{CheckItem, Row};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _,
    assets::IconName,
    base::StyledExt as _,
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use retrowork_workbench::{
    semantics::{Control, Role},
    views::Observer,
};
use std::rc::Rc;

pub(super) fn convert(draft: &str, cx: &View<'_>) -> Option<AnyElement> {
    let draft = axiolog::Section::with_checkboxes(draft)?;
    Some(button(
        cx,
        "make-items",
        "Convert list items",
        Event::MakeItems(draft),
        false,
    ))
}

pub(super) fn header(model: &Model, cx: &View<'_>) -> AnyElement {
    let create = button(
        cx,
        "new-checklist",
        "New checklist",
        Event::Insert("## Checklist name\n\n#checklist", "Checklist name"),
        true,
    );
    let hint =
        "Open a list in a tab to check items. Select its title to edit. Reset clears the ticks.";
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pb_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().font_semibold().text_size(px(23.)).child("Checklists"))
                .child(create),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.app.theme().muted_foreground)
                .child(hint),
        )
        .when_some(model.error.as_ref(), |s, e| {
            s.child(div().text_color(cx.app.theme().danger).child(e.clone()))
        })
        .into_any_element()
}

pub(super) fn progress(
    row: &Row,
    index: usize,
    (checked, total): (usize, usize),
    observer: &Observer,
    sink: &Links,
    app: &App,
) -> AnyElement {
    let label = if total == 0 {
        "No checkboxes".to_owned()
    } else {
        format!("{checked} / {total} checked")
    };
    div()
        .flex()
        .items_center()
        .gap_2()
        .flex_none()
        .child(
            div()
                .text_sm()
                .text_color(app.theme().muted_foreground)
                .child(label),
        )
        .when(checked > 0, |s| {
            s.child(section_action(
                format!("reset-{index}"),
                "Reset",
                Event::Checklist(row.clone(), None),
                observer,
                sink,
            ))
        })
        .into_any_element()
}

pub(super) fn item(
    item: &CheckItem,
    index: usize,
    row: &Rc<Row>,
    observer: &Observer,
    sink: &Links,
    app: &App,
) -> AnyElement {
    let line = item.line;
    let id = format!("item-{index}-{line}");
    let target = sink.events.clone();
    let list = row.clone();
    let checked = item.checked;
    let icon = if checked {
        IconName::SquareCheck
    } else {
        IconName::Square
    };
    let toggle = div()
        .relative()
        .child(
            Button::new(SharedString::from(id.clone()))
                .small()
                .ghost()
                .icon(icon)
                .on_click(move |_, window, app| {
                    target.send_from(window, app, |_| {
                        Some(Event::Checklist((*list).clone(), Some(line)))
                    });
                }),
        )
        .child(
            observer.observe(Control::new(&id, Role::Button, item.text.clone()).selected(checked)),
        );
    let target = sink.events.clone();
    let edit = row.clone();
    div()
        .flex()
        .items_start()
        .gap_2()
        .pl(px(
            18. * f32::from(u8::try_from(item.depth.min(8)).unwrap_or(8))
        ))
        .child(toggle)
        .child(
            div()
                .id(SharedString::from(format!("{id}-edit")))
                .flex_1()
                .min_w_0()
                .cursor_pointer()
                .py(px(1.))
                .px_1()
                .rounded_md()
                .hover(|s| s.bg(app.theme().muted))
                .text_size(px(15.))
                .when(checked, |s| s.text_color(app.theme().muted_foreground))
                .child(sink.rich(id, &item.text))
                .on_click(move |_, window, app| {
                    target.send_from(window, app, |_| Some(Event::StartEdit((*edit).clone())));
                }),
        )
        .into_any_element()
}
