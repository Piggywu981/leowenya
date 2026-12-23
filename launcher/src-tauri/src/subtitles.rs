//! Status and settings for the GameSub/Veyra subtitle overlay mod.
//!
//! The subtitle renderer is a ViceHook `.asi` plugin that lives beside the
//! trainer under `<runtime>/mods`. It draws captions produced by a Python
//! sidecar (`_veyra_mod/sidecar/feeder.py`) that captures the Windows speaker
//! loopback and runs GameSub recognition. This module only reads state and
//! edits the mod's sidecar settings; it never loads the plugin or starts audio.

use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::mods;
use crate::process;

const ASI_NAME: &str = "gamesub_caption.asi";
const VICEHOOK_NAME: &str = "vicehook.dll";
const CAPTION_NAME: &str = "gamesub_caption.txt";
const SETTINGS_NAME: &str = "subtitle-settings.json";
const OFFSET_NAME: &str = "caption-offset.txt";
const MOD_ROOT_NAME: &str = "_veyra_mod";
const DEFAULT_DEVICE: &str = "auto";
/// Largest accepted caption offset as a fraction of the window height.
pub const OFFSET_LIMIT: f64 = 0.25;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryStatus {
    pub id: String,
    pub ready: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub root: Option<PathBuf>,
    /// Version recorded by a launcher-installed bundle; manual installs have none.
    pub package_version: Option<String>,
    /// Version the launcher can install or update to.
    pub available_version: &'static str,
    pub update_available: bool,
    pub asi_present: bool,
    pub asi_enabled: bool,
    pub asi_conflict: bool,
    pub vicehook_enabled: bool,
    pub feeder_present: bool,
    pub python_present: bool,
    pub resources_present: bool,
    pub libraries: Vec<LibraryStatus>,
    pub engine_running: bool,
    pub caption: String,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsValues {
    /// Draw the original line under the translation. Off keeps Chinese only.
    pub show_source: bool,
    pub device: String,
}

impl Default for SettingsValues {
    fn default() -> Self {
        Self {
            show_source: true,
            device: DEFAULT_DEVICE.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub path: Option<PathBuf>,
    pub exists: bool,
    pub values: SettingsValues,
}

/// Vertical shift for the overlay's two caption lines, stored in
/// `_veyra_mod/caption-offset.txt` as a signed fraction of the window height.
/// Positive values move the overlay up, away from the game's own subtitle
/// band; negative values move it down. The plugin reads the file when it
/// loads and keeps its built-in position when the file is missing, malformed
/// or outside `-0.25..=0.25`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Offset {
    pub path: Option<PathBuf>,
    pub exists: bool,
    pub offset: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// Walks up from the runtime folder (`<runtime>/mods` → `<runtime>` → …) and
/// returns the first `_veyra_mod` folder that carries any of the sidecar's
/// files. The launcher may live anywhere; the mod tree sits beside the repo.
pub fn find_root(runtime_dir: &Path) -> Option<PathBuf> {
    for ancestor in runtime_dir.ancestors() {
        let candidate = ancestor.join(MOD_ROOT_NAME);
        if is_mod_root(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn is_mod_root(dir: &Path) -> bool {
    dir.is_dir()
        && (dir.join("sidecar").join("feeder.py").is_file()
            || dir.join("venv").join("Scripts").join("python.exe").is_file()
            || dir.join("GameSub").join("resources.json").is_file())
}

/// Resolves `_veyra_mod` from the configured leowenya executable, or `None`
/// while no executable is configured or the mod tree is absent.
pub fn locate(config: &Config) -> Option<PathBuf> {
    let exe = &config.paths.leowenya_exe;
    if exe.as_os_str().is_empty() {
        return None;
    }
    let dir = process::runtime_dir(exe).ok()?;
    find_root(&dir)
}

pub fn validate_device(value: &str) -> Result<String> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("auto") {
        return Ok("auto".to_string());
    }
    let digits = value.strip_prefix("loopback:").unwrap_or(value);
    ensure!(
        !digits.is_empty()
            && digits.len() <= 9
            && digits.bytes().all(|byte| byte.is_ascii_digit())
            && value.len() <= 64,
        "Invalid audio capture device"
    );
    Ok(value.to_string())
}

fn normalize_values(values: SettingsValues) -> Result<SettingsValues> {
    Ok(SettingsValues {
        show_source: values.show_source,
        device: validate_device(&values.device)?,
    })
}

/// Reads `subtitle-settings.json`; a missing or unreadable file falls back to
/// the sidecar defaults (bilingual captions, `auto`: follow the current
/// Windows default output device's loopback endpoint).
/// Stored keys are snake_case (`show_source`, `device`) because the Python
/// sidecar reads the same file; the IPC struct is camelCase.
#[derive(Deserialize)]
struct StoredValues {
    show_source: Option<bool>,
    device: Option<String>,
}

pub fn read_values(root: &Path) -> (bool, SettingsValues) {
    let path = root.join(SETTINGS_NAME);
    let Ok(text) = fs::read_to_string(&path) else {
        return (path.exists(), SettingsValues::default());
    };
    let mut values = SettingsValues::default();
    if let Ok(raw) = serde_json::from_str::<StoredValues>(&text) {
        if let Some(flag) = raw.show_source {
            values.show_source = flag;
        }
        if let Some(device) = raw.device.as_deref() {
            if let Ok(device) = validate_device(device) {
                values.device = device;
            }
        }
    }
    (true, values)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path.parent().context("Settings path has no folder")?;
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("settings");
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let tmp = parent.join(format!(".{name}.{}.{}.tmp", std::process::id(), stamp));
    let outcome = (|| -> Result<()> {
        let mut file = fs::File::create(&tmp)
            .with_context(|| format!("Creating {}", tmp.display()))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path).with_context(|| format!("Replacing {}", path.display()))
    })();
    if outcome.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    outcome
}

pub fn settings(config: &Config) -> Settings {
    let root = locate(config);
    let Some(root) = root else {
        return Settings { path: None, exists: false, values: SettingsValues::default() };
    };
    let (exists, values) = read_values(&root);
    Settings { path: Some(root.join(SETTINGS_NAME)), exists, values }
}

pub fn save_settings(config: &Config, values: SettingsValues) -> Result<Settings> {
    let values = normalize_values(values)?;
    let root = locate(config).context("Subtitle mod folder was not found")?;
    let path = root.join(SETTINGS_NAME);
    let mut body = serde_json::to_string_pretty(&serde_json::json!({
        "show_source": values.show_source,
        "device": values.device,
    }))?;
    body.push('\n');
    write_atomic(&path, body.as_bytes())?;
    Ok(Settings { path: Some(path), exists: true, values })
}

/// Validates and rounds a caption offset to four decimal places of the window
/// height (0.01 percentage points). Zero is normalized to positive zero.
pub fn validate_offset(value: f64) -> Result<f64> {
    ensure!(
        value.is_finite() && (-OFFSET_LIMIT..=OFFSET_LIMIT).contains(&value),
        "Caption offset must be between -25% and +25%"
    );
    let rounded = (value * 10_000.0).round() / 10_000.0;
    Ok(if rounded == 0.0 { 0.0 } else { rounded })
}

/// Mirrors the plugin's `strtof` reader: one number and surrounding ASCII
/// whitespace on the first line, with an optional UTF-8 BOM. Zero, malformed
/// values and values outside the range keep the built-in position (0.0).
fn parse_offset_text(text: &str) -> Option<f64> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let trimmed = text.trim_matches(|c| matches!(c, ' ' | '\t' | '\r' | '\n'));
    if trimmed.is_empty() {
        return None;
    }
    let value: f64 = trimmed.parse().ok()?;
    (value.is_finite() && (-OFFSET_LIMIT..=OFFSET_LIMIT).contains(&value) && value != 0.0).then_some(value)
}

fn format_offset(value: f64) -> String {
    let mut text = format!("{value:.4}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" || text.is_empty() {
        text = "0".to_string();
    }
    text
}

/// Reads `caption-offset.txt` from a located `_veyra_mod` folder. Returns
/// whether the file exists and the effective offset (0.0 for a missing,
/// unreadable, malformed or out-of-range file).
pub fn read_offset(root: &Path) -> (bool, f64) {
    let path = root.join(OFFSET_NAME);
    match fs::read_to_string(&path) {
        Ok(text) => (true, parse_offset_text(&text).unwrap_or(0.0)),
        Err(_) => (path.exists(), 0.0),
    }
}

fn write_offset(root: &Path, value: f64) -> Result<PathBuf> {
    let value = validate_offset(value)?;
    let path = root.join(OFFSET_NAME);
    let body = format!("{}\n", format_offset(value));
    write_atomic(&path, body.as_bytes())?;
    Ok(path)
}

pub fn offset(config: &Config) -> Offset {
    let Some(root) = locate(config) else {
        return Offset { path: None, exists: false, offset: 0.0 };
    };
    let (exists, offset) = read_offset(&root);
    Offset { path: Some(root.join(OFFSET_NAME)), exists, offset }
}

pub fn save_offset(config: &Config, offset: f64) -> Result<Offset> {
    let root = locate(config).context("Subtitle mod folder was not found")?;
    let path = write_offset(&root, offset)?;
    Ok(Offset { path: Some(path), exists: true, offset: validate_offset(offset)? })
}

#[derive(Deserialize)]
struct Manifest {
    #[serde(default)]
    resources: Vec<ManifestEntry>,
}

#[derive(Deserialize)]
struct ManifestEntry {
    #[serde(default)]
    id: String,
    #[serde(default = "enabled_by_default")]
    enabled: bool,
    #[serde(default)]
    database: Option<String>,
    #[serde(default)]
    subtitles: Option<HashMap<String, String>>,
    #[serde(default)]
    config: Option<String>,
}

fn enabled_by_default() -> bool {
    true
}

fn declared_file(base: &Path, relative: &str) -> bool {
    !relative.trim().is_empty() && base.join(relative).is_file()
}

/// A library is ready when the worker can open its fingerprint database, the
/// simplified-Chinese subtitle database and (when declared) its engine config.
fn library_ready(base: &Path, entry: &ManifestEntry) -> bool {
    if !entry.enabled {
        return false;
    }
    let Some(database) = entry.database.as_deref() else { return false };
    if !declared_file(base, database) {
        return false;
    }
    let subs = entry.subtitles.as_ref();
    let subtitle = subs
        .and_then(|map| map.get("zh-Hans").or_else(|| map.get("default")))
        .map(String::as_str);
    if !subtitle.is_some_and(|file| declared_file(base, file)) {
        return false;
    }
    match entry.config.as_deref() {
        Some(config) if !config.trim().is_empty() => declared_file(base, config),
        _ => true,
    }
}

fn libraries(game_sub_dir: &Path) -> Vec<LibraryStatus> {
    let manifest = game_sub_dir.join("resources.json");
    let Ok(text) = fs::read_to_string(&manifest) else { return Vec::new() };
    let Ok(parsed) = serde_json::from_str::<Manifest>(&text) else { return Vec::new() };
    parsed
        .resources
        .iter()
        .filter(|entry| !entry.id.trim().is_empty())
        .map(|entry| LibraryStatus { id: entry.id.clone(), ready: library_ready(game_sub_dir, entry) })
        .collect()
}

#[cfg(windows)]
pub(crate) fn engine_running() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_ACCESS_RIGHTS};
    use windows::core::w;
    // The `.asi` creates this mutex in the game process when it loads. It
    // disappears with the process, so the handle is the "overlay is loaded"
    // signal even before the sidecar has finished starting.
    const SYNCHRONIZE: SYNCHRONIZATION_ACCESS_RIGHTS = SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000);
    unsafe {
        match OpenMutexW(SYNCHRONIZE, false, w!("Local\\leowenya_gamesub_feeder")) {
            Ok(handle) => {
                let _ = CloseHandle(handle);
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(not(windows))]
fn engine_running() -> bool {
    false
}

fn clean_caption(text: &str) -> String {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = text.trim();
    const LIMIT: usize = 400;
    if trimmed.chars().count() <= LIMIT {
        trimmed.to_string()
    } else {
        let mut short: String = trimmed.chars().take(LIMIT).collect();
        short.push('…');
        short
    }
}

pub fn status(config: &Config) -> Status {
    let list = mods::list(config);
    let mut asi_present = false;
    let mut asi_enabled = false;
    let mut asi_conflict = false;
    let mut vicehook_enabled = false;
    let mut caption_path: Option<PathBuf> = None;
    for entry in &list.mods {
        if entry.name.eq_ignore_ascii_case(ASI_NAME) {
            asi_present = true;
            if entry.enabled && !entry.shadowed {
                asi_enabled = true;
            }
            if entry.conflict {
                asi_conflict = true;
            }
            // The plugin always reads `gamesub_caption.txt` from the folder it
            // was loaded from, which is the folder the entry was found in.
            if caption_path.is_none() || (entry.enabled && !entry.shadowed) {
                caption_path = Some(entry.folder.join(CAPTION_NAME));
            }
        }
        if entry.name.eq_ignore_ascii_case(VICEHOOK_NAME) && entry.enabled && !entry.shadowed {
            vicehook_enabled = true;
        }
    }
    let root = locate(config);
    let package_version = root.as_deref().and_then(crate::subtitle_update::installed_version);
    let update_available = crate::subtitle_update::update_available(root.as_deref());
    let (feeder_present, python_present, resources_present, libs) = match &root {
        Some(root) => {
            let game_sub = root.join("GameSub");
            (
                root.join("sidecar").join("feeder.py").is_file(),
                root.join("venv").join("Scripts").join("python.exe").is_file(),
                game_sub.join("resources.json").is_file(),
                libraries(&game_sub),
            )
        }
        None => (false, false, false, Vec::new()),
    };
    let running = engine_running();
    let caption = if running {
        caption_path
            .as_deref()
            .and_then(|path| fs::read_to_string(path).ok())
            .map(|text| clean_caption(&text))
            .unwrap_or_default()
    } else {
        String::new()
    };
    Status {
        root,
        package_version,
        available_version: crate::subtitle_update::VERSION,
        update_available,
        asi_present,
        asi_enabled,
        asi_conflict,
        vicehook_enabled,
        feeder_present,
        python_present,
        resources_present,
        libraries: libs,
        engine_running: running,
        caption,
        warning: list.warnings.first().cloned(),
    }
}

/// Enables or disables the overlay plugin by renaming it between
/// `gamesub_caption.asi` and `gamesub_caption.asi.disabled` (core ignores the
/// parked name). Nothing is deleted; other mods in the folder are untouched.
pub fn set_enabled(config: &Config, enabled: bool) -> Result<()> {
    let list = mods::list(config);
    let items: Vec<_> = list
        .mods
        .iter()
        .filter(|entry| entry.name.eq_ignore_ascii_case(ASI_NAME))
        .collect();
    let target = items
        .iter()
        .find(|entry| if enabled { !entry.enabled && !entry.shadowed } else { entry.enabled && !entry.shadowed })
        .copied()
        .with_context(|| {
            if enabled {
                "Subtitles are already enabled".to_string()
            } else {
                "Subtitles are already disabled".to_string()
            }
        })?;
    ensure!(!target.conflict, "Multiple copies of this mod exist in the same folder");
    mods::set_enabled(config, &target.path, enabled).map(|_| ())
}

/// Lists the Windows speaker-loopback endpoints the sidecar can capture from.
pub fn devices(config: &Config) -> Result<Vec<Device>> {
    let root = locate(config).context("Subtitle mod folder was not found")?;
    let python = root.join("venv").join("Scripts").join("python.exe");
    ensure!(python.is_file(), "Subtitle Python environment was not found");
    let package_dir = root
        .join("veyra_src")
        .join("Veyra-NRVideo-main")
        .join("scripts")
        .join("gamesub")
        .join("python");
    ensure!(package_dir.join("gamesub").is_dir(), "GameSub Python package was not found");
    let mut command = Command::new(&python);
    command
        .args(["-X", "utf8", "-m", "gamesub", "devices"])
        .current_dir(&package_dir)
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = command.output().context("Starting the audio device list")?;
    ensure!(
        output.status.success(),
        "Listing audio devices failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    parse_devices(&output.stdout)
}

fn parse_devices(stdout: &[u8]) -> Result<Vec<Device>> {
    let rows: Vec<serde_json::Value> =
        serde_json::from_slice(stdout).context("Unexpected audio device list output")?;
    let mut devices: Vec<Device> = Vec::new();
    for row in rows {
        let Some(columns) = row.as_array() else { continue };
        let id = match columns.first() {
            Some(serde_json::Value::String(id)) => id.clone(),
            Some(serde_json::Value::Number(id)) => id.to_string(),
            _ => continue,
        };
        if !id.starts_with("loopback:") {
            continue;
        }
        let name = columns.get(1).and_then(|value| value.as_str()).unwrap_or("").trim();
        if name.is_empty() || devices.iter().any(|dev| dev.id == id) {
            continue;
        }
        devices.push(Device { id, name: name.to_string() });
    }
    Ok(devices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_values_are_restricted_to_loopback_or_numeric_ids() {
        assert_eq!(validate_device(" loopback:20 ").unwrap(), "loopback:20");
        assert_eq!(validate_device("3").unwrap(), "3");
        assert_eq!(validate_device("auto").unwrap(), "auto");
        assert_eq!(validate_device(" AUTO ").unwrap(), "auto");
        assert!(validate_device("").is_err());
        assert!(validate_device("loopback:").is_err());
        assert!(validate_device("loopback:x").is_err());
        assert!(validate_device("http://example").is_err());
        assert!(validate_device("loopback:1234567890").is_err());
    }

    #[test]
    fn missing_or_broken_settings_fall_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let (exists, values) = read_values(dir.path());
        assert!(!exists);
        assert_eq!(values, SettingsValues::default());
        fs::write(dir.path().join(SETTINGS_NAME), b"{not json").unwrap();
        let (exists, values) = read_values(dir.path());
        assert!(exists);
        assert_eq!(values, SettingsValues::default());
    }

    #[test]
    fn settings_round_trip_and_reject_bad_devices() {
        let dir = tempfile::tempdir().unwrap();
        let saved = SettingsValues { show_source: false, device: "loopback:7".into() };
        let mut body = serde_json::to_string_pretty(&serde_json::json!({
            "show_source": saved.show_source,
            "device": saved.device,
        }))
        .unwrap();
        body.push('\n');
        write_atomic(&dir.path().join(SETTINGS_NAME), body.as_bytes()).unwrap();
        let (exists, values) = read_values(dir.path());
        assert!(exists);
        assert_eq!(values, saved);
        assert!(normalize_values(SettingsValues { show_source: true, device: "bad device".into() }).is_err());
    }

    #[test]
    fn only_loopback_endpoints_are_listed() {
        let sample = br#"[[0,"Mic","MME",44100,2],["loopback:20","Speakers [Loopback]","Windows WASAPI Loopback",48000,2],["loopback:21","","Windows WASAPI Loopback",48000,2],["loopback:20","Duplicate","x",48000,2]]"#;
        let devices = parse_devices(sample).unwrap();
        assert_eq!(
            devices,
            vec![Device { id: "loopback:20".into(), name: "Speakers [Loopback]".into() }]
        );
        assert!(parse_devices(b"not json").is_err());
    }

    #[test]
    fn libraries_require_their_databases() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        fs::create_dir_all(base.join("radio")).unwrap();
        fs::write(base.join("radio/tracks.sqlite"), b"x").unwrap();
        fs::write(base.join("radio/subs.sqlite"), b"x").unwrap();
        fs::write(base.join("radio/engine.json"), b"{}").unwrap();
        fs::write(base.join("npc.only"), b"").unwrap();
        fs::write(
            base.join("resources.json"),
            br#"{"version":1,"resources":[
                {"id":"radio","enabled":true,"database":"radio/tracks.sqlite","subtitles":{"zh-Hans":"radio/subs.sqlite"},"config":"radio/engine.json"},
                {"id":"npc","enabled":true,"database":"npc/missing.sqlite","subtitles":{"zh-Hans":"npc/subs.sqlite"}},
                {"id":"music","enabled":false,"database":"radio/tracks.sqlite"}
            ]}"#,
        )
        .unwrap();
        let libs = libraries(base);
        assert_eq!(
            libs.iter().map(|l| (l.id.as_str(), l.ready)).collect::<Vec<_>>(),
            vec![("radio", true), ("npc", false), ("music", false)]
        );
    }

    #[test]
    fn caption_text_is_trimmed_and_bounded() {
        assert_eq!(clean_caption("\u{feff}你好\r\nhello\r\n"), "你好\nhello");
        assert_eq!(clean_caption("   "), "");
        let long = "字".repeat(500);
        let cleaned = clean_caption(&long);
        assert_eq!(cleaned.chars().count(), 401);
        assert!(cleaned.ends_with('…'));
    }

    #[test]
    fn mod_root_is_found_above_the_runtime_folder() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = dir.path().join("_port/target/release");
        fs::create_dir_all(&runtime).unwrap();
        assert!(find_root(&runtime).is_none());
        fs::create_dir_all(dir.path().join("_veyra_mod/sidecar")).unwrap();
        fs::write(dir.path().join("_veyra_mod/sidecar/feeder.py"), b"").unwrap();
        assert_eq!(find_root(&runtime), Some(dir.path().join("_veyra_mod")));
    }

    #[test]
    fn offsets_are_limited_and_rounded_to_hundredths_of_a_percent() {
        assert_eq!(validate_offset(0.075).unwrap(), 0.075);
        assert_eq!(validate_offset(-0.125).unwrap(), -0.125);
        assert_eq!(validate_offset(0.123456).unwrap(), 0.1235);
        assert_eq!(validate_offset(-0.0).unwrap(), 0.0);
        assert_eq!(validate_offset(OFFSET_LIMIT).unwrap(), 0.25);
        assert_eq!(validate_offset(-OFFSET_LIMIT).unwrap(), -0.25);
        assert!(validate_offset(0.2501).is_err());
        assert!(validate_offset(-0.2501).is_err());
        assert!(validate_offset(f64::NAN).is_err());
        assert!(validate_offset(f64::INFINITY).is_err());
    }

    #[test]
    fn offset_reader_matches_the_plugin_fallback_rules() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert_eq!(read_offset(root), (false, 0.0));
        for (text, expected) in [
            ("0.05\n", 0.05),
            ("  -0.125 \r\n", -0.125),
            ("\u{feff}0.075", 0.075),
            ("+0.2\n\n", 0.2),
            ("0.25", 0.25),
            ("-0.25", -0.25),
            ("0\n", 0.0),
            ("-0\n", 0.0),
            ("", 0.0),
            ("   \n", 0.0),
            ("abc", 0.0),
            ("0.30", 0.0),
            ("-0.26", 0.0),
            ("NaN", 0.0),
            ("inf", 0.0),
            ("0.05\n0.10\n", 0.0),
        ] {
            fs::write(root.join(OFFSET_NAME), text).unwrap();
            assert_eq!(read_offset(root), (true, expected), "{text:?}");
        }
    }

    #[test]
    fn offset_round_trip_writes_plain_decimals_and_rejects_bad_values() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let path = write_offset(root, 0.075).unwrap();
        assert_eq!(path, root.join(OFFSET_NAME));
        assert_eq!(fs::read_to_string(&path).unwrap(), "0.075\n");
        assert_eq!(read_offset(root), (true, 0.075));
        write_offset(root, -0.125).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "-0.125\n");
        write_offset(root, 0.0).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "0\n");
        assert_eq!(read_offset(root), (true, 0.0));
        fs::write(&path, "0.1000\n").unwrap();
        assert!(write_offset(root, 0.3).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "0.1000\n");
    }
}
