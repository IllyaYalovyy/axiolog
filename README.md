# Axiolog

Axiolog is a Linux desktop journal for quick notes and the tasks they generate.
Write in one continuous stream. Open **Today** to see what needs attention, then
follow a task back to the day you wrote it. Completing it updates the original
Markdown checkbox.

## Run

Use Rust 1.100 or newer, the Linux build dependencies for
[RetroWork](https://github.com/IllyaYalovyy/RetroWork) and a graphical session
with a working GPU driver. Cargo fetches the pinned framework revision on the
first build. A separate RetroWork installation is unnecessary.

```sh
cargo run --locked
cargo run --locked -- ./my-notes
```

The first command opens `~/Axiolog`. The second opens the folder you specify.
Use a fresh folder to try the app. Axiolog reads `journal/YYYY-MM-DD.md` and
writes edits back to those files. Keep backups of any existing notes.

## Use the journal

Open the journal with **Ctrl+1** and start typing. **Enter** adds a new
line. Leave a blank line between paragraphs. **Ctrl+Enter** or **Save
section** saves the whole thought under the current time and leaves the
editor ready for the next one.

- For an optional title, choose **Heading** or start with `## Design review`
  on its own line. A leading `# Design review` also works. Use `###` through
  `######` for subheadings within the same section.
- Click the time, heading or prose to edit the section in place. Saving
  preserves its original time. **Continue** starts a new section for today
  with a Markdown link to the earlier one. Click **Continued from** to open
  the source. Renaming the original heading can break that link.
- **Ctrl+K** searches the whole journal. Search results show complete sections.
  For example, `review estimate` finds the example below even though the
  words appear in different paragraphs. Clicking the search box directly
  searches the current view.
- **Ctrl+R** reloads external changes. If a save conflicts, copy the draft,
  cancel the edit, refresh and reopen the updated entry.

## Tasks

- Type `- [ ] Send the invoice` on its own line anywhere in a section.
  **Make task** converts a single line into a checkbox. **Add task** appends
  a checkbox to a longer draft.
- Click a checkbox to complete or reopen a task. Click the text to edit
  just that task, set **Today** or **Tomorrow**, or choose **Add subtask**.
  Press **Enter** to save a single task edit.
- **Ctrl+2** shows all open tasks. **Ctrl+3** opens Today. Quick capture in
  these views and Upcoming creates a task with **Enter**. Today schedules
  it for today, Upcoming for tomorrow, unless you specify a schedule.
  The last task list is restored on restart.
- Task search includes the section title or first prose line, subheadings
  and parent bullets. Click **Journal** beside a task to see its day.

## Files and dates

```markdown
# January 4, 2027

## 09:15 — Design review

Keep the original notes in plain text.

### Next steps

- [ ] Prepare cost estimate scheduled:: 2027-01-04 due:: 2027-01-08
- [x] Share the agenda

## 11:30

Take a walk after lunch.
```

A schedule is when you plan to work. A deadline is when the work is due.
Today includes unfinished tasks scheduled or due today or earlier. Overdue
requires a past deadline. Upcoming includes tasks with a future schedule or
deadline, so a task can appear in more than one list.

Daily files use UTF-8. Each `## ` heading begins a section. Text in fenced
code blocks stays literal, including example headings and checkboxes.
Older bullet outlines before the first section remain readable and editable.
Opening a journal does not migrate the files. The editor supports this
Markdown subset and saves only on explicit submission.

The SQLite FTS5 index lives in memory and is rebuilt on launch. Axiolog
uses `.axiolog/session.json` for workbench state and `.axiolog.lock` to
coordinate writers. It needs no account, network service or AI model. Sync
and mobile clients are outside this release.

## Development

See the [desktop design](designs/RFC-001-desktop-journal.md) and
[journal sections](designs/RFC-002-journal-sections.md) for the design decisions.
Axiolog registers Journal and Tasks as compiled RetroWork modules.
The native GPUI document uses the platform's commands, settings, session
lifecycle and background inbox. A single worker owns the files and SQLite
connection. The Rust journal model has no UI imports.

```sh
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo build --locked --workspace
```

The tests use temporary folders and GPUI's headless window. They exercise
real controls, search, editing, scrolling, conflicts and session restoration.
