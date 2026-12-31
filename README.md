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

- **Ctrl+1** opens the journal. Type a thought and press **Enter** to add it.
  Click any bullet to edit it. Save with Enter or use **Cancel**.
- **Make task** converts a draft or an existing note into a checkbox.
  Pick **Today** or **Tomorrow**, or type a date in the entry.
- To add a subtask, click an existing note or task, choose **Add subtask**,
  type the title and press Enter. Nested tasks keep their ancestors as search
  context. Each checkbox can be completed and reopened independently.
- **Ctrl+2** shows all open tasks. **Ctrl+3** opens Today. Typing a new entry
  in these lists creates a task. Today schedules it for today, Upcoming for
  tomorrow, unless you specify a schedule. The other lists accept journal
  entries. The last task list is restored on restart.
- **Ctrl+K** searches across the journal. Clicking the search box directly
  searches the current view. All word prefixes must match somewhere in the
  entry or its ancestors. Click **Journal** beside a result to see its day.
- **Ctrl+R** reloads external changes. If a save conflicts, copy the draft,
  cancel the edit, refresh and reopen the updated entry.

## Files and dates

```markdown
- Design review
  - [ ] Prepare cost estimate scheduled:: 2027-01-04 due:: 2027-01-08
  - [x] Share the agenda
```

A schedule is when you plan to work. A deadline is when the work is due.
Today includes unfinished tasks scheduled or due today or earlier. Overdue
requires a past deadline. Upcoming includes tasks with a future schedule or
deadline, so a task can appear in more than one list.

Daily files use UTF-8 and one `- ` bullet per entry. The editor handles
single-line bullets and indented children. Other Markdown is preserved on
disk but is outside the editor's supported syntax. This version uses
explicit submission, with no background saving of unfinished drafts.

The SQLite FTS5 index lives in memory and is rebuilt on launch. Axiolog
uses `.axiolog/session.json` for workbench state and `.axiolog.lock` to
coordinate writers. It needs no account, network service or AI model. Sync
and mobile clients are outside this release.

## Development

The [desktop design](designs/RFC-001-desktop-journal.md) describes the current
scope. Axiolog registers Journal and Tasks as compiled RetroWork modules.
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
