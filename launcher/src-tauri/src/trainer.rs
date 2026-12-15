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
    fs::{self, File},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use zip::ZipArchive;

pub const VERSION: &str = "0.11.1-alpha";
const ARCHIVE_NAME: &str = "Kerosene-0.11.1-alpha-larp.zip";
const ARCHIVE_URL: &str =
    "https://github.com/ACDevkit/Kerosene/releases/download/v0.11.1-alpha/Kerosene-0.11.1-alpha-larp.zip";
const ARCHIVE_SHA256: &str = "8E30717AECF466633BC9CA058170E75A6CB30553D0585643BA00C863B0623D9C";
const LOADER_SHA256: &str = "40AA36F965A753429716F4A5EBE98B74E1DBCBC49E5C87528A86412BC851C19E";
const VICEHOOK_SHA256: &str = "4FA021162840195C2D236ED8D4B51EF4C15EBC7535C9CC59BFA8D952B17E207D";
const ASI_SHA256: &str = "82D0867D6CDCD1159420A314413D791EF3D80D7FD8646936187B7720DDDF3C96";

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
    let file = crate::runtimes::download(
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
}
