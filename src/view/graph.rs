//! A focused, paged neighborhood with explicit edge direction.
use super::{Links, View, button};
use crate::app::{
    Event, Model,
    graph::{Navigate, PAGE, Page},
};
use axiolog::{Filter, GraphHit, GraphNode};
use gpui::base::StyledExt as _;
use gpui::{
    AnyElement, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, component::ActiveTheme as _, div,
    prelude::FluentBuilder as _, px,
};
use gpui::{
    ClipboardItem,
    component::{
        Sizable as _,
        button::{Button, ButtonVariants as _},
    },
};
use retrowork_workbench::semantics::{Control, Role};

fn title(node: &GraphNode) -> String {
    match &node.anchor {
        Some(id) => format!("{}  ^{id}", node.title),
        None => node.title.clone(),
    }
}

fn label(key: &str, node: &GraphNode, sink: &Links, cx: &View<'_>) -> gpui::Div {
    let theme = cx.app.theme();
    let warning = matches!(node.kind.as_str(), "Missing" | "Ambiguous");
    div()
        .flex()
        .items_center()
        .gap_2()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .w(px(85.))
                .flex_none()
                .text_xs()
                .font_semibold()
                .text_color(if warning { theme.danger } else { theme.link })
                .child(node.kind.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .child(sink.rich(format!("{key}-text"), &node.title)),
        )
        .when_some(node.anchor.as_ref(), |s, id| {
            s.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(format!("^{id}")),
            )
        })
        .when_some(node.day.zip(node.line), |s, (day, line)| {
            s.child(
                div()
                    .text_xs()
                    .flex_none()
                    .text_color(theme.muted_foreground)
                    .child(format!("{day} · L{line}")),
            )
        })
}

fn link(hit: &GraphHit, index: usize, sink: &Links, cx: &View<'_>) -> AnyElement {
    let theme = cx.app.theme();
    let arrow = if hit.incoming { "←" } else { "→" };
    let relation = format!("{arrow} {}", hit.relation);
    let id = format!("graph-node-{index}");
    let node = hit.node.id;
    let text = if hit.relation.is_empty() {
        title(&hit.node)
    } else {
        format!("{relation} {}", title(&hit.node))
    };
    div()
        .id(SharedString::from(id.clone()))
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .py_2()
        .px_2()
        .border_b_1()
        .border_color(theme.border)
        .cursor_pointer()
        .hover(|s| s.bg(theme.accent))
        .when(!hit.relation.is_empty(), |s| {
            s.child(
                div()
                    .w(px(120.))
                    .flex_none()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(relation),
            )
        })
        .child(label(&id, &hit.node, sink, cx))
        .child(cx.observe(Control::new(id.clone(), Role::Row, &hit.node.kind).value(text)))
        .on_click(cx.component_listener(&id, move |_: &ClickEvent| {
            Some(Event::Graph(Navigate::Visit(node)))
        }))
        .into_any_element()
}

fn copy_link(id: &str, cx: &View<'_>) -> gpui::Div {
    let link = format!("[[^{id}]]");
    div()
        .relative()
        .child(
            Button::new("copy-link")
                .ghost()
                .small()
                .label("Copy link")
                .on_click(move |_: &ClickEvent, _, app| {
                    app.write_to_clipboard(ClipboardItem::new_string(link.clone()));
                }),
        )
        .child(cx.observe(Control::new("copy-link", Role::Button, "Copy link")))
}

fn focus(node: &GraphNode, page: &Page, sink: &Links, cx: &View<'_>) -> gpui::Div {
    let theme = cx.app.theme();
    let mut actions = div().flex().items_center().gap_1().flex_wrap();
    if let Some(row) = &page.source {
        let event = if row.section.is_some() {
            Event::OpenSection(row.clone())
        } else {
            Event::Show(Filter::Day(row.day))
        };
        actions = actions
            .child(button(cx, "graph-source", "Open source", event, false))
            .child(button(
                cx,
                "graph-edit",
                "Edit source",
                Event::StartEdit(row.clone()),
                false,
            ));
        if node.conflicting {
            actions = actions.child(
                div()
                    .text_color(theme.danger)
                    .child("Duplicate ID. Edit the source before citing."),
            );
        } else if let Some(id) = &node.anchor {
            actions = actions.child(copy_link(id, cx)).child(button(
                cx,
                "cite",
                "Cite in decision",
                Event::Cite(id.clone()),
                true,
            ));
        } else if matches!(node.kind.as_str(), "Fact" | "Decision")
            && let Some(line) = node.line
        {
            actions = actions.child(button(
                cx,
                "add-anchor",
                "Add link ID",
                Event::AddAnchor(row.clone(), line),
                true,
            ));
        }
    }
    if node.kind == "Missing" {
        actions =
            actions.child("No statement has this ID. Add it to the end of a fact or decision.");
    } else if node.kind == "Ambiguous" {
        actions = actions
            .child("Several statements share this ID. Edit a candidate to give it a unique ID.");
    }
    div()
        .bg(theme.muted)
        .rounded_md()
        .p_2()
        .flex()
        .flex_col()
        .gap_1()
        .text_sm()
        .child(label("selected", node, sink, cx))
        .child(actions)
}

fn kinds(query: &str, cx: &View<'_>) -> gpui::Div {
    let mut picker = div().flex().items_center().gap_1().flex_wrap();
    let current = query.split_whitespace().rfind(|s| s.starts_with("type:"));
    for (kind, label) in [
        ("fact", "Facts"),
        ("decision", "Decisions"),
        ("task", "Tasks"),
        ("record", "Records"),
        ("concept", "Concepts"),
        ("tag", "Tags"),
        ("missing", "Missing"),
        ("ambiguous", "Ambiguous"),
    ] {
        let token = format!("type:{kind}");
        let active = current == Some(token.as_str());
        let next = if active { String::new() } else { token };
        picker = picker.child(button(
            cx,
            &format!("graph-{kind}"),
            label,
            Event::Graph(Navigate::Kind(next)),
            active,
        ));
    }
    picker
}

pub(super) fn view(m: &Model, sink: &Links, cx: &View<'_>) -> AnyElement {
    let state = &m.graph;
    let page = &state.page;
    let theme = cx.app.theme();
    if m.pending {
        return div().text_sm().child("Searching…").into_any_element();
    }
    let mut bar = div().flex().items_center().gap_2().text_sm().flex_wrap();
    if state.focus.is_some() {
        bar = bar
            .child(button(
                cx,
                "graph-back",
                "Back",
                Event::Graph(Navigate::Back),
                false,
            ))
            .child(button(
                cx,
                "graph-all",
                "All nodes",
                Event::Graph(Navigate::All),
                false,
            ))
            .child(
                div()
                    .text_color(theme.muted_foreground)
                    .child("→ Outgoing     ← Backlinks"),
            );
    } else {
        bar = bar.child(kinds(&m.query, cx));
    }
    if state.offset > 0 {
        bar = bar.child(button(
            cx,
            "graph-prev",
            "Previous",
            Event::Graph(Navigate::Offset(state.offset.saturating_sub(PAGE))),
            false,
        ));
    }
    if page.links.len() > PAGE {
        bar = bar.child(button(
            cx,
            "graph-next",
            "Next",
            Event::Graph(Navigate::Offset(state.offset + PAGE)),
            false,
        ));
    }
    let empty = if state.focus.is_some() {
        "No matching links."
    } else if m.query.is_empty() {
        "Add a Fact: line or mention [[a concept]] in your journal."
    } else {
        "No matches. Try a different search or clear a filter."
    };
    let list = div()
        .id(SharedString::from(format!("graph-list-{}", m.top)))
        .min_h_0()
        .flex_1()
        .overflow_y_scroll()
        .when_some(page.selected.as_ref(), |s, node| {
            s.child(focus(node, page, sink, cx))
        })
        .when(page.links.is_empty(), |s| {
            s.child(
                div()
                    .py_3()
                    .text_sm()
                    .text_color(theme.muted_foreground)
                    .child(empty),
            )
        })
        .children(
            page.links
                .iter()
                .take(PAGE)
                .enumerate()
                .map(|(i, hit)| link(hit, i, sink, cx)),
        );
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .flex_1()
        .gap_2()
        .child(bar)
        .child(list)
        .into_any_element()
}
