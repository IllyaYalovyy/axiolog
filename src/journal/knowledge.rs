//! Derive classification and source-backed statements without rewriting notes.

use super::{Part, Row};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topic {
    pub name: String,
    pub records: usize,
    pub tasks: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub row: Row,
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fact,
    Decision,
}

impl Kind {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Fact => "Fact",
            Self::Decision => "Decision",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    /// One-based source line in the daily file.
    pub line: usize,
    pub anchor: Option<String>,
    pub draft_line: usize,
    pub kind: Kind,
    pub text: String,
}

fn tag_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '/' | '=')
}

fn name(text: &str) -> Option<String> {
    let tag = text.strip_prefix('#')?.trim_end_matches('/');
    if !tag.starts_with(char::is_alphabetic)
        || !tag.chars().all(tag_char)
        || tag.matches('=').count() > 1
        || tag.split(['/', '=']).any(str::is_empty)
    {
        return None;
    }
    Some(tag.to_lowercase())
}

pub(super) fn ancestors(labels: &[String]) -> BTreeSet<&str> {
    let mut result = BTreeSet::new();
    for label in labels {
        result.insert(label.as_str());
        for (i, _) in label.match_indices(['/', '=']) {
            result.insert(&label[..i]);
        }
    }
    result
}

pub(super) fn profile_name(row: &Row) -> Option<String> {
    name(row.section.as_ref()?.heading.strip_prefix("Tag: ")?.trim())
}

/// Extract labels from prose, excluding inline code and URL fragments.
#[must_use]
pub fn tags(text: &str) -> Vec<String> {
    let mut out = BTreeSet::new();
    for line in text.lines() {
        let mut ticks = 0;
        let mut chars = line.char_indices().peekable();
        while let Some((offset, ch)) = chars.next() {
            if ch == '`' {
                let mut n = 1;
                while chars.next_if(|(_, c)| *c == '`').is_some() {
                    n += 1;
                }
                if ticks == 0 {
                    ticks = n;
                } else if ticks == n {
                    ticks = 0;
                }
            } else if ch == '#'
                && ticks == 0
                && (offset == 0 || line[..offset].ends_with(char::is_whitespace))
            {
                let rest = &line[offset + 1..];
                let end = rest.find(|c| !tag_char(c)).unwrap_or(rest.len());
                if let Some(tag) = name(&line[offset..offset + 1 + end]) {
                    out.insert(tag);
                }
            }
        }
    }
    out.into_iter().collect()
}

/// Label filters, including unprefixed key=value shorthand in searches.
#[must_use]
pub fn search_tags(input: &str) -> Vec<String> {
    query(input).1
}

pub(super) fn query(input: &str) -> (String, Vec<String>, bool) {
    let mut labels = Vec::new();
    let mut words = Vec::new();
    let mut untagged = false;
    for word in input.split_whitespace() {
        if word == "tag:none" {
            untagged = true;
        } else if let Some(tag) = filter_name(word) {
            if !labels.contains(&tag) {
                labels.push(tag);
            }
        } else {
            words.push(word);
        }
    }
    (words.join(" "), labels, untagged)
}

pub(super) fn filter_name(word: &str) -> Option<String> {
    let word = word.strip_prefix("tag:").unwrap_or(word);
    if !word.starts_with('#') && word.contains('=') {
        name(&format!("#{word}"))
    } else {
        name(word)
    }
}

/// An explicit prefix wins over the surrounding subsection.
fn statement(line: &str, default: Option<Kind>, number: usize) -> Option<Statement> {
    let mut text = line.trim();
    let mut kind = default;
    if let Some((prefix, rest)) = text.split_once(':') {
        let label = prefix.trim_matches(['*', '_', ' ']).to_ascii_lowercase();
        if matches!(label.as_str(), "fact" | "decision") {
            kind = Some(if label == "fact" {
                Kind::Fact
            } else {
                Kind::Decision
            });
            let marker = prefix.len() - prefix.trim_start_matches(['*', '_']).len();
            text = rest.strip_prefix(&prefix[..marker]).unwrap_or(rest).trim();
        }
    }
    let mut anchor = None;
    if let Some((body, id)) = text.rsplit_once(" ^")
        && super::graph::identifier(id)
    {
        text = body.trim_end();
        anchor = Some(id.to_ascii_lowercase());
    }
    if text.split_whitespace().all(|s| name(s).is_some()) {
        return None;
    }
    Some(Statement {
        line: number + 1,
        draft_line: 0,
        anchor,
        kind: kind?,
        text: text.into(),
    })
}

pub(super) fn bullet(row: &mut Row) {
    row.tags = tags(&format!("{} {}", row.context, row.title()));
    if row.done.is_none()
        && let Some(item) = statement(row.title(), None, row.line)
    {
        row.facts.push(item);
    }
}

fn heading_kind(heading: &str) -> Option<Kind> {
    match heading.trim().to_ascii_lowercase().as_str() {
        "fact" | "facts" => Some(Kind::Fact),
        "decision" | "decisions" => Some(Kind::Decision),
        _ => None,
    }
}

/// Collect source locations while the Markdown parser still knows the raw lines.
pub(super) struct Extract {
    pub facts: Vec<Statement>,
    pub prose: String,
    labels: BTreeSet<String>,
    scopes: Vec<(usize, Kind)>,
    first: usize,
    prefix: usize,
}
impl Extract {
    pub fn new(title: &str, first: usize) -> Self {
        Self {
            facts: Vec::new(),
            prose: title.to_owned(),
            labels: BTreeSet::from_iter(tags(title)),
            scopes: heading_kind(title).map(|k| (2, k)).into_iter().collect(),
            first,
            prefix: if title.is_empty() { 0 } else { 2 },
        }
    }

    pub fn heading(&mut self, level: usize, title: &str) {
        self.scopes.retain(|(depth, _)| *depth < level);
        if let Some(kind) = heading_kind(title) {
            self.scopes.push((level, kind));
        }
        self.labels.extend(tags(title));
        self.prose.push('\n');
        self.prose.push_str(title);
    }

    pub fn line(&mut self, text: &str, number: usize) {
        self.labels.extend(tags(text));
        let kind = self.scopes.last().map(|(_, kind)| *kind);
        if let Some(mut item) = statement(text, kind, number) {
            item.draft_line = number - self.first + self.prefix;
            self.facts.push(item);
        } else {
            self.prose.push('\n');
            self.prose.push_str(text);
        }
    }

    pub fn inherit(&self, parts: &mut [Part], rows: &mut BTreeMap<usize, Row>) -> Vec<String> {
        let labels = &self.labels;
        for part in parts {
            if let Part::Task(row) = part {
                row.tags.extend(labels.iter().cloned());
                row.tags.sort();
                row.tags.dedup();
                rows.insert(row.line, row.clone());
            }
        }
        labels.iter().cloned().collect()
    }
}
