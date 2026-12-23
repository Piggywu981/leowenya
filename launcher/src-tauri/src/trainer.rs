//! Kerosene trainer management for the launcher's Trainer page.
//!
//! This is the in-launcher counterpart of `scripts/get-kerosene.ps1`: the
//! same pinned archive (SHA-256 verified against the whole archive and
//! against the loader, ViceHook and ASI members), the same install layout
//! (loader beside `leowenya.exe`, plugins under `mods\`), the same hotkey
//! preset for a fresh `mods\Kerosene\settings.ini`, and the same
//! `Kerosene-backup\<stamp>` preservation of overwritten files.
//!
//! On/off here never deletes trainer files. Disabling moves the loader and
//! the Kerosene/ViceHook `mods` entries into `.leowenya-trainer-disabled\`
//! next to `leowenya.exe` (the "stash"); enabling moves them back. User
//! files inside `mods\Kerosene\` (settings, saved locations) travel with
//! the directory, and unrelated mods are never touched.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use zip::ZipArchive;

pub const VERSION: &str = "0.14.5-alpha";
const ARCHIVE_NAME: &str = "Kerosene-0.14.5-alpha-larp.zip";
const ARCHIVE_URL: &str =
    "https://github.com/ACDevkit/Kerosene/releases/download/v0.14.5-alpha/Kerosene-0.14.5-alpha-larp.zip";
const ARCHIVE_SHA256: &str = "499CDBD3E5A0D3D32EBA5689A3531C4BDC996DBF641D42320F0DE3C4D23463EA";
const LOADER_SHA256: &str = "118992078BB644060FD297623C893E78AB029435E34517CE58F728CAA1951933";
const VICEHOOK_SHA256: &str = "46392D8109BB86EBF2135725B2AD0A5AEFC13C855D362841B74A8F68CBEB6DB0";
const ASI_SHA256: &str = "B494E73BE65BECAD41958E3625811750ADDAA68816007E312DCA3C85BFA19B99";

pub const DISABLED_DIR: &str = ".leowenya-trainer-disabled";
const BACKUP_DIR: &str = "Kerosene-backup";
const PROGRESS_ID: &str = "kerosene";

// Identical to the preset written by scripts/get-kerosene.ps1.
const HOTKEY_PRESET: &str = "\
# Kerosene settings (preset by the leowenya installer; safe to edit while the game is closed)
# Hotkeys remapped off the layer's own keys (F5 on-foot, F6 cursor lock, F7 first person,
# F8 camera auto-center, F9 perf panel, F10 settings menu). Kerosene auto-detects the host
# by exe name and falls back to the VIctory map against leowenya.exe (menu F7, clean F8,
# ghost F9, first person F5) — every one of those collides here, hence this preset.
menu_key=F4
clean_key=F3
ghost_key=F2
noclip_key=F11
first_person_key=F12
";

#[derive(Clone)]
struct Pins {
    loader: String,
    vicehook: String,
    asi: String,
    archive: String,
}

impl Pins {
    fn pinned() -> Self {
        Self {
            loader: LOADER_SHA256.to_owned(),
            vicehook: VICEHOOK_SHA256.to_owned(),
            asi: ASI_SHA256.to_owned(),
            archive: ARCHIVE_SHA256.to_owned(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// `on`, `off`, `partial`, `missing`, or `unconfigured`.
    pub state: &'static str,
    /// The pinned Kerosene version an install/update produces.
    pub version: &'static str,
    /// Runtime directory (beside `leowenya.exe`) when one is configured.
    pub root: Option<String>,
    // Presence is reported whether the files sit in the active location or
    // in the disabled stash; `state` says which one holds them.
    pub loader_present: bool,
    pub loader_verified: bool,
    pub vicehook_present: bool,
    pub vicehook_verified: bool,
    pub asi_present: bool,
    pub asi_verified: bool,
    pub mods_present: bool,
    /// Trainer files exist somewhere but do not match the pinned hashes,
    /// so an update (pinned reinstall) would change them.
    pub update_available: bool,
}

#[derive(Clone, Copy, Default)]
struct Assess {
    place_verified: bool,
    stash_verified: bool,
    place_any: bool,
    stash_any: bool,
}

fn hash_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("Opening {}", path.display()))?;
    crate::runtimes::hash(&mut file, crate::runtimes::MAX_DOWNLOAD)
}

fn file_verified(path: &Path, pin: &str) -> bool {
    path.is_file()
        && hash_file(path)
            .is_ok_and(|actual| actual.eq_ignore_ascii_case(pin))
}

fn dir_verified(base: &Path, pins: &Pins) -> bool {
    file_verified(&base.join("xinput1_4.dll"), &pins.loader)
        && file_verified(&base.join("mods/ViceHook.dll"), &pins.vicehook)
        && file_verified(&base.join("mods/Kerosene.asi"), &pins.asi)
        && base.join("mods/Kerosene").is_dir()
}

fn place_paths() -> [&'static str; 4] {
    ["xinput1_4.dll", "mods/ViceHook.dll", "mods/Kerosene.asi", "mods/Kerosene"]
}

fn assess(root: &Path, pins: &Pins) -> Assess {
    let stash = root.join(DISABLED_DIR);
    let any = |base: &Path| {
        place_paths()
            .iter()
            .any(|relative| base.join(relative).exists())
    };
    Assess {
        place_verified: dir_verified(root, pins),
        stash_verified: dir_verified(&stash, pins),
        place_any: any(root),
        stash_any: any(&stash),
    }
}

fn detect(root: &Path, pins: &Pins) -> Status {
    let stash = root.join(DISABLED_DIR);
    let assessed = assess(root, pins);
    let present = |relative: &str| root.join(relative).exists() || stash.join(relative).exists();
    let verified = |relative: &str, pin: &str| {
        file_verified(&root.join(relative), pin) || file_verified(&stash.join(relative), pin)
    };
    let state = if assessed.place_verified {
        "on"
    } else if assessed.stash_verified && !assessed.place_any {
        "off"
    } else if assessed.place_any || assessed.stash_any {
        "partial"
    } else {
        "missing"
    };
    Status {
        state,
        version: VERSION,
        root: Some(root.display().to_string()),
        loader_present: present("xinput1_4.dll"),
        loader_verified: verified("xinput1_4.dll", &pins.loader),
        vicehook_present: present("mods/ViceHook.dll"),
        vicehook_verified: verified("mods/ViceHook.dll", &pins.vicehook),
        asi_present: present("mods/Kerosene.asi"),
        asi_verified: verified("mods/Kerosene.asi", &pins.asi),
        mods_present: present("mods/Kerosene"),
        update_available: (assessed.place_any || assessed.stash_any)
            && !assessed.place_verified
            && !assessed.stash_verified,
    }
}

pub fn status(root: Option<&Path>) -> Status {
    match root {
        Some(root) => detect(root, &Pins::pinned()),
        None => Status {
            state: "unconfigured",
            version: VERSION,
            root: None,
            loader_present: false,
            loader_verified: false,
            vicehook_present: false,
            vicehook_verified: false,
            asi_present: false,
            asi_verified: false,
            mods_present: false,
            update_available: false,
        },
    }
}

fn stamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().to_string())
        .unwrap_or_else(|_| "0".to_owned())
}

fn backup_dir(root: &Path) -> Result<PathBuf> {
    let dir = root.join(BACKUP_DIR).join(stamp());
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

fn backup_file(root: &Path, path: &Path) -> Result<()> {
    if !path.is_file() {
        return Ok(());
    }
    let name = path
        .file_name()
        .context("Missing file name while backing up trainer files")?;
    fs::copy(path, backup_dir(root)?.join(name))
        .with_context(|| format!("Backing up {}", path.display()))?;
    Ok(())
}

fn remove_path(path: &Path) -> Result<()> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
    .with_context(|| format!("Removing {}", path.display()))
}

/// Moves one trainer item, preserving any conflicting destination item in
/// `Kerosene-backup\<stamp>` first (mirrors get-kerosene.ps1 Backups).
fn move_item(root: &Path, from: &Path, to: &Path) -> Result<()> {
    if !from.exists() {
        return Ok(());
    }
    if to.exists() {
        if to.is_dir() {
            let name = to
                .file_name()
                .context("Missing directory name while backing up trainer files")?;
            fs::rename(to, backup_dir(root)?.join(name))
                .with_context(|| format!("Backing up {}", to.display()))?;
        } else {
            backup_file(root, to)?;
            remove_path(to)?;
        }
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(from, to)
        .with_context(|| format!("Moving {} to {}", from.display(), to.display()))?;
    Ok(())
}

fn prune_empty_dirs(root: &Path) {
    let stash = root.join(DISABLED_DIR);
    let _ = fs::remove_dir(stash.join("mods"));
    let _ = fs::remove_dir(&stash);
}

fn ensure_runtime_root(root: &Path) -> Result<()> {
    ensure!(
        root.join("leowenya.exe").is_file() || root.join("Leowenya.exe").is_file(),
        "leowenya.exe not found in {}; configure the Leowenya executable first",
        root.display()
    );
    Ok(())
}

/// Offline on/off toggle: moves trainer files between the active location
/// and the disabled stash. Enabling requires a verified stash.
fn move_enabled(root: &Path, enabled: bool, pins: &Pins) -> Result<Status> {
    ensure_runtime_root(root)?;
    let (from_base, to_base) = if enabled {
        (root.join(DISABLED_DIR), root.to_path_buf())
    } else {
        (root.to_path_buf(), root.join(DISABLED_DIR))
    };
    if enabled {
        ensure!(
            dir_verified(&from_base, pins),
            "Kerosene {VERSION} is not installed; use Update to download the pinned trainer"
        );
    }
    for relative in place_paths() {
        move_item(root, &from_base.join(relative), &to_base.join(relative))?;
    }
    prune_empty_dirs(root);
    Ok(detect(root, pins))
}

/// Where an update should land: a trainer that is currently off (verified
/// stash, nothing active) stays off; everything else installs enabled.
fn update_target_enabled(assessed: &Assess) -> bool {
    !(assessed.stash_verified && !assessed.place_any)
}

fn pin_for<'a>(relative: &str, pins: &'a Pins) -> Option<&'a str> {
    match relative {
        "xinput1_4.dll" => Some(&pins.loader),
        "mods/ViceHook.dll" => Some(&pins.vicehook),
        "mods/Kerosene.asi" => Some(&pins.asi),
        _ => None,
    }
}

/// Installs the pinned archive from `archive_path` into `dest_base`
/// (`<root>` when enabling, the stash directory when staying disabled).
/// The archive pin and the loader/ViceHook/ASI member pins are verified
/// against staged copies first, so a bad download changes nothing.
fn install_from_archive(archive_path: &Path, root: &Path, dest_base: &Path, pins: &Pins) -> Result<()> {
    ensure_runtime_root(root)?;
    crate::runtimes::verify(&hash_file(archive_path)?, &pins.archive, ARCHIVE_NAME)?;

    let staged = tempfile::tempdir().context("Creating a staging folder for the trainer download")?;
    let mut staged_files: Vec<(String, PathBuf)> = Vec::new();
    {
        let file = File::open(archive_path)
            .with_context(|| format!("Opening {}", archive_path.display()))?;
        let mut archive =
            ZipArchive::new(file).context("Opening the Kerosene trainer archive")?;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).context("Reading the Kerosene archive")?;
            let name = entry.name().replace('\\', "/");
            let relative = if name == "bin/xinput1_4.dll" {
                "xinput1_4.dll".to_owned()
            } else if let Some(rest) = name.strip_prefix("mods/") {
                if rest.is_empty() || entry.is_dir() {
                    continue;
                }
                format!("mods/{rest}")
            } else if let Some(rest) = name.strip_prefix("licenses/") {
                if rest.is_empty() || entry.is_dir() {
                    continue;
                }
                format!("mods/Kerosene/licenses/{rest}")
            } else {
                continue;
            };
            let target = staged.path().join(&relative);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut output = File::create(&target)
                .with_context(|| format!("Staging {}", target.display()))?;
            let bytes = std::io::copy(&mut entry, &mut output)?;
            ensure!(
                bytes <= crate::runtimes::MAX_MEMBER,
                "{relative} exceeds the trainer file size limit"
            );
            if let Some(pin) = pin_for(&relative, pins) {
                crate::runtimes::verify(&hash_file(&target)?, pin, &relative)?;
            }
            staged_files.push((relative, target));
        }
    }
    ensure!(
        staged_files
            .iter()
            .any(|(relative, _)| relative == "xinput1_4.dll"),
        "The trainer archive does not contain the xinput1_4.dll loader"
    );

    // Preserve overwritten pinned files before committing anything.
    for relative in ["xinput1_4.dll", "mods/ViceHook.dll", "mods/Kerosene.asi"] {
        backup_file(root, &dest_base.join(relative))?;
    }
    for (relative, source) in &staged_files {
        let destination = dest_base.join(relative);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, &destination)
            .with_context(|| format!("Installing {}", destination.display()))?;
    }

    let settings = dest_base.join("mods/Kerosene/settings.ini");
    if !settings.exists() {
        if let Some(parent) = settings.parent() {
            fs::create_dir_all(parent)?;
        }
        crate::settings::atomic_write(&settings, HOTKEY_PRESET.as_bytes())?;
    }
    Ok(())
}

fn progress(app: &AppHandle, message: &str) {
    let _ = app.emit(
        "runtime-progress",
        serde_json::json!({
            "id": PROGRESS_ID,
            "message": message,
            "bytes": 0,
            "total": null,
        }),
    );
}

fn download_install(app: &AppHandle, root: &Path, target_enabled: bool, pins: &Pins) -> Result<Status> {
    ensure_runtime_root(root)?;
    let client = crate::runtimes::http_client()?;
    fs::create_dir_all(root)?;
    let file = crate::runtimes::download_url(
        app,
        &client,
        PROGRESS_ID,
        "Kerosene trainer",
        crate::runtimes::MAX_DOWNLOAD,
        root,
        ARCHIVE_URL,
        ARCHIVE_NAME,
    )?;
    progress(app, "Verifying trainer files");
    let dest_base = if target_enabled {
        root.to_path_buf()
    } else {
        root.join(DISABLED_DIR)
    };
    let result = install_from_archive(file.path(), root, &dest_base, pins);
    let _ = fs::remove_file(file.path());
    result?;
    progress(app, "Trainer installed");
    Ok(detect(root, pins))
}

pub fn set_enabled(app: &AppHandle, root: &Path, enabled: bool) -> Result<Status> {
    let pins = Pins::pinned();
    if enabled {
        let assessed = assess(root, &pins);
        if assessed.place_verified {
            return Ok(detect(root, &pins));
        }
        if !assessed.stash_verified {
            return download_install(app, root, true, &pins);
        }
    }
    move_enabled(root, enabled, &pins)
}

pub fn update(app: &AppHandle, root: &Path) -> Result<Status> {
    let pins = Pins::pinned();
    let target_enabled = update_target_enabled(&assess(root, &pins));
    download_install(app, root, target_enabled, &pins)
}

/// Keys of `mods\Kerosene\settings.ini` that the launcher lets the user edit.
const HOTKEY_FIELDS: [(&str, &str); 5] = [
    ("menu_key", "Menu key"),
    ("clean_key", "Clean key"),
    ("ghost_key", "Ghost key"),
    ("noclip_key", "Noclip key"),
    ("first_person_key", "First-person key"),
];

const BOOL_FIELDS: [(&str, &str); 5] = [
    ("remember_options", "Remember options"),
    ("show_hints", "Show hints"),
    ("pricedown_headings", "Pricedown headings"),
    ("experimental", "Experimental features"),
    ("update_check", "Update check"),
];

const LANGUAGE_KEY: &str = "language";
const DEFAULT_LANGUAGE: &str = "en-US";
const FALLBACK_LANGUAGES: [&str; 9] = [
    "de-DE", "en-US", "es-MX", "fr-FR", "pl-PL", "pt-BR", "ru-RU", "tr-TR", "zh-CN",
];

/// Editable subset of Kerosene's `settings.ini`, mirroring the trainer menu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsValues {
    pub menu_key: String,
    pub clean_key: String,
    pub ghost_key: String,
    pub noclip_key: String,
    pub first_person_key: String,
    pub language: String,
    pub remember_options: bool,
    pub show_hints: bool,
    pub pricedown_headings: bool,
    pub experimental: bool,
    pub update_check: bool,
}

impl Default for SettingsValues {
    fn default() -> Self {
        Self {
            menu_key: "F4".into(),
            clean_key: "F3".into(),
            ghost_key: "F2".into(),
            noclip_key: "F11".into(),
            first_person_key: "F12".into(),
            language: DEFAULT_LANGUAGE.into(),
            remember_options: true,
            show_hints: true,
            pricedown_headings: true,
            experimental: true,
            update_check: true,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// Active `settings.ini` (beside the enabled trainer, else in the stash),
    /// or None when no trainer files are installed yet.
    pub path: Option<String>,
    pub exists: bool,
    /// Languages found under `locales\` plus the current value, sorted.
    pub languages: Vec<String>,
    pub values: SettingsValues,
}

/// The active `mods\Kerosene\settings.ini`: the enabled install wins, then the
/// parked copy inside the stash. Never creates a file.
fn settings_file(root: &Path) -> Option<PathBuf> {
    [
        root.join("mods").join("Kerosene").join("settings.ini"),
        root.join(DISABLED_DIR).join("mods").join("Kerosene").join("settings.ini"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

fn ini_lookup<'a>(text: &'a str, wanted: &str) -> Option<&'a str> {
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}').trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=')
            && key.trim().eq_ignore_ascii_case(wanted)
        {
            return Some(value.trim());
        }
    }
    None
}

fn ini_bool(text: &str, key: &str, fallback: bool) -> bool {
    match ini_lookup(text, key).map(str::to_ascii_lowercase).as_deref() {
        Some("1" | "true" | "yes" | "on") => true,
        Some("0" | "false" | "no" | "off") => false,
        _ => fallback,
    }
}

fn read_values(text: &str) -> SettingsValues {
    let mut values = SettingsValues::default();
    for ((key, _), slot) in HOTKEY_FIELDS.iter().zip([
        &mut values.menu_key,
        &mut values.clean_key,
        &mut values.ghost_key,
        &mut values.noclip_key,
        &mut values.first_person_key,
    ]) {
        if let Some(value) = ini_lookup(text, key)
            && !value.is_empty()
        {
            *slot = value.to_string();
        }
    }
    if let Some(value) = ini_lookup(text, LANGUAGE_KEY)
        && !value.is_empty()
    {
        values.language = value.to_string();
    }
    values.remember_options = ini_bool(text, "remember_options", values.remember_options);
    values.show_hints = ini_bool(text, "show_hints", values.show_hints);
    values.pricedown_headings = ini_bool(text, "pricedown_headings", values.pricedown_headings);
    values.experimental = ini_bool(text, "experimental", values.experimental);
    values.update_check = ini_bool(text, "update_check", values.update_check);
    values
}

/// Language names available in the trainer's `locales\*.ini` catalogs.
fn available_languages(root: &Path, current: &str) -> Vec<String> {
    let mut languages = BTreeSet::new();
    for base in [root.to_path_buf(), root.join(DISABLED_DIR)] {
        if let Ok(entries) = fs::read_dir(base.join("mods").join("Kerosene").join("locales")) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) == Some("ini")
                    && let Some(stem) = path.file_stem().and_then(|stem| stem.to_str())
                {
                    languages.insert(stem.to_string());
                }
            }
        }
    }
    if languages.is_empty() {
        languages.extend(FALLBACK_LANGUAGES.into_iter().map(str::to_string));
    }
    if !current.is_empty() {
        languages.insert(current.to_string());
    }
    languages.into_iter().collect()
}

fn languages_for(root: Option<&Path>, current: &str) -> Vec<String> {
    match root {
        Some(root) => available_languages(root, current),
        None => {
            let mut languages: BTreeSet<String> =
                FALLBACK_LANGUAGES.into_iter().map(str::to_string).collect();
            if !current.is_empty() {
                languages.insert(current.to_string());
            }
            languages.into_iter().collect()
        }
    }
}

fn with_path(root: Option<&Path>, path: Option<PathBuf>, values: SettingsValues) -> Settings {
    let languages = languages_for(root, &values.language);
    let exists = path.is_some();
    Settings {
        path: path.map(|path| path.display().to_string()),
        exists,
        languages,
        values,
    }
}

pub fn settings(root: Option<&Path>) -> Settings {
    match root.and_then(settings_file) {
        Some(path) => {
            let values = fs::read_to_string(&path)
                .map(|text| read_values(&text))
                .unwrap_or_default();
            with_path(root, Some(path), values)
        }
        None => with_path(root, None, SettingsValues::default()),
    }
}

fn normalize_hotkey(value: &str, name: &str) -> Result<String> {
    let key = value.trim().to_string();
    let printable = (1..=32).contains(&key.len())
        && key.chars().all(|c| matches!(c, ' '..='~'))
        && !key.contains('=')
        && !key.contains('|');
    ensure!(printable, "Enter a single key name such as F4 or J for {name}");
    Ok(key)
}

fn normalize(mut values: SettingsValues) -> Result<SettingsValues> {
    let hotkey = |value: String, name: &str| normalize_hotkey(&value, name);
    values.menu_key = hotkey(values.menu_key, "Menu key")?;
    values.clean_key = hotkey(values.clean_key, "Clean key")?;
    values.ghost_key = hotkey(values.ghost_key, "Ghost key")?;
    values.noclip_key = hotkey(values.noclip_key, "Noclip key")?;
    values.first_person_key = hotkey(values.first_person_key, "First-person key")?;
    values.language = values.language.trim().to_string();
    ensure!(
        !values.language.is_empty()
            && values.language.len() <= 24
            && values.language.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
        "Choose a valid trainer language code."
    );
    Ok(values)
}

fn rewrite_line(line: &str, key: &str, value: &str) -> String {
    let body = line.strip_suffix('\n').unwrap_or(line);
    let (body, ending) = match (body.strip_suffix('\r'), line.ends_with('\n')) {
        (Some(body), true) => (body, "\r\n"),
        (Some(body), false) => (body, "\r"),
        (None, true) => (body, "\n"),
        (None, false) => (body, ""),
    };
    let trimmed = body.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
        return line.to_string();
    }
    match trimmed.split_once('=') {
        Some((existing, _)) if existing.trim().eq_ignore_ascii_case(key) => {
            format!("{key}={value}{ending}")
        }
        _ => line.to_string(),
    }
}

/// Rewrite only the keys the launcher edits, keeping comments, blank lines,
/// unknown keys, line endings and any BOM of the existing file. Missing keys
/// are appended in Kerosene's `key=value` form.
pub fn apply_settings(text: &str, values: &SettingsValues) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut fields: Vec<(&str, String)> = HOTKEY_FIELDS
        .iter()
        .map(|(key, _)| *key)
        .zip([
            &values.menu_key,
            &values.clean_key,
            &values.ghost_key,
            &values.noclip_key,
            &values.first_person_key,
        ])
        .map(|(key, value)| (key, value.clone()))
        .collect();
    fields.push((LANGUAGE_KEY, values.language.clone()));
    fields.extend(
        BOOL_FIELDS
            .iter()
            .map(|(key, _)| *key)
            .zip([
                values.remember_options,
                values.show_hints,
                values.pricedown_headings,
                values.experimental,
                values.update_check,
            ])
            .map(|(key, value)| (key, if value { "1" } else { "0" }.to_string())),
    );
    let mut updated = text.to_string();
    for (key, value) in &fields {
        updated = updated
            .split_inclusive('\n')
            .map(|line| rewrite_line(line, key, value))
            .collect::<String>();
    }
    for (key, value) in fields {
        if ini_lookup(&updated, key).is_none() {
            if !updated.is_empty() && !updated.ends_with('\n') {
                updated.push_str(newline);
            }
            updated.push_str(&format!("{key}={value}{newline}"));
        }
    }
    updated
}

/// Save the editable settings through `mods\Kerosene\settings.ini`, refusing
/// values Kerosene itself would not accept and leaving the file untouched on
/// any validation failure.
pub fn save_settings(root: &Path, values: SettingsValues) -> Result<Settings> {
    let file = settings_file(root).context("Install the Kerosene trainer before editing its settings")?;
    let values = normalize(values)?;
    let original = fs::read_to_string(&file).with_context(|| format!("Could not read {}", file.display()))?;
    let updated = apply_settings(&original, &values);
    if updated != original {
        crate::settings::atomic_write(&file, updated.as_bytes())?;
    }
    Ok(settings(Some(root)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use sha2::{Digest, Sha256};

    fn hex(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn test_pins(loader: &[u8], vicehook: &[u8], asi: &[u8], archive: &str) -> Pins {
        Pins {
            loader: hex(loader),
            vicehook: hex(vicehook),
            asi: hex(asi),
            archive: archive.to_owned(),
        }
    }

    fn write_tree(base: &Path, loader: &[u8], vicehook: &[u8], asi: &[u8]) {
        fs::create_dir_all(base.join("mods/Kerosene")).unwrap();
        fs::write(base.join("xinput1_4.dll"), loader).unwrap();
        fs::write(base.join("mods/ViceHook.dll"), vicehook).unwrap();
        fs::write(base.join("mods/Kerosene.asi"), asi).unwrap();
        fs::write(base.join("mods/Kerosene/settings.ini"), "user-settings").unwrap();
    }

    fn make_archive(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options: zip::write::FileOptions<'_, ()> = zip::write::FileOptions::default();
        for (name, data) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn empty_root_is_missing_without_update() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("leowenya.exe"), "exe").unwrap();
        let pins = test_pins(b"loader", b"vice", b"asi", "deadbeef");
        let status = detect(temp.path(), &pins);
        assert_eq!(status.state, "missing");
        assert!(!status.update_available);
        assert!(!status.loader_present);
    }

    #[test]
    fn verified_place_is_on_and_mismatch_is_partial_with_update() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("leowenya.exe"), "exe").unwrap();
        let pins = test_pins(b"loader", b"vice", b"asi", "deadbeef");
        write_tree(temp.path(), b"loader", b"vice", b"asi");
        let status = detect(temp.path(), &pins);
        assert_eq!(status.state, "on");
        assert!(status.loader_verified && status.vicehook_present && status.mods_present);
        assert!(!status.update_available);

        fs::write(temp.path().join("xinput1_4.dll"), "other-loader").unwrap();
        let status = detect(temp.path(), &pins);
        assert_eq!(status.state, "partial");
        assert!(status.update_available);
        assert!(status.loader_present && !status.loader_verified);
    }

    #[test]
    fn disable_moves_verified_files_to_stash_and_leaves_other_mods() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("leowenya.exe"), "exe").unwrap();
        let pins = test_pins(b"loader", b"vice", b"asi", "deadbeef");
        write_tree(temp.path(), b"loader", b"vice", b"asi");
        fs::write(temp.path().join("mods/Other.asi"), "other").unwrap();

        let status = move_enabled(temp.path(), false, &pins).unwrap();
        assert_eq!(status.state, "off");
        assert!(!temp.path().join("xinput1_4.dll").exists());
        assert!(!temp.path().join("mods/Kerosene").exists());
        assert_eq!(
            fs::read(temp.path().join("mods/Other.asi")).unwrap(),
            b"other"
        );
        let stash = temp.path().join(DISABLED_DIR);
        assert_eq!(fs::read(stash.join("xinput1_4.dll")).unwrap(), b"loader");
        assert_eq!(
            fs::read_to_string(stash.join("mods/Kerosene/settings.ini")).unwrap(),
            "user-settings"
        );
    }

    #[test]
    fn enable_restores_stash_and_backs_up_conflicting_loader() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("leowenya.exe"), "exe").unwrap();
        let pins = test_pins(b"loader", b"vice", b"asi", "deadbeef");
        write_tree(temp.path(), b"loader", b"vice", b"asi");
        move_enabled(temp.path(), false, &pins).unwrap();

        fs::write(temp.path().join("xinput1_4.dll"), "old-loader").unwrap();
        let status = move_enabled(temp.path(), true, &pins).unwrap();
        assert_eq!(status.state, "on");
        assert_eq!(
            fs::read(temp.path().join("xinput1_4.dll")).unwrap(),
            b"loader"
        );
        assert_eq!(
            fs::read_to_string(temp.path().join("mods/Kerosene/settings.ini")).unwrap(),
            "user-settings"
        );
        let backup = temp
            .path()
            .join(BACKUP_DIR)
            .read_dir()
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(fs::read(backup.join("xinput1_4.dll")).unwrap(), b"old-loader");
    }

    #[test]
    fn update_target_preserves_off_state() {
        assert!(update_target_enabled(&Assess::default()));
        assert!(!update_target_enabled(&Assess {
            place_verified: false,
            stash_verified: true,
            place_any: false,
            stash_any: true,
        }));
        assert!(update_target_enabled(&Assess {
            place_verified: false,
            stash_verified: true,
            place_any: true,
            stash_any: true,
        }));
    }

    #[test]
    fn install_from_archive_installs_layout_and_presets_hotkeys() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("leowenya.exe"), "exe").unwrap();
        let archive_path = temp.path().join("trainer.zip");
        make_archive(
            &archive_path,
            &[
                ("bin/xinput1_4.dll", b"loader"),
                ("mods/ViceHook.dll", b"vice"),
                ("mods/Kerosene.asi", b"asi"),
                ("mods/Kerosene/banner.png", b"img"),
                ("mods/Kerosene/locales/en-US.ini", b"loc"),
                ("licenses/Kerosene-LICENSE.txt", b"lic"),
                ("CHANGELOG.md", b"ignore"),
                ("sdl3/SDL3.dll", b"ignore"),
            ],
        );
        let pins = test_pins(b"loader", b"vice", b"asi", &hex(&fs::read(&archive_path).unwrap()));
        install_from_archive(&archive_path, &root, &root, &pins).unwrap();

        assert_eq!(detect(&root, &pins).state, "on");
        assert_eq!(fs::read(root.join("xinput1_4.dll")).unwrap(), b"loader");
        assert_eq!(
            fs::read(root.join("mods/Kerosene/licenses/Kerosene-LICENSE.txt")).unwrap(),
            b"lic"
        );
        assert!(!root.join("CHANGELOG.md").exists());
        assert!(!root.join("sdl3").exists());
        let preset = fs::read_to_string(root.join("mods/Kerosene/settings.ini")).unwrap();
        assert!(preset.contains("menu_key=F4"));
        assert!(preset.contains("noclip_key=F11"));
    }

    #[test]
    fn install_from_archive_keeps_existing_settings() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir_all(root.join("mods/Kerosene")).unwrap();
        fs::write(root.join("leowenya.exe"), "exe").unwrap();
        fs::write(root.join("mods/Kerosene/settings.ini"), "mine").unwrap();
        let archive_path = temp.path().join("trainer.zip");
        make_archive(
            &archive_path,
            &[
                ("bin/xinput1_4.dll", b"loader"),
                ("mods/ViceHook.dll", b"vice"),
                ("mods/Kerosene.asi", b"asi"),
            ],
        );
        let pins = test_pins(b"loader", b"vice", b"asi", &hex(&fs::read(&archive_path).unwrap()));
        install_from_archive(&archive_path, &root, &root, &pins).unwrap();
        assert_eq!(
            fs::read_to_string(root.join("mods/Kerosene/settings.ini")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn install_from_archive_rejects_bad_member_pin_without_touching_dest() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("leowenya.exe"), "exe").unwrap();
        fs::write(root.join("xinput1_4.dll"), "orig").unwrap();
        let archive_path = temp.path().join("trainer.zip");
        make_archive(
            &archive_path,
            &[
                ("bin/xinput1_4.dll", b"loader"),
                ("mods/ViceHook.dll", b"vice"),
                ("mods/Kerosene.asi", b"asi"),
                ("mods/Kerosene/banner.png", b"img"),
            ],
        );
        // ASI pin intentionally wrong.
        let pins = test_pins(b"loader", b"vice", b"not-asi", &hex(&fs::read(&archive_path).unwrap()));
        assert!(install_from_archive(&archive_path, &root, &root, &pins).is_err());
        assert_eq!(fs::read(root.join("xinput1_4.dll")).unwrap(), b"orig");
        assert!(!root.join("mods/Kerosene/banner.png").exists());
    }

    #[test]
    fn install_from_archive_rejects_bad_archive_pin() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("game");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("leowenya.exe"), "exe").unwrap();
        let archive_path = temp.path().join("trainer.zip");
        make_archive(
            &archive_path,
            &[("bin/xinput1_4.dll", b"loader")],
        );
        let pins = test_pins(b"loader", b"vice", b"asi", "0000000000000000000000000000000000000000000000000000000000000000");
        assert!(install_from_archive(&archive_path, &root, &root, &pins).is_err());
        assert!(!root.join("xinput1_4.dll").exists());
    }

    #[test]
    fn settings_without_a_trainer_report_defaults() {
        let temp = tempfile::tempdir().unwrap();
        let none = trainer_settings_view(None);
        assert!(!none.exists);
        assert!(none.path.is_none());
        assert_eq!(none.values, SettingsValues::default());
        assert_eq!(none.values.menu_key, "F4");
        assert_eq!(none.values.first_person_key, "F12");
        assert_eq!(none.values.language, "en-US");
        let empty = trainer_settings_view(Some(temp.path()));
        assert!(!empty.exists);
        assert_eq!(empty.values, SettingsValues::default());
        assert_eq!(empty.languages, FALLBACK_LANGUAGES.map(str::to_string).to_vec());
    }

    #[test]
    fn settings_read_ini_values_and_locale_names() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let kerosene = root.join("mods").join("Kerosene");
        fs::create_dir_all(kerosene.join("locales")).unwrap();
        for locale in ["en-US", "de-DE", "zh-CN"] {
            fs::write(kerosene.join("locales").join(format!("{locale}.ini")), "[x]\n").unwrap();
        }
        fs::write(
            kerosene.join("settings.ini"),
            "# kero\nmenu_key=G\nclean_key = F9\nghost_key=F2\nghost_pad=none\nnoclip_key=none\nfirst_person_key=V\nlanguage=zh-CN\nremember_options=0\nshow_hints=false\npricedown_headings=1\nexperimental=off\nupdate_check=no\n",
        )
        .unwrap();
        let view = trainer_settings_view(Some(root));
        assert!(view.exists);
        assert_eq!(view.path.as_deref(), Some(kerosene.join("settings.ini").display().to_string().as_str()));
        assert_eq!(view.values.menu_key, "G");
        assert_eq!(view.values.clean_key, "F9");
        assert_eq!(view.values.ghost_key, "F2");
        assert_eq!(view.values.noclip_key, "none");
        assert_eq!(view.values.first_person_key, "V");
        assert_eq!(view.values.language, "zh-CN");
        assert!(!view.values.remember_options);
        assert!(!view.values.show_hints);
        assert!(view.values.pricedown_headings);
        assert!(!view.values.experimental);
        assert!(!view.values.update_check);
        assert_eq!(view.languages, vec!["de-DE", "en-US", "zh-CN"]);
    }

    #[test]
    fn save_settings_rewrites_only_editable_keys_and_keeps_crlf() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let kerosene = root.join("mods").join("Kerosene");
        fs::create_dir_all(kerosene.join("locales")).unwrap();
        fs::write(kerosene.join("locales").join("fr-FR.ini"), "[x]\n").unwrap();
        let original = "\u{feff}# Kerosene settings\r\n# keep me\r\nmenu_key=G\r\naccent=5\r\n; unknown note\r\naddon_job_cap=8\r\nlanguage=zh-CN\r\nshow_hints=1\r\nkeybind.1=F4|none|0|1|main|row\r\n";
        fs::write(kerosene.join("settings.ini"), original).unwrap();
        let mut values = SettingsValues::default();
        values.menu_key = " F8 ".into();
        values.noclip_key = "End".into();
        values.language = "fr-FR".into();
        values.show_hints = false;
        values.experimental = false;
        let saved = save_settings(root, values.clone()).unwrap();
        assert_eq!(saved.values.menu_key, "F8");
        assert_eq!(saved.values.language, "fr-FR");
        assert!(saved.languages.contains(&"fr-FR".to_string()));
        let updated = fs::read_to_string(kerosene.join("settings.ini")).unwrap();
        assert!(updated.starts_with("\u{feff}# Kerosene settings\r\n# keep me\r\n"));
        for kept in [
            "accent=5\r\n",
            "; unknown note\r\n",
            "addon_job_cap=8\r\n",
            "keybind.1=F4|none|0|1|main|row\r\n",
        ] {
            assert!(updated.contains(kept), "missing {kept:?} in {updated:?}");
        }
        assert!(updated.contains("menu_key=F8\r\n"));
        assert!(updated.contains("noclip_key=End\r\n"));
        assert!(updated.contains("language=fr-FR\r\n"));
        assert!(updated.contains("show_hints=0\r\n"));
        assert!(updated.contains("experimental=0\r\n"));
        assert!(updated.contains("clean_key=F3\r\n"));
        assert!(updated.contains("first_person_key=F12\r\n"));
        assert!(updated.contains("update_check=1\r\n"));
        assert!(!updated.replace("\r\n", "").contains('\n'), "lone LF introduced");
        // Setting the same values again is a no-op byte for byte.
        save_settings(root, saved.values.clone()).unwrap();
        assert_eq!(fs::read_to_string(kerosene.join("settings.ini")).unwrap(), updated);
        assert_eq!(read_values(&updated), saved.values);
    }

    #[test]
    fn save_settings_appends_missing_keys_with_the_file_newline() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let kerosene = root.join("mods").join("Kerosene");
        fs::create_dir_all(&kerosene).unwrap();
        fs::write(kerosene.join("settings.ini"), "menu_key=F4\naccent=5").unwrap();
        save_settings(root, SettingsValues::default()).unwrap();
        let updated = fs::read_to_string(kerosene.join("settings.ini")).unwrap();
        assert!(updated.starts_with("menu_key=F4\naccent=5\nclean_key=F3\n"));
        for (key, _) in HOTKEY_FIELDS.iter().chain(BOOL_FIELDS.iter()) {
            assert_eq!(updated.matches(&format!("{key}=")).count(), 1, "{key}");
        }
        assert_eq!(updated.matches("language=").count(), 1);
        assert!(!updated.contains('\r'));
    }

    #[test]
    fn save_settings_rejects_bad_values_without_touching_the_file() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let kerosene = root.join("mods").join("Kerosene");
        fs::create_dir_all(&kerosene).unwrap();
        let file = kerosene.join("settings.ini");
        let original = b"menu_key=F4\r\naccent=5\r\n".to_vec();
        fs::write(&file, &original).unwrap();
        let mut bad_key = SettingsValues::default();
        bad_key.menu_key = "F4|F5".into();
        let error = save_settings(root, bad_key).unwrap_err().to_string();
        assert!(error.contains("Menu key"), "{error}");
        assert_eq!(fs::read(&file).unwrap(), original);
        let mut bad_language = SettingsValues::default();
        bad_language.language = "fr FR".into();
        assert!(save_settings(root, bad_language).unwrap_err().to_string().contains("language"));
        let mut empty_language = SettingsValues::default();
        empty_language.language = "  ".into();
        assert!(save_settings(root, empty_language).is_err());
        assert_eq!(fs::read(&file).unwrap(), original);
    }

    #[test]
    fn save_settings_refuses_when_no_trainer_is_installed() {
        let temp = tempfile::tempdir().unwrap();
        let error = save_settings(temp.path(), SettingsValues::default()).unwrap_err().to_string();
        assert!(error.contains("Install the Kerosene trainer"), "{error}");
        assert!(!temp.path().join("mods").exists());
    }

    #[test]
    fn save_settings_edits_the_parked_copy_while_disabled() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let stash = root.join(DISABLED_DIR).join("mods").join("Kerosene");
        fs::create_dir_all(&stash).unwrap();
        fs::write(stash.join("settings.ini"), "menu_key=F4\naccent=7\n").unwrap();
        let mut values = SettingsValues::default();
        values.ghost_key = "B".into();
        let saved = save_settings(root, values).unwrap();
        assert!(saved.exists);
        assert_eq!(saved.values.ghost_key, "B");
        assert!(saved.path.as_deref().unwrap().contains(DISABLED_DIR));
        let parked = fs::read_to_string(stash.join("settings.ini")).unwrap();
        assert!(parked.contains("ghost_key=B\n"));
        assert!(parked.contains("accent=7\n"));
        assert!(!root.join("mods").join("Kerosene").join("settings.ini").exists());
    }

    #[test]
    fn enabled_settings_win_over_a_parked_copy() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let stash = root.join(DISABLED_DIR).join("mods").join("Kerosene");
        let live = root.join("mods").join("Kerosene");
        fs::create_dir_all(&stash).unwrap();
        fs::create_dir_all(&live).unwrap();
        fs::write(stash.join("settings.ini"), "menu_key=B\n").unwrap();
        fs::write(live.join("settings.ini"), "menu_key=H\n").unwrap();
        let view = trainer_settings_view(Some(root));
        assert_eq!(view.values.menu_key, "H");
        assert!(view.path.as_deref().unwrap().contains("mods"));
        assert!(!view.path.as_deref().unwrap().contains(DISABLED_DIR));
    }

    /// Small wrapper keeping the tests readable: `settings(None)` is the
    /// launcher's unconfigured state, `settings(Some(root))` the game root.
    fn trainer_settings_view(root: Option<&Path>) -> Settings {
        settings(root)
    }
}
