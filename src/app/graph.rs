//! Navigation is transient. Keep only the current page and previous search positions.
use super::{Action, Filter, Journal, Model, Result, Row};
use axiolog::{GraphHit, GraphNode};
use std::rc::Rc;

pub const PAGE: usize = 24;

#[derive(Debug, Clone, PartialEq)]
pub enum Navigate {
    Inspect(Row, usize),
    Position(Option<i64>, usize),
    Visit(i64),
    Back,
    All,
    Offset(usize),
    Kind(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub selected: Option<GraphNode>,
    pub source: Option<Row>,
    pub links: Vec<GraphHit>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Explorer {
    pub focus: Option<i64>,
    pub offset: usize,
    pub page: Rc<Page>,
    history: Vec<(Option<i64>, String, usize)>,
}

impl Page {
    pub(super) fn load(
        journal: &Journal,
        focus: Option<i64>,
        query: &str,
        offset: usize,
    ) -> Result<Self> {
        Ok(Self {
            selected: focus.map(|id| journal.graph_node(id)).transpose()?,
            source: focus
                .map(|id| journal.graph_source(id))
                .transpose()?
                .flatten(),
            links: journal.graph(focus, query, offset, PAGE + 1)?,
        })
    }
}

impl Model {
    pub(super) fn navigate(&mut self, nav: &Navigate) -> Action {
        let mut action = Action::Read;
        let state = &mut self.graph;
        match nav {
            Navigate::Position(focus, offset) => {
                state.focus = *focus;
                state.offset = *offset;
            }
            Navigate::Visit(id) => {
                state
                    .history
                    .push((state.focus, std::mem::take(&mut self.query), state.offset));
                state.offset = 0;
                state.focus = Some(*id);
            }
            Navigate::Inspect(row, line) => {
                self.query.clear();
                *state = Explorer::default();
                action = Action::Inspect(row.clone(), *line);
            }
            Navigate::Back => {
                (state.focus, self.query, state.offset) = state.history.pop().unwrap_or_default();
            }
            Navigate::All => {
                self.query.clear();
                *state = Explorer::default();
            }
            Navigate::Offset(offset) => state.offset = *offset,
            Navigate::Kind(token) => {
                let mut terms = self
                    .query
                    .split_whitespace()
                    .filter(|s| !s.starts_with("type:"))
                    .collect::<Vec<_>>();
                if !token.is_empty() {
                    terms.push(token);
                }
                self.query = terms.join(" ");
                state.offset = 0;
            }
        }
        self.browse(Filter::Graph);
        action
    }

    pub(super) fn add_anchor(&mut self, row: &Row, line: usize) {
        let Some(fact) = row
            .facts
            .iter()
            .find(|s| s.line == line && s.anchor.is_none())
        else {
            return;
        };
        if !self.begin(row, false) {
            return;
        }
        let start = row
            .text
            .split_inclusive('\n')
            .take(fact.draft_line)
            .map(str::len)
            .sum::<usize>();
        let Some(text) = row.text[start..].lines().next() else {
            return;
        };
        let end = start + text.trim_end().len();
        let suffix = format!(" ^s-{}-{line}", row.day);
        self.draft.insert_str(end, &suffix);
        self.selection = Some(end + 2..end + suffix.len());
    }
}
