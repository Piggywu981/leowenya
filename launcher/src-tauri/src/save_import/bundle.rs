//! One-file portable save bundles for moving progress between Leowenya
//! installations. The archive is a bounded ZIP with a hash-verified manifest;
//! it is extracted to a fresh directory and then goes through the same
//! validated, backed-up install path as every other save import.

use super::*;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const FORMAT: &str = "leowenya-save-bundle";
const VERSION: u32 = 1;
const MANIFEST_NAME: &str = "leowenya-save-bundle.json";
const MAX_ARCHIVE_BYTES: u64 = 256 << 20;
const MAX_TOTAL_BYTES: u64 = 512 << 20;
const MAX_FILE_BYTES: u64 = 128 << 20;
const MAX_FILES: usize = 4096;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct BundleFile {
    /// Relative to the active saves directory, using forward slashes.
    path: String,
    size: u64,
    /// Whole Unix seconds; also used as the deterministic extracted mtime.
    modified: u64,
    sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct BundleManifest {
    format: String,
    version: u32,
    created_at: u64,
    created_by: String,
    slots: usize,
    files: Vec<BundleFile>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportedBundle {
    path: PathBuf,
    bytes: u64,
    files: usize,
    slots: usize,
    created_at: u64,
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).with_context(|| format!("Opening {}", path.display()))?;
    let mut hash = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
    }
    Ok(hex(hash.finalize().as_slice()))
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 15) as usize] as char);
    }
    out
}

fn safe_relative(name: &str) -> Result<PathBuf> {
    ensure!(!name.is_empty() && name.len() <= 1024, "Save bundle contains an invalid file path.");
    ensure!(!name.starts_with('/') && !name.contains('\\') && !name.contains(':') && !name.contains('\0'), "Save bundle contains an unsafe file path.");
    let mut out = PathBuf::new();
    for component in name.split('/') {
        ensure!(
            !component.is_empty()
                && component != "."
                && component != ".."
                && !component.ends_with([' ', '.'])
                && !component.chars().any(|ch| ch.is_control()),
            "Save bundle contains an unsafe file path."
        );
        let stem = component.split('.').next().unwrap_or(component).trim_end().to_ascii_uppercase();
        let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || (stem.len() == 4
                && (stem.starts_with("COM") || stem.starts_with("LPT"))
                && matches!(stem.as_bytes()[3], b'1'..=b'9'));
        ensure!(!reserved, "Save bundle contains a reserved file name.");
        out.push(component);
    }
    Ok(out)
}

/// Snapshot the plain active tree. Links/special entries are refused rather
/// than silently omitted, just as import/backup refuse them.
fn collect_files(saves: &Path) -> Result<Vec<BundleFile>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf, u64, u64)>) -> Result<()> {
        for entry in fs::read_dir(dir).with_context(|| format!("Reading {}", dir.display()))? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            if linked(&metadata) || !(metadata.is_file() || metadata.is_dir()) {
                bail!("Saves contain a link or special file that cannot be exported.");
            }
            let path = entry.path();
            if metadata.is_dir() {
                walk(root, &path, out)?;
            } else {
                let relative = path.strip_prefix(root)?;
                let parts: Vec<&str> = relative
                    .components()
                    .map(|part| part.as_os_str().to_str().context("A save path is not valid Unicode."))
                    .collect::<Result<_>>()?;
                let name = parts.join("/");
                safe_relative(&name)?;
                out.push((name, path, metadata.len(), metadata.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()));
            }
        }
        Ok(())
    }
    let mut found = Vec::new();
    walk(saves, saves, &mut found)?;
    found.sort_by(|a, b| a.0.cmp(&b.0));
    ensure!(!found.is_empty(), "There are no saves to export.");
    ensure!(found.len() <= MAX_FILES, "There are too many files in the saves folder to export.");
    let mut files = Vec::with_capacity(found.len());
    let mut total = 0u64;
    for (path, source, size, modified) in found {
        ensure!(size <= MAX_FILE_BYTES, "A save file is too large to export.");
        total = total.saturating_add(size);
        ensure!(total <= MAX_TOTAL_BYTES, "The saves are too large to export.");
        files.push(BundleFile {
            sha256: sha256_file(&source)?,
            path,
            size,
            modified,
        });
    }
    Ok(files)
}

/// Write a single portable bundle atomically into the chosen destination.
pub(super) fn export_bundle(data_dir: &Path, target: &Path) -> Result<ExportedBundle> {
    let title = crate::config::data_dir(data_dir)?.join(TITLE);
    let active = title.join("saves");
    ensure!(regular_directory(&active)?, "There are no saves to export.");
    let inventory_before = inventory(&active);
    ensure!(!inventory_before.slots.is_empty(), "There are no readable story saves to export.");
    let files = collect_files(&active)?;
    let created_at = now_seconds();
    let manifest = BundleManifest {
        format: FORMAT.into(),
        version: VERSION,
        created_at,
        created_by: format!("Leowenya {}", env!("CARGO_PKG_VERSION")),
        slots: inventory_before.slots.len(),
        files,
    };
    let parent = target.parent().filter(|path| !path.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    ensure!(parent.is_dir(), "Choose a folder that exists for the save bundle.");
    ensure!(target.file_name().is_some(), "Choose a file name for the save bundle.");
    // The temporary archive must never become part of the active tree.
    let active_canonical = fs::canonicalize(&active).ok();
    let parent_canonical = fs::canonicalize(parent).ok();
    ensure!(
        !matches!((&active_canonical, &parent_canonical), (Some(active), Some(parent)) if parent.starts_with(active)),
        "Choose a folder outside the active saves for the bundle."
    );

    let temporary = tempfile::Builder::new().prefix(".leowenya-save-export-").tempfile_in(parent)?;
    let mut writer = ZipWriter::new(temporary.reopen()?);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);
    writer.start_file(MANIFEST_NAME, options)?;
    serde_json::to_writer(&mut writer, &manifest).context("Writing bundle manifest")?;

    for item in &manifest.files {
        let source = active.join(safe_relative(&item.path)?);
        let metadata = fs::metadata(&source).with_context(|| format!("Reading {}", source.display()))?;
        let modified = metadata.modified()?.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        ensure!(
            metadata.is_file() && metadata.len() == item.size && modified == item.modified,
            "Saves changed while exporting. Close the game and try again."
        );
        writer.start_file(format!("saves/{}", item.path), options)?;
        let mut input = File::open(&source)?;
        let mut hash = Sha256::new();
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let count = input.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
            writer.write_all(&buffer[..count])?;
        }
        ensure!(hex(hash.finalize().as_slice()) == item.sha256, "A save changed while exporting. Close the game and try again.");
    }
    let mut finished = writer.finish()?;
    finished.flush()?;
    finished.sync_all()?;
    drop(finished);
    ensure!(target.file_name().is_some(), "Choose a file name for the save bundle.");
    ensure!(!target.is_dir(), "Choose a file name, not a folder.");
    temporary.persist(target).map_err(|error| anyhow::anyhow!("Saving the bundle: {}", error.error))?;

    let exported = fs::metadata(target)?;
    ensure!(exported.len() <= MAX_ARCHIVE_BYTES, "The save bundle is unexpectedly large.");
    // The active tree is expected to be quiet because Play/updates are
    // blocked by the command guard; this catches an external writer too.
    let inventory_after = inventory(&active);
    ensure!(
        inventory_after.slots.len() == manifest.slots && collect_files(&active)? == manifest.files,
        "Saves changed while exporting. Close the game and try again."
    );
    Ok(ExportedBundle {
        path: target.to_owned(),
        bytes: exported.len(),
        files: manifest.files.len(),
        slots: manifest.slots,
        created_at,
    })
}

struct Extracted {
    _temp: tempfile::TempDir,
    saves: PathBuf,
    archive_sha256: String,
}

fn extract_bundle(archive_path: &Path) -> Result<Extracted> {
    let metadata = fs::metadata(archive_path).with_context(|| format!("Reading save bundle {}", archive_path.display()))?;
    ensure!(metadata.is_file(), "Choose a Leowenya save bundle file.");
    ensure!(metadata.len() > 0 && metadata.len() <= MAX_ARCHIVE_BYTES, "This is not a supported Leowenya save bundle.");
    let archive_sha256 = sha256_file(archive_path)?;
    let mut archive = ZipArchive::new(File::open(archive_path)?).context("This is not a valid Leowenya save bundle.")?;
    ensure!(archive.len() <= MAX_FILES + 1, "This save bundle contains too many entries.");
    let mut manifest_index = None;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).context("Reading save bundle entry")?;
        if entry.name() == MANIFEST_NAME {
            ensure!(manifest_index.is_none(), "Save bundle has more than one manifest.");
            manifest_index = Some(index);
        }
    }
    let manifest_index = manifest_index.context("This ZIP is not a Leowenya save bundle.")?;
    let manifest_entry = archive.by_index(manifest_index)?;
    ensure!(manifest_entry.size() <= 1024 * 1024, "Save bundle manifest is too large.");
    let mut manifest_bytes = Vec::new();
    manifest_entry.take(1024 * 1024 + 1).read_to_end(&mut manifest_bytes)?;
    ensure!(manifest_bytes.len() <= 1024 * 1024, "Save bundle manifest is too large.");
    let manifest: BundleManifest = serde_json::from_slice(&manifest_bytes).context("This save bundle has an invalid manifest.")?;
    ensure!(manifest.format == FORMAT && manifest.version == VERSION, "This save bundle version is not supported.");
    ensure!(!manifest.files.is_empty() && manifest.files.len() <= MAX_FILES, "This save bundle contains no save files.");

    let mut expected = BTreeMap::new();
    let mut seen = HashSet::new();
    let mut declared_total = 0u64;
    for file in &manifest.files {
        let relative = safe_relative(&file.path)?;
        ensure!(relative.is_relative() && !relative.as_os_str().is_empty(), "Save bundle contains an unsafe file path.");
        ensure!(file.size <= MAX_FILE_BYTES, "A save file in this bundle is too large.");
        ensure!(file.sha256.len() == 64 && file.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()), "Save bundle contains an invalid checksum.");
        declared_total = declared_total.saturating_add(file.size);
        ensure!(declared_total <= MAX_TOTAL_BYTES, "The save bundle expands beyond the supported size.");
        ensure!(seen.insert(file.path.to_ascii_lowercase()), "Save bundle contains duplicate file names.");
        expected.insert(file.path.as_str(), file);
    }

    let temp = tempfile::tempdir().context("Creating a staging folder for the save bundle")?;
    let saves = temp.path().join("saves");
    fs::create_dir(&saves)?;
    let mut payload_entries = 0usize;
    let mut actual_total = 0u64;
    for index in 0..archive.len() {
        if index == manifest_index {
            continue;
        }
        let entry = archive.by_index(index)?;
        let raw = entry.name().to_owned();
        let relative_name = raw.strip_prefix("saves/").context("This save bundle contains an unexpected entry.")?;
        let file = expected.get(relative_name).context("This save bundle contains an undeclared file.")?.to_owned();
        payload_entries += 1;
        let destination = saves.join(safe_relative(relative_name)?);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut output = fs::OpenOptions::new().create_new(true).write(true).open(&destination)?;
        let mut limited = entry.take(file.size.saturating_add(1));
        let mut hash = Sha256::new();
        let mut read_total = 0u64;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let count = limited.read(&mut buffer).context("The save bundle is damaged or unsupported.")?;
            if count == 0 {
                break;
            }
            read_total = read_total.saturating_add(count as u64);
            ensure!(read_total <= file.size && read_total <= MAX_FILE_BYTES, "A save file in this bundle is larger than declared.");
            actual_total = actual_total.saturating_add(count as u64);
            ensure!(actual_total <= MAX_TOTAL_BYTES, "The save bundle expands beyond the supported size.");
            hash.update(&buffer[..count]);
            output.write_all(&buffer[..count])?;
        }
        ensure!(read_total == file.size, "The save bundle is incomplete.");
        ensure!(hex(hash.finalize().as_slice()) == file.sha256.to_ascii_lowercase(), "A save in this bundle failed its integrity check.");
        output.sync_all()?;
        output.set_modified(UNIX_EPOCH + Duration::from_secs(file.modified))?;
    }
    ensure!(payload_entries == manifest.files.len(), "The save bundle is missing save files.");
    validate_staged_saves(&saves)?;
    Ok(Extracted { _temp: temp, saves, archive_sha256 })
}

pub(super) fn preview_bundle(data_dir: &Path, archive_path: &Path) -> Result<ImportPreview> {
    let active = crate::config::data_dir(data_dir)?.join(TITLE).join("saves");
    regular_directory(&active)?;
    let extracted = extract_bundle(archive_path)?;
    let incoming = inventory(&extracted.saves);
    ensure!(!incoming.slots.is_empty(), "This save bundle has no readable story saves.");
    let mut preview = comparison(archive_path, data_dir, &incoming, &inventory(&active))?;
    preview.archive_sha256 = Some(extracted.archive_sha256);
    Ok(preview)
}

pub(super) fn import_bundle(confirmed: &ImportPreview) -> Result<Imported> {
    ensure!(confirmed.archive_sha256.is_some(), "Choose a save bundle again.");
    let archive_path = &confirmed.source;
    let data_dir = &confirmed.data_dir;
    let title = crate::config::data_dir(data_dir)?.join(TITLE);
    let active = title.join("saves");
    regular_directory(&active)?;
    let extracted = extract_bundle(archive_path)?;
    ensure!(confirmed.archive_sha256.as_deref() == Some(extracted.archive_sha256.as_str()), "The save bundle changed. Review it again.");
    let incoming_from_archive = inventory(&extracted.saves);
    let current = inventory(&active);
    let mut actual = comparison(archive_path, data_dir, &incoming_from_archive, &current)?;
    actual.archive_sha256 = Some(extracted.archive_sha256.clone());
    ensure!(*confirmed == actual, "Saves changed. Review the import again.");

    fs::create_dir_all(&title)?;
    let staging = tempfile::tempdir_in(&title)?;
    let staged = staging.path().join("saves");
    let files = copy_tree(&extracted.saves, &staged).context("Copying the saves from the bundle")?;
    validate_staged_saves(&staged)?;
    let incoming = inventory(&staged);
    ensure!(!incoming.slots.is_empty(), "This save bundle has no readable story saves.");
    keep_other_slots(&current, &active, &incoming, &staged)?;
    let label = archive_path.file_name().and_then(|name| name.to_str()).unwrap_or("save bundle").to_owned();
    let backup = backup::install(&staged, &title, Reason::Bundle(label))?;
    clear_launch_slot(&title)?;
    let note = backup.as_ref().map_or_else(String::new, |backup| {
        format!(" Your previous Leowenya saves were kept in {}.", backup.path.display())
    });
    Ok(Imported {
        slots: incoming.slots.len(),
        files,
        backup_id: backup.map(|backup| backup.id),
        message: format!("Imported {files} save files from the bundle.{note}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = "saves/0009000000000001/00000000-0000-0000-0000-00007952987a";

    fn write(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn write_version(game: &Path, name: &str, blobs: &[&str]) -> PathBuf {
        let dir = save_layout::container_dir(game, name).join("v1");
        write(&dir.join("manifest"), &save_layout::manifest(name, "", blobs));
        write(&dir.join("blobs"), &(blobs.len() as u32).to_le_bytes());
        for (index, blob) in blobs.iter().enumerate() {
            write(&dir.join(index.to_string()), blob.as_bytes());
        }
        dir
    }

    #[test]
    fn a_bundle_round_trips_all_slots_and_merges_with_other_destination_saves() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source-device");
        let destination = temp.path().join("destination-device");
        let source_game = source.join(TITLE).join(GAME);
        let destination_game = destination.join(TITLE).join(GAME);
        write_version(&source_game, "SARC0001", &["new first"]);
        write_version(&source_game, "SARC0002", &["second"]);
        write(&source_game.join("Player/keep"), b"profile from source");
        write_version(&destination_game, "SARC0001", &["old first"]);
        write_version(&destination_game, "SARC0003", &["destination only"]);
        write(&destination_game.join("Player/keep"), b"destination profile");
        write_launch_slot(&destination.join(TITLE), Some("SARC0003")).unwrap();

        let archive = temp.path().join("portable.leosave");
        let exported = export_bundle(&source, &archive).unwrap();
        assert_eq!((exported.slots, exported.files), (2, 7));
        assert_eq!(exported.bytes, fs::metadata(&archive).unwrap().len());
        let source_before = collect_files(&source.join(TITLE).join("saves")).unwrap();

        // Preview is read-only on the destination and carries file identity.
        let preview = preview_bundle(&destination, &archive).unwrap();
        assert_eq!(preview.slots, 2);
        assert_eq!(preview.replaced_slots.iter().map(|slot| slot.name.as_str()).collect::<Vec<_>>(), ["SARC0001"]);
        assert_eq!(preview.archive_sha256.as_deref().map(str::len), Some(64));
        assert!(selected_launch_slot(&destination).is_some());
        assert_eq!(fs::read(save_layout::container_dir(&destination_game, "SARC0001").join("v1/0")).unwrap(), b"old first");

        let imported = import_bundle(&preview).unwrap();
        assert_eq!((imported.slots, imported.files), (2, 7));
        let destination_saves = destination.join(TITLE).join("saves");
        let merged = playable(&destination_saves);
        assert_eq!(merged.slots.len(), 3);
        assert!(merged.slots.keys().any(|slot| slot.name == "SARC0001"));
        assert!(merged.slots.keys().any(|slot| slot.name == "SARC0002"));
        assert!(merged.slots.keys().any(|slot| slot.name == "SARC0003"));
        for (name, expected) in [("SARC0001", b"new first".as_slice()), ("SARC0002", b"second"), ("SARC0003", b"destination only")] {
            assert_eq!(fs::read(save_layout::container_dir(&destination_game, name).join("v1/0")).unwrap(), expected, "{name}");
        }
        assert_eq!(fs::read(destination_game.join("Player/keep")).unwrap(), b"profile from source");
        assert_eq!(selected_launch_slot(&destination), None, "the old launch hint cannot point at a replaced save");
        let previous = backup::lookup(&destination.join(TITLE), imported.backup_id.as_deref().unwrap()).unwrap();
        assert_eq!(previous.reason, "Before import from portable.leosave");
        let saved = playable(&previous.path);
        assert_eq!(saved.slots.len(), 2);
        assert_eq!(fs::read(save_layout::container_dir(&previous.path.join("0009000000000001/00000000-0000-0000-0000-00007952987a"), "SARC0001").join("v1/0")).unwrap(), b"old first");
        assert_eq!(collect_files(&source.join(TITLE).join("saves")).unwrap(), source_before, "export never changes its source");
    }

    #[test]
    fn import_refuses_destination_changes_and_a_swapped_archive() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let destination = temp.path().join("destination");
        let source_game = source.join(TITLE).join(GAME);
        let destination_game = destination.join(TITLE).join(GAME);
        write_version(&source_game, "SARC0001", &["incoming"]);
        write_version(&destination_game, "SARC0001", &["original"]);
        let archive = temp.path().join("switch.leosave");
        export_bundle(&source, &archive).unwrap();

        let preview = preview_bundle(&destination, &archive).unwrap();
        write(&save_layout::container_dir(&destination_game, "SARC0001").join("v1/0"), b"changed locally");
        let error = import_bundle(&preview).unwrap_err();
        assert!(error.to_string().contains("Saves changed"), "{error}");
        assert_eq!(fs::read(save_layout::container_dir(&destination_game, "SARC0001").join("v1/0")).unwrap(), b"changed locally");

        let preview = preview_bundle(&destination, &archive).unwrap();
        let mut bytes = fs::read(&archive).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0x5a;
        fs::write(&archive, bytes).unwrap();
        assert!(import_bundle(&preview).is_err());
        assert_eq!(fs::read(save_layout::container_dir(&destination_game, "SARC0001").join("v1/0")).unwrap(), b"changed locally");
    }

    #[test]
    fn bundle_rejects_traversal_entries_and_unrelated_archives() {
        let temp = tempfile::tempdir().unwrap();
        let archive = temp.path().join("evil.leosave");
        let manifest = BundleManifest {
            format: FORMAT.into(),
            version: VERSION,
            created_at: now_seconds(),
            created_by: "test".into(),
            slots: 1,
            files: vec![BundleFile {
                path: "../escaped.txt".into(),
                size: 3,
                modified: 1,
                sha256: hex(Sha256::digest(b"bad").as_slice()),
            }],
        };
        let mut writer = ZipWriter::new(File::create(&archive).unwrap());
        let options = SimpleFileOptions::default();
        writer.start_file(MANIFEST_NAME, options).unwrap();
        serde_json::to_writer(&mut writer, &manifest).unwrap();
        writer.start_file("saves/../escaped.txt", options).unwrap();
        writer.write_all(b"bad").unwrap();
        writer.finish().unwrap();
        let error = extract_bundle(&archive).err().expect("traversal must fail");
        assert!(error.to_string().contains("unsafe file path"), "{error}");
        assert!(!temp.path().join("escaped.txt").exists());

        let unrelated = temp.path().join("unrelated.zip");
        let mut writer = ZipWriter::new(File::create(&unrelated).unwrap());
        writer.start_file("readme.txt", options).unwrap();
        writer.write_all(b"not a save bundle").unwrap();
        writer.finish().unwrap();
        assert!(extract_bundle(&unrelated).is_err());
        assert!(preview_bundle(&temp.path().join("empty-destination"), &unrelated).is_err());
    }
}
