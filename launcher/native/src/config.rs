// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's settings: one small JSON file in the platform's per-user configuration folder
//! (`%APPDATA%\Leonwenya\leonwenya.json` on Windows), never in the repository. These are the
//! knobs `tools\launch-all-inputs.ps1` takes: console, DLSS mode, resolution, level of detail,
//! NIS sharpening and the input/driver switches.
//!
//! The file carries a `version`. A missing, unreadable or broken file gives the defaults; so does
//! one from a newer launcher, which is then left alone until something is changed and saved.
//! Fields the file lacks take their defaults, and fields it has that this version doesn't know are
//! dropped on the next save.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The settings file's version this launcher writes. Version 3 added [`Settings::overrides`], the
/// switches changed on the Switches page; a version 2 file loads with none of them. Version 4
/// added [`Settings::language`]; an older file loads in English, which is what it was written in.
/// Version 5 added [`Settings::unimplemented`], [`Settings::validate_shaders`] and
/// [`Settings::translate_jobs`]; an older file loads with the script's own import policy, no
/// validation and every core.
pub const VERSION: u32 = 5;

/// Where the settings live, under the platform's per-user configuration folder.
///
/// Version 2 renamed the folder and the file (`Victory/native-launcher.json` became
/// `Leonwenya/leonwenya.json`); [`migrate`] copies the old file once, so nobody's game path is
/// lost to the rename.
///
/// The old settings file, before the Leonwenya rename.
pub fn old_path() -> Option<PathBuf> {
    let folder = if cfg!(windows) { "Victory" } else { "victory" };
    dirs::config_dir().map(|config| config.join(folder).join("native-launcher.json"))
}

/// Copies the old settings file to the new place once, when the new file doesn't exist yet.
/// Returns what happened for the log, if anything: `Some(...)` on a copy or a keep, `None`
/// when there was nothing to do.
pub fn migrate() -> Option<String> {
    let new = path()?;
    if new.is_file() {
        return None;
    }
    let old = old_path()?;
    if !old.is_file() {
        return None;
    }
    let text = fs::read_to_string(&old).ok()?;
    // Only version 1 is migrated; anything else is left for `parse` to judge on its own merit.
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    if value.get("version").and_then(serde_json::Value::as_u64) != Some(1) {
        return Some(format!("kept the old settings at {} (not version 1); starting fresh", old.display()));
    }
    if let Some(folder) = new.parent()
        && fs::create_dir_all(folder).is_err()
    {
        return Some(format!(
            "kept the old settings at {} (cannot create {})",
            old.display(),
            folder.display()
        ));
    }
    match fs::write(&new, text) {
        Ok(()) => Some(format!("brought the old settings over from {}", old.display())),
        Err(_) => Some(format!("kept the old settings at {} (cannot write {})", old.display(), new.display())),
    }
}

/// Where the new settings file lives.
pub fn path() -> Option<PathBuf> {
    let folder = if cfg!(windows) { "Leonwenya" } else { "leonwenya" };
    dirs::config_dir().map(|config| config.join(folder).join("leonwenya.json"))
}

/// Which console profile the title runs as. Series S is 720p internally; Series X renders at the
/// chosen resolution and upscales with DLSS.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Console {
    #[default]
    SeriesS,
    SeriesX,
}

impl Console {
    /// The value `launch-all-inputs.ps1 -Console` takes.
    pub const fn arg(self) -> &'static str {
        match self {
            Self::SeriesS => "series-s",
            Self::SeriesX => "series-x",
        }
    }
}

/// The DLSS quality mode, passed to `--dlss` and `VICTORY_DLSS_MODE`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Dlss {
    Off,
    Dlaa,
    Quality,
    Balanced,
    Performance,
    #[default]
    UltraPerformance,
}

impl Dlss {
    pub const fn arg(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Dlaa => "dlaa",
            Self::Quality => "quality",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
            Self::UltraPerformance => "ultraperformance",
        }
    }
}

/// The Series X render resolution.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Res {
    #[default]
    R1440,
    R1080to1440,
    R4k,
}

impl Res {
    pub const fn arg(self) -> &'static str {
        match self {
            Self::R1440 => "1440",
            Self::R1080to1440 => "1080to1440",
            Self::R4k => "4k",
        }
    }
}

/// The level-of-detail preset. Hydra and Low are measured presets; Custom uses the three numbers
/// below. Off leaves the title's own settings alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Detail {
    #[default]
    Off,
    Hydra,
    Low,
    Custom,
}

impl Detail {
    pub const fn arg(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Hydra => "hydra",
            Self::Low => "low",
            Self::Custom => "custom",
        }
    }
}

/// NIS sharpening strength, after DLSS.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sharpen {
    #[default]
    Off,
    Q025,
    Q050,
    Q075,
    Q100,
}

impl Sharpen {
    pub const fn arg(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Q025 => "0.25",
            Self::Q050 => "0.5",
            Self::Q075 => "0.75",
            Self::Q100 => "1",
        }
    }
}

/// Keyboard/mouse and gamepad at once, or the title's native input.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InputMode {
    #[default]
    Coexist,
    Native,
}

impl InputMode {
    pub const fn arg(self) -> &'static str {
        match self {
            Self::Coexist => "coexist",
            Self::Native => "native",
        }
    }
}

/// The light or dark palette.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shade {
    #[default]
    Dark,
    Light,
}

/// What a call to a console function we haven't written does (`--unimplemented`). `Script` passes
/// no argument at all, leaving the launcher script's own choice in place; the other two name the
/// runtime's two policies: stop at the call, or log once and hand back zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unimplemented {
    #[default]
    Script,
    Trap,
    Zero,
}

impl Unimplemented {
    /// The value `launch-all-inputs.ps1 -Unimplemented` takes, or none to leave it alone.
    pub const fn arg(self) -> Option<&'static str> {
        match self {
            Self::Script => None,
            Self::Trap => Some("trap"),
            Self::Zero => Some("zero"),
        }
    }
}

/// The window's language. English is what the code is written in, so it is the default and the
/// fallback; Chinese is the table in [`crate::lang`], keyed by that English.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Zh,
}

impl Language {
    /// The word on the header's pill.
    pub const fn name(self) -> &'static str {
        match self {
            Self::En => "EN",
            Self::Zh => "中文",
        }
    }

    /// The other one, for the pill's arrows and for anything that flips it.
    pub const fn other(self) -> Self {
        match self {
            Self::En => Self::Zh,
            Self::Zh => Self::En,
        }
    }

    /// Where it sits in the pill's two slots.
    pub const fn index(self) -> usize {
        match self {
            Self::En => 0,
            Self::Zh => 1,
        }
    }

    pub const fn from_index(at: usize) -> Self {
        if at == 1 { Self::Zh } else { Self::En }
    }
}

/// Every setting, as the file holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    /// The title's own executable, a file the player supplies outside the repository.
    pub game_exe: String,
    /// Where the game writes its data; empty uses the launcher script's own folder.
    pub data_dir: String,
    /// The content-addressed shader cache; empty uses the launcher script's own folder.
    pub cache_dir: String,
    pub console: Console,
    pub dlss: Dlss,
    pub res: Res,
    pub detail: Detail,
    /// Custom level of detail: `VICTORY_LOD_SCALE` 0.05..1.0.
    pub lod_scale: String,
    /// Custom level of detail: `VICTORY_SMALL_CULL` 0.25..16.
    pub small_cull: String,
    /// Custom level of detail: `VICTORY_VEHICLE_LOD_BIAS` -2..4.
    pub vehicle_lod: String,
    pub sharpen: Sharpen,
    pub input: InputMode,
    /// Turn on the measured low-level switches (`-Every`), for experiments.
    pub every: bool,
    /// Log gamepad input (`-GamepadLog`).
    pub gamepad_log: bool,
    /// What a call to a console function we haven't written does.
    pub unimplemented: Unimplemented,
    /// Check every shader the precompile emits with `dxil.dll`'s validator (`translate --validate`).
    pub validate_shaders: bool,
    /// Worker threads for the precompile (`translate --jobs`); empty is every logical core.
    pub translate_jobs: String,
    /// The switches changed on the Switches page, by name: everything here is passed as the
    /// script's `-Set`, and every switch that isn't here keeps following the script's default.
    pub overrides: BTreeMap<String, String>,
    /// Light or dark.
    pub shade: Shade,
    /// English or Chinese.
    pub language: Language,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            game_exe: String::new(),
            data_dir: String::new(),
            cache_dir: String::new(),
            console: Console::SeriesS,
            dlss: Dlss::Performance,
            res: Res::R1440,
            detail: Detail::Hydra,
            lod_scale: "0.35".to_owned(),
            small_cull: "2.5".to_owned(),
            vehicle_lod: "0.5".to_owned(),
            sharpen: Sharpen::Off,
            input: InputMode::Coexist,
            every: false,
            gamepad_log: false,
            unimplemented: Unimplemented::Script,
            validate_shaders: false,
            translate_jobs: String::new(),
            overrides: BTreeMap::new(),
            shade: Shade::Dark,
            language: Language::En,
        }
    }
}

/// What reading the settings found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded {
    /// The file, read.
    Read(Box<Settings>),
    /// No file yet: the defaults.
    Missing,
    /// A file that couldn't be read or parsed, or isn't the settings: the defaults, and why.
    Unreadable(String),
    /// A newer launcher's file: the defaults, and the file is kept as it is until a save.
    Newer(u32),
}

impl Loaded {
    /// The settings to use.
    pub fn settings(&self) -> Settings {
        match self {
            Self::Read(settings) => (**settings).clone(),
            _ => Settings::default(),
        }
    }

    /// What to say of it, if anything.
    pub fn note(&self) -> Option<String> {
        match self {
            Self::Read(_) | Self::Missing => None,
            Self::Unreadable(why) => Some(format!(
                "Settings couldn't be read ({why}); using defaults."
            )),
            Self::Newer(version) => Some(format!(
                "Settings are from a newer launcher (version {version}); using defaults."
            )),
        }
    }
}

/// Reads settings from text.
pub fn parse(text: &str) -> Loaded {
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => return Loaded::Unreadable(error.to_string()),
    };
    let Some(version) = value.get("version").and_then(serde_json::Value::as_u64) else {
        return Loaded::Unreadable("no version".to_owned());
    };
    let version = u32::try_from(version).unwrap_or(u32::MAX);
    if version > VERSION {
        return Loaded::Newer(version);
    }
    if version == 0 {
        return Loaded::Unreadable("version 0".to_owned());
    }
    // A field the file omits takes the launcher's default (Hydra detail, Performance DLSS,
    // the measured LOD numbers) — not each enum's technical `#[default]`, which exists only
    // to satisfy `derive(Default)`. Start from the defaults and let the file override them.
    let defaults = serde_json::to_value(Settings::default()).unwrap_or_default();
    let mut fields = defaults.as_object().cloned().unwrap_or_default();
    if let Some(input) = value.as_object() {
        for (key, field) in input {
            if key != "version" {
                fields.insert(key.clone(), field.clone());
            }
        }
    }
    match serde_json::from_value::<Settings>(serde_json::Value::Object(fields)) {
        Ok(settings) => Loaded::Read(Box::new(Settings {
            version: VERSION,
            ..settings
        })),
        Err(error) => Loaded::Unreadable(error.to_string()),
    }
}

/// Reads the settings file at `path`.
pub fn load(path: &Path) -> Loaded {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Loaded::Missing,
        Err(error) => Loaded::Unreadable(error.to_string()),
    }
}

/// The settings as the file holds them.
pub fn to_text(settings: &Settings) -> String {
    let settings = Settings {
        version: VERSION,
        ..settings.clone()
    };
    let mut text = serde_json::to_string_pretty(&settings).unwrap_or_default();
    text.push('\n');
    text
}

/// Writes the settings to `path`, through a file beside it, so a crash leaves the old one.
pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("json.partial");
    fs::write(&partial, to_text(settings))?;
    fs::rename(&partial, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "leonwenya-test-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn settings_go_round_the_file() {
        let folder = scratch("round");
        let path = folder.join("leonwenya").join("leonwenya.json");
        let settings = Settings {
            game_exe: "G:\\Games\\game_scarlett_master.exe".to_owned(),
            data_dir: "G:\\Games\\data".to_owned(),
            console: Console::SeriesX,
            dlss: Dlss::Balanced,
            res: Res::R1080to1440,
            detail: Detail::Custom,
            lod_scale: "0.4".to_owned(),
            sharpen: Sharpen::Q050,
            input: InputMode::Native,
            every: true,
            gamepad_log: true,
            shade: Shade::Light,
            ..Settings::default()
        };
        assert_eq!(load(&path), Loaded::Missing);
        save(&path, &settings).unwrap();
        assert_eq!(load(&path), Loaded::Read(Box::new(settings)));
        assert!(!path.with_extension("json.partial").exists());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_missing_or_broken_file_gives_the_defaults() {
        assert_eq!(Loaded::Missing.settings(), Settings::default());
        for text in [
            "",
            "{",
            "[]",
            "{\"game_exe\": \"x\"}",
            "{\"version\": \"one\"}",
        ] {
            let loaded = parse(text);
            assert!(
                matches!(loaded, Loaded::Unreadable(_)),
                "{text}: {loaded:?}"
            );
            assert_eq!(loaded.settings(), Settings::default());
            assert!(loaded.note().is_some());
        }
        let loaded = parse("{\"version\": 1, \"every\": \"yes\"}");
        assert!(matches!(loaded, Loaded::Unreadable(_)));
    }

    #[test]
    fn a_newer_file_gives_the_defaults_and_says_so() {
        let loaded = parse("{\"version\": 7, \"game_exe\": \"x\"}");
        assert_eq!(loaded, Loaded::Newer(7));
        assert_eq!(loaded.settings(), Settings::default());
        assert!(loaded.note().unwrap().contains("version 7"));
        assert!(matches!(parse("{\"version\": 0}"), Loaded::Unreadable(_)));
    }

    #[test]
    fn missing_fields_take_defaults_and_unknown_ones_are_dropped() {
        let loaded = parse(r#"{"version": 1, "game_exe": "G:\\g.exe", "later": 3}"#);
        let Loaded::Read(settings) = loaded else {
            panic!("{loaded:?}")
        };
        assert_eq!(settings.game_exe, "G:\\g.exe");
        assert_eq!(settings.detail, Detail::Hydra);
        assert!(!to_text(&settings).contains("later"));
        assert!(to_text(&settings).contains("\"version\": 5"));
    }

    #[test]
    fn a_version_four_file_loads_with_no_precompile_options() {
        let loaded = parse(r#"{"version": 4, "game_exe": "G:\\g.exe", "language": "zh"}"#);
        let Loaded::Read(settings) = loaded else {
            panic!("{loaded:?}")
        };
        assert_eq!(settings.language, Language::Zh);
        assert_eq!(settings.unimplemented, Unimplemented::Script);
        assert!(!settings.validate_shaders);
        assert!(settings.translate_jobs.is_empty());
    }

    #[test]
    fn a_version_two_file_loads_with_no_switch_overrides() {
        let loaded = parse(r#"{"version": 2, "game_exe": "G:\\g.exe", "every": true}"#);
        let Loaded::Read(settings) = loaded else {
            panic!("{loaded:?}")
        };
        assert_eq!(settings.game_exe, "G:\\g.exe");
        assert!(settings.every);
        assert!(settings.overrides.is_empty());
    }

    #[test]
    fn switch_overrides_survive_a_round_trip() {
        let mut settings = Settings::default();
        settings
            .overrides
            .insert("VICTORY_TEARING".to_owned(), "0".to_owned());
        let Loaded::Read(read) = parse(&to_text(&settings)) else {
            panic!("the text the launcher writes must read back")
        };
        assert_eq!(read.overrides, settings.overrides);
    }

    #[test]
    fn the_file_is_in_the_users_configuration_folder() {
        if let Some(path) = path() {
            assert!(path.ends_with("leonwenya.json"));
            assert!(path.parent().unwrap().ends_with(if cfg!(windows) {
                "Leonwenya"
            } else {
                "leonwenya"
            }));
        }
        assert_eq!(Console::SeriesX.arg(), "series-x");
        assert_eq!(Detail::Hydra.arg(), "hydra");
        assert_eq!(Sharpen::Q050.arg(), "0.5");
    }
}
