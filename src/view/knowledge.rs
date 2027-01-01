use super::{View, button, field, rich, section_action};
use crate::app::{Event, Model, TAG_PAGE};
use axiolog::{Filter, Row};
use gpui::base::StyledExt as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, component::ActiveTheme as _, div,
    prelude::FluentBuilder as _, px,
};
use gpui::{Entity, component::input::InputState};
use retrowork_workbench::{
    semantics::{Control, Role},
    views::{EventSink, Observer},
};
use std::rc::Rc;

pub(super) fn header(m: &Model, input: &Entity<InputState>, cx: &View<'_>) -> AnyElement {
    let muted = cx.app.theme().muted_foreground;
    let mut tabs = div().flex().items_center().gap_1().flex_wrap();
    for (id, name, filter) in [
        ("records", "Records", Filter::Knowledge),
        ("facts", "Facts & decisions", Filter::Facts),
        ("related-tasks", "Tasks", Filter::RelatedTasks),
        ("mentions", "Mentions", Filter::Mentions),
        ("graph", "Graph", Filter::Graph),
    ] {
        tabs = tabs.child(button(
            cx,
            id,
            name,
            Event::Browse(filter),
            m.filter == filter
                || (filter == Filter::Facts
                    && matches!(m.filter, Filter::Decisions | Filter::FactsOnly)),
        ));
    }
    let help = match m.filter {
        Filter::Facts | Filter::FactsOnly | Filter::Decisions => {
            "A fact is a checkable claim. A decision records a choice. Use Insert to mark either in a note."
        }
        Filter::Graph => {
            "Search by text, type:fact, #client=acme or rel:based-on. Select a node to explore its links."
        }
        Filter::Mentions => {
            "Select tags to find possible matches in untagged text. Review the draft before saving."
        }
        Filter::RelatedTasks => "Tasks inherit section tags. Combine tags to narrow the list.",
        _ => "Combine tags like #client=acme and #cloud=aws. Select #cloud for all providers.",
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .pb_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .child(
                    div()
                        .text_size(px(23.))
                        .font_semibold()
                        .child("Knowledge base"),
                )
                .child(tabs),
        )
        .child(div().text_sm().text_color(muted).child(help))
        .when(
            matches!(
                m.filter,
                Filter::Facts | Filter::FactsOnly | Filter::Decisions
            ),
            |s| s.child(kinds(m, cx)),
        )
        .when(m.filter != Filter::Graph, |s| {
            s.child(topics(m, input, cx, false))
        })
        .when_some(m.error.as_ref(), |s, e| {
            s.child(div().text_color(cx.app.theme().danger).child(e.clone()))
        })
        .into_any_element()
}

fn kinds(m: &Model, cx: &View<'_>) -> gpui::Div {
    let mut line = div().flex().gap_1();
    for (id, label, filter) in [
        ("both-kinds", "Both", Filter::Facts),
        ("facts-only", "Facts", Filter::FactsOnly),
        ("decisions-only", "Decisions", Filter::Decisions),
    ] {
        line = line.child(button(
            cx,
            id,
            label,
            Event::Browse(filter),
            m.filter == filter,
        ));
    }
    line
}

fn profile(m: &Model, cx: &View<'_>, name: &str) -> gpui::Div {
    let mut line = div().flex().items_center().gap_2().text_sm();
    if m.pending {
        return line;
    }
    if let Some(profile) = &m.profile {
        line = line
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(rich("tag-description".to_owned(), &profile.description).max_lines(2)),
            )
            .child(button(
                cx,
                "edit-profile",
                "Edit description",
                Event::StartEdit(profile.row.clone()),
                false,
            ));
    } else {
        line = line.child(button(
            cx,
            "describe",
            &format!("Describe #{name}"),
            Event::Describe(name.to_owned()),
            false,
        ));
    }
    line
}

fn tag_search(m: &Model, input: &Entity<InputState>, cx: &View<'_>, insert: bool) -> gpui::Div {
    let mut bar = div().flex().items_center().gap_1().flex_wrap().child(
        div()
            .w(px(202.))
            .flex()
            .child(field(cx, input, "tag-search", "Find a tag")),
    );
    let offset = m.lookup.1;
    if offset > 0 {
        bar = bar.child(button(
            cx,
            "tags-prev",
            "Previous",
            Event::TagOffset(offset.saturating_sub(TAG_PAGE)),
            false,
        ));
    }
    if m.topics.len() > TAG_PAGE {
        bar = bar.child(button(
            cx,
            "tags-next",
            "Next",
            Event::TagOffset(offset + TAG_PAGE),
            false,
        ));
    }
    if insert {
        return bar.child(
            div()
                .text_xs()
                .text_color(cx.app.theme().muted_foreground)
                .child("Choose a tag or type #key=value in your note"),
        );
    }
    bar = bar.child(button(
        cx,
        "all-tags",
        "All",
        Event::Show(m.filter),
        m.query.is_empty(),
    ));
    if m.filter != Filter::Mentions {
        bar = bar.child(button(
            cx,
            "untagged",
            "Untagged",
            Event::Topic("tag:none".into()),
            m.query.split_whitespace().any(|s| s == "tag:none"),
        ));
    }
    bar
}

pub(super) fn topics(
    m: &Model,
    input: &Entity<InputState>,
    cx: &View<'_>,
    insert: bool,
) -> AnyElement {
    let mut line = div()
        .id(if insert { "add-tags" } else { "filter-tags" })
        .flex()
        .flex_wrap()
        .gap_1()
        .max_h(px(86.))
        .overflow_y_scroll()
        .items_center();
    let active = if insert {
        axiolog::tags(&m.draft)
    } else {
        axiolog::search_tags(&m.query)
    };
    if !insert {
        for name in &active {
            let tag = format!("#{name}");
            line = line.child(button(
                cx,
                &format!("topic-{name}"),
                &format!("{tag}  ×"),
                Event::Topic(tag),
                true,
            ));
        }
    }
    for topic in m.topics.iter().take(TAG_PAGE) {
        let name = &topic.name;
        if active.contains(name) {
            continue;
        }
        let tag = format!("#{name}");
        let chip = if insert {
            button(
                cx,
                &format!("insert-{name}"),
                &tag,
                Event::InsertTag(name.clone()),
                false,
            )
        } else {
            let label = match m.filter {
                Filter::Knowledge => format!("{tag}  {}", topic.records),
                Filter::RelatedTasks => format!("{tag}  {}", topic.tasks),
                _ => tag.clone(),
            };
            button(
                cx,
                &format!("topic-{name}"),
                &label,
                Event::Topic(tag),
                false,
            )
        };
        line = line.child(chip);
    }
    if m.topics.is_empty() && !m.lookup.0.is_empty() {
        line = line.child(
            div()
                .text_sm()
                .text_color(cx.app.theme().muted_foreground)
                .child("No matching tags"),
        );
    }
    let mut panel = div()
        .flex()
        .flex_col()
        .gap_1()
        .child(tag_search(m, input, cx, insert))
        .child(line);
    if !insert && let [name] = active.as_slice() {
        panel = panel.child(profile(m, cx, name));
    }
    panel.into_any_element()
}

pub(super) fn fact(
    row: &Row,
    index: usize,
    observer: &Observer,
    sink: &Rc<EventSink<Event>>,
    app: &App,
) -> AnyElement {
    let source = row
        .section
        .as_ref()
        .map_or(Event::Show(Filter::Day(row.day)), |section| {
            Event::Follow(row.day, section.anchor.clone())
        });
    let mut card = div()
        .relative()
        .flex()
        .flex_col()
        .gap_1()
        .py_2()
        .border_b_1()
        .border_color(app.theme().border)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .child(row.title().to_owned()),
                )
                .child(section_action(
                    format!("source-{index}"),
                    "Open source",
                    source,
                    observer,
                    sink,
                )),
        )
        .child(
            observer.observe(
                Control::new(format!("fact-{index}"), Role::Row, row.title()).value(
                    row.facts
                        .iter()
                        .map(|s| format!("{}: {}", s.kind.label(), s.text))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            ),
        );
    for (i, text) in row.facts.iter().enumerate() {
        card = card.child(
            div()
                .pl_2()
                .border_l_2()
                .border_color(app.theme().link)
                .flex()
                .gap_2()
                .items_start()
                .child(
                    div()
                        .w(px(72.))
                        .text_sm()
                        .font_semibold()
                        .text_color(app.theme().muted_foreground)
                        .child(text.kind.label()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(rich(format!("claim-{index}-{i}"), &text.text)),
                )
                .when_some(text.anchor.as_ref(), |s, id| {
                    s.child(
                        div()
                            .text_xs()
                            .text_color(app.theme().muted_foreground)
                            .child(format!("^{id}")),
                    )
                })
                .child(section_action(
                    format!("explore-{index}-{i}"),
                    "Graph",
                    Event::Graph(crate::app::graph::Navigate::Inspect(row.clone(), text.line)),
                    observer,
                    sink,
                )),
        );
    }
    card.into_any_element()
}

pub(super) fn badges(
    tags: &[String],
    key: &str,
    task: bool,
    observer: &Observer,
    sink: &Rc<EventSink<Event>>,
    app: &App,
) -> gpui::Div {
    let mut line = div().flex().flex_wrap().items_center().gap_1();
    for tag in tags {
        let label = format!("#{tag}");
        let id = format!("badge-{key}-{tag}");
        let target = sink.clone();
        let event = Event::OpenTopic(label.clone(), task);
        let chip = div()
            .id(gpui::SharedString::from(id.clone()))
            .relative()
            .cursor_pointer()
            .text_xs()
            .rounded_md()
            .px_2()
            .py(px(2.))
            .bg(app.theme().muted)
            .hover(|s| s.bg(app.theme().accent))
            .child(label.clone())
            .child(observer.observe(Control::new(id, Role::Button, label)))
            .on_click(move |_, w, cx| {
                cx.stop_propagation();
                target.send_from(w, cx, |_| Some(event.clone()));
            });
        line = line.child(chip);
    }
    line
}
