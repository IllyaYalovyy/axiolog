# RFC-010 — Reusable checklists

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | Journal sections and task reports |

## Summary

Give packing lists and recurring routines a permanent home. Each tick records
the current state of an item. Reset clears the ticks for the next run.

## Goals

Keep lists easy to find, preserve Markdown and exclude their items from task
views, counts, the task graph and activity reports.

## Non-Goals

Recurring task scheduling, automatic resets and a history of checklist runs.

## Background & Motivation

A task can have a lifecycle, a project, links and detailed supporting notes.
Packing the same bag repeatedly needs one editable list with a fresh start.

## Considered Options

A separate file format adds another source of truth. Inferring lists from
groups of checkboxes would hide existing tasks.

## Decision

Use one explicitly marked journal section per checklist. Include imported
folder tags so existing lists work on first open without rewriting files.

## Design

Recognize a standalone #checklist line or a tag on the section heading.
Accept #check-list, #checklists and #check-lists as aliases. Render ordinary
Markdown checkboxes as items under the same section and subsections. Index
the whole section including labels and links. Keep plain prose and bullets
as supporting text. Offer an explicit editor conversion for plain bullets
and numbered lines before saving. Show progress in the directory and on the open section.
Validate the current snapshot and change only the checkbox bytes on disk.

## Testing Strategy

Exercise import aliases, fences, task isolation, stale writes, persistence,
search, navigating the directory, toggling and resetting through the desktop.

## Development Plan

Classification and safe writes, desktop controls and guide shipped together.

## Open Questions

None.

## References

See the user guide for journal and search syntax.
