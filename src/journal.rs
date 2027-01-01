//! The journal files are authoritative. Row numbers are valid only for the
//! snapshot that produced them, including when a task appears in another view.

mod attachments;
mod checklists;
pub use checklists::CheckItem;
mod reports;
pub use reports::{Period, Report};
mod graph;
pub use graph::{GraphHit, GraphNode};
mod knowledge;
pub use knowledge::{Kind, Profile, Statement, Topic, search_tags, tags};
mod code;
pub use code::CodeBlock;
mod sections;
pub use sections::{Part, Section};

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result, bail, ensure};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum Filter {
    #[default]
    Journal,
    Checklists,
    Knowledge,
    Graph,
    Mentions,
    Facts,
    FactsOnly,
    Decisions,
    RelatedTasks,
    Open,
    Active,
    Report(Report, Period),
    Today,
    Upcoming,
    Overdue,
    Done,
    Day(NaiveDate),
}

impl Filter {
    #[must_use]
    pub fn knowledge(self) -> bool {
        matches!(
            self,
            Self::Knowledge
                | Self::Graph
                | Self::Facts
                | Self::FactsOnly
                | Self::Decisions
                | Self::RelatedTasks
                | Self::Mentions
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub day: NaiveDate,
    pub line: usize,
    pub depth: usize,
    pub text: String,
    pub tags: Vec<String>,
    pub facts: Vec<Statement>,
    pub section: Option<Arc<Section>>,
    pub context: String,
    pub done: Option<bool>,
    pub scheduled: Option<NaiveDate>,
    pub due: Option<NaiveDate>,
    revision: u64,
}

impl Row {
    #[must_use]
    pub fn title(&self) -> &str {
        if let Some(section) = &self.section {
            if !section.heading.is_empty() {
                return &section.heading;
            }
            return self.text.lines().next().unwrap_or_default();
        }
        task(&self.text).1
    }
}

fn task(text: &str) -> (Option<bool>, &str) {
    for (prefix, checked) in [("[ ] ", false), ("[x] ", true), ("[X] ", true)] {
        if let Some(title) = text.strip_prefix(prefix) {
            return (Some(checked), title);
        }
    }
    (None, text)
}

fn date_in(text: &str, name: &str) -> Option<NaiveDate> {
    let mut parts = text.split_whitespace();
    parts.find(|word| *word == name)?;
    parts.next()?.parse().ok()
}

struct Snapshot {
    source: String,
    rows: BTreeMap<usize, Row>,
    revision: u64,
}

pub struct Journal {
    directory: PathBuf,
    files: BTreeMap<NaiveDate, Snapshot>,
    index: Connection,
    revision: u64,
    _lock: File,
}

fn load(path: &Path) -> Result<Option<String>> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(meta.is_file(), "Refusing a non-regular journal file");
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                ensure!(meta.nlink() == 1, "Refusing a hard-linked journal file");
            }
            Ok(Some(fs::read_to_string(path)?))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl Journal {
    /// Opens the vault for a single writer and creates a transient search index.
    ///
    /// # Errors
    /// Fails when the vault is busy, unreadable or cannot be indexed.
    pub fn open(root: &Path) -> Result<Self> {
        let directory = root.join("journal");
        fs::create_dir_all(&directory)?;
        let lock = File::options()
            .create(true)
            .append(true)
            .open(root.join(".axiolog.lock"))?;
        lock.try_lock()
            .context("This journal is already open or cannot be locked")?;
        let mut journal = Self {
            directory,
            files: BTreeMap::new(),
            index: Connection::open_in_memory()?,
            revision: 0,
            _lock: lock,
        };
        journal.index.execute_batch(
            "PRAGMA foreign_keys = ON; CREATE VIRTUAL TABLE search USING fts5(body, context, day UNINDEXED);
             CREATE TABLE blocks(id INTEGER PRIMARY KEY, day TEXT, line INTEGER,
                root INTEGER, visible INTEGER, done INTEGER, scheduled TEXT, due TEXT, facts INTEGER, decisions INTEGER, profile TEXT, checklist INTEGER);
             CREATE TABLE activity(block INTEGER REFERENCES blocks(id) ON DELETE CASCADE,kind TEXT,start TEXT,stop TEXT);
             CREATE INDEX by_owner ON activity(block);
             CREATE INDEX by_activity ON activity(kind,start,stop);
             CREATE INDEX profiles ON blocks(profile, day DESC, line DESC) WHERE profile IS NOT NULL;
             CREATE TABLE tags(block INTEGER REFERENCES blocks(id) ON DELETE CASCADE, name TEXT, record INTEGER, task INTEGER, PRIMARY KEY(block,name));
             CREATE TABLE topics(name TEXT PRIMARY KEY, records INTEGER, tasks INTEGER, uses INTEGER);
             CREATE INDEX popular ON topics(uses DESC,name);
             CREATE TRIGGER topic_added AFTER INSERT ON tags BEGIN
                INSERT INTO topics VALUES(NEW.name,NEW.record,NEW.task,1)
                ON CONFLICT(name) DO UPDATE SET records=records+NEW.record, tasks=tasks+NEW.task, uses=uses+1;
             END;
             CREATE TRIGGER topic_removed AFTER DELETE ON tags BEGIN
                UPDATE topics SET records=records-OLD.record,tasks=tasks-OLD.task,uses=uses-1 WHERE name=OLD.name;
                DELETE FROM topics WHERE name=OLD.name AND uses=0;
             END;
             CREATE INDEX by_tag ON tags(name,block);
             CREATE INDEX by_day ON blocks(day DESC, root DESC, line);",
        )?;
        graph::init(&journal.index)?;
        journal.refresh()?;
        Ok(journal)
    }

    /// Reconciles added, changed and removed days without rewriting Markdown.
    ///
    /// # Errors
    /// Returns filesystem and indexing failures.
    pub fn refresh(&mut self) -> Result<()> {
        let mut missing = self
            .files
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        for item in fs::read_dir(&self.directory)? {
            let path = item?.path();
            let Some(day) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.parse().ok())
            else {
                continue;
            };
            if self.path(day) != path {
                continue;
            }
            if let Some(source) = load(&path).with_context(|| format!("Cannot read {day}"))? {
                missing.remove(&day);
                if self
                    .files
                    .get(&day)
                    .is_none_or(|snapshot| snapshot.source != source)
                {
                    self.replace(day, Some(source))?;
                }
            }
        }
        for day in missing {
            self.replace(day, None)?;
        }
        Ok(())
    }

    fn path(&self, day: NaiveDate) -> PathBuf {
        self.directory.join(format!("{day}.md"))
    }

    fn replace(&mut self, day: NaiveDate, source: Option<String>) -> Result<()> {
        let tx = self.index.transaction()?;
        let key = day.to_string();
        tx.execute(
            "DELETE FROM search WHERE rowid IN (SELECT id FROM blocks WHERE day = ?)",
            [&key],
        )?;
        tx.execute("DELETE FROM blocks WHERE day = ?", [&key])?;
        let rows = sections::parse(
            day,
            source.as_deref().unwrap_or_default(),
            self.revision + 1,
        );
        index_day(&tx, &key, &rows)?;
        graph::resolve(&tx)?;
        tx.commit()?;
        self.revision += 1;
        if let Some(source) = source {
            self.files.insert(
                day,
                Snapshot {
                    source,
                    rows,
                    revision: self.revision,
                },
            );
        } else {
            self.files.remove(&day);
        }
        Ok(())
    }

    /// Appends a timestamped Markdown section with an optional leading title.
    ///
    /// # Errors
    /// Rejects empty entries, external changes and failed writes.
    pub fn append(&mut self, day: NaiveDate, text: &str) -> Result<()> {
        let mut source = self
            .files
            .get(&day)
            .map_or_else(String::new, |s| s.source.clone());
        let newline = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if source.is_empty() {
            source = format!("# {}", day.format("%B %-d, %Y"));
        }
        sections::check_append(&source)?;
        let time = chrono::Local::now().format("%H:%M").to_string();
        let entry = sections::serialize(&time, text, newline)?;
        if !source.ends_with('\n') {
            source.push_str(newline);
        }
        if !source.ends_with(&format!("{newline}{newline}")) {
            source.push_str(newline);
        }
        source.push_str(&entry);
        source.push_str(newline);
        self.write(day, source)
    }

    /// Changes a section or bullet in place, leaving indentation and other bytes intact.
    ///
    /// # Errors
    /// Rejects stale rows, invalid edits and failed writes.
    pub fn edit(&mut self, row: &Row, text: &str) -> Result<()> {
        if let (Some(old), (Some(new), title)) = (row.done, task(text))
            && old != new
            && row.title() == title
        {
            return self.toggle(row);
        }
        self.update(row, text, false)
    }

    /// Adds a child after the existing descendants of this bullet.
    ///
    /// # Errors
    /// Returns the same validation and write failures as [`Self::edit`].
    pub fn add_child(&mut self, row: &Row, text: &str) -> Result<()> {
        self.update(row, text, true)
    }

    fn update(&mut self, row: &Row, text: &str, child: bool) -> Result<()> {
        let snapshot = self.files.get(&row.day).context("The day was removed")?;
        ensure!(
            snapshot.revision == row.revision,
            "This entry changed. Reopen it before editing."
        );
        let mut source = snapshot.source.clone();
        let start: usize = source
            .split_inclusive('\n')
            .take(row.line)
            .map(str::len)
            .sum();
        let newline = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if let Some(section) = &row.section {
            if child {
                ensure!(
                    !text.contains(['\r', '\n']) && !text.trim().is_empty(),
                    "Enter one task"
                );
                sections::check_append(&source[start..section.end])?;
                source.insert_str(section.end, &format!("{newline}- {text}"));
            } else {
                let mut replacement = sections::serialize(&section.time, text, newline)?;
                reports::stamp_edits(row, &mut replacement, chrono::Local::now().date_naive());
                source.replace_range(start..section.end, &replacement);
            }
            return self.write(row.day, source);
        }
        ensure!(
            !text.trim().is_empty() && !text.contains(['\r', '\n']),
            "Enter a single nonempty line for this bullet"
        );
        let line = source[start..].lines().next().context("Missing line")?;
        ensure!(line.ends_with(&row.text), "The entry changed");
        let end = start + line.len();
        if child {
            let indent = &line[..line.len() - line.trim_start().len()];
            let mut position = start;
            for part in source[start..].split_inclusive('\n') {
                if position > start
                    && !part.trim().is_empty()
                    && part.len() - part.trim_start().len() <= indent.len()
                {
                    break;
                }
                position += part.len();
            }
            let before = if source[..position].ends_with('\n') {
                ""
            } else {
                newline
            };
            source.insert_str(position, &format!("{before}{indent}  - {text}{newline}"));
        } else {
            source.replace_range(end - row.text.len()..end, text);
        }
        self.write(row.day, source)
    }

    /// Completes or reopens a task at its original location.
    ///
    /// # Errors
    /// Rejects notes and propagates edit failures.
    pub fn toggle(&mut self, row: &Row) -> Result<()> {
        self.toggle_on(row, chrono::Local::now().date_naive())
    }

    fn write(&mut self, day: NaiveDate, source: String) -> Result<()> {
        let path = self.path(day);
        let mut next = NamedTempFile::new_in(&self.directory)?;
        next.write_all(source.as_bytes())?;
        if self.files.contains_key(&day) {
            let permissions = fs::metadata(&path)?.permissions();
            ensure!(!permissions.readonly(), "Journal file is read-only");
            next.as_file().set_permissions(permissions)?;
        }
        next.as_file().sync_all()?;
        if load(&path)?.as_deref() != self.files.get(&day).map(|s| s.source.as_str()) {
            bail!("File changed on disk. Refresh before saving.");
        }
        if self.files.contains_key(&day) {
            next.persist(&path)?;
        } else {
            next.persist_noclobber(&path)?;
        }
        self.replace(day, Some(source))
    }

    /// Returns a section starting on this zero-based line in the current snapshot.
    #[must_use]
    pub fn section_at(&self, day: NaiveDate, line: usize) -> Option<&Section> {
        self.files.get(&day)?.rows.get(&line)?.section.as_deref()
    }

    /// Resolves a local Markdown heading link against the current journal.
    #[must_use]
    pub fn section(&self, day: NaiveDate, anchor: &str) -> Option<&Row> {
        self.files.get(&day)?.rows.values().find(|row| {
            row.section
                .as_ref()
                .is_some_and(|section| section.anchor == anchor)
        })
    }

    /// Return the most recent section describing this tag.
    ///
    /// # Errors
    /// Returns lookup and decoding failures.
    pub fn profile(&self, name: &str) -> Result<Option<Profile>> {
        let hit = self
            .index
            .query_row(
                "SELECT day,line FROM blocks WHERE profile=? ORDER BY day DESC,line DESC LIMIT 1",
                [name],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?)),
            )
            .optional()?;
        let Some((day, line)) = hit else {
            return Ok(None);
        };
        let row = self
            .files
            .get(&day.parse()?)
            .and_then(|s| s.rows.get(&line))
            .context("Missing tag profile")?;
        let description = row
            .section
            .iter()
            .flat_map(|s| s.parts.iter())
            .find_map(|p| match p {
                Part::Prose(text) => Some(text.clone()),
                _ => None,
            })
            .unwrap_or_default();
        Ok(Some(Profile {
            row: row.clone(),
            description,
        }))
    }

    /// List the complete catalog, including implicit parents.
    /// Prefer [`Self::topic_page`] for interactive use.
    ///
    /// # Errors
    /// Returns SQLite query failures.
    pub fn topics(&self) -> Result<Vec<Topic>> {
        self.topic_page("", 0, usize::MAX >> 1)
    }

    /// Page through tag entities by frequency, including implicit parents.
    ///
    /// # Errors
    /// Returns SQLite query failures.
    pub fn topic_page(&self, needle: &str, offset: usize, limit: usize) -> Result<Vec<Topic>> {
        let mut stmt = self.index.prepare_cached(
            "SELECT name,records,tasks FROM topics WHERE instr(name,?1)>0
             ORDER BY uses DESC,name LIMIT ?2 OFFSET ?3",
        )?;
        let needle = needle.trim().trim_start_matches('#').to_lowercase();
        Ok(stmt
            .query_map(params![needle, limit, offset], |r| {
                Ok(Topic {
                    name: r.get(0)?,
                    records: r.get(1)?,
                    tasks: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Finds entries by word prefix across section text and task context.
    ///
    /// # Errors
    /// Returns query and row decoding errors.
    pub fn rows(&self, filter: Filter, query: &str, today: NaiveDate) -> Result<Vec<Row>> {
        self.page(filter, query, today, 0, usize::MAX >> 1)
    }

    /// Returns a window of the same results as [`Self::rows`].
    ///
    /// # Errors
    /// Returns query and row decoding errors.
    pub fn page(
        &self,
        filter: Filter,
        query: &str,
        today: NaiveDate,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<Row>> {
        Ok(self
            .query_page(filter, query, today, offset, limit, false)?
            .0)
    }

    /// Page of matches and a count across all pages.
    ///
    /// # Errors
    /// Returns query and row decoding errors.
    pub fn page_with_total(
        &self,
        filter: Filter,
        query: &str,
        today: NaiveDate,
        offset: usize,
        limit: usize,
    ) -> Result<(Vec<Row>, usize)> {
        self.query_page(filter, query, today, offset, limit, true)
    }

    fn query_page(
        &self,
        filter: Filter,
        query: &str,
        today: NaiveDate,
        offset: usize,
        limit: usize,
        count: bool,
    ) -> Result<(Vec<Row>, usize)> {
        let (query, labels, untagged) = knowledge::query(query);
        let mentions = filter == Filter::Mentions;
        let mut terms = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|term| !term.is_empty())
            .map(|term| format!("\"{term}\"*"))
            .collect::<Vec<_>>()
            .join(" AND ");
        if mentions {
            if labels.is_empty() {
                return Ok((Vec::new(), 0));
            }
            for label in &labels {
                if !terms.is_empty() {
                    terms.push_str(" AND ");
                }
                terms.push('"');
                terms.push_str(label);
                terms.push('"');
            }
        }
        let predicate = match filter {
            Filter::Graph => bail!("Use Journal::graph for individual graph nodes."),
            Filter::Journal | Filter::Knowledge | Filter::Mentions => "visible",
            Filter::Facts => "visible AND (facts > 0 OR decisions > 0)",
            Filter::FactsOnly => "visible AND facts > 0",
            Filter::Decisions => "visible AND decisions > 0",
            Filter::RelatedTasks => "done IS NOT NULL",
            Filter::Day(_) => "visible AND b.day = ?1",
            Filter::Active | Filter::Report(..) => "1",
            Filter::Open => "done = 0",
            Filter::Checklists => "checklist",
            Filter::Done => "done = 1",
            Filter::Today => "done = 0 AND (scheduled <= ?1 OR due <= ?1)",
            Filter::Overdue => "done = 0 AND due < ?1",
            Filter::Upcoming => "done = 0 AND (scheduled > ?1 OR due > ?1)",
        };
        let (search, order) = if terms.is_empty() {
            ("", "")
        } else {
            ("AND search MATCH ?2", "rank,")
        };
        let anchor = if let Filter::Day(day) = filter {
            day
        } else {
            today
        };
        let mut constraints = String::new();
        if untagged {
            constraints.push_str(" AND NOT EXISTS (SELECT 1 FROM tags WHERE block=b.id)");
        }
        let day = anchor.to_string();
        let mut args: Vec<&dyn rusqlite::ToSql> = vec![&day, &terms, &limit, &offset];
        let mut filters = vec![];
        for label in &labels {
            args.push(label);
            let i = args.len();
            filters.push(format!("b.id IN (SELECT block FROM tags WHERE name=?{i})"));
        }
        if !filters.is_empty() {
            constraints.push_str(if mentions { " AND NOT (" } else { " AND (" });
            constraints.push_str(&filters.join(" AND "));
            constraints.push(')');
        }
        let join = reports::join(filter, today);
        let order = if join.is_empty() { order } else { "stamp," };
        let total = if count { "count(*) OVER()" } else { "0" };
        let sql = format!(
            "SELECT b.day,line,{total}
            FROM blocks b JOIN search ON search.rowid=b.id {join} WHERE {predicate} {constraints} {search}
            ORDER BY {order} b.day DESC,root DESC,line LIMIT ?3 OFFSET ?4"
        );
        let mut stmt = self.index.prepare(&sql)?;
        let mut results = stmt.query(args.as_slice())?;
        let mut matches = Vec::new();
        let mut total = 0;
        while let Some(r) = results.next()? {
            total = r.get(2)?;
            let day = r.get::<_, String>(0)?.parse()?;
            let line: usize = r.get(1)?;
            let mut row = self
                .files
                .get(&day)
                .and_then(|s| s.rows.get(&line))
                .context("Missing journal entry")?
                .clone();
            match filter {
                Filter::FactsOnly => row.facts.retain(|s| s.kind == Kind::Fact),
                Filter::Decisions => row.facts.retain(|s| s.kind == Kind::Decision),
                _ => {}
            }
            matches.push(row);
        }
        if count && matches.is_empty() && (offset > 0 || limit == 0) {
            let sql = format!(
                "SELECT count(*) FROM blocks b JOIN search ON search.rowid=b.id {join} WHERE {predicate} {constraints} {search} AND ?3>=0 AND ?4>=0"
            );
            total = self.index.query_row(&sql, args.as_slice(), |r| r.get(0))?;
        }
        Ok((matches, total))
    }
}

fn index_day(db: &Connection, day: &str, rows: &BTreeMap<usize, Row>) -> Result<()> {
    let mut insert = db.prepare(
        "INSERT INTO blocks(day,line,root,visible,done,scheduled,due,facts,decisions,profile,checklist) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
    )?;
    let mut search = db.prepare("INSERT INTO search(rowid,body,context,day) VALUES(?,?,?,?)")?;
    let mut tag = db.prepare("INSERT INTO tags VALUES(?,?,?,?)")?;
    let mut root = 0;
    let mut in_section = false;
    let mut parent = None;
    for row in rows.values() {
        in_section |= row.section.is_some();
        let visible = !in_section || row.section.is_some();
        if visible && row.depth == 0 {
            root = row.line;
        }
        insert.execute(params![
            day,
            row.line,
            root,
            visible,
            row.done,
            row.scheduled.map(|d| d.to_string()),
            row.due.map(|d| d.to_string()),
            row.facts.iter().filter(|s| s.kind == Kind::Fact).count(),
            row.facts
                .iter()
                .filter(|s| s.kind == Kind::Decision)
                .count(),
            knowledge::profile_name(row),
            row.section.as_ref().is_some_and(|s| s.checklist)
        ])?;
        let id = db.last_insert_rowid();
        reports::index(db, id, row)?;
        let node = graph::index(db, id, row, parent)?;
        if row.section.is_some() {
            parent = Some(node);
        }
        search.execute(params![id, row.text, row.context, day])?;
        for label in knowledge::ancestors(&row.tags) {
            tag.execute(params![id, label, visible, row.done.is_some()])?;
        }
    }
    Ok(())
}
