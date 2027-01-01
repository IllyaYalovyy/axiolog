use futures::FutureExt as _;
use gpui::AppContext as _;
use gpui::test::TestWindowExt as _;
use gpui::{
    AnyWindowHandle, Entity, Modifiers, TestAppContext, VisualTestContext, WindowOptions, point, px,
};
use retrowork_workbench::{Workbench, open_workbench, semantics::UiSnapshot};
use std::fmt::Write as _;
use std::{
    fs,
    time::{Duration, Instant},
};

struct Desktop {
    cx: TestAppContext,
    window: AnyWindowHandle,
    app: Entity<Workbench>,
}

impl Desktop {
    fn snapshot(&mut self) -> UiSnapshot {
        self.cx.run_until_parked();
        let snapshot = self
            .cx
            .update_window(self.window, |_, window, cx| {
                window.simulate_next_frame(cx);
                window.refresh();
                window.draw(cx).clear(cx);
                self.app.read(cx).snapshot(window)
            })
            .unwrap();
        snapshot.validate().unwrap();
        snapshot
    }
    fn wait(&mut self, ready: impl Fn(&UiSnapshot) -> bool) {
        let start = Instant::now();
        loop {
            let snapshot = self.snapshot();
            if ready(&snapshot) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(4),
                "{:?}",
                snapshot
                    .nodes
                    .iter()
                    .map(|n| (&n.id, &n.label, &n.value))
                    .collect::<Vec<_>>()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    fn click(&mut self, id: &str) {
        let node = self.snapshot().find(id).unwrap().clone();
        let (x, y) = node.visible.unwrap().center();
        VisualTestContext::from_window(self.window, &self.cx)
            .simulate_click(point(px(x), px(y)), Modifiers::default());
        self.snapshot();
    }
    fn enter(&mut self, text: &str) {
        self.cx.simulate_input(self.window, text);
        self.snapshot();
        self.cx
            .update_window(self.window, |_, window, cx| window.press("ctrl-enter", cx))
            .unwrap();
    }
}

#[gpui::test]
fn capture_plan_complete_and_find(cx: &mut TestAppContext) {
    let root = tempfile::tempdir().unwrap();
    let mut desktop = launch(cx, root.path());
    let window = desktop.window;
    desktop.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    desktop.enter("Meeting notes");
    desktop.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.label == "Meeting notes")
    });
    desktop.click("doc.convert");
    desktop.cx.simulate_input(window, "Send invite");
    desktop.click("doc.plan-today");
    desktop.click("doc.save");
    desktop.wait(|s| s.find("doc.check-0").is_some());
    desktop.click("doc.today");
    desktop.wait(|s| s.find("doc.row-1").is_none() && s.find("doc.check-0").is_some());
    desktop.click("doc.check-0");
    desktop.wait(|s| s.find("doc.check-0").is_none());
    desktop.click("doc.journal");
    desktop.wait(|s| s.find("doc.check-0").is_some_and(|n| n.selected));
    desktop.click("doc.query");
    desktop.cx.simulate_input(window, "meeting");
    desktop.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.label == "Meeting notes")
            && s.find("doc.row-1").is_none()
    });
    let path = root
        .path()
        .join(format!("journal/{}.md", chrono::Local::now().date_naive()));
    assert!(
        fs::read_to_string(path)
            .unwrap()
            .contains("[x] Send invite scheduled::")
    );
}

fn launch(cx: &mut TestAppContext, root: &std::path::Path) -> Desktop {
    cx.background_executor.allow_parking();
    let platform = crate::app::build(root).unwrap();
    let open = cx.update(|cx| {
        retrowork_workbench::init(cx);
        open_workbench(platform, WindowOptions::default(), cx)
    });
    cx.run_until_parked();
    let (window, app) = open.now_or_never().unwrap().unwrap();
    Desktop {
        cx: cx.clone(),
        window,
        app,
    }
}

#[gpui::test]
fn scroll_beyond_initial_batch_and_edit(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("journal")).unwrap();
    let file = dir.path().join("journal/2025-05-01.md");
    let mut content = String::new();
    for i in 0..125 {
        writeln!(content, "- note {i}").unwrap();
    }
    fs::write(&file, content).unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.row-0").is_some());
    let (x, y) = ui
        .snapshot()
        .find("doc.row-0")
        .unwrap()
        .visible
        .unwrap()
        .center();
    for _ in 0..70 {
        VisualTestContext::from_window(ui.window, &ui.cx).simulate_event(gpui::ScrollEvent {
            position: point(px(x), px(y)),
            delta: gpui::ScrollDelta::Lines(point(0., -6.)),
            ..Default::default()
        });
        if ui
            .snapshot()
            .find("doc.row-124")
            .is_some_and(|row| row.visible.is_some())
        {
            break;
        }
    }
    ui.wait(|s| {
        s.find("doc.row-124")
            .is_some_and(|row| row.visible.is_some())
    });
    ui.click("doc.row-124");
    ui.enter(" edited");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|f| f.value.as_deref() == Some(""))
    });
    assert!(
        fs::read_to_string(file)
            .unwrap()
            .starts_with("- note 0 edited\n")
    );
}

#[gpui::test]
fn today_captures_tasks_and_restores_the_agenda(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.journal").is_some());
    ui.cx.simulate_keystrokes(ui.window, "ctrl-3");
    ui.wait(|s| s.find("doc.today").is_some_and(|n| n.selected));
    ui.cx.simulate_input(ui.window, "- [ ] Review the plan");
    ui.snapshot();
    ui.cx
        .update_window(ui.window, |_, w, app| w.press("enter", app))
        .unwrap();
    ui.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.label.starts_with("Review the plan scheduled:: "))
    });
    ui.wait(|s| s.find("doc.check-0").is_some());
    let shutdown = ui
        .cx
        .read(|app| ui.app.read(app).platform().begin_shutdown())
        .unwrap();
    shutdown.shutdown(Duration::from_secs(5)).unwrap();
    ui.cx
        .update_window(ui.window, |_, w, _| w.remove_window())
        .unwrap();
    drop(ui);
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.today").is_some_and(|n| n.selected) && s.find("doc.check-0").is_some());
}

#[gpui::test]
fn a_subtask_keeps_the_note_that_created_it(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("Field visit");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.click("doc.row-0");
    ui.click("doc.add-child");
    ui.enter("Send photos");
    ui.wait(|s| s.find("doc.check-0").is_some());
    ui.click("doc.open");
    ui.wait(|s| {
        s.find("doc.row-0").is_some_and(|node| {
            node.label == "Send photos" && node.value.as_deref() == Some("Field visit")
        })
    });
}

#[gpui::test]
fn enter_writes_paragraphs_and_control_enter_starts_a_fresh_section(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    for line in [
        "## Trip",
        "A quiet morning.",
        "",
        "### Plans",
        "- [ ] Visit museum",
    ] {
        ui.cx.simulate_input(ui.window, line);
        ui.snapshot();
        ui.cx
            .update_window(ui.window, |_, w, app| w.press("enter", app))
            .unwrap();
        ui.snapshot();
    }
    assert!(ui.snapshot().find("doc.row-0").is_none());
    ui.enter("Bring camera.");
    ui.wait(|s| {
        s.find("doc.row-0").is_some_and(|n| n.label == "Trip")
            && s.find("doc.entry")
                .is_some_and(|n| n.focused && n.value.as_deref() == Some(""))
    });
    ui.click("doc.check-0");
    ui.wait(|s| s.find("doc.check-0").is_some_and(|n| n.selected));
    ui.click("doc.continue-0");
    ui.enter("Later on.");
    ui.wait(|s| s.find("doc.row-1").is_some());
    let file = dir
        .path()
        .join(format!("journal/{}.md", chrono::Local::now().date_naive()));
    let md = fs::read_to_string(file).unwrap();
    assert_eq!(md.matches(" — Trip").count(), 2);
    assert!(md.contains(&format!(
        "A quiet morning.\n\n### Plans\n- [x] Visit museum completed:: {}\nBring camera.",
        chrono::Local::now().date_naive()
    )));
    assert!(md.contains("[Continued from "));
    assert!(md.ends_with("\n\nLater on.\n"));
    ui.click("doc.source-0-0");
    ui.wait(|s| s.find("doc.row-1").is_none() && s.find("doc.check-0").is_some_and(|n| n.selected));
}

#[gpui::test]
fn switching_views_does_not_turn_a_section_draft_into_a_task(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.click("doc.heading");
    ui.cx.simulate_input(ui.window, "Workshop");
    ui.click("doc.today");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|n| n.focused && n.value.as_deref() == Some(""))
    });
    ui.click("doc.journal");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|n| n.focused && n.value.as_deref() == Some("## Workshop"))
    });
    ui.cx
        .update_window(ui.window, |_, w, app| w.press("enter", app))
        .unwrap();
    ui.snapshot();
    ui.enter("Morning notes");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|n| n.value.as_deref() == Some(""))
    });
    ui.click("doc.journal");
    ui.wait(|s| s.find("doc.row-0").is_some_and(|n| n.label == "Workshop"));
    ui.click("doc.row-0");
    ui.enter(" updated");
    ui.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.value.as_deref() == Some("## Workshop\n\nMorning notes updated"))
    });
    assert!(ui.snapshot().find("doc.check-0").is_none());
}

#[gpui::test]
fn dated_tasks_fit_on_compact_lines(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("### Actions\n- [ ] **First** due:: 2027-01-01\n- [ ] Second");
    ui.wait(|s| s.find("doc.check-0-1").is_some());
    let snapshot = ui.snapshot();
    let y = |id| snapshot.find(id).unwrap().visible.unwrap().center().1;
    assert!(y("doc.check-0-1") - y("doc.check-0") <= 30.);
    ui.click("doc.task-0");
    assert_eq!(
        ui.snapshot().find("doc.entry").unwrap().value.as_deref(),
        Some("[ ] **First** due:: 2027-01-01")
    );
}

#[gpui::test]
fn saved_links_open_without_starting_an_edit(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("[Specification](https://example.org/spec)\n\nhttps://example.org/api");
    ui.wait(|s| s.find("doc.row-0").is_some());
    let snapshot = ui.snapshot();
    let title = snapshot.find("doc.row-0").unwrap().visible.unwrap();
    for (dy, url) in [
        (12., "https://example.org/spec"),
        (39., "https://example.org/api"),
    ] {
        VisualTestContext::from_window(ui.window, &ui.cx).simulate_click(
            point(px(title.x + 25.), px(title.y + title.height + dy)),
            Modifiers::default(),
        );
        assert_eq!(ui.cx.opened_url().as_deref(), Some(url));
        assert!(ui.snapshot().find("doc.cancel").is_none());
    }
}

#[gpui::test]
fn browse_tagged_knowledge_and_complete_a_related_task(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Review\n#project-b #client-a\n\nDecision: Use SQLite\n- [ ] Check schema");
    ui.wait(|s| s.find("doc.check-0").is_some());
    ui.enter("Other work #client-a");
    ui.wait(|s| s.find("doc.row-1").is_some());
    ui.cx.simulate_keystrokes(ui.window, "ctrl-4");
    ui.wait(|s| s.find("doc.topic-client-a").is_some());
    ui.click("doc.topic-client-a");
    ui.click("doc.topic-project-b");
    ui.wait(|s| s.find("doc.row-1").is_none() && s.find("doc.check-0").is_some());
    ui.click("doc.facts");
    ui.wait(|s| {
        s.find("doc.fact-0")
            .is_some_and(|n| n.value.as_deref() == Some("Decision: Use SQLite"))
    });
    ui.click("doc.related-tasks");
    ui.wait(|s| s.find("doc.check-0").is_some());
    ui.click("doc.check-0");
    ui.wait(|s| s.find("doc.check-0").is_some_and(|n| n.selected));
    ui.click("doc.journal");
    ui.click("doc.tags");
    ui.click("doc.insert-project-b");
    ui.enter(" Follow up");
    ui.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.label == "#project-b Follow up")
    });
}

#[gpui::test]
fn adjacent_quick_tasks_share_a_compact_feed(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("- [ ] First");
    ui.wait(|s| s.find("doc.check-0").is_some());
    ui.enter("- [ ] Second");
    ui.wait(|s| s.find("doc.check-1").is_some());
    let snapshot = ui.snapshot();
    let y = |id| snapshot.find(id).unwrap().visible.unwrap().center().1;
    assert!(y("doc.check-1") - y("doc.check-0") <= 32.);
}

#[gpui::test]
fn mention_review_tags_the_section_after_a_checklist(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("Planning #project-b");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.enter("Project B review\n- [ ] Read");
    ui.wait(|s| s.find("doc.check-0").is_some());
    ui.click("doc.knowledge");
    ui.click("doc.topic-project-b");
    ui.click("doc.mentions");
    ui.wait(|s| s.find("doc.classify-0").is_some() && s.find("doc.check-0").is_some());
    ui.click("doc.classify-0");
    assert_eq!(
        ui.snapshot().find("doc.entry").unwrap().value.as_deref(),
        Some("Project B review\n- [ ] Read\n\n#project-b")
    );
    ui.click("doc.save");
    ui.wait(|s| s.find("doc.records").is_some() && s.find("doc.classify-0").is_none());
    ui.click("doc.related-tasks");
    ui.wait(|s| s.find("doc.check-0").is_some());
}

#[gpui::test]
fn diagram_and_link_tools_leave_the_source_editable(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.click("doc.insert");
    ui.click("doc.diagram");
    ui.cx
        .simulate_input(ui.window, "flowchart LR\n  Start --> Finish");
    ui.snapshot();
    ui.click("doc.insert");
    ui.click("doc.link");
    ui.enter("https://example.org");
    ui.wait(|s| s.find("doc.row-0").is_some());
    let snap = ui.snapshot();
    let source = snap.find("doc.row-0").unwrap().value.as_deref().unwrap();
    assert_eq!(
        source,
        "```mermaid\nflowchart LR\n  Start --> Finish\n```\n\n[Link](https://example.org)"
    );
}

#[gpui::test]
fn copy_code_excludes_the_markdown_fence(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("```rust\nfn main() {}\n```");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.click("doc.copy-md-0-0");
    assert_eq!(
        ui.cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("fn main() {}")
    );
    assert!(ui.snapshot().find("doc.cancel").is_none());
}

#[gpui::test]
fn markdown_editor_indents_and_outdents(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.cx.simulate_input(ui.window, "### Notes\n");
    ui.snapshot();
    ui.cx.simulate_keystrokes(ui.window, "tab");
    ui.cx.simulate_input(ui.window, "- Child");
    ui.snapshot();
    ui.cx.simulate_keystrokes(ui.window, "enter");
    let value = |ui: &mut Desktop| {
        ui.snapshot()
            .find("doc.entry")
            .unwrap()
            .value
            .clone()
            .unwrap()
    };
    assert_eq!(value(&mut ui), "### Notes\n  - Child\n  ");
    ui.cx.simulate_keystrokes(ui.window, "shift-tab");
    assert_eq!(value(&mut ui), "### Notes\n  - Child\n");
}

#[gpui::test]
fn search_tag_pages_describe_a_value_and_filter_statements(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("journal")).unwrap();
    let mut data = String::new();
    for i in 0..120 {
        writeln!(data, "- Note #team=t{i:03}").unwrap();
    }
    data.push_str(
        "## 11:30 — Planning\n#team=t119 #cloud=aws\nFact: Two regions\nDecision: Use both\n",
    );
    fs::write(dir.path().join("journal/2026-04-01.md"), data).unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some());
    ui.click("doc.knowledge");
    ui.wait(|s| s.find("doc.tags-next").is_some());
    assert!(ui.snapshot().find("doc.topic-team=t085").is_none());
    ui.click("doc.tags-next");
    ui.wait(|s| s.find("doc.tags-prev").is_some());
    ui.click("doc.tag-search");
    ui.cx.simulate_input(ui.window, "t119");
    ui.wait(|s| s.find("doc.topic-team=t119").is_some());
    ui.click("doc.topic-team=t119");
    ui.wait(|s| s.find("doc.describe").is_some());
    ui.click("doc.describe");
    ui.enter("Database team");
    ui.wait(|s| s.find("doc.edit-profile").is_some());
    ui.click("doc.facts");
    ui.wait(|s| s.find("doc.fact-0").is_some());
    ui.click("doc.decisions-only");
    ui.wait(|s| {
        s.find("doc.fact-0")
            .is_some_and(|n| n.value.as_deref() == Some("Decision: Use both"))
    });
    ui.click("doc.facts-only");
    ui.wait(|s| {
        s.find("doc.fact-0")
            .is_some_and(|n| n.value.as_deref() == Some("Fact: Two regions"))
    });
}

#[gpui::test]
fn explore_and_cite_a_fact(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Constraints\n\nFact: Works offline ^offline\nFact: Also local");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.click("doc.knowledge");
    ui.click("doc.facts");
    ui.wait(|s| s.find("doc.explore-0-0").is_some());
    ui.click("doc.explore-0-0");
    ui.wait(|s| s.find("doc.cite").is_some());
    ui.click("doc.cite");
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("Use disk");
    ui.wait(|s| s.find("doc.row-1").is_some());
    ui.click("doc.knowledge");
    ui.click("doc.graph");
    ui.wait(|s| s.find("doc.query").is_some_and(|n| n.focused));
    ui.cx.simulate_input(ui.window, "type:fact offline");
    ui.wait(|s| s.find("doc.graph-node-0").is_some() && s.find("doc.graph-node-1").is_none());
    ui.click("doc.graph-node-0");
    ui.wait(|s| {
        s.find("doc.graph-node-0").is_some_and(|n| {
            n.value
                .as_deref()
                .is_some_and(|v| v.contains("← based-on") && v.contains("Use disk"))
        })
    });
    ui.click("doc.graph-node-0");
    ui.wait(|s| {
        s.find("doc.graph-node-0")
            .is_some_and(|n| n.value.as_deref().is_some_and(|v| v.contains("→ based-on")))
    });
    ui.click("doc.graph-back");
    ui.wait(|s| s.find("doc.cite").is_some());
    ui.click("doc.graph-source");
    ui.wait(|s| s.find("doc.row-0").is_some());
}

#[gpui::test]
fn name_and_copy_a_statement_link(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Findings\n\n### Facts\n- α\n- β\n- γ");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.click("doc.knowledge");
    ui.click("doc.facts");
    ui.wait(|s| s.find("doc.explore-0-1").is_some());
    ui.click("doc.explore-0-1");
    ui.wait(|s| s.find("doc.add-anchor").is_some());
    ui.click("doc.add-anchor");
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("beta");
    ui.wait(|s| {
        s.find("doc.graph-node-1")
            .is_some_and(|n| n.value.as_deref() == Some("β  ^beta"))
    });
    ui.click("doc.graph-node-1");
    ui.wait(|s| s.find("doc.copy-link").is_some());
    ui.click("doc.copy-link");
    assert_eq!(
        ui.cx
            .read_from_clipboard()
            .and_then(|i| i.text())
            .as_deref(),
        Some("[[^beta]]")
    );
}

#[gpui::test]
fn filter_graph_types_and_retrace_search(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("Fact: Cache [[Profile]] ^cache\nDecision: Pending [[^missing]]");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.click("doc.knowledge");
    ui.click("doc.graph");
    ui.wait(|s| s.find("doc.graph-concept").is_some());
    ui.click("doc.graph-concept");
    ui.wait(|s| {
        s.find("doc.graph-node-0")
            .is_some_and(|n| n.label == "Concept")
    });
    ui.click("doc.graph-node-0");
    ui.wait(|s| s.find("doc.graph-back").is_some());
    ui.cx
        .update_window(ui.window, |_, window, cx| window.press("ctrl-k", cx))
        .unwrap();
    ui.wait(|s| {
        s.find("doc.query").is_some_and(|n| n.focused) && s.find("doc.graph-back").is_some()
    });
    ui.click("doc.graph-back");
    ui.wait(|s| {
        s.find("doc.query")
            .is_some_and(|n| n.value.as_deref() == Some("type:concept"))
    });
    ui.click("doc.graph-missing");
    ui.wait(|s| {
        s.find("doc.graph-node-0")
            .is_some_and(|n| n.label == "Missing")
    });
}

#[gpui::test]
fn start_pause_complete_and_review_the_month(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Setup\n#project=a\n- [ ] Prepare accounts");
    ui.wait(|s| s.find("doc.progress-0").is_some());
    ui.click("doc.progress-0");
    ui.wait(|s| s.find("doc.progress-0").is_some_and(|n| n.label == "Pause"));
    ui.click("doc.active");
    ui.wait(|s| s.find("doc.check-0").is_some());
    ui.click("doc.progress-0");
    ui.wait(|s| s.find("doc.check-0").is_none());
    ui.click("doc.open");
    ui.wait(|s| s.find("doc.check-0").is_some());
    ui.click("doc.check-0");
    ui.wait(|s| s.find("doc.check-0").is_none());
    ui.click("doc.reports");
    ui.click("doc.this-month");
    ui.wait(|s| {
        s.find("doc.report-0")
            .is_some_and(|n| n.label == "Prepare accounts")
    });
    ui.click("doc.report-completed");
    ui.wait(|s| {
        s.find("doc.report-0").is_some()
            && s.find("doc.report-completed").is_some_and(|n| n.selected)
    });
    ui.click("doc.query");
    ui.cx.simulate_input(ui.window, "#project=b");
    ui.wait(|s| {
        s.find("doc.report-0").is_none()
            && s.find("doc.report-count")
                .is_some_and(|n| n.label == "0 tasks")
    });
}

#[gpui::test]
fn shortcuts_reopen_sections_and_live_filtered_views(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Onboarding\n\nAccess checklist");
    ui.wait(|s| s.find("doc.pin-0").is_some());
    ui.click("doc.pin-0");
    ui.wait(|s| s.find("doc.pin-name").is_some_and(|n| n.focused));
    ui.click("doc.pin-save");
    ui.wait(|s| {
        s.find("doc.shortcut-0")
            .is_some_and(|n| n.label == "Onboarding")
    });
    ui.click("doc.knowledge");
    ui.click("doc.query");
    ui.cx.simulate_input(ui.window, "#project=a #repo");
    ui.wait(|s| s.find("doc.row-0").is_none());
    ui.click("doc.pin-view");
    ui.wait(|s| s.find("doc.pin-name").is_some_and(|n| n.focused));
    ui.cx.simulate_input(ui.window, "Project A repos");
    ui.snapshot();
    ui.cx
        .update_window(ui.window, |_, w, app| w.press("enter", app))
        .unwrap();
    ui.wait(|s| {
        s.find("doc.shortcut-1")
            .is_some_and(|n| n.label == "Project A repos")
    });
    ui.click("doc.journal");
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Backend\n\n#project=a #repo");
    ui.wait(|s| s.find("doc.row-1").is_some());
    let shutdown = ui
        .cx
        .read(|app| ui.app.read(app).platform().begin_shutdown())
        .unwrap();
    shutdown.shutdown(Duration::from_secs(5)).unwrap();
    ui.cx
        .update_window(ui.window, |_, w, _| w.remove_window())
        .unwrap();
    drop(ui);
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.shortcut-1").is_some());
    ui.click("doc.shortcut-1");
    ui.wait(|s| {
        s.find("doc.row-0").is_some_and(|n| n.label == "Backend") && s.find("doc.row-1").is_none()
    });
    ui.click("doc.shortcut-0");
    ui.wait(|s| {
        s.find("doc.row-0").is_some_and(|n| n.label == "Onboarding")
            && s.find("doc.row-1").is_none()
    });
    ui.click("doc.unpin-1");
    ui.wait(|s| s.find("doc.shortcut-1").is_none());
}

#[gpui::test]
fn pins_follow_edited_headings_and_restore_relative_reports(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Setup");
    ui.wait(|s| s.find("doc.pin-0").is_some());
    ui.click("doc.pin-0");
    ui.click("doc.pin-save");
    ui.wait(|s| s.find("doc.shortcut-0").is_some());
    ui.click("doc.row-0");
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.cx
        .update_window(ui.window, |_, w, app| w.press("ctrl-a", app))
        .unwrap();
    ui.enter("## Onboarding steps\n\nRead the docs");
    ui.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.label == "Onboarding steps")
    });
    ui.click("doc.reports");
    ui.click("doc.report-planned");
    ui.click("doc.next-quarter");
    ui.click("doc.pin-view");
    ui.click("doc.pin-save");
    ui.wait(|s| s.find("doc.shortcut-1").is_some());
    ui.click("doc.shortcut-0");
    ui.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.label == "Onboarding steps")
    });
    ui.click("doc.shortcut-1");
    ui.wait(|s| {
        s.find("doc.next-quarter").is_some_and(|n| n.selected)
            && s.find("doc.report-planned").is_some_and(|n| n.selected)
    });
}

impl Desktop {
    fn tabs(&self) -> Vec<String> {
        self.cx.read(|app| {
            self.app
                .read(app)
                .platform()
                .shell()
                .documents()
                .iter()
                .map(|d| d.title.clone())
                .collect()
        })
    }
    fn key(&mut self, key: &str) {
        self.cx
            .update_window(self.window, |_, w, app| w.press(key, app))
            .unwrap();
        self.snapshot();
    }
}

#[gpui::test]
fn native_tabs_keep_separate_drafts_and_close_only_clean_documents(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.cx.simulate_input(ui.window, "First draft");
    ui.snapshot();
    ui.key("ctrl-t");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|n| n.focused && n.value.as_deref() == Some(""))
    });
    ui.cx.simulate_input(ui.window, "Second draft");
    ui.snapshot();
    ui.key("ctrl-tab");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|n| n.focused && n.value.as_deref() == Some("First draft"))
    });
    ui.key("ctrl-w");
    assert_eq!(ui.tabs().len(), 2);
    ui.key("ctrl-tab");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|n| n.value.as_deref() == Some("Second draft"))
    });
    ui.click("doc.save");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.key("ctrl-w");
    ui.wait(|s| {
        s.find("doc.entry")
            .is_some_and(|n| n.value.as_deref() == Some("First draft"))
            && s.find("doc.row-0")
                .is_some_and(|n| n.label == "Second draft")
    });
    assert_eq!(ui.tabs(), ["Journal"]);
}

#[gpui::test]
fn independent_reports_and_section_tabs(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Onboarding\n\nWelcome");
    ui.wait(|s| s.find("doc.open-section-0").is_some());
    ui.click("doc.open-section-0");
    ui.wait(|s| s.find("doc.row-0").is_some_and(|n| n.label == "Onboarding"));
    assert_eq!(ui.tabs(), ["Journal", "Onboarding"]);
    ui.click("doc.reports");
    ui.click("doc.report-completed");
    ui.click("doc.query");
    ui.cx.simulate_input(ui.window, "#project=a");
    ui.snapshot();
    ui.click("doc.duplicate");
    ui.click("doc.report-planned");
    ui.click("doc.next-quarter");
    ui.click("doc.journal");
    ui.click("doc.reports");
    ui.wait(|s| {
        s.find("doc.report-completed").is_some_and(|n| n.selected)
            && s.find("doc.query")
                .is_some_and(|n| n.value.as_deref() == Some("#project=a"))
    });
    assert_eq!(ui.tabs().len(), 4);
}

#[gpui::test]
fn tabs_restore_queries_periods_and_active_document(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Setup\n\nFirst steps");
    ui.wait(|s| s.find("doc.open-section-0").is_some());
    ui.click("doc.open-section-0");
    ui.wait(|s| {
        s.find("doc.row-0").is_some_and(|n| n.label == "Setup") && s.find("doc.entry").is_none()
    });
    ui.click("doc.query");
    ui.cx.simulate_input(ui.window, "absent");
    ui.wait(|s| s.find("doc.row-0").is_none());
    ui.click("doc.knowledge");
    ui.click("doc.facts");
    ui.click("doc.query");
    ui.cx.simulate_input(ui.window, "#project=b");
    ui.snapshot();
    ui.click("doc.reports");
    ui.click("doc.next-quarter");
    ui.click("doc.report-planned");
    ui.wait(|s| {
        s.find("doc.report-count")
            .is_some_and(|n| n.label == "0 tasks")
    });
    let shutdown = ui
        .cx
        .read(|app| ui.app.read(app).platform().begin_shutdown())
        .unwrap();
    shutdown.shutdown(Duration::from_secs(5)).unwrap();
    ui.cx
        .update_window(ui.window, |_, w, _| w.remove_window())
        .unwrap();
    drop(ui);
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| {
        s.find("doc.report-planned").is_some_and(|n| n.selected)
            && s.find("doc.next-quarter").is_some_and(|n| n.selected)
    });
    assert_eq!(ui.tabs().len(), 4);
    ui.click("doc.knowledge");
    ui.wait(|s| {
        s.find("doc.facts").is_some_and(|n| n.selected)
            && s.find("doc.query")
                .is_some_and(|n| n.value.as_deref() == Some("#project=b"))
    });
    ui.click("doc.journal");
    ui.wait(|s| s.find("doc.open-section-0").is_some());
    ui.click("doc.open-section-0");
    ui.wait(|s| {
        s.find("doc.row-0").is_some_and(|n| n.label == "Setup") && s.find("doc.entry").is_none()
    });
    assert_eq!(ui.tabs().len(), 4);
}

#[gpui::test]
fn duplicate_keeps_graph_focus_and_leaves_the_original_search_alone(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.enter("## Design\nFact: Local storage ^local\nDecision: Use disk [[^local]]");
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.click("doc.knowledge");
    ui.click("doc.graph");
    ui.wait(|s| s.find("doc.graph-node-0").is_some());
    ui.click("doc.graph-node-0");
    ui.wait(|s| s.find("doc.copy-link").is_some());
    ui.click("doc.duplicate");
    ui.wait(|s| s.find("doc.copy-link").is_some());
    ui.click("doc.query");
    ui.cx.simulate_input(ui.window, "type:decision");
    ui.wait(|s| s.find("doc.graph-node-0").is_some() && s.find("doc.graph-node-1").is_none());
    ui.key("ctrl-tab");
    ui.wait(|s| {
        s.find("doc.graph-node-1").is_some()
            && s.find("doc.query")
                .is_some_and(|n| n.value.as_deref() == Some(""))
    });
}

#[gpui::test]
fn attachments_open_and_zoom_without_editing(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let picture = dir.path().join("Flow chart.svg");
    let doc = dir.path().join("Plan #1.pdf");
    fs::write(&picture, r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50" fill="blue"/></svg>"#).unwrap();
    fs::write(&doc, "plan").unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.click("doc.attach");
    ui.cx.simulate_path_prompt_response(|options| {
        assert!(options.multiple && options.files && !options.directories);
        Some(vec![doc, picture])
    });
    ui.wait(|s| {
        s.find("doc.entry").is_some_and(|n| {
            n.value
                .as_deref()
                .is_some_and(|v| v.contains("Flow%20chart.svg"))
        })
    });
    ui.click("doc.save");
    ui.wait(|s| s.find("doc.row-0").is_some());
    let title = ui.snapshot().find("doc.row-0").unwrap().visible.unwrap();
    let click = |dy| {
        VisualTestContext::from_window(ui.window, &ui.cx).simulate_click(
            point(px(title.x + 25.), px(title.y + title.height + dy)),
            Modifiers::default(),
        );
    };
    click(12.);
    assert_eq!(
        ui.cx.opened_path(),
        Some(dir.path().join("assets/Plan #1.pdf"))
    );
    click(40.);
    ui.wait(|s| s.find("doc.zoom-in").is_some());
    ui.click("doc.zoom-in");
    assert!(
        ui.snapshot()
            .find("doc.zoom-fit")
            .unwrap()
            .label
            .contains("125%")
    );
    ui.click("doc.zoom-out");
    ui.click("doc.image-open");
    assert_eq!(
        ui.cx.opened_path(),
        Some(dir.path().join("assets/Flow chart.svg"))
    );
    ui.click("doc.image-close");
    assert!(ui.snapshot().find("doc.cancel").is_none());
}

#[gpui::test]
fn attached_task_images_stay_compact_and_open_in_the_same_tab(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let picture = dir.path().join("Diagram.svg");
    fs::write(&picture, r#"<svg xmlns="http://www.w3.org/2000/svg" width="700" height="400"><rect width="700" height="400" fill="blue"/></svg>"#).unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.cx.simulate_input(ui.window, "- [ ] Review");
    ui.click("doc.attach");
    ui.cx.simulate_path_prompt_response(|_| Some(vec![picture]));
    ui.wait(|s| {
        s.find("doc.entry").is_some_and(|n| {
            n.value.as_deref() == Some("- [ ] Review ![Diagram.svg](../assets/Diagram.svg)")
        })
    });
    ui.click("doc.save");
    ui.wait(|s| s.find("doc.check-0").is_some());
    let task = ui.snapshot().find("doc.task-0").unwrap().visible.unwrap();
    assert!(task.height < 90., "{task:?}");
    VisualTestContext::from_window(ui.window, &ui.cx).simulate_click(
        point(px(task.x + 84.), px(task.center().1)),
        Modifiers::default(),
    );
    ui.wait(|s| s.find("doc.image-close").is_some());
    ui.click("doc.image-close");
    assert!(ui.snapshot().find("doc.cancel").is_none());
}

#[gpui::test]
fn about_shows_the_package_version_and_preserves_the_draft(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.cx.simulate_input(ui.window, "Keep this thought");
    ui.click("doc.about");
    assert!(
        ui.snapshot()
            .find("doc.version")
            .unwrap()
            .label
            .contains(env!("CARGO_PKG_VERSION"))
    );
    ui.click("doc.sponsor");
    assert_eq!(
        ui.cx.opened_url().as_deref(),
        Some("https://github.com/sponsors/IllyaYalovyy")
    );
    ui.click("doc.about-close");
    assert_eq!(
        ui.snapshot().find("doc.entry").unwrap().value.as_deref(),
        Some("Keep this thought")
    );
}

#[gpui::test]
fn reusable_list_in_its_own_tab(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join("journal")).unwrap();
    let path = dir.path().join("journal/2026-01-02.md");
    fs::write(&path, "## Packing\n#check-lists\n- [ ] Charger\n").unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.row-0").is_some());
    ui.click("doc.checklists");
    ui.wait(|s| s.find("doc.new-checklist").is_some() && s.find("doc.open-section-0").is_some());
    ui.click("doc.open-section-0");
    ui.wait(|s| s.find("doc.item-0-2").is_some());
    ui.click("doc.item-0-2");
    ui.wait(|s| s.find("doc.reset-0").is_some());
    assert!(fs::read_to_string(&path).unwrap().contains("[x] Charger"));
    ui.click("doc.reset-0");
    ui.wait(|s| s.find("doc.reset-0").is_none() && s.find("doc.item-0-2").is_some());
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "## Packing\n#check-lists\n- [ ] Charger\n"
    );
}

#[gpui::test]
fn create_checklist_and_convert_list_lines_in_draft(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut ui = launch(cx, dir.path());
    ui.wait(|s| s.find("doc.checklists").is_some());
    ui.click("doc.checklists");
    ui.wait(|s| s.find("doc.new-checklist").is_some());
    ui.click("doc.new-checklist");
    ui.wait(|s| s.find("doc.entry").is_some_and(|n| n.focused));
    ui.cx.simulate_input(ui.window, "Travel");
    ui.click("doc.convert");
    ui.enter("Keys\n- Hat\n  1. Cap\n```\n- Code\n```");
    ui.wait(|s| s.find("doc.row-0").is_some_and(|n| n.label == "Travel"));
    ui.click("doc.row-0");
    ui.wait(|s| s.find("doc.make-items").is_some());
    ui.click("doc.make-items");
    let snapshot = ui.snapshot();
    let draft = snapshot
        .find("doc.entry")
        .unwrap()
        .value
        .as_deref()
        .unwrap();
    assert!(
        draft.ends_with("- [ ] Keys\n- [ ] Hat\n  - [ ] Cap\n```\n- Code\n```"),
        "{draft}"
    );
    ui.click("doc.cancel");
    ui.wait(|s| {
        s.find("doc.row-0")
            .is_some_and(|n| n.value.as_deref().unwrap().contains("- Hat"))
    });
}
