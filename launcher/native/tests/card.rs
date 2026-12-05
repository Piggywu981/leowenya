// SPDX-License-Identifier: GPL-3.0-or-later

//! The Performance page's card row: the press writes every setting the row carries, and the row it
//! picks for a name follows the table in `src/cards.rs` rather than a guess made here.

use std::path::PathBuf;

use leonwenya_lib::app::{Launcher, Message};
use leonwenya_lib::cards;
use leonwenya_lib::config::{Console, Detail, Dlss, Res, Sharpen};
use leonwenya_lib::ui::window::FrameSetting;

fn launcher() -> Launcher {
    let (launcher, _boot) = Launcher::boot(
        Ok(PathBuf::from("/src/Victory")),
        None,
        FrameSetting::from_env(),
    );
    launcher
}

#[test]
fn the_row_for_a_card_writes_what_it_says_it_writes() {
    let mut launcher = launcher();
    launcher.card = Some("AMD Radeon RX 7800 XT".to_owned());

    let (profile, at, matched) = cards::suggestion("AMD Radeon RX 7800 XT");
    assert!(matched, "the table lists this card: {}", profile.name);

    let _ = launcher.update(Message::Profile(at));
    assert_eq!(launcher.settings.console, profile.console);
    assert_eq!(launcher.settings.dlss, profile.dlss);
    assert_eq!(launcher.settings.res, profile.res);
    assert_eq!(launcher.settings.detail, profile.detail);
    assert_eq!(launcher.settings.sharpen, profile.sharpen);
    assert_eq!(launcher.settings.console, Console::SeriesX);
    assert_eq!(launcher.settings.dlss, Dlss::Quality);
    assert_eq!(launcher.settings.res, Res::R1440);
    assert_eq!(launcher.settings.detail, Detail::Hydra);
    assert_eq!(launcher.settings.sharpen, Sharpen::Off);
    let note = launcher.note.as_deref().unwrap_or_default();
    assert!(note.contains(profile.name), "{note}");
}

#[test]
fn a_card_the_table_never_heard_of_gets_the_safe_start() {
    let mut launcher = launcher();
    launcher.card = Some("Intel(R) Iris(R) Xe Graphics".to_owned());

    let (_, at, matched) = cards::suggestion("Intel(R) Iris(R) Xe Graphics");
    assert!(!matched);
    let _ = launcher.update(Message::Profile(at));
    assert_eq!(launcher.settings.console, Console::SeriesS);
    assert_eq!(launcher.settings.res, Res::R1080to1440);
}

#[test]
fn a_row_that_is_not_there_changes_nothing() {
    let mut launcher = launcher();
    let before = launcher.settings.clone();
    let _ = launcher.update(Message::Profile(cards::profiles().len()));
    assert_eq!(launcher.settings.console, before.console);
    assert_eq!(launcher.settings.dlss, before.dlss);
    assert_eq!(launcher.settings.res, before.res);
    assert_eq!(launcher.note, None);
}

/// Asks the machine the launcher is running on. Says nothing when the machine will not answer,
/// which is what a runner without Windows management tools looks like.
#[test]
fn the_machine_can_be_asked_which_card_it_has() {
    let names = cards::detected();
    if names.is_empty() {
        return;
    }
    let card = cards::pick(&names).expect("an adapter was read, so one of them is a card");
    let (profile, _, matched) = cards::suggestion(&card);
    println!("adapters {names:?} → {card} → {} ({matched})", profile.name);
}
