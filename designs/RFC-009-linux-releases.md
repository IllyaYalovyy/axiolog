# RFC-009 — Linux desktop releases

| Field | Value |
|---|---|
| Status | Implemented |
| Extends | RFC-001 |

## Summary

Give users a native desktop installation, a visible version and a link to
support development. Publish x86-64 packages for Fedora and Ubuntu.

## Goals

- Make the editor, About view, CLI, package metadata and release tag agree.
- Build, install, verify and package with just.
- Keep private vaults and build paths out of distributions.

## Non-Goals

Automatic updates, telemetry and uploading vault data.

## Background & Motivation

A manual Cargo build is a barrier to trying the journal. Building against
the newest host libraries can prevent older distributions from starting it.

## Considered Options

Building per target gives full distribution isolation but requires multiple
toolchains. A shared executable can serve these targets when its required
library versions fit the oldest runtime.

## Decision

Use a single Cargo version, a reusable staged installation and explicit
package manifests. Check the ELF requirements before assembling packages.

## Design

Provide native About controls and a CLI version flag. Use a just recipe
for semantic increments and verify increases against the preceding revision.
Build with remapped paths. Stage only the executable, desktop metadata, icon
and license. Produce distinct Fedora RPMs and a Debian package with checksums.

## Testing Strategy

Exercise About, sponsor dispatch and CLI output. Verify installed file lists,
version metadata, ABI requirements and runtime startup on extracted packages.

## Development Plan

1. Wire Cargo metadata into the app.
2. Add installation, packaging and verification recipes.
3. Document the journal and publish the verified release.

## Open Questions

Which additional architectures should be tested in future releases?

## References

[Desktop journal](RFC-001-desktop-journal.md).
