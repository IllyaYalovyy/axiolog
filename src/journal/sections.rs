//! Level-two headings delimit entries. Fenced lines are literal, including
//! examples of journal headings and checkboxes.

use anyhow::{Result, ensure};
use chrono::{NaiveDate, NaiveTime};
use std::{collections::BTreeMap, fmt::Write as _, sync::Arc};

use super::{CheckItem, CodeBlock, Row, checklists, date_in, knowledge, task};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub time: String,
    pub heading: String,
    pub parts: Vec<Part>,
    pub checklist: bool,
    pub(super) end: usize,
    pub(super) prose: String,
    pub anchor: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    Prose(String),
    Continuation {
        label: String,
        day: NaiveDate,
        anchor: String,
    },
    Heading(usize, String),
    Bullet(usize, String),
    Code(CodeBlock),
    Task(Row),
    Item(CheckItem),
}

impl Part {
    fn paragraph(text: String) -> Self {
        if let Some((label, target)) = text
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(')'))
            .and_then(|s| s.split_once("]("))
            && label.starts_with("Continued from ")
            && !text.contains('\n')
            && let Some((date, anchor)) = target.split_once(".md#")
            && let Ok(day) = date.parse()
        {
            return Self::Continuation {
                label: label.into(),
                day,
                anchor: anchor.into(),
            };
        }
        Self::Prose(text)
    }
}

impl Section {
    /// Recognize a checklist in the editor using the journal's fence rules.
    #[must_use]
    pub fn checklist_draft(draft: &str) -> bool {
        let first = draft.lines().next().unwrap_or_default();
        let heading = first
            .strip_prefix("## ")
            .or_else(|| first.strip_prefix("# "))
            .unwrap_or_default();
        let mut fence = Fence::default();
        checklists::marked(heading, draft.lines().filter(|line| !fence.literal(line)))
    }

    /// Preview conversion of plain Markdown lists in the editor. Fenced examples,
    /// paragraphs, indentation and existing checkboxes are left alone.
    #[must_use]
    pub fn with_checkboxes(draft: &str) -> Option<String> {
        let mut fence = Fence::default();
        let mut result = String::new();
        let mut changed = false;
        for line in draft.split_inclusive('\n') {
            let text = line.trim_start();
            if !fence.literal(line)
                && let Some(body) = plain_item(text)
            {
                result.push_str(&line[..line.len() - text.len()]);
                result.push_str("- [ ] ");
                result.push_str(body);
                changed = true;
            } else {
                result.push_str(line);
            }
        }
        changed.then_some(result)
    }

    /// Markdown for a new entry pointing back to this heading.
    #[must_use]
    pub fn continuation(&self, day: NaiveDate) -> String {
        let mut draft = with_heading(&self.heading, "");
        let label = if self.time.is_empty() {
            &self.heading
        } else {
            &self.time
        };
        let _ = write!(
            draft,
            "[Continued from {day} {label}]({day}.md#{})\n\n",
            self.anchor
        );
        draft
    }
}

fn plain_item(line: &str) -> Option<&str> {
    let (prefix, body) = line.split_once(' ')?;
    let numbered = prefix
        .strip_suffix('.')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    if !(numbered || matches!(prefix, "-" | "*" | "+"))
        || body.trim().is_empty()
        || task(body).0.is_some()
        || matches!(body.trim(), "[ ]" | "[x]" | "[X]")
    {
        return None;
    }
    Some(body)
}

#[derive(Default)]
struct Fence(Option<(char, usize)>);

impl Fence {
    fn literal(&mut self, line: &str) -> bool {
        let line = line.trim_start();
        if let Some((ch, n)) = self.0 {
            let rest = line.trim_start_matches(ch);
            if line.len() - rest.len() >= n && rest.trim().is_empty() {
                self.0 = None;
            }
            return true;
        }
        if let Some(ch @ ('`' | '~')) = line.chars().next() {
            let n = line.len() - line.trim_start_matches(ch).len();
            if n >= 3 {
                self.0 = Some((ch, n));
                return true;
            }
        }
        false
    }
}

pub(super) fn check_append(source: &str) -> Result<()> {
    let mut fence = Fence::default();
    for line in source.lines() {
        fence.literal(line);
    }
    ensure!(
        fence.0.is_none(),
        "Close the unfinished code fence in the journal before adding an entry."
    );
    Ok(())
}

fn with_heading(heading: &str, body: &str) -> String {
    if heading.is_empty() {
        body.to_owned()
    } else {
        format!("## {heading}\n\n{body}")
    }
}

pub(super) fn serialize(time: &str, draft: &str, newline: &str) -> Result<String> {
    let draft = draft.trim_matches(['\n', '\r']);
    let (first, rest) = draft.split_once('\n').unwrap_or((draft, ""));
    let (title, body) = if let Some(name) = first
        .strip_prefix("## ")
        .or_else(|| first.strip_prefix("# "))
    {
        (name.trim(), rest.trim_start_matches(['\n', '\r']))
    } else {
        ("", draft)
    };
    ensure!(
        !body.trim().is_empty() || !title.is_empty(),
        "Write a title or a paragraph first."
    );
    let mut fence = Fence::default();
    for line in body.lines() {
        ensure!(
            fence.literal(line) || !line.starts_with("## "),
            "Use ### for a subsection. Save before starting another section."
        );
    }
    ensure!(fence.0.is_none(), "Close the code fence before saving.");
    let header = match (time.is_empty(), title.is_empty()) {
        (false, false) => format!("{time} — {title}"),
        (false, true) => time.to_owned(),
        (true, false) => title.to_owned(),
        (true, true) => anyhow::bail!("Keep a title for this untimed section."),
    };
    let body = body.lines().collect::<Vec<_>>().join(newline);
    let prefix = if task(&body).0.is_some() { "- " } else { "" };
    Ok(format!("## {header}{newline}{newline}{prefix}{body}")
        .trim_end_matches(['\r', '\n'])
        .to_owned())
}

fn heading(text: &str) -> (&str, &str) {
    let (time, name) = text.split_once(" — ").unwrap_or((text, ""));
    if NaiveTime::parse_from_str(time, "%H:%M").is_ok() {
        (time, name)
    } else {
        ("", text)
    }
}

struct Line<'a> {
    number: usize,
    offset: usize,
    text: &'a str,
    literal: bool,
    closed: bool,
}

pub(super) fn parse(day: NaiveDate, source: &str, revision: u64) -> BTreeMap<usize, Row> {
    let mut rows = BTreeMap::new();
    let mut starts = Vec::new();
    let mut fence = Fence::default();
    let mut offset = 0;
    let mut lines = Vec::new();
    for (number, raw) in source.split_inclusive('\n').enumerate() {
        let text = raw.trim_end_matches(['\r', '\n']);
        let literal = fence.literal(text);
        if !literal && text.starts_with("## ") {
            starts.push(number);
        }
        lines.push(Line {
            number,
            offset,
            text,
            literal,
            closed: literal && fence.0.is_none(),
        });
        offset += raw.len();
    }
    let first = starts.first().copied().unwrap_or(lines.len());
    let mut outline = Outline::default();
    for line in &lines[..first] {
        if !line.literal
            && let Some(row) = outline.bullet(day, revision, line, "")
        {
            rows.insert(line.number, row);
        }
    }
    let mut anchors = BTreeMap::<String, usize>::new();
    starts.push(lines.len());
    for pair in starts.windows(2) {
        let start = pair[0];
        let end = pair[1];
        let header = lines[start].text[3..].trim();
        let (time, title) = heading(header);
        let mut anchor = header
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
            .collect::<String>()
            .replace(' ', "-");
        let count = anchors.entry(anchor.clone()).or_default();
        if *count > 0 {
            let _ = write!(anchor, "-{count}");
        }
        *count += 1;
        let body = &lines[start + 1..end];
        let text = body.iter().map(|l| l.text).collect::<Vec<_>>().join("\n");
        let text = with_heading(title, text.trim_matches('\n'));
        let stop = lines.get(end).map_or(source.len(), |l| l.offset);
        let first_text = body
            .iter()
            .find(|l| !l.text.is_empty())
            .map_or(start, |l| l.number);
        let mut extract = knowledge::Extract::new(title, first_text);
        let checklist =
            checklists::marked(title, body.iter().filter(|l| !l.literal).map(|l| l.text));
        let mut content = parts(day, revision, body, title, checklist, &mut extract);
        let tags = extract.inherit(&mut content, &mut rows);
        let facts = extract.facts;
        let section = Section {
            time: time.to_owned(),
            heading: title.to_owned(),
            anchor,
            end: source[..stop].trim_end_matches(['\n', '\r']).len(),
            parts: content,
            checklist,
            prose: extract.prose,
        };
        rows.insert(
            start,
            Row {
                day,
                line: start,
                depth: 0,
                text,
                context: String::new(),
                tags,
                facts,
                done: None,
                scheduled: None,
                due: None,
                revision,
                section: Some(Arc::new(section)),
            },
        );
    }
    rows
}

#[derive(Default)]
struct Outline<'a>(Vec<(usize, &'a str)>);

impl<'a> Outline<'a> {
    fn bullet(
        &mut self,
        day: NaiveDate,
        revision: u64,
        line: &Line<'a>,
        context: &str,
    ) -> Option<Row> {
        let trimmed = line.text.trim_start();
        let text = trimmed.strip_prefix("- ")?;
        let indent = line.text.len() - trimmed.len();
        while self.0.last().is_some_and(|(n, _)| *n >= indent) {
            self.0.pop();
        }
        let context = std::iter::once(context)
            .chain(self.0.iter().map(|(_, t)| *t))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" › ");
        let (done, title) = task(text);
        let depth = self.0.len();
        self.0.push((indent, title));
        let mut row = Row {
            day,
            line: line.number,
            depth,
            text: text.to_owned(),
            context,
            done,
            scheduled: date_in(title, "scheduled::"),
            due: date_in(title, "due::"),
            revision,
            section: None,
            tags: vec![],
            facts: vec![],
        };
        knowledge::bullet(&mut row);
        Some(row)
    }
}

fn parts(
    day: NaiveDate,
    revision: u64,
    lines: &[Line<'_>],
    title: &str,
    checklist: bool,
    extract: &mut knowledge::Extract,
) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut outline = Outline::default();
    let mut base = title.to_owned();
    let mut context = base.clone();
    let mut headings = Vec::<(usize, &str)>::new();
    let mut paragraph = String::new();
    let mut code = String::new();
    for line in lines {
        let text = line.text;

        let hashes = text.len() - text.trim_start_matches('#').len();
        let heading = (3..=6).contains(&hashes) && text[hashes..].starts_with(' ');
        let bullet = !line.literal && text.trim_start().starts_with("- ");
        if !paragraph.is_empty() && (line.literal || heading || bullet || text.trim().is_empty()) {
            parts.push(Part::paragraph(std::mem::take(&mut paragraph)));
        }
        if line.literal {
            if !code.is_empty() {
                code.push('\n');
            }
            code.push_str(text);
            if line.closed {
                parts.push(Part::Code(CodeBlock::parse(
                    std::mem::take(&mut code),
                    true,
                )));
            }
        } else if heading {
            let name = text[hashes..].trim();
            while headings.last().is_some_and(|(n, _)| *n >= hashes) {
                headings.pop();
            }
            headings.push((hashes, name));
            context = std::iter::once(base.as_str())
                .chain(headings.iter().map(|(_, h)| *h))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" › ");
            outline.0.clear();
            extract.heading(hashes, name);
            parts.push(Part::Heading(hashes, name.to_owned()));
        } else if let Some(row) = outline.bullet(day, revision, line, &context) {
            if let Some(checked) = row.done {
                if checklist {
                    extract.line(row.title(), line.number);
                    parts.push(Part::Item(CheckItem {
                        line: row.line,
                        depth: row.depth,
                        text: row.title().to_owned(),
                        checked,
                    }));
                } else {
                    parts.push(Part::Task(row));
                }
            } else {
                extract.line(&row.text, line.number);
                parts.push(Part::Bullet(row.depth, row.text));
            }
        } else if !text.trim().is_empty() {
            extract.line(text, line.number);
            if context.is_empty() {
                base = text.chars().take(120).collect();
                context.clone_from(&base);
            }
            if !text.starts_with(char::is_whitespace) {
                outline.0.clear();
            }
            if !paragraph.is_empty() {
                paragraph.push('\n');
            }
            paragraph.push_str(text);
        }
    }
    if !paragraph.is_empty() {
        parts.push(Part::paragraph(paragraph));
    }
    if !code.is_empty() {
        parts.push(Part::Code(CodeBlock::parse(code, false)));
    }
    parts
}
