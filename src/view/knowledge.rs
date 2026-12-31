use super::{View, button, rich, section_action};
use crate::app::{Event, Model};
use axiolog::{Filter, Row};
use gpui::base::StyledExt as _;
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, component::ActiveTheme as _, div,
    prelude::FluentBuilder as _, px,
};
use retrowork_workbench::{
    semantics::{Control, Role},
    views::{EventSink, Observer},
};
use std::rc::Rc;

pub(super) fn header(m: &Model, cx: &View<'_>) -> AnyElement {
    let muted = cx.app.theme().muted_foreground;
    let mut tabs = div().flex().items_center().gap_1().flex_wrap();
    for (id, name, filter) in [
        ("records", "Records", Filter::Knowledge),
        ("facts", "Facts & decisions", Filter::Facts),
        ("related-tasks", "Tasks", Filter::RelatedTasks),
        ("mentions", "Mentions", Filter::Mentions),
    ] {
        tabs = tabs.child(button(
            cx,
            id,
            name,
            Event::Browse(filter),
            m.filter == filter,
        ));
    }
    let help = match m.filter {
        Filter::Facts => {
            "Write “Fact:” or “Decision:” in a note, or use a Facts or Decisions subheading."
        }
        Filter::Mentions => {
            "Select tags to find possible matches in untagged text. Review the draft before saving."
        }
        Filter::RelatedTasks => "Tasks inherit section tags. Combine tags to narrow the list.",
        _ => {
            "Combine tags to find shared records. Add #project-b and #client-a anywhere in a note."
        }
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
        .child(topics(m, cx, false))
        .when_some(m.error.as_ref(), |s, e| {
            s.child(div().text_color(cx.app.theme().danger).child(e.clone()))
        })
        .into_any_element()
}

pub(super) fn topics(m: &Model, cx: &View<'_>, insert: bool) -> AnyElement {
    let mut line = div()
        .id(if insert { "add-tags" } else { "filter-tags" })
        .flex()
        .flex_wrap()
        .gap_1()
        .max_h(px(94.))
        .overflow_y_scroll()
        .items_center();
    let active = if insert {
        axiolog::tags(&m.draft)
    } else {
        axiolog::tags(&m.query.replace("tag:#", "#"))
    };
    if insert {
        line = line.child(
            div()
                .text_xs()
                .text_color(cx.app.theme().muted_foreground)
                .child("Type #new-tag or add an existing tag"),
        );
    } else {
        line = line.child(button(
            cx,
            "all-tags",
            "All",
            Event::Show(m.filter),
            m.query.is_empty(),
        ));
        if m.filter != Filter::Mentions {
            line = line.child(button(
                cx,
                "untagged",
                "Untagged",
                Event::Topic("tag:none".into()),
                m.query.split_whitespace().any(|s| s == "tag:none"),
            ));
        }
    }
    for topic in m.topics.iter() {
        let name = &topic.name;
        let selected = active.contains(name);
        let tag = format!("#{name}");
        let chip = if insert {
            if selected {
                continue;
            }
            button(
                cx,
                &format!("insert-{name}"),
                &tag,
                Event::InsertTag(name.clone()),
                false,
            )
        } else {
            let count = if m.filter == Filter::RelatedTasks {
                topic.tasks
            } else {
                topic.records
            };
            if count == 0 && !selected && m.filter != Filter::Mentions {
                continue;
            }
            let label = if matches!(m.filter, Filter::Knowledge | Filter::RelatedTasks) {
                format!("{tag}  {count}")
            } else {
                tag.clone()
            };
            button(
                cx,
                &format!("topic-{name}"),
                &label,
                Event::Topic(tag),
                selected,
            )
        };
        line = line.child(chip);
    }
    line.into_any_element()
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
                Control::new(format!("fact-{index}"), Role::Row, row.title())
                    .value(row.facts.join("\n")),
            ),
        );
    for (i, text) in row.facts.iter().enumerate() {
        card = card.child(
            div()
                .pl_2()
                .border_l_2()
                .border_color(app.theme().link)
                .child(rich(format!("claim-{index}-{i}"), text)),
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
