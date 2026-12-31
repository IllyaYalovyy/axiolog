# RFC-004 — Structured tags and Markdown editing

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | RFC-003 |

## Summary

Support large tag collections and classified statements with a native
Markdown editor. Keep daily Markdown files authoritative.

## Goals

- Preserve whether a statement describes the world or records a choice.
- Afford quick classification by several independent dimensions.
- Bound tag controls and keep selected filters accessible while searching.
- Highlight Markdown during editing and support indentation from the keyboard.

## Non-Goals

Verification of statements, inferred decisions and an enforced taxonomy.

## Background & Motivation

The previous picker instantiated a button for every tag. A tag with an equals
sign lost its value. Extracted statements lost the type of their subheading.

## Considered Options

Fixed schemas require setup. Free labels lose the relationship between a
key and its values. An implicit hierarchy supports both patterns in plain
text. An optional journal section describes a tag without a parallel store.

## Decision

Use #key=value, allow slash paths, and index ancestors. Support unprefixed
key=value filters in search. Keep ordinary assignments in prose literal.
Mark facts and decisions explicitly. Use GPUI's Markdown editor mode.

## Design

Track type and text for each statement. The nearest Facts or Decisions
heading scopes its content, with explicit markers taking priority.
Index each row once per ancestor. Search and page the tag catalog on the
worker. Use an ordinary section titled `Tag: #key=value` for a description.
Tag profiles can have links, additional notes and tasks like any section.
The most recent matching journal section supplies the displayed description.

## Testing Strategy

Run GPUI keyboard and picker tests, high-cardinality catalog tests and
Markdown round trips. Exercise count updates, exact matches, parent filters,
statement scopes and source editing.

## Development Plan

1. Switch the capture field to Markdown editing.
2. Preserve statement types and add tag hierarchy, metadata and lookup.

## Open Questions

How should future explicit aliases affect references in older notes?

## References

[Reading and organizing the journal](RFC-003-knowledge.md)
