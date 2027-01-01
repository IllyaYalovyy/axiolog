//! Calendar reports use recorded activity, independent of the note date.
use super::{Filter, Journal, Row};
use anyhow::{Context as _, Result, ensure};
use chrono::{Datelike as _, NaiveDate};
use rusqlite::{Connection, params};
use std::fmt::Write as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Report {
    Worked,
    Completed,
    Planned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Period {
    Month(i16),
    Quarter(i16),
}

impl Period {
    /// Inclusive dates relative to the local calendar.
    #[must_use]
    pub fn bounds(self, today: NaiveDate) -> (NaiveDate, NaiveDate) {
        let (width, offset) = match self {
            Self::Month(n) => (1, i32::from(n)),
            Self::Quarter(n) => (3, i32::from(n)),
        };
        let month = today.year() * 12 + today.month0().cast_signed();
        let start = (month.div_euclid(width) + offset) * width;
        let first = |m: i32| {
            NaiveDate::from_ymd_opt(m.div_euclid(12), m.rem_euclid(12).cast_unsigned() + 1, 1)
        };
        (
            first(start).unwrap_or(NaiveDate::MIN),
            first(start + width)
                .and_then(|d| d.pred_opt())
                .unwrap_or(NaiveDate::MAX),
        )
    }

    #[must_use]
    pub fn shift(self, delta: i16) -> Self {
        match self {
            Self::Month(n) => Self::Month(n.saturating_add(delta)),
            Self::Quarter(n) => Self::Quarter(n.saturating_add(delta)),
        }
    }
}

#[derive(Default)]
struct History {
    active: Option<NaiveDate>,
    worked: Vec<(NaiveDate, NaiveDate)>,
    completed: Vec<NaiveDate>,
}

fn events(text: &str) -> impl Iterator<Item = (&str, NaiveDate)> {
    let mut words = text.split_whitespace().peekable();
    std::iter::from_fn(move || {
        while let Some(key) = words.next() {
            if matches!(key, "started::" | "paused::" | "completed::" | "reopened::")
                && let Some(date) = words.peek().and_then(|d| d.parse().ok())
            {
                words.next();
                return Some((key, date));
            }
        }
        None
    })
}

impl Row {
    fn history(&self) -> History {
        let mut history = History::default();
        for (key, date) in events(self.title()) {
            if key == "started::" {
                history.active.get_or_insert(date);
                continue;
            }
            if let Some(start) = history.active.take()
                && start <= date
            {
                history.worked.push((start, date));
            }
            if key == "completed::" {
                history.completed.push(date);
            }
        }
        if self.done != Some(false) {
            history.active = None;
        }
        history
    }

    #[must_use]
    pub fn started(&self) -> Option<NaiveDate> {
        self.history().active
    }

    /// Keep the raw activity trail available in the Markdown editor.
    #[must_use]
    pub fn task_title(&self) -> String {
        let mut title = self.title().to_owned();
        if self.done.is_some() {
            for (key, date) in events(self.title()) {
                title = title.replacen(&format!(" {key} {date}"), "", 1);
            }
        }
        title
    }

    /// All matching dates for a single result, clipped to the report window.
    #[must_use]
    pub fn activity(
        &self,
        kind: Report,
        period: Period,
        today: NaiveDate,
    ) -> Vec<(NaiveDate, NaiveDate)> {
        let (from, to) = period.bounds(today);
        let mut history = self.history();
        if let Some(start) = history.active {
            history.worked.push((start, today));
        }
        let spans = match kind {
            Report::Worked => history.worked,
            Report::Completed => history.completed.into_iter().map(|d| (d, d)).collect(),
            Report::Planned => self
                .scheduled
                .filter(|_| self.done == Some(false))
                .into_iter()
                .map(|d| (d, d))
                .collect(),
        };
        spans
            .into_iter()
            .filter_map(|(a, b)| {
                let span = (a.max(from), b.min(to));
                (span.0 <= span.1).then_some(span)
            })
            .collect()
    }
}

impl Journal {
    /// Starts or pauses an open task on the specified day.
    ///
    /// # Errors
    /// Rejects completed tasks, stale edits and failed writes.
    pub fn progress(&mut self, row: &Row, day: NaiveDate) -> Result<()> {
        ensure!(
            row.done == Some(false),
            "Only an open task can be started or paused."
        );
        let key = if row.started().is_some() {
            "paused"
        } else {
            "started"
        };
        self.update(row, &format!("{} {key}:: {day}", row.text), false)
    }

    /// Records a completion or reopening on the specified day.
    ///
    /// # Errors
    /// Rejects non-tasks and propagates edit failures.
    pub fn toggle_on(&mut self, row: &Row, day: NaiveDate) -> Result<()> {
        let (marker, key) = if row.done.context("Not a task")? {
            ("[ ]", "reopened")
        } else {
            ("[x]", "completed")
        };
        self.update(
            row,
            &format!("{marker} {} {key}:: {day}", row.title()),
            false,
        )
    }
}

pub(super) fn index(db: &Connection, block: i64, row: &Row) -> Result<()> {
    if row.done.is_none() {
        return Ok(());
    }
    let h = row.history();
    let mut insert = db.prepare_cached("INSERT INTO activity VALUES(?,?,?,?)")?;
    let mut add = |kind: &str, start: NaiveDate, end: Option<NaiveDate>| {
        insert.execute(params![
            block,
            kind,
            start.to_string(),
            end.map(|d| d.to_string())
        ])
    };
    for (a, b) in h.worked {
        add("worked", a, Some(b))?;
    }
    if let Some(a) = h.active {
        add("worked", a, None)?;
    }
    for d in h.completed {
        add("completed", d, Some(d))?;
    }
    if let Some(d) = row.scheduled
        && row.done == Some(false)
    {
        add("planned", d, Some(d))?;
    }
    Ok(())
}

// Dates and kind are derived entirely from calendar types and closed enums.
pub(super) fn join(filter: Filter, today: NaiveDate) -> String {
    let (kind, predicate) = match filter {
        Filter::Active => ("worked", format!("stop IS NULL AND start<='{today}'")),
        Filter::Report(report, period) => {
            let (a, b) = period.bounds(today);
            let kind = match report {
                Report::Worked => "worked",
                Report::Completed => "completed",
                Report::Planned => "planned",
            };
            (
                kind,
                format!(
                    "start<='{b}' AND coalesce(stop,'{today}')>='{a}' AND (stop IS NOT NULL OR start<='{today}')"
                ),
            )
        }
        _ => return String::new(),
    };
    format!(
        "JOIN (SELECT block,min(start) stamp FROM activity WHERE kind='{kind}' AND {predicate} GROUP BY block) activity_hits ON activity_hits.block=b.id"
    )
}

/// Stamp unambiguous checkbox flips made in a whole-section Markdown edit.
/// Parsing both sets of tasks keeps fenced examples and unrelated lines intact.
pub(super) fn stamp_edits(row: &Row, replacement: &mut String, day: NaiveDate) {
    use super::{Part, sections};
    use std::collections::BTreeMap;
    let Some(section) = &row.section else {
        return;
    };
    let mut old = BTreeMap::new();
    for part in &section.parts {
        if let Part::Task(task) = part {
            old.entry(task.title())
                .and_modify(|state| *state = None)
                .or_insert(task.done);
        }
    }
    if old.is_empty() {
        return;
    }
    let parsed = sections::parse(row.day, replacement, 0);
    let mut new = BTreeMap::new();
    for task in parsed.values().filter(|t| t.done.is_some()) {
        new.entry(task.title())
            .and_modify(|v| *v = None)
            .or_insert(Some(task));
    }
    let mut changes = BTreeMap::new();
    for (title, task) in new {
        if let Some(task) = task
            && let Some(Some(was_done)) = old.get(title)
            && task.done != Some(*was_done)
        {
            changes.insert(task.line, if *was_done { "reopened" } else { "completed" });
        }
    }
    if !changes.is_empty() {
        let mut result = String::new();
        for (index, line) in replacement.split_inclusive('\n').enumerate() {
            if let Some(key) = changes.get(&index) {
                let end = line.trim_end_matches(['\n', '\r']).len();
                result.push_str(&line[..end]);
                let _ = write!(result, " {key}:: {day}");
                result.push_str(&line[end..]);
            } else {
                result.push_str(line);
            }
        }
        *replacement = result;
    }
}
