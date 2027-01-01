//! Calendar controls and read-only report rows. Actual edits happen at the source.
use super::{View, button, display_title, rich, section_action};
use crate::app::{Event, Model};
use axiolog::{Filter, Period, Report, Row};
use chrono::Local;
use gpui::{
    AnyElement, App, IntoElement, ParentElement as _, Styled as _, base::StyledExt as _,
    component::ActiveTheme as _, div, prelude::FluentBuilder as _, px,
};
use retrowork_workbench::{
    semantics::{Control, Role},
    views::{EventSink, Observer},
};
use std::rc::Rc;

fn kind_buttons(report: Report, period: Period, cx: &View<'_>) -> gpui::Div {
    let mut kinds = div().flex().gap_1().flex_wrap();
    for (id, label, kind) in [
        ("report-worked", "In progress", Report::Worked),
        ("report-completed", "Completed", Report::Completed),
        ("report-planned", "Planned", Report::Planned),
    ] {
        kinds = kinds.child(button(
            cx,
            id,
            label,
            Event::Browse(Filter::Report(kind, period)),
            report == kind,
        ));
    }
    kinds
}

pub(super) fn header(m: &Model, report: Report, period: Period, cx: &View<'_>) -> AnyElement {
    let kinds = kind_buttons(report, period, cx);
    let pick = |p| Event::Browse(Filter::Report(report, p));
    let mut periods = div().flex().gap_1().flex_wrap();
    for (id, label, p) in [
        ("last-month", "Last month", Period::Month(-1)),
        ("this-month", "This month", Period::Month(0)),
        ("this-quarter", "This quarter", Period::Quarter(0)),
        ("next-quarter", "Next quarter", Period::Quarter(1)),
    ] {
        periods = periods.child(button(cx, id, label, pick(p), period == p));
    }
    let (start, end) = period.bounds(Local::now().date_naive());
    let range = format!(
        "{} – {}",
        start.format("%b %-d, %Y"),
        end.format("%b %-d, %Y")
    );
    let count = match (m.pending, m.total) {
        (true, _) => "Loading…".into(),
        (_, 1) => "1 task".into(),
        (_, n) => format!("{n} tasks"),
    };
    let help = match report {
        Report::Worked => {
            "Work that overlapped this period. Use Start and Pause on an open task to track it."
        }
        Report::Completed => {
            "Dated completions, including tasks later reopened. Undated checkmarks are excluded."
        }
        Report::Planned => {
            "Open tasks scheduled in this period. A deadline alone does not schedule work."
        }
    };
    div()
        .flex()
        .flex_col()
        .gap_2()
        .pb_3()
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
                        .child("Task reports"),
                )
                .child(kinds),
        )
        .child(periods)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_wrap()
                .child(button(
                    cx,
                    "period-prev",
                    "Previous",
                    pick(period.shift(-1)),
                    false,
                ))
                .child(div().font_semibold().child(range))
                .child(button(
                    cx,
                    "period-next",
                    "Next",
                    pick(period.shift(1)),
                    false,
                ))
                .child(
                    div()
                        .relative()
                        .ml_auto()
                        .font_semibold()
                        .child(count.clone())
                        .child(cx.observe(Control::new("report-count", Role::Row, count))),
                ),
        )
        .child(
            div()
                .text_sm()
                .text_color(cx.app.theme().muted_foreground)
                .child(help),
        )
        .when_some(m.error.as_ref(), |s, e| {
            s.child(div().text_color(cx.app.theme().danger).child(e.clone()))
        })
        .into_any_element()
}

pub(super) fn item(
    row: &Row,
    index: usize,
    filter: Filter,
    observer: &Observer,
    sink: &Rc<EventSink<Event>>,
    app: &App,
) -> AnyElement {
    let Filter::Report(kind, period) = filter else {
        unreachable!()
    };
    let dates = row
        .activity(kind, period, Local::now().date_naive())
        .into_iter()
        .map(|(a, b)| {
            let first = a.format("%b %-d");
            if a == b {
                first.to_string()
            } else {
                format!("{first} – {}", b.format("%b %-d"))
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    let title = display_title(row);
    let context = std::iter::once(row.context.clone())
        .chain(row.tags.iter().map(|t| format!("#{t}")))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("  ");
    let theme = app.theme();
    div()
        .relative()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .py_2()
        .border_b_1()
        .border_color(theme.border)
        .child(
            div()
                .w(px(152.))
                .text_sm()
                .font_semibold()
                .child(dates.clone()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(15.))
                .child(rich(format!("task-report-{index}"), &title))
                .when(!context.is_empty(), |s| {
                    s.child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(context),
                    )
                }),
        )
        .child(section_action(
            format!("report-source-{index}"),
            "Source",
            Event::StartEdit(row.clone()),
            observer,
            sink,
        ))
        .child(
            observer
                .observe(Control::new(format!("report-{index}"), Role::Row, title).value(dates)),
        )
        .into_any_element()
}
