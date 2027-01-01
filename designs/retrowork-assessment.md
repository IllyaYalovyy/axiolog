# RetroWork as the Axiolog desktop host

**Recommendation** — Keep RetroWork for the desktop app. Prioritize a
lighter workbench configuration and an extension point for navigation.
The pinned revision used here is `504c3e8`.

## What the application demonstrates

- **Module composition works.** Journal supplies the book service. Tasks and
  Knowledge declare a dependency on Journal and obtain the service during
  activation. Adding Knowledge contributed a View menu item, toolbar command
  and Ctrl+4 through the same registration path as Today. The framework
  repository needed no changes. See [app.rs](../src/app.rs).
- **Native document tabs support independent workflows.** Axiolog uses a
  provider per tab and shares the journal worker. RetroWork handles activation,
  ordering, keyboard switching, dirty indicators and close protection.
  Axiolog restores each tab's query and filter from module session state.
  See [workbench tabs](RFC-007-workbench-tabs.md).
  GPUI supplies Markdown rendering. Axiolog owns the parser, tag rules,
  diagram generation, search and layout. The journal library has no GUI
  imports.
- **Lifecycle and automation are useful.** The platform restores the chosen
  task view, coordinates shutdown of the journal worker and delivers results
  through the inbox. Its semantic controls support end-to-end keyboard and
  pointer tests. Snapshot validation caught the composer being declared
  mandatory after the Knowledge view made it conditional. See
  [interaction tests](../src/interaction.rs).

## Where the boundaries still leak

1. **The shell assumes a source editor.** The document strip is useful now.
   The Editing perspective and IDE menus still appear. Host configuration
   for perspectives and default menu groups would help. Native documents
   also need a way to change their display title independently of their
   resource key when a section is renamed.
2. **Editor dependencies leak into the build.** With GPUI's Tree-sitter
   feature removed, the pinned workbench failed to compile. Calls to
   `root_node()` in `workbench/growth.rs` and
   `workbench/sources/crumbs.rs` require that feature. The workbench should
   declare the feature it needs or gate the editor-specific code. Test a
   minimal non-editor consumer in framework CI.
3. **Feature modules still share application internals.** Knowledge registers
   a command independently, yet the sidebar, filter enum, event handling and
   renderer know every view. The next useful test would be a navigation
   contribution API with a command, title, icon, order and selected state.
   A feature should be able to add a destination without editing the rail.
4. **State synchronization takes care.** Axiolog manages editor focus,
   programmatic selection, draft updates and stale worker results. A small
   example of controlled text input and conditional controls would make
   the framework easier to adopt.

## Confidence and limits

This is evidence for a second desktop application using compiled Rust
modules. It leaves independently installed plugins, hot unloading, mobile
support and large-vault performance untested. Keep the journal model
independent so changing the shell remains feasible.
