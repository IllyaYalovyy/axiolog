# RFC-006 — Quick access and task reports

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | RFC-001, RFC-002, RFC-005 |

## Summary

Give frequently used journal sections and live searches permanent places in
the sidebar. Record enough task history to answer calendar questions.

## Goals

- Reach an onboarding note or a list of contacts in one click.
- Separate open work from work in progress.
- Report activity, completions and scheduled work with source links.

## Non-Goals

Time tracking, audit logs for deleted work and inferred past activity.

## Background & Motivation

A note date records capture. A checkbox records current state. Neither
establishes which days someone worked on a task.

## Considered Options

A copied dashboard goes stale. A second event store needs persistent task
IDs and reconciliation after Markdown edits. Metadata on each checkbox
travels with its task. The existing session service can keep personal
navigation preferences out of shared notes.

## Decision

Store personal shortcuts alongside the workbench session. Link sections by
day and heading anchor. Save query text and view scope for dynamic lists.
Use dated Markdown task transitions and index them in the journal worker.

## Design

- Preserve existing checkbox syntax. Append dated started, paused, completed
  and reopened properties in action order. Reopening leaves a task open
  until the next explicit start. Retain earlier intervals and completions.
- Intersect work intervals with calendar months or quarters, including the
  day work stopped. Count each task once per report. Include open work
  scheduled inside the chosen period in the plan. Keep deadlines distinct.
- Support inherited tag and text filtering, counts across pages and
  navigation to the original tasks. Exclude undated completions.
- Keep quick access shortcuts per journal. Allow naming and removing them.
  Preserve compatibility with existing session files.

## Testing Strategy

Exercise boundary dates, overlapping intervals, pauses and reopening,
rebuilds, legacy notes, Markdown edits, pagination and search. Test native
actions for reports, bookmarks and dynamic saved views across sessions.

## Development Plan

1. Implement and test the history format, report queries and navigation.
2. Implement and test saved shortcuts. Verify native layouts and document use.

## Open Questions

Should plans eventually include historical snapshots of rescheduling?

## References

[Journal sections](RFC-002-journal-sections.md) and
[knowledge graph](RFC-005-knowledge-graph.md).
