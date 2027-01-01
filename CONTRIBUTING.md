# Contributing to axiolog

## Absolute rules

These are not guidelines. They are hard constraints. Code that violates them does not merge.

---

## 1. Nothing sensitive enters the repository

**NEVER commit any of the following — locally or remotely:**

- AI assistant context, prompts, chat history, or memory files (`.claude/`, `.kiro/`, `.codex/`, `*.prompt`, `*-context.md`, etc.)
- Personal filesystem paths, vaults, journal entries, imports and attachments
- Hostnames, machine names, IP addresses
- Real names of people (other than the author in git config)
- Email addresses (other than the author's in git config)
- API keys, tokens, passwords, secrets of any kind
- Corporate or employer-specific identifiers (team names, internal tool names, internal URLs)
- Environment variables containing any of the above

**Before every commit, verify:** `git diff --cached` shows none of the above. If in doubt, don't commit.

---

## 2. Test-Driven Development (TDD)

Every task follows this cycle:

1. **Write a failing test** that defines the expected behavior
2. **Write the minimum code** to make the test pass
3. **Refactor** while keeping tests green
4. **Repeat** until the feature/fix is complete

### Rules

- A feature without tests is not done
- A bug fix without a regression test is not done
- If code cannot be tested, **stop immediately** and document the gap in `TECH_DEBT.md` with:
  - What cannot be tested
  - Why it cannot be tested
  - What would need to change to make it testable
- UI code is not exempt. UI must be testable. If the UI framework doesn't support testing, that's a blocker for choosing that framework.
- Integration tests cover the boundary between core and UI
- Performance targets (§13 of VISION.md) are tested with benchmarks that run in CI

### Test organization

```
crates/
  core/
    src/
      module.rs         # implementation
    src/
      module/tests.rs   # unit tests inline or in submodule
  cli/
    tests/              # integration tests
```

---

## 3. No unsafe code

`unsafe` is denied project-wide via `#![forbid(unsafe_code)]` in every crate root.

If a dependency requires unsafe at the FFI boundary (e.g., mobile bindings), it must be:
- Isolated in the `ffi` crate only
- Explicitly reviewed and approved
- Documented with a comment explaining why it's necessary and what invariants it relies on
- Covered by tests that exercise the boundary

---

## 4. Commits

### Every commit must:
- Compile with `just build`
- Pass `just check` for the version, formatting, Clippy and tests
- Be small and focused — one logical change per commit
- Follow [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>: <short imperative summary, max 72 chars>

<optional body — explain why, not what>
```

**Types:** `feat`, `fix`, `refactor`, `test`, `docs`, `build`, `chore`

### Never commit:
- Broken code (tests failing, doesn't compile)
- Unrelated changes mixed together
- Generated files that can be rebuilt
- Anything listed in §1

### Refactoring is separate
- Do not mix refactoring with feature work in the same commit
- Refactoring gets its own commit (type: `refactor`)
- Refactoring must not change behavior — tests must pass before and after with no test changes

---

## 5. Linter must be green at all times

Clippy runs at **pedantic** level. Every warning is an error.

```toml
# In each crate's Cargo.toml or workspace root
[lints.clippy]
pedantic = { level = "deny", priority = -1 }
```

Allowed exceptions must be documented with a comment:
```rust
#[allow(clippy::specific_lint)] // reason: <why this lint doesn't apply here>
```

Do not add blanket `#[allow(...)]` without a specific, documented reason.

---

## 6. RFC-driven development

Any change that meets one or more of these criteria requires an RFC before implementation:

- New data structure in the persisted format
- New UI pattern or interaction model
- Change to an existing core behavior
- New crate or major module
- Architectural decision with multiple viable options

RFCs live in `designs/`. Use `designs/RFC-000-template.md` as the starting point. Number sequentially.

**Process:**
1. Write the RFC
2. Review (self-review minimum; external review if collaborators exist)
3. Mark as Accepted
4. Implement
5. Mark as Implemented

Do not begin implementation before the RFC is Accepted.

---

## 7. Don't touch what you don't have to

- If a task requires changing file X, only change file X
- Do not "clean up" adjacent code in the same PR/commit
- Do not rename things that aren't part of the current task
- If you see something that needs fixing, file it in `TECH_DEBT.md` or create a separate task
- Scope creep is the enemy of small, reviewable commits

---

## 8. Git hygiene

- Use the maintainer’s GitHub noreply identity. Omit co-author trailers.
- Work directly on main unless explicitly instructed otherwise.
- Increase the semantic version with every change. Use `just bump patch` for
  fixes and maintenance, `just bump minor` for new features and `just bump major`
  for incompatible changes. Commit the resulting Cargo files with the change.
- Run `just check` to verify the increment, formatting, Clippy and tests.
- Build packages with `just artifacts`. Inspect the package contents and
  publish only the two RPMs, the DEB and SHA256SUMS for the matching tag.
- Never force-push to `main`
- Never amend pushed commits
- One logical change per commit

---

## 9. Dependencies

- Pin exact versions in `Cargo.toml` (no `^` or `*` ranges)
- Prefer well-known, actively maintained crates
- Minimize dependency count — every new dependency is a maintenance liability
- Audit new dependencies for: license compatibility (MIT/Apache-2.0), unsafe usage, maintenance status
- No dependency that requires network access at build time

---

## 10. Error handling

- Use `Result<T, E>` for all fallible operations
- No `.unwrap()` or `.expect()` in library code (core crate). Allowed only in tests and CLI `main()`.
- Define domain-specific error types. No `Box<dyn Error>` in public APIs.
- Validate at system boundaries (file I/O, user input, FFI). Trust internal invariants.
- Fail fast. Do not silently recover from programmer errors.
