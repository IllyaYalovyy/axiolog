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

## Work with tabs

Click a sidebar destination to open its workbench tab. Click it again to
return to the same tab with its draft, filters and scroll position. Keep
a note open with **Open tab** beside the heading. In the section tab,
click the text to edit or **Show day** to open the surrounding journal.
Quick access links and tag badges also open named tabs.

Use **Duplicate tab** to compare views. For example, leave one task report
on **Completed · Last month** and change the second to **Planned · Next
quarter**. Duplication copies the view and search. It leaves an unfinished
draft in its original tab. The tabs share the same Markdown files, and a
save updates other views without replacing their drafts.

| Shortcut | Action |
|---|---|
| **Ctrl+T** or **+** in the toolbar | Open another journal tab for writing |
| **Ctrl+Tab** | Return to the last used tab |
| **Ctrl+Page Up** / **Ctrl+Page Down** | Select the previous or next tab |
| **Ctrl+W** | Close the current tab |
| **Ctrl+K** | Search the current tab |
| **Ctrl+1** through **Ctrl+4** | Return to Journal, Open tasks, Today or Knowledge base |

An asterisk marks a tab with an unsaved edit or a pending write. Save or
cancel the draft before closing its tab. A normal restart restores the
open tabs, active destination, view queries and report periods. Drafts,
scroll positions and selected graph nodes stay in memory for the current
session. A tab keeps its opening title if you rename the source section.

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
- For a journal-wide search, press **Ctrl+1** then **Ctrl+K**. Results show
  whole sections, so `review estimate` can match words in different
  paragraphs of the same section.
- **Ctrl+R** reloads external changes. If a save conflicts, copy the draft,
  cancel the edit, refresh and reopen the updated entry.

## Quick access

Use **Pin** beside a section heading to keep its source one click away.
Use **Pin view** above the results to save a live search, task list or
report. Give the shortcut a short name and press **Enter** or **Save pin**.

| Shortcut | What to pin |
|---|---|
| Onboarding steps | The journal section with the checklist |
| Project A repos | A Knowledge base search for `#project=a #repo` |
| Client B contacts | A Knowledge base search for `#client=b #contact` |
| Work underway | **In progress**, optionally filtered by project |
| Quarterly plan | **Task reports → Planned → Next quarter** |

Search pins rerun the query when opened. Relative periods roll forward with
the calendar. A global Graph search can be saved. A selected graph node
uses a temporary index ID, so use its source section for a durable shortcut.

To rename a shortcut, open its section or view and pin it again. Click
**×** in the sidebar to remove a shortcut. The notes stay in place.
Shortcuts are personal to the journal's workbench session, stored in
`.axiolog/session.json`. Axiolog updates a section pin when you change
the heading in the app. Moving or renaming the section externally can
break the link. Pin it again at the new location.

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

### Linking facts

Open **Knowledge base → Graph** or choose **Graph** beside a statement in
**Facts & decisions**. The graph already connects records to their facts,
decisions and tasks, and each of those to its tags. Follow a tag to see
the other statements classified under it.

For a specific relationship across days, put an ID at the end of a
statement. For example, these lines can live in different sections.

```markdown
Fact: [[Client A]] needs offline access. ^offline
Fact: The train route has no coverage. [[supports::^offline]]
Decision: Store changes locally. [[based-on::^offline]] ^storage
- [ ] Test recovery after reconnecting [[^storage]]
```

Select the first fact to see the supporting fact and the decision as
backlinks. Select **Client A** to find other mentions of that concept.
**→** points from the selected node to a result. **←** points back to
the selected node. **Back** restores the previous search and page.
**Open source** returns to the journal. The date and line in Graph refer
to the Markdown file.

- **Add link ID** prepares an edit with a suggested ID selected. Replace
  it with a memorable name and save. **Copy link** copies `[[^offline]]`
  for pasting into another fact, task or note. **Cite in decision** starts
  a new draft with the relationship filled in.
- IDs and relationship names accept ASCII letters, digits, hyphens and
  underscores. They ignore case. Keep IDs unique across the journal and
  preserve them when moving or rewording a statement. Renaming an ID
  requires updating the references to it.
- Use **Insert → Concept** for `[[Client A]]` or **Insert → Fact link**
  for `[[^offline]]`. A concept groups mentions by name, ignoring case and
  repeated spaces. Text inside inline code and fenced examples stays literal.

### Searching the graph

Press **Ctrl+K** in Graph to search all nodes or filter the links of the
selected node. Combine words, tags and filters in one query. Select a
type button again to clear it.

| Query | Matches |
|---|---|
| `type:fact #project-b #client=acme offline` | Individual facts matching both tags and the word prefix |
| `type:concept client` | Named concepts containing a word starting with “client” |
| `type:decision rel:based-on` | Decisions with an outgoing `based-on` link in global search |
| `rel:supports` | In a selected node's links, support relationships in either direction |
| `type:missing` | Referenced IDs without a definition |
| `type:ambiguous` | Duplicate IDs. Select one to review all candidates |

The graph is a local index derived from the Markdown. It rebuilds on launch
and updates after saves or refreshes. Axiolog never chooses between duplicate
definitions. A citation records the author's relationship between statements
and makes no judgment about its validity.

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

## Attachments

Choose **Attach** in a note or task and select one or more files. Axiolog
copies them into the vault’s `assets/` directory immediately and appends
relative Markdown links to your draft. Save the entry as usual.

```markdown
![Screenshot](../assets/Screenshot.png)

[Review notes](../assets/Review%20notes.pdf)
```

Click a saved picture to zoom with **−** and **+**. **Fit** resets the view,
**Open file** uses the desktop viewer and **Close** returns to your notes.
Task images appear as small thumbnails. Other attachments open directly
in the desktop app associated with the file.

You can also write local links yourself. Relative paths start in `journal/`.
Absolute paths and local `file:` URLs work on the same machine. Automatic
image previews stay inside the vault. Axiolog does not fetch remote images.

Keep `assets/` with `journal/` when moving or backing up your notes. Duplicate
filenames get a numeric suffix. Canceling a draft or removing a link leaves
the copied file in place.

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

### In progress and task reports

Choose **Start** on an open task to put it in **In progress**. **Pause**
returns it to the backlog. Checking the box completes it. Reopening keeps
the previous completion in its history. You can also capture a single task
directly in **In progress** to start it today.

Open **Task reports**, pick a report and choose a calendar month or quarter.
**Previous** and **Next** move one period at a time. Search within the
report by text or tags such as `#project=a #client=b`. **Source** opens the
original task for editing.

| Question | Report and period | Included tasks |
|---|---|---|
| What was in progress last month? | In progress · Last month | Work intervals overlapping the month, including the day work stopped |
| What did I finish last month? | Completed · Last month | Tasks completed then, even if later reopened |
| What is planned for next quarter? | Planned · Next quarter | Currently open tasks with a scheduled date in that quarter |

Each task counts once. The date column shows matching activity clipped to
the period. The plan reflects current schedules. A deadline alone does
not put a task in the plan.

```markdown
- [x] Review migration started:: 2026-11-26 paused:: 2026-12-02 started:: 2026-12-09 completed:: 2026-12-10
- [ ] Prepare rollout scheduled:: 2027-01-14
```

The buttons append dated properties to the Markdown checkbox. Reopening
adds `reopened:: YYYY-MM-DD`. Axiolog also dates an existing checkbox
flipped in the editor when its text is unchanged and uniquely identifiable.
When editing externally, include the dates yourself. Older undated checkmarks
remain in **Completed**. Reports never assume that the note date was the
completion date. Removing a task or its properties removes that history.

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
[knowledge design](designs/RFC-003-knowledge.md),
[structured tags and editing](designs/RFC-004-knowledge-editor.md),
[knowledge graph](designs/RFC-005-knowledge-graph.md),
[quick access and reports](designs/RFC-006-quick-access-and-task-reports.md),
[workbench tabs](designs/RFC-007-workbench-tabs.md) and
[attachments](designs/RFC-008-attachments.md)
for the design decisions.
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
