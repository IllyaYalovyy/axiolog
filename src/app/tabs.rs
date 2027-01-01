//! Native documents share one writer. A resource identifies a destination,
//! while a serial identifies one lifetime of its provider and worker requests.
use super::{
    Action, Book, CommandContext, CommandError, DocumentFactory, DocumentKind, Event, Filter,
    JOURNAL, Model, OpenRequest, OpenedDocument, Request, Results, SessionState, Shell,
    shortcuts::{Shortcut, Target},
};
use retrowork_platform::{DocumentId, NativeValue, ViewEvent};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    rc::{Rc, Weak},
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
enum Destination {
    Main(Filter),
    Named(Shortcut),
    Copy(u64, Shortcut),
}

impl Destination {
    fn resource(&self) -> Result<String, CommandError> {
        if *self == Self::Main(Filter::Journal) {
            return Ok("stream".into());
        }
        serde_json::to_string(self).map_err(|e| CommandError::failed(e.to_string()))
    }

    fn parse(resource: &str) -> Result<Self, CommandError> {
        if resource == "stream" {
            return Ok(Self::Main(Filter::Journal));
        }
        serde_json::from_str(resource).map_err(|e| CommandError::failed(e.to_string()))
    }

    fn start(&self) -> Shortcut {
        match self {
            Self::Main(filter) => Shortcut {
                name: match filter {
                    Filter::Day(day) => day.to_string(),
                    _ => filter_title(*filter).into(),
                },
                target: Target::View(*filter, String::new()),
            },
            Self::Named(pin) | Self::Copy(_, pin) => pin.clone(),
        }
    }
}

pub(super) struct Factory(pub(super) Rc<Book>);

pub(super) struct Tab {
    pub(super) book: Rc<Book>,
    pub(super) state: RefCell<Model>,
    pub(super) id: DocumentId,
    resource: String,
    destination: Destination,
}

impl DocumentFactory for Factory {
    fn open(
        &self,
        request: &OpenRequest<'_>,
        _: &mut CommandContext<'_>,
    ) -> Result<OpenedDocument, CommandError> {
        let destination = Destination::parse(request.resource)?;
        let spec = destination.start();
        let document = self.0.serial.get() + 1;
        self.0.serial.set(document);
        let tab = Rc::new(Tab {
            book: self.0.clone(),
            state: RefCell::new(Model {
                document,
                ..Model::default()
            }),
            id: request.document,
            resource: request.resource.to_owned(),
            destination,
        });
        self.0
            .tabs
            .borrow_mut()
            .insert(document, Rc::downgrade(&tab));
        tab.load(&spec.target);
        Ok(OpenedDocument {
            title: spec.name,
            provider: tab,
        })
    }
}

impl Drop for Tab {
    fn drop(&mut self) {
        self.book
            .tabs
            .borrow_mut()
            .remove(&self.state.get_mut().document);
    }
}

impl Model {
    fn target(&self) -> Target {
        if let (Filter::Day(day), Some(anchor)) = (self.filter, &self.section) {
            Target::Section(day, anchor.clone())
        } else {
            Target::View(self.filter, self.query.clone())
        }
    }
}

impl Tab {
    fn load(&self, target: &Target) {
        let mut m = self.state.borrow_mut();
        match target {
            Target::Section(day, anchor) => {
                m.browse(Filter::Day(*day));
                m.section = Some(anchor.clone());
                m.query.clear();
                m.focus.1 = true;
            }
            Target::View(filter, query) => {
                m.section = None;
                m.graph = super::graph::Explorer::default();
                m.browse(*filter);
                m.query.clone_from(query);
            }
        }
        self.submit(&mut m, Action::Read);
    }

    pub(super) fn route(&self, event: &Event, shell: &mut Shell) -> Result<(), CommandError> {
        match event {
            Event::Show(filter) => self.book.open(shell, &Destination::Main(*filter)),
            Event::NewTab => self.book.new_journal(shell, None),
            Event::Duplicate => {
                let m = self.state.borrow();
                let name = shell
                    .document(self.id)
                    .map_or("Journal", |d| d.title.as_str())
                    .to_owned();
                let position = (m.filter == Filter::Graph).then_some(Event::Graph(
                    super::graph::Navigate::Position(m.graph.focus, m.graph.offset),
                ));
                self.book.copy(shell, &name, m.target(), position)
            }
            Event::OpenSection(row) => {
                let Some(section) = &row.section else {
                    return Ok(());
                };
                self.book
                    .section(shell, row.day, &section.anchor, row.title())
            }
            Event::Follow(day, anchor) => {
                self.book
                    .section(shell, *day, anchor, &anchor.replace('-', " "))
            }
            Event::OpenTopic(tag, task) => {
                let filter = if *task {
                    Filter::RelatedTasks
                } else {
                    Filter::Knowledge
                };
                let name = if *task {
                    format!("Tasks · {tag}")
                } else {
                    tag.clone()
                };
                self.book.open(
                    shell,
                    &Destination::Named(Shortcut {
                        name,
                        target: Target::View(filter, tag.clone()),
                    }),
                )
            }
            Event::OpenShortcut(pin) => {
                if let Target::Section(day, anchor) = &pin.target {
                    self.book.section(shell, *day, anchor, &pin.name)
                } else {
                    self.book.open(shell, &Destination::Named(pin.clone()))
                }
            }
            Event::Continue(_) | Event::Cite(_)
                if self.state.borrow().filter != Filter::Journal
                    || !self.state.borrow().draft.is_empty() =>
            {
                self.book.new_journal(shell, Some(event.clone()))
            }
            _ => {
                self.apply(event);
                Ok(())
            }
        }
    }
}

impl Book {
    fn open(&self, shell: &mut Shell, dest: &Destination) -> Result<(), CommandError> {
        // Selecting a saved query again should rerun the saved scope, even
        // when the user has narrowed it temporarily in the open tab.
        if let Destination::Named(pin) = dest
            && let Some(tab) = self.live().iter().find(|t| t.destination == *dest)
            && tab.state.borrow().target() != pin.target
        {
            tab.load(&pin.target);
        }
        shell.open_document(DocumentKind::literal(JOURNAL), dest.resource()?);
        Ok(())
    }

    fn live(&self) -> Vec<Rc<Tab>> {
        self.tabs
            .borrow()
            .values()
            .filter_map(Weak::upgrade)
            .collect()
    }

    fn section(
        &self,
        shell: &mut Shell,
        day: chrono::NaiveDate,
        anchor: &str,
        title: &str,
    ) -> Result<(), CommandError> {
        let target = Target::Section(day, anchor.to_owned());
        if let Some(tab) = self.live().iter().find(|t| {
            t.state.borrow().target() == target && !matches!(t.destination, Destination::Copy(..))
        }) {
            if !tab.state.borrow().query.is_empty() {
                tab.load(&target);
            }
            shell.activate_open_document(tab.id);
            return Ok(());
        }
        let name = title.chars().take(42).collect::<String>();
        let name = if name.trim().is_empty() {
            day.to_string()
        } else {
            name
        };
        self.open(shell, &Destination::Named(Shortcut { name, target }))
    }

    fn copy(
        &self,
        shell: &mut Shell,
        label: &str,
        target: Target,
        initial: Option<Event>,
    ) -> Result<(), CommandError> {
        let mut n = 2;
        while shell
            .documents()
            .iter()
            .any(|d| d.title == format!("{label} {n}"))
        {
            n += 1;
        }
        let dest = Destination::Copy(
            n,
            Shortcut {
                name: format!("{label} {n}"),
                target,
            },
        );
        if let Some(event) = initial {
            shell.open_document_with_event(
                DocumentKind::literal(JOURNAL),
                dest.resource()?,
                ViewEvent::Native(NativeValue::new(event)),
            );
            Ok(())
        } else {
            self.open(shell, &dest)
        }
    }

    fn new_journal(&self, shell: &mut Shell, event: Option<Event>) -> Result<(), CommandError> {
        self.copy(
            shell,
            "Journal",
            Target::View(Filter::Journal, String::new()),
            event,
        )
    }

    pub(super) fn command(&self, shell: &mut Shell, event: &Event) -> Result<(), CommandError> {
        if let Event::Show(filter) = event {
            return self.open(shell, &Destination::Main(*filter));
        }
        if let Some(active) = shell.active_document()
            && let Some(tab) = self.live().iter().find(|t| t.id == active.id)
        {
            return tab.route(event, shell);
        }
        if matches!(event, Event::NewTab) {
            return self.open(shell, &Destination::Main(Filter::Journal));
        }
        shell.open_document_with_event(
            DocumentKind::literal(JOURNAL),
            "stream",
            ViewEvent::Native(NativeValue::new(event.clone())),
        );
        Ok(())
    }

    pub(super) fn finish(&self, request: Request, result: anyhow::Result<Results>) {
        let source = request.document;
        let sync = result.is_ok()
            && matches!(
                request.action,
                Action::Save(..) | Action::Toggle(_) | Action::Progress(_) | Action::Refresh
            );
        let tabs = self.live();
        if let Ok(results) = &result
            && let Some((before, after)) = &results.renamed
        {
            for pin in self.shortcuts.borrow_mut().iter_mut() {
                if &pin.target == before {
                    pin.target.clone_from(after);
                }
            }
            for tab in &tabs {
                let mut m = tab.state.borrow_mut();
                if &m.target() == before
                    && let Target::Section(_, anchor) = after
                {
                    m.section = Some(anchor.clone());
                    m.query.clear();
                    m.focus.1 = true;
                }
            }
        }
        if let Some(tab) = self.tabs.borrow().get(&source).and_then(Weak::upgrade) {
            request.finish(&mut tab.state.borrow_mut(), result);
        }
        if sync {
            for tab in tabs {
                let mut m = tab.state.borrow_mut();
                if m.document != source && !m.saving {
                    tab.submit(&mut m, Action::Sync);
                }
            }
        }
    }
}

impl SessionState for Book {
    fn save(&self) -> Value {
        let views = self
            .live()
            .iter()
            .map(|t| (t.resource.clone(), t.state.borrow().target()))
            .collect::<BTreeMap<_, _>>();
        json!({"views":views,"shortcuts":*self.shortcuts.borrow()})
    }
    fn restore(&self, saved: &Value, reopen: bool, cx: &mut CommandContext<'_>) {
        if let Some(list) = saved["shortcuts"].as_array() {
            *self.shortcuts.borrow_mut() = list
                .iter()
                .filter_map(|s| serde_json::from_value(s.clone()).ok())
                .collect();
        }
        if !reopen {
            return;
        }
        if let Some(views) = saved["views"].as_object() {
            for tab in self.live() {
                if let Some(target) = views
                    .get(&tab.resource)
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    && tab.state.borrow().target() != target
                {
                    tab.load(&target);
                }
            }
        } else {
            let filter = match saved.as_str().or_else(|| saved["view"].as_str()) {
                Some("open") => Filter::Open,
                Some("active") => Filter::Active,
                Some("today") => Filter::Today,
                Some("upcoming") => Filter::Upcoming,
                Some("overdue") => Filter::Overdue,
                Some("done") => Filter::Done,
                _ => return,
            };
            cx.shell.open_document(
                DocumentKind::literal(JOURNAL),
                json!(Destination::Main(filter)).to_string(),
            );
        }
    }
}

pub(crate) fn filter_title(filter: Filter) -> &'static str {
    match filter {
        Filter::Journal => "Journal",
        Filter::Knowledge
        | Filter::Graph
        | Filter::Mentions
        | Filter::Facts
        | Filter::FactsOnly
        | Filter::Decisions
        | Filter::RelatedTasks => "Knowledge base",
        Filter::Active => "In progress",
        Filter::Report(..) => "Task reports",
        Filter::Open => "Open tasks",
        Filter::Today => "Today",
        Filter::Upcoming => "Upcoming",
        Filter::Overdue => "Overdue",
        Filter::Done => "Completed",
        Filter::Day(_) => "Journal entry",
    }
}
