// SPDX-License-Identifier: GPL-3.0-or-later

//! The `VICTORY_*` switches `tools\launch-all-inputs.ps1` passes, and the four presets that write
//! a whole set of them at once.
//!
//! The list lives in `switches.json` beside the crate rather than in this file: the switches are
//! the fork's configuration system, they change between releases, and a data file keeps a new one
//! from being a code change. `include_str!` bakes it into the binary, so there is no file to find
//! at run time.
//!
//! What each entry says is what the tree says: `read` is where the switch is read, and the two
//! groups `stale` holds names the script still passes that nothing reads any more. Nothing in
//! here is guessed — a switch whose meaning the tree doesn't record says so.
//!
//! Overrides sit on top of the script's own defaults: a switch the player changed is passed as
//! its own `--set NAME=VALUE` through the script's `-Set`, and everything they left alone keeps
//! following the script. That way a new script default is not silently pinned by an old setting.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

/// The switch list, as `switches.json` holds it.
#[derive(Debug, Deserialize)]
pub struct Catalog {
    pub groups: Vec<Group>,
    pub switches: Vec<Switch>,
}

/// A heading the Switches page sorts the list under.
#[derive(Debug, Deserialize)]
pub struct Group {
    pub id: String,
    /// The heading's short name, in Chinese.
    pub title: String,
    /// The same heading in English, which the window shows instead of [`Group::title`] when the
    /// language pill says EN.
    pub en: String,
    /// What the group as a whole does, in one sentence.
    pub zh: String,
}

/// What an entry's value looks like.
#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// `1` or `0`.
    Bool,
    /// A number the switch parses.
    Number,
    /// Free text (a path, a percentage, `copies`).
    Text,
}

/// One `VICTORY_*` switch.
#[derive(Debug, Deserialize)]
pub struct Switch {
    /// The variable's name, `VICTORY_` included.
    pub name: String,
    /// The [`Group::id`] it belongs under.
    pub group: String,
    pub kind: Kind,
    /// What `tools\launch-all-inputs.ps1` passes today.
    pub value: String,
    /// What it does, in Chinese, as far as the tree records it.
    pub zh: String,
    /// Where the tree reads it; empty when nothing does.
    #[serde(default)]
    pub read: String,
}

/// The list itself.
const CATALOG: &str = include_str!("../switches.json");

/// The switch list, parsed once.
pub fn catalog() -> &'static Catalog {
    static CATALOG_ONCE: OnceLock<Catalog> = OnceLock::new();
    CATALOG_ONCE.get_or_init(|| {
        // The file is compiled in: a parse failure is a build-time mistake, and a test below
        // parses it on every run, so failing loudly here is the right answer.
        serde_json::from_str(CATALOG).expect("switches.json is part of the binary and must parse")
    })
}

/// One switch by name.
pub fn switch(name: &str) -> Option<&'static Switch> {
    catalog().switches.iter().find(|switch| switch.name == name)
}

/// The switches under a group, in the file's order.
pub fn in_group(group: &str) -> impl Iterator<Item = &'static Switch> {
    catalog()
        .switches
        .iter()
        .filter(move |switch| switch.group == group)
}

/// The switches whose name or explanation contains `query`, case-insensitively; everything when
/// the query is empty.
pub fn matching(query: &str) -> Vec<&'static Switch> {
    let query = query.trim().to_lowercase();
    catalog()
        .switches
        .iter()
        .filter(|switch| {
            query.is_empty()
                || switch.name.to_lowercase().contains(&query)
                || switch.zh.contains(&query)
        })
        .collect()
}

/// A whole set of switches, written at once.
pub struct Preset {
    pub name: &'static str,
    /// What the set is for, in Chinese.
    pub zh: &'static str,
    /// The switches it turns, with their values.
    pub values: &'static [(&'static str, &'static str)],
}

/// The four sets the Performance page offers.
///
/// The first is the combination `tools\launch-all-inputs.ps1` and `docs\highfps-8gb-profile.md`
/// were measured with: the memory stack that keeps an 8 GB card from losing the device. The
/// others trade picture for frames in the two directions the tree's notes describe, and the last
/// turns off what the notes call flickering so a fault can be looked at on its own.
pub const PRESETS: [Preset; 4] = [
    Preset {
        name: "8 GB safe",
        zh: "8 GB 卡的实测组合：槽回收、预算打包、分配器归还都开着，纹理池不预生成。掉驱动最少的这一套。",
        values: &[
            ("VICTORY_SLOT_EVICT", "1"),
            ("VICTORY_BUDGET_PACK", "1"),
            ("VICTORY_ALLOCATOR_TRIM", "1"),
            ("VICTORY_TEXTURE_POOL", "1"),
            ("VICTORY_POOL_SMALL", "0"),
            ("VICTORY_LEVELS_ON_DEMAND", "0"),
            ("VICTORY_RIPE_BLOCKS", "0"),
            ("VICTORY_KEEP_FREED", "1"),
        ],
    },
    Preset {
        name: "Picture first",
        zh: "画质优先：关掉会闪或走色的替代项（小纹理池、按需 mip、反射估计），纹理多给一点时间。",
        values: &[
            ("VICTORY_POOL_SMALL", "0"),
            ("VICTORY_LEVELS_ON_DEMAND", "0"),
            ("VICTORY_AMBIENT_SPECULAR", "0"),
            ("VICTORY_TEXTURE_STAGE_MS", "24"),
            ("VICTORY_TEARING", "0"),
        ],
    },
    Preset {
        name: "Frames first",
        zh: "帧数优先：提交走薄路径、异步提交、小纹理池和按需 mip 全开，允许撕裂。画面会有闪烁可能。",
        values: &[
            ("VICTORY_THIN", "1"),
            ("VICTORY_ASYNC_SUBMIT", "1"),
            ("VICTORY_POOL_SMALL", "1"),
            ("VICTORY_LEVELS_ON_DEMAND", "1"),
            ("VICTORY_TEXSPK_PASS_MS", "8"),
            ("VICTORY_TEXTURE_STAGE_MS", "32"),
            ("VICTORY_TEARING", "1"),
            ("VICTORY_SLOT_EVICT", "1"),
        ],
    },
    Preset {
        name: "Look at a fault",
        zh: "排障：把已知会闪或走色的项都关掉，线程优先级和异步提交也收回，只留下能让游戏跑起来的部分。",
        values: &[
            ("VICTORY_POOL_SMALL", "0"),
            ("VICTORY_LEVELS_ON_DEMAND", "0"),
            ("VICTORY_AMBIENT_SPECULAR", "0"),
            ("VICTORY_HELPER_PRIORITY", "0"),
            ("VICTORY_ASYNC_SUBMIT", "0"),
            ("VICTORY_TEARING", "0"),
            ("VICTORY_PIPELINE_BOOK", "1"),
        ],
    },
];

/// Writes a preset's switches into `overrides`.
pub fn apply(preset: &Preset, overrides: &mut BTreeMap<String, String>) {
    for (name, value) in preset.values {
        overrides.insert((*name).to_owned(), (*value).to_owned());
    }
}

/// The overrides as the script's `-Set` takes them: `NAME=VALUE` joined by `;`.
pub fn set_text(overrides: &BTreeMap<String, String>) -> String {
    overrides
        .iter()
        .filter(|(_, value)| !value.trim().is_empty())
        .map(|(name, value)| format!("{name}={}", value.trim()))
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_parses_and_names_every_group() {
        let catalog = catalog();
        assert!(catalog.switches.len() > 40, "{}", catalog.switches.len());
        for switch in &catalog.switches {
            assert!(
                catalog.groups.iter().any(|group| group.id == switch.group),
                "{} names group {} that isn't there",
                switch.name,
                switch.group
            );
            assert!(switch.name.starts_with("VICTORY_"), "{}", switch.name);
            assert!(!switch.zh.is_empty(), "{} has no explanation", switch.name);
        }
        let mut names: Vec<&str> = catalog.switches.iter().map(|s| s.name.as_str()).collect();
        names.sort_unstable();
        let before = names.len();
        names.dedup();
        assert_eq!(before, names.len(), "a switch is listed twice");
    }

    #[test]
    fn every_preset_only_names_switches_the_list_has() {
        for preset in &PRESETS {
            for (name, value) in preset.values {
                let switch = switch(name).unwrap_or_else(|| panic!("{} names {name}", preset.name));
                if switch.kind == Kind::Bool {
                    assert!(
                        *value == "0" || *value == "1",
                        "{} gives {name} the value {value}",
                        preset.name
                    );
                }
            }
        }
    }

    #[test]
    fn a_stale_entry_says_nothing_reads_it() {
        for switch in in_group("stale") {
            assert!(
                switch.read.is_empty(),
                "{} is in stale but names {}",
                switch.name,
                switch.read
            );
        }
        for switch in catalog().switches.iter().filter(|s| s.group != "stale") {
            assert!(!switch.read.is_empty(), "{} has no read site", switch.name);
        }
    }

    #[test]
    fn applying_a_preset_writes_its_switches() {
        let mut overrides = BTreeMap::new();
        apply(&PRESETS[0], &mut overrides);
        assert_eq!(overrides.get("VICTORY_SLOT_EVICT").map(String::as_str), Some("1"));
        assert_eq!(overrides.len(), PRESETS[0].values.len());
    }

    #[test]
    fn the_set_text_is_what_the_script_takes() {
        let mut overrides = BTreeMap::new();
        overrides.insert("VICTORY_A".to_owned(), "1".to_owned());
        overrides.insert("VICTORY_B".to_owned(), " 0.5 ".to_owned());
        overrides.insert("VICTORY_C".to_owned(), "  ".to_owned());
        assert_eq!(set_text(&overrides), "VICTORY_A=1;VICTORY_B=0.5");
    }

    #[test]
    fn searching_finds_by_name_and_by_explanation() {
        let by_name = matching("slot_evict");
        assert!(by_name.iter().any(|switch| switch.name == "VICTORY_SLOT_EVICT"), "{by_name:?}");
        let by_words = matching("还给系统");
        assert!(
            by_words.iter().any(|switch| switch.name == "VICTORY_SLOT_EVICT"),
            "{by_words:?}"
        );
        assert_eq!(matching("  ").len(), catalog().switches.len());
        assert!(matching("no such switch at all").is_empty());
    }
}
