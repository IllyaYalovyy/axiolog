//! Axiolog desktop application.
#![forbid(unsafe_code)]

mod app;
mod view;

use gpui::{Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use std::{env, path::PathBuf, process::ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let folder = args.next();
    if matches!(folder.as_deref(), Some(flag) if flag == "--version" || flag == "-V") {
        println!(concat!("Axiolog ", env!("CARGO_PKG_VERSION")));
        return ExitCode::SUCCESS;
    }
    if folder
        .as_deref()
        .is_some_and(|arg| arg == "-h" || arg == "--help")
    {
        println!(
            "Axiolog [FOLDER] | --version\n\nOpen the local journal in FOLDER (default: ~/Axiolog)."
        );
        return ExitCode::SUCCESS;
    }
    if args.next().is_some()
        || folder
            .as_ref()
            .is_some_and(|arg| arg.to_string_lossy().starts_with('-'))
    {
        eprintln!("Usage: axiolog [FOLDER]");
        return ExitCode::from(2);
    }
    let Some(root) = folder
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join("Axiolog")))
    else {
        eprintln!("Choose a journal folder with axiolog FOLDER");
        return ExitCode::from(2);
    };
    if gpui::guess_compositor() == "headless" {
        eprintln!("Axiolog requires a graphical session.");
        return ExitCode::FAILURE;
    }
    gpui::application()
        .with_assets(gpui::assets::AllAssets)
        .run(move |cx| {
            retrowork_workbench::init(cx);
            let platform = app::build(&root).unwrap_or_else(|err| {
                eprintln!("Cannot start Axiolog: {err:#}");
                std::process::exit(1)
            });
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Axiolog".into()),
                    ..Default::default()
                }),
                app_id: Some("io.github.illyayalovyy.axiolog".into()),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1060.), px(780.)),
                    cx,
                ))),
                ..Default::default()
            };
            let opening = retrowork_workbench::open_workbench(platform, options, cx);
            cx.spawn(async move |cx| match opening.await {
                Ok(_) => cx.update(|cx| cx.activate(true)),
                Err(error) => {
                    eprintln!("Cannot open Axiolog: {error:#}");
                    std::process::exit(1)
                }
            })
            .detach();
        });
    ExitCode::SUCCESS
}

#[cfg(test)]
mod interaction;
