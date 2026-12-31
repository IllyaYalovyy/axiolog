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
editor ready for the next one. The editor highlights Markdown as you type,
soft-wraps long lines and carries indentation forward on Enter. **Tab**
indents by two spaces and **Shift+Tab** outdents.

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

## Knowledge base

Open **Knowledge base** with **Ctrl+4**. A record can belong to several
groups. Add tags in Markdown, use **Tags** to reuse an existing one or leave
the entry untagged until later.

```markdown
## Deployment review

#project-b #client=acme #cloud=aws #location=us

Fact: The primary database is in us-east-1.

Decision: Keep the replica in another region.

- [ ] Check the backup format #storage
```

### Facts and decisions

A **fact** is a claim you could check against evidence. Include a date,
measurement or link when useful. A **decision** is a choice someone made.
Consider recording who made it and why. A task describes work to do.
For example, the replica placement above is a decision, even before the
team has implemented it. Axiolog records your classification and does
no independent fact checking.

- Choose **Insert** → **Fact** or **Decision**, or start a line with
  `Fact:` or `Decision:`.
- For a group, title a section or subsection `Facts` or `Decisions`.
  Each nonempty prose line or ordinary bullet inherits the nearest such
  heading. An explicit prefix overrides the heading for that line.
  Checkboxes, fenced examples and tag-only lines stay out of the list.
- Use **Facts & decisions** to view both or filter to just one kind.
  **Open source** returns to the original entry.

### Finding and describing tags

**Find a tag** searches the catalog in the Knowledge base and the editor's
**Tags** picker. It shows eight choices per page, ordered by frequency.
Active filters remain visible while browsing other pages. The main search
box combines tags and free text. For example, `client=acme cloud=aws backup`
requires both tags and a word beginning with “backup”.

- In notes, prefix tags with `#` to distinguish them from ordinary
  assignments. Use `#project-b`, `#client=acme` or `#cloud=aws/ecs`.
  Tags start with a letter and can include digits, hyphens, underscores,
  slash paths and one equals sign. Matching ignores case.
- Parents are implicit. Searching `#cloud` includes all providers.
  Searching `#cloud=aws` includes `#cloud=aws/ecs` and `#cloud=aws/s3`.
  Each record or task counts once per parent even if several children match.
- Select a single tag and choose **Describe**. Save the description as a
  normal journal section with the suggested title, e.g. `## Tag: #cloud=aws`.
  Its first paragraph appears with that tag. You can add links, details
  and tasks below. **Edit description** reopens the section. When several
  entries describe a tag, the last matching section on the latest day wins.
- **Records** shows the original entries. **Untagged** finds records to
  organize later. Click a badge in the journal to open the corresponding view.
- **Tasks** includes open and completed tasks. Tasks inherit section tags.
  A tag on a task applies to that task and its subtasks.
- **Mentions** finds the words of selected tags in records missing one or
  more of those tags. **Review tags** prepares an edit to save or cancel.
  Matches can include code examples.

The Journal and task views accept the same search filters, including
`tag:#project-b` and `tag:none`.

## Developer notes

Choose **Insert** in the journal to append a link, subheading, code block,
diagram, fact or decision. Click saved text to edit its Markdown source.

- Saved Markdown renders emphasis, inline code, lists, quotes, tables and
  links. Click an HTTP or HTTPS URL or a named Markdown link to open it.
  Embedded images are not fetched from your notes.
- Use fenced code with a language name for highlighting. **Copy code**
  copies the contents without the fence. Unrecognized languages and blocks
  over 64 KiB use plain code styling.
- Use a `mermaid` fence for local diagrams. The Rust renderer supports
  flowcharts and sequence diagrams. Mermaid syntax coverage varies.
  Blocks over 32 KiB or 300 lines and failed renders show the source.

````markdown
```mermaid
flowchart LR
    Capture --> Markdown
    Markdown --> Search
    Markdown --> Tasks
```
````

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

See the [desktop design](designs/RFC-001-desktop-journal.md),
[journal sections](designs/RFC-002-journal-sections.md),
[knowledge design](designs/RFC-003-knowledge.md) and
[structured tags and editing](designs/RFC-004-knowledge-editor.md) for the design decisions.
Axiolog registers Journal, Tasks and Knowledge as compiled RetroWork modules.
The [framework assessment](designs/retrowork-assessment.md) covers the integration.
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
