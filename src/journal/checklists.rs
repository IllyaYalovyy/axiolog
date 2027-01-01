//! Reusable items belong to a section and never create task rows or activity.
use super::{Journal, Part, Row, Section, tags};
use anyhow::{Context, Result, ensure};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckItem {
    pub line: usize,
    pub depth: usize,
    pub text: String,
    pub checked: bool,
}

fn marker(name: &str) -> bool {
    ["checklist", "checklists", "check-list", "check-lists"]
        .iter()
        .any(|m| name.eq_ignore_ascii_case(m))
}

pub(super) fn marked<'a>(heading: &str, mut lines: impl Iterator<Item = &'a str>) -> bool {
    tags(heading).iter().any(|tag| marker(tag))
        || lines.any(|line| {
            let mut words = line.split_whitespace();
            words.clone().all(|word| word.starts_with('#'))
                && words.any(|word| word.strip_prefix('#').is_some_and(marker))
        })
}

impl Section {
    #[must_use]
    pub fn checklist_progress(&self) -> Option<(usize, usize)> {
        if !self.checklist {
            return None;
        }
        let mut total = 0;
        let mut checked = 0;
        for part in &self.parts {
            if let Part::Item(item) = part {
                total += 1;
                checked += usize::from(item.checked);
            }
        }
        Some((checked, total))
    }
}

impl Journal {
    /// Toggle an absolute item line, or reset every checked item in this section.
    ///
    /// # Errors
    /// Rejects stale rows, non-item lines, external changes and failed writes.
    pub fn update_checklist(&mut self, row: &Row, line: Option<usize>) -> Result<()> {
        let snapshot = self.files.get(&row.day).context("The day was removed")?;
        ensure!(
            snapshot.revision == row.revision,
            "This list changed. Reopen it before editing."
        );
        let section = snapshot
            .rows
            .get(&row.line)
            .and_then(|r| r.section.as_deref())
            .filter(|s| s.checklist)
            .context("Select a checklist first.")?;
        let mut edits = section
            .parts
            .iter()
            .filter_map(|part| {
                let Part::Item(item) = part else { return None };
                line.map_or(item.checked, |n| n == item.line)
                    .then_some(item)
            })
            .peekable();
        if edits.peek().is_none() {
            ensure!(line.is_none(), "Choose an item in this list.");
            return Ok(());
        }
        let mut source = String::with_capacity(snapshot.source.len());
        for (n, original) in snapshot.source.split_inclusive('\n').enumerate() {
            if let Some(item) = edits.next_if(|item| item.line == n) {
                // Only the ASCII mark in "- [ ] " changes, even for CRLF files.
                let offset = original.len() - original.trim_start().len() + 3;
                source.push_str(&original[..offset]);
                source.push(if item.checked { ' ' } else { 'x' });
                source.push_str(&original[offset + 1..]);
            } else {
                source.push_str(original);
            }
        }
        self.write(row.day, source)
    }
}
