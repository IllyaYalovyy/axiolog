//! Independent workbench tabs share a journal worker and one file owner.

pub mod graph;
pub mod shortcuts;
mod tabs;
use anyhow::{Result, anyhow};
use axiolog::{Filter, Journal, Profile, Row, Topic, search_tags};
use chrono::Local;
use retrowork_platform::{
    ActivationContext, ActivationError, CloseError, CommandContext, CommandError, CommandId,
    Dependency, DocumentFactory, DocumentKind, Inbox, MenuId, Module, ModuleManifest,
    ModuleResource, NativeModel, NativeProvider, OpenRequest, OpenedDocument, Platform,
    SessionState, Shell, ShutdownWorker, ViewLocation, core::MENU_VIEW,
};
use retrowork_workbench::views::{self, ViewRenderers, WorkbenchModule};
use semver::Version;
use shortcuts::Shortcut;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fmt::Write as _,
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    sync::mpsc,
    thread,
};
pub(crate) use tabs::filter_title;
use tabs::{Factory, Tab};

const JOURNAL: &str = "axiolog.journal";
const PAGE: usize = 60;
pub const TAG_PAGE: usize = 8;

pub fn build(path: &Path) -> Result<Platform> {
    let version = Version::parse(env!("CARGO_PKG_VERSION"))?;
    let mut platform = Platform::builder()
        .module(WorkbenchModule)
        .module(JournalModule(path.to_owned(), version.clone()))
        .module(TasksModule(version.clone()))
        .module(KnowledgeModule(version))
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

struct JournalModule(PathBuf, Version);
impl Module for JournalModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::bundled(JOURNAL, "Journal", self.1.clone())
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
            serial: Cell::default(),
            tabs: RefCell::default(),
            shortcuts: RefCell::default(),
            sender: RefCell::new(Some(sender)),
            worker: RefCell::new(Some(worker)),
        });
        cx.provide(book.clone())?;
        cx.manage(book.clone());
        cx.session_state(book.clone())?;
        cx.command(
            CommandId::literal("axiolog.resume"),
            "Resume journal",
            move |cx| {
                if cx.shell.active_document().is_none() {
                    cx.shell
                        .open_document(DocumentKind::literal(JOURNAL), "stream");
                }
                Ok(())
            },
        )?;
        cx.require_service::<ViewRenderers>()?
            .register(cx, crate::view::JournalView::new(&self.0))?;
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
            "axiolog.new",
            "New journal tab",
            "ctrl-t",
            Event::NewTab,
        )?;
        command(
            cx,
            &book,
            "axiolog.search",
            "Search current tab",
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
        )?;
        command(
            cx,
            &book,
            "axiolog.checklists",
            "Checklists",
            "ctrl-5",
            Event::Show(Filter::Checklists),
        )
    }
}

struct KnowledgeModule(Version);
impl Module for KnowledgeModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::bundled("axiolog.knowledge", "Knowledge base", self.0.clone())
            .depends_on(Dependency::literal(JOURNAL, env!("CARGO_PKG_VERSION")))
    }
    fn activate(&self, cx: &mut ActivationContext<'_>) -> Result<(), ActivationError> {
        let book = cx.require_service::<Book>()?;
        command(
            cx,
            &book,
            "axiolog.knowledge",
            "Knowledge base",
            "ctrl-4",
            Event::Show(Filter::Knowledge),
        )
    }
}

struct TasksModule(Version);
impl Module for TasksModule {
    fn manifest(&self) -> ModuleManifest {
        ModuleManifest::bundled("axiolog.tasks", "Tasks", self.0.clone())
            .depends_on(Dependency::literal(JOURNAL, env!("CARGO_PKG_VERSION")))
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
        book.command(cx.shell, &event)
    })?;
    cx.menu_item(MenuId::literal(MENU_VIEW), id, title, name.clone(), None, 5)?;
    let icon = match id {
        JOURNAL => "book-open",
        "axiolog.knowledge" => "library",
        "axiolog.tasks" => "list-checks",
        "axiolog.today" => "calendar-check",
        "axiolog.checklists" => "square-check",
        "axiolog.search" => "search",
        "axiolog.new" => "plus",
        _ => "refresh-cw",
    };
    cx.toolbar_item(id, title, Some(icon), name.clone(), None, 10)?;
    cx.key_binding(key, name, None)
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Panel {
    #[default]
    Closed,
    Tags,
    Insert,
    About,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Model {
    pub shortcuts: Vec<shortcuts::Shortcut>,
    pub naming: Option<shortcuts::Shortcut>,
    pub graph: graph::Explorer,
    pub filter: Filter,
    pub total: usize,
    pub query: String,
    pub draft: String,
    pub preview: Option<(PathBuf, u16)>,
    pub editing: Option<Edit>,
    pub rows: Rc<Vec<Row>>,
    pub topics: Rc<Vec<Topic>>,
    pub lookup: (String, usize),
    pub profile: Option<Rc<Profile>>,
    pub panel: Panel,
    pub selection: Option<std::ops::Range<usize>>,
    pub document: u64,
    pub active: bool,
    pub live: Vec<u64>,
    pub section: Option<String>,
    pub pending: bool,
    pub top: u64,
    pub next_offset: Option<usize>,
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
    matches!(
        filter,
        Filter::Open | Filter::Upcoming | Filter::Today | Filter::Active
    ) && !draft.contains('\n')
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

    fn search(&mut self, text: &str) {
        self.focus.1 = true;
        self.graph.offset = 0;
        text.clone_into(&mut self.query);
        self.top += 1;
    }

    fn find(&mut self) {
        self.focus = (self.focus.0 + 1, true);
    }

    fn browse(&mut self, filter: Filter) {
        self.naming = None;
        self.filter = filter;
        self.top += 1;
        self.focus = (
            self.focus.0 + 1,
            (filter.knowledge() || matches!(filter, Filter::Report(..) | Filter::Checklists))
                && self.editing.is_none()
                && self.draft.is_empty(),
        );
    }

    fn browse_tab(&mut self, filter: Filter) {
        if self.filter == Filter::Graph && filter != Filter::Graph {
            self.query = self
                .query
                .split_whitespace()
                .filter(|s| !s.starts_with("type:") && !s.starts_with("rel:"))
                .collect::<Vec<_>>()
                .join(" ");
        }
        self.graph = graph::Explorer::default();
        self.browse(filter);
    }

    fn toggle_topic(&mut self, tag: &str) {
        let mut words = self
            .query
            .split_whitespace()
            .filter(|word| *word != "tag:none")
            .map(|word| {
                search_tags(word)
                    .first()
                    .map_or_else(|| word.to_string(), |name| format!("#{name}"))
            })
            .collect::<Vec<_>>();
        if tag == "tag:none" {
            if !self.query.split_whitespace().any(|s| s == tag) {
                words.retain(|s| !s.starts_with('#'));
                words.push(tag.into());
            }
        } else if words.iter().any(|s| s == tag) {
            words.retain(|s| s != tag);
        } else {
            words.push(tag.into());
        }
        self.query = words.join(" ");
        self.browse(if self.filter.knowledge() {
            self.filter
        } else {
            Filter::Knowledge
        });
    }

    fn insert_tag(&mut self, name: &str) {
        if self.section_mode()
            && self.draft.lines().next_back().is_some_and(|last| {
                let last = last.trim_start();
                last.starts_with("- ")
                    || last.starts_with("```")
                    || last.starts_with("~~~")
                    || last.starts_with("## ")
                    || last.starts_with("# ")
            })
        {
            self.draft.push_str("\n\n");
        } else if !self.draft.is_empty() && !self.draft.ends_with(char::is_whitespace) {
            self.draft.push(' ');
        }
        self.draft.push('#');
        self.draft.push_str(name);
        self.focus = (self.focus.0 + 1, false);
    }

    fn classify(&mut self, row: &Row) {
        if self.begin(row, false) {
            let names = search_tags(&self.query);
            if row.section.is_some() {
                self.draft.push_str("\n\n");
            }
            for name in names {
                if !row.tags.contains(&name) {
                    self.insert_tag(&name);
                }
            }
        }
    }

    fn change_draft(&mut self, event: &Event) {
        match event {
            Event::Panel(panel) => {
                self.panel = if self.panel == *panel {
                    Panel::Closed
                } else {
                    *panel
                };
            }
            Event::Insert(text, placeholder) => {
                if !self.draft.is_empty() {
                    self.draft
                        .push_str(if self.section_mode() && !text.starts_with("[[") {
                            "\n\n"
                        } else {
                            " "
                        });
                }
                self.draft.push_str(text);
                self.selection = self
                    .draft
                    .rfind(placeholder)
                    .map(|i| i..i + placeholder.len());
                self.panel = Panel::Closed;
                self.focus = (self.focus.0 + 1, false);
            }
            Event::AddAnchor(row, line) => self.add_anchor(row, *line),
            Event::Cite(id) if self.draft.is_empty() && self.editing.is_none() => {
                self.filter = Filter::Journal;
                self.query.clear();
                self.top += 1;
                self.draft = format!("Decision: Choice [[based-on::^{id}]]");
                self.selection = Some("Decision: ".len().."Decision: Choice".len());
                self.focus = (self.focus.0 + 1, false);
            }
            Event::Cite(_) => self.error = Some("Save or cancel the current entry first.".into()),
            Event::Describe(name) => {
                self.draft = format!("## Tag: #{name}\n\n");
                self.focus = (self.focus.0 + 1, false);
            }
            Event::Classify(row) => self.classify(row),
            Event::MakeItems(draft) => {
                self.draft.clone_from(draft);
                self.focus = (self.focus.0 + 1, false);
            }
            Event::InsertTag(name) => self.insert_tag(name),
            Event::Heading => {
                self.draft.insert_str(0, "## ");
                self.focus = (self.focus.0 + 1, false);
            }
            Event::Child => {
                if let Some(Edit::Replace(row)) = &self.editing
                    && self.draft == row.text
                {
                    self.editing = Some(Edit::Child(row.clone()));
                    "[ ] ".clone_into(&mut self.draft);
                    self.focus = (self.focus.0 + 1, false);
                }
            }
            Event::Cancel => {
                self.draft.clear();
                self.panel = Panel::Closed;
                self.editing = None;
                self.error = None;
                self.focus = (self.focus.0 + 1, false);
            }
            Event::Convert => {
                self.convert();
            }
            Event::Schedule(days) => {
                let date = Local::now().date_naive() + chrono::Duration::days(*days);
                schedule(&mut self.draft, date);
                self.focus = (self.focus.0 + 1, false);
            }
            _ => unreachable!(),
        }
    }

    fn append_links(&mut self, links: &[String]) {
        let inline = !self.section_mode()
            || (!self.draft.contains('\n') && strip_task(&self.draft).is_some());
        let separator = if inline { " " } else { "\n\n" };
        if !(self.draft.is_empty() || inline && self.draft.ends_with(' ')) {
            self.draft.push_str(separator);
        }
        self.draft.push_str(&links.join(separator));
        self.panel = Panel::Closed;
        self.error = None;
        self.focus = (self.focus.0 + 1, false);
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
    Attach(Vec<PathBuf>),
    FileError(String),
    Preview(Option<(PathBuf, u16)>),
    NewTab,
    Duplicate,
    OpenSection(Row),
    OpenShortcut(Shortcut),
    Clear,
    Shortcut(shortcuts::Command),
    Graph(graph::Navigate),
    AddAnchor(Row, usize),
    Cite(String),
    Show(Filter),
    Browse(Filter),
    Topic(String),
    OpenTopic(String, bool),
    Panel(Panel),
    Insert(&'static str, &'static str),
    InsertTag(String),
    TagSearch(String),
    TagOffset(usize),
    Describe(String),
    Classify(Row),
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
    MakeItems(String),
    Check(Row),
    Checklist(Row, Option<usize>),
    Progress(Row),
    Convert,
    Schedule(i64),
    Next,
}

struct Book {
    serial: Cell<u64>,
    tabs: RefCell<BTreeMap<u64, Weak<Tab>>>,
    shortcuts: RefCell<Vec<Shortcut>>,
    sender: RefCell<Option<mpsc::SyncSender<Request>>>,
    worker: RefCell<Option<thread::JoinHandle<()>>>,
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

impl NativeProvider for Tab {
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
    fn model(&self, shell: &Shell) -> Model {
        let mut model = self.state.borrow().clone();
        model.active = shell.active_document().is_some_and(|d| d.id == self.id);
        model.live = self.book.tabs.borrow().keys().copied().collect();
        model.shortcuts.clone_from(&self.book.shortcuts.borrow());
        model
    }
    fn handle_native(
        &self,
        event: &Event,
        cx: &mut CommandContext<'_>,
    ) -> Result<(), CommandError> {
        self.route(event, cx.shell)
    }
}

impl Tab {
    fn apply(&self, event: &Event) {
        let mut m = self.state.borrow_mut();
        m.selection = None;
        let mut action = Action::Read;
        if matches!(
            event,
            Event::Search(_) | Event::Clear | Event::Find | Event::Browse(_)
        ) {
            m.preview = None;
        }
        match event {
            Event::Preview(image) => return m.preview.clone_from(image),
            Event::FileError(message) => {
                m.error = Some(message.clone());
                return;
            }
            Event::Draft(text) => {
                m.focus.1 = false;
                m.draft.clone_from(text);
                return;
            }
            Event::TagSearch(text) => {
                m.lookup = (text.clone(), 0);
                action = Action::Lookup;
            }
            Event::TagOffset(offset) => {
                m.lookup.1 = *offset;
                action = Action::Lookup;
            }
            Event::Search(text) => m.search(text),
            Event::Show(_)
            | Event::NewTab
            | Event::Duplicate
            | Event::Follow(..)
            | Event::OpenSection(_)
            | Event::OpenTopic(..)
            | Event::OpenShortcut(_) => unreachable!("handled in route"),
            Event::Clear => {
                m.query.clear();
                let filter = m.filter;
                m.browse(filter);
            }
            Event::Browse(filter) => m.browse_tab(*filter),
            Event::Topic(tag) => m.toggle_topic(tag),
            Event::Find => return m.find(),
            Event::Shortcut(cmd) => {
                m.shortcut(cmd, &mut self.book.shortcuts.borrow_mut());
                return;
            }
            Event::Next if m.pending || m.next_offset.is_none() => return,
            Event::Next => action = Action::Extend,
            Event::Refresh => {
                m.top += 1;
                action = Action::Refresh;
            }
            _ if m.saving => return,
            Event::Attach(files) => action = Action::Attach(files.clone()),
            Event::Graph(nav) => action = m.navigate(nav),
            Event::Cite(_) => m.change_draft(event),
            Event::StartEdit(row) => {
                m.begin(row, false);
                return;
            }
            Event::Continue(row) => {
                if !m.begin(row, true) {
                    return;
                }
            }
            Event::Heading
            | Event::MakeItems(_)
            | Event::AddAnchor(..)
            | Event::Child
            | Event::Cancel
            | Event::Convert
            | Event::Schedule(_)
            | Event::Panel(_)
            | Event::Insert(..)
            | Event::InsertTag(_)
            | Event::Describe(_)
            | Event::Classify(_) => {
                m.change_draft(event);
                return;
            }
            Event::Check(_) | Event::Progress(_) | Event::Checklist(..) if m.editing.is_some() => {
                m.error = Some("Finish editing before changing other entries.".into());
                return;
            }
            Event::Checklist(row, line) => action = Action::Checklist(row.clone(), *line),
            Event::Check(row) => action = Action::Toggle(row.clone()),
            Event::Progress(row) => action = Action::Progress(row.clone()),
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
        let auxiliary = matches!(action, Action::Lookup | Action::Attach(_));
        if !auxiliary {
            m.generation += 1;
        }
        let writing = action.writes();
        if writing || matches!(action, Action::Refresh) {
            m.graph = graph::Explorer::default();
        }
        let attaching = matches!(action, Action::Attach(_));
        let request = Request {
            document: m.document,
            section: m.section.clone(),
            graph: (m.graph.focus, m.graph.offset),
            generation: m.generation,
            lookup: m.lookup.clone(),
            filter: m.filter,
            query: m.query.clone(),
            offset: if matches!(action, Action::Extend) {
                m.next_offset.unwrap_or_default()
            } else {
                0
            },
            limit: if (writing && !matches!(action, Action::Save(None, _)))
                || matches!(action, Action::Sync)
            {
                m.rows.len().max(PAGE)
            } else {
                PAGE
            },
            action,
        };
        if self
            .book
            .sender
            .borrow()
            .as_ref()
            .is_some_and(|tx| tx.try_send(request).is_ok())
        {
            m.saving |= writing || attaching;
            m.pending |= !auxiliary;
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
    Attach(Vec<PathBuf>),
    Inspect(Row, usize),
    Lookup,
    Read,
    Sync,
    Extend,
    Refresh,
    Toggle(Row),
    Checklist(Row, Option<usize>),
    Progress(Row),
    Save(Option<Edit>, String),
}
impl Action {
    fn writes(&self) -> bool {
        matches!(
            self,
            Self::Save(..) | Self::Toggle(_) | Self::Progress(_) | Self::Checklist(..)
        )
    }
}

struct Request {
    document: u64,
    section: Option<String>,
    graph: (Option<i64>, usize),
    lookup: (String, usize),
    generation: u64,
    filter: Filter,
    query: String,
    offset: usize,
    limit: usize,
    action: Action,
}

#[derive(Default)]
struct Results {
    links: Vec<String>,
    renamed: Option<(shortcuts::Target, shortcuts::Target)>,
    total: usize,
    graph: Option<graph::Page>,
    profile: Option<Profile>,
    rows: Vec<Row>,
    topics: Option<Vec<Topic>>,
}

impl Request {
    fn topics(&self, journal: &Journal) -> Result<Vec<Topic>> {
        journal.topic_page(&self.lookup.0, self.lookup.1, TAG_PAGE + 1)
    }

    fn new_entry(&self, text: &str, today: chrono::NaiveDate) -> String {
        let mut entry = text.to_owned();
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
        if self.filter == Filter::Active
            && quick_task(self.filter, text)
            && entry.trim_start_matches("- ").starts_with("[ ] ")
            && !entry.contains(" started:: ")
        {
            let _ = write!(entry, " started:: {today}");
        }
        entry
    }

    fn run(&self, journal: &mut Journal) -> Result<Results> {
        let today = Local::now().date_naive();
        let (mut focus, offset) = self.graph;
        let mut renamed = None;
        match &self.action {
            Action::Attach(files) => {
                return Ok(Results {
                    links: journal.attach(files)?,
                    ..Results::default()
                });
            }
            Action::Inspect(row, line) => focus = Some(journal.statement_node(row, *line)?),
            Action::Lookup => {
                return Ok(Results {
                    topics: Some(self.topics(journal)?),
                    ..Results::default()
                });
            }
            Action::Read | Action::Extend | Action::Sync => {}
            Action::Refresh => journal.refresh()?,
            Action::Checklist(row, line) => journal.update_checklist(row, *line)?,
            Action::Toggle(row) => journal.toggle_on(row, today)?,
            Action::Progress(row) => journal.progress(row, today)?,
            Action::Save(Some(Edit::Replace(row)), text) => {
                journal.edit(row, text)?;
                renamed = shortcuts::retarget(journal, row);
            }
            Action::Save(Some(Edit::Child(row)), text) => journal.add_child(row, text)?,

            Action::Save(None, text) => journal.append(today, &self.new_entry(text, today))?,
        }

        let topics = if matches!(self.action, Action::Read | Action::Extend) && self.generation > 1
        {
            None
        } else {
            Some(self.topics(journal)?)
        };
        if let (Filter::Day(day), Some(anchor)) = (self.filter, &self.section) {
            let anchor = match &renamed {
                Some((shortcuts::Target::Section(_, old), shortcuts::Target::Section(_, new)))
                    if old == anchor =>
                {
                    new
                }
                _ => anchor,
            };
            let row = journal.section(day, anchor).ok_or_else(|| {
                anyhow!("Source section unavailable. Check the heading in {day}.md.")
            })?;
            return Ok(Results {
                rows: if self.query.is_empty() {
                    vec![row.clone()]
                } else {
                    journal
                        .rows(self.filter, &self.query, today)?
                        .into_iter()
                        .filter(|r| r.line == row.line)
                        .collect()
                },
                renamed,
                topics,
                ..Results::default()
            });
        }
        if self.filter == Filter::Graph {
            if matches!(self.action, Action::Sync)
                && focus.is_some_and(|id| journal.graph_node(id).is_err())
            {
                focus = None;
            }
            return Ok(Results {
                graph: Some(graph::Page::load(journal, focus, &self.query, offset)?),
                renamed,
                topics,
                ..Results::default()
            });
        }
        let (rows, total) = if matches!(self.filter, Filter::Report(..)) {
            journal.page_with_total(self.filter, &self.query, today, self.offset, self.limit + 1)?
        } else {
            (
                journal.page(self.filter, &self.query, today, self.offset, self.limit + 1)?,
                0,
            )
        };
        let profile = if self.filter.knowledge()
            && let [name] = search_tags(&self.query).as_slice()
        {
            journal.profile(name)?
        } else {
            None
        };
        Ok(Results {
            renamed,
            total,
            profile,
            rows,
            topics,
            ..Results::default()
        })
    }

    fn finish(self, model: &mut Model, mut result: Result<Results>) {
        if let Ok(results) = &result
            && let Some((before, after)) = &results.renamed
            && let Some(pin) = &mut model.naming
            && &pin.target == before
        {
            pin.target.clone_from(after);
        }
        if self.lookup == model.lookup
            && let Ok(results) = &mut result
            && let Some(topics) = results.topics.take()
        {
            model.topics = Rc::new(topics);
        }
        if matches!(self.action, Action::Attach(_)) {
            model.saving = false;
            match result {
                Ok(page) => model.append_links(&page.links),
                Err(error) => model.error = Some(format!("Could not attach files. {error:#}")),
            }
            return;
        }
        if matches!(self.action, Action::Lookup) {
            if let Err(err) = result {
                model.error = Some(err.to_string());
            }
            return;
        }
        if self.generation == model.generation {
            model.pending = false;
        }
        if self.action.writes() {
            model.saving = false;
        }
        if result.is_ok()
            && let Action::Save(_, text) = &self.action
            && model.draft == *text
        {
            model.panel = Panel::Closed;
            model.draft.clear();
            model.editing = None;
            model.focus = (
                model.focus.0 + 1,
                model.filter.knowledge()
                    || model.section.is_some()
                    || matches!(model.filter, Filter::Report(..) | Filter::Checklists),
            );
        }
        match result {
            Ok(Results {
                mut rows,
                total,
                profile,
                graph,
                ..
            }) if self.generation == model.generation => {
                if let Some(page) = graph {
                    model.graph.focus = page.selected.as_ref().map(|s| s.id);
                    model.graph.page = Rc::new(page);
                }
                model.total = total;
                model.profile = profile.map(Rc::new);
                model.next_offset = (rows.len() > self.limit).then_some(self.offset + self.limit);
                rows.truncate(self.limit);
                if self.offset == 0 {
                    model.rows = Rc::new(rows);
                } else {
                    Rc::make_mut(&mut model.rows).extend(rows);
                }
                model.error = None;
            }
            Err(e) => {
                if self.section.is_some() && self.generation == model.generation {
                    model.rows = Rc::default();
                    model.next_offset = None;
                }
                model.error = Some(format!("{e:#}"));
            }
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
                    book.finish(request, result);
                }
            }))
            .is_err()
        {
            break;
        }
    }
}
