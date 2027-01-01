//! Native quick access controls. Saving a view keeps its scope and query together.
use super::{View, button, field, view_title};
use crate::app::{
    Event, Model,
    shortcuts::{Command, Shortcut, Target},
};
use gpui::StatefulInteractiveElement as _;
use gpui::{
    AnyElement, ClickEvent, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, Styled as _,
    assets::IconName,
    base::StyledExt as _,
    component::{
        ActiveTheme as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::InputState,
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use retrowork_workbench::semantics::{Control, Role};

pub(super) fn pin_view(m: &Model, cx: &View<'_>) -> Option<AnyElement> {
    let pin = m.pin_view(view_title(m.filter))?;
    let saved = m.shortcuts.iter().any(|p| p.target == pin.target);
    Some(button(
        cx,
        "pin-view",
        if saved { "Rename pin" } else { "Pin view" },
        Event::Shortcut(Command::Name(pin)),
        false,
    ))
}

pub(super) fn name_field(input: &Entity<InputState>, cx: &View<'_>) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .pb_2()
        .child(div().text_sm().font_semibold().child("Quick access"))
        .child(field(cx, input, "pin-name", "Shortcut name"))
        .child(button(
            cx,
            "pin-save",
            "Save pin",
            Event::Shortcut(Command::Save),
            true,
        ))
        .child(button(
            cx,
            "pin-cancel",
            "Cancel",
            Event::Shortcut(Command::Cancel),
            false,
        ))
}

fn item(index: usize, pin: &Shortcut, cx: &View<'_>) -> gpui::Div {
    let id = format!("shortcut-{index}");
    let remove = format!("unpin-{index}");
    let target = pin.target.clone();
    let icon = match target {
        Target::Section(..) => IconName::Bookmark,
        Target::View(..) => IconName::Search,
    };
    div()
        .flex()
        .items_center()
        .gap_1()
        .flex_none()
        .rounded_md()
        .hover(|s| s.bg(cx.app.theme().background))
        .child(
            div()
                .id(SharedString::from(id.clone()))
                .relative()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap_2()
                .pl_3()
                .py_1()
                .cursor_pointer()
                .child(Icon::new(icon).size(px(14.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .child(pin.name.clone()),
                )
                .child(cx.observe(Control::new(id.clone(), Role::Button, pin.name.clone())))
                .on_click(cx.component_listener(&id, move |_: &ClickEvent| {
                    Some(Event::Shortcut(Command::Open(target.clone())))
                })),
        )
        .child(
            div()
                .relative()
                .child(
                    Button::new(SharedString::from(remove.clone()))
                        .small()
                        .ghost()
                        .icon(IconName::X)
                        .on_click(cx.component_listener(&remove, move |_: &ClickEvent| {
                            Some(Event::Shortcut(Command::Forget(index)))
                        })),
                )
                .child(cx.observe(Control::new(
                    remove,
                    Role::Button,
                    format!("Unpin {}", pin.name),
                ))),
        )
}

pub(super) fn list(m: &Model, cx: &View<'_>) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .gap_1()
        .mt_2()
        .child(
            div()
                .text_xs()
                .text_color(cx.app.theme().muted_foreground)
                .font_semibold()
                .px_3()
                .child("QUICK ACCESS"),
        )
        .when(m.shortcuts.is_empty(), |s| {
            s.child(
                div()
                    .text_sm()
                    .px_3()
                    .text_color(cx.app.theme().muted_foreground)
                    .child("Pin a section or save a view here."),
            )
        })
        .children(m.shortcuts.iter().enumerate().map(|(i, p)| item(i, p, cx)))
        .into_any_element()
}
