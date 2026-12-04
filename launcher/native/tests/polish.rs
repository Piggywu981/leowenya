// SPDX-License-Identifier: GPL-3.0-or-later

//! Every page and the Play page's states, in both modes, at the smallest window, the default and
//! 1920x1080, drawn offscreen for a look over the whole launcher: written as PNGs to
//! `$VICTORY_LAUNCHER_SCREENSHOTS/polish/<size>/<name>-<mode>.png`. Each is checked not to be
//! blank, and its middle opaque. Everything shown is made up.

mod common;

use std::path::PathBuf;

use iced::Size;

use leonwenya_lib::app::{LEAST, Launcher, Page, SIZE};
use leonwenya_lib::config::Shade;
use leonwenya_lib::state::{Kind, Outcome};

use common::{Session, launcher, write_png};

fn set_up(launcher: &mut Launcher, state: &str) {
    let configured = |launcher: &mut Launcher| {
        launcher.settings.game_exe = "/games/game_scarlett_master.exe".to_owned();
        launcher.disk.game_exe = true;
    };
    match state {
        "play-idle" => {}
        "play-not-bootable" => {
            configured(launcher);
            launcher.settings.game_exe = "/games/not-there.exe".to_owned();
            launcher.disk.game_exe = false;
        }
        "play-failed" => {
            configured(launcher);
            let mut tracker = leonwenya_lib::output::Tracker::plain();
            tracker.feed("ERROR: made-up failure with a long message that has to wrap inside the text column, as a real one might");
            launcher.last = Some((
                Outcome {
                    kind: Kind::Build,
                    code: Some(1),
                    cancelled: false,
                    words: tracker.last_words(),
                },
                leonwenya_lib::commands::Command {
                    program: "cargo".to_owned(),
                    args: vec!["build".to_owned(), "--release".to_owned()],
                    env: Vec::new(),
                    cwd: String::new(),
                },
                tracker,
            ));
        }
        "game-files" => {
            configured(launcher);
            launcher.settings.data_dir =
                "/a/very/long/path/to/a/data/folder/on/another/drive/victory-data".to_owned();
            launcher.page = Page::GameFiles;
        }
        "build" => launcher.page = Page::Build,
        "performance" => launcher.page = Page::Performance,
        "diagnostics" => launcher.page = Page::Diagnostics,
        _ => unreachable!(),
    }
}

#[test]
fn every_page_at_three_sizes() {
    let folder = std::env::var_os("VICTORY_LAUNCHER_SCREENSHOTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("screenshots"))
        .join("polish");
    let sizes = [
        ("smallest", LEAST),
        ("default", SIZE),
        ("large", Size::new(1920.0, 1080.0)),
    ];
    let states = [
        "play-idle",
        "play-not-bootable",
        "play-failed",
        "game-files",
        "build",
        "performance",
        "diagnostics",
    ];
    for (label, size) in sizes {
        for state in states {
            for shade in [Shade::Dark, Shade::Light] {
                let mut app = launcher();
                app.settings.shade = shade;
                set_up(&mut app, state);
                let mut session = Session::new(app, size);
                session.settle_scene(1.0);
                let rgba = session.render(1.0);
                let (width, height) = (size.width as u32, size.height as u32);
                let middle = ((height / 2 * width + width / 2) * 4 + 3) as usize;
                assert_eq!(rgba[middle], 255, "{label} {state}");
                let mode = match shade {
                    Shade::Dark => "dark",
                    Shade::Light => "light",
                };
                write_png(
                    &folder.join(label).join(format!("{state}-{mode}.png")),
                    (width, height),
                    &rgba,
                );
            }
        }
    }
}
