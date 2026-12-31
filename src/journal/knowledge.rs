//! Derive classification and source-backed statements without rewriting notes.

use super::{Part, Row};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topic {
    pub name: String,
    pub records: usize,
    pub tasks: usize,
}

fn tag_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '/')
}

fn name(text: &str) -> Option<String> {
    let tag = text.strip_prefix('#')?.trim_end_matches('/');
    (tag.starts_with(char::is_alphabetic) && tag.chars().all(tag_char)).then(|| tag.to_lowercase())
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

pub(super) fn query(input: &str) -> (String, Vec<String>, bool) {
    let mut labels = Vec::new();
    let mut words = Vec::new();
    let mut untagged = false;
    for word in input.split_whitespace() {
        if word == "tag:none" {
            untagged = true;
        } else if let Some(tag) = name(word.strip_prefix("tag:").unwrap_or(word)) {
            labels.push(tag);
        } else {
            words.push(word);
        }
    }
    (words.join(" "), labels, untagged)
}

fn statement(line: &str) -> bool {
    line.split_once(':').is_some_and(|(kind, rest)| {
        matches!(
            kind.trim_matches(['*', '_', ' '])
                .to_ascii_lowercase()
                .as_str(),
            "fact" | "decision"
        ) && !rest.trim_matches(['*', '_', ' ']).is_empty()
    })
}

pub(super) fn bullet(row: &mut Row) {
    row.tags = tags(&format!("{} {}", row.context, row.title()));
    if row.done.is_none() && statement(row.title()) {
        row.facts.push(row.title().to_owned());
    }
}

pub(super) fn classify(
    title: &str,
    parts: &mut [Part],
    rows: &mut BTreeMap<usize, Row>,
) -> (Vec<String>, Vec<String>) {
    let mut labels = BTreeSet::from_iter(tags(title));
    let mut facts = Vec::new();
    let mut extract = false;
    for part in parts.iter() {
        match part {
            Part::Heading(_, text) => {
                extract = matches!(
                    text.trim().to_ascii_lowercase().as_str(),
                    "fact" | "facts" | "decision" | "decisions"
                );
            }
            Part::Prose(text) | Part::Bullet(_, text) => {
                for line in text.lines() {
                    if statement(line)
                        || (extract && !line.split_whitespace().all(|s| name(s).is_some()))
                    {
                        facts.push(line.to_owned());
                    }
                }
            }
            _ => continue,
        }
        if let Part::Prose(text) | Part::Heading(_, text) | Part::Bullet(_, text) = part {
            labels.extend(tags(text));
        }
    }
    for part in parts {
        if let Part::Task(row) = part {
            row.tags.extend(labels.iter().cloned());
            row.tags.sort();
            row.tags.dedup();
            rows.insert(row.line, row.clone());
        }
    }
    (labels.into_iter().collect(), facts)
}
