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
    assert!(md.contains("A quiet morning.\n\n### Plans\n- [x] Visit museum\nBring camera."));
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
