# RFC-007 — Independent workbench tabs

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | RFC-006 |

## Summary

Use the native document strip for simultaneous journal, knowledge, report
and reference work. Keep a single journal owner for the whole window.

## Goals

- Switch between destinations without losing a draft, query or list position.
- Keep a source section beside a search, open a second journal or compare reports.
- Reuse existing destinations, support native tab commands and restore open views.

## Non-Goals

Persisting unfinished drafts, numeric graph IDs or editor undo stacks across restarts.

## Background & Motivation

One shared provider and one renderer input set made every command replace
the same document. The document strip always had one title.

## Considered Options

A custom inner strip duplicates workbench behavior. A separate journal per
document conflicts with the single-writer lock and repeats indexing.

## Decision

Register one native provider per open document. Route background replies by
document instance and request generation. Use the existing platform for tab
order, grouping, switching, dirty markers, closing and session restoration.

## Design

Sidebar destinations reuse tabs. Section links and Quick access open named
destinations. New journal tabs and explicit copies have independent editors.
Keep knowledge filters and report period controls local. Share bookmarks,
refresh results after writes, and preserve stale edit protection. Retain the
legacy stream resource and migrate the old single-view session choice.

## Testing Strategy

Use real workbench events to test draft isolation, return focus, closing,
session restoration, shared updates, section navigation and duplicate views.

## Development Plan

1. Separate the service and document providers.
2. Scope native controls and restore navigation.
3. Verify interaction and document the workflows.

## Open Questions

Should the workbench support changing native document titles after opening?

## References

[Quick access and reports](RFC-006-quick-access-and-task-reports.md).
