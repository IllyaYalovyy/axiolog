//! Derived directed graph. Node numbers belong to one index generation.
//! Markdown anchors, never those numbers, carry references across edits.

use super::{Journal, Row, knowledge};
use anyhow::{Result, ensure};
use chrono::NaiveDate;
use rusqlite::{Connection, OptionalExtension, params};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphNode {
    pub id: i64,
    pub kind: String,
    pub title: String,
    pub anchor: Option<String>,
    pub conflicting: bool,
    pub day: Option<NaiveDate>,
    /// One-based source line. Shared nodes have no single source.
    pub line: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphHit {
    pub node: GraphNode,
    pub relation: String,
    /// True when the result points to the selected node.
    pub incoming: bool,
}

pub(super) fn init(db: &Connection) -> Result<()> {
    db.execute_batch(include_str!("graph.sql"))?;
    Ok(())
}

pub(super) fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn connect(db: &Connection, src: i64, verb: &str, dst: i64) -> Result<()> {
    db.prepare_cached("INSERT OR IGNORE INTO edges VALUES(?,?,?)")?
        .execute(params![src, verb, dst])?;
    Ok(())
}

fn symbol(db: &Connection, kind: &str, key: &str, title: &str) -> Result<i64> {
    let mut find = db.prepare_cached("SELECT id FROM nodes WHERE symbol=?")?;
    if let Some(id) = find.query_row([key], |r| r.get(0)).optional()? {
        return Ok(id);
    }
    db.prepare_cached("INSERT INTO nodes(kind,title,symbol) VALUES(?,?,?)")?
        .execute(params![kind, title, key])?;
    Ok(db.last_insert_rowid())
}

fn reference(db: &Connection, src: i64, raw: &str) -> Result<()> {
    let (verb, target) = raw
        .split_once("::")
        .map_or(("", raw), |(v, t)| (v.trim(), t.trim()));
    if target.is_empty()
        || target.contains(['[', ']', '`'])
        || (!verb.is_empty() && !identifier(verb))
    {
        return Ok(());
    }
    let (dst, default) = if let Some(id) = target.strip_prefix('^') {
        if !identifier(id) {
            return Ok(());
        }
        (
            symbol(db, "Missing", &target.to_ascii_lowercase(), target)?,
            "references",
        )
    } else {
        let label = target.split_whitespace().collect::<Vec<_>>().join(" ");
        (
            symbol(
                db,
                "Concept",
                &format!("[[{}]]", label.to_lowercase()),
                &label,
            )?,
            "mentions",
        )
    };
    connect(
        db,
        src,
        if verb.is_empty() { default } else { verb }
            .to_ascii_lowercase()
            .as_str(),
        dst,
    )
}

fn references(db: &Connection, src: i64, text: &str) -> Result<()> {
    if !text.contains("[[") {
        return Ok(());
    }
    for line in text.lines() {
        let mut rest = line;
        while let Some(i) = rest.find(['`', '[', '\\']) {
            rest = &rest[i..];
            if let Some(escaped) = rest.strip_prefix('\\') {
                rest = escaped
                    .get(escaped.chars().next().map_or(0, char::len_utf8)..)
                    .unwrap_or_default();
            } else if rest.starts_with('`') {
                let after = rest.trim_start_matches('`');
                let marker = &rest[..rest.len() - after.len()];
                let Some((_, suffix)) = after.split_once(marker) else {
                    break;
                };
                rest = suffix;
            } else if let Some(link) = rest.strip_prefix("[[") {
                let Some((target, suffix)) = link.split_once("]]") else {
                    break;
                };
                reference(db, src, target.trim())?;
                rest = suffix;
            } else {
                rest = &rest[1..];
            }
        }
    }
    Ok(())
}

fn add_node(
    db: &Connection,
    block: i64,
    kind: &str,
    title: &str,
    line: usize,
    anchor: Option<&str>,
    body: &str,
) -> Result<i64> {
    db.prepare_cached("INSERT INTO nodes(block,kind,title,line,anchor,body) VALUES(?,?,?,?,?,?)")?
        .execute(params![block, kind, title, line, anchor, body])?;
    let id = db.last_insert_rowid();
    references(db, id, body)?;
    Ok(id)
}

fn tagged(db: &Connection, src: i64, labels: &[String]) -> Result<()> {
    for label in labels {
        let key = format!("#{label}");
        let id = symbol(db, "Tag", &key, &key)?;
        connect(db, src, "tagged", id)?;
    }
    Ok(())
}

pub(super) fn index(db: &Connection, block: i64, row: &Row, parent: Option<i64>) -> Result<i64> {
    let kind = if row.done.is_some() { "Task" } else { "Record" };
    let display = row.task_title();
    let body = row.section.as_ref().map_or_else(
        || {
            if row.facts.is_empty() {
                display.as_str()
            } else {
                ""
            }
        },
        |s| s.prose.as_str(),
    );
    let title = row.section.as_ref().map_or_else(
        || display.as_str(),
        |s| {
            if s.heading.is_empty() {
                body.lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or(&s.time)
            } else {
                &s.heading
            }
        },
    );
    let id = add_node(db, block, kind, title, row.line + 1, None, body)?;
    if row.section.is_none()
        && let Some(parent) = parent
    {
        connect(db, parent, "contains", id)?;
    }
    tagged(db, id, &row.tags)?;
    for fact in &row.facts {
        // A symbol also tracks duplicate definitions before anyone cites them.
        if let Some(anchor) = &fact.anchor {
            let key = format!("^{anchor}");
            symbol(db, "Missing", &key, &key)?;
        }
        let claim = add_node(
            db,
            block,
            fact.kind.label(),
            &fact.text,
            fact.line,
            fact.anchor.as_deref(),
            "",
        )?;
        references(db, claim, &fact.text)?;
        connect(db, id, "contains", claim)?;
        tagged(db, claim, &row.tags)?;
    }
    Ok(id)
}

/// Reconcile only affected reference names and symbols left by the changed day.
pub(super) fn resolve(db: &Connection) -> Result<()> {
    db.execute_batch(
        "
        DELETE FROM nodes WHERE id IN (SELECT id FROM abandoned)
            AND symbol IS NOT NULL AND symbol NOT LIKE '^%'
            AND NOT EXISTS (SELECT 1 FROM edges WHERE dst=nodes.id);
        INSERT OR IGNORE INTO dirty SELECT symbol FROM nodes
            WHERE id IN (SELECT id FROM abandoned) AND symbol LIKE '^%';
        DELETE FROM abandoned;
        UPDATE nodes SET (redirect,kind) = (
            SELECT CASE WHEN count(*)=1 THEN min(def.id) END,
                   CASE WHEN count(*)>1 THEN 'Ambiguous' ELSE 'Missing' END
            FROM nodes def WHERE def.anchor=substr(nodes.symbol,2)
        ) WHERE symbol IN (SELECT key FROM dirty);
        DELETE FROM nodes WHERE symbol IN (SELECT key FROM dirty)
            AND kind='Missing' AND redirect IS NULL
            AND NOT EXISTS (SELECT 1 FROM edges WHERE dst=nodes.id);
        DELETE FROM dirty;",
    )?;
    Ok(())
}

const COLUMNS: &str = "n.id,n.kind,n.title,n.anchor,b.day,n.line,
    EXISTS(SELECT 1 FROM nodes dup WHERE dup.symbol='^'||n.anchor AND dup.kind='Ambiguous')";

fn node(r: &rusqlite::Row<'_>) -> rusqlite::Result<GraphNode> {
    Ok(GraphNode {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        anchor: r.get(3)?,
        day: r
            .get::<_, Option<String>>(4)?
            .and_then(|day| day.parse().ok()),
        line: r.get(5)?,
        conflicting: r.get(6)?,
    })
}

const NEIGHBORS: &str = "
    SELECT coalesce(dest.redirect,dest.id) id,e.verb,0 incoming
        FROM edges e JOIN nodes dest ON e.dst=dest.id WHERE e.src=?1
    UNION ALL SELECT src,verb,1 FROM edges WHERE dst=?1
    UNION ALL SELECT e.src,e.verb,1 FROM nodes sym JOIN edges e ON e.dst=sym.id WHERE sym.redirect=?1
    UNION ALL SELECT def.id,'candidate',0 FROM nodes sym JOIN nodes def
        ON def.anchor=substr(sym.symbol,2) WHERE sym.id=?1 AND sym.kind='Ambiguous'
    UNION ALL SELECT sym.id,'candidate',1 FROM nodes def JOIN nodes sym
        ON sym.symbol='^'||def.anchor WHERE def.id=?1 AND sym.kind='Ambiguous'";

#[derive(Default)]
struct Search {
    kind: String,
    relation: String,
    terms: String,
    tags: Vec<String>,
    untagged: bool,
}

impl Search {
    fn parse(input: &str) -> Self {
        let (text, tags, untagged) = knowledge::query(input);
        let mut search = Self {
            tags,
            untagged,
            ..Self::default()
        };
        let mut terms = Vec::new();
        for word in text.split_whitespace() {
            if let Some(kind) = word.strip_prefix("type:") {
                search.kind = kind.to_ascii_lowercase();
            } else if let Some(verb) = word.strip_prefix("rel:") {
                search.relation = verb.to_ascii_lowercase();
            } else {
                terms.extend(
                    word.split(|c: char| !c.is_alphanumeric())
                        .filter(|t| !t.is_empty())
                        .map(|t| format!("\"{t}\"*")),
                );
            }
        }
        search.terms = terms.join(" AND ");
        search
    }
}

impl Journal {
    /// Look up one current graph node. Numeric IDs are local to this index.
    ///
    /// # Errors
    /// Returns lookup failures and rejects removed nodes.
    pub fn graph_node(&self, id: i64) -> Result<GraphNode> {
        let sql = format!(
            "SELECT {COLUMNS} FROM nodes n LEFT JOIN blocks b ON b.id=n.block WHERE n.id=? AND n.redirect IS NULL"
        );
        self.index
            .query_row(&sql, [id], node)
            .optional()?
            .ok_or_else(|| anyhow::anyhow!("That node changed. Search the graph again."))
    }

    /// Find the content that owns this node. Shared concepts have many sources.
    ///
    /// # Errors
    /// Returns errors for missing or stale nodes.
    pub fn graph_source(&self, id: i64) -> Result<Option<Row>> {
        let hit = self
            .index
            .query_row(
                "SELECT b.day,CASE WHEN b.visible THEN b.line ELSE b.root END
                 FROM nodes n JOIN blocks b ON n.block=b.id WHERE n.id=?",
                [id],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, usize>(1)?)),
            )
            .optional()?;
        let Some((day, line)) = hit else {
            self.graph_node(id)?;
            return Ok(None);
        };
        Ok(self
            .files
            .get(&day.parse()?)
            .and_then(|s| s.rows.get(&line))
            .cloned())
    }

    /// Resolve a specific statement in a displayed journal snapshot.
    ///
    /// # Errors
    /// Rejects stale snapshots or a missing statement.
    pub fn statement_node(&self, row: &Row, line: usize) -> Result<i64> {
        ensure!(
            self.files
                .get(&row.day)
                .is_some_and(|s| s.revision == row.revision),
            "Source changed. Reopen the record."
        );
        Ok(self.index.query_row(
            "SELECT n.id FROM nodes n JOIN blocks b ON n.block=b.id
            WHERE b.day=? AND b.line=? AND n.line=? AND n.kind IN ('Fact','Decision')",
            params![row.day.to_string(), row.line, line],
            |r| r.get(0),
        )?)
    }

    /// Search all nodes or traverse direct links and backlinks of one node.
    /// Text terms are intersected per node. Type, relationship and tag filters
    /// can be combined. In global search, rel: restricts outgoing edges.
    ///
    /// # Errors
    /// Returns query failures or a stale focus error.
    pub fn graph(
        &self,
        focus: Option<i64>,
        query: &str,
        offset: usize,
        limit: usize,
    ) -> Result<Vec<GraphHit>> {
        if let Some(id) = focus {
            self.graph_node(id)?;
        }
        let search = Search::parse(query);
        let mut args: Vec<&dyn rusqlite::ToSql> = vec![
            &focus,
            &limit,
            &offset,
            &search.kind,
            &search.relation,
            &search.terms,
        ];
        let mut filters = vec!["n.redirect IS NULL".to_string()];
        if !search.kind.is_empty() {
            filters.push("lower(n.kind)=?4".into());
        }
        if !search.relation.is_empty() {
            filters.push(
                if focus.is_some() {
                    "links.verb=?5"
                } else {
                    "EXISTS(SELECT 1 FROM edges WHERE src=n.id AND verb=?5)"
                }
                .into(),
            );
        }
        if search.untagged {
            filters.push(
                "n.block IS NOT NULL AND NOT EXISTS(SELECT 1 FROM tags WHERE block=n.block)".into(),
            );
        }
        for label in &search.tags {
            args.push(label);
            filters.push(format!(
                "n.block IN (SELECT block FROM tags WHERE name=?{})",
                args.len()
            ));
        }
        let (join, rank) = if search.terms.is_empty() {
            ("", "")
        } else {
            filters.push("node_search MATCH ?6".into());
            (
                "JOIN node_search ON node_search.rowid=n.id",
                "node_search.rank,",
            )
        };
        let (extra, from) = if focus.is_some() {
            (
                "links.verb,links.incoming",
                format!("({NEIGHBORS}) links JOIN nodes n ON n.id=links.id"),
            )
        } else {
            ("'',0", "nodes n".to_owned())
        };
        let predicate = filters.join(" AND ");
        let sql = format!(
            "SELECT {COLUMNS},{extra} FROM {from} LEFT JOIN blocks b ON b.id=n.block {join}
             WHERE {predicate}
             ORDER BY {rank} CASE n.kind WHEN 'Fact' THEN 0 WHEN 'Decision' THEN 1
                WHEN 'Task' THEN 2 WHEN 'Record' THEN 3 ELSE 4 END,
                b.day DESC,n.line DESC,n.id,8,9 LIMIT ?2 OFFSET ?3"
        );
        // ?6 reserves a slot even when there is no FTS query.
        let mut stmt = self.index.prepare_cached(&sql)?;
        let count = stmt.parameter_count();
        Ok(stmt
            .query_map(&args[..count], |r| {
                Ok(GraphHit {
                    node: node(r)?,
                    relation: r.get(7)?,
                    incoming: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }
}
