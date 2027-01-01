//! Application identity and optional external links.
use super::{Event, Panel, View, button};
use gpui::{
    AnyElement, ClickEvent, IntoElement, ParentElement as _, Styled as _,
    base::StyledExt as _,
    component::{ActiveTheme as _, Sizable as _, button::Button},
    div, px,
};
use retrowork_workbench::semantics::{Control, Role};

fn link(cx: &View<'_>, id: &'static str, label: &'static str, url: &'static str) -> AnyElement {
    div()
        .relative()
        .child(
            Button::new(id)
                .small()
                .outline()
                .label(label)
                .on_click(move |_: &ClickEvent, _, app| app.open_url(url)),
        )
        .child(cx.observe(Control::new(id, Role::Button, label)))
        .into_any_element()
}

pub(super) fn panel(cx: &View<'_>) -> AnyElement {
    let theme = cx.app.theme();
    let title = concat!("Axiolog ", env!("CARGO_PKG_VERSION"));
    div()
        .flex()
        .flex_col()
        .gap_2()
        .px_5()
        .py_3()
        .bg(theme.muted)
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .relative()
                        .font_semibold()
                        .text_size(px(18.))
                        .child(title)
                        .child(cx.observe(Control::new("version", Role::Text, title))),
                )
                .child(button(
                    cx,
                    "about-close",
                    "Close",
                    Event::Panel(Panel::Closed),
                    false,
                )),
        )
        .child("A local Markdown journal for notes, tasks and the decisions behind them.")
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.muted_foreground)
                        .child(concat!(
                            "Built with RetroWork  ·  ",
                            env!("CARGO_PKG_LICENSE")
                        )),
                )
                .child(link(
                    cx,
                    "project",
                    "Source code",
                    env!("CARGO_PKG_REPOSITORY"),
                ))
                .child(link(
                    cx,
                    "sponsor",
                    "Sponsor on GitHub",
                    "https://github.com/sponsors/IllyaYalovyy",
                )),
        )
        .into_any_element()
}
