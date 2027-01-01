//! File selection and a tab-local, scrollable image viewer.
use super::{Event, View, button};
use gpui::{
    AnyElement, ClickEvent, IntoElement, ObjectFit, ParentElement as _, PathPromptOptions,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    component::{
        ActiveTheme as _, Sizable as _,
        button::{Button, ButtonVariants as _},
    },
    div, img, relative,
};
use gpui::{InteractiveElement as _, base::StyledExt as _, prelude::FluentBuilder as _};
use retrowork_workbench::{
    semantics::{Control, Role},
    views::EventSink,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use url::Url;

#[derive(Clone)]
pub(super) struct Links {
    pub events: Arc<EventSink<Event>>,
    root: Arc<Path>,
}

impl Links {
    pub fn new(root: &Path, cx: &View<'_>) -> Self {
        Self {
            events: Arc::new(cx.sink("stream")),
            root: root.into(),
        }
    }

    pub fn file(&self, target: &str) -> Option<PathBuf> {
        local(&self.root, target)
    }

    pub fn image(&self, target: &str) -> Option<PathBuf> {
        preview_path(&self.root, target)
    }
}

fn preview_path(root: &Path, target: &str) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let path = local(&root, target)?;
    if !path.starts_with(&root) {
        return None;
    }
    let path = path.canonicalize().ok()?;
    (path.starts_with(root) && path.is_file()).then_some(path)
}

fn local(root: &Path, target: &str) -> Option<PathBuf> {
    if target.is_empty() || target.starts_with(['#', '?']) || target.starts_with("//") {
        return None;
    }
    let journal = std::path::absolute(root.join("journal")).ok()?;
    let url = Url::from_directory_path(journal).ok()?.join(target).ok()?;
    if url.scheme() != "file" || url.host().is_some() {
        return None;
    }
    url.to_file_path().ok()
}

pub(super) fn picker(cx: &View<'_>) -> AnyElement {
    let sink = Arc::new(cx.sink("attach"));
    let pick = Button::new("attach")
        .small()
        .ghost()
        .label("Attach")
        .on_click(move |_: &ClickEvent, window, app| {
            let sink = sink.clone();
            let selection = app.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: true,
                prompt: Some("Attach".into()),
            });
            window
                .spawn(app, async move |cx| {
                    let event = match selection.await {
                        Ok(Ok(Some(paths))) if !paths.is_empty() => Event::Attach(paths),
                        Ok(Err(e)) => Event::FileError(format!("Could not select files. {e}")),
                        _ => return,
                    };
                    let _ = cx.update(|window, app| sink.send(event, window, app));
                })
                .detach();
        });
    div()
        .relative()
        .child(pick)
        .child(cx.observe(Control::new("attach", Role::Button, "Attach files")))
        .into_any_element()
}

pub(super) fn viewer(path: &Path, zoom: u16, cx: &View<'_>) -> AnyElement {
    let change = |level| Event::Preview(Some((path.to_owned(), level)));
    let scale = relative(f32::from(zoom) / 100.);
    let file = path.to_owned();
    let open = Button::new("image-open")
        .small()
        .ghost()
        .label("Open file")
        .on_click(move |_: &ClickEvent, _, app| app.open_with_system(&file));
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let bar = div()
        .flex()
        .items_center()
        .gap_1()
        .pb_2()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_semibold()
                .child(name),
        )
        .child(button(
            cx,
            "zoom-out",
            "−",
            change((zoom - 25).max(25)),
            false,
        ))
        .child(button(
            cx,
            "zoom-fit",
            &format!("Fit · {zoom}%"),
            change(100),
            false,
        ))
        .child(button(
            cx,
            "zoom-in",
            "+",
            change((zoom + 25).min(800)),
            false,
        ))
        .child(div().relative().child(open).child(cx.observe(Control::new(
            "image-open",
            Role::Button,
            "Open file",
        ))))
        .child(button(
            cx,
            "image-close",
            "Close",
            Event::Preview(None),
            true,
        ));
    let picture = img(path.to_owned())
        .id("image")
        .size_full()
        .max_w_full()
        .max_h_full()
        .object_fit(ObjectFit::Contain)
        .with_fallback(|| {
            div()
                .child("Image unavailable. Try Open file.")
                .into_any_element()
        });
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .pb_3()
        .child(bar)
        .child(
            div().flex_1().min_h_0().relative().child(
                div()
                    .id("image-viewport")
                    .absolute()
                    .inset_0()
                    .bg(cx.app.theme().muted)
                    .rounded_md()
                    .overflow_scroll()
                    .when(zoom < 100, |s| s.flex().items_center().justify_center())
                    .child(div().flex().w(scale).h(scale).child(picture)),
            ),
        )
        .into_any_element()
}

#[test]
fn local_paths_follow_the_daily_file_and_reject_remote_hosts() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    assert_eq!(
        local(root, "../assets/a%23b%20c"),
        Some(root.join("assets/a#b c"))
    );
    assert_eq!(local(root, "next.pdf"), Some(root.join("journal/next.pdf")));
    for invalid in [
        "#topic",
        "https://example.org/image.png",
        "file://host/a",
        "//host/a",
        "data:text/plain,test",
        "custom:/path",
        "https://localhost/a",
    ] {
        assert!(local(root, invalid).is_none());
    }
}

#[cfg(unix)]
#[test]
fn automatic_previews_cannot_escape_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    let vault = dir.path().join("vault");
    let outside = dir.path().join("outside.png");
    std::fs::create_dir_all(vault.join("journal")).unwrap();
    std::fs::write(&outside, "private").unwrap();
    std::os::unix::fs::symlink(&outside, vault.join("journal/linked.png")).unwrap();
    assert!(preview_path(&vault, "linked.png").is_none());
    assert!(preview_path(&vault, "../../outside.png").is_none());
    assert!(preview_path(&vault, "https://example.org/image.png").is_none());
    let inside = vault.join("journal/inside.png");
    std::fs::write(&inside, "preview").unwrap();
    assert_eq!(preview_path(&vault, "inside.png"), Some(inside));
    assert_eq!(
        local(&vault, Url::from_file_path(&outside).unwrap().as_str()),
        Some(outside)
    );
}
