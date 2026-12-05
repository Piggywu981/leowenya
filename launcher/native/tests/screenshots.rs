// SPDX-License-Identifier: GPL-3.0-or-later

//! Screenshots of the launcher's window, drawn offscreen on tiny-skia (no GPU, no display): every
//! page in Sunset dark and light, the Play page's states, and the folded sidebar. Each is written
//! as a PNG to `$VICTORY_LAUNCHER_SCREENSHOTS`, or to `target/tmp/screenshots`, to look at; the
//! test checks what can be checked of a picture: its size, the window's clear corners, and that
//! it isn't blank. Everything shown is made up: no game files are read.

mod common;

use std::path::PathBuf;

use iced::Size;

use leonwenya_lib::app::{Launcher, Page, Running};
use leonwenya_lib::commands::{self, Platform};
use leonwenya_lib::config::{Detail, Language, Shade};
use leonwenya_lib::output::Tracker;
use leonwenya_lib::state::{Kind, Outcome};

use common::{Session, launcher, write_png};

const WIDE: Size = Size::new(980.0, 680.0);
const NARROW: Size = Size::new(520.0, 680.0);
/// The reference sketch's window, its page 1040 by 754 as the scene's budget is measured.
const LARGE: Size = Size::new(1282.0, 802.0);

fn folder() -> PathBuf {
    std::env::var_os("VICTORY_LAUNCHER_SCREENSHOTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("screenshots"))
}

/// Made-up folders.
fn configured(launcher: &mut Launcher) {
    launcher.settings.game_exe = "/games/game_scarlett_master.exe".to_owned();
    launcher.settings.data_dir = "/home/player/victory-data".to_owned();
    launcher.settings.cache_dir = "/home/player/victory-cache".to_owned();
    launcher.disk.game_exe = true;
}

/// A build part of the way, as made-up cargo lines say.
fn building(launcher: &mut Launcher) {
    configured(launcher);
    let command = commands::build(Platform::current(), "/src/Victory");
    let mut tracker = Tracker::plain();
    for line in [
        "   Compiling victory-gpu v0.1.0",
        "   Compiling victory-shader v0.1.0",
        "   Compiling victory v0.1.0",
        "  [made-up progress line from a tool]",
    ] {
        tracker.feed(line);
    }
    launcher.running = Some(Running {
        kind: Kind::Build,
        command,
        pid: None,
        tracker,
        cancelled: false,
    });
}

fn not_bootable(launcher: &mut Launcher) {
    configured(launcher);
    launcher.disk.victory = false;
}

fn failed(launcher: &mut Launcher) {
    configured(launcher);
    let command = commands::build(Platform::current(), "/src/Victory");
    let mut tracker = Tracker::plain();
    for line in [
        "   Compiling victory v0.1.0",
        "error[E0432]: unresolved import `victory_gpu` (made-up failure for the screenshot)",
    ] {
        tracker.feed(line);
    }
    launcher.last = Some((
        Outcome {
            kind: Kind::Build,
            code: Some(1),
            cancelled: false,
            words: tracker.last_words(),
        },
        command,
        tracker,
    ));
}

/// Draws one screenshot, checks it, and writes it.
fn shot(name: &str, shade: Shade, size: Size, set_up: impl Fn(&mut Launcher)) {
    let mut launcher = launcher();
    launcher.settings.shade = shade;
    set_up(&mut launcher);
    let mut session = Session::new(launcher, size);
    session.settle_scene(1.0);
    let rgba = session.render(1.0);
    let (width, height) = (size.width as u32, size.height as u32);
    assert_eq!(rgba.len(), (width * height * 4) as usize, "{name}");
    let alpha = |x: u32, y: u32| rgba[((y * width + x) * 4 + 3) as usize];
    // The frame's corners are clear on a transparent window (Linux); the middle is opaque.
    if session
        .launcher
        .style(&session.launcher.theme())
        .background_color
        .a
        == 0.0
    {
        assert_eq!(alpha(0, 0), 0, "{name}: top left corner");
        assert_eq!(
            alpha(width - 1, height - 1),
            0,
            "{name}: bottom right corner"
        );
    }
    assert_eq!(alpha(width / 2, height / 2), 255, "{name}: the middle");
    // Not one color: something's drawn.
    let first = &rgba[(width * height * 2) as usize..(width * height * 2 + 4) as usize];
    assert!(rgba.chunks(4).any(|pixel| pixel != first), "{name}: blank");
    let mode = match shade {
        Shade::Dark => "dark",
        Shade::Light => "light",
    };
    write_png(
        &folder().join(format!("{name}-{mode}.png")),
        (width, height),
        &rgba,
    );
}

fn both(name: &str, size: Size, set_up: impl Fn(&mut Launcher)) {
    for shade in [Shade::Dark, Shade::Light] {
        shot(name, shade, size, &set_up);
    }
}

#[test]
fn play_idle_with_nothing_configured() {
    both("play-idle", WIDE, |_| {});
}

#[test]
fn play_build_running() {
    both("play-building", WIDE, building);
}

#[test]
fn play_not_bootable_yet() {
    both("play-not-bootable", WIDE, not_bootable);
}

#[test]
fn play_failed_command() {
    both("play-failed", WIDE, failed);
}

#[test]
fn settings_pages() {
    both("game-files", WIDE, |launcher| {
        configured(launcher);
        launcher.page = Page::GameFiles;
    });
    both("build", WIDE, |launcher| {
        launcher.page = Page::Build;
    });
    both("diagnostics", WIDE, |launcher| {
        launcher.page = Page::Diagnostics;
        launcher.settings.detail = Detail::Custom;
    });
}

#[test]
fn performance_page() {
    both("performance", WIDE, |launcher| {
        launcher.page = Page::Performance;
        launcher.settings.detail = Detail::Hydra;
    });
}

#[test]
fn your_card() {
    both("performance-card", WIDE, |launcher| {
        configured(launcher);
        launcher.page = Page::Performance;
        launcher.settings.detail = Detail::Hydra;
        launcher.card = Some("NVIDIA GeForce RTX 4070".to_owned());
    });
    both("performance-card-unknown", WIDE, |launcher| {
        configured(launcher);
        launcher.page = Page::Performance;
        launcher.card = Some("Intel(R) Iris(R) Xe Graphics".to_owned());
    });
    both("performance-card-silent", WIDE, |launcher| {
        configured(launcher);
        launcher.page = Page::Performance;
    });
}

#[test]
fn switches_page() {
    both("switches", WIDE, |launcher| {
        configured(launcher);
        launcher.page = Page::Switches;
        launcher
            .settings
            .overrides
            .insert("VICTORY_TEARING".to_owned(), "0".to_owned());
        launcher
            .settings
            .overrides
            .insert("VICTORY_TEXTURE_STAGE_MS".to_owned(), "12".to_owned());
    });
    both("switches-search", WIDE, |launcher| {
        configured(launcher);
        launcher.page = Page::Switches;
        launcher.search = "texture".to_owned();
    });
}

/// The same pages in Chinese, to look at the wording: every word goes through
/// [`leonwenya_lib::lang`], and a missing row falls back to the English, which is visible here as
/// a bare English sentence among Chinese ones.
#[test]
fn the_pages_in_chinese() {
    for (name, page) in [
        ("play-zh", Page::Play),
        ("game-files-zh", Page::GameFiles),
        ("performance-zh", Page::Performance),
        ("switches-zh", Page::Switches),
        ("diagnostics-zh", Page::Diagnostics),
        ("build-zh", Page::Build),
    ] {
        let set_up = |launcher: &mut Launcher| {
            configured(launcher);
            launcher.settings.language = Language::Zh;
            launcher.settings.detail = Detail::Custom;
            launcher.disk.victory = true;
            launcher.page = page;
            if page == Page::Performance {
                launcher.card = Some("AMD Radeon RX 7800 XT".to_owned());
            }
        };
        both(name, WIDE, set_up);
    }
}

#[test]
fn play_scene_at_the_sketchs_size() {
    both("play-scene-large", LARGE, not_bootable);
    both("play-scene-large-building", LARGE, building);
}

#[test]
fn folded_sidebar() {
    both("folded-sidebar", NARROW, |_| {});
    both("folded-page", NARROW, |launcher| {
        not_bootable(launcher);
        launcher.chrome.show_page();
    });
}
