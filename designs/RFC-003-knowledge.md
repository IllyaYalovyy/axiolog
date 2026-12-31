# RFC-003 — Reading and organizing the journal

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | RFC-002 |

## Summary

Keep capture fast. Make the stream legible and build a Knowledge base from
the same Markdown, with multiple tags per record and direct access to facts,
decisions and tasks.

## Goals

- Read formatted notes with clear subsection levels and compact task rows.
- Find material shared by a project and a client, even across days.
- Review unclassified records without having to classify during capture.
- Keep each extracted statement traceable to its source.

## Non-Goals

Semantic inference, automatic rewrites, remote image loading and syncing.

## Background & Motivation

The journal currently prints Markdown punctuation, collapses all heading
levels and offers no durable grouping outside the chronology.

## Considered Options

Folders imply a single parent. Standalone topic documents require duplicate
maintenance. Tags give a record several independent memberships. Deriving
a view from explicit statements avoids guessing what the author meant.

## Decision

Use the existing GPUI Markdown renderer for saved text. Add a Knowledge
module and a derived tag index. Reuse the journal editor and task controls.

## Design

Store tags such as `#project-b #client-a` inline. Index case-insensitively.
Section tags apply to contained tasks. Task tags stay local to the task and
its descendants. Code samples are literal. Intersect multiple tags and
combine with FTS. Use named fact and decision lines or subsections to build
an extract view. Keep the source document authoritative and rebuild on open
or refresh. Older outlines require no migration.

## Testing Strategy

Check heading levels, native keyboard and mouse interaction, task spacing,
tag scope, search intersections, extraction, rebuild and removal. Inspect a
native window with representative examples.

## Development Plan

1. Render Markdown and compact the stream.
2. Add tag indexing, knowledge navigation, extraction and authoring controls.

## Open Questions

What suggestions are useful for untagged material without a model?

## References

[Journal sections](RFC-002-journal-sections.md) and [product vision](../VISION.md).

## Developer notes

Use native Markdown links for web URLs, highlight language fences, and offer
a copy action on code blocks. Render Mermaid in Rust to a local SVG preview,
keep diagram text in the same Markdown fence and fall back to source when
rendering fails. Exercise flowchart and sequence syntax in tests.
