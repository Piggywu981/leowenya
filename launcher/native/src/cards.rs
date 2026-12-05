// SPDX-License-Identifier: GPL-3.0-or-later
// Native launcher for the Victory runtime; see this repository's AGENTS.md.

//! What the launcher suggests for the video card in the machine.
//!
//! The title's settings are the console's: Series S and Series X are the two things it was built
//! for. A PC card is neither, so a window that only offers those two leaves the one question a new
//! player has unanswered — which of them for *this* card. These rows answer it: each names a family
//! of cards, mirrors one console's settings, and says what it is.
//!
//! What none of them is, is a measurement. Nobody here has run this title on these cards, and the
//! repository's rules about invented numbers apply to a launcher as much as to a pull request, so
//! every note says "a starting point" and no row claims a frame rate. The rows are ordered from the
//! strongest card to the weakest; the last one matches nothing and is what an unrecognised name
//! gets, which is why a card the table has never heard of still ends up playable rather than
//! unconfigured.
//!
//! The adapter's name comes from Windows, once, when the window opens: `Get-CimInstance
//! Win32_VideoController` through PowerShell, and `wmic` when that is not there. It is asked for on
//! a thread of its own (`ask`) so the window never waits for it, and a machine that will not answer
//! simply has no row on the Performance page rather than an error.

use crate::config::{Console, Detail, Dlss, Res, Sharpen};
use iced::Task;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// One starting point: which console's settings to mirror, how hard to lean on upscaling, and what
/// the row admits about itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    /// What the row is called: the cards it is for.
    pub name: &'static str,
    /// The same, in Chinese; the table is written in both.
    pub name_zh: &'static str,
    /// What it does to the settings, and the honest limit of it.
    pub note: &'static str,
    /// The same, in Chinese.
    pub note_zh: &'static str,
    /// Lower-case fragments looked for in the name Windows gives the adapter. The last row has
    /// none, so it catches everything.
    pub matches: &'static [&'static str],
    pub console: Console,
    pub dlss: Dlss,
    pub res: Res,
    pub detail: Detail,
    pub sharpen: Sharpen,
}

/// From the strongest card to the weakest, with the catch-all last.
pub const PROFILES: &[Profile] = &[
    Profile {
        name: "RTX 5080, 5090, 4080 and 4090",
        note: "Series X at 4K with DLSS Quality: the most this title asks for. A starting point, \
               not a measured frame rate.",
        name_zh: "RTX 5080、5090、4080、4090",
        note_zh: "Series X 档、4K、DLSS 质量优先：这是这个游戏要求最高的一档。只是起点，不是实测帧数。",
        matches: &["rtx 5090", "rtx 5080", "rtx 4090", "rtx 4080"],
        console: Console::SeriesX,
        dlss: Dlss::Quality,
        res: Res::R4k,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
    Profile {
        name: "RTX 5070, 4070 and the laptop 50 and 40-series",
        note: "Series X at 1440p with DLSS Balanced, which leaves the frame generation above it \
               some room. A starting point, not a measured frame rate.",
        name_zh: "RTX 5070、4070 与笔记本 50、40 系",
        note_zh: "Series X 档、1440p、DLSS 均衡，给上面的帧生成留点余量。只是起点，不是实测帧数。",
        // A laptop 4090 or 4080 never reaches this row: the row above matches those names first.
        matches: &["rtx 5070", "rtx 5060", "rtx 5050", "rtx 4070", "rtx 4060", "rtx 4050"],
        console: Console::SeriesX,
        dlss: Dlss::Balanced,
        res: Res::R1440,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
    Profile {
        name: "RTX 30-series",
        note: "Series X at 1440p with DLSS Performance: the same number of pixels, upscaled \
               harder. A starting point, not a measured frame rate.",
        name_zh: "RTX 30 系",
        note_zh: "Series X 档、1440p、DLSS 性能：像素数不变，放大得更狠。只是起点，不是实测帧数。",
        matches: &["rtx 3090", "rtx 3080", "rtx 3070", "rtx 3060", "rtx 3050"],
        console: Console::SeriesX,
        dlss: Dlss::Performance,
        res: Res::R1440,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
    Profile {
        name: "RTX 20-series and GTX 16-series",
        note: "Series S' lighter profile at 1440p, upscaled: these cards are the oldest the runtime \
               is likely to be happy on. A starting point, not a measured frame rate.",
        name_zh: "RTX 20 系与 GTX 16 系",
        note_zh: "Series S 那套更轻的设置在 1440p 上放大：运行时能好好跑的老卡大概到这一档。只是起点，不是实测帧数。",
        matches: &["rtx 2080", "rtx 2070", "rtx 2060", "gtx 1660", "gtx 1650"],
        console: Console::SeriesS,
        dlss: Dlss::Balanced,
        res: Res::R1440,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
    Profile {
        name: "RX 9000, 7900 and 7800",
        note: "Series X at 1440p with DLSS Quality. The mode name is the window's; on these cards \
               the runtime reaches for its own upscaler. A starting point, not a measured frame \
               rate.",
        name_zh: "RX 9000、7900、7800",
        note_zh: "Series X 档、1440p、DLSS 质量优先。模式名只是这个窗口的叫法；在这类卡上运行时用的是它自己的放大。只是起点，不是实测帧数。",
        matches: &["rx 9070", "rx 9060", "rx 7900", "rx 7800", "rx 7700"],
        console: Console::SeriesX,
        dlss: Dlss::Quality,
        res: Res::R1440,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
    Profile {
        name: "RX 6000 and 7000 midrange",
        note: "Series X at 1440p with DLSS Performance. A starting point, not a measured frame \
               rate.",
        name_zh: "RX 6000 与 7000 中端",
        note_zh: "Series X 档、1440p、DLSS 性能。只是起点，不是实测帧数。",
        matches: &["rx 7600", "rx 6950", "rx 6900", "rx 6800", "rx 6750", "rx 6700", "rx 6600",
                   "rx 6500", "rx 5700"],
        console: Console::SeriesX,
        dlss: Dlss::Performance,
        res: Res::R1440,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
    Profile {
        name: "Arc A770, A750 and B580",
        note: "Series X at 1440p with DLSS Balanced. A starting point, not a measured frame rate.",
        name_zh: "Arc A770、A750、B580",
        note_zh: "Series X 档、1440p、DLSS 均衡。只是起点，不是实测帧数。",
        matches: &["arc a770", "arc a750", "arc a580", "arc b580", "arc b570"],
        console: Console::SeriesX,
        dlss: Dlss::Balanced,
        res: Res::R1440,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
    Profile {
        name: "Everything else, integrated cards included",
        note: "Series S' own profile at the resolution it renders at. Nothing in this table \
               matched the name, so this is the safe start rather than a guess.",
        name_zh: "其他所有，包括核显",
        note_zh: "Series S 自己的设置，用它自己的渲染分辨率。表里没有一行对得上这个名字，所以这是安全的起点，不是猜的。",
        matches: &[],
        console: Console::SeriesS,
        dlss: Dlss::Performance,
        res: Res::R1080to1440,
        detail: Detail::Hydra,
        sharpen: Sharpen::Off,
    },
];

/// Every row, strongest first.
pub fn profiles() -> &'static [Profile] {
    PROFILES
}

/// The row for this card, where it sits in [`PROFILES`], and whether the name matched a row or fell
/// through to the catch-all.
pub fn suggestion(card: &str) -> (&'static Profile, usize, bool) {
    let name = card.to_lowercase();
    let found = PROFILES
        .iter()
        .position(|profile| profile.matches.iter().any(|part| name.contains(part)));
    match found {
        Some(at) => (&PROFILES[at], at, true),
        None => {
            let at = PROFILES.len() - 1;
            (&PROFILES[at], at, false)
        }
    }
}

/// The cards Windows names, as it spells them, with the ones that cannot draw a game removed.
///
/// A machine with both an integrated and a discrete card lists both, in no promised order, so the
/// discrete one is preferred: the title runs on the card the runtime picks, and that is the one
/// worth configuring.
pub fn cards_in(output: &str) -> Vec<String> {
    let mut found: Vec<String> = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !line.eq_ignore_ascii_case("name"))
        .filter(|line| !is_software(line))
        .map(str::to_owned)
        .collect();
    found.dedup();
    found
}

/// Adapters that are a driver's stand-in rather than a card: nothing to configure, and matching one
/// would give the wrong row.
fn is_software(card: &str) -> bool {
    let name = card.to_lowercase();
    [
        "microsoft basic display",
        "microsoft remote display",
        "remote display adapter",
        "virtual",
        "parsec",
        "spacedesk",
        "displaylink",
        "idd",
    ]
    .iter()
    .any(|part| name.contains(part))
}

/// Whether this name belongs to a card rather than to a processor's built-in graphics.
fn is_discrete(card: &str) -> bool {
    let name = card.to_lowercase();
    ["nvidia", "geforce", "rtx", "gtx", "radeon", "rx ", "arc a", "arc b"]
        .iter()
        .any(|part| name.contains(part))
}

/// The card to configure: the discrete one when there is a choice, otherwise the first named.
pub fn pick(names: &[String]) -> Option<String> {
    names
        .iter()
        .find(|name| is_discrete(name))
        .or_else(|| names.first())
        .cloned()
}

/// The adapter Windows reports, or nothing when the machine will not say.
#[cfg(windows)]
pub fn detected() -> Vec<String> {
    // PowerShell first: `wmic` is missing from newer Windows images and is deprecated where it is
    // not. Both print one name a line.
    const ASKED: [(&str, &[&str]); 2] = [
        (
            "powershell",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-CimInstance Win32_VideoController | Select-Object -ExpandProperty Name",
            ],
        ),
        ("wmic", &["path", "Win32_VideoController", "get", "name"]),
    ];
    for (program, args) in ASKED {
        let asked = std::process::Command::new(program)
            .args(args)
            .creation_flags(0x0800_0000)
            .output();
        let Ok(output) = asked else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let names = cards_in(&text);
        if !names.is_empty() {
            return names;
        }
    }
    Vec::new()
}

/// Nowhere else: the runtime is a Windows program, and so is the question.
#[cfg(not(windows))]
pub fn detected() -> Vec<String> {
    Vec::new()
}

/// The card the window configures, asked for once.
pub fn card() -> Option<String> {
    pick(&detected())
}

/// Asks for [`card`] on a thread of its own: the window opens whether or not Windows answers.
#[cfg(windows)]
pub fn ask() -> Task<Option<String>> {
    let (sender, receiver) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = sender.send(card());
    });
    Task::perform(receiver, |answer| answer.ok().flatten())
}

/// Nothing to ask.
#[cfg(not(windows))]
pub fn ask() -> Task<Option<String>> {
    Task::none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_known_card_gets_the_row_for_its_family() {
        let (profile, at, matched) = suggestion("NVIDIA GeForce RTX 4070");
        assert!(matched);
        assert_eq!(at, 1);
        assert_eq!(profile.dlss, Dlss::Balanced);
        assert_eq!(profile.console, Console::SeriesX);

        let (top, at, matched) = suggestion("NVIDIA GeForce RTX 4090");
        assert!(matched);
        assert_eq!(at, 0);
        assert_eq!(top.res, Res::R4k);
    }

    #[test]
    fn the_name_is_read_whatever_its_case() {
        let (profile, _, matched) = suggestion("amd radeon rx 7800 xt");
        assert!(matched);
        assert_eq!(profile.dlss, Dlss::Quality);
    }

    #[test]
    fn a_card_nobody_listed_still_gets_a_start() {
        let (profile, at, matched) = suggestion("Intel(R) UHD Graphics 770");
        assert!(!matched);
        assert_eq!(at, PROFILES.len() - 1);
        assert_eq!(profile.console, Console::SeriesS);
        assert!(profile.matches.is_empty());
    }

    #[test]
    fn a_laptop_fifty_series_is_not_the_safe_start() {
        // The names this was measured against: a machine whose other adapters are remote-desktop
        // drivers and an integrated chip.
        let names = cards_in(
            "OrayIddDriver Device\nGameViewer Virtual Display Adapter\n\
             Intel(R) Graphics\nNVIDIA GeForce RTX 5070 Laptop GPU\n",
        );
        assert_eq!(
            names,
            vec![
                "Intel(R) Graphics".to_owned(),
                "NVIDIA GeForce RTX 5070 Laptop GPU".to_owned()
            ]
        );
        let card = pick(&names).expect("a discrete card is there");
        assert_eq!(card, "NVIDIA GeForce RTX 5070 Laptop GPU");
        let (profile, _, matched) = suggestion(&card);
        assert!(matched, "the table knows this card: {}", card);
        assert_eq!(profile.res, Res::R1440);
    }

    #[test]
    fn only_the_last_row_catches_everything() {
        let catches: Vec<&str> = PROFILES
            .iter()
            .filter(|profile| profile.matches.is_empty())
            .map(|profile| profile.name)
            .collect();
        assert_eq!(catches.len(), 1, "one catch-all, and it is the last");
        assert!(PROFILES[PROFILES.len() - 1].matches.is_empty());
    }

    #[test]
    fn every_row_says_what_it_is_and_what_it_does() {
        for profile in PROFILES {
            assert!(!profile.name.is_empty());
            assert!(
                profile.note.contains("starting point") || profile.note.contains("safe start"),
                "{} claims more than it can: {}",
                profile.name,
                profile.note
            );
            // Every setting a row carries can be handed to the script as it stands.
            assert!(!profile.console.arg().is_empty());
            assert!(!profile.dlss.arg().is_empty());
            assert!(!profile.res.arg().is_empty());
            assert!(!profile.detail.arg().is_empty());
            assert!(!profile.sharpen.arg().is_empty());
        }
    }

    #[test]
    fn the_fragments_are_lower_case_and_unique() {
        let mut seen: Vec<&str> = Vec::new();
        for profile in PROFILES {
            for part in profile.matches {
                assert_eq!(*part, part.to_lowercase(), "{part} would never match");
                assert!(!seen.contains(part), "{part} is claimed twice");
                seen.push(part);
            }
        }
    }

    #[test]
    fn software_adapters_are_not_cards() {
        let output = "Name\nMicrosoft Basic Display Adapter\n\nParsec Virtual Display\n";
        assert!(cards_in(output).is_empty());
    }

    #[test]
    fn the_header_and_the_padding_wmic_prints_are_dropped() {
        let output = "Name\r\n\r\nNVIDIA GeForce GTX 1660   \r\n\r\n";
        assert_eq!(cards_in(output), vec!["NVIDIA GeForce GTX 1660".to_owned()]);
    }

    #[test]
    fn the_discrete_card_is_the_one_configured() {
        let names = cards_in("Intel(R) UHD Graphics 770\nAMD Radeon RX 7800 XT\n");
        assert_eq!(names.len(), 2);
        assert_eq!(pick(&names).as_deref(), Some("AMD Radeon RX 7800 XT"));
    }

    #[test]
    fn a_lone_integrated_card_is_still_configured() {
        let names = cards_in("Intel(R) Iris(R) Xe Graphics\n");
        assert_eq!(pick(&names).as_deref(), Some("Intel(R) Iris(R) Xe Graphics"));
        assert_eq!(pick(&[]), None);
    }
}
