# RFC-002 — Journal sections

| Field | Value |
|---|---|
| Status | Implemented |
| Supersedes | RFC-001 single-line journal entries |

## Summary

Capture one thought as a timestamped Markdown section. A title is optional.
Keep checkboxes actionable in the journal and the task lists.

## Goals

- Let the user write prose, subheadings, lists, code and tasks together.
- Preserve the context of a task when searching and editing.
- Read existing daily outlines without migrating them.

## Non-Goals

A general-purpose rich text editor and automatic topic extraction are out of scope.

## Background & Motivation

A single thought often includes several paragraphs and actions. A bullet for
every line makes it difficult to see where that thought starts and ends.

## Considered Options

A blank line cannot distinguish a new entry from a new paragraph. Level-two
headings make the boundary visible in other editors. They leave the first
heading level for the day and lower levels for subsections.

## Decision

Use one multiline editor. Enter inserts a line break. Ctrl+Enter commits
the section and returns focus to capture. An optional leading heading names
the section. A separate continuation starts a fresh draft linked to the source.

## Design

Append a heading such as `## 09:15 — Review` or `## 09:15` to the original daily
file. Ignore heading and task syntax in fenced code. Preserve older bullets
before the first section. Return whole sections from journal search and index
their tasks separately for the agenda. Validate the source revision and disk
contents before edits. Keep the original time on edits.

The Continue action inserts a relative Markdown link to the original daily
file and heading. Repeated headings have numbered anchors in file order.
Resolve links against the local index. Report a missing source if the
heading no longer exists.

## Testing Strategy

Test mixed legacy and section files, context and search isolation, fenced
examples, CRLF, edits, rebuilding the index, and real keyboard and mouse
interactions in GPUI.

## Development Plan

- [x] Read, edit, and index sections and tasks.
- [x] Update capture, rendering, continuation and documentation.

## Open Questions

How should links follow headings renamed outside the application?

## References

- [Desktop journal](RFC-001-desktop-journal.md)
