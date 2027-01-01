# RFC-005 — Searchable knowledge graph

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | RFC-004 |

## Summary

Treat individual facts, decisions, records, tasks, tags and named concepts
as searchable nodes. Let the reader follow relationships in either direction
and inspect the originating Markdown.

## Goals

- Give existing notes a useful graph without migration.
- Link individual statements across sections and days with durable references.
- Preserve source provenance and distinguish explicit relationships from
  containment and shared classification.
- Keep navigation bounded on large graphs.

## Non-Goals

Automatic inference, truth scoring and a global force-directed layout.

## Background & Motivation

The existing index searches whole blocks. A match on a single statement
returns its siblings too. Relationships between facts remain implicit.

## Considered Options

Line numbers change after editing, and content hashes change with wording.
A user-visible anchor survives both. A separate graph database would add
a second lifecycle alongside the existing SQLite index.

## Decision

Build the graph in the journal worker's SQLite transaction. Use optional
trailing `^id` anchors, wiki-style concept mentions and explicit typed links.
Search nodes and traverse a single neighborhood at a time.

## Design

A fact ending in `^offline` can be cited with `[[^offline]]` or
`[[based-on::^offline]]`. Concepts such as `[[Offline mode]]` collect
backlinks. Every sourced node retains its day, line and owner. Shared
targets are resolved on index updates. Missing and duplicate identifiers
remain visible. Skip code examples. Reindex only changed days and affected
references. Save anchors only through explicit Markdown edits.

### Resolution and search

Each sourced node stores its owning journal block and one-based file line.
A separate FTS5 table matches text on one node at a time. Tag filtering
uses the existing ancestor index. A shared symbol for each ID redirects
incoming links to its unique definition. Zero definitions leave a missing
target. Multiple definitions expose candidate links and disable citation.
A transaction tracks changed symbols and removes unused ones. Integer
node IDs live only within the in-memory index.

The native Graph tab shows 24 results per page. Selecting a result scopes
search to its outgoing links and backlinks. Back restores the previous
focus, query and offset. Saving or refreshing resets navigation because
source node numbers can change. All queries run on the journal worker.

## Testing Strategy

Exercise individual statement search, tag intersections, bidirectional
traversal, ambiguous and missing references, source movement, edits,
removals, code examples, rebuilds and native keyboard and pointer controls.

## Development Plan

1. Index typed nodes and directed links alongside journal blocks.
2. Expose search, traversal, source inspection and citation tools.

## Open Questions

Which additional evidence relationships are most useful in daily practice?

## References

[Product vision](../VISION.md) and [structured tags](RFC-004-knowledge-editor.md).
