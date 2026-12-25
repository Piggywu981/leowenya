//! Import a whole save tree on the destination volume. Only the final two
//! renames touch active saves. A failed second rename rolls the first one back.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

use anyhow::{Context, Result, bail, ensure};

// Share the runtime's read-only layout parser. Discovery cannot prune saves.
#[allow(dead_code)]
#[path = "../../../crates/leowenya-hle/src/modules/xgamesave/layout.rs"]
pub(crate) mod save_layout;

pub(crate) const TITLE: &str = "7952987A";

// The game shows only the saves of its own profile and configuration.
const PROFILE: &str = "0009000000000001";
const CONFIGURATION: &str = "00000000-0000-0000-0000-00007952987a";
// It copies this one over at its start while its own configuration is empty.
const OLD_CONFIGURATION: &str = "00000000-0000-0000-0000-000000000000";

use save_layout::linked;
use serde::{Deserialize, Serialize};

mod backup;
mod bundle;
pub(crate) mod commands;
pub(crate) use backup::before_update;

const IMPORT_BUSY: &str = "Stop the current operation before importing saves.";
const SAVE_BUSY: &str = "Stop the current operation before changing saves.";
const NOT_EMPTY: &str = "The data folder in use already has saves. Nothing was imported.";

enum Reason {
    Manual,
    Import(String),
    Bundle(String),
    Restore,
    Update(String),
    Slot,
}

impl Reason {
    fn description(&self) -> String {
        match self {
            Self::Manual => "Manual backup".into(),
            Self::Import(source) | Self::Bundle(source) => format!("Before import from {source}"),
            Self::Restore => "Before restore".into(),
            Self::Update(version) => format!("Before update to v{version}"),
            Self::Slot => "Before launching a save slot".into(),
        }
    }

    fn collision(&self) -> &'static str {
        match self {
            Self::Import(_) | Self::Bundle(_) => "Backup already exists. Please retry the import.",
            _ => "Backup already exists. Please retry.",
        }
    }
}

pub(crate) fn plain_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !linked(&m))
}

fn data_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_file() && !linked(&m) && m.len() > 0)
}

// Discovery is best effort. Import separately requires every entry to copy.
fn entries(dir: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(dir).into_iter().flatten().flatten()
}

fn modified_seconds(path: &Path) -> Option<u64> {
    fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

#[derive(Debug)]
struct Story {
    name: String,
    newest: Option<u64>,
    label: Option<String>,
    version: Option<PathBuf>,
    details: SaveSlotDetails,
}

/// Read-only metadata from the plaintext ASAV v2 story header. The game's load
/// menu uses the packed word at +0x154, not the nearby float or its own label:
/// bits 31..25 overall completion and 24..18 story completion, each stored as
/// round(percent * 1.27), clamped at 127. Bits 15..8 select the localized
/// mission/checkpoint name shown by the menu. The header label is the game's
/// own localized text for that node, with an autosave prefix when applicable.
const SAVE_HEADER_LEN: usize = 0x170;
const SAVE_TIME: usize = 0x20;
const SAVE_LABEL: usize = 0x28;
const SAVE_LABEL_LEN: usize = 0x100;
const SAVE_MENU_WORD: usize = 0x154;

#[derive(Debug)]
struct StoryHeader {
    saved_at: Option<u64>,
    label: Option<String>,
    node_name: Option<String>,
    autosave: bool,
    story_progress: u8,
    overall_progress: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveSlotDetails {
    /// Storage slot id such as `SARC0015`.
    slot: String,
    /// The game's own saved time, when the readable header supplies one.
    saved_at: Option<u64>,
    /// Localized checkpoint/mission name without an autosave prefix.
    node_name: Option<String>,
    autosave: bool,
    /// Percentages decoded like the in-game load menu. Absent on opaque or
    /// older saves whose header this read-only view does not understand.
    story_progress: Option<u8>,
    overall_progress: Option<u8>,
}

/// Where the Saves page should read the slots it offers to launch. Backup ids
/// and data folders come from discovery; every choice is validated again here,
/// and `slot` is matched against the actual readable story saves, never joined
/// into a path.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SlotSource {
    Current,
    Backup { id: String },
    Folder {
        #[serde(rename = "dataDir")]
        data_dir: PathBuf,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivatedSlot {
    /// Complete previous save tree, including all slots not chosen.
    backup_id: Option<String>,
    slot: String,
}

fn split_story_label(label: &str) -> (String, bool) {
    let label = label.trim();
    for (open, close) in [('(', ')'), ('（', '）')] {
        if let Some(inner) = label.strip_prefix(open) {
            if let Some(end) = inner.find(close) {
                let prefix = &inner[..end];
                let rest = inner[end + close.len_utf8()..].trim();
                if !rest.is_empty() && prefix.chars().count() <= 24 {
                    return (rest.to_owned(), true);
                }
            }
        }
    }
    (label.to_owned(), false)
}

fn parse_story_header(header: &[u8]) -> Option<StoryHeader> {
    if header.len() < SAVE_HEADER_LEN || &header[0..4] != b"ASAV" {
        return None;
    }
    let version = u32::from_le_bytes(header[4..8].try_into().ok()?);
    let kind = u32::from_le_bytes(header[8..12].try_into().ok()?);
    if version != 2 || kind != 1 {
        return None;
    }
    let time = u64::from_le_bytes(header[SAVE_TIME..SAVE_TIME + 8].try_into().ok()?);
    let mut units = Vec::new();
    for pair in header[SAVE_LABEL..SAVE_LABEL + SAVE_LABEL_LEN].chunks_exact(2) {
        let unit = u16::from_le_bytes([pair[0], pair[1]]);
        if unit == 0 {
            break;
        }
        units.push(unit);
    }
    let raw_label = String::from_utf16_lossy(&units).trim().to_owned();
    let (node, autosave) = split_story_label(&raw_label);
    let menu = u32::from_le_bytes(header[SAVE_MENU_WORD..SAVE_MENU_WORD + 4].try_into().ok()?);
    let decode_progress = |ticks: u32| ((ticks as f64 / 1.27).round() as u8).min(100);
    Some(StoryHeader {
        saved_at: (time != 0).then_some(time),
        label: (!raw_label.is_empty()).then_some(raw_label),
        node_name: (!node.is_empty()).then_some(node),
        autosave,
        story_progress: decode_progress((menu >> 18) & 0x7f),
        overall_progress: decode_progress((menu >> 25) & 0x7f),
    })
}

fn story_header(path: &Path) -> Option<StoryHeader> {
    let mut header = [0u8; SAVE_HEADER_LEN];
    fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    parse_story_header(&header)
}

/// Use the runtime's readable version and display name, without migration or cleanup.
fn story(slot: &fs::DirEntry) -> Option<Story> {
    let file = slot.file_name();
    let name = file.to_str()?;
    if !name.starts_with("SARC") || name.contains('.') || !plain_dir(&slot.path()) {
        return None;
    }
    if !name.contains('~') {
        let legacy = save_layout::legacy_name(name)?;
        let versioned = save_layout::container_dir(slot.path().parent()?, &legacy);
        if versioned.try_exists().ok()? {
            // A committed or torn version takes precedence over the legacy folder.
            if !plain_dir(&versioned) {
                return None;
            }
            for child in fs::read_dir(&versioned).ok()? {
                if save_layout::version_number(child.ok()?.file_name().to_str()?).is_some() {
                    return None;
                }
            }
        }
        let contents = save_layout::legacy_contents(&slot.path()).ok()?;
        let newest = contents
            .blobs
            .into_iter()
            .filter(|(_, _, size)| *size > 0)
            .map(|(_, path, _)| modified_seconds(&path))
            .max()?;
        return Some(Story {
            details: SaveSlotDetails {
                slot: legacy.clone(),
                saved_at: newest,
                node_name: None,
                autosave: false,
                story_progress: None,
                overall_progress: None,
            },
            name: legacy,
            newest,
            label: contents.display,
            version: None,
        });
    }

    let (path, manifest) = current_version(&slot.path()).ok()??;
    if manifest.blobs.is_empty() || !data_file(&path.join("0")) {
        return None;
    }
    let file_time = modified_seconds(&path.join(save_layout::MANIFEST));
    let header = story_header(&path.join("0"));
    let saved_at = header
        .as_ref()
        .and_then(|value| value.saved_at)
        .or(file_time);
    let label = header
        .as_ref()
        .and_then(|value| value.label.clone())
        .or_else(|| Some(manifest.display.clone()));
    let details = SaveSlotDetails {
        slot: manifest.name.clone(),
        saved_at,
        node_name: header.as_ref().and_then(|value| value.node_name.clone()),
        autosave: header.as_ref().is_some_and(|value| value.autosave),
        story_progress: header.as_ref().map(|value| value.story_progress),
        overall_progress: header.as_ref().map(|value| value.overall_progress),
    };
    Some(Story {
        name: manifest.name,
        newest: saved_at,
        label,
        version: Some(path),
        details,
    })
}

/// Read-only counterpart of xgamesave::current. A first write may have only
/// a staged version. Once a version number is occupied, one must be readable.
fn current_version(dir: &Path) -> io::Result<Option<(PathBuf, save_layout::Manifest)>> {
    let mut versions = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if let Some(n) = save_layout::version_number(&entry.file_name().to_string_lossy()) {
            versions.push((n, entry.path()));
        }
    }
    if versions.is_empty() {
        return Ok(None);
    }
    versions.sort_unstable_by_key(|(n, _)| std::cmp::Reverse(*n));
    for (_, path) in versions {
        // A torn version permits fallback. A read error stops recovery.
        if let Some(manifest) = save_layout::complete_manifest(&path)? {
            return Ok(Some((path, manifest)));
        }
    }
    Err(io::Error::new(
        io::ErrorKind::InvalidData,
        "no complete committed save version",
    ))
}

// A slot name is only unique within its profile and title. Keep these separate
// from storage names (legacy and versioned directories can denote the same slot).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    profile: String,
    title: String,
    name: String,
}

#[derive(Debug, Default)]
struct Inventory {
    slots: BTreeMap<Slot, SlotStorage>,
    newest: Option<u64>,
    label: Option<String>,
    details: Vec<SaveSlotDetails>,
}

#[derive(Debug)]
struct SlotStorage {
    root: PathBuf,
    version: Option<PathBuf>,
}

fn inventory(saves: &Path) -> Inventory {
    let mut result = Inventory::default();
    if !plain_dir(saves) {
        return result;
    }
    for profile in entries(saves).filter(|e| plain_dir(&e.path())) {
        for title in entries(&profile.path()).filter(|e| plain_dir(&e.path())) {
            add_slots(&title.path(), &mut result);
        }
    }
    result
}

fn add_slots(title: &Path, result: &mut Inventory) {
    let name = |dir: Option<&Path>| {
        let name = dir.and_then(Path::file_name).unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    for entry in entries(title) {
        let Some(story) = story(&entry) else { continue };
        if story.newest > result.newest {
            result.newest = story.newest;
            result.label = story.label.filter(|s| !s.trim().is_empty());
        } else if story.newest == result.newest {
            // Don't guess which of two equally recent slots to label.
            result.label = None;
        }
        result.details.push(story.details);
        result.slots.insert(
            Slot {
                profile: name(title.parent()),
                title: name(Some(title)),
                name: story.name,
            },
            SlotStorage {
                root: entry.path(),
                version: story.version,
            },
        );
    }
}

/// The configuration folder whose story slots the game currently exposes.
fn shown_title(saves: &Path) -> Option<PathBuf> {
    let profile = saves.join(PROFILE);
    let mut title = profile.join(CONFIGURATION);
    if entries(&title).next().is_none() {
        title = profile.join(OLD_CONFIGURATION);
    }
    if [saves, &profile, &title].into_iter().all(plain_dir) {
        Some(title)
    } else {
        None
    }
}

/// The part of the inventory that the game shows.
fn playable(saves: &Path) -> Inventory {
    let mut result = Inventory::default();
    if let Some(title) = shown_title(saves) {
        add_slots(&title, &mut result);
    }
    result
}

fn sort_details(found: &mut Inventory) {
    // Newest first mirrors the load menu, regardless of SARC storage number.
    found.details.sort_by(|a, b| {
        b.saved_at
            .cmp(&a.saved_at)
            .then_with(|| a.slot.cmp(&b.slot))
    });
}

/// Slots the game shows, their newest date, and the number of other slots.
pub(crate) fn shown_slots(saves: &Path) -> (usize, u64, usize) {
    let shown = playable(saves);
    let slots = shown.slots.len();
    let others = story_slots(saves).0.saturating_sub(slots);
    (slots, shown.newest.unwrap_or_default(), others)
}

pub(crate) fn story_slots(saves: &Path) -> (usize, u64) {
    let found = inventory(saves);
    (found.slots.len(), found.newest.unwrap_or_default())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentSaves {
    data_dir: PathBuf,
    path: PathBuf,
    slots: usize,
    other_profiles: usize,
    newest: Option<u64>,
    label: Option<String>,
    slot_details: Vec<SaveSlotDetails>,
}

fn current_saves(data_dir: &Path) -> Result<CurrentSaves> {
    let data_dir = crate::config::data_dir(data_dir)?;
    let path = data_dir.join(TITLE).join("saves");
    if regular_directory(&path)? {
        fs::read_dir(&path).with_context(|| format!("Reading {}", path.display()))?;
    }
    let mut found = playable(&path);
    sort_details(&mut found);
    Ok(CurrentSaves {
        data_dir,
        slots: found.slots.len(),
        other_profiles: shown_slots(&path).2,
        path,
        newest: found.newest,
        label: found.label,
        slot_details: found.details,
    })
}

/// Resolve a slot source without accepting a caller-supplied filesystem path
/// to an individual save. Folders are data roots from save discovery; backup
/// ids and slot names are checked against on-disk records before use.
fn slot_source_root(data_dir: &Path, source: &SlotSource) -> Result<PathBuf> {
    let title = crate::config::data_dir(data_dir)?.join(TITLE);
    match source {
        SlotSource::Current => {
            let saves = title.join("saves");
            ensure!(regular_directory(&saves)?, "No saves at {}", saves.display());
            Ok(saves)
        }
        SlotSource::Backup { id } => Ok(backup::lookup(&title, id)?.path),
        SlotSource::Folder { data_dir } => {
            let saves = crate::config::data_dir(data_dir)?.join(TITLE).join("saves");
            ensure!(regular_directory(&saves)?, "No saves at {}", saves.display());
            Ok(saves)
        }
    }
}

fn source_slot_details(data_dir: &Path, source: &SlotSource) -> Result<Vec<SaveSlotDetails>> {
    let root = slot_source_root(data_dir, source)?;
    Ok(slot_details(&root))
}

/// Readable story slots (newest first) at a saves root. Used by save-folder
/// discovery so every discovered folder can render its cards immediately.
pub(crate) fn slot_details(saves: &Path) -> Vec<SaveSlotDetails> {
    let mut found = playable(saves);
    sort_details(&mut found);
    found.details
}

/// Put the chosen story slot into the active save set while retaining every
/// other slot and non-story configuration. The runtime receives a one-run
/// launch-slot hint so the game starts this progress without hiding the other
/// saves from the launcher or removing them from disk. The previous complete
/// tree is always backed up first, using the same staged install and rollback
/// path as restore/import.
fn activate_slot(data_dir: &Path, source: &SlotSource, slot: &str) -> Result<ActivatedSlot> {
    ensure!(!slot.is_empty(), "Choose a story save slot first.");
    let data_dir = crate::config::data_dir(data_dir)?;
    let title = data_dir.join(TITLE);
    let active = title.join("saves");
    ensure!(regular_directory(&active)?, "No saves at {}", active.display());
    let source_root = slot_source_root(&data_dir, source)?;
    let source_inventory = playable(&source_root);
    let (_, storage) = source_inventory
        .slots
        .iter()
        .find(|(key, _)| key.name == slot)
        .with_context(|| format!("Save slot {slot} is no longer available in the selected save set."))?;
    let source_slot = &storage.root;
    ensure!(plain_dir(source_slot), "Save slot {} is not a plain folder.", source_slot.display());
    let active_before = playable(&active);

    let staging = tempfile::tempdir_in(&title)?;
    let staged = staging.path().join("saves");
    copy_tree(&active, &staged).context("Copying the current save configuration")?;
    let staged_title = shown_title(&staged).context("The current saves have no readable game configuration.")?;
    let staged_before = playable(&staged);
    for (key, old) in staged_before.slots.iter().filter(|(key, _)| key.name == slot) {
        ensure!(old.root.starts_with(&staged_title), "Unexpected save slot location for {}", key.name);
        fs::remove_dir_all(&old.root)
            .with_context(|| format!("Replacing {}", old.root.display()))?;
    }
    let file = source_slot
        .file_name()
        .context("The selected save slot has no storage name.")?;
    copy_tree(source_slot, &staged_title.join(file))
        .with_context(|| format!("Copying save slot {slot}"))?;
    validate_staged_saves(&staged)?;
    let staged_inventory = playable(&staged);
    ensure!(
        staged_inventory.slots.keys().any(|key| key.name == slot),
        "The selected save slot could not be prepared for launch."
    );
    ensure!(
        active_before
            .slots
            .keys()
            .filter(|key| key.name != slot)
            .all(|key| staged_inventory.slots.contains_key(key)),
        "The other save slots were not preserved while preparing the selected slot."
    );
    let backup = backup::install(&staged, &title, Reason::Slot)?;
    write_launch_slot(&title, Some(slot))?;
    Ok(ActivatedSlot {
        backup_id: backup.map(|entry| entry.id),
        slot: slot.to_owned(),
    })
}

const LAUNCH_SLOT_FILE: &str = "launch-slot";

fn valid_launch_slot(slot: &str) -> bool {
    slot.starts_with("SARC") && slot.len() <= 64 && slot.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Persist which story slot normal Play should start. This is launcher state,
/// outside the save tree, and never changes save manifests or their bytes.
fn write_launch_slot(title: &Path, slot: Option<&str>) -> Result<()> {
    let path = title.join(LAUNCH_SLOT_FILE);
    match slot {
        Some(slot) => {
            ensure!(valid_launch_slot(slot), "Invalid launch save slot");
            let temporary = title.join(format!(".launch-slot-{}", std::process::id()));
            fs::write(&temporary, format!("{slot}\n"))
                .with_context(|| format!("Writing {}", temporary.display()))?;
            if let Err(error) = fs::rename(&temporary, &path) {
                let _ = fs::remove_file(&temporary);
                return Err(error).with_context(|| format!("Installing {}", path.display()));
            }
            Ok(())
        }
        None => match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error).with_context(|| format!("Removing {}", path.display())),
        },
    }
}

fn clear_launch_slot(title: &Path) -> Result<()> {
    write_launch_slot(title, None)
}

/// The selected story slot for the next Play launch, if the launcher state is
/// present and valid. Missing or stale state means a normal unfiltered start.
pub(crate) fn selected_launch_slot(data_dir: &Path) -> Option<String> {
    let title = crate::config::data_dir(data_dir).ok()?.join(TITLE);
    let raw = fs::read_to_string(title.join(LAUNCH_SLOT_FILE)).ok()?;
    let slot = raw.trim();
    valid_launch_slot(slot).then(|| slot.to_owned())
}

fn regular_directory(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            ensure!(
                meta.is_dir() && !linked(&meta),
                "Expected a regular directory at {}",
                path.display()
            );
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e).with_context(|| format!("Checking {}", path.display())),
    }
}

// Unlike best-effort discovery, a staged scan must not skip unreadable entries.
fn staged_dirs(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            dirs.push(entry.path());
        }
    }
    Ok(dirs)
}

// Match xgamesave::versioned_folder. The readable prefix can be truncated
// by the writer, so the manifest parser checks the hash against the full name.
fn versioned_name(dir: &Path) -> Option<&str> {
    let (name, hash) = dir.file_name()?.to_str()?.rsplit_once('~')?;
    (hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then_some(name)
}

fn legacy_save_name(dir: &Path) -> Option<String> {
    let name = save_layout::legacy_name(dir.file_name()?.to_str()?)?;
    let slot = name
        .strip_prefix("SARC")
        .is_some_and(|digits| digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()));
    (name == "Player" || slot).then_some(name)
}

fn validate_legacy(title: &Path, dir: &Path, name: &str) -> io::Result<()> {
    // Deletion must quarantine the legacy path even for a committed save.
    if !plain_dir(dir) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // Migration leaves the legacy folder alone when a committed version
    // already owns this name. A staged write alone does not supersede it.
    let canonical = save_layout::container_dir(title, name);
    if canonical.try_exists()? && current_version(&canonical)?.is_some() {
        return Ok(());
    }
    save_layout::legacy_contents(dir).map(|_| ())
}

fn validate_staged_saves(saves: &Path) -> Result<()> {
    let mut unusable = Vec::new();
    for profile in staged_dirs(saves)? {
        for title in staged_dirs(&profile)? {
            // A file at a container path can block the runtime's next write.
            // Check every direct entry, including legacy names before migration.
            for entry in fs::read_dir(&title)? {
                let entry = entry?;
                let path = entry.path();
                if let Some(prefix) = versioned_name(&path) {
                    let name =
                        save_layout::legacy_name(prefix).unwrap_or_else(|| prefix.to_owned());
                    let blocked = if entry.file_type()?.is_dir() {
                        current_version(&path).is_err()
                    } else {
                        // A backup with a hash-like suffix need not occupy the
                        // actual container path the runtime will try to open.
                        save_layout::container_dir(&title, &name)
                            .as_os_str()
                            .eq_ignore_ascii_case(path.as_os_str())
                    };
                    if blocked {
                        unusable.push(name);
                    }
                } else if let Some(name) = legacy_save_name(&path)
                    && validate_legacy(&title, &path, &name).is_err()
                {
                    unusable.push(name);
                }
            }
        }
    }
    unusable.sort_unstable();
    unusable.dedup();
    ensure!(
        unusable.is_empty(),
        "Unusable save containers: {}. Choose another backup.",
        unusable.join(", ")
    );
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<u64> {
    // A mapped drive and its UNC path need not canonicalize alike. Never
    // descend into our own randomly named staging folder through an alias.
    let staging_name = to.parent().and_then(Path::file_name);
    let mut pending = vec![(from.to_owned(), to.to_owned())];
    let mut copied = 0;
    while let Some((dir, dest)) = pending.pop() {
        fs::create_dir(&dest).with_context(|| format!("Creating {}", dest.display()))?;
        for entry in fs::read_dir(&dir).with_context(|| format!("Reading {}", dir.display()))? {
            let entry = entry?;
            let target = dest.join(entry.file_name());
            // DirEntry::metadata does not follow symlinks.
            let metadata = entry.metadata()?;
            if linked(&metadata) || !(metadata.is_file() || metadata.is_dir()) {
                bail!(
                    "Choose a plain copy of your saves without links or special files. Found {}",
                    entry.path().display()
                );
            }
            if metadata.is_dir() {
                ensure!(
                    Some(entry.file_name().as_os_str()) != staging_name,
                    "Choose a save folder separate from the current Leowenya saves."
                );
                pending.push((entry.path(), target));
            } else {
                // Copy the contents into a fresh writable file. A read-only
                // backup must not lock the imported saves (pLexiiCoGrapher #1394).
                let source = entry.path();
                let mut input = fs::File::open(&source)
                    .with_context(|| format!("Opening {}", source.display()))?;
                let mut output = fs::File::create_new(&target)
                    .with_context(|| format!("Creating {}", target.display()))?;
                let bytes = io::copy(&mut input, &mut output)
                    .with_context(|| format!("Copying {}", source.display()))?;
                ensure!(
                    bytes == metadata.len(),
                    "Save changed while copying {}",
                    source.display()
                );
                // Keep the original save chronology across imports, backups and restores.
                output
                    .set_modified(metadata.modified()?)
                    .with_context(|| format!("Preserving the save date on {}", target.display()))?;
                copied += 1;
            }
        }
    }
    Ok(copied)
}

/// Import replaces the whole tree, so it is only for one without any save
/// container, readable or not. The folders `saves/<profile>/<title>` alone,
/// which the game makes at each start, hold nothing.
pub(crate) fn check_importable(data_dir: &Path) -> Result<()> {
    let saves = data_dir.join(TITLE).join("saves");
    if !regular_directory(&saves)? {
        return Ok(());
    }
    let mut dirs = vec![(saves, 0)];
    while let Some((dir, depth)) = dirs.pop() {
        for entry in fs::read_dir(&dir).with_context(|| format!("Reading {}", dir.display()))? {
            let path = entry?.path();
            ensure!(depth < 2 && plain_dir(&path), NOT_EMPTY);
            dirs.push((path, depth + 1));
        }
    }
    Ok(())
}

/// The last look before the launcher uses `source` as its data folder.
pub(crate) fn check_usable(source: &Path, data_dir: &Path) -> Result<()> {
    let saves = separate_source(source, data_dir)?;
    let found = playable(&saves);
    let slot = found.slots.values().next();
    let slot = slot.with_context(|| format!("No story saves in {}", source.display()))?;
    // Where the game writes: every save container, their configuration, the
    // profile and `saves`. The game copies slots of the old configuration
    // into its own.
    let real = saves.join(PROFILE).join(CONFIGURATION);
    let containers = found.slots.values().map(|slot| slot.root.as_path());
    let parents = slot.root.ancestors().skip(1).take(3);
    for dir in containers.chain(parents).chain(plain_dir(&real).then_some(real.as_path())) {
        tempfile::tempfile_in(dir)
            .ok()
            .with_context(|| format!("Leowenya cannot write to the folder {}.", dir.display()))?;
    }
    // A listed file can still refuse to open.
    for slot in found.slots.values() {
        let live = slot.version.as_ref().unwrap_or(&slot.root);
        for entry in fs::read_dir(live).with_context(|| format!("Reading {}", live.display()))? {
            let path = entry?.path();
            if data_file(&path) {
                fs::File::open(&path).with_context(|| format!("Reading {}", path.display()))?;
            }
        }
    }
    Ok(())
}

/// Use filesystem identity for case aliases, symlinks, junctions and mapped
/// drives. Check containment before creating even a staging directory.
pub(crate) fn separate_source(source: &Path, data_dir: &Path) -> Result<PathBuf> {
    let saves = source.join(TITLE).join("saves");
    ensure!(
        plain_dir(&saves),
        "Choose a data folder with a regular saves directory: {}",
        source.display()
    );
    let from = fs::canonicalize(saves)?;
    let to = data_dir.join(TITLE).join("saves");
    let mut parent = to.as_path();
    while !parent.try_exists()? {
        // A drive that is gone cannot hold the source.
        let Some(next) = parent.parent() else {
            return Ok(from);
        };
        parent = next;
    }
    let resolved = fs::canonicalize(parent)?;
    if resolved.starts_with(&from)
        || (parent == to
            && (from.starts_with(&resolved) || same_file::is_same_file(&from, &resolved)?))
    {
        bail!("Choose a save folder separate from the current Leowenya saves.");
    }
    Ok(from)
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct FileRevision {
    secs: i64,
    nanos: u32,
    size: u64,
}

impl FileRevision {
    fn new(modified: SystemTime, size: u64) -> Self {
        // Normalize negative fractions too, so nanos is always in 0..1_000_000_000.
        let total = match modified.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(elapsed) => elapsed.as_nanos() as i128,
            Err(before) => -(before.duration().as_nanos() as i128),
        };
        Self {
            secs: total.div_euclid(1_000_000_000) as i64,
            nanos: total.rem_euclid(1_000_000_000) as u32,
            size,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct SlotRevision {
    slot: Slot,
    files: BTreeMap<PathBuf, FileRevision>,
}

// Compare live blobs as well as manifests on the source and active trees so
// destination filesystems with coarser mtime precision (exFAT/FAT32) never
// falsely reject a confirmed import after staging.
fn revisions(inventory: &Inventory) -> Result<Vec<SlotRevision>> {
    let mut revisions = Vec::with_capacity(inventory.slots.len());
    for (slot, storage) in &inventory.slots {
        let live = storage.version.as_ref().unwrap_or(&storage.root);
        let mut files = BTreeMap::new();
        for entry in fs::read_dir(live)? {
            let entry = entry?;
            let metadata = entry.metadata()?;
            if metadata.is_file() && !linked(&metadata) {
                let name = entry.path().strip_prefix(&storage.root)?.to_owned();
                files.insert(name, FileRevision::new(metadata.modified()?, metadata.len()));
            }
        }
        revisions.push(SlotRevision {
            slot: slot.clone(),
            files,
        });
    }
    Ok(revisions)
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    source: PathBuf,
    data_dir: PathBuf,
    slots: usize,
    newest: Option<u64>,
    current_newest: Option<u64>,
    older: bool,
    replaced_slots: Vec<Slot>,
    incoming_revisions: Vec<SlotRevision>,
    current_revisions: Vec<SlotRevision>,
    /// Set only for a portable save bundle. The import re-hashes the chosen
    /// file so a bundle swapped after confirmation is rejected.
    archive_sha256: Option<String>,
}

fn comparison(
    source: &Path,
    data_dir: &Path,
    incoming: &Inventory,
    current: &Inventory,
) -> Result<ImportPreview> {
    Ok(ImportPreview {
        source: source.to_owned(),
        data_dir: data_dir.to_owned(),
        slots: incoming.slots.len(),
        newest: incoming.newest,
        current_newest: current.newest,
        older: matches!((incoming.newest, current.newest), (Some(a), Some(b)) if a < b),
        replaced_slots: incoming
            .slots
            .keys()
            .filter(|s| current.slots.contains_key(s))
            .cloned()
            .collect(),
        incoming_revisions: revisions(incoming)?,
        current_revisions: revisions(current)?,
        archive_sha256: None,
    })
}

fn preview(source: &Path, data_dir: &Path) -> Result<ImportPreview> {
    let active = crate::config::data_dir(data_dir)?.join(TITLE).join("saves");
    regular_directory(&active)?;
    let incoming = inventory(&separate_source(source, data_dir)?);
    ensure!(
        !incoming.slots.is_empty(),
        "No story saves in {}",
        source.display()
    );
    comparison(source, data_dir, &incoming, &inventory(&active))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    slots: usize,
    files: u64,
    backup_id: Option<String>,
    message: String,
}

// The original picker replaces a whole tree. The Saves page confirms a
// slot-level preview and carries over live slots absent from the source.
// Never merge version histories or use paths from the confirmation payload.
fn keep_other_slots(
    current: &Inventory,
    active: &Path,
    incoming: &Inventory,
    staged: &Path,
) -> Result<()> {
    for (slot, storage) in &current.slots {
        if incoming.slots.contains_key(slot) {
            continue;
        }
        let path = &storage.root;
        let dest = staged.join(path.strip_prefix(active)?);
        fs::create_dir_all(dest.parent().unwrap())?;
        copy_tree(path, &dest).with_context(|| format!("Keeping current slot {}", slot.name))?;
    }
    validate_staged_saves(staged)?;
    let merged = inventory(staged);
    for slot in current.slots.keys() {
        ensure!(
            merged.slots.contains_key(slot),
            "Cannot preserve save slot {}",
            slot.name
        );
    }
    Ok(())
}

fn import_with_staging_hook(
    source: &Path,
    data_dir: &Path,
    confirmed: Option<&ImportPreview>,
    label: Option<&str>,
    after_stage: impl FnOnce(&Path) -> Result<()>,
) -> Result<Imported> {
    let title = crate::config::data_dir(data_dir)?.join(TITLE);
    let active = title.join("saves");
    regular_directory(&active)?;
    let from = separate_source(source, data_dir)?;
    fs::create_dir_all(&title)?;
    let staging = tempfile::tempdir_in(&title)?;
    let staged = staging.path().join("saves");
    let files = copy_tree(&from, &staged).context("Copying the saves")?;
    after_stage(&staged)?;
    validate_staged_saves(&staged)?;
    let incoming = inventory(&staged);
    ensure!(
        !incoming.slots.is_empty(),
        "No story saves in {}",
        source.display()
    );
    if let Some(expected) = confirmed {
        // Compute incoming revisions from the source tree (`from`), not `staged`:
        // exFAT (10 ms) and FAT32 (2 s) truncate destination modification times
        // during staging, which would otherwise refuse every confirmed import.
        let source_inventory = inventory(&from);
        let current = inventory(&active);
        ensure!(
            *expected == comparison(source, data_dir, &source_inventory, &current)?,
            "Saves changed. Review the import again."
        );
        keep_other_slots(&current, &active, &incoming, &staged)?;
    }

    let name = label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| source.display().to_string());
    let backup = backup::install(&staged, &title, Reason::Import(name))?;
    clear_launch_slot(&title)?;
    let note = backup.as_ref().map_or_else(String::new, |b| {
        format!(
            " Your previous Leowenya saves were kept in {}.",
            b.path.display()
        )
    });
    Ok(Imported {
        slots: incoming.slots.len(),
        files,
        backup_id: backup.map(|b| b.id),
        message: format!("Imported {files} save files.{note}"),
    })
}

fn import(
    source: &Path,
    data_dir: &Path,
    confirmed: Option<&ImportPreview>,
    label: Option<&str>,
) -> Result<Imported> {
    import_with_staging_hook(source, data_dir, confirmed, label, |_| Ok(()))
}

pub(crate) fn import_saves(source: &Path, data_dir: &Path) -> Result<String> {
    Ok(import(source, data_dir, None, None)?.message)
}

fn install_or_restore(staged: &Path, to: &Path, backup: Option<&Path>, action: &str) -> Result<()> {
    if let Err(error) = fs::rename(staged, to) {
        if let Some(backup) = backup {
            fs::rename(backup, to).with_context(|| {
                format!(
                    "{action} failed ({error}). Restore your previous saves from {}",
                    backup.display()
                )
            })?;
        }
        return Err(error).with_context(|| format!("{action} at {}", to.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    mod page;

    const LEGACY: &str = "saves/profile/game/SARC0001/save";
    const PLAYED: &str = "saves/0009000000000001/00000000-0000-0000-0000-00007952987a";

    fn write(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn story_header_fixture(
        label: &str,
        overall_ticks: u32,
        story_ticks: u32,
        saved_at: u64,
    ) -> Vec<u8> {
        let mut header = vec![0u8; SAVE_HEADER_LEN];
        header[..4].copy_from_slice(b"ASAV");
        header[4..8].copy_from_slice(&2u32.to_le_bytes());
        header[8..12].copy_from_slice(&1u32.to_le_bytes());
        header[12..16].copy_from_slice(&3u32.to_le_bytes());
        header[0x18..0x1c].copy_from_slice(&(SAVE_HEADER_LEN as u32 + 1234).to_le_bytes());
        header[0x1c..0x20].copy_from_slice(&(SAVE_HEADER_LEN as u32 + 5678).to_le_bytes());
        header[SAVE_TIME..SAVE_TIME + 8].copy_from_slice(&saved_at.to_le_bytes());
        for (index, unit) in label.encode_utf16().enumerate() {
            let offset = SAVE_LABEL + index * 2;
            header[offset..offset + 2].copy_from_slice(&unit.to_le_bytes());
        }
        let menu = (overall_ticks << 25) | (story_ticks << 18) | (68 << 8);
        header[SAVE_MENU_WORD..SAVE_MENU_WORD + 4].copy_from_slice(&menu.to_le_bytes());
        header
    }

    #[test]
    fn story_header_decodes_load_menu_completion_and_autosave_node_name() {
        let saved_at = 1_798_120_824;
        let header = story_header_fixture("(自动保存) 公务车", 66, 84, saved_at);
        let parsed = parse_story_header(&header).unwrap();
        assert_eq!(parsed.saved_at, Some(saved_at));
        assert_eq!(parsed.label.as_deref(), Some("(自动保存) 公务车"));
        assert_eq!(parsed.node_name.as_deref(), Some("公务车"));
        assert!(parsed.autosave);
        assert_eq!(parsed.story_progress, 66);
        assert_eq!(parsed.overall_progress, 52);
    }

    #[test]
    fn manual_and_fullwidth_labels_clamp_progress_and_keep_real_names() {
        let parsed = parse_story_header(&story_header_fixture("岛屿之梦", 7, 127, 100)).unwrap();
        assert!(!parsed.autosave);
        assert_eq!(parsed.node_name.as_deref(), Some("岛屿之梦"));
        assert_eq!(parsed.overall_progress, 6);
        assert_eq!(parsed.story_progress, 100);
        let wide =
            parse_story_header(&story_header_fixture("（自动保存）来路不明", 0, 13, 0)).unwrap();
        assert!(wide.autosave);
        assert_eq!(wide.node_name.as_deref(), Some("来路不明"));
        assert_eq!(wide.saved_at, None);
        assert_eq!(wide.story_progress, 10);
        assert_eq!(wide.overall_progress, 0);
    }

    #[test]
    fn opaque_short_or_other_save_headers_are_not_guessed() {
        assert!(parse_story_header(b"story").is_none());
        let mut header = story_header_fixture("x", 1, 1, 1);
        header[..4].copy_from_slice(b"NOPE");
        assert!(parse_story_header(&header).is_none());
        let mut header = story_header_fixture("x", 1, 1, 1);
        header[8..12].copy_from_slice(&3u32.to_le_bytes());
        assert!(parse_story_header(&header).is_none());
        let mut header = story_header_fixture("x", 1, 1, 1);
        header[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert!(parse_story_header(&header).is_none());
    }

    #[test]
    fn choosing_a_slot_keeps_every_other_slot_and_records_the_runtime_launch_hint() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("current");
        let title = data.join(TITLE);
        let game = title.join(PLAYED);
        write_version(&game, "SARC0001", "v1", &["first"]);
        write_version(&game, "SARC0002", "v1", &["second"]);
        write(&game.join("Player/keep"), b"profile");

        let activated = activate_slot(&data, &SlotSource::Current, "SARC0002").unwrap();
        assert_eq!(activated.slot, "SARC0002");
        let active = playable(&title.join("saves"));
        assert_eq!(active.slots.len(), 2);
        assert!(active.slots.keys().any(|key| key.name == "SARC0001"));
        assert!(active.slots.keys().any(|key| key.name == "SARC0002"));
        assert_eq!(selected_launch_slot(&data).as_deref(), Some("SARC0002"));
        assert_eq!(
            fs::read(save_layout::container_dir(&title.join(PLAYED), "SARC0001").join("v1/0")).unwrap(),
            b"first"
        );
        assert_eq!(
            fs::read(save_layout::container_dir(&title.join(PLAYED), "SARC0002").join("v1/0")).unwrap(),
            b"second"
        );
        assert!(title.join(PLAYED).join("Player/keep").exists());

        let backup_id = activated.backup_id.unwrap();
        let backup = backup::lookup(&title, &backup_id).unwrap();
        let saved = playable(&backup.path);
        assert_eq!(saved.slots.len(), 2);
        assert_eq!(saved.details.len(), 2);
        assert_eq!(backup.reason, "Before launching a save slot");
        assert_eq!(
            fs::read(save_layout::container_dir(&backup.path.join(PLAYED.strip_prefix("saves/").unwrap()), "SARC0001").join("v1/0")).unwrap(),
            b"first"
        );

        // A slot from the complete automatic backup can itself be launched
        // later, creating another rollback point rather than deleting progress.
        let from_backup = activate_slot(
            &data,
            &SlotSource::Backup { id: backup_id.clone() },
            "SARC0001",
        )
        .unwrap();
        let active = playable(&title.join("saves"));
        assert_eq!(active.slots.len(), 2);
        assert!(active.slots.keys().any(|key| key.name == "SARC0001"));
        assert!(active.slots.keys().any(|key| key.name == "SARC0002"));
        assert_eq!(selected_launch_slot(&data).as_deref(), Some("SARC0001"));
        assert_eq!(
            fs::read(save_layout::container_dir(&title.join(PLAYED), "SARC0001").join("v1/0")).unwrap(),
            b"first"
        );
        assert_eq!(
            fs::read(save_layout::container_dir(&title.join(PLAYED), "SARC0002").join("v1/0")).unwrap(),
            b"second"
        );
        let second_backup = backup::lookup(&title, &from_backup.backup_id.unwrap()).unwrap();
        let second_saved = playable(&second_backup.path);
        assert_eq!(second_saved.slots.len(), 2);
        assert!(second_saved.slots.keys().any(|key| key.name == "SARC0002"));
        assert_eq!(source_slot_details(&data, &SlotSource::Backup { id: backup_id }).unwrap().len(), 2);
        clear_launch_slot(&title).unwrap();
        assert_eq!(selected_launch_slot(&data), None);
    }

    #[test]
    fn a_slot_from_another_save_folder_can_launch_and_bad_choices_change_nothing() {
        // The IPC boundary uses the same camelCase payload the webview sends.
        let wire: SlotSource = serde_json::from_str(r#"{"kind":"folder","dataDir":"D:\\saves"}"#).unwrap();
        assert!(matches!(wire, SlotSource::Folder { data_dir } if data_dir == Path::new(r"D:\saves")));
        let wire: SlotSource = serde_json::from_str(r#"{"kind":"backup","id":"saves-backup-v1-1"}"#).unwrap();
        assert!(matches!(wire, SlotSource::Backup { id } if id == "saves-backup-v1-1"));
        assert!(matches!(serde_json::from_str::<SlotSource>(r#"{"kind":"current"}"#).unwrap(), SlotSource::Current));

        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("current");
        let other_data = temp.path().join("other");
        let game = data.join(TITLE).join(PLAYED);
        write_version(&game, "SARC0001", "v1", &["current"]);
        let other_game = other_data.join(TITLE).join(PLAYED);
        write_version(&other_game, "SARC0009", "v3", &["other progress"]);

        let listed = source_slot_details(
            &data,
            &SlotSource::Folder { data_dir: other_data.clone() },
        )
        .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].slot, "SARC0009");

        for bad in ["", "SARC9999", "../SARC0009", "Player"] {
            let error = activate_slot(
                &data,
                &SlotSource::Folder { data_dir: other_data.clone() },
                bad,
            )
            .unwrap_err();
            if !bad.is_empty() && bad != "Player" {
                assert!(error.to_string().contains("no longer available"), "{error}");
            }
        }
        assert_eq!(backup::list(&data.join(TITLE)).unwrap().len(), 0);
        assert_eq!(playable(&data.join(TITLE).join("saves")).slots.len(), 1);
        assert_eq!(selected_launch_slot(&data), None);
        assert_eq!(other_game.join(save_layout::container_dir(&other_game, "SARC0009").file_name().unwrap()).exists(), true);

        let activated = activate_slot(
            &data,
            &SlotSource::Folder { data_dir: other_data },
            "SARC0009",
        )
        .unwrap();
        assert!(activated.backup_id.is_some());
        let active = playable(&data.join(TITLE).join("saves"));
        assert_eq!(active.slots.len(), 2);
        assert!(active.slots.keys().any(|key| key.name == "SARC0001"));
        assert!(active.slots.keys().any(|key| key.name == "SARC0009"));
        assert_eq!(selected_launch_slot(&data).as_deref(), Some("SARC0009"));
        assert_eq!(
            fs::read(save_layout::container_dir(&data.join(TITLE).join(PLAYED), "SARC0001").join("v1/0")).unwrap(),
            b"current"
        );
        assert_eq!(
            fs::read(save_layout::container_dir(&data.join(TITLE).join(PLAYED), "SARC0009").join("v3/0")).unwrap(),
            b"other progress"
        );
    }

    fn assert_unchanged(title: &Path) {
        assert_eq!(fs::read(title.join(LEGACY)).unwrap(), b"original");
        // No displaced saves, backups, or abandoned staging directories.
        assert_eq!(fs::read_dir(title).unwrap().count(), 1);
    }

    fn snapshot(root: &Path) -> std::collections::BTreeMap<PathBuf, Option<Vec<u8>>> {
        let mut tree = std::collections::BTreeMap::new();
        let mut pending = vec![root.to_owned()];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let contents = if path.is_dir() {
                    pending.push(path.clone());
                    None
                } else {
                    Some(fs::read(&path).unwrap())
                };
                tree.insert(path.strip_prefix(root).unwrap().to_owned(), contents);
            }
        }
        tree
    }

    fn write_version(game: &Path, name: &str, version: &str, blobs: &[&str]) -> PathBuf {
        let dir = save_layout::container_dir(game, name).join(version);
        write(
            &dir.join("manifest"),
            &save_layout::manifest(name, "", blobs),
        );
        write(&dir.join("blobs"), &(blobs.len() as u32).to_le_bytes());
        for (i, blob) in blobs.iter().enumerate() {
            write(&dir.join(i.to_string()), blob.as_bytes());
        }
        dir
    }

    #[test]
    fn pre_epoch_file_revisions_round_trip_through_json() {
        let modified = SystemTime::UNIX_EPOCH - std::time::Duration::new(1, 250_000_000);
        let revision = FileRevision::new(modified, 123);
        assert_eq!((revision.secs, revision.nanos), (-2, 750_000_000));
        let json = serde_json::to_string(&revision).unwrap();
        assert_eq!(serde_json::from_str::<FileRevision>(&json).unwrap(), revision);
    }

    #[test]
    fn older_slot_changes_in_either_tree_invalidate_confirmation() {
        use std::time::Duration;
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let data = temp.path().join("data");
        let date = |path: &Path, seconds| {
            fs::File::options()
                .write(true)
                .open(path)
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
                .unwrap();
        };
        for base in [&source, &data] {
            let title = base.join(TITLE);
            write(&title.join(LEGACY), b"old");
            date(&title.join(LEGACY), 100);
            let newest = title.join("saves/profile/game/SARC0002/save");
            write(&newest, b"newest");
            date(&newest, 200);
        }
        for base in [&source, &data] {
            let plan = preview(&source, &data).unwrap();
            let older = base.join(TITLE).join(LEGACY);
            if base == &source {
                write(&older, b"different size");
                date(&older, 100);
            } else {
                write(&older, b"new");
                date(&older, 150);
            }
            let updated = preview(&source, &data).unwrap();
            assert_eq!(
                (updated.newest, updated.current_newest),
                (Some(200), Some(200))
            );
            assert_eq!(updated.replaced_slots, plan.replaced_slots);
            let before = snapshot(temp.path());
            let error = import(&source, &data, Some(&plan), None).unwrap_err();
            assert!(error.to_string().contains("Review the import"));
            assert_eq!(snapshot(temp.path()), before);
        }
    }

    #[test]
    fn a_changed_versioned_blob_invalidates_an_unchanged_manifest() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let data = temp.path().join("data");
        let game = source.join(TITLE).join("saves/profile/game");
        let version = write_version(&game, "SARC0001", "v1", &["first", "second"]);
        let plan = preview(&source, &data).unwrap();
        write(&version.join("1"), b"updated second blob");
        assert_eq!(preview(&source, &data).unwrap().newest, plan.newest);
        let error = import(&source, &data, Some(&plan), None).unwrap_err();
        assert!(error.to_string().contains("Review the import"));
        assert!(!data.join(TITLE).join("saves").exists());
    }

    #[test]
    fn good_story_sibling_cannot_mask_broken_containers() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let game = saves.join("0009000000000001/default");
        let current = temp.path().join("current");
        write(&current.join(TITLE).join(LEGACY), b"original");
        write_version(&game, "SARC0001", "v1", &["story"]);
        let player = write_version(&game, "Player", "v2", &["settings"]);
        write(&player.join("manifest"), b"torn");
        write_version(&game, "Player", "v3.new", &["uncommitted"]);
        let slot = write_version(&game, "SARC0000", "v1", &["story", "extra"]);
        fs::remove_file(slot.join("1")).unwrap();
        assert_eq!(story_slots(&saves).0, 1);

        let before = snapshot(temp.path());
        let error = import_saves(&source, &current).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Unusable save containers: Player, SARC0000. Choose another backup."
        );
        assert_eq!(snapshot(temp.path()), before);
    }

    #[test]
    fn read_error_in_a_sibling_stops_recovery_but_a_torn_version_does_not() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let game = saves.join("profile/title");
        let current = temp.path().join("current");
        write(&current.join(TITLE).join(LEGACY), b"original");
        write_version(&game, "SARC0001", "v1", &["story"]);
        write_version(&game, "Player", "v9", &["settings"]);
        let newer = save_layout::container_dir(&game, "Player").join("v10/manifest");
        fs::create_dir_all(&newer).unwrap();
        let error = import_saves(&source, &current).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Unusable save containers: Player. Choose another backup."
        );
        assert_unchanged(&current.join(TITLE));

        fs::remove_dir(&newer).unwrap();
        write(&newer, b"torn");
        write_version(&game, "Settings", "v1", &[]);
        write_version(&game, "SARC0000", "v1", &["old"]);
        write_version(&game, "SARC0000", "v2", &[]);
        let partial = write_version(&game, "SARC0000", "v3", &["story", "extra"]);
        fs::remove_file(partial.join("1")).unwrap();
        assert_eq!(story_slots(&saves).0, 1);
        let before = snapshot(&saves);
        fs::remove_dir_all(current.join(TITLE).join("saves")).unwrap();
        import_saves(&source, &current).unwrap();
        assert_eq!(snapshot(&saves), before);
        assert_eq!(snapshot(&current.join(TITLE).join("saves")), before);
    }

    #[test]
    fn broken_legacy_siblings_block_import_until_superseded() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let game = saves.join("profile/title");
        let current = temp.path().join("current");
        write(&current.join(TITLE).join(LEGACY), b"original");
        write_version(&game, "SARC0001", "v1", &["story"]);
        write(&game.join("SARC0002/save"), b"legacy");
        write(&game.join("SARC0002/.display"), b"\xff\xfe");
        write(&game.join("Player/settings"), b"legacy");
        write(&game.join("Player/.display"), b"\xff");
        write_version(&game, "Player", "v1.new", &["settings"]);
        assert_eq!(story_slots(&saves).0, 1);

        let before = snapshot(temp.path());
        let error = import_saves(&source, &current).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Unusable save containers: Player, SARC0002. Choose another backup."
        );
        assert_eq!(snapshot(temp.path()), before);

        write_version(&game, "Player", "v1", &["settings"]);
        write_version(&game, "SARC0002", "v2", &[]);
        let before = snapshot(&saves);
        fs::remove_dir_all(current.join(TITLE).join("saves")).unwrap();
        import_saves(&source, &current).unwrap();
        assert_eq!(snapshot(&saves), before);
        assert_eq!(snapshot(&current.join(TITLE).join("saves")), before);
    }

    #[test]
    fn files_blocking_container_paths_reject_the_whole_import() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let game = saves.join("profile/title");
        let current = temp.path().join("current");
        write(&current.join(TITLE).join(LEGACY), b"original");
        write_version(&game, "SARC0001", "v1", &["story"]);
        write(&game.join("Player"), b"conflict");
        write(&game.join("SARC0000"), b"conflict");
        let reject = |expected: &str| {
            assert_eq!(story_slots(&saves).0, 1);
            let before = snapshot(temp.path());
            let error = import_saves(&source, &current).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("Unusable save containers: {expected}. Choose another backup.")
            );
            assert_eq!(snapshot(temp.path()), before);
        };
        reject("Player, SARC0000");

        fs::remove_file(game.join("Player")).unwrap();
        write_version(&game, "SARC0000", "v1", &[]);
        reject("SARC0000");

        // Isolate the versioned path collision from the legacy checks.
        fs::remove_file(game.join("SARC0000")).unwrap();
        let canonical = save_layout::container_dir(&game, "Player");
        write(&canonical, b"conflict");
        reject("Player");

        fs::remove_file(canonical).unwrap();
        write(&game.join("Player.bak"), b"backup");
        write(&game.join("SARC0000.old"), b"backup");
        write(&game.join("Player~0123456789abcdef"), b"unrelated");
        let before = snapshot(&saves);
        fs::remove_dir_all(current.join(TITLE).join("saves")).unwrap();
        import_saves(&source, &current).unwrap();
        assert_eq!(snapshot(&current.join(TITLE).join("saves")), before);
    }

    #[test]
    fn unrelated_legacy_and_uncommitted_entries_are_copied_verbatim() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let game = saves.join("profile/title");
        let current = temp.path().join("current");
        write(&game.join("SARC0001/save"), b"legacy");
        write(&game.join("Player/settings"), b"legacy");
        write(&game.join("PlayerNotes/v1/manifest"), b"unrelated");
        write(&game.join("SARCnotes/.display"), b"\xff");
        write(&game.join("notes~x/v1/manifest"), b"notes");
        write(&game.join("old~0123456789abcdef.gone/v1/manifest"), b"gone");
        let staged = save_layout::container_dir(&game, "Settings");
        write(&staged.join("v1.new/manifest"), b"staged");
        write(&staged.join("v01/manifest"), b"not committed");
        let nested = save_layout::container_dir(&game.join("archive"), "Player");
        write(&nested.join("v1/manifest"), b"unrelated");
        let before = snapshot(&saves);
        import_saves(&source, &current).unwrap();
        assert_eq!(snapshot(&current.join(TITLE).join("saves")), before);
    }

    #[test]
    fn only_live_story_slots_are_discovered_and_imported() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let game = saves.join("profile/game");
        let current = temp.path().join("current");
        let title = current.join(TITLE);
        write(&title.join(LEGACY), b"original");

        write(&game.join("SARC0001/.display"), b"slot");
        write(&game.join("SARC0001/save"), b"");
        write(&game.join("settings"), b"unrelated");
        write(&game.join("SARC0002~x/v1/0"), b"no manifest");
        write(&game.join("SARC0003~x/v1/manifest"), b"no blob");
        for version in ["SARC0004~x.gone/v1", "SARC0005~x/v1.new", "SARC0006~x/v01"] {
            write(&game.join(version).join("0"), b"unused");
            write(&game.join(version).join("manifest"), b"unused");
        }
        assert_eq!(story_slots(&saves).0, 0);
        assert!(import_saves(&source, &current).is_err());
        assert_unchanged(&title);

        write(&game.join("SARC0001/save"), b"legacy");
        assert_eq!(story_slots(&saves).0, 1);
        fs::remove_dir_all(current.join(TITLE).join("saves")).unwrap();
        import_saves(&source, &current).unwrap();
        assert_eq!(fs::read(title.join(LEGACY)).unwrap(), b"legacy");
        assert_eq!(
            fs::read(source.join(TITLE).join(LEGACY)).unwrap(),
            b"legacy"
        );
    }

    #[test]
    fn unusable_legacy_slots_never_displace_active_saves() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let game = saves.join("profile/game");
        let old = game.join("SARC0001");
        let current = temp.path().join("current");
        let title = current.join(TITLE);
        write(&title.join(LEGACY), b"original");
        let reject = || {
            assert_eq!(story_slots(&saves).0, 0);
            assert!(import_saves(&source, &current).is_err());
            assert_unchanged(&title);
        };
        write(&old.join("my notes"), b"personal notes");
        reject();
        write(&old.join("save"), b"story");
        write(&old.join(".display"), b"\xff\xfe");
        reject();
        write(&old.join(".display"), b"Slot 1");
        assert_eq!(story_slots(&saves).0, 1);
        let versioned = save_layout::container_dir(&game, "SARC0001").join("v1");
        write(&versioned.join("manifest"), b"torn");
        reject();
        write(
            &versioned.join("manifest"),
            &save_layout::manifest("SARC0001", "", &["save"]),
        );
        write(&versioned.join("0"), b"current");
        assert_eq!(story_slots(&saves).0, 1);
    }

    #[test]
    fn unreadable_newer_manifest_blocks_import_even_with_an_older_save() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let saves = source.join(TITLE).join("saves");
        let slot = save_layout::container_dir(&saves.join("profile/game"), "SARC0001");
        let current = temp.path().join("current");
        let title = current.join(TITLE);
        write(&title.join(LEGACY), b"original");
        write(&slot.join("v1/0"), b"good");
        write(
            &slot.join("v1/manifest"),
            &save_layout::manifest("SARC0001", "", &["save"]),
        );
        let bad = slot.join("v2/manifest");
        fs::create_dir_all(&bad).unwrap();
        assert!(save_layout::complete_manifest(&slot.join("v2")).is_err());
        assert_eq!(story_slots(&saves), (0, 0));
        assert!(import_saves(&source, &current).is_err());
        assert_unchanged(&title);

        fs::remove_dir(&bad).unwrap();
        assert_eq!(story_slots(&saves).0, 1);
        for bytes in [b"".as_slice(), b"torn"] {
            write(&bad, bytes);
            assert_eq!(story_slots(&saves).0, 1);
        }
    }

    #[test]
    fn newer_empty_version_hides_old_story_until_a_complete_save_exists() {
        let temp = tempfile::tempdir().unwrap();
        let saves = temp.path().join(TITLE).join("saves");
        let slot = save_layout::container_dir(&saves.join("profile/game"), "SARC0001");
        write(&slot.join("v1/0"), b"story");
        write(
            &slot.join("v1/manifest"),
            &save_layout::manifest("SARC0001", "", &["save"]),
        );
        assert_eq!(story_slots(&saves).0, 1);
        write(
            &slot.join("v2/manifest"),
            &save_layout::manifest("SARC0001", "", &[]),
        );
        assert_eq!(story_slots(&saves), (0, 0));

        write(&slot.join("v3/0"), b"story");
        write(
            &slot.join("v3/manifest"),
            &save_layout::manifest("SARC0001", "", &["save", "extra"]),
        );
        assert_eq!(story_slots(&saves), (0, 0));
        write(&slot.join("v3/1"), b"data");
        assert_eq!(story_slots(&saves).0, 1);
    }

    #[test]
    fn read_only_backup_imports_as_a_writable_save() {
        struct Restore(PathBuf, fs::Permissions);
        impl Drop for Restore {
            fn drop(&mut self) {
                let _ = fs::set_permissions(&self.0, self.1.clone());
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("backup");
        let current = temp.path().join("current");
        let original = source.join(TITLE).join(LEGACY);
        let installed = current.join(TITLE).join(LEGACY);
        write(&original, b"archive");
        let mut permissions = fs::metadata(&original).unwrap().permissions();
        let _restore = Restore(original.clone(), permissions.clone());
        permissions.set_readonly(true);
        fs::set_permissions(&original, permissions).unwrap();

        import_saves(&source, &current).unwrap();
        assert_eq!(fs::read(&installed).unwrap(), b"archive");
        assert!(!fs::metadata(&installed).unwrap().permissions().readonly());
        fs::write(&installed, b"progress").unwrap();
        assert_eq!(fs::read(&original).unwrap(), b"archive");
        assert!(fs::metadata(&original).unwrap().permissions().readonly());
    }

    #[test]
    fn import_never_replaces_a_container() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let current = temp.path().join("current");
        let title = current.join(TITLE);
        let saves = title.join("saves");
        write(&source.join(TITLE).join(LEGACY), b"other");
        for file in [
            "profile/game/SARC0001/save",
            "profile/game/Player~x/v1/manifest",
            "profile/game/SARC0002.gone/save",
            "profile/note",
            "note",
        ] {
            write(&saves.join(file), b"mine");
            let before = snapshot(temp.path());
            let error = import_saves(&source, &current).unwrap_err();
            assert_eq!(error.to_string(), NOT_EMPTY, "{file}");
            assert_eq!(snapshot(temp.path()), before);
            fs::remove_dir_all(&saves).unwrap();
        }
        // A save that arrives while the copy is made.
        let error = import_with_staging_hook(&source, &current, None, None, |_| {
            write(&title.join(LEGACY), b"late");
            Ok(())
        })
        .unwrap_err();
        assert_eq!(error.to_string(), NOT_EMPTY);
        assert_eq!(fs::read(title.join(LEGACY)).unwrap(), b"late");
        // Or even after that, right before the swap.
        let staged = temp.path().join("staged");
        fs::create_dir(&staged).unwrap();
        let before = snapshot(temp.path());
        let error = backup::install(&staged, &title, Reason::Import("test".into())).unwrap_err();
        assert_eq!(error.to_string(), NOT_EMPTY);
        assert_eq!(snapshot(temp.path()), before);
        fs::remove_dir_all(&saves).unwrap();
        // What a start of the game leaves behind is not progress.
        fs::create_dir_all(saves.join("profile/game")).unwrap();
        import_saves(&source, &current).unwrap();
        assert_eq!(fs::read(title.join(LEGACY)).unwrap(), b"other");
    }

    #[test]
    fn a_folder_is_used_only_with_a_readable_story_save() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let current = temp.path().join("current");
        let saves = source.join(TITLE).join("saves");
        assert!(check_usable(&source, &current).is_err());
        assert!(!source.exists());
        let slot = source.join(TITLE).join(PLAYED).join("SARC0001");
        fs::create_dir_all(&slot).unwrap();
        // The game does not show the saves of another profile.
        write(&source.join(TITLE).join(LEGACY), b"story");
        let error = check_usable(&source, &current).unwrap_err();
        assert!(
            error.to_string().starts_with("No story saves in"),
            "{error}"
        );
        write(&slot.join("save"), b"story");
        assert_eq!(shown_slots(&saves).2, 1);
        let before = snapshot(temp.path());
        check_usable(&source, &current).unwrap();
        check_usable(&source, Path::new("")).unwrap();
        assert!(check_usable(&source, &source).is_err());
        assert_eq!(snapshot(temp.path()), before);
    }

    #[cfg(windows)]
    #[test]
    fn a_folder_with_a_save_that_does_not_open_is_not_used() {
        use std::os::windows::fs::OpenOptionsExt;
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let current = temp.path().join("current");
        let played = source.join(TITLE).join(PLAYED);
        write(&played.join("SARC0001/save"), b"story");
        let second = played.join("SARC0002/save");
        write(&second, b"story");
        check_usable(&source, &current).unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&second).unwrap();
        let error = check_usable(&source, &current).unwrap_err();
        assert!(error.to_string().contains("SARC0002"), "{error}");
        drop(held);
        check_usable(&source, &current).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn every_folder_the_game_writes_in_is_tried() {
        use std::os::unix::fs::PermissionsExt;
        let temp = tempfile::tempdir().unwrap();
        let title = temp.path().join("source").join(TITLE);
        let slot = title.join(PLAYED).join("SARC0001");
        write(&slot.join("save"), b"story");
        let other = title.join(PLAYED).join("SARC0002");
        write(&other.join("save"), b"story");
        for dir in slot.ancestors().take(4).chain([other.as_path()]) {
            let mode = |mode| fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
            mode(0o555);
            // Root writes everywhere.
            let refused = tempfile::tempfile_in(dir).is_err();
            let result = check_usable(&temp.path().join("source"), &temp.path().join("current"));
            mode(0o755);
            assert_eq!(result.is_err(), refused, "{}", dir.display());
        }
    }

    #[test]
    fn slots_of_the_old_configuration_count_until_the_game_has_its_own() {
        let temp = tempfile::tempdir().unwrap();
        let profile = temp.path().join(PROFILE);
        write(&profile.join(OLD_CONFIGURATION).join("SARC0001/save"), b"old");
        assert_eq!(shown_slots(temp.path()).0, 1);
        write(&profile.join(CONFIGURATION).join("SARC0002/save"), b"new");
        write(&profile.join(CONFIGURATION).join("SARC0003/save"), b"new");
        let (slots, _, others) = shown_slots(temp.path());
        assert_eq!((slots, others), (2, 1));
    }

    #[test]
    fn empty_or_overlapping_sources_leave_active_saves_in_place() {
        let temp = tempfile::tempdir().unwrap();
        let current = temp.path().join("current");
        let title = current.join(TITLE);
        let saves = title.join("saves");
        write(&title.join(LEGACY), b"original");
        let empty = temp.path().join("empty");
        fs::create_dir_all(empty.join(TITLE).join("saves")).unwrap();
        for source in [&empty, &current] {
            assert!(import_saves(source, &current).is_err());
            assert_unchanged(&title);
        }

        let nested = saves.join("nested");
        assert!(import_saves(&current, &nested).is_err());
        assert!(!nested.exists());
        write(&nested.join(TITLE).join(LEGACY), b"nested");
        assert!(import_saves(&nested, &current).is_err());
        assert_unchanged(&title);
    }

    #[test]
    fn failed_install_restores_the_backup() {
        let temp = tempfile::tempdir().unwrap();
        let title = temp.path();
        write(&title.join(LEGACY), b"original");
        let error = backup::install(&title.join("missing"), title, Reason::Restore).unwrap_err();
        assert!(error.to_string().contains("Installing the restored saves"));
        assert_unchanged(title);
    }

    #[test]
    fn failed_rollback_keeps_and_identifies_the_backup() {
        let temp = tempfile::tempdir().unwrap();
        let title = temp.path();
        let backup = title.join("saves-backup-test");
        let active = title.join("saves");
        write(&backup.join("old"), b"original");
        // Simulate another writer recreating the active tree during the swap.
        write(&active.join("new"), b"other");
        let error = install_or_restore(&title.join("missing"), &active, Some(&backup), "Restore").unwrap_err();
        assert!(error.to_string().contains(&backup.display().to_string()));
        assert_eq!(fs::read(backup.join("old")).unwrap(), b"original");
        assert_eq!(fs::read(active.join("new")).unwrap(), b"other");
    }

    #[cfg(windows)]
    #[test]
    fn locked_source_file_does_not_displace_current_saves() {
        use std::os::windows::fs::OpenOptionsExt;

        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let slot = source.join(TITLE).join(LEGACY);
        write(&slot, b"valid");
        let _lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(slot)
            .unwrap();
        let current = temp.path().join("current");
        let title = current.join(TITLE);
        write(&title.join(LEGACY), b"original");
        let error = import_saves(&source, &current).unwrap_err();
        assert!(error.to_string().contains("Copying the saves"));
        assert_unchanged(&title);
    }

    #[test]
    fn confirmed_import_tolerates_truncated_staged_timestamps() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let current = temp.path().join("current");
        let src_file = source.join(TITLE).join(LEGACY);
        write(&src_file, b"incoming-save");
        let precise = SystemTime::UNIX_EPOCH + std::time::Duration::new(1_700_000_001, 123_456_700);
        fs::File::options()
            .write(true)
            .open(&src_file)
            .unwrap()
            .set_modified(precise)
            .unwrap();
        let confirmed = preview(&source, &current).unwrap();
        // Simulate FAT32 2-second mtime truncation on the staged destination volume.
        let truncated = SystemTime::UNIX_EPOCH + std::time::Duration::new(1_700_000_000, 0);
        let imported = import_with_staging_hook(
            &source,
            &current,
            Some(&confirmed),
            Some("fat32-test"),
            |staged| {
                let staged_file = staged.join(LEGACY.strip_prefix("saves/").unwrap());
                fs::File::options()
                    .write(true)
                    .open(&staged_file)?
                    .set_modified(truncated)?;
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(imported.slots, 1);
        assert_eq!(
            fs::read(current.join(TITLE).join(LEGACY)).unwrap(),
            b"incoming-save"
        );
    }

    #[cfg(unix)]
    #[test]
    fn linked_source_entry_is_rejected_without_following_it() {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        let current = temp.path().join("current");
        let title = current.join(TITLE);
        write(&title.join(LEGACY), b"original");
        write(&source.join(TITLE).join(LEGACY), b"valid");
        std::os::unix::fs::symlink(&source, source.join(TITLE).join("saves/loop")).unwrap();
        assert!(import_saves(&source, &current).is_err());
        assert_unchanged(&title);
    }
}
