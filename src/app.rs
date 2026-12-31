//! Journal and agenda modules share a single file owner and command destination.

use anyhow::{Result, anyhow};
use axiolog::{Filter, Journal, Row};
use chrono::Local;
use retrowork_platform::{
    ActivationContext, ActivationError, CloseError, CommandContext, CommandError, CommandId,
    Dependency, DocumentFactory, DocumentKind, Inbox, MenuId, Module, ModuleManifest,
    ModuleResource, NativeModel, NativeProvider, OpenRequest, OpenedDocument, Platform,
    SessionState, Shell, ShutdownWorker, ViewLocation, core::MENU_VIEW,
};
use retrowork_workbench::views::{self, ViewRenderers, WorkbenchModule};
use semver::Version;
use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
    thread,
};

const JOURNAL: &str = "axiolog.journal";
const PAGE: usize = 60;

pub fn build(path: &Path) -> Result<Platform> {
    let mut platform = Platform::builder()
        .module(WorkbenchModule)
        .module(JournalModule(path.to_owned()))
        .module(TasksModule)
        .state_file(path.join(".axiolog/session.json"))
        .build();
    if let Some(failed) = platform.modules().iter().find(|m| !m.is_active()) {
        return Err(anyhow!(
            "{} failed: {:?}",
            failed.manifest.name,
            failed.state
        ));
    }
    platform
        .shell_mut()
        .set_dock_visible(ViewLocation::Bottom, false);
    platform
        .execute(&CommandId::literal("axiolog.resume"), None)
        .map_err(|e| anyhow!("{e}"))?;
    platform.pump();
    Ok(platform)
}

struct JournalModule(PathBuf);
impl Module for JournalModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::bundled(JOURNAL, "Journal", Version::new(0, 1, 0))
            .depends_on(Dependency::literal(views::MODULE_ID, "^0.1"))
    }
    fn activate(&self, cx: &mut ActivationContext<'_>) -> Result<(), ActivationError> {
        let (sender, receiver) = mpsc::sync_channel(32);
        let inbox = cx.inbox();
        let folder = self.0.clone();
        let worker = thread::Builder::new()
            .name("journal".into())
            .spawn(move || serve(&folder, &inbox, &receiver))
            .map_err(|e| ActivationError::new(e.to_string()))?;
        let book = Rc::new(Book {
            state: RefCell::new(Model::default()),
            sender: RefCell::new(Some(sender)),
            worker: RefCell::new(Some(worker)),
        });
        cx.provide(book.clone())?;
        cx.manage(book.clone());
        cx.session_state(book.clone())?;
        let resume = book.clone();
        cx.command(
            CommandId::literal("axiolog.resume"),
            "Resume journal",
            move |cx| {
                cx.shell
                    .open_document(DocumentKind::literal(JOURNAL), "stream");
                let filter = resume.state.borrow().filter;
                resume.apply(&Event::Show(filter));
                Ok(())
            },
        )?;
        cx.require_service::<ViewRenderers>()?
            .register(cx, crate::view::JournalView::default())?;
        cx.document_factory(
            DocumentKind::literal(JOURNAL),
            Rc::new(Factory(book.clone())),
        )?;
        command(
            cx,
            &book,
            JOURNAL,
            "Journal",
            "ctrl-1",
            Event::Show(Filter::Journal),
        )?;
        command(
            cx,
            &book,
            "axiolog.search",
            "Search journal",
            "ctrl-k",
            Event::Find,
        )?;
        command(
            cx,
            &book,
            "axiolog.refresh",
            "Refresh journal",
            "ctrl-r",
            Event::Refresh,
        )
    }
}

struct TasksModule;
impl Module for TasksModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::bundled("axiolog.tasks", "Tasks", Version::new(0, 1, 0))
            .depends_on(Dependency::literal(JOURNAL, "^0.1"))
    }
    fn activate(&self, cx: &mut ActivationContext<'_>) -> Result<(), ActivationError> {
        let book = cx.require_service::<Book>()?;
        command(
            cx,
            &book,
            "axiolog.tasks",
            "Open tasks",
            "ctrl-2",
            Event::Show(Filter::Open),
        )?;
        command(
            cx,
            &book,
            "axiolog.today",
            "Today's tasks",
            "ctrl-3",
            Event::Show(Filter::Today),
        )
    }
}

fn command(
    cx: &mut ActivationContext<'_>,
    book: &Rc<Book>,
    id: &'static str,
    title: &str,
    key: &str,
    event: Event,
) -> Result<(), ActivationError> {
    let book = book.clone();
    let name = CommandId::literal(id);
    cx.command(name.clone(), title, move |cx| {
        cx.shell
            .open_document(DocumentKind::literal(JOURNAL), "stream");
        book.apply(&event);
        Ok(())
    })?;
    cx.menu_item(MenuId::literal(MENU_VIEW), id, title, name.clone(), None, 5)?;
    let icon = match id {
        JOURNAL => "book-open",
        "axiolog.tasks" => "list-checks",
        "axiolog.today" => "calendar-check",
        "axiolog.search" => "search",
        _ => "refresh-cw",
    };
    cx.toolbar_item(id, title, Some(icon), name.clone(), None, 10)?;
    cx.key_binding(key, name, None)
}

struct Factory(Rc<Book>);
impl DocumentFactory for Factory {
    fn open(
        &self,
        _: &OpenRequest<'_>,
        _: &mut CommandContext<'_>,
    ) -> Result<OpenedDocument, CommandError> {
        self.0.state.borrow_mut().document += 1;
        Ok(OpenedDocument {
            title: "Axiolog".into(),
            provider: self.0.clone(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Model {
    pub filter: Filter,
    pub query: String,
    pub draft: String,
    pub editing: Option<Edit>,
    pub rows: Rc<Vec<Row>>,
    pub document: u64,
    pub pending: bool,
    pub top: u64,
    pub more: bool,
    pub error: Option<String>,
    pub saving: bool,
    pub focus: (u64, bool),
    generation: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Edit {
    Replace(Row),
    Child(Row),
}

fn quick_task(filter: Filter, draft: &str) -> bool {
    matches!(filter, Filter::Open | Filter::Upcoming | Filter::Today)
        && !draft.contains('\n')
        && !draft.starts_with("# ")
        && !draft.starts_with("## ")
}

impl Model {
    pub fn section_mode(&self) -> bool {
        match self.editing.as_ref() {
            Some(Edit::Replace(row)) => row.section.is_some(),
            Some(Edit::Child(_)) => false,
            None => !quick_task(self.filter, &self.draft),
        }
    }

    fn prepare_save(&mut self) -> Option<Action> {
        let text = self.draft.trim();
        if text.is_empty()
            || ["[ ]", "[x]", "[X]"].contains(&text.strip_prefix("- ").unwrap_or(text))
        {
            self.error = Some("Enter a note or task title.".into());
            return None;
        }
        if self.editing.is_none() {
            self.top += 1;
        }
        Some(Action::Save(self.editing.clone(), self.draft.clone()))
    }

    fn convert(&mut self) {
        if self.section_mode() && (self.draft.contains('\n') || self.draft.starts_with('#')) {
            if !self.draft.ends_with('\n') {
                self.draft.push('\n');
            }
            self.draft.push_str("- [ ] ");
        } else {
            self.draft = strip_task(&self.draft)
                .map_or_else(|| format!("[ ] {}", self.draft), ToOwned::to_owned);
        }
        self.focus = (self.focus.0 + 1, false);
    }

    fn begin(&mut self, row: &Row, continuing: bool) -> bool {
        if !self.draft.is_empty() || self.editing.is_some() {
            self.error = Some("Save or cancel the current entry first.".into());
            return false;
        }
        if continuing && let Some(section) = &row.section {
            self.draft = section.continuation(row.day);
            self.filter = Filter::Journal;
            self.query.clear();
            self.top += 1;
        } else {
            self.editing = Some(Edit::Replace(row.clone()));
            self.draft.clone_from(&row.text);
        }
        self.focus = (self.focus.0 + 1, false);
        self.error = None;
        true
    }
}

impl NativeModel for Model {
    type Event = Event;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Show(Filter),
    Find,
    Search(String),
    Draft(String),
    Refresh,
    StartEdit(Row),
    Continue(Row),
    Follow(chrono::NaiveDate, String),
    Heading,
    Enter(String),
    Child,
    Cancel,
    Save,
    Check(Row),
    Convert,
    Schedule(i64),
    Next,
}

struct Book {
    state: RefCell<Model>,
    sender: RefCell<Option<mpsc::SyncSender<Request>>>,
    worker: RefCell<Option<thread::JoinHandle<()>>>,
}

impl SessionState for Book {
    fn save(&self) -> serde_json::Value {
        let name = match self.state.borrow().filter {
            Filter::Open => "open",
            Filter::Today => "today",
            Filter::Upcoming => "upcoming",
            Filter::Overdue => "overdue",
            Filter::Done => "done",
            _ => "journal",
        };
        serde_json::Value::from(name)
    }
    fn restore(&self, saved: &serde_json::Value, reopen: bool, _: &mut CommandContext<'_>) {
        if reopen {
            self.state.borrow_mut().filter = match saved.as_str() {
                Some("open") => Filter::Open,
                Some("today") => Filter::Today,
                Some("upcoming") => Filter::Upcoming,
                Some("overdue") => Filter::Overdue,
                Some("done") => Filter::Done,
                _ => Filter::Journal,
            };
        }
    }
}

impl ModuleResource for Book {
    fn shutdown(&self) {
        self.sender.borrow_mut().take();
    }
    fn begin_shutdown(&self) -> Option<ShutdownWorker> {
        self.shutdown();
        self.worker.borrow_mut().take().map(ShutdownWorker::Cleanup)
    }
}

impl NativeProvider for Book {
    type Model = Model;
    fn can_close(&self) -> Result<(), CloseError> {
        let model = self.state.borrow();
        if model.saving || !model.draft.is_empty() {
            return Err(CloseError::Blocked(
                "Save or cancel the journal entry first.".into(),
            ));
        }
        Ok(())
    }
    fn model(&self, _: &Shell) -> Model {
        self.state.borrow().clone()
    }
    fn handle_native(&self, event: &Event, _: &mut CommandContext<'_>) -> Result<(), CommandError> {
        self.apply(event);
        Ok(())
    }
}

impl Book {
    fn apply(&self, event: &Event) {
        let mut m = self.state.borrow_mut();
        let mut action = Action::Read;
        match event {
            Event::Draft(text) => {
                m.draft.clone_from(text);
                return;
            }
            Event::Search(text) => {
                m.query.clone_from(text);
                m.top += 1;
            }
            Event::Show(filter) => {
                m.filter = *filter;
                m.top += 1;
                m.query.clear();
                m.focus = (m.focus.0 + 1, false);
            }
            Event::Find => {
                m.filter = Filter::Journal;
                m.top += 1;
                m.focus = (m.focus.0 + 1, true);
            }
            Event::Next if m.pending || !m.more => return,
            Event::Next => action = Action::Extend,
            Event::Refresh => {
                m.top += 1;
                action = Action::Refresh;
            }
            _ if m.saving => return,
            Event::StartEdit(row) => {
                m.begin(row, false);
                return;
            }
            Event::Continue(row) => {
                if !m.begin(row, true) {
                    return;
                }
            }
            Event::Follow(day, anchor) => {
                m.filter = Filter::Day(*day);
                m.query.clear();
                m.top += 1;
                m.focus = (m.focus.0 + 1, false);
                action = Action::Follow(*day, anchor.clone());
            }
            Event::Heading => {
                m.draft.insert_str(0, "## ");
                m.focus = (m.focus.0 + 1, false);
                return;
            }
            Event::Child => {
                if let Some(Edit::Replace(row)) = &m.editing
                    && m.draft == row.text
                {
                    m.editing = Some(Edit::Child(row.clone()));
                    "[ ] ".clone_into(&mut m.draft);
                    m.focus = (m.focus.0 + 1, false);
                }
                return;
            }
            Event::Cancel => {
                m.draft.clear();
                m.editing = None;
                m.error = None;
                m.focus = (m.focus.0 + 1, false);
                return;
            }
            Event::Convert => {
                m.convert();
                return;
            }
            Event::Schedule(days) => {
                let date = Local::now().date_naive() + chrono::Duration::days(*days);
                schedule(&mut m.draft, date);
                m.focus = (m.focus.0 + 1, false);
                return;
            }
            Event::Check(_) if m.editing.is_some() => {
                m.error = Some("Finish editing before changing other entries.".into());
                return;
            }
            Event::Check(row) => {
                action = Action::Toggle(row.clone());
            }
            Event::Enter(text) if m.section_mode() => {
                m.draft.clone_from(text);
                return;
            }
            Event::Enter(_) | Event::Save => {
                let Some(save) = m.prepare_save() else { return };
                action = save;
            }
        }
        self.submit(&mut m, action);
    }

    fn submit(&self, m: &mut Model, action: Action) {
        m.generation += 1;
        let writing = matches!(action, Action::Toggle(_) | Action::Save(..));
        let request = Request {
            generation: m.generation,
            filter: m.filter,
            query: m.query.clone(),
            offset: if matches!(action, Action::Extend) {
                m.rows.len()
            } else {
                0
            },
            limit: if writing && !matches!(action, Action::Save(None, _)) {
                m.rows.len().max(PAGE)
            } else {
                PAGE
            },
            action,
        };
        if self
            .sender
            .borrow()
            .as_ref()
            .is_some_and(|tx| tx.try_send(request).is_ok())
        {
            m.saving |= writing;
            m.pending = true;
        } else {
            m.error = Some("Journal worker unavailable. Try Refresh.".to_string());
        }
    }
}

pub fn strip_task(text: &str) -> Option<&str> {
    let text = text.strip_prefix("- ").unwrap_or(text);
    ["[ ] ", "[x] ", "[X] "]
        .iter()
        .find_map(|marker| text.strip_prefix(marker))
}

fn schedule(text: &mut String, date: chrono::NaiveDate) {
    if strip_task(text).is_none() {
        text.insert_str(0, "[ ] ");
    }
    if let Some((prefix, tail)) = text.split_once(" scheduled:: ") {
        let rest = tail.split_once(' ').map_or("", |(_, rest)| rest);
        let updated = format!("{prefix} scheduled:: {date} {rest}");
        updated.trim_end().clone_into(text);
    } else {
        *text = format!("{} scheduled:: {date}", text.trim_end());
    }
}

enum Action {
    Read,
    Follow(chrono::NaiveDate, String),
    Extend,
    Refresh,
    Toggle(Row),
    Save(Option<Edit>, String),
}
struct Request {
    generation: u64,
    filter: Filter,
    query: String,
    offset: usize,
    limit: usize,
    action: Action,
}

impl Request {
    fn run(&self, journal: &mut Journal) -> Result<(usize, Vec<Row>)> {
        let today = Local::now().date_naive();
        match &self.action {
            Action::Read | Action::Extend => {}
            Action::Follow(day, anchor) => {
                let row = journal.section(*day, anchor).ok_or_else(|| {
                    anyhow!("Source section unavailable. Check the heading in {day}.md.")
                })?;
                return Ok((0, vec![row.clone()]));
            }
            Action::Refresh => journal.refresh()?,
            Action::Toggle(row) => journal.toggle(row)?,
            Action::Save(Some(Edit::Replace(row)), text) => journal.edit(row, text)?,
            Action::Save(Some(Edit::Child(row)), text) => journal.add_child(row, text)?,

            Action::Save(None, text) => {
                let mut entry = text.clone();
                if quick_task(self.filter, text) && strip_task(text).is_none() {
                    entry.insert_str(0, "[ ] ");
                }
                if quick_task(self.filter, text) && !entry.contains(" scheduled:: ") {
                    match self.filter {
                        Filter::Today => schedule(&mut entry, today),
                        Filter::Upcoming => schedule(&mut entry, today + chrono::Duration::days(1)),
                        _ => {}
                    }
                }
                journal.append(today, &entry)?;
            }
        }
        let rows = journal.page(self.filter, &self.query, today, self.offset, self.limit + 1)?;
        Ok((self.offset, rows))
    }

    fn finish(self, model: &mut Model, result: Result<(usize, Vec<Row>)>) {
        if self.generation == model.generation {
            model.pending = false;
        }
        if matches!(self.action, Action::Save(..) | Action::Toggle(_)) {
            model.saving = false;
        }
        if result.is_ok()
            && let Action::Save(_, text) = &self.action
            && model.draft == *text
        {
            model.draft.clear();
            model.editing = None;
            model.focus = (model.focus.0 + 1, false);
        }
        match result {
            Ok((offset, mut rows)) if self.generation == model.generation => {
                model.more = rows.len() > self.limit;
                rows.truncate(self.limit);
                if offset == 0 {
                    model.rows = Rc::new(rows);
                } else {
                    Rc::make_mut(&mut model.rows).extend(rows);
                }
                model.error = None;
            }
            Err(e) => model.error = Some(format!("{e:#}")),
            _ => {}
        }
    }
}

fn serve(root: &Path, inbox: &Inbox, requests: &mpsc::Receiver<Request>) {
    let mut journal = None;
    for request in requests {
        let result = (|| {
            if journal.is_none() {
                journal = Some(Journal::open(root)?);
            }
            request.run(journal.as_mut().ok_or_else(|| anyhow!("Journal closed"))?)
        })();
        if inbox
            .post_blocking(Box::new(move |cx| {
                if let Some(book) = cx.services.get::<Book>() {
                    request.finish(&mut book.state.borrow_mut(), result);
                }
            }))
            .is_err()
        {
            break;
        }
    }
}
