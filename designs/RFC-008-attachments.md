# RFC-008 — Local attachments

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | RFC-004, RFC-007 |

## Summary

Attach files to a journal entry or task and inspect an image without losing
the current tab or draft.

## Goals

- Keep references usable in other Markdown readers and after moving the vault.
- Preview local images inline and provide zoom, fit and open controls.
- Open other files on explicit clicks through the desktop.

## Non-Goals

Remote image downloads, automatic deletion of unused assets and binary indexing.

## Background & Motivation

The renderer substitutes an icon for every image and ignores local links.
Screenshots and documents are often part of a developer's notes.

## Considered Options

Absolute links break on vault moves. Embedding bytes makes the journal hard
to edit and search. Copying into the vault costs disk space but keeps files
together and readable by ordinary tools.

## Decision

Use the vault's assets directory and ordinary relative Markdown. Leave
existing files alone, including copies referenced by abandoned drafts.

## Design

The journal worker copies selected regular files without overwriting names.
Append escaped links to the requesting draft, keeping tasks on a single
line. Resolve paths relative to the daily file. Limit automatic image loads
to files inside the vault. Keep viewer state local to the workbench tab.
No migration is required.

## Testing Strategy

Exercise collision handling, encoding, vault boundaries, picker, save, local
link dispatch and zoom with temporary files and native workbench events.

## Development Plan

1. Add import and link handling.
2. Connect the composer and image viewer.
3. Verify native interaction and document file management.

## Open Questions

Should the vault offer a report of unreferenced files?

## References

[Knowledge and editor](RFC-004-knowledge-editor.md) and
[workbench tabs](RFC-007-workbench-tabs.md).
