//! One-click installer/updater for the Veyra/GameSub subtitle component.
//!
//! A signed-off release bundle is an ordinary ZIP whose members all live under
//! `_veyra_mod/`. `SHA256SUMS.txt` from the same release authenticates the
//! download before anything is extracted. Extraction happens beside the
//! existing component; only after every member and the bundle version have
//! been checked does the new tree replace the old one.

use std::{
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tempfile::NamedTempFile;
use zip::ZipArchive;

use crate::{config::Config, runtimes, subtitles};

pub const VERSION: &str = "2.4.0";
pub const ASSET_NAME: &str = "Leowenya-Subtitles.zip";
const RELEASE_BASE: &str =
    "https://github.com/Piggywu981/leowenya-subtitles/releases/download/v2.4.0";
const PART_NAMES: [&str; 2] = ["Leowenya-Subtitles.zip.001", "Leowenya-Subtitles.zip.002"];
const SUMS_NAME: &str = "SHA256SUMS.txt";
const MARKER_NAME: &str = "subtitle-package.json";
const ARCHIVE_PREFIX: &str = "_veyra_mod/";
const BUNDLED_PLUGIN: &str = "overlay/gamesub_caption.asi";
const BUNDLED_VICEHOOK: &str = "overlay/ViceHook.dll";
const PROGRESS_ID: &str = "subtitles";

/// The complete portable bundle is large (audio models and four caption
/// databases). Keep a ceiling while leaving room for future databases.
const MAX_ARCHIVE_DOWNLOAD: u64 = 8 * 1024 * 1024 * 1024;
/// GitHub Release rejects one uploaded asset at or above 2 GiB. The two
/// published chunks are each below that ceiling and concatenate byte-exactly
/// into ASSET_NAME.
const MAX_PART_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024 - 1;
const MAX_UNCOMPRESSED: u64 = 16 * 1024 * 1024 * 1024;
const MAX_FILE: u64 = 4 * 1024 * 1024 * 1024;
const MAX_MEMBERS: usize = 30_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Marker {
    version: String,
}

fn stamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}-{}", elapsed.as_secs(), elapsed.subsec_nanos())
}

/// Version recorded by a launcher-installed subtitle bundle. Existing manual
/// installs have no marker and are deliberately reported as `None` so the page
/// offers an update rather than claiming they are current.
pub fn installed_version(root: &Path) -> Option<String> {
    let text = fs::read_to_string(root.join(MARKER_NAME)).ok()?;
    let marker: Marker = serde_json::from_str(&text).ok()?;
    (!marker.version.trim().is_empty()).then_some(marker.version)
}

pub fn update_available(root: Option<&Path>) -> bool {
    root.is_some_and(|root| installed_version(root).as_deref() != Some(VERSION))
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path).with_context(|| format!("Opening {}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 256 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(format!("{:X}", hash.finalize()))
}

/// Join already-authenticated byte-range parts in order. Appending into the
/// first temporary file avoids making a second full-size copy before
/// extraction; the caller authenticates the assembled ZIP as a whole.
fn append_parts(first: NamedTempFile, rest: Vec<NamedTempFile>) -> Result<NamedTempFile> {
    {
        let mut output = fs::OpenOptions::new()
            .append(true)
            .open(first.path())
            .with_context(|| format!("Opening subtitle part {}", first.path().display()))?;
        for part in rest {
            let mut input =
                fs::File::open(part.path()).context("Opening a downloaded subtitle part")?;
            io::copy(&mut input, &mut output).context("Joining subtitle parts")?;
        }
        output.sync_all()?;
    }
    Ok(first)
}

/// Reads the one expected `<sha256>  <asset>` row from a release checksum file.
/// Extra rows (the installer and portable ZIP) are fine; missing or ambiguous
/// rows for this asset are not.
pub(crate) fn expected_digest(sums: &str, asset: &str) -> Result<String> {
    let mut found: Option<String> = None;
    for line in sums.lines() {
        let mut fields = line.split_whitespace();
        let (Some(digest), Some(name), None) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let name = name.strip_prefix('*').unwrap_or(name);
        if name != asset {
            continue;
        }
        ensure!(
            digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "Invalid SHA-256 entry for {asset}"
        );
        ensure!(found.is_none(), "Duplicate SHA-256 entries for {asset}");
        found = Some(digest.to_ascii_uppercase());
    }
    found.with_context(|| format!("The release checksum file has no entry for {asset}"))
}

fn source_url(variable: &str, fallback: &str) -> String {
    std::env::var(variable)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| fallback.to_owned())
}

fn fetch_sums(client: &Client, url: &str) -> Result<String> {
    let mut response = client
        .get(runtimes::mirrored(url))
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| anyhow::anyhow!("Could not download subtitle checksums. {error}"))?;
    ensure!(
        response
            .content_length()
            .is_none_or(|bytes| bytes <= 1024 * 1024),
        "Subtitle checksum file is too large"
    );
    let mut text = String::new();
    response
        .by_ref()
        .take(1024 * 1024 + 1)
        .read_to_string(&mut text)?;
    ensure!(
        text.len() <= 1024 * 1024,
        "Subtitle checksum file is too large"
    );
    Ok(text)
}

fn progress(app: &AppHandle, message: &str) {
    let _ = tauri::Emitter::emit(
        app,
        "runtime-progress",
        serde_json::json!({
            "id": PROGRESS_ID,
            "message": message,
            "bytes": 0,
            "total": null,
        }),
    );
}

fn safe_relative(name: &str) -> Option<PathBuf> {
    let rest = name.strip_prefix(ARCHIVE_PREFIX)?;
    if rest.is_empty() {
        return None;
    }
    let mut path = PathBuf::new();
    for component in Path::new(rest).components() {
        match component {
            Component::Normal(part) => {
                let text = part.to_str()?;
                if text.is_empty() || text.contains(':') || text.contains('\0') {
                    return None;
                }
                path.push(part);
            }
            _ => return None,
        }
    }
    Some(path)
}

fn extract_bundle(
    archive_path: &Path,
    stage: &Path,
    expected_version: &str,
) -> Result<(Vec<u8>, Option<Vec<u8>>)> {
    let file = fs::File::open(archive_path)
        .with_context(|| format!("Opening {}", archive_path.display()))?;
    let mut archive = ZipArchive::new(file).context("Opening the subtitle bundle")?;
    ensure!(
        archive.len() <= MAX_MEMBERS,
        "The subtitle bundle has too many entries"
    );
    let mut total = 0u64;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .context("Reading the subtitle bundle")?;
        let name = entry.name().replace('\\', "/");
        if entry.is_dir() || name.ends_with('/') {
            continue;
        }
        ensure!(
            entry
                .unix_mode()
                .is_none_or(|mode| mode & 0o170000 != 0o120000),
            "The subtitle bundle contains a link: {name}"
        );
        let relative = safe_relative(&name)
            .with_context(|| format!("Unexpected path in the subtitle bundle: {name}"))?;
        ensure!(
            entry.size() <= MAX_FILE,
            "{name} exceeds the subtitle file size limit"
        );
        total = total
            .checked_add(entry.size())
            .context("Subtitle bundle size overflow")?;
        ensure!(
            total <= MAX_UNCOMPRESSED,
            "The subtitle bundle is too large when unpacked"
        );
        let target = stage.join(&relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output =
            fs::File::create(&target).with_context(|| format!("Creating {}", target.display()))?;
        let expected_size = entry.size();
        let written = io::copy(&mut (&mut entry).take(expected_size + 1), &mut output)
            .with_context(|| format!("Extracting {name}"))?;
        ensure!(
            written == expected_size,
            "{name} was truncated in the subtitle bundle"
        );
        output.sync_all()?;
    }
    let marker_text = fs::read_to_string(stage.join(MARKER_NAME))
        .context("The subtitle bundle has no package marker")?;
    let marker: Marker =
        serde_json::from_str(&marker_text).context("Invalid subtitle package marker")?;
    ensure!(
        marker.version == expected_version,
        "This launcher expects subtitle bundle {expected_version}, but the archive contains {}",
        marker.version
    );
    let plugin = fs::read(stage.join(BUNDLED_PLUGIN))
        .context("The subtitle bundle has no overlay plugin")?;
    ensure!(!plugin.is_empty(), "The subtitle overlay plugin is empty");
    let vicehook = fs::read(stage.join(BUNDLED_VICEHOOK))
        .ok()
        .filter(|bytes| !bytes.is_empty());
    Ok((plugin, vicehook))
}

/// Installs an already authenticated bundle. Kept separate from networking so
/// traversal, version checks, preservation and rollback are unit-testable.
fn install_bundle(
    archive_path: &Path,
    target: &Path,
    mods_dir: &Path,
    expected_version: &str,
) -> Result<PathBuf> {
    let parent = target
        .parent()
        .context("Subtitle mod folder has no parent")?;
    fs::create_dir_all(parent)?;
    fs::create_dir_all(mods_dir)?;
    let staging = tempfile::Builder::new()
        .prefix(".leowenya-subtitles-new-")
        .tempdir_in(parent)
        .context("Creating a staging folder for subtitles")?;
    let (plugin, bundled_vicehook) =
        extract_bundle(archive_path, staging.path(), expected_version)?;

    // The user's saved choices survive a component update. Everything else
    // (runtime code and databases) comes from the verified bundle.
    for keep in ["subtitle-settings.json", "caption-offset.txt"] {
        let old = target.join(keep);
        if old.is_file() {
            fs::copy(&old, staging.path().join(keep)).with_context(|| format!("Keeping {keep}"))?;
        }
    }
    let staging_path = staging.keep();

    let active = mods_dir.join("gamesub_caption.asi");
    let parked = mods_dir.join("gamesub_caption.asi.disabled");
    let plugin_target = if active.exists() || !parked.exists() {
        active.clone()
    } else {
        parked.clone()
    };
    let old_plugin = fs::read(&plugin_target).ok();
    let vicehook = mods_dir.join("ViceHook.dll");
    let install_host = !vicehook.exists();

    let backup = if target.exists() {
        let backup = parent.join(format!("_veyra_mod-backup-{}", stamp()));
        fs::rename(target, &backup).with_context(|| format!("Backing up {}", target.display()))?;
        Some(backup)
    } else {
        None
    };
    let restore = |staging_path: &Path, backup: &Option<PathBuf>| {
        let _ = fs::remove_dir_all(target);
        if let Some(backup) = backup {
            let _ = fs::rename(backup, target);
        }
        let _ = fs::remove_dir_all(staging_path);
    };
    if let Err(error) = fs::rename(&staging_path, target)
        .with_context(|| format!("Installing {}", target.display()))
    {
        restore(&staging_path, &backup);
        return Err(error);
    }
    let overlay = (|| -> Result<()> {
        crate::settings::atomic_write(&plugin_target, &plugin)?;
        if install_host {
            if let Some(bytes) = bundled_vicehook.as_deref() {
                crate::settings::atomic_write(&vicehook, bytes)?;
            }
        }
        Ok(())
    })();
    if let Err(error) = overlay {
        let _ = fs::remove_dir_all(target);
        if let Some(backup) = &backup {
            let _ = fs::rename(backup, target);
        }
        match old_plugin {
            Some(bytes) => {
                let _ = crate::settings::atomic_write(&plugin_target, &bytes);
            }
            None => {
                let _ = fs::remove_file(&plugin_target);
            }
        }
        if install_host {
            let _ = fs::remove_file(&vicehook);
        }
        let _ = fs::remove_dir_all(&staging_path);
        return Err(error);
    }
    if let Some(current) = &backup {
        // Only the tree replaced by this update is retained for manual
        // recovery. Remove still older launcher-created backups after the new
        // install has fully committed.
        if let Ok(entries) = fs::read_dir(parent) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path != *current
                    && entry
                        .file_name()
                        .to_string_lossy()
                        .starts_with("_veyra_mod-backup-")
                    && path.is_dir()
                {
                    let _ = fs::remove_dir_all(path);
                }
            }
        }
    }
    Ok(backup.unwrap_or_default())
}

pub fn update(app: &AppHandle, config: &Config) -> Result<subtitles::Status> {
    ensure!(
        !subtitles::engine_running(),
        "Close the running game before updating subtitles"
    );
    let runtime = crate::process::runtime_dir(&config.paths.leowenya_exe)?;
    let target = subtitles::locate(config).unwrap_or_else(|| runtime.join("_veyra_mod"));
    let parent = target
        .parent()
        .context("Subtitle mod folder has no parent")?
        .to_path_buf();
    fs::create_dir_all(&parent)?;

    let client = runtimes::http_client()?;
    let sums_url = source_url(
        "LEOWENYA_SUBTITLES_SUMS_URL",
        &format!("{RELEASE_BASE}/{SUMS_NAME}"),
    );
    progress(app, "Checking subtitle package");
    let sums = fetch_sums(&client, &sums_url)?;
    let expected = expected_digest(&sums, ASSET_NAME)?;
    // Explicit single-file override remains useful for local staging. Normal
    // releases use two assets because GitHub rejects one asset >= 2 GiB.
    let single = std::env::var("LEOWENYA_SUBTITLES_URL")
        .ok()
        .filter(|value| !value.trim().is_empty());
    let file = if let Some(archive_url) = single {
        runtimes::download_url(
            app,
            &client,
            PROGRESS_ID,
            "Subtitles",
            MAX_ARCHIVE_DOWNLOAD,
            &parent,
            &archive_url,
            ASSET_NAME,
        )?
    } else {
        let expected_parts = PART_NAMES
            .iter()
            .map(|name| expected_digest(&sums, name).map(|digest| (*name, digest)))
            .collect::<Result<Vec<_>>>()?;
        let mut parts = Vec::with_capacity(expected_parts.len());
        for (name, part_digest) in expected_parts {
            let url = format!("{RELEASE_BASE}/{name}");
            let part = runtimes::download_url(
                app,
                &client,
                PROGRESS_ID,
                "Subtitles",
                MAX_PART_DOWNLOAD,
                &parent,
                &url,
                name,
            )
            .with_context(|| format!("Could not download {name}"))?;
            progress(app, &format!("Verifying {name}"));
            let actual = sha256_file(part.path())?;
            runtimes::verify(&actual, &part_digest, name)?;
            parts.push(part);
        }
        let mut iter = parts.into_iter();
        let first = iter
            .next()
            .context("The subtitle release has no downloadable parts")?;
        progress(app, "Joining subtitle parts");
        append_parts(first, iter.collect())?
    };
    progress(app, "Verifying subtitle package");
    let actual = sha256_file(file.path())?;
    runtimes::verify(&actual, &expected, ASSET_NAME)?;
    ensure!(
        file.as_file().metadata()?.len() <= MAX_ARCHIVE_DOWNLOAD,
        "{ASSET_NAME} exceeds the download size limit"
    );
    progress(app, "Installing subtitles");
    let mods_dir = runtime.join("mods");
    let result = install_bundle(file.path(), &target, &mods_dir, VERSION);
    drop(file);
    result?;
    progress(app, "Subtitles installed");
    Ok(subtitles::status(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::FileOptions;

    fn bundle(path: &Path, entries: &[(&str, &[u8])]) {
        let mut writer = zip::ZipWriter::new(fs::File::create(path).unwrap());
        let options: FileOptions<'_, ()> = FileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(bytes).unwrap();
        }
        writer.finish().unwrap();
    }

    fn standard<'a>(marker: &'a [u8], plugin: &'a [u8]) -> [(&'a str, &'a [u8]); 5] {
        [
            ("_veyra_mod/subtitle-package.json", marker),
            ("_veyra_mod/overlay/gamesub_caption.asi", plugin),
            ("_veyra_mod/overlay/ViceHook.dll", b"bundled-host"),
            ("_veyra_mod/sidecar/feeder.py", b"print('feeder')"),
            ("_veyra_mod/GameSub/resources.json", b"{}"),
        ]
    }

    #[test]
    fn published_split_manifest_selects_each_part_and_the_assembled_bundle() {
        let sums = "\
902E57583750A4A2661DF1DAC5AF998FD8732D93A06C7304100942E8A2995EDE  Leowenya-Subtitles.zip.001
ECA3590475846C970A8E193F2F611E51C0691D6D3DD265B008DCC908157ACFF1  Leowenya-Subtitles.zip.002
E6568AC58370A1DE454CA5BB23FD5B920701845D4E73DD6721C22D86CFC3175C  Leowenya-Subtitles.zip
";
        for (name, digest) in [
            (PART_NAMES[0], "902E57583750A4A2661DF1DAC5AF998FD8732D93A06C7304100942E8A2995EDE"),
            (PART_NAMES[1], "ECA3590475846C970A8E193F2F611E51C0691D6D3DD265B008DCC908157ACFF1"),
            (ASSET_NAME, "E6568AC58370A1DE454CA5BB23FD5B920701845D4E73DD6721C22D86CFC3175C"),
        ] {
            assert_eq!(expected_digest(sums, name).unwrap(), digest);
        }
        assert!(expected_digest(&sums.replace(PART_NAMES[1], "wrong.zip.002"), PART_NAMES[1]).is_err());
        assert!(MAX_PART_DOWNLOAD < 2 * 1024 * 1024 * 1024);
    }

    #[test]
    fn parts_are_appended_in_order_into_the_first_temporary_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut first = NamedTempFile::new_in(dir.path()).unwrap();
        first.write_all(b"abc").unwrap();
        first.as_file_mut().sync_all().unwrap();
        let mut second = NamedTempFile::new_in(dir.path()).unwrap();
        second.write_all(b"def").unwrap();
        second.as_file_mut().sync_all().unwrap();
        let mut third = NamedTempFile::new_in(dir.path()).unwrap();
        third.write_all(b"ghi").unwrap();
        third.as_file_mut().sync_all().unwrap();
        let combined = append_parts(first, vec![second, third]).unwrap();
        assert_eq!(fs::read(combined.path()).unwrap(), b"abcdefghi");
        assert_eq!(sha256_file(combined.path()).unwrap(), "19CC02F26DF43CC571BC9ED7B0C4D29224A3EC229529221725EF76D021C8326F");
    }

    #[test]
    fn checksum_rows_select_the_bundle_and_reject_missing_or_duplicate_entries() {
        let digest = "E9C577CD01C344569855308F7AD741D83401AE21D8F21D4E5316CD2181E91982";
        let sums = format!(
            "402b7698aa15f543ca71370ce1a0c3c1bddb25e8a1b0f8fbeb289a07f9a695f5  Leowenya-Setup.exe\n{digest}  Leowenya-Subtitles.zip\n"
        );
        assert_eq!(expected_digest(&sums, ASSET_NAME).unwrap(), digest);
        assert!(expected_digest(&sums, "other.zip").is_err());
        assert!(expected_digest(&format!("{sums}{digest} *{ASSET_NAME}\n"), ASSET_NAME).is_err());
        assert!(expected_digest("abc  Leowenya-Subtitles.zip", ASSET_NAME).is_err());
    }

    #[test]
    fn fresh_install_stages_the_tree_and_both_overlay_files() {
        let temp = tempfile::tempdir().unwrap();
        let archive_path = temp.path().join("bundle.zip");
        let marker = format!(r#"{{"version":"{VERSION}"}}"#);
        bundle(&archive_path, &standard(marker.as_bytes(), b"new-plugin"));
        let target = temp.path().join("_veyra_mod");
        let mods = temp.path().join("mods");
        let backup = install_bundle(&archive_path, &target, &mods, VERSION).unwrap();
        assert!(backup.as_os_str().is_empty());
        assert_eq!(installed_version(&target).as_deref(), Some(VERSION));
        assert!(!update_available(Some(&target)));
        assert_eq!(
            fs::read(target.join("sidecar/feeder.py")).unwrap(),
            b"print('feeder')"
        );
        assert_eq!(
            fs::read(mods.join("gamesub_caption.asi")).unwrap(),
            b"new-plugin"
        );
        assert_eq!(
            fs::read(mods.join("ViceHook.dll")).unwrap(),
            b"bundled-host"
        );
        assert!(!temp.path().join("leowenya-subtitles-new").exists());
    }

    #[test]
    fn update_preserves_user_settings_and_a_parked_plugin_and_keeps_existing_host() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("_veyra_mod");
        let mods = temp.path().join("mods");
        fs::create_dir_all(target.join("sidecar")).unwrap();
        fs::create_dir_all(&mods).unwrap();
        fs::write(target.join("sidecar/feeder.py"), b"old").unwrap();
        fs::write(
            target.join("subtitle-settings.json"),
            b"{\"device\":\"loopback:21\"}",
        )
        .unwrap();
        fs::write(target.join("caption-offset.txt"), b"-0.03\n").unwrap();
        fs::write(mods.join("gamesub_caption.asi.disabled"), b"old-plugin").unwrap();
        fs::write(mods.join("ViceHook.dll"), b"newer-host").unwrap();
        let archive_path = temp.path().join("bundle.zip");
        let marker = format!(r#"{{"version":"{VERSION}"}}"#);
        bundle(
            &archive_path,
            &standard(marker.as_bytes(), b"updated-plugin"),
        );
        let backup = install_bundle(&archive_path, &target, &mods, VERSION).unwrap();
        assert!(backup.is_dir());
        assert_eq!(fs::read(backup.join("sidecar/feeder.py")).unwrap(), b"old");
        assert_eq!(
            fs::read(target.join("sidecar/feeder.py")).unwrap(),
            b"print('feeder')"
        );
        assert_eq!(
            fs::read(target.join("subtitle-settings.json")).unwrap(),
            b"{\"device\":\"loopback:21\"}"
        );
        assert_eq!(
            fs::read(target.join("caption-offset.txt")).unwrap(),
            b"-0.03\n"
        );
        assert!(!mods.join("gamesub_caption.asi").exists());
        assert_eq!(
            fs::read(mods.join("gamesub_caption.asi.disabled")).unwrap(),
            b"updated-plugin"
        );
        assert_eq!(fs::read(mods.join("ViceHook.dll")).unwrap(), b"newer-host");
    }

    #[test]
    fn bad_paths_or_versions_leave_the_installed_tree_untouched() {
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("_veyra_mod");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&target).unwrap();
        fs::write(target.join("marker"), b"keep").unwrap();
        let old = br#"{"version":"2.4.0"}"#;
        for entries in [
            vec![
                ("_veyra_mod/subtitle-package.json", old.as_slice()),
                (
                    "_veyra_mod/overlay/gamesub_caption.asi",
                    b"plugin".as_slice(),
                ),
                ("_veyra_mod/../escaped.txt", b"bad".as_slice()),
            ],
            standard(br#"{"version":"9.9.9"}"#, b"plugin").to_vec(),
        ] {
            let archive_path = temp.path().join("bad.zip");
            bundle(&archive_path, &entries);
            assert!(install_bundle(&archive_path, &target, &mods, VERSION).is_err());
            assert_eq!(fs::read(target.join("marker")).unwrap(), b"keep");
            assert!(!mods.join("gamesub_caption.asi").exists());
            assert!(!temp.path().join("escaped.txt").exists());
        }
        assert!(!update_available(None));
    }
}
