//! Native workbench document. Only the input controls retain toolkit state.

mod about;
mod attachments;
mod checklists;
mod graph;
mod knowledge;
mod markdown;
mod reports;
mod shortcuts;
use crate::app::shortcuts::{Command, Shortcut, Target};
use attachments::Links;
use axiolog::{Filter, Part, Row, Section};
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
        input::{Editor, EditorState, Input, InputEvent, InputState},
    },
    div, list,
    prelude::FluentBuilder as _,
};
use retrowork_workbench::{
    px,
    semantics::{Control, Role},
    views::{Observer, ViewContext, ViewRenderer},
};
use std::cell::RefCell;

use crate::app::{Edit, Event, Model, Panel, filter_title as view_title, strip_task};
type View<'a> = ViewContext<'a, Event>;

pub struct JournalView {
    root: std::path::PathBuf,
    tabs: RefCell<std::collections::BTreeMap<u64, Fields>>,
    active: std::cell::Cell<u64>,
}

impl JournalView {
    pub fn new(root: &std::path::Path) -> Self {
        Self {
            root: root.to_owned(),
            tabs: RefCell::default(),
            active: std::cell::Cell::default(),
        }
    }
}

struct Fields {
    links: Links,
    draft: Entity<EditorState>,
    multiline: bool,
    search: Entity<InputState>,
    tags: Entity<InputState>,
    pin: Entity<InputState>,
    _subscriptions: [Subscription; 4],
    focus: u64,

    list: ListState,
    top: u64,
    last_rows: std::rc::Weak<Vec<Row>>,
}

impl Fields {
    fn new(root: &std::path::Path, cx: &mut View<'_>) -> Self {
        let draft = cx.app.new(|app| {
            EditorState::new(cx.window, app)
                .language("markdown")
                .line_number(false)
                .folding(false)
                .searchable(false)
                .auto_close(false)
                .smart_indent(true)
                .soft_wrap(true)
                .placeholder("Write a thought…")
        });
        let search = cx
            .app
            .new(|app| InputState::new(cx.window, app).placeholder("Search   Ctrl+K"));
        let pin = cx
            .app
            .new(|app| InputState::new(cx.window, app).placeholder("Shortcut name"));
        let update = cx.sink("pin-name");
        let name = cx.window.subscribe(
            &pin,
            cx.app,
            move |input, event: &InputEvent, window, app| {
                let cmd = match event {
                    InputEvent::Change => Command::Rename(input.read(app).value().to_string()),
                    InputEvent::PressEnter { .. } => Command::Save,
                    _ => return,
                };
                update.send(Event::Shortcut(cmd), window, app);
            },
        );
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
                InputEvent::PressEnter { secondary, .. } => {
                    update.send(
                        if *secondary {
                            Event::Save
                        } else {
                            Event::Enter(input.read(app).value().to_string())
                        },
                        window,
                        app,
                    );
                }
                _ => {}
            },
        );
        let tags = cx
            .app
            .new(|app| InputState::new(cx.window, app).placeholder("Find a tag…"));
        let update = cx.sink("tag-search");
        let lookup = cx.window.subscribe(
            &tags,
            cx.app,
            move |input, event: &InputEvent, window, app| {
                if matches!(event, InputEvent::Change) {
                    update.send(
                        Event::TagSearch(input.read(app).value().to_string()),
                        window,
                        app,
                    );
                }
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
            links: Links::new(root, cx),
            draft,
            multiline: true,
            search,
            tags,
            pin,
            _subscriptions: [edit, find, lookup, name],
            focus: 0,
            list: ListState::new(0, ListAlignment::Top, px(120.)),
            top: 0,
            last_rows: std::rc::Weak::new(),
        }
    }
    fn sync(&mut self, model: &Model, cx: &mut View<'_>, activated: bool) {
        if self.multiline != model.section_mode() {
            self.multiline = model.section_mode();
            self.draft.update(cx.app, |field, app| {
                field.set_submit_on_enter(!self.multiline, app);
            });
        }
        if self.focus != model.focus.0 && self.draft.read(cx.app).value().as_ref() != model.draft {
            self.draft.update(cx.app, |field, app| {
                field.set_value(model.draft.clone(), cx.window, app);
                let end = model.draft.len();
                field.set_selected_range(model.selection.clone().unwrap_or(end..end), app);
            });
        }
        if self.focus != model.focus.0 && self.search.read(cx.app).value().as_ref() != model.query {
            self.search.update(cx.app, |field, app| {
                field.set_value(model.query.clone(), cx.window, app);
            });
        }
        if model.active && (cx.take_keyboard() || activated || self.focus != model.focus.0) {
            self.focus = model.focus.0;
            if let Some(pin) = &model.naming {
                self.pin.update(cx.app, |input, app| {
                    input.set_value(pin.name.clone(), cx.window, app);
                    input.focus(cx.window, app);
                    input.set_selected_range(0..pin.name.len(), app);
                });
            } else if model.focus.1 || (model.section.is_some() && model.editing.is_none()) {
                self.search
                    .update(cx.app, |field, app| field.focus(cx.window, app));
            } else {
                self.draft
                    .update(cx.app, |field, app| field.focus(cx.window, app));
            }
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

fn draft_field(cx: &View<'_>, input: &Entity<EditorState>) -> AnyElement {
    let field = input.read(cx.app);
    let value = field.value();
    let lines = value
        .split('\n')
        .take(10)
        .map(|line| line.chars().count() / 80 + 1)
        .sum::<usize>();
    let rows = u8::try_from(lines.min(10)).unwrap_or(10);
    let focused = field.focus_handle(cx.app).is_focused(cx.window);
    div()
        .relative()
        .min_w_0()
        .flex_1()
        .child(
            Editor::new(input)
                .text_size(px(14.))
                .h(px(18. + f32::from(rows) * 21.)),
        )
        .child(
            cx.observe(
                Control::new("entry", Role::TextField, "Journal entry")
                    .focused(focused)
                    .value(value.to_string()),
            ),
        )
        .into_any_element()
}

fn field(cx: &View<'_>, input: &Entity<InputState>, id: &str, label: &str) -> AnyElement {
    let focused = input
        .read(cx.app)
        .focus_handle(cx.app)
        .is_focused(cx.window);
    let value = input.read(cx.app).value();
    let control = Input::new(input);
    let control = if matches!(id, "query" | "tag-search") {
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
        &["journal", "knowledge", "open", "today", "query", "refresh"]
    }
    fn render(&self, model: &Model, cx: &mut View<'_>) -> AnyElement {
        let mut tabs = self.tabs.borrow_mut();
        tabs.retain(|id, _| model.live.contains(id));
        let fields = tabs
            .entry(model.document)
            .or_insert_with(|| Fields::new(&self.root, cx));
        let activated = model.active && self.active.replace(model.document) != model.document;
        fields.sync(model, cx, activated);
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
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(button(
                                cx,
                                "duplicate",
                                "Duplicate tab",
                                Event::Duplicate,
                                false,
                            ))
                            .children(shortcuts::pin_view(model, cx))
                            .child(button(cx, "refresh", "Refresh", Event::Refresh, false))
                            .child(panel_button(cx, model, Panel::About, "about", "About")),
                    ),
            )
            .when(model.panel == Panel::About, |s| s.child(about::panel(cx)))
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
                            .px_5()
                            .pt_3()
                            .when(model.naming.is_some(), |s| {
                                s.child(shortcuts::name_field(&fields.pin, cx))
                            })
                            .when_some(model.preview.as_ref(), |s, (path, zoom)| {
                                s.child(attachments::viewer(path, *zoom, cx))
                            })
                            .when(model.preview.is_none(), |s| {
                                s.child(header(model, fields, cx)).child(
                                    if model.filter == Filter::Graph {
                                        graph::view(model, &fields.links, cx)
                                    } else {
                                        stream(model, fields, cx)
                                    },
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}

fn header(model: &Model, fields: &Fields, cx: &View<'_>) -> AnyElement {
    if model.draft.is_empty() && model.editing.is_none() {
        if model.section.is_some() {
            return div()
                .when_some(model.error.as_ref(), |s, e| {
                    s.child(div().text_color(cx.app.theme().danger).child(e.clone()))
                })
                .into_any_element();
        }
        if let Filter::Report(kind, period) = model.filter {
            return reports::header(model, kind, period, cx);
        }
        if model.filter == Filter::Checklists {
            return checklists::header(model, cx);
        }
        if model.filter.knowledge() {
            return knowledge::header(model, &fields.tags, &fields.links, cx);
        }
    }
    composer(model, fields, cx)
}

fn navigation(model: &Model, cx: &View<'_>) -> AnyElement {
    let theme = cx.app.theme();
    let filters = [
        ("journal", "Journal", Filter::Journal, IconName::BookOpen),
        (
            "knowledge",
            "Knowledge base",
            Filter::Knowledge,
            IconName::Library,
        ),
        (
            "checklists",
            "Checklists",
            Filter::Checklists,
            IconName::SquareCheck,
        ),
        ("open", "All open", Filter::Open, IconName::ListChecks),
        ("active", "In progress", Filter::Active, IconName::Play),
        ("today", "Today", Filter::Today, IconName::CalendarCheck),
        (
            "upcoming",
            "Upcoming",
            Filter::Upcoming,
            IconName::CalendarDays,
        ),
        ("overdue", "Overdue", Filter::Overdue, IconName::Clock),
        ("done", "Completed", Filter::Done, IconName::CircleCheck),
        (
            "reports",
            "Task reports",
            Filter::Report(axiolog::Report::Worked, axiolog::Period::Month(-1)),
            IconName::ChartColumn,
        ),
    ];
    let mut rail = div()
        .id("navigation")
        .overflow_y_scroll()
        .w(px(204.))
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
        let selected = model.filter == filter
            || (filter == Filter::Knowledge && model.filter.knowledge())
            || matches!(
                (model.filter, filter),
                (Filter::Report(..), Filter::Report(..))
            );
        rail = rail.child(
            div()
                .id(id)
                .relative()
                .flex_none()
                .rounded_md()
                .flex()
                .items_center()
                .px_3()
                .py(px(7.))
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
    rail.child(shortcuts::list(model, cx)).into_any_element()
}

fn capture_hint(model: &Model) -> &'static str {
    if model.section_mode() {
        return "Tab / Shift+Tab to indent · Ctrl+Enter to save";
    }
    if model.editing.is_some() {
        return "Enter to save";
    }
    match model.filter {
        Filter::Active => "Enter to start a task",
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
            .when(
                row.text == model.draft && !row.section.as_ref().is_some_and(|s| s.checklist),
                |s| s.child(button(cx, "add-child", "Add subtask", Event::Child, false)),
            ),
        Edit::Child(row) => heading.child(format!("Under {}", row.title())),
    }
    .into_any_element()
}

fn panel_button(cx: &View<'_>, model: &Model, panel: Panel, id: &str, label: &str) -> AnyElement {
    button(cx, id, label, Event::Panel(panel), model.panel == panel)
}

fn panel_content(cx: &View<'_>, model: &Model, fields: &Fields) -> Option<AnyElement> {
    match model.panel {
        Panel::Closed | Panel::About => None,
        Panel::Tags => Some(knowledge::topics(
            model,
            &fields.tags,
            &fields.links,
            cx,
            true,
        )),
        Panel::Insert => {
            let mut menu = div().flex().flex_wrap().gap_1().child(button(
                cx,
                "link",
                "Link",
                Event::Insert("[Link](https://)", "https://"),
                false,
            ));
            if model.section_mode() {
                if !Section::checklist_draft(&model.draft) {
                    menu = menu.child(button(
                        cx,
                        "mark-checklist",
                        "Checklist",
                        Event::Insert("#checklist", ""),
                        false,
                    ));
                }
                for (id, label, text, placeholder) in [
                    ("subheading", "Subheading", "### Title", "Title"),
                    ("code", "Code", "```rust\n// code\n```", "// code"),
                    (
                        "diagram",
                        "Diagram",
                        "```mermaid\nflowchart LR\n    A --> B\n```",
                        "flowchart LR\n    A --> B",
                    ),
                    ("fact", "Fact", "Fact: ", ""),
                    ("decision", "Decision", "Decision: ", ""),
                    ("concept", "Concept", "[[Concept]]", "Concept"),
                    ("reference", "Fact link", "[[^fact-id]]", "fact-id"),
                ] {
                    menu = menu.child(button(
                        cx,
                        id,
                        label,
                        Event::Insert(text, placeholder),
                        false,
                    ));
                }
            }
            Some(menu.into_any_element())
        }
    }
}

fn save_label(model: &Model, checklist: bool) -> &'static str {
    if model.saving {
        "Saving…"
    } else if checklist {
        "Save checklist"
    } else if model.editing.is_some() {
        "Save"
    } else if model.section_mode() {
        "Save section"
    } else {
        "Add"
    }
}

fn convert_label(draft: &str, checklist: bool, task: bool) -> &'static str {
    if checklist {
        "Add item"
    } else if task {
        "Task"
    } else if draft.contains('\n') || draft.starts_with('#') {
        "Add task"
    } else {
        "Make task"
    }
}

fn composer(model: &Model, fields: &Fields, cx: &View<'_>) -> AnyElement {
    let theme = cx.app.theme();
    let checklist = model.section_mode() && Section::checklist_draft(&model.draft);
    let task = strip_task(&model.draft).is_some() && !model.draft.contains('\n');
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pb_2()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .mb_1()
                .child(
                    div()
                        .font_semibold()
                        .text_size(px(23.))
                        .child(view_title(model.filter)),
                )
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
                .child(draft_field(cx, &fields.draft))
                .child(button(
                    cx,
                    "save",
                    save_label(model, checklist),
                    Event::Save,
                    true,
                )),
        )
        .child(
            div()
                .flex()
                .gap_1()
                .items_center()
                .flex_wrap()
                .when(
                    model.section_mode() && !task && !model.draft.starts_with('#'),
                    |s| s.child(button(cx, "heading", "Heading", Event::Heading, false)),
                )
                .child(button(
                    cx,
                    "convert",
                    convert_label(&model.draft, checklist, task),
                    Event::Convert,
                    task,
                ))
                .when(checklist, |s| {
                    s.children(checklists::convert(&model.draft, cx))
                })
                .child(panel_button(cx, model, Panel::Tags, "tags", "Tags"))
                .child(panel_button(cx, model, Panel::Insert, "insert", "Insert"))
                .child(attachments::picker(cx))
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
                        .child(if task && !model.section_mode() {
                            "Enter to save · due:: YYYY-MM-DD"
                        } else if task {
                            "Ctrl+Enter to save · due:: YYYY-MM-DD"
                        } else {
                            capture_hint(model)
                        }),
                ),
        )
        .children(panel_content(cx, model, fields))
        .when_some(model.error.as_ref(), |s, e| {
            s.child(div().text_color(theme.danger).child(e.clone()))
        })
        .into_any_element()
}

fn empty_message(model: &Model) -> &'static str {
    if model.pending {
        "Loading journal…"
    } else if model.filter == Filter::Mentions {
        "No additional mentions found. Select a tag to look for matching text."
    } else if matches!(
        model.filter,
        Filter::Facts | Filter::FactsOnly | Filter::Decisions
    ) {
        "No facts or decisions in these records."
    } else if model.filter == Filter::Knowledge && model.query.is_empty() {
        "Write a journal entry to start your knowledge base."
    } else if !model.query.is_empty() {
        "No matching entries."
    } else if model.filter == Filter::Checklists {
        "Create a checklist or add #checklist on its own line in a journal section."
    } else if model.filter == Filter::Journal {
        "Your journal is empty. Write your first note above."
    } else {
        "No tasks in this view."
    }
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
        let message = empty_message(model);
        return div()
            .py_6()
            .text_color(theme.muted_foreground)
            .child(message)
            .into_any_element();
    }
    let extend = cx.sink("stream");
    let more = model.next_offset.is_some() && !model.pending;
    state.set_scroll_handler(move |scroll, window, app| {
        if more && scroll.visible_range.end + 12 >= count {
            extend.send(Event::Next, window, app);
        }
    });
    let filter = model.filter;
    let single = model.section.is_some();
    let items = model.rows.clone();
    let grouped =
        matches!(model.filter, Filter::Journal | Filter::Day(_)) && model.query.is_empty();
    let observer = cx.observer();
    let sink = fields.links.clone();
    list(state.clone(), move |index, _, app| {
        let row = &items[index];
        let theme = app.theme();
        if matches!(filter, Filter::Report(..)) {
            return reports::item(row, index, filter, &observer, &sink, app);
        }
        div()
            .when(index == 0 || items[index - 1].day != row.day, |s| {
                s.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .py_1()
                        .text_color(theme.muted_foreground)
                        .child(
                            div()
                                .font_semibold()
                                .child(row.day.format("%a, %b %-d, %Y").to_string()),
                        )
                        .child(div().flex_1().h(px(1.)).bg(theme.border)),
                )
            })
            .when(filter == Filter::Mentions, |s| {
                s.child(div().flex().child(section_action(
                    format!("classify-{index}"),
                    "Review tags",
                    Event::Classify(row.clone()),
                    &observer,
                    &sink,
                )))
            })
            .child(
                if matches!(
                    filter,
                    Filter::Facts | Filter::FactsOnly | Filter::Decisions
                ) {
                    knowledge::fact(row, index, &observer, &sink, app)
                } else if let Some(section) = &row.section {
                    if filter == Filter::Checklists {
                        section_header(row, section, index, single, &observer, &sink, app)
                            .into_any_element()
                    } else {
                        section_view(row, section, index, single, &observer, &sink, app)
                    }
                } else {
                    entry(row, &index.to_string(), grouped, &observer, &sink, app)
                },
            )
            .into_any_element()
    })
    .flex_1()
    .min_h_0()
    .into_any_element()
}

fn section_action(
    id: String,
    label: &str,
    event: Event,
    observer: &Observer,
    sink: &Links,
) -> AnyElement {
    let target = sink.events.clone();
    let icon = match &event {
        Event::Continue(_) => IconName::CornerDownRight,
        Event::Checklist(..) => IconName::RotateCcw,
        Event::Classify(_) => IconName::Tags,
        Event::Shortcut(_) => IconName::Pin,
        Event::OpenSection(_) => IconName::SquareArrowOutUpRight,
        Event::Progress(row) if row.started().is_some() => IconName::Pause,
        Event::Progress(_) => IconName::Play,
        _ => IconName::BookOpen,
    };
    div()
        .relative()
        .flex()
        .flex_none()
        .child(
            Button::new(SharedString::from(id.clone()))
                .small()
                .ghost()
                .icon(icon)
                .label(label.to_owned())
                .on_click(move |_, window, app| {
                    target.send_from(window, app, |_| Some(event.clone()));
                }),
        )
        .child(observer.observe(Control::new(id, Role::Button, label)))
        .into_any_element()
}

fn task_key(index: usize, number: usize) -> String {
    if number == 0 {
        index.to_string()
    } else {
        format!("{index}-{number}")
    }
}

fn section_header(
    row: &Row,
    section: &Section,
    index: usize,
    single: bool,
    observer: &Observer,
    sink: &Links,
    app: &App,
) -> gpui::Div {
    let id = format!("row-{index}");
    let edit = std::rc::Rc::new(Event::StartEdit(row.clone()));

    let resume = Event::Continue(row.clone());
    let target = sink.events.clone();
    let heading = div()
        .id(SharedString::from(id.clone()))
        .relative()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap_3()
        .cursor_pointer()
        .py_1()
        .child(
            div()
                .text_color(app.theme().muted_foreground)
                .text_size(px(13.))
                .child(section.time.clone()),
        )
        .child(
            div()
                .text_size(px(17.))
                .font_semibold()
                .child(sink.rich(format!("title-{index}"), &section.heading)),
        )
        .child(observer.observe(Control::new(id, Role::Row, row.title()).value(row.text.clone())))
        .on_click(move |_, window, app| {
            target.send_from(window, app, |_| Some((*edit).clone()));
        });
    let id = format!("continue-{index}");
    if section.heading.is_empty()
        && let [Part::Task(task)] = section.parts.as_slice()
    {
        return div()
            .flex()
            .items_center()
            .gap_2()
            .child(heading.flex_none())
            .child(div().flex_1().min_w_0().child(entry(
                task,
                &index.to_string(),
                true,
                observer,
                sink,
                app,
            )))
            .child(section_action(id, "Continue", resume, observer, sink));
    }

    div()
        .flex()
        .flex_col()
        .py_2()
        .border_b_1()
        .border_color(app.theme().border)
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(heading)
                .child(section_action(
                    format!("open-section-{index}"),
                    if single { "Show day" } else { "Open tab" },
                    if single {
                        Event::Show(Filter::Day(row.day))
                    } else {
                        Event::OpenSection(row.clone())
                    },
                    observer,
                    sink,
                ))
                .child(section_action(
                    format!("pin-{index}"),
                    "Pin",
                    Event::Shortcut(Command::Name(Shortcut {
                        name: row.title().chars().take(70).collect(),
                        target: Target::Section(row.day, section.anchor.clone()),
                    })),
                    observer,
                    sink,
                ))
                .child(if let Some(progress) = section.checklist_progress() {
                    checklists::progress(row, index, progress, observer, sink, app)
                } else {
                    section_action(id, "Continue", resume, observer, sink)
                }),
        )
}

fn section_view(
    row: &Row,
    section: &Section,
    index: usize,
    single: bool,
    observer: &Observer,
    sink: &Links,
    app: &App,
) -> AnyElement {
    let theme = app.theme();
    let edit = std::rc::Rc::new(row.clone());
    let mut content = section_header(row, section, index, single, observer, sink, app);
    if section.heading.is_empty() && matches!(section.parts.as_slice(), [Part::Task(_)]) {
        return content.into_any_element();
    }
    if !row.tags.is_empty() {
        content = content.child(knowledge::badges(
            &row.tags,
            &format!("section-{index}"),
            false,
            observer,
            sink,
            app,
        ));
    }
    let mut task_number = 0;
    for (i, part) in section.parts.iter().enumerate() {
        let target = sink.events.clone();
        let start_edit = edit.clone();
        let key = format!("md-{index}-{i}");
        let body = div()
            .id(SharedString::from(format!("part-{index}-{i}")))
            .py(px(2.))
            .rounded_sm()
            .text_size(px(15.))
            .cursor_pointer()
            .hover(|s| s.bg(theme.muted))
            .on_click(move |_, window, app| {
                target.send_from(window, app, |_| {
                    Some(Event::StartEdit((*start_edit).clone()))
                });
            });
        let body = match part {
            Part::Continuation { label, day, anchor } => {
                content = content.child(div().flex().child(section_action(
                    format!("source-{index}-{i}"),
                    label,
                    Event::Follow(*day, anchor.clone()),
                    observer,
                    sink,
                )));
                continue;
            }
            Part::Heading(level, text) => body
                .mt_1()
                .ml(px(match level {
                    3 => 0.,
                    4 => 10.,
                    _ => 20.,
                }))
                .border_l_2()
                .border_color(theme.link)
                .pl_2()
                .text_size(px(match level {
                    3 => 17.,
                    4 => 15.,
                    _ => 14.,
                }))
                .font_bold()
                .child(sink.rich(key, text)),
            Part::Prose(text)
                if text.split_whitespace().all(|word| {
                    word.strip_prefix('#')
                        .is_some_and(|tag| row.tags.contains(&tag.to_lowercase()))
                }) =>
            {
                continue;
            }
            Part::Prose(text) => body.child(sink.prose(key, text)),
            Part::Bullet(depth, text) => body
                .pl(px(
                    16. * f32::from(u8::try_from((*depth).min(8)).unwrap_or(8))
                ))
                .child(sink.rich(key, &format!("•  {text}"))),
            Part::Code(block) => body.child(markdown::code(&key, block, observer, app)),
            Part::Item(item) => {
                content = content.child(checklists::item(item, index, &edit, observer, sink, app));
                continue;
            }
            Part::Task(task) => {
                let key = task_key(index, task_number);
                content = content.child(entry(task, &key, true, observer, sink, app));
                task_number += 1;
                continue;
            }
        };
        content = content.child(body);
    }
    content.into_any_element()
}

fn entry(
    row: &Row,
    index: &str,
    grouped: bool,
    cx: &Observer,
    sink: &Links,
    app: &App,
) -> AnyElement {
    let theme = app.theme();
    let send = |event: Event| {
        let sink = sink.events.clone();
        move |_: &ClickEvent, window: &mut gpui::Window, app: &mut App| {
            sink.send_from(window, app, |_| Some(event.clone()));
        }
    };
    let task = row.done.is_some();
    let checked = row.done == Some(true);
    let depth = u8::try_from(row.depth.min(8)).unwrap_or(8);
    let id = if grouped && task && row.section.is_none() {
        format!("task-{index}")
    } else {
        format!("row-{index}")
    };
    let line = marker(index, row, depth, grouped, cx, send, app);
    let edit = Event::StartEdit(row.clone());
    let text = div()
        .id(SharedString::from(id.clone()))
        .relative()
        .flex_1()
        .min_w_0()
        .py(px(1.))
        .px_1()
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
                .child(sink.rich(format!("title-task-{index}"), &display_title(row))),
        )
        .child(cx.observe(Control::new(&id, Role::Row, row.title()).value(row.context.clone())))
        .on_click(send(edit));
    let labels = if grouped {
        axiolog::tags(row.title())
    } else {
        row.tags.clone()
    };
    line.child(text)
        .when(!labels.is_empty(), |s| {
            s.child(knowledge::badges(&labels, index, task, cx, sink, app))
        })
        .when(task, |s| s.children(dates(row, app)))
        .when(task && !checked, |s| {
            s.child(section_action(
                format!("progress-{index}"),
                if row.started().is_some() {
                    "Pause"
                } else {
                    "Start"
                },
                Event::Progress(row.clone()),
                cx,
                sink,
            ))
        })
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
    index: &str,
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
        .when(grouped, |s| s.pl(px(f32::from(depth) * 18.)));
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
    let mut title = row.task_title();
    while let Some((before, word)) = title.rsplit_once(' ') {
        if !word
            .strip_prefix('#')
            .is_some_and(|tag| row.tags.contains(&tag.to_lowercase()))
        {
            break;
        }
        title.truncate(before.len());
    }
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
    let started = row.started();
    if row.scheduled.is_none() && row.due.is_none() && started.is_none() {
        return None;
    }
    let theme = app.theme();
    let mut badges = div().flex().flex_wrap().gap_2().mt_1();
    for (kind, date) in [
        ("Started", started),
        ("Planned", row.scheduled),
        ("Due", row.due),
    ] {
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
