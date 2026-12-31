//! The journal files are authoritative. Row numbers are valid only for the
//! snapshot that produced them, including when a task appears in another view.

use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, ensure};
use chrono::NaiveDate;
use rusqlite::{Connection, params};
use tempfile::NamedTempFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    Journal,
    Open,
    Today,
    Upcoming,
    Overdue,
    Done,
    Day(NaiveDate),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub day: NaiveDate,
    pub line: usize,
    pub depth: usize,
    pub text: String,
    pub context: String,
    pub done: Option<bool>,
    pub scheduled: Option<NaiveDate>,
    pub due: Option<NaiveDate>,
    revision: u64,
}

impl Row {
    #[must_use]
    pub fn title(&self) -> &str {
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
            "CREATE VIRTUAL TABLE search USING fts5(body, context, day UNINDEXED);
             CREATE TABLE blocks(id INTEGER PRIMARY KEY, day TEXT, line INTEGER,
                root INTEGER, depth INTEGER, done INTEGER, scheduled TEXT, due TEXT);
             CREATE INDEX by_day ON blocks(day DESC, root DESC, line);",
        )?;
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
        if let Some(text) = &source {
            index_day(&tx, &key, text)?;
        }
        tx.commit()?;
        self.revision += 1;
        if let Some(source) = source {
            self.files.insert(
                day,
                Snapshot {
                    source,
                    revision: self.revision,
                },
            );
        } else {
            self.files.remove(&day);
        }
        Ok(())
    }

    /// Appends a bullet, optionally followed by indented child bullets.
    ///
    /// # Errors
    /// Rejects empty entries, external changes and failed writes.
    pub fn append(&mut self, day: NaiveDate, text: &str) -> Result<()> {
        let text = text.trim();
        ensure!(!text.is_empty(), "Write something first");
        let mut source = self
            .files
            .get(&day)
            .map_or_else(String::new, |s| s.source.clone());
        let newline = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        if !source.is_empty() && !source.ends_with('\n') {
            source.push_str(newline);
        }
        source.push_str("- ");
        source.push_str(&text.lines().collect::<Vec<_>>().join(newline));
        source.push_str(newline);
        self.write(day, source)
    }

    /// Changes one bullet in place, leaving indentation and other bytes intact.
    ///
    /// # Errors
    /// Rejects stale rows, invalid edits and failed writes.
    pub fn edit(&mut self, row: &Row, text: &str) -> Result<()> {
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
        ensure!(
            !text.trim().is_empty() && !text.contains(['\r', '\n']),
            "Enter a single nonempty line"
        );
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
        let line = source[start..].lines().next().context("Missing line")?;
        ensure!(line.ends_with(&row.text), "The entry changed");
        let end = start + line.len();
        if child {
            let indent = &line[..line.len() - line.trim_start().len()];
            let newline = if source.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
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
        let marker = if row.done.context("Not a task")? {
            "[ ]"
        } else {
            "[x]"
        };
        self.edit(row, &format!("{marker} {}", row.title()))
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

    /// Finds entries by word prefix across the bullet and its ancestors.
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
        let terms = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|term| !term.is_empty())
            .map(|term| format!("\"{term}\"*"))
            .collect::<Vec<_>>()
            .join(" AND ");
        let predicate = match filter {
            Filter::Journal => "1",
            Filter::Day(_) => "b.day = ?1",
            Filter::Open => "done = 0",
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
        let sql = format!(
            "SELECT b.day,line,depth,body,context,done,scheduled,due
            FROM blocks b JOIN search ON search.rowid=b.id WHERE {predicate} {search}
            ORDER BY {order} b.day DESC,root DESC,line LIMIT ?3 OFFSET ?4"
        );
        let mut stmt = self.index.prepare(&sql)?;
        let mut results = stmt.query(params![anchor.to_string(), terms, limit, offset])?;
        let mut matches = Vec::new();
        while let Some(r) = results.next()? {
            let day = r.get::<_, String>(0)?.parse()?;
            matches.push(Row {
                day,
                line: r.get(1)?,
                depth: r.get(2)?,
                text: r.get(3)?,
                context: r.get(4)?,
                done: r.get(5)?,
                scheduled: r
                    .get::<_, Option<String>>(6)?
                    .map(|d| d.parse())
                    .transpose()?,
                due: r
                    .get::<_, Option<String>>(7)?
                    .map(|d| d.parse())
                    .transpose()?,
                revision: self.files.get(&day).context("Missing day")?.revision,
            });
        }
        Ok(matches)
    }
}

fn index_day(db: &Connection, day: &str, source: &str) -> Result<()> {
    let mut parents = Vec::<(usize, &str)>::new();
    let mut root = 0;
    let mut fence = None;
    let mut insert = db.prepare(
        "INSERT INTO blocks(day,line,root,depth,done,scheduled,due) VALUES(?,?,?,?,?,?,?)",
    )?;
    let mut search = db.prepare("INSERT INTO search(rowid,body,context,day) VALUES(?,?,?,?)")?;
    for (line, raw) in source.lines().enumerate() {
        let trimmed = raw.trim_start();
        if let Some(marker) = fence {
            if trimmed.starts_with(marker) {
                fence = None;
            }
            continue;
        }
        if let Some(marker) = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m)) {
            fence = Some(marker);
            continue;
        }
        let Some(text) = trimmed.strip_prefix("- ") else {
            continue;
        };
        let indent = raw.len() - trimmed.len();
        while parents.last().is_some_and(|(n, _)| *n >= indent) {
            parents.pop();
        }
        if parents.is_empty() {
            root = line;
        }
        let context = parents
            .iter()
            .map(|(_, t)| *t)
            .collect::<Vec<_>>()
            .join(" › ");
        let (done, title) = task(text);
        let scheduled = date_in(title, "scheduled::").map(|d| d.to_string());
        let due = date_in(title, "due::").map(|d| d.to_string());
        insert.execute(params![
            day,
            line,
            root,
            parents.len(),
            done,
            scheduled,
            due
        ])?;
        search.execute(params![db.last_insert_rowid(), text, context, day])?;
        parents.push((indent, title));
    }
    Ok(())
}
