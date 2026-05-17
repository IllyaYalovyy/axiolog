# Code Review Checklist

Every change must pass this checklist before merge. Reviewer checks each item. If any item fails, the change is sent back.

---

## Correctness

- [ ] Does the code do what the commit message claims?
- [ ] Are edge cases handled (empty input, max values, concurrent access)?
- [ ] Are error paths tested, not just happy paths?
- [ ] Does it match the relevant RFC design (if one exists)?

## Testing

- [ ] New behavior has new tests
- [ ] Bug fixes have regression tests that fail without the fix
- [ ] Tests are meaningful — they test behavior, not implementation details
- [ ] No tautological tests (asserting the code does what it obviously does)
- [ ] Performance-sensitive paths have benchmarks
- [ ] **Gaps:** If something cannot be tested, is it documented in `TECH_DEBT.md`?

## Code quality

- [ ] No code duplication — shared logic is extracted, not copy-pasted
- [ ] No god files — if a file exceeds ~400 lines, it likely needs splitting
- [ ] Functions do one thing and are named for what they do
- [ ] No dead code, no commented-out code, no TODO without a tracking reference
- [ ] Idiomatic Rust:
  - Proper use of `Option`/`Result`, not sentinel values
  - Iterator chains over manual loops where clearer
  - Ownership and borrowing used correctly (no unnecessary `.clone()`)
  - Enums for state machines, not stringly-typed state
  - `impl` blocks organized: public API first, private helpers after

## Architecture

- [ ] Abstractions are justified — no trait with one implementor (unless FFI boundary)
- [ ] Dependencies flow in one direction (no circular module dependencies)
- [ ] New public API surface is minimal and intentional
- [ ] No leaking of internal types through public interfaces
- [ ] Changes to persisted formats use `#[serde(default)]` for backward compatibility

## Security & sensitivity

- [ ] No hardcoded paths, hostnames, usernames, or machine-specific values
- [ ] No secrets, API keys, or credentials
- [ ] No `unsafe` (unless in `ffi` crate with documented justification)
- [ ] No `.unwrap()` / `.expect()` in library code
- [ ] Input validation at system boundaries

## UX (for UI changes)

- [ ] Interaction feels responsive (meets latency targets in VISION.md §13)
- [ ] Error states are visible to the user (not silent failures)
- [ ] Keyboard navigation works
- [ ] No regressions to existing workflows
- [ ] Accessibility: screen reader compatibility, sufficient contrast, focus management

## Commit hygiene

- [ ] Each commit is a single logical change
- [ ] Commit message follows Conventional Commits format
- [ ] No unrelated changes mixed in
- [ ] Refactoring is in separate commits from behavior changes
- [ ] All commits in the PR compile and pass tests independently

---

## Reviewer responsibilities

- Be specific: point to the line, explain the problem, suggest a fix
- Distinguish blocking issues (must fix) from suggestions (nice to have)
- If you approve, you share ownership of the code's correctness
- If you're unsure about a domain, say so — don't rubber-stamp
