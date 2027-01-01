# Axiolog

Axiolog is a local Markdown journal for Linux. Write a note, add a task and
get back to work. When you need the context weeks later, search across days
and follow the task or decision back to the entry where it started.

[Download for Linux](https://github.com/IllyaYalovyy/axiolog/releases/latest) ·
[User guide](docs/guide.md) ·
[Support Axiolog on GitHub Sponsors](https://github.com/sponsors/IllyaYalovyy)

## Why we're building it

A scratchpad is easy to keep up with during a meeting or while debugging.
The hard part comes later. Which workaround did we try? Why did we choose
it? What did I promise to follow up on?

Axiolog keeps capture simple and gives you a way to organize what matters
later. The same Markdown entry appears in the journal, task lists and
knowledge base. Editing it in one place updates the others.

## What we're focusing on

- **Fast capture.** Save a thought with **Ctrl+Enter**. Axiolog adds a
  timestamp. Use headings when you need structure.
- **Tasks with context.** Turn a line into a checkbox, schedule it or track
  work in progress. Review completed work and upcoming plans by month or quarter.
- **Reusable checklists.** Pin a packing list or routine, check items as you
  go and reset it for next time. Task reports stay focused on your work.
- **A searchable knowledge base.** Combine tags like `#project=atlas #cloud=aws`.
  Mark facts and decisions, link the evidence and explore connections in the graph.
- **Developer notes.** Keep code, Mermaid diagrams, links, zoomable screenshots
  and file attachments alongside the explanation.
- **Quick access.** Pin a section or a live search. Keep references in separate
  tabs while you write.

Your daily files live in `journal/` and attached files in `assets/`. Both
stay on your machine. You can read the Markdown in any editor. No account
or AI service is required.

## Install

Download the matching x86-64 package from [GitHub Releases](https://github.com/IllyaYalovyy/axiolog/releases/latest).
Run the command for your system from the download directory.

| System | Command |
|---|---|
| Fedora 44 | `sudo dnf install ./axiolog-*.fc44.x86_64.rpm` |
| Fedora 45 | `sudo dnf install ./axiolog-*.fc45.x86_64.rpm` |
| Ubuntu 24.04 or newer | `sudo apt install ./axiolog_*_amd64.deb` |

Launch **Axiolog** from the desktop menu to open `~/Axiolog`. To choose
a different folder, run `axiolog ./my-notes`. Back up existing notes before
editing. See the [guide](docs/guide.md) for the file format and shortcuts.

## Build from source

Axiolog uses Rust 1.100+, [just](https://github.com/casey/just) and the
Linux build dependencies of [RetroWork](https://github.com/IllyaYalovyy/RetroWork).
Cargo fetches the pinned framework revision. Running the app requires a
graphical session and a working GPU driver.

```sh
just build
just install
just check
just artifacts
```

`just install` uses `~/.local` by default. `just artifacts` writes two RPMs,
a DEB and SHA256SUMS to `dist/<version>/`.
Packaging on x86-64 Linux uses Python 3.11+, curl, binutils, desktop-file-utils,
rpm-build, cpio and dpkg-deb. The first package build downloads a checksum-pinned
Ubuntu glibc for linking. Each distribution supplies its own runtime libraries.

See [Contributing](CONTRIBUTING.md) for versioning and [the design notes](designs/)
for implementation details. Axiolog is licensed under [GPL-3.0-only](LICENSE).
