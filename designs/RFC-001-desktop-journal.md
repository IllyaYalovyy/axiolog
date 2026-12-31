# RFC-001 — Axiolog desktop journal

| Field | Value |
|---|---|
| Status | Implemented |
| Supersedes | VISION.md UI alternatives, mandatory AI and mobile launch requirements |
| Superseded by | — |

## Summary

Build Axiolog as an independent consumer of RetroWork. A person can capture an
unstructured thought, schedule a task in context, find it across days and finish
it without copying anything to another list.

## Goals

- Make the journal the default writing surface and tasks a first-class view.
- Preserve readable local Markdown and allow an index rebuild at any time.
- Exercise the platform with no IDE plugins, web views, JavaScript or GTK4 UI.

## Non-Goals

Mobile, synchronization and model inference are deferred. The journal must
remain useful offline without AI. The desktop release targets Linux first.

## Background & Motivation

The second application tests the boundary between the reusable workbench
and IDE features. A task originally captured during a meeting should keep
that context when it turns up in an agenda weeks later.

## Considered Options

Flutter offers a shared mobile UI but requires bindings. A standalone GPUI or
Iced app would need its own desktop services. RetroWork already provides
modules, commands, native documents and desktop interaction testing. Its
workbench has fixed chrome and its API evolves with the IDE.

## Decision

Pin the RetroWork revision and use compiled Rust modules with the native
workbench. Keep the journal model independent of the toolkit. Leave changes
to the framework for evidence from actual use.

## Design

One journal document spans daily UTF-8 files in journal/YYYY-MM-DD.md.
Write simple bullets and Markdown checkboxes. Scheduling and deadlines belong
to the original task. Preserve unrelated lines on edits. Check for a changed
file before replacing it. Search indexes text with its surrounding outline
in SQLite FTS5. Derived state can be discarded. Keep disk and indexing work
off the window thread and avoid rendering the whole history at once.

## Testing Strategy

Exercise the round trip from a previous day to the agenda and back, reopen
with an empty index, and check external edits, search, and keyboard and mouse
interaction in a headless workbench.

## Development Plan

- [x] Build and test file and task operations.
- [x] Compose Axiolog modules and exercise the journal and task controls.
- [x] Document usage and limitations.

## Open Questions

- How much of the workbench chrome should an application control?
- Which additional task states and recurrence rules warrant persisted syntax?

## References

- [Original vision](../VISION.md)
- [RetroWork plugins](https://github.com/IllyaYalovyy/RetroWork/blob/504c3e8dca1cef00aee44c151805decd60ef9550/docs/plugins.md)
