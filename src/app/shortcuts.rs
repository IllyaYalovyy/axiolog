//! Session-local shortcuts contain stable Markdown targets or repeatable queries.
use super::{Action, Book, CommandContext, Filter, Model, SessionState, graph};
use axiolog::{Journal, Period, Report, Row};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Target {
    Section(NaiveDate, String),
    View(Filter, String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shortcut {
    pub name: String,
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Name(Shortcut),
    Rename(String),
    Save,
    Cancel,
    Forget(usize),
    Open(Target),
}

/// A single-section replacement preserves the header line but may change its anchor.
pub(super) fn retarget(journal: &Journal, row: &Row) -> Option<(Target, Target)> {
    let before = &row.section.as_ref()?.anchor;
    let after = &journal.section_at(row.day, row.line)?.anchor;
    (before != after).then(|| {
        (
            Target::Section(row.day, before.clone()),
            Target::Section(row.day, after.clone()),
        )
    })
}

impl Model {
    pub fn pin_view(&self, label: &str) -> Option<Shortcut> {
        if matches!(self.filter, Filter::Day(_))
            || (self.filter == Filter::Graph && self.graph.focus.is_some())
        {
            return None;
        }
        let query = self.query.trim().to_owned();
        let name = match self.filter {
            Filter::Report(kind, period) => {
                let what = match kind {
                    Report::Worked => "In progress",
                    Report::Completed => "Completed",
                    Report::Planned => "Planned",
                };
                let when = match period {
                    Period::Month(-1) => "last month".to_owned(),
                    Period::Month(0) => "this month".to_owned(),
                    Period::Quarter(0) => "this quarter".to_owned(),
                    Period::Quarter(1) => "next quarter".to_owned(),
                    Period::Month(n) => format!("month {n:+}"),
                    Period::Quarter(n) => format!("quarter {n:+}"),
                };
                format!("{what} · {when}")
            }
            _ if !query.is_empty() => query.clone(),
            _ => label.to_owned(),
        };
        Some(Shortcut {
            name,
            target: Target::View(self.filter, query),
        })
    }

    fn finish_pin(&mut self) {
        self.naming = None;
        self.focus = (
            self.focus.0 + 1,
            self.filter.knowledge() || matches!(self.filter, Filter::Report(..)),
        );
    }

    pub(super) fn shortcut(&mut self, cmd: &Command) -> Option<Action> {
        match cmd {
            Command::Name(pin) => {
                let current = self
                    .shortcuts
                    .iter()
                    .find(|p| p.target == pin.target)
                    .unwrap_or(pin);
                self.naming = Some(current.clone());
                self.focus.0 += 1;
            }
            Command::Rename(name) => self.naming.as_mut()?.name.clone_from(name),
            Command::Save => {
                let pin = self.naming.as_mut()?;
                pin.name = pin.name.trim().to_owned();
                if pin.name.is_empty() {
                    return None;
                }
                if let Some(current) = self.shortcuts.iter_mut().find(|p| p.target == pin.target) {
                    current.name.clone_from(&pin.name);
                } else {
                    self.shortcuts.push(pin.clone());
                }
                self.finish_pin();
            }
            Command::Forget(index) => {
                if *index < self.shortcuts.len() {
                    self.shortcuts.remove(*index);
                }
            }
            Command::Cancel => self.finish_pin(),
            Command::Open(target) => {
                self.naming = None;
                self.graph = graph::Explorer::default();
                self.query.clear();
                match target {
                    Target::Section(day, anchor) => {
                        self.browse(Filter::Day(*day));
                        return Some(Action::Follow(*day, anchor.clone()));
                    }
                    Target::View(filter, query) => {
                        self.query.clone_from(query);
                        self.browse(*filter);
                        return Some(Action::Read);
                    }
                }
            }
        }
        None
    }
}

impl SessionState for Book {
    fn save(&self) -> Value {
        let m = self.state.borrow();
        let view = match m.filter {
            Filter::Open => "open",
            Filter::Active => "active",
            Filter::Today => "today",
            Filter::Upcoming => "upcoming",
            Filter::Overdue => "overdue",
            Filter::Done => "done",
            _ => "journal",
        };
        json!({"view":view,"shortcuts":m.shortcuts})
    }

    fn restore(&self, saved: &Value, reopen: bool, _: &mut CommandContext<'_>) {
        let mut m = self.state.borrow_mut();
        if let Some(list) = saved["shortcuts"].as_array() {
            m.shortcuts = list
                .iter()
                .filter_map(|s| serde_json::from_value(s.clone()).ok())
                .collect();
        }
        if reopen {
            // The original session format stored the view as a bare string.
            m.filter = match saved.as_str().or_else(|| saved["view"].as_str()) {
                Some("open") => Filter::Open,
                Some("active") => Filter::Active,
                Some("today") => Filter::Today,
                Some("upcoming") => Filter::Upcoming,
                Some("overdue") => Filter::Overdue,
                Some("done") => Filter::Done,
                _ => Filter::Journal,
            };
        }
    }
}
