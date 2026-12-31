# Product Vision: Rust-Based Journal Note-Taking Application

> **Axiolog** · See the [desktop design](designs/RFC-001-desktop-journal.md),
> [journal sections](designs/RFC-002-journal-sections.md) and [usage guide](README.md). This original vision uses the working name
> `jot`. Axiolog uses RetroWork and GPUI, treats tasks as a primary workflow,
> keeps AI optional and defers mobile support. Earlier alternatives and
> performance budgets below are planning material.

---

## Table of Contents

1. [Problem Statement](#1-problem-statement)
2. [Product Vision](#2-product-vision)
3. [Core Paradigm](#3-core-paradigm)
4. [Design Principles](#4-design-principles)
5. [Feature Set — MVP](#5-feature-set--mvp)
6. [Feature Set — Post-MVP Roadmap](#6-feature-set--post-mvp-roadmap)
7. [AI Integration](#7-ai-integration)
8. [Architecture Overview](#8-architecture-overview)
9. [Data Model](#9-data-model)
10. [Storage & File Format](#10-storage--file-format)
11. [Cross-Platform Strategy](#11-cross-platform-strategy)
12. [Technology Choices](#12-technology-choices)
13. [Performance Goals](#13-performance-goals)
14. [Development Plan](#14-development-plan)
15. [Non-Goals & Anti-Patterns](#15-non-goals--anti-patterns)
16. [Open Questions](#16-open-questions)

---

## 1. Problem Statement

A specific workflow exists that no current tool serves well:

1. **Journal-style capture.** The user opens the app and writes. Notes accumulate as a continuous stream anchored to timestamps — not one isolated page per calendar day. A single day may have zero entries or fifty. The journal is the default surface, not a feature buried in a menu.

2. **Structured retrieval.** Notes are useless if you can't find them. The user needs full-text search that returns results in under 100ms for a 50,000-block corpus, plus structured access via tags, backlinks, and task state (TODO/DOING/DONE).

3. **Plain files.** The user's data must be readable markdown files on their filesystem. No proprietary database, no opaque binary blob, no migration tool required to leave. If the application disappears tomorrow, the notes remain fully usable in any text editor.

4. **AI as a retrieval and organization tool.** The user has thousands of notes spanning years. They need semantic search ("what did I write about X last quarter?"), automatic link/tag suggestions, and the ability to feed their notes into an LLM context (RAG) without uploading everything to a third-party service.

5. **Speed.** The application must feel instant. Startup under 200ms. Keystroke-to-render under 16ms. Search under 100ms. Anything slower and the user reaches for a plain text file instead.

6. **Cross-platform.** The user works on Linux desktop, macOS laptop, and a phone. The same notes, the same features, the same speed — everywhere. Mobile is not a degraded afterthought.

### Why build it

No existing tool satisfies all six requirements simultaneously. The tools that get the paradigm right (journal + blocks + links + markdown) are built on slow runtimes (Electron/ClojureScript, web tech), have accumulated feature sprawl that degrades core performance, and treat AI and mobile as bolt-on concerns rather than architectural foundations.

Building from scratch in Rust with these six requirements as hard constraints from day zero is the only path to a tool that meets them all without compromise.

---

## 2. Product Vision

A journal-first note-taking tool where the primary interaction is: open → write → close. Notes are markdown files on the user's filesystem. The application builds a graph of connections (links, tags, references) and a search index on top of those files. AI capabilities (semantic search, RAG, organization suggestions) operate on the local index and are available without network access when using local models.

### What it is

- A **capture tool**: optimized for getting thoughts down fast, anchored to time
- A **retrieval tool**: find anything you wrote via text search, semantic search, tags, links, or task state
- A **thinking tool**: connections between notes surface automatically through backlinks and AI suggestions
- A **personal knowledge base**: your notes become a corpus you can query with natural language

### Who it's for

Engineers, researchers, and knowledge workers who:
- Write notes daily as part of their workflow
- Need to retrieve specific information from months/years of accumulated notes
- Want their data in plain files they control
- Work across multiple devices and operating systems
- Want AI to help them find and connect information, not generate content for them

### What it produces

Given a directory of markdown files, the application maintains:
- A full-text search index (rebuilt from files on demand, <5s for 50k blocks)
- A graph index (page→page links, tag→block associations, block→block references)
- A vector embedding index (for semantic search and RAG)
- A task index (TODO states across all files)

All indexes are derived artifacts. Deleting them loses nothing — they rebuild from the markdown source.

### The core loop

1. User opens app → journal view appears with cursor ready
2. User types a block (a bullet point, a paragraph, a TODO)
3. Blocks are saved to a markdown file immediately (no explicit save action)
4. Links (`[[page]]`), tags (`#tag`), and task markers (`TODO`/`DONE`) are parsed in real-time and update the indexes
5. User searches, browses backlinks, or asks AI a question about their notes
6. User closes app → nothing to do, everything is already persisted

### Monetization model

The application itself is free and open-source. Potential paid service: device-to-device sync via an ephemeral relay server (see §6.1). No user data is stored long-term on any server we operate.

---

## 3. Core Paradigm

### The journal is the default writing surface

When the user opens the application, they see the journal — a reverse-chronological stream of blocks grouped by date. The journal is not a "daily note" (one page titled with today's date). It is a continuous append-only stream where each entry carries a timestamp. Multiple entries per day are normal. Zero entries on a given day produces no empty page.

On disk, journal entries are stored in date-partitioned files (see §10 for format). The application presents them as a unified stream regardless of file boundaries.

### Blocks are the atomic unit

Every piece of content is a block. A block is:
- One or more lines of markdown text
- Indented under a parent block (tree structure) or at root level
- Addressable by a stable ID (for linking and referencing)
- The unit of tagging, linking, and task state

Blocks nest. A block can contain child blocks, forming an outline. The nesting is represented by indentation in the markdown file (bullet list syntax).

```markdown
- This is a root block
  - This is a child block
    - This is a grandchild
- Another root block
```

### Pages are named containers

A page is a named collection of blocks stored in a single markdown file. Pages are created explicitly by the user or implicitly when a `[[link]]` target doesn't exist yet. The page name maps directly to the filename (`page-name.md`).

The journal is a special case: it is a sequence of pages partitioned by date, but presented as a single stream in the UI.

### Bidirectional links

A reference `[[Page Name]]` in any block creates a forward link to that page. The target page automatically shows all blocks that reference it (backlinks). This requires no user action beyond writing the link — the index maintains the reverse mapping.

Links are case-insensitive for matching (`[[rust]]` and `[[Rust]]` resolve to the same page). The canonical filename uses the first-seen casing.

### Tags

`#tag` in a block associates that block with the tag. Tags are queryable: "show me all blocks tagged `#project-x`." Tags are distinct from page links — `#project-x` does not create a page called "project-x" unless the user explicitly does so.

**OPEN:** Should tags also create pages (like Logseq) or remain a lightweight label system (no page, just a filterable attribute)? Trade-offs:
- Tags-as-pages: more powerful (tag pages can have their own content), but creates page sprawl
- Tags-as-labels: simpler, faster, no clutter, but less flexible

Decision deferred to implementation of §5.6.

### Tasks

A block can carry task state. Syntax: `TODO`, `DOING`, `DONE` as a prefix marker.

```markdown
- TODO Write the parser module
- DOING Review the data model RFC
- DONE Set up the project repository
```

Tasks are indexed and queryable: "show all TODO blocks", "show all DOING blocks tagged #work". Task state transitions are a single-keystroke operation in the UI.

**OPEN:** Additional states beyond TODO/DOING/DONE? Trade-off: more states = more expressive but more complex UI and harder to keep consistent. Start with three, extend later if needed.

### The graph emerges from usage

The user never explicitly "organizes" their notes into a hierarchy. Structure emerges from:
- Links between pages (graph edges)
- Tags on blocks (filterable sets)
- The time axis (journal ordering)
- Backlinks (reverse edges)

There are no folders in the conceptual model. The filesystem may use directories for partitioning (§10), but the user interacts with a flat namespace of pages plus the journal stream.

### No explicit save

Every keystroke that modifies a block is persisted immediately (or within a debounce window of ≤500ms). There is no save button, no unsaved-changes state, no data loss on crash beyond the current debounce window.

---

## 4. Design Principles

These are ranked. When two principles conflict, the higher-ranked one wins.

### P1. Markdown files are the source of truth

All user data lives in `.md` files on the filesystem. Every other data structure (indexes, caches, embeddings) is derived and disposable. If the application's internal state diverges from the files, the files win. The user can edit files externally with any text editor and the application must detect and reconcile changes on next read.

**Consequence:** The application cannot store information that isn't representable in markdown. Block IDs, for example, must be encoded in the file (see §9) or be deterministically derivable from content + position.

**Trade-off:** This limits what metadata the system can track. Rich state that doesn't serialize cleanly to markdown (e.g., collapse state, cursor position, view preferences) must live in a separate non-authoritative config/state file.

### P2. Speed is a hard constraint, not a goal

Performance targets in §13 are pass/fail criteria, not aspirations. A feature that cannot meet the latency budget does not ship — it gets redesigned or cut. This applies to every platform, including mobile.

**Consequence:** Architectural choices that trade latency for developer convenience (garbage-collected runtimes, interpreted languages in the hot path, synchronous I/O on the UI thread) are rejected regardless of other benefits.

### P3. Local-first, offline-first

The application must be fully functional with no network connection. All features — including AI (when using local models) — work offline. Network is used only for: sync relay (§6.1), remote LLM API calls (optional, user-configured), and update checks.

**Consequence:** The default AI configuration must include a local inference path. Users who want faster/better AI can opt into API calls, but the zero-config experience requires no account and no internet.

### P4. Do fewer things, completely

Every feature in MVP (§5) must be finished: fast, reliable, well-integrated, and tested. A half-implemented feature is worse than a missing one — it creates maintenance burden and user confusion. If a feature can't be done well within the current phase, it moves to post-MVP (§6).

**Consequence:** The feature set is deliberately small. The application will lack capabilities that users expect from mature tools. This is acceptable. Shipping a fast, reliable core that handles journal + pages + links + tags + tasks + search is more valuable than shipping everything poorly.

### P5. Cross-platform means equal citizens

Every supported platform gets the same core functionality and the same performance targets. "Works on mobile" means the full feature set at full speed, not a read-only viewer or a degraded web wrapper.

**Consequence:** The UI layer must be designed for platform parity from the start (§11). This constrains UI framework choices — anything that doesn't run well on both desktop and mobile is disqualified.

**Trade-off:** Platform-native look-and-feel may be sacrificed for parity. A single cross-platform UI framework may look slightly non-native on each platform. This is acceptable if performance and functionality are equal.

### P6. AI is infrastructure, not a feature

AI capabilities (embeddings, semantic search, RAG) are built into the core library, not bolted on as a plugin or optional module. The indexing pipeline always produces vector embeddings alongside the text index. AI readiness is an architectural property, not a feature flag.

**Consequence:** The embedding model and vector index are part of the core dependency set. This increases binary size and build complexity. Acceptable because AI retrieval is a primary use case, not an add-on.

**Trade-off:** Users who don't want AI still pay the cost (disk space for embeddings, CPU for indexing). Mitigation: lazy embedding generation — only compute embeddings when the user first triggers a semantic query or explicitly enables background indexing.

### P7. User owns everything

No account required. No telemetry. No phone-home. No server dependency for core functionality. The user's files never leave their device unless they explicitly configure sync or a remote LLM API. The application ships with zero network calls in its default configuration (except optional update checks, which are opt-in).

**Consequence:** We cannot collect usage data to guide product decisions. Feature prioritization relies on explicit user feedback channels (GitHub issues, forums). This is acceptable.

---

## 5. Feature Set — MVP

Everything listed here must be fully implemented, tested, and performant before the product is usable. Nothing else ships until these are done.

### 5.1 Journal

The default view. A reverse-chronological stream of blocks grouped by date headers.

**Behavior:**
- On open, the cursor is positioned at the top of today's section, ready to type
- Each block is timestamped (at minimum to the minute: `2026-04-30 15:08`)
- Scrolling down reveals older entries continuously (virtual scrolling, not full DOM/widget render)
- Date headers are inserted automatically when the date changes; no user action required
- Empty dates produce no header — the stream skips from the last entry of one day to the first entry of the next

**On disk:** Journal entries map to files partitioned by time period (see §10). The UI stitches them into a single stream.

**OPEN:** Timestamp granularity — minute-level vs. block-creation-time (sub-second). Minute is simpler to display and sufficient for most use cases. Sub-second enables precise ordering when multiple blocks are created rapidly. Start with minute; revisit if ordering ambiguity becomes a problem.

### 5.2 Pages

Named containers of blocks. Each page is one `.md` file.

**Behavior:**
- Created explicitly (user action: "new page") or implicitly (writing `[[Page Name]]` creates the target if it doesn't exist)
- Page name = filename (slugified: spaces → hyphens, lowercase, no special chars beyond `-` and `_`)
- Pages are listed in a sidebar/index, searchable by name
- Opening a page shows its blocks in document order
- A page has a "linked references" section at the bottom: all blocks from other pages/journal that link to it

**Constraints:**
- Page names must be unique (case-insensitive)
- Maximum page name length: 200 characters (filesystem compatibility)
- No nested folders in the page namespace — flat structure (see §3)

### 5.3 Blocks

The atomic content unit. Every piece of text the user writes is a block.

**Structure:**
- ID: stable, unique identifier (see §9.1 for ID strategy)
- Content: one or more lines of markdown
- Parent: optional reference to parent block (for nesting)
- Children: ordered list of child blocks
- Metadata: timestamp, task state (optional), tags (parsed from content)

**Behavior:**
- Created by pressing Enter (new sibling) or Tab+Enter (new child)
- Indentation creates parent-child relationships
- Blocks can be collapsed (hide children) — collapse state is UI-only, not persisted in markdown
- Blocks can be moved (drag, keyboard shortcuts) — reorders within the file
- Blocks can be referenced from other blocks via `((block-id))` syntax

**Rendering:** Blocks render their markdown content inline. A block containing `**bold** and a [[link]]` renders with bold formatting and a clickable link.

### 5.4 Markdown editing

The editor operates on blocks, not files. Each block is an independent markdown editing context.

**Supported markdown subset for MVP:**
- Headings (`#` through `######`) — within a block, these affect rendering but don't create page structure
- Bold, italic, strikethrough, code (inline)
- Code blocks (fenced, with language hint for syntax highlighting)
- Bullet lists (the primary structure — blocks ARE bullets)
- Numbered lists
- Links: `[[internal page]]`, `[text](url)`, bare URLs
- Images: `![alt](path-or-url)` — rendered inline
- Block quotes
- Horizontal rules
- Tables (GFM syntax)

**Not in MVP:** footnotes, math/LaTeX, diagrams, embedded media playback.

**Editing mode:** Clicking a block enters edit mode for that block (plain text with markdown syntax visible). Clicking away or pressing Escape renders it. Keyboard navigation moves between blocks without mouse.

**OPEN:** Live preview (render as you type, WYSIWYG-ish) vs. two-mode (edit shows source, view shows rendered). Trade-offs:
- Live preview: smoother UX, harder to implement correctly (cursor positioning in rendered content)
- Two-mode: simpler to build, familiar to markdown users, jarring mode switch

Start with two-mode for MVP. Live preview is a post-MVP enhancement.

### 5.5 Bidirectional links

`[[Page Name]]` syntax creates a link to a page and registers a backlink.

**Behavior:**
- Typing `[[` triggers autocomplete with existing page names
- If the target page doesn't exist, the link renders differently (e.g., dimmed or dashed underline) and clicking it creates the page
- The target page's "linked references" section shows the source block (with surrounding context — parent block + siblings)
- Renaming a page updates all `[[links]]` that reference it across all files

**Index:** A bidirectional link index maps `page → set of (source_file, source_block_id)`. Rebuilt from files on startup; updated incrementally on edits.

### 5.6 Tags

`#tag-name` in a block associates that block with the tag.

**Behavior:**
- Tags are extracted during parsing (regex: `#[a-zA-Z0-9_-]+`, not preceded by `&` or inside a URL)
- Clicking a tag shows all blocks with that tag (across journal and pages), reverse-chronological
- Tags appear in a sidebar section listing all tags with block counts
- Tags support hierarchy via `/` separator: `#project/backend`, `#project/frontend`. Querying `#project` returns all blocks tagged with any `#project/*` subtag.

**Decision:** Tags are labels, not pages. A tag does not create a page. This keeps the page namespace clean and tags lightweight. If a user wants a page for a concept, they create a page and link to it. Tags are for categorization; pages are for content.

**Trade-off:** Users cannot write content "on" a tag (no tag page to put notes in). Mitigation: create a page with the same name as the tag and link to it manually. This is explicit and avoids the ambiguity of "is this a tag or a page?"

### 5.7 TODOs / task management

Blocks can carry task state via prefix markers.

**States:** `TODO`, `DOING`, `DONE`

**Syntax in markdown:**
```markdown
- TODO Buy groceries
- DOING Write parser module
- DONE Set up CI pipeline
```

**Behavior:**
- A dedicated "Tasks" view shows all blocks with task state, filterable by state and tag
- Clicking a task state cycles it: TODO → DOING → DONE → (no state)
- Keyboard shortcut toggles task state on the current block
- Tasks inherit context from their location (which page/journal date, parent blocks, tags)
- Completed tasks (`DONE`) remain in place in the file; they are not moved or archived automatically

**Queries (MVP level):**
- All TODOs (optionally filtered by tag)
- All DOING
- All tasks created/completed in a date range (requires timestamp on state change)

**OPEN:** Should state transitions be timestamped in the file? E.g., `DONE [2026-04-30]`. Trade-offs:
- Yes: enables "completed this week" queries, adds clutter to markdown
- No: simpler files, but lose temporal information about task completion

Lean toward yes — the timestamp is small and the query capability is high-value.

### 5.8 Search

Two search modes: keyword (full-text) and structured (filters).

**Full-text search:**
- Indexed using an inverted index over all block content
- Returns results ranked by relevance (TF-IDF or BM25)
- Results show the matching block with highlighted terms, plus its page/journal context
- Latency target: <100ms for a 50,000-block corpus
- Supports quoted phrases (`"exact match"`), boolean operators (`AND`, `OR`, `NOT`)

**Structured search (filters):**
- `tag:#work` — blocks with this tag
- `state:TODO` — blocks with this task state
- `page:meeting-notes` — blocks on this page
- `date:2026-04` — blocks from this month (journal entries)
- `link:[[Project X]]` — blocks that link to this page
- Filters are combinable: `tag:#work state:TODO date:2026-04`

**UI:** A single search bar that accepts both free text and filter syntax. Typing plain text does full-text search. Prefixing with filter keywords activates structured mode. Both can be combined: `parser bug tag:#backend state:TODO`.

**Index updates:** Incremental. When a file changes, only that file's blocks are re-indexed. Full reindex on first startup or when index is missing/corrupt.

### 5.9 Linked references (backlinks view)

Every page and every tagged block shows its incoming references.

**Behavior:**
- At the bottom of each page: "N linked references" — expandable list of blocks from other locations that contain `[[this page]]`
- Each reference shows: the source block content, its parent block (for context), and the source page/journal date
- References are grouped by source page
- Clicking a reference navigates to that block in its original context

**Not in MVP:** A visual graph view (nodes and edges). The backlinks list is the textual equivalent and is sufficient for MVP. Visual graph is §6.8.

---

## 6. Feature Set — Post-MVP Roadmap

Features listed here are explicitly deferred. They are documented to ensure MVP architecture does not accidentally preclude them. Each entry states what it is, why it's deferred, and what MVP must not do to keep the door open.

### 6.1 Sync

**What:** Device-to-device synchronization of the markdown file set. A relay server buffers encrypted data ephemerally (hours, not days) to bridge devices that are not online simultaneously. No long-term storage on any server. User is responsible for backups.

**Why deferred:** Sync is a hard distributed systems problem. Conflict resolution for concurrent edits to the same block across devices requires careful design. Shipping sync poorly (data loss, silent conflicts) is worse than not shipping it.

**MVP must not:** Embed device-specific state (absolute paths, machine IDs) in the markdown files. Block IDs must be globally unique (UUIDs), not sequence numbers that would collide across devices.

**Business model:** Paid feature. The relay server has operational cost. The application itself remains free. Users who only use one device or sync via their own mechanism (git, Syncthing, iCloud Drive) pay nothing.

**OPEN:** Conflict resolution strategy — CRDT-based merge at block level vs. last-writer-wins per file vs. manual conflict markers (git-style). Each has different complexity and data-loss characteristics. Decision deferred until sync design phase.

### 6.2 Templates

**What:** Predefined block structures that can be inserted with a command. Example: a "meeting notes" template that inserts blocks for attendees, agenda, action items.

**Why deferred:** Templates are syntactic sugar over block insertion. They don't require architectural support — just a template storage format and an insertion command. Low risk, low urgency.

**MVP must not:** Nothing specific. Templates are purely additive.

### 6.3 Properties / metadata on blocks

**What:** Key-value pairs attached to blocks, stored inline in markdown. Syntax TBD (candidates: `property:: value` on a line within the block, or YAML frontmatter for page-level properties).

**Why deferred:** Properties enable powerful queries but require decisions about syntax, indexing, and type system (are values strings only? dates? numbers?). Getting this wrong pollutes the markdown format permanently.

**MVP must not:** Use the `property:: value` syntax for any other purpose. Reserve it.

### 6.4 Advanced queries

**What:** A query language that combines filters, properties, date math, and aggregation. Example: "all TODO blocks tagged #work with property `priority:: high` created in the last 7 days, sorted by creation date."

**Why deferred:** Depends on §6.3 (properties). The query language design is non-trivial and benefits from real usage data — seeing what users actually want to query after using MVP search (§5.8) for a while.

**MVP must not:** Design the search index in a way that precludes property-based filtering later. The index should be extensible to arbitrary key-value pairs per block.

### 6.5 PDF annotation

**What:** Open a PDF, highlight text, and have those highlights appear as blocks linked to the source PDF (with page number and coordinates).

**Why deferred:** Requires a PDF renderer, annotation storage format, and significant UI work. Orthogonal to the core note-taking loop. High effort, niche audience.

**MVP must not:** Nothing specific. This is fully additive.

### 6.6 Plugin / extension system

**What:** Third-party code that extends the application's behavior — custom commands, renderers, data sources, export formats.

**Why deferred:** Plugin APIs are extremely hard to get right. A premature API becomes a permanent maintenance burden. The internal architecture must stabilize before exposing extension points.

**MVP must not:** Tightly couple the UI to the core in ways that prevent inserting extension hooks later. The core library (§8.1) should have clean module boundaries that a future plugin system can hook into.

### 6.7 Collaboration

**What:** Multiple users editing the same set of notes. Real-time or near-real-time.

**Why deferred:** Requires sync (§6.1) plus access control, presence, and conflict resolution for concurrent edits to the same block. Order-of-magnitude more complex than single-user sync.

**MVP must not:** Assume single-user in the file format. Block IDs should be globally unique. File format should tolerate concurrent appends (append-only journal entries are naturally conflict-free).

### 6.8 Graph visualization

**What:** A visual node-and-edge view of pages and their link relationships. Interactive: click a node to navigate, zoom, filter by tag.

**Why deferred:** The backlinks list (§5.9) provides the same information in text form. Visual graph is useful for exploration but not essential for daily workflow. Requires a graph layout algorithm and a canvas renderer — significant UI effort for a "nice to have."

**MVP must not:** Nothing specific. The link index (§5.5) already contains all data needed to render a graph later.

### Priority order (tentative)

If resources allow post-MVP work, the likely order is:

1. Properties (§6.3) — unlocks advanced queries
2. Advanced queries (§6.4) — high user value once properties exist
3. Templates (§6.2) — low effort, immediate usability gain
4. Sync (§6.1) — high demand, high complexity
5. Graph visualization (§6.8) — visual appeal, moderate effort
6. Plugin system (§6.6) — only after architecture stabilizes
7. PDF annotation (§6.5) — niche
8. Collaboration (§6.7) — only after sync is proven

---

## 7. AI Integration

AI serves three functions in this application: retrieval (find relevant notes), organization (suggest connections), and synthesis (answer questions using notes as context). All three depend on the same infrastructure: an embedding index over the block corpus.

### 7.1 Embedding pipeline

Every block gets a vector embedding. The embedding represents the semantic content of the block for similarity search and RAG context retrieval.

**Indexing strategy:**
- Embeddings are computed lazily on first semantic query, or eagerly in background if the user enables it
- Incremental: when a block changes, only that block's embedding is recomputed
- Batch: on first run (or after index deletion), all blocks are embedded. For 50,000 blocks at ~50 tokens each, this is ~2.5M tokens. With a local model at ~1000 tokens/sec on CPU, full reindex takes ~40 minutes. With GPU or a cloud API, under 2 minutes.
- Embeddings are stored in a local vector index file (see §10.4)

**Embedding unit:** One block = one embedding. For short blocks (<10 tokens), concatenate with parent block to provide context. For very long blocks (>512 tokens), chunk at sentence boundaries and store multiple embeddings pointing to the same block ID.

**Model:**
- Default: a small, fast embedding model that runs locally on CPU (candidate: `all-MiniLM-L6-v2`, 384 dimensions, ~80MB, ~1000 blocks/sec on modern CPU)
- Optional: user-configured API endpoint for higher-quality embeddings (OpenAI `text-embedding-3-small`, Cohere, etc.)

**OPEN:** Embedding model format — ONNX runtime vs. candle (pure Rust) vs. llama.cpp-style GGUF. Trade-offs:
- ONNX: mature, fast, large dependency, C++ runtime
- Candle: pure Rust, smaller dependency tree, less mature, fewer model options
- GGUF/llama.cpp: primarily for generative models, not ideal for embeddings

Lean toward ONNX for embeddings (proven, fast) and candle/llama.cpp for generative inference.

### 7.2 Semantic search

User types a natural-language query. The system embeds the query and returns the top-N blocks by cosine similarity.

**Behavior:**
- Triggered explicitly (separate from keyword search in §5.8) — e.g., a "semantic" prefix or a dedicated UI element
- Returns ranked blocks with similarity scores
- Results show block content, source page/journal date, and relevance score
- Latency target: <500ms for query embedding + top-50 retrieval from 50k vectors (ANN search, not brute force)

**Integration with keyword search:** The search bar (§5.8) supports both modes. Keyword search is the default (faster, exact). Semantic search is opt-in per query. A future enhancement could blend both (hybrid search with reciprocal rank fusion), but MVP keeps them separate.

### 7.3 RAG (Retrieval-Augmented Generation)

The user asks a question in natural language. The system retrieves relevant blocks via semantic search, assembles them into a context window, and sends the question + context to an LLM for a synthesized answer.

**Pipeline:**
1. Embed the user's question
2. Retrieve top-K blocks by similarity (K = 10–30, tunable)
3. Rank/filter retrieved blocks (remove duplicates, low-relevance results below threshold)
4. Assemble prompt: system instruction + retrieved blocks (with source attribution) + user question
5. Send to LLM, stream response back to UI
6. Display answer with citations (clickable links to source blocks)

**LLM backends (user-configured):**
- Local: llama.cpp-compatible GGUF model running in-process or as a local server. Requires 4–16GB RAM depending on model size. Slow on CPU-only machines (acceptable for async queries).
- Remote API: OpenAI, Anthropic, or any OpenAI-compatible endpoint. Requires API key. Faster, higher quality, but data leaves the device.
- None: RAG disabled. Semantic search still works (embeddings are local), but no generative answers.

**Privacy boundary:** The embedding index is always local. Only the RAG query step (step 5) sends data to a remote server, and only if the user has configured a remote LLM backend. The prompt contains the user's question + retrieved block content. The user must explicitly opt in to this.

**Context window management:** Retrieved blocks are truncated to fit the model's context window. Priority: most relevant blocks first. If total retrieved content exceeds context budget (e.g., 4096 tokens for a small local model), drop the least relevant blocks.

### 7.4 Organization suggestions

Background analysis that suggests connections the user hasn't made explicitly.

**Capabilities:**
- "Related notes": given the current block/page, show the top-5 semantically similar blocks from elsewhere in the corpus (uses the same embedding index)
- "Suggested links": if a block mentions a concept that matches an existing page name but isn't linked, suggest adding `[[the link]]`
- "Suggested tags": if a block is semantically similar to other blocks that share a tag, suggest that tag

**Behavior:** Suggestions are passive — shown in a sidebar or as subtle inline hints. Never auto-applied. The user accepts or dismisses each suggestion.

**Compute:** Runs on idle (when the user hasn't typed for >5 seconds) or on explicit request. Does not block the editing path.

### 7.5 Architecture

```
┌─────────────────────────────────────────────┐
│                  UI Layer                     │
├─────────────────────────────────────────────┤
│              Core Library (Rust)              │
│  ┌─────────┐  ┌──────────┐  ┌───────────┐  │
│  │ Parser  │  │ Text Idx │  │ Vector Idx│  │
│  └─────────┘  └──────────┘  └───────────┘  │
│  ┌─────────────────────────────────────┐    │
│  │         AI Module                    │    │
│  │  ┌──────────┐  ┌─────────────────┐  │    │
│  │  │Embedder  │  │ LLM Interface   │  │    │
│  │  │(local/API)│  │(local/API)      │  │    │
│  │  └──────────┘  └─────────────────┘  │    │
│  └─────────────────────────────────────┘    │
├─────────────────────────────────────────────┤
│          Filesystem (markdown + indexes)      │
└─────────────────────────────────────────────┘
```

The AI module is part of the core library, not a separate service. It exposes:
- `embed_block(text) → Vec<f32>` (384 or 768 dimensions depending on model)
- `search_similar(query_embedding, top_k) → Vec<(BlockId, f32)>`
- `generate(prompt, config) → Stream<String>`

These are called by the core library internally (for indexing, search, RAG) and can be exposed to the UI for direct user interaction.

### 7.6 Privacy model

| Action | Data leaves device? | Requires config? |
|--------|-------------------|-----------------|
| Embedding (local model) | No | No (default) |
| Embedding (API) | Block text sent to API | Yes (API key) |
| Semantic search | No | No |
| RAG (local LLM) | No | Model file on disk |
| RAG (remote LLM) | Question + retrieved blocks sent to API | Yes (API key) |
| Suggestions | No | No |

Default configuration: everything local, nothing leaves the device. The user must explicitly configure API keys to enable any remote calls. The UI clearly indicates when a query will send data externally.

### 7.7 Resource requirements

| Configuration | RAM | Disk | CPU | GPU |
|--------------|-----|------|-----|-----|
| Embeddings only (local) | +200MB | +80MB (model) + ~75MB (50k vectors × 384 × f32) | Moderate during indexing | Not required |
| RAG with local 7B model | +6GB | +4GB (model file) | Heavy during generation | Recommended |
| RAG with remote API | Negligible | Negligible | Negligible | No |

These are additive on top of the base application. Users on resource-constrained devices (phones, old laptops) can use embeddings-only locally and remote API for generation, or disable AI entirely with no functional loss to the core note-taking features.

---

## 8. Architecture Overview

The system is split into two layers: a Rust core library that owns all data, logic, and AI, and a thin UI shell that renders state and forwards user input. The core is a library (`.so`/`.dylib`/`.dll`/static link), not a separate process.

### 8.1 Core library (`libcore`)

A single Rust crate (or workspace of crates) that provides all non-UI functionality:

| Module | Responsibility |
|--------|---------------|
| `parser` | Markdown → block tree. Extracts links, tags, task state, block IDs. |
| `store` | Read/write markdown files. Watches filesystem for external changes. |
| `index_text` | Full-text inverted index (BM25). Build, update, query. |
| `index_graph` | Link graph: page→page edges, tag→block sets, backlink maps. |
| `index_vector` | Vector embeddings storage and ANN search. |
| `ai` | Embedding model inference, LLM interface (local + remote), RAG pipeline. |
| `query` | Unified query engine: combines text, graph, and vector results. Handles filter syntax from §5.8. |
| `journal` | Journal-specific logic: date partitioning, stream assembly, timestamp management. |
| `sync` | (Post-MVP) Diff, merge, conflict resolution, relay protocol. |

**API surface:** The core exposes a command-based API. The UI sends commands (create block, edit block, search, navigate) and receives state updates (block content changed, search results ready, index updated). No direct struct access across the boundary.

**Threading model:**
- File I/O and indexing run on background threads
- AI inference runs on a dedicated thread (or thread pool for batch embedding)
- The API is thread-safe: commands can be sent from any thread
- State updates are delivered via a callback/channel mechanism to the UI thread

### 8.2 UI shell

A thin layer that:
- Renders the current view (journal, page, search results, task list)
- Captures user input (keystrokes, clicks, gestures)
- Translates input into core commands
- Receives state updates from core and re-renders affected regions

The UI shell contains no business logic. It does not parse markdown, manage indexes, or make decisions about data. If the UI crashes, no data is lost (core has already persisted to disk).

**OPEN:** UI framework choice — see §12.5 for candidates. The architecture is designed so the UI shell is replaceable. Multiple shells can coexist (desktop GUI, TUI, CLI) sharing the same core library.

### 8.3 CLI interface

A separate binary that links `libcore` and exposes commands via stdin/stdout:

```
jot new "Block content here"           # append to today's journal
jot new --page "Page Name" "content"   # append to a page
jot search "query text"                # full-text search
jot search --semantic "query"          # semantic search
jot tasks                              # list all TODOs
jot tasks --tag work --state TODO      # filtered task list
jot ask "What did I write about X?"    # RAG query
jot index --rebuild                    # force full reindex
jot pages                              # list all pages
jot journal --date 2026-04-30          # show journal for a date
```

The CLI is the first deliverable (Phase 1 in §14). It validates the core library API before any GUI work begins. It also serves as a scripting/automation interface permanently.

### 8.4 Editor component

The block editor is the most complex UI element. It must handle:
- Markdown syntax highlighting in edit mode
- Rendered markdown display in view mode
- Cursor navigation between blocks (up/down/indent/outdent)
- Autocomplete for `[[links]]` and `#tags`
- Inline rendering of links, bold, italic, code
- Undo/redo per block

**OPEN:** Build custom vs. embed an existing editor component. Trade-offs:
- Custom: full control, optimized for block-based editing, significant effort (months)
- Existing (e.g., a text-editing crate): faster to ship, may not fit the block model well, dependency risk

For MVP, lean toward a minimal custom implementation: each block is an independent text input with markdown syntax highlighting. No rich-text WYSIWYG. This is achievable in weeks, not months, and matches the two-mode editing decision in §5.4.

### 8.5 Communication: core ↔ UI

The core and UI communicate through a defined interface. The exact mechanism depends on the UI framework choice:

| UI approach | Binding mechanism |
|-------------|-------------------|
| Same-process (e.g., egui, GTK via Rust) | Direct function calls + channels |
| Tauri (webview) | Tauri command/event system (JSON over IPC) |
| Mobile (Swift/Kotlin) | C FFI via `cbindgen`-generated headers |
| CLI | Direct library linking, no IPC |

Regardless of mechanism, the logical protocol is the same:

**Commands (UI → Core):**
```rust
enum Command {
    CreateBlock { parent: Option<BlockId>, content: String, after: Option<BlockId> },
    EditBlock { id: BlockId, new_content: String },
    DeleteBlock { id: BlockId },
    MoveBlock { id: BlockId, new_parent: Option<BlockId>, after: Option<BlockId> },
    Search { query: String, mode: SearchMode },
    Navigate { target: NavigationTarget },
    AskAI { question: String },
    SetTaskState { id: BlockId, state: TaskState },
    // ...
}
```

**Events (Core → UI):**
```rust
enum Event {
    BlockChanged { id: BlockId, content: String, metadata: BlockMeta },
    BlockCreated { id: BlockId, parent: Option<BlockId>, position: usize },
    BlockDeleted { id: BlockId },
    SearchResults { query_id: u64, results: Vec<SearchResult> },
    AIResponse { query_id: u64, chunk: String, done: bool },
    IndexProgress { phase: String, percent: u8 },
    FileChanged { path: PathBuf },  // external edit detected
    // ...
}
```

Events are streamed (not request-response) so the UI can show progress for long operations (AI generation, reindexing).

### 8.6 Dependency diagram

```
┌─────────────────────────────────────────────────────────┐
│                    UI Shells                              │
│  ┌─────────┐  ┌─────────┐  ┌──────────┐  ┌─────────┐  │
│  │Desktop  │  │  CLI    │  │  Mobile  │  │  TUI    │  │
│  │  GUI    │  │         │  │(iOS/And) │  │         │  │
│  └────┬────┘  └────┬────┘  └────┬─────┘  └────┬────┘  │
│       │             │            │              │        │
├───────┴─────────────┴────────────┴──────────────┴───────┤
│              Command/Event Interface                      │
├─────────────────────────────────────────────────────────┤
│                   Core Library                            │
│                                                          │
│  ┌────────┐  ┌───────────┐  ┌────────────────────────┐ │
│  │ parser │  │  journal  │  │        query           │ │
│  └───┬────┘  └─────┬─────┘  └───────────┬────────────┘ │
│      │              │                    │              │
│  ┌───┴──────────────┴────────────────────┴───────────┐  │
│  │                   store                            │  │
│  └───────────────────┬───────────────────────────────┘  │
│                      │                                   │
│  ┌──────────┐  ┌─────┴─────┐  ┌──────────────┐        │
│  │index_text│  │index_graph │  │ index_vector │        │
│  └──────────┘  └───────────┘  └──────┬───────┘        │
│                                       │                 │
│  ┌────────────────────────────────────┴──────────────┐  │
│  │                    ai                              │  │
│  │  (embedder, llm_interface, rag_pipeline)          │  │
│  └───────────────────────────────────────────────────┘  │
├─────────────────────────────────────────────────────────┤
│                  Filesystem                               │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌────────┐ │
│  │ .md files│  │text index│  │graph idx │  │vec idx │ │
│  └──────────┘  └──────────┘  └──────────┘  └────────┘ │
└─────────────────────────────────────────────────────────┘
```

### 8.7 Key architectural constraints

1. **Core never blocks on UI.** All core operations that take >1ms are async. The UI thread never waits for disk I/O, indexing, or AI inference.
2. **Core never depends on UI.** The core library compiles and runs without any UI framework. Tests exercise the core via the command/event interface.
3. **Indexes are disposable.** The core can rebuild all indexes from markdown files alone. Corrupt or missing index files trigger a rebuild, not an error.
4. **Single-writer.** Only one instance of the application writes to a given notes directory at a time. Concurrent access from multiple instances is undefined behavior (sync §6.1 handles multi-device, not multi-instance on one device).
5. **No network in core by default.** Network calls (remote AI APIs) are behind a trait/interface. The default implementation is no-op. The user must configure an endpoint to enable any network activity.

---

## 9. Data Model

This section defines the in-memory representation of user data. On-disk format is §10. Index structures are described here conceptually; storage format is §10.3–10.4.

### 9.1 Block

The atomic unit. Every piece of user content is a block.

```rust
struct Block {
    id: BlockId,
    content: String,              // raw markdown text (without the leading `- `)
    parent: Option<BlockId>,      // None for root-level blocks
    children: Vec<BlockId>,       // ordered
    page: PageId,                 // which page this block belongs to
    task_state: Option<TaskState>,// parsed from content prefix
    tags: Vec<String>,            // parsed from content (#tag occurrences)
    links: Vec<PageId>,           // parsed from content ([[page]] occurrences)
    created_at: DateTime<Utc>,    // timestamp of block creation
    updated_at: DateTime<Utc>,    // timestamp of last edit
}

enum TaskState {
    Todo,
    Doing,
    Done { completed_at: DateTime<Utc> },
}
```

**Block ID strategy:**

Block IDs must be:
- Globally unique (for future sync/collab, §6.1/§6.7)
- Stable across edits (content changes don't change the ID)
- Representable in markdown (so the file remains the source of truth, per P1 in §4)

**Decision:** UUIDv7 (time-ordered, 128-bit). Stored in the markdown file as an inline property on the block:

```markdown
- This is a block's content
  id:: 01961f3a-7c4d-7bb0-8e3a-5f2d1a3b4c5e
```

The `id::` line is a child of the block, indented one level. Parsers that don't understand it treat it as a sub-bullet. This preserves readability in plain text editors.

**Trade-off:** Every block carries an extra line in the file. For a 50,000-block corpus, this adds ~2.5MB of ID lines. Acceptable for the stability guarantee.

**OPEN:** Alternative ID encoding — could use an HTML comment (`<!-- id: uuid -->`) at the end of the block line instead. Pros: invisible in rendered markdown. Cons: harder to parse, breaks if the user edits the comment, less visible for debugging. Lean toward `id::` property syntax for explicitness.

### 9.2 Page

A named container of blocks.

```rust
struct Page {
    id: PageId,                   // derived: slugified name
    name: String,                 // display name, e.g. "Meeting Notes"
    slug: String,                 // filename-safe, e.g. "meeting-notes"
    blocks: Vec<BlockId>,         // root-level blocks, ordered
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}
```

**PageId** is the slug string. No separate UUID — the page name is the identity. Renaming a page changes its ID, which requires updating all `[[links]]` across the corpus (§5.5).

**Slugification rules:**
- Lowercase
- Spaces → hyphens
- Strip characters not in `[a-z0-9_-]`
- Collapse consecutive hyphens
- Max 200 characters (truncate, no hash suffix)
- Collisions: if two distinct names produce the same slug, the second creation fails with an error

### 9.3 Journal entry

A journal entry is a page with a date-derived name.

```rust
struct JournalEntry {
    date: NaiveDate,              // e.g. 2026-04-30
    page: PageId,                 // slug: "journal/2026-04-30"
}
```

Journal pages live in a `journal/` namespace (on disk: `journal/2026-04-30.md`). They are regular pages with two special behaviors:
- The journal view assembles them into a continuous stream (§5.1)
- They are created automatically when the user writes on a new day

Blocks within a journal page carry timestamps (§5.1). The timestamp is stored as a property on the block:

```markdown
- Finished the parser refactor
  id:: 01961f3a-7c4d-7bb0-8e3a-5f2d1a3b4c5e
  at:: 2026-04-30T15:08
```

### 9.4 Links and references

Two types of references:

**Page links:** `[[Page Name]]` in block content → forward edge from block to page.

```rust
struct PageLink {
    source_block: BlockId,
    target_page: PageId,
}
```

**Block references:** `((block-id))` in block content → forward edge from block to block.

```rust
struct BlockRef {
    source_block: BlockId,
    target_block: BlockId,
}
```

Both are parsed from content at index time. The graph index (§9.8) maintains reverse mappings for backlink queries.

### 9.5 Tags

Parsed from block content. A tag is a string extracted by the regex `(?<![&/])#([a-zA-Z][a-zA-Z0-9_/-]*)` (must start with a letter, may contain `/` for hierarchy).

```rust
struct Tag {
    name: String,                 // normalized: lowercase, e.g. "project/backend"
    blocks: BTreeSet<BlockId>,    // all blocks carrying this tag
}
```

Tags are not entities with their own storage. They exist only as parsed attributes of blocks and as entries in the tag index. No tag page, no tag metadata (see §5.6 decision).

Hierarchical query: looking up `#project` returns the union of blocks tagged `#project`, `#project/backend`, `#project/frontend`, etc.

### 9.6 Tasks

Task state is parsed from the block content prefix (§5.7). It is stored both in the `Block.task_state` field and remains in the markdown text. The in-memory field is derived from the text — the text is authoritative.

The task index is a filtered view:

```rust
struct TaskIndex {
    by_state: HashMap<TaskState, BTreeSet<BlockId>>,
    by_tag: HashMap<String, BTreeSet<BlockId>>,  // tasks that also have a tag
}
```

### 9.7 Properties

Properties are key-value pairs on a block, stored as indented `key:: value` lines (same syntax as `id::` and `at::` in §9.1/§9.3).

For MVP, only two built-in properties are used:
- `id::` — block UUID
- `at::` — block timestamp (journal blocks)

Post-MVP (§6.3) will add user-defined properties. The parser must already handle arbitrary `key:: value` lines and preserve them on roundtrip, even if MVP doesn't index or query them.

```rust
struct Property {
    key: String,
    value: String,  // always string in MVP; typed values in §6.3
}
```

Properties are stored in `Block` as `properties: BTreeMap<String, String>`. The `id`, `at`, and `task_state` fields are convenience accessors over this map.

### 9.8 Index structures

Four indexes, all derived from the block corpus. All are rebuildable from markdown files.

**Full-text index:**
- Inverted index mapping terms → `Vec<(BlockId, frequency, positions)>`
- Supports BM25 ranking
- Updated incrementally per-file on change
- Stored on disk (§10.3)

**Graph index:**
- `page_links: HashMap<PageId, HashSet<BlockId>>` — which blocks link to each page (backlinks)
- `block_refs: HashMap<BlockId, HashSet<BlockId>>` — which blocks reference each block
- `outgoing_links: HashMap<BlockId, HashSet<PageId>>` — forward links per block
- Updated incrementally when a block's content changes

**Tag index:**
- `tag_to_blocks: HashMap<String, BTreeSet<BlockId>>` — blocks per tag
- `block_to_tags: HashMap<BlockId, Vec<String>>` — tags per block
- Hierarchical lookup supported (§9.5)

**Vector index:**
- `BlockId → Vec<f32>` (embedding, 384 dimensions with default model)
- ANN index structure (HNSW or IVF) for fast similarity search
- Updated lazily or in background (§7.1)
- Stored on disk (§10.4)

### 9.9 In-memory representation

On startup, the core loads:
1. All markdown files → parsed into `Block` and `Page` structs
2. Text index from disk (or rebuilds if missing)
3. Graph index from disk (or rebuilds if missing — fast, <1s for 50k blocks)
4. Tag index (rebuilt from blocks in memory — trivial cost)
5. Vector index from disk (or marks as "needs rebuild" — lazy)

Total in-memory footprint for 50,000 blocks at ~100 bytes average content:
- Block structs: ~50MB (content + metadata + IDs)
- Graph index: ~5MB
- Tag index: ~2MB
- Text index: loaded on demand or memory-mapped
- Vector index: memory-mapped, ~75MB for 50k × 384 × f32

Target: <150MB resident memory for a 50k-block corpus without vector index loaded. With vectors memory-mapped, physical RAM usage depends on query patterns.

---

## 10. Storage & File Format

### 10.1 Markdown as the canonical format

Every block the user creates is stored in a `.md` file. The file is valid markdown readable by any text editor, GitHub, static site generators, etc. Application-specific metadata (`id::`, `at::`) is stored as indented sub-bullets (§9.1, §9.3) — visible but unobtrusive in plain text, ignored by standard markdown renderers.

A block in a file looks like this:

```markdown
- Finished the parser refactor #backend
  id:: 01961f3a-7c4d-7bb0-8e3a-5f2d1a3b4c5e
  at:: 2026-04-30T15:08
  - Moved the tokenizer into its own module
    id:: 01961f3b-2a1e-7cc1-9f4b-6e3d2b4a5c6f
  - TODO Write tests for edge cases
    id:: 01961f3c-8d5f-7dd2-ae5c-7f4e3c5b6d70
```

**Roundtrip guarantee:** The parser must preserve everything it doesn't understand. Unknown properties, non-standard markdown extensions, HTML blocks, frontmatter — all pass through unmodified. A file edited by the application and then opened in a text editor must show no unexpected changes beyond the intended edit.

### 10.2 File organization on disk

```
notes/                          # root directory (user-configured)
├── journal/
│   ├── 2026-04-30.md           # one file per day
│   ├── 2026-04-29.md
│   └── ...
├── pages/
│   ├── meeting-notes.md        # one file per page, slug as filename
│   ├── project-x.md
│   └── ...
├── assets/                     # images and attachments referenced by blocks
│   ├── screenshot-2026-04-30.png
│   └── ...
└── .jot/                       # application data (gitignored)
    ├── index.db                # full-text + graph indexes
    ├── vectors.bin             # embedding vectors
    ├── vectors.idx             # ANN index (HNSW graph)
    ├── state.json              # UI state (collapse, cursor, sidebar width)
    └── config.toml             # local configuration overrides
```

**Rules:**
- `journal/` and `pages/` contain only `.md` files. No subdirectories within `pages/` (flat namespace, §3).
- `assets/` stores binary files. Blocks reference them via relative paths: `![](../assets/screenshot.png)`.
- `.jot/` is the only directory the application creates beyond `journal/`, `pages/`, and `assets/`. It should be added to `.gitignore` by default.
- The root `notes/` directory name and location are user-configured. The application stores the path in its global config (`~/.config/jot/config.toml` or platform equivalent).

**Multiple vaults:** The application supports opening different root directories. Only one is active at a time (single-writer constraint, §8.7). Switching vaults closes the current one and opens the new one.

### 10.3 Index files

All indexes live in `.jot/` and are derived from the markdown files. Deleting `.jot/` triggers a full rebuild on next startup.

**`index.db`** — SQLite database containing:
- Full-text inverted index (FTS5 virtual table)
- Graph index tables (links, backlinks, tags)
- Task index
- Block metadata cache (id, page, parent, timestamps)

SQLite is chosen because:
- Single-file, no external process
- FTS5 is a mature full-text search engine with BM25 ranking built in
- ACID transactions for consistent incremental updates
- Well-supported in Rust (`rusqlite` crate)
- Portable across all target platforms

**Schema (simplified):**

```sql
CREATE TABLE blocks (
    id          TEXT PRIMARY KEY,  -- UUIDv7
    page_slug   TEXT NOT NULL,
    parent_id   TEXT,
    position    INTEGER NOT NULL,  -- order among siblings
    content     TEXT NOT NULL,
    task_state  TEXT,              -- 'todo', 'doing', 'done', NULL
    created_at  TEXT NOT NULL,     -- ISO 8601
    updated_at  TEXT NOT NULL
);

CREATE VIRTUAL TABLE blocks_fts USING fts5(
    content,
    content_rowid='rowid',
    tokenize='porter unicode61'
);

CREATE TABLE links (
    source_block_id  TEXT NOT NULL,
    target_page_slug TEXT NOT NULL
);

CREATE TABLE block_refs (
    source_block_id TEXT NOT NULL,
    target_block_id TEXT NOT NULL
);

CREATE TABLE tags (
    block_id TEXT NOT NULL,
    tag      TEXT NOT NULL
);

CREATE INDEX idx_links_target ON links(target_page_slug);
CREATE INDEX idx_tags_tag ON tags(tag);
CREATE INDEX idx_blocks_task ON blocks(task_state) WHERE task_state IS NOT NULL;
CREATE INDEX idx_blocks_page ON blocks(page_slug);
```

**Incremental update:** When a file changes (detected via filesystem watcher or mtime check), the application:
1. Re-parses the file
2. Diffs the parsed blocks against the cached blocks in `index.db`
3. Applies inserts, updates, deletes within a single transaction

Full rebuild time target: <5s for 50,000 blocks. Incremental update for a single file: <50ms.

### 10.4 Vector embeddings storage

Separate from `index.db` because vector data has different access patterns (memory-mapped sequential scan or ANN traversal vs. B-tree lookups).

**`vectors.bin`** — flat binary file. Each entry:
```
[16 bytes: block UUID] [dimensions × 4 bytes: f32 embedding]
```
With 384 dimensions: 16 + 1536 = 1552 bytes per block. 50,000 blocks = ~74MB.

**`vectors.idx`** — ANN index file (HNSW graph). Format depends on the chosen library (§12.4). Rebuilt from `vectors.bin` if missing or corrupt.

**Update strategy:**
- New/changed blocks are appended to `vectors.bin` (old entries for changed blocks are marked as tombstones)
- Periodic compaction removes tombstones and rebuilds the ANN index
- If tombstone ratio exceeds 20%, compaction triggers automatically

### 10.5 Conflict resolution

Conflicts arise when the same file is modified both by the application and externally (text editor, git merge, sync).

**Detection:** Filesystem watcher (`inotify`/`kqueue`/`ReadDirectoryChangesW`) detects external changes. On platforms without reliable watchers (some network filesystems), fall back to mtime polling at configurable interval (default: 2s).

**Resolution strategy:**
- If the application has no unsaved changes to the file: reload and reindex. No conflict.
- If the application has unsaved changes (within the ≤500ms debounce window, §3): the external version wins. The application's pending changes are discarded. Rationale: the debounce window is short enough that at most one block edit is lost, and the user explicitly chose to edit externally.

**Trade-off:** Discarding pending changes on external edit means a narrow race condition can lose a few hundred milliseconds of typing. Acceptable because: (a) the window is tiny, (b) the alternative (merge) is complex and error-prone for concurrent character-level edits, (c) external editing while the app is open is an edge case.

**Git merge conflicts:** If a file contains git conflict markers (`<<<<<<<`), the parser treats the entire file as unparseable and shows it as raw text. The user resolves manually. The application does not attempt automatic merge.

### 10.6 Migration and backward compatibility

**File format versioning:** The root `.jot/` directory contains no version marker. The markdown files ARE the format, and markdown is stable. Application-specific properties (`id::`, `at::`) are additive — older versions of the application (or other tools) simply ignore them.

**Index versioning:** `.jot/index.db` carries a schema version in a `meta` table. If the application expects a newer schema than what's on disk, it drops and rebuilds the index. This is safe because indexes are derived.

**Forward compatibility:** New properties added in future versions (§6.3) use the same `key:: value` syntax. The parser preserves unknown properties on roundtrip (§10.1). A newer version of the application can read files written by an older version, and vice versa — the older version just ignores properties it doesn't recognize.

**Breaking changes:** If a future version changes the block structure in a way that isn't backward-compatible (unlikely given the markdown-first design), a one-time migration script rewrites the files. This is a last resort — the file format should be append-only in terms of new features.

---

## 11. Cross-Platform Strategy

### 11.1 Shared Rust core

The core library (§8.1) compiles to every target platform. It contains all parsing, indexing, storage, query, and AI logic. The core has zero platform-specific code — filesystem access uses Rust's `std::fs` and `std::path`, which abstract OS differences.

**Compilation targets:**
| Platform | Target triple | Notes |
|----------|--------------|-------|
| Linux x86_64 | `x86_64-unknown-linux-gnu` | Primary dev platform |
| macOS ARM | `aarch64-apple-darwin` | |
| macOS x86_64 | `x86_64-apple-darwin` | Rosetta fallback acceptable |
| Windows x86_64 | `x86_64-pc-windows-msvc` | |
| iOS ARM | `aarch64-apple-ios` | Static library, linked into Swift app |
| Android ARM | `aarch64-linux-android` | Shared library, loaded via JNI |
| Android x86_64 | `x86_64-linux-android` | Emulator support |

The core crate must build and pass tests on all desktop targets in CI. Mobile targets build but are tested manually until Phase 5 (§14).

### 11.2 Desktop UI

A single codebase for Linux, macOS, and Windows.

**OPEN:** Framework choice. The decision is between three viable approaches:

**Option A: Tauri (webview + web frontend)**
- Pros: mature ecosystem, HTML/CSS/JS for UI (fast iteration), small binary (~10MB), native webview (no bundled Chromium)
- Cons: webview rendering performance varies by platform (especially Linux with WebKitGTK), JS↔Rust IPC overhead for frequent events (keystroke-level), web tech for a performance-critical editor is a tension with P2 (§4)
- Core integration: Tauri commands invoke core library functions; events stream back via Tauri event system

**Option B: egui (immediate-mode Rust GUI)**
- Pros: pure Rust, no web layer, same rendering on all platforms, fast iteration with hot reload, trivial core integration (same process, direct calls)
- Cons: looks non-native on every platform, limited text editing capabilities (no IME support in some backends, basic text input), accessibility story is immature, custom widget work for markdown rendering
- Core integration: direct function calls, no serialization boundary

**Option C: Platform-native per OS (GTK on Linux, AppKit on macOS, WinUI on Windows)**
- Pros: native look and feel, best platform integration, best accessibility
- Cons: three separate UI codebases to maintain, 3× the UI development effort, feature parity is hard to guarantee
- Core integration: C FFI via `cbindgen` on all platforms

**Leaning:** Option A (Tauri) for MVP. Rationale: fastest path to a working cross-platform GUI. The editor is two-mode (§5.4), not live-WYSIWYG, which reduces the performance demands on the webview. If webview performance proves insufficient, migrate to Option B — the core library is unchanged, only the shell is replaced (§8.2).

### 11.3 Mobile UI

iOS and Android each get a native shell (Swift/SwiftUI and Kotlin/Compose) that links the shared Rust core.

**iOS:**
- Core compiled as a static library (`.a`)
- Swift calls Rust via C FFI. Headers generated by `cbindgen` or `UniFFI`
- UI in SwiftUI

**Android:**
- Core compiled as a shared library (`.so`)
- Kotlin calls Rust via JNI. Bindings generated by `UniFFI` (Kotlin target)
- UI in Jetpack Compose

**Why native mobile, not Tauri Mobile or cross-platform:**
- Mobile webviews have worse performance than desktop webviews
- Native mobile frameworks (SwiftUI, Compose) handle gestures, keyboard, and platform conventions correctly out of the box
- The mobile UI is simpler than desktop (no split panes, no complex layout) — the native shell is small enough that maintaining two is acceptable

**Trade-off:** Two mobile codebases (Swift + Kotlin) instead of one. Mitigated by: the UI shell is thin (§8.2), all logic is in the shared core, and mobile UI patterns differ enough between iOS and Android that a shared UI often fights the platform anyway.

**Feature parity:** Mobile gets the same core features as desktop. The UI adapts to mobile constraints:
- Journal view is the primary screen (full-width block list)
- Page navigation via search or backlinks (no sidebar — screen too narrow)
- Block editing uses the platform keyboard with markdown shortcuts in a toolbar above the keyboard
- AI queries work identically (local embeddings + optional remote LLM)

### 11.4 Web interface

Not planned for MVP or near-term post-MVP. A web version would require:
- Compiling the core to WASM (feasible — no platform-specific dependencies)
- A storage backend (IndexedDB or OPFS instead of filesystem)
- Solving the "where do the files live" problem (no local filesystem access in browsers without File System Access API, which has limited support)

The architecture does not preclude a web version. The core's command/event interface (§8.5) can be bound to WASM. But the local-first, files-on-disk paradigm (P1, §4) is fundamentally at odds with browser sandboxing. A web version would be a companion viewer/editor for a synced corpus, not a standalone product.

### 11.5 Platform-specific considerations

**File paths:**
- Linux/macOS: UTF-8 paths, `/` separator
- Windows: UTF-16 paths internally, `\` separator, max path 260 chars by default (long path support opt-in)
- The core uses `std::path::PathBuf` everywhere. Slug generation (§9.2) avoids characters illegal on Windows (`<>:"/\|?*`).

**Filesystem watching:**
- Linux: `inotify` (limit: default 8192 watches; a large corpus may need `fs.inotify.max_user_watches` increase)
- macOS: `FSEvents` (directory-level, not file-level — requires mtime check to identify changed files)
- Windows: `ReadDirectoryChangesW`
- Use the `notify` Rust crate, which abstracts all three

**Config/data directories:**
| | Linux | macOS | Windows |
|---|---|---|---|
| Config | `~/.config/jot/` | `~/Library/Application Support/jot/` | `%APPDATA%\jot\` |
| Cache | `~/.cache/jot/` | `~/Library/Caches/jot/` | `%LOCALAPPDATA%\jot\cache\` |

The notes directory (§10.2) is user-configured and stored in the config file. It is not inside the config/cache directories.

**AI model files:**
- Stored in the cache directory (downloadable, not user data)
- Default embedding model: ~80MB download on first semantic query
- Local LLM models: user provides the path (not auto-downloaded due to size, 4–16GB)

---

## 12. Technology Choices

Decisions are marked **DECIDED** or **OPEN**. Decided items have a chosen option and rationale. Open items list candidates with trade-offs.

### 12.1 Language

**DECIDED: Rust** for the core library, CLI, and all non-UI code.

Rationale: no GC pauses, predictable latency, single binary deployment, compiles to all target platforms (§11.1), strong ecosystem for the required domains (parsing, indexing, AI inference, FFI).

UI languages depend on the shell (§11.2, §11.3): TypeScript if Tauri, Rust if egui, Swift for iOS, Kotlin for Android.

### 12.2 Markdown parsing

**DECIDED: `pulldown-cmark`**

- Rust-native, CommonMark-compliant, zero-copy parsing
- GFM extensions (tables, strikethrough, task lists) via feature flags
- Fast: parses ~100MB/s on modern hardware
- Well-maintained, widely used in the Rust ecosystem

**Custom extensions** needed on top of `pulldown-cmark`:
- `[[page links]]` — not standard markdown. Implement as a post-processing pass over the parsed event stream, detecting `Text` events matching `[[...]]` regex
- `((block refs))` — same approach
- `#tags` — extracted from `Text` events via regex (§9.5)
- `id::` / `at::` properties — parsed from list item children matching `key:: value` pattern

These extensions are implemented in a wrapper layer, not by forking `pulldown-cmark`. The parser output is a stream of standard markdown events plus custom events for links, refs, tags, and properties.

### 12.3 Full-text search

**DECIDED: SQLite FTS5**

- Ships with SQLite, no additional dependency
- BM25 ranking built in
- Supports prefix queries, phrase queries, boolean operators (AND, OR, NOT)
- Porter stemmer and unicode61 tokenizer handle English well
- Incremental updates via standard SQL INSERT/UPDATE/DELETE
- Proven at scale: handles millions of rows; 50k blocks is trivial

Alternative considered: `tantivy` (Rust-native Lucene-like). Rejected for MVP because:
- Additional dependency (~2MB binary size increase)
- More complex API for the same feature set at this scale
- SQLite already required for the graph index (§10.3), so FTS5 adds zero new dependencies

If FTS5 proves insufficient (e.g., need for CJK tokenization, fuzzy matching, or better ranking), `tantivy` is the upgrade path. The query interface (§8.1 `query` module) abstracts the search backend.

### 12.4 Vector / embedding storage

**OPEN:** Two candidates.

**Option A: `usearch`**
- C library with Rust bindings, HNSW algorithm
- Small footprint (~500KB), fast, supports f32/f16/i8 quantization
- Memory-mapped index files
- Actively maintained

**Option B: `hnsw_rs`**
- Pure Rust HNSW implementation
- No C dependency, simpler build
- Less mature, smaller community
- Adequate performance for 50k–500k vectors

**Option C: `qdrant` (embedded mode) or `lancedb`**
- Full-featured vector databases embeddable as libraries
- Heavier dependency, more features than needed
- Better scaling path if corpus grows to millions of blocks

Lean toward Option A (`usearch`) for MVP: small, fast, proven, handles the target scale. Pure Rust (Option B) is preferable if `usearch` causes build/cross-compilation issues on mobile targets.

### 12.5 UI framework

**OPEN** — see §11.2 for detailed trade-off analysis. Summary:

| | Tauri | egui | Native per-platform |
|---|---|---|---|
| Time to MVP | Weeks | Months | Many months |
| Performance | Good (webview) | Excellent | Excellent |
| Look & feel | Web-like | Custom | Native |
| Mobile reuse | Limited | Possible | None |
| Accessibility | Via HTML | Immature | Full |
| Binary size | ~10MB | ~5MB | Varies |

Leaning Tauri for MVP. If chosen, the web frontend uses:
- **Framework:** Solid.js or Svelte (small bundle, fast reactivity, no virtual DOM overhead). React is rejected — too heavy for a performance-sensitive editor.
- **Styling:** Tailwind CSS (utility-first, small output, fast iteration)
- **Build:** Vite (fast dev server, ESM-native)

### 12.6 Embedding model inference

**OPEN:** Runtime for executing the local embedding model.

**Option A: ONNX Runtime (`ort` crate)**
- Mature, fast, supports CPU/GPU/CoreML/NNAPI
- C++ dependency, complex cross-compilation
- Wide model format support
- ~20MB added to binary

**Option B: `candle` (Hugging Face)**
- Pure Rust, no C++ dependency
- Simpler build and cross-compilation
- Fewer optimizations, slower on CPU (~2× vs ONNX Runtime)
- Growing model support

**Option C: `tract`**
- Pure Rust ONNX/NNEF runtime
- Middle ground: no C++ dependency, reasonable performance
- Less community momentum than candle

Lean toward `ort` (ONNX Runtime) for desktop, `candle` or `tract` for mobile (simpler cross-compilation). The `ai` module (§8.1) abstracts the runtime behind a trait so both can coexist.

### 12.7 LLM inference (local)

**DECIDED: `llama.cpp` via `llama-cpp-rs` bindings** for local generative AI.

- De facto standard for local LLM inference
- GGUF model format, wide model selection
- CPU and GPU support (CUDA, Metal, Vulkan)
- Actively maintained, performance continuously improving
- C++ dependency, but only needed when local LLM is configured

The LLM interface (§8.1 `ai` module) is a trait. `llama.cpp` is one implementation. Remote API (OpenAI-compatible HTTP) is another. Both are behind the same `generate(prompt, config) → Stream<String>` interface.

### 12.8 Filesystem watching

**DECIDED: `notify` crate (v6+)**

- Cross-platform: inotify (Linux), FSEvents (macOS), ReadDirectoryChangesW (Windows)
- Debounced event delivery (configurable, default 200ms)
- Handles recursive directory watching
- Well-maintained, standard choice in Rust ecosystem

### 12.9 Database

**DECIDED: SQLite via `rusqlite`**

- Index storage (§10.3), not user data storage
- WAL mode for concurrent reads during writes
- Single-file, zero-config, no external process
- `rusqlite` is the mature Rust binding with bundled SQLite (no system dependency)

### 12.10 Serialization

**DECIDED:**
- Config files: TOML (`toml` crate) — human-readable, standard for Rust projects
- UI state: JSON (`serde_json`) — simple, debuggable
- IPC (if Tauri): JSON over Tauri command/event system
- FFI (mobile): C types via `cbindgen` or `UniFFI` for higher-level bindings

### 12.11 Build system and packaging

**DECIDED: Cargo** for the Rust workspace. Standard `cargo build`, `cargo test`, `cargo clippy`.

**Workspace structure:**
```
Cargo.toml              # workspace root
crates/
  core/                 # libcore — all non-UI logic
  cli/                  # CLI binary
  desktop/              # Tauri app (if chosen)
  ffi/                  # C FFI exports for mobile
```

**Packaging:**
| Platform | Format |
|----------|--------|
| Linux | AppImage, Flatpak, `.deb` |
| macOS | `.dmg` with signed `.app` bundle |
| Windows | `.msi` installer, portable `.zip` |
| iOS | Xcode project, distributed via TestFlight / App Store |
| Android | Gradle project, distributed via Play Store / APK |

**CI:** GitHub Actions. Build and test on Linux, macOS, Windows. Cross-compile mobile libraries. Release builds produce all packaging formats.

---

## 13. Performance Goals

These are pass/fail criteria (P2, §4). A feature that misses its target is redesigned or cut. All targets are measured at the reference corpus size of 50,000 blocks (~5MB of markdown) unless stated otherwise.

Reference hardware profiles:

| Profile | Description | Example |
|---------|-------------|---------|
| Desktop | Modern x86_64/ARM64, 16GB RAM, SSD | 2024 laptop, M-series Mac |
| Low-end desktop | 4-core, 8GB RAM, SSD | Budget laptop, older hardware |
| Mobile | ARM64, 4–6GB RAM, flash storage | Mid-range phone (2023+) |

### 13.1 Startup

| Metric | Desktop | Low-end | Mobile | Measured as |
|--------|---------|---------|--------|-------------|
| Cold start (indexes exist) | <200ms | <500ms | <800ms | Process launch → journal view rendered and interactive |
| Cold start (index rebuild) | <5s | <10s | <15s | Process launch → journal view rendered, rebuild in background |
| Warm start (app foregrounded) | <50ms | <100ms | <200ms | Resume → UI responsive |

Cold start loads the journal view first (most recent blocks), then loads remaining indexes in background. The user can type immediately; search and backlinks become available as indexes load.

### 13.2 File operations

| Metric | Target | Notes |
|--------|--------|-------|
| Parse single file (100 blocks) | <5ms | `pulldown-cmark` + custom extension pass |
| Parse full corpus (50k blocks) | <500ms | Parallelized across files |
| Write block to disk | <1ms | Append or in-place edit + fsync |
| Detect external file change | <500ms | Filesystem watcher latency |
| Reload changed file + reindex | <50ms | Single file, incremental index update |

### 13.3 Search

| Metric | Target | Notes |
|--------|--------|-------|
| Keyword search (FTS5) | <50ms | Query + rank + return top 50 results |
| Structured filter query | <30ms | Tag, state, page, date filters via SQL indexes |
| Combined keyword + filter | <80ms | FTS5 join with filter predicates |
| Semantic search | <500ms | Query embedding (~20ms) + ANN top-50 (~10ms) + block content fetch |
| Search-as-you-type debounce | 150ms | Delay before firing query; cancels previous in-flight query |
| Autocomplete (`[[` link) | <30ms | Prefix match on page name index |
| Autocomplete (`#` tag) | <20ms | Prefix match on tag index |

### 13.4 Indexing

| Metric | Target | Notes |
|--------|--------|-------|
| Full-text index rebuild | <3s | 50k blocks, FTS5 bulk insert |
| Graph index rebuild | <1s | Parse all links/tags, build hash maps |
| Incremental index update | <50ms | Single file changed |
| Full embedding index | <40min (CPU) | 50k blocks, local model, no GPU |
| Full embedding index | <2min (GPU/API) | 50k blocks, with GPU or remote API |
| Single block embedding | <20ms (CPU) | One inference call |
| ANN index rebuild from vectors | <5s | HNSW construction over 50k vectors |

Embedding indexing runs in background at low priority. It must not degrade UI responsiveness. CPU usage during background embedding: ≤50% of one core (configurable).

### 13.5 Editor responsiveness

| Metric | Target | Notes |
|--------|--------|-------|
| Keystroke → render | <16ms | One frame at 60fps |
| Block creation (Enter) | <16ms | New block appears in next frame |
| Block indent/outdent (Tab) | <16ms | Tree restructure + re-render |
| Block move (drag/shortcut) | <32ms | Reorder + file write + re-render |
| Collapse/expand children | <16ms | UI-only, no disk I/O |
| Undo/redo | <16ms | Per-block operation |

### 13.6 AI response

| Metric | Target | Notes |
|--------|--------|-------|
| RAG: first token | <2s (local 7B) | Retrieval + prompt assembly + inference start |
| RAG: first token | <1s (remote API) | Retrieval + network round-trip |
| RAG: token throughput | >10 tok/s (local CPU) | Streaming to UI |
| RAG: token throughput | >30 tok/s (local GPU) | |
| Suggestion generation | <1s | "Related notes" for current block, runs on idle |

### 13.7 Memory

| Metric | Target | Notes |
|--------|--------|-------|
| Base application (no corpus) | <50MB RSS | UI + core loaded, no data |
| 50k block corpus (no vectors) | <150MB RSS | Blocks in memory + indexes |
| 50k block corpus (with vectors) | <250MB RSS | Vectors memory-mapped, RSS depends on access pattern |
| Local embedding model loaded | +200MB RSS | ~80MB model + runtime overhead |
| Local LLM loaded (7B q4) | +4–6GB RSS | Only when user triggers RAG with local model |

Mobile targets: same budgets except local LLM is not expected to run on-device. Embedding model must fit within mobile memory constraints (+200MB is acceptable on a 4GB device with typical app memory limits of ~1.5GB).

### 13.8 Binary size

| Target | Size | Notes |
|--------|------|-------|
| CLI (no AI) | <5MB | Core + CLI, stripped |
| Desktop app (no AI models) | <15MB | Core + UI shell + Tauri runtime |
| Desktop app (with embedding model) | <100MB | +80MB model file (downloaded separately, not bundled) |
| iOS framework | <10MB | Static library, stripped |
| Android .so | <10MB | Shared library, stripped |

AI model files are downloaded on first use, not bundled with the application.

### 13.9 Scaling limits

The application is designed for personal use. These are the tested limits, not hard caps:

| Dimension | Tested limit | Expected behavior beyond |
|-----------|-------------|------------------------|
| Total blocks | 200,000 | Startup and search may exceed targets; indexing slows linearly |
| Single file size | 10,000 blocks | Parsing remains fast; editor may lag on scroll |
| Page count | 10,000 | Sidebar/autocomplete remains responsive |
| Tag count | 5,000 | Tag index fits in memory |
| Link density | 20 links/block avg | Graph index grows but queries remain fast |

Beyond these limits, the application should degrade gracefully (slower, not broken). No hard errors, no data loss.

---

## 14. Development Plan

Each phase produces a usable artifact. No phase depends on a future phase being completed. A phase is done when its deliverables work, pass tests, and meet the performance targets in §13 for the features it covers.

Time estimates assume a single developer working part-time (~20 hrs/week). Adjust linearly for more capacity.

### Phase 0: Foundation

**Duration:** 2–3 weeks

**Deliverables:**
- Cargo workspace with `core`, `cli`, `ffi` crates (§12.11)
- Markdown parser wrapper over `pulldown-cmark` with custom extension handling (`[[links]]`, `((refs))`, `#tags`, `key:: value` properties)
- Data model structs: `Block`, `Page`, `JournalEntry`, `TaskState`, `Property` (§9)
- File reader: given a notes directory, parse all `.md` files into the in-memory model
- File writer: serialize blocks back to markdown with roundtrip guarantee (§10.1)
- Roundtrip tests: parse → serialize → parse produces identical output for a corpus of test files
- SQLite schema (§10.3) and basic CRUD operations for the block metadata cache
- CI: GitHub Actions building and testing on Linux, macOS, Windows

**Exit criteria:** `cargo test --workspace` passes on all three desktop platforms. A test corpus of 1,000 blocks roundtrips without loss.

### Phase 1: CLI

**Duration:** 3–4 weeks

**Deliverables:**
- CLI binary (`jot`) with commands from §8.3:
  - `jot new "text"` — append block to today's journal
  - `jot new --page "Name" "text"` — append block to a page
  - `jot search "query"` — full-text search (FTS5)
  - `jot tasks` — list tasks, filterable by state and tag
  - `jot pages` — list all pages
  - `jot journal --date 2026-04-30` — show journal for a date
  - `jot index --rebuild` — force full reindex
- Full-text index (FTS5) with incremental updates
- Graph index (links, backlinks, tags) with incremental updates
- Filesystem watcher for external changes (`notify` crate)
- Task index with state filtering
- Structured filter queries (`tag:`, `state:`, `page:`, `date:`)

**Exit criteria:** CLI is usable as a daily note-taking tool from the terminal. Search returns results in <50ms on a 10,000-block corpus. All commands have integration tests.

**Milestone:** At this point, the developer can start using the tool for real work. Dogfooding begins.

### Phase 2: Desktop GUI — minimal

**Duration:** 4–6 weeks

**Deliverables:**
- Desktop application shell (Tauri or chosen framework, §12.5)
- Journal view: reverse-chronological block stream with date headers
- Block editing: click to edit, Enter/Tab for new blocks, two-mode rendering (§5.4)
- Page navigation: sidebar with page list, click to open
- `[[link]]` autocomplete and navigation
- `#tag` click to filter
- Task state toggle (click or keyboard shortcut)
- Search bar: keyword search with results panel
- Filesystem watcher integration (external edits reflected in UI)
- Auto-save with ≤500ms debounce (§3)

**Not in this phase:** Semantic search, AI, block references, drag-and-drop reordering.

**Exit criteria:** The GUI is usable for daily journal writing, page creation, linking, tagging, task management, and search. Keystroke-to-render <16ms. Startup <200ms on desktop with a 10,000-block corpus.

### Phase 3: Desktop GUI — complete MVP

**Duration:** 3–4 weeks

**Deliverables:**
- Linked references / backlinks view at bottom of each page (§5.9)
- Block references `((id))` — render inline, click to navigate
- Block drag-and-drop reordering
- Block indent/outdent via keyboard
- Undo/redo per block
- Task view: dedicated panel showing all tasks, filterable
- Keyboard navigation between blocks (up/down/enter/escape)
- Multiple notes directories (vault switching)
- Preferences UI: notes directory path, theme (light/dark), editor font

**Exit criteria:** All MVP features from §5 are implemented and meet performance targets from §13. The application is a viable primary note-taking tool.

**Milestone:** First public release (alpha). Solicit feedback.

### Phase 4: AI integration

**Duration:** 4–6 weeks

**Deliverables:**
- Embedding pipeline: local model integration (§7.1), background indexing
- Vector index storage and ANN search (§10.4)
- Semantic search: `jot search --semantic "query"` in CLI, dedicated UI mode (§7.2)
- RAG pipeline: retrieval → prompt assembly → LLM call → streamed response (§7.3)
- LLM backend: local (`llama.cpp`) and remote (OpenAI-compatible API) (§7.5)
- Configuration UI: select AI backends, set API keys, choose local model paths
- Organization suggestions: "related notes" sidebar (§7.4), runs on idle
- Privacy indicators in UI: show when a query will send data externally (§7.6)

**Exit criteria:** Semantic search returns relevant results in <500ms. RAG produces cited answers. Background embedding of 50k blocks completes without degrading UI responsiveness. All AI features work offline with local models.

### Phase 5: Mobile

**Duration:** 8–12 weeks (parallel iOS + Android, or sequential)

**Deliverables:**
- Rust core compiled for iOS (static lib) and Android (shared lib) (§11.3)
- FFI bindings via `UniFFI` (§8.5)
- iOS app: SwiftUI shell, journal view, page navigation, block editing, search, tasks
- Android app: Jetpack Compose shell, same feature set
- Mobile-adapted UI: full-width journal, keyboard toolbar with markdown shortcuts, no sidebar (search-based navigation)
- AI: embedding search works on-device, RAG via remote API only (local LLM too heavy for mobile)
- Notes directory: configurable local path (app sandbox or user-selected folder)

**Exit criteria:** Feature parity with desktop for all MVP features (§5). Performance meets mobile targets from §13. Both apps installable via TestFlight / Play Store internal testing.

**OPEN:** iOS file access — App Sandbox restricts filesystem access. Options:
- Store notes in app's Documents directory (accessible via Files app, but not a user-chosen arbitrary path)
- Use `UIDocumentPickerViewController` to let user grant access to an external folder (iCloud Drive, Syncthing folder, etc.)
- Both, with app Documents as default

### Phase 6: Sync

**Duration:** 8–12 weeks (design + implementation + hardening)

**Deliverables:**
- Sync protocol design (conflict resolution strategy — see §6.1 OPEN question)
- Relay server: accepts encrypted diffs, buffers ephemerally (TTL: configurable, default 24h), forwards to recipient devices
- Client sync engine: detect local changes, compute diff, encrypt, send to relay; receive remote diffs, decrypt, apply, resolve conflicts
- End-to-end encryption: relay never sees plaintext. Key exchange via QR code or shared secret on first device pairing.
- Sync status UI: last sync time, pending changes, conflict indicators
- Conflict resolution UI: show conflicting versions, let user choose

**Exit criteria:** Two devices sync a 10,000-block corpus with <5s latency (both online). Offline changes on both devices merge without data loss for non-conflicting edits. Conflicting edits surface to the user for resolution.

**Business model:** Paid feature. Relay server has operational cost. Self-hosting the relay is documented and supported for users who want free sync.

### Phase summary

| Phase | Deliverable | Cumulative state |
|-------|------------|-----------------|
| 0 | Core library, parser, file I/O | Foundation — nothing user-facing |
| 1 | CLI tool | Usable from terminal, dogfooding starts |
| 2 | Minimal desktop GUI | Usable as daily note-taking app |
| 3 | Complete MVP GUI | All §5 features, first public alpha |
| 4 | AI integration | Semantic search, RAG, suggestions |
| 5 | Mobile apps | iOS + Android with full MVP features |
| 6 | Sync | Device-to-device via encrypted relay |

### What is NOT phased

These run continuously from Phase 0 onward:
- **Testing:** Unit tests for every module, integration tests for every CLI command and UI flow, performance benchmarks for §13 targets
- **Documentation:** README, architecture docs, CLI help text
- **CI/CD:** Automated builds, tests, and release packaging on every push
- **Dogfooding:** The developer uses the tool daily from Phase 1 onward. Bugs and UX issues found during real use take priority over planned features

---

## 15. Non-Goals & Anti-Patterns

### Non-goals

These are things the project will not do. They are not "not yet" — they are "not ever" unless the core vision changes.

**NG1. General-purpose document editor.** This is not a word processor, a spreadsheet, or a presentation tool. Long-form writing (articles, papers) is out of scope. The unit of content is a block (a few sentences), not a document (pages). Users who need long-form writing use a dedicated tool and link to it.

**NG2. Database as primary storage.** The application will never store user content in SQLite, a proprietary binary format, or any structure that requires the application to read. Markdown files are the source of truth (P1, §4). Indexes use SQLite, but indexes are disposable.

**NG3. Cloud-hosted notes.** The application will never offer a "store your notes on our servers" feature. Sync (§6.1) relays encrypted data ephemerally. The relay is a pipe, not a vault.

**NG4. Social features.** No public profiles, shared notebooks, commenting systems, or publishing platforms. This is a personal tool.

**NG5. Content generation.** AI is for retrieval and organization (§7), not for writing on the user's behalf. No "generate a blog post from my notes," no auto-complete sentences, no AI ghostwriting. The user writes; the AI helps them find and connect what they wrote.

**NG6. Backward compatibility with other tools' formats.** No import wizard for Logseq graphs, Obsidian vaults, Roam exports, or Notion dumps. Users bring markdown files. If their files are already markdown, they work. If not, conversion is the user's responsibility. A community-contributed converter script is welcome but not a product feature.

**NG7. Theming and visual customization beyond basics.** Light mode, dark mode, font choice, font size. No custom CSS injection, no theme marketplace, no icon packs. Visual polish is important; visual customization is a maintenance sink.

**NG8. Offline-first web app.** A browser-based version is not a goal (§11.4). The local-first, files-on-disk paradigm is incompatible with browser sandboxing without significant compromise.

### Anti-patterns

These are implementation patterns that must be actively avoided. If a PR introduces one, it is rejected.

**AP1. Feature flags hiding incomplete work.** Every shipped feature is complete (P4, §4). Code behind a feature flag that "will be finished later" does not merge. Unfinished work lives in a branch.

**AP2. Abstraction before need.** No trait, no generic, no plugin interface until there are two concrete implementations that need it. The AI backend trait (§12.7) is justified because local and remote are both needed from day one. A "storage backend" abstraction is not — there is only one storage backend (filesystem).

**AP3. Silent data mutation.** The application never modifies the user's markdown files without an explicit user action. No auto-formatting, no auto-correcting, no rewriting block content to "normalize" it. The roundtrip guarantee (§10.1) means files pass through unchanged except for the specific edit the user made.

**AP4. Network calls without consent.** No telemetry, no update checks, no analytics, no crash reporting that phones home. No AI API call without the user having explicitly configured an endpoint and API key (P7, §4). The default binary makes zero network connections.

**AP5. Degraded mobile experience.** "It works on mobile but slower/missing features" is not acceptable (P5, §4). If a feature can't meet mobile performance targets, it doesn't ship on mobile — but the features that do ship must be complete and fast.

**AP6. Index as authority.** The index must never be treated as the source of truth. If the index says a block exists but the file doesn't contain it, the index is wrong. If the file contains a block the index doesn't know about, the index is stale. Resolution is always: rebuild from files.

**AP7. Blocking the UI thread.** No file I/O, no database query, no AI inference, no network call on the UI thread. Every operation that could take >1ms is async (§8.7). A janky UI is a bug, not a trade-off.

---

## 16. Open Questions

Consolidated list of every undecided item from this document. Each must be resolved before or during the phase that depends on it. Grouped by decision urgency.

### Must resolve before Phase 0

**OQ1. Project name.**
`jot` is a placeholder. The name must be:
- Short (≤5 characters ideal), memorable, typeable as a CLI command
- Available as a crate name on crates.io
- Available as a GitHub org or repo name
- Not trademarked in the software/productivity space

Candidates: `jot`, `nota`, `graf`, `bloc`, `jrnl` (taken — existing CLI tool), `zet` (zettelkasten connotation). No strong preference yet.

**OQ2. Block ID encoding in markdown.**
Referenced in §9.1. Two options:

| | `id::` property (indented sub-bullet) | HTML comment (`<!-- id: uuid -->`) |
|---|---|---|
| Visibility | Visible in plain text editors | Hidden in rendered markdown |
| Parseability | Simple line-based regex | Requires comment-aware parsing |
| Editability risk | User might accidentally delete it | User less likely to touch it |
| Markdown compatibility | Renders as a sub-bullet in other tools | Invisible in other tools |
| Debugging | Easy to inspect | Requires viewing source |

Leaning: `id::` property. Explicitness and debuggability outweigh visual noise. Revisit if user feedback strongly objects to visible IDs.

### Must resolve before Phase 1

**OQ3. Timestamp granularity for journal blocks.**
Referenced in §5.1. Minute-level (`2026-04-30T15:08`) vs. sub-second (`2026-04-30T15:08:42.123`).

- Minute: cleaner display, sufficient for human-speed note-taking, 16-char string
- Sub-second: precise ordering for rapid block creation, 23-char string, overkill for display

Leaning: minute-level stored in `at::` property. Internal ordering within the same minute uses block position in file (top = earlier). No sub-second timestamp needed.

**OQ4. Task state transition timestamps.**
Referenced in §5.7. Should `DONE` carry a completion date in the file?

- Yes (`DONE [2026-04-30]`): enables "completed this week" queries, 13 extra chars per completed task
- No: simpler files, lose completion-date queries

Leaning: yes. The query value justifies the small file overhead. Syntax: `DONE [2026-04-30]`. Parser extracts the date into `TaskState::Done { completed_at }`.

### Must resolve before Phase 2

**OQ5. UI framework.**
Referenced in §11.2, §12.5. Tauri vs. egui vs. native.

Decision depends on a spike (1–2 days): build a minimal journal view + block editor in both Tauri and egui. Evaluate:
- Keystroke-to-render latency (must be <16ms)
- Text input quality (IME support, cursor behavior, selection)
- Startup time
- Binary size
- Developer velocity (how fast can features be added)

If both meet performance targets, choose Tauri (faster feature iteration). If Tauri misses the latency target for editing, choose egui.

**OQ6. Editor: two-mode vs. live preview.**
Referenced in §5.4. Two-mode (edit shows source, view shows rendered) vs. live preview (WYSIWYG-ish).

Decision: two-mode for MVP. This is a simplification, not an open question for Phase 2. Live preview is a post-MVP enhancement that can be added without architectural changes.

**Resolved:** Two-mode. Removing from open questions after this document is finalized.

### Must resolve before Phase 4

**OQ7. Embedding model runtime.**
Referenced in §12.6. ONNX Runtime vs. candle vs. tract.

Decision depends on a spike: compile and benchmark `all-MiniLM-L6-v2` inference using each runtime on desktop (Linux x86_64, macOS ARM) and mobile (iOS ARM, Android ARM). Evaluate:
- Inference latency per block
- Binary size increase
- Cross-compilation difficulty for mobile targets
- Memory footprint

If ONNX cross-compiles cleanly to mobile: use ONNX everywhere. If not: ONNX on desktop, candle on mobile, behind the trait abstraction in the `ai` module.

**OQ8. Vector index library.**
Referenced in §12.4. `usearch` vs. `hnsw_rs` vs. embedded vector DB.

Same spike as OQ7: benchmark ANN search latency and index build time for 50k vectors × 384 dimensions. `usearch` is the default unless it fails to cross-compile for mobile, in which case `hnsw_rs` (pure Rust) is the fallback.

### Must resolve before Phase 5

**OQ9. iOS file access model.**
Referenced in §14, Phase 5. How does the iOS app access the notes directory?

| Option | Pros | Cons |
|--------|------|------|
| App Documents directory | Simple, always accessible, visible in Files app | User can't choose an arbitrary folder (e.g., iCloud Drive subfolder) |
| `UIDocumentPickerViewController` | User picks any folder, including cloud-synced ones | Bookmark can expire, permission re-prompts, more complex code |
| Both (Documents as default, picker as option) | Flexible | Two code paths to maintain |

Leaning: both. Default to app Documents for simplicity; offer folder picker for advanced users who sync via iCloud/Syncthing.

### Must resolve before Phase 6

**OQ10. Sync conflict resolution strategy.**
Referenced in §6.1. Three approaches:

| Strategy | Data loss risk | Complexity | User burden |
|----------|--------------|------------|-------------|
| CRDT at block level | None (automatic merge) | Very high (custom CRDT for tree-structured markdown) | None |
| Last-writer-wins per file | High (silent overwrite of concurrent edits) | Low | None (but data lost silently) |
| Three-way merge with conflict markers | None (conflicts surfaced) | Medium | User resolves conflicts manually |

Leaning: three-way merge at block level (not file level). Diff blocks by ID. Non-conflicting changes (different blocks edited) merge automatically. Same-block conflicts produce both versions for user resolution. This is the middle ground: no silent data loss, no CRDT complexity.

**OQ11. Sync encryption scheme.**
The relay must never see plaintext (§6.1). Options:
- Symmetric key (shared secret entered on both devices): simple, no key exchange protocol needed, but the secret must be communicated out-of-band
- Asymmetric (device key pairs, key exchange via QR code): more secure, better UX for adding new devices, more complex implementation

Leaning: symmetric key for v1 (simplest). Upgrade to asymmetric if multi-device (>2) becomes common.

### Parking lot

Questions that don't block any phase but should be revisited:

- **Tags as pages vs. tags as labels** (§5.6) — decided labels for MVP, but user feedback may reverse this
- **Additional task states** beyond TODO/DOING/DONE (§3) — start with three, extend if users request
- **Markdown extensions portability** — how to handle `[[links]]`, `((refs))`, `id::` properties when files are opened in other tools. Currently: they render as plain text, which is acceptable but not ideal
- **Keyboard shortcut scheme** — no design yet. Needs a dedicated RFC before Phase 2 UI work
- **Accessibility** — depends on UI framework choice (OQ5). Tauri inherits web accessibility; egui's accessibility is immature. Must be evaluated during the framework spike
