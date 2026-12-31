//! Native workbench document. Only the input controls retain toolkit state.

use axiolog::{Filter, Row};
use chrono::Local;
use gpui::base::StyledExt as _;
use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ListAlignment, ListState, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription,
    assets::IconName,
    component::{
        ActiveTheme as _, Icon, Sizable as _,
        button::{Button, ButtonVariants as _},
        input::{Input, InputEvent, InputState},
    },
    div, list,
    prelude::FluentBuilder as _,
};
use retrowork_workbench::{
    px,
    semantics::{Control, Role},
    views::{EventSink, Observer, ViewContext, ViewRenderer},
};
use std::cell::RefCell;

use crate::app::{Edit, Event, Model, strip_task};
type View<'a> = ViewContext<'a, Event>;

#[derive(Default)]
pub struct JournalView(RefCell<Option<Fields>>);

struct Fields {
    draft: Entity<InputState>,
    search: Entity<InputState>,
    _subscriptions: [Subscription; 2],
    focus: u64,
    document: u64,
    list: ListState,
    top: u64,
    last_rows: std::rc::Weak<Vec<Row>>,
}

impl Fields {
    fn new(cx: &mut View<'_>, document: u64) -> Self {
        let draft = cx
            .app
            .new(|app| InputState::new(cx.window, app).placeholder("Write a note or task…"));
        let search = cx
            .app
            .new(|app| InputState::new(cx.window, app).placeholder("Search   Ctrl+K"));
        let update = cx.sink("entry");
        let edit = cx.window.subscribe(
            &draft,
            cx.app,
            move |input, event: &InputEvent, window, app| match event {
                InputEvent::Change => {
                    update.send(
                        Event::Draft(input.read(app).value().to_string()),
                        window,
                        app,
                    );
                }
                InputEvent::PressEnter { .. } => {
                    update.send(Event::Save, window, app);
                }
                _ => {}
            },
        );
        let update = cx.sink("query");
        let find = cx.window.subscribe(
            &search,
            cx.app,
            move |input, event: &InputEvent, window, app| {
                if matches!(event, InputEvent::Change) {
                    update.send(
                        Event::Search(input.read(app).value().to_string()),
                        window,
                        app,
                    );
                }
            },
        );
        Self {
            draft,
            search,
            _subscriptions: [edit, find],
            focus: 0,
            document,
            list: ListState::new(0, ListAlignment::Top, px(120.)),
            top: 0,
            last_rows: std::rc::Weak::new(),
        }
    }
    fn sync(&mut self, model: &Model, cx: &mut View<'_>) {
        for (input, value) in [(&self.draft, &model.draft), (&self.search, &model.query)] {
            if input.read(cx.app).value().as_ref() != value {
                input.update(cx.app, |field, app| {
                    field.set_value(value.clone(), cx.window, app);
                });
            }
        }
        if self.focus != model.focus.0 || cx.take_keyboard() {
            self.focus = model.focus.0;
            let field = if model.focus.1 {
                &self.search
            } else {
                &self.draft
            };
            field.update(cx.app, |field, app| field.focus(cx.window, app));
        }
    }
}

fn button(cx: &View<'_>, id: &str, label: &str, event: Event, selected: bool) -> AnyElement {
    let button = Button::new(SharedString::from(id.to_owned()))
        .small()
        .label(label.to_owned())
        .on_click(cx.component_listener(id, move |_: &ClickEvent| Some(event.clone())));
    div()
        .relative()
        .child(if selected {
            button.primary()
        } else {
            button.ghost()
        })
        .child(cx.observe(Control::new(id, Role::Button, label).selected(selected)))
        .into_any_element()
}

fn field(cx: &View<'_>, input: &Entity<InputState>, id: &str, label: &str) -> AnyElement {
    let focused = input
        .read(cx.app)
        .focus_handle(cx.app)
        .is_focused(cx.window);
    let value = input.read(cx.app).value();
    let control = Input::new(input);
    let control = if id == "query" {
        control
            .prefix(Icon::new(IconName::Search).small())
            .cleanable(true)
    } else {
        control
    };
    div()
        .relative()
        .min_w_0()
        .flex_1()
        .child(control)
        .child(
            cx.observe(
                Control::new(id, Role::TextField, label)
                    .focused(focused)
                    .value(value.to_string()),
            ),
        )
        .into_any_element()
}

impl ViewRenderer for JournalView {
    type Model = Model;
    fn controls(&self) -> &'static [&'static str] {
        &[
            "journal", "open", "today", "entry", "save", "query", "refresh",
        ]
    }
    fn render(&self, model: &Model, cx: &mut View<'_>) -> AnyElement {
        let mut fields = self.0.borrow_mut();
        if fields
            .as_ref()
            .is_some_and(|f| f.document != model.document)
        {
            *fields = None;
        }
        let fields = fields.get_or_insert_with(|| Fields::new(cx, model.document));
        fields.sync(model, cx);
        let theme = cx.app.theme();
        div()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_5()
                    .py_3()
                    .gap_3()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(Icon::new(IconName::NotebookPen))
                            .child(div().font_semibold().text_size(px(17.)).child("Axiolog")),
                    )
                    .child(div().w(px(320.)).flex().child(field(
                        cx,
                        &fields.search,
                        "query",
                        "Search",
                    )))
                    .child(button(cx, "refresh", "Refresh", Event::Refresh, false)),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(navigation(model, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .px_6()
                            .pt_5()
                            .child(composer(model, fields, cx))
                            .child(stream(model, fields, cx)),
                    ),
            )
            .into_any_element()
    }
}

fn navigation(model: &Model, cx: &View<'_>) -> AnyElement {
    let theme = cx.app.theme();
    let filters = [
        ("journal", "Journal", Filter::Journal, IconName::BookOpen),
        ("open", "All open", Filter::Open, IconName::ListChecks),
        ("today", "Today", Filter::Today, IconName::CalendarCheck),
        (
            "upcoming",
            "Upcoming",
            Filter::Upcoming,
            IconName::CalendarDays,
        ),
        ("overdue", "Overdue", Filter::Overdue, IconName::Clock),
        ("done", "Completed", Filter::Done, IconName::CircleCheck),
    ];
    let mut rail = div()
        .w(px(178.))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .border_r_1()
        .border_color(theme.border)
        .bg(theme.muted);
    for (id, label, filter, icon) in filters {
        if filter == Filter::Open {
            rail = rail.child(
                div()
                    .mt_5()
                    .mb_1()
                    .px_3()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .font_semibold()
                    .child("TASKS"),
            );
        }
        let selected = model.filter == filter;
        rail = rail.child(
            div()
                .id(id)
                .relative()
                .rounded_md()
                .flex()
                .items_center()
                .px_3()
                .py_2()
                .gap_2()
                .cursor_pointer()
                .when(selected, |s| {
                    s.bg(gpui::rgb(0x0011_675f))
                        .text_color(gpui::rgb(0x00ff_ffff))
                })
                .when(!selected, |s| s.hover(|s| s.bg(theme.background)))
                .child(Icon::new(icon).size(px(16.)))
                .child(label)
                .child(cx.observe(Control::new(id, Role::Button, label).selected(selected)))
                .on_click(
                    cx.component_listener(id, move |_: &ClickEvent| Some(Event::Show(filter))),
                ),
        );
    }
    rail.into_any_element()
}

fn capture_hint(model: &Model) -> &'static str {
    if model.editing.is_some() {
        return "Enter to save";
    }
    match model.filter {
        Filter::Open => "Enter to add an open task",
        Filter::Today => "Enter to plan a task for today",
        Filter::Upcoming => "Enter to plan a task for tomorrow",
        Filter::Journal => "Enter to save",
        _ => "Enter to add to today's journal",
    }
}

fn edit_header(edit: &Edit, model: &Model, cx: &View<'_>) -> AnyElement {
    let heading = div()
        .flex()
        .gap_2()
        .items_center()
        .text_color(cx.app.theme().muted_foreground);
    match edit {
        Edit::Replace(row) => heading
            .child(format!("Editing {} · line {}", row.day, row.line + 1))
            .when(row.text == model.draft, |s| {
                s.child(button(cx, "add-child", "Add subtask", Event::Child, false))
            }),
        Edit::Child(row) => heading.child(format!("Under {}", row.title())),
    }
    .into_any_element()
}

fn composer(model: &Model, fields: &Fields, cx: &View<'_>) -> AnyElement {
    let theme = cx.app.theme();
    let heading = match model.filter {
        Filter::Journal => "Journal",
        Filter::Open => "Open tasks",
        Filter::Today => "Today",
        Filter::Upcoming => "Upcoming",
        Filter::Overdue => "Overdue",
        Filter::Done => "Completed",
        Filter::Day(_) => "Journal entry",
    };
    let task = strip_task(&model.draft).is_some();
    let title = if model.saving {
        "Saving…"
    } else if model.editing.is_some() {
        "Save"
    } else {
        "Add"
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
                .mb_2()
                .child(div().font_semibold().text_size(px(23.)).child(heading))
                .child(
                    div()
                        .text_color(theme.muted_foreground)
                        .child(Local::now().format("%A, %B %-d").to_string()),
                ),
        )
        .when_some(model.editing.as_ref(), |s, edit| {
            s.child(edit_header(edit, model, cx))
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(field(cx, &fields.draft, "entry", "Journal entry"))
                .child(button(cx, "save", title, Event::Save, true)),
        )
        .child(
            div()
                .flex()
                .gap_1()
                .items_center()
                .flex_wrap()
                .child(button(
                    cx,
                    "convert",
                    if task { "Task" } else { "Make task" },
                    Event::Convert,
                    task,
                ))
                .when(task, |s| {
                    s.child(button(cx, "plan-today", "Today", Event::Schedule(0), false))
                        .child(button(
                            cx,
                            "plan-tomorrow",
                            "Tomorrow",
                            Event::Schedule(1),
                            false,
                        ))
                })
                .when(!model.draft.is_empty() || model.editing.is_some(), |s| {
                    s.child(button(cx, "cancel", "Cancel", Event::Cancel, false))
                })
                .child(
                    div()
                        .ml_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(if task {
                            "Add due:: YYYY-MM-DD for a deadline"
                        } else {
                            capture_hint(model)
                        }),
                ),
        )
        .when_some(model.error.as_ref(), |s, e| {
            s.child(div().text_color(theme.danger).child(e.clone()))
        })
        .into_any_element()
}

fn stream(model: &Model, fields: &mut Fields, cx: &View<'_>) -> AnyElement {
    let theme = cx.app.theme();
    let state = &fields.list;
    let count = model.rows.len();
    let rows = std::rc::Rc::downgrade(&model.rows);
    if !fields.last_rows.ptr_eq(&rows) {
        let previous = state.item_count();
        if fields.top != model.top {
            state.reset(count);
            fields.top = model.top;
        } else if previous < count {
            state.splice(previous..previous, count - previous);
        } else {
            state.splice(0..previous, count);
        }
        fields.last_rows = rows;
    }
    if count == 0 {
        let message = if model.pending {
            "Loading journal…"
        } else if !model.query.is_empty() {
            "No matching entries."
        } else if model.filter == Filter::Journal {
            "Your journal is empty. Write your first note above."
        } else {
            "No tasks in this view."
        };
        return div()
            .py_6()
            .text_color(theme.muted_foreground)
            .child(message)
            .into_any_element();
    }
    let extend = cx.sink("stream");
    let more = model.more && !model.pending;
    state.set_scroll_handler(move |scroll, window, app| {
        if more && scroll.visible_range.end + 12 >= count {
            extend.send(Event::Next, window, app);
        }
    });
    let items = model.rows.clone();
    let grouped =
        matches!(model.filter, Filter::Journal | Filter::Day(_)) && model.query.is_empty();
    let observer = cx.observer();
    let sink = std::rc::Rc::new(cx.sink("stream"));
    list(state.clone(), move |index, _, app| {
        let row = &items[index];
        let theme = app.theme();
        div()
            .when(index == 0 || items[index - 1].day != row.day, |s| {
                s.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .py_3()
                        .text_color(theme.muted_foreground)
                        .child(
                            div()
                                .font_semibold()
                                .child(row.day.format("%a, %b %-d, %Y").to_string()),
                        )
                        .child(div().flex_1().h(px(1.)).bg(theme.border)),
                )
            })
            .child(entry(row, index, grouped, &observer, &sink, app))
            .into_any_element()
    })
    .flex_1()
    .min_h_0()
    .into_any_element()
}

fn entry(
    row: &Row,
    index: usize,
    grouped: bool,
    cx: &Observer,
    sink: &std::rc::Rc<EventSink<Event>>,
    app: &App,
) -> AnyElement {
    let theme = app.theme();
    let send = |event: Event| {
        let sink = sink.clone();
        move |_: &ClickEvent, window: &mut gpui::Window, app: &mut App| {
            sink.send_from(window, app, |_| Some(event.clone()));
        }
    };
    let task = row.done.is_some();
    let checked = row.done == Some(true);
    let depth = u8::try_from(row.depth.min(8)).unwrap_or(8);
    let id = format!("row-{index}");
    let line = marker(index, row, depth, grouped, cx, send, app);
    let edit = Event::StartEdit(row.clone());
    let text = div()
        .id(SharedString::from(id.clone()))
        .relative()
        .flex_1()
        .min_w_0()
        .py_1()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .hover(|s| s.bg(theme.muted))
        .when(!grouped && !row.context.is_empty(), |s| {
            s.child(
                div()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(row.context.clone()),
            )
        })
        .child(
            div()
                .text_size(px(15.))
                .when(checked, |s| {
                    s.line_through().text_color(theme.muted_foreground)
                })
                .child(display_title(row)),
        )
        .when(task, |s| s.children(dates(row, app)))
        .child(cx.observe(Control::new(&id, Role::Row, row.title()).value(row.context.clone())))
        .on_click(send(edit));
    line.child(text)
        .when(!grouped, |s| {
            let day = format!("day-{index}");
            s.child(
                div()
                    .relative()
                    .child(
                        Button::new(SharedString::from(day.clone()))
                            .small()
                            .ghost()
                            .label("Journal")
                            .on_click(send(Event::Show(Filter::Day(row.day)))),
                    )
                    .child(cx.observe(Control::new(day, Role::Button, "Show journal day"))),
            )
        })
        .into_any_element()
}

fn marker<F: Fn(&ClickEvent, &mut gpui::Window, &mut App) + 'static>(
    index: usize,
    row: &Row,
    depth: u8,
    grouped: bool,
    cx: &Observer,
    send: impl Fn(Event) -> F,
    app: &App,
) -> gpui::Div {
    let task = row.done.is_some();
    let checked = row.done == Some(true);
    let theme = app.theme();
    let line = div()
        .flex()
        .items_start()
        .gap_2()
        .when(grouped, |s| s.pl(px(f32::from(depth) * 18.)))
        .py_1();
    if task {
        let check = format!("check-{index}");
        let toggle = Event::Check(row.clone());
        let icon = if checked {
            IconName::SquareCheck
        } else {
            IconName::Square
        };
        line.child(
            div()
                .relative()
                .child(
                    Button::new(SharedString::from(check.clone()))
                        .small()
                        .ghost()
                        .icon(icon)
                        .on_click(send(toggle)),
                )
                .child(
                    cx.observe(Control::new(check, Role::Button, "Toggle task").selected(checked)),
                ),
        )
    } else {
        line.child(
            div()
                .w(px(26.))
                .flex()
                .justify_center()
                .pt_2()
                .text_color(theme.muted_foreground)
                .child("•"),
        )
    }
}

fn display_title(row: &Row) -> String {
    let mut title = row.title().to_owned();
    if row.done.is_some() {
        for (key, date) in [("scheduled", row.scheduled), ("due", row.due)] {
            if let Some(day) = date {
                title = title.replacen(&format!(" {key}:: {day}"), "", 1);
            }
        }
    }
    title
}

fn dates(row: &Row, app: &App) -> Option<gpui::Div> {
    if row.scheduled.is_none() && row.due.is_none() {
        return None;
    }
    let theme = app.theme();
    let mut badges = div().flex().flex_wrap().gap_2().mt_1();
    for (kind, date) in [("Planned", row.scheduled), ("Due", row.due)] {
        if let Some(day) = date {
            let late = kind == "Due" && day < Local::now().date_naive() && row.done == Some(false);
            badges = badges.child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .rounded_sm()
                    .px_1()
                    .text_xs()
                    .text_color(if late {
                        theme.danger
                    } else {
                        theme.muted_foreground
                    })
                    .child(Icon::new(IconName::CalendarDays).size(px(12.)))
                    .child(format!("{kind} {}", day.format("%b %-d, %Y"))),
            );
        }
    }
    Some(badges)
}
