use crate::config::{Config, GAME_EXE, Paths};
use std::{
    env,
    path::{Path, PathBuf},
};
/// Use the Windows display language, which may differ from the regional format.
pub fn system_language() -> Option<String> {
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
        let mut name = [0u16; 85];
        // SAFETY: the default sort ID is zero. The binding supplies the buffer length.
        let n =
            unsafe { LCIDToLocaleName(u32::from(GetUserDefaultUILanguage()), Some(&mut name), 0) };
        if n > 1 {
            return String::from_utf16(&name[..n as usize - 1]).ok();
        }
    }
    None
}

pub fn initial(base: &Path) -> Config {
    let from_env = |key| {
        env::var_os(key)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let cwd = env::current_dir().ok();
    let launcher = env::current_exe().ok();
    let beside = launcher.as_deref().and_then(Path::parent);
    let game_dir = from_env("LEOWENYA_GAME_DIR")
        .or_else(|| {
            [cwd.as_deref(), beside, beside.and_then(Path::parent)]
                .into_iter()
                .flatten()
                .find(|dir| dir.join(GAME_EXE).is_file())
                .map(Path::to_owned)
        })
        .unwrap_or_default();
    let leowenya_exe = [beside, cwd.as_deref(), Some(game_dir.as_path())]
        .into_iter()
        .flatten()
        .filter(|dir| !dir.as_os_str().is_empty())
        .flat_map(|dir| {
            [
                dir.join("leowenya.exe"),
                dir.join("bin").join("leowenya.exe"),
                dir.join("leowenya.exe"),
                dir.join("bin").join("leowenya.exe"),
            ]
        })
        .find(|file| file.is_file())
        .unwrap_or_default();
    let bindings = from_env("LEOWENYA_MNK_BINDINGS").unwrap_or_else(|| {
        let file = game_dir.join("bindings.ini");
        if file.is_absolute() && file.is_file() {
            file
        } else {
            PathBuf::new()
        }
    });
    let data_dir = from_env("LEOWENYA_DATA_DIR")
        .or_else(|| existing_subdir(&game_dir, "data"))
        .or_else(|| beside.and_then(|dir| existing_subdir(dir, "data")))
        .unwrap_or_else(|| base.join("data"));
    // A portable install keeps its cache beside the launcher (#709).
    let cache_dir = from_env("LEOWENYA_CACHE_DIR")
        .or_else(|| beside.and_then(|dir| existing_subdir(dir, "cache")))
        .unwrap_or_else(|| base.join("cache"));
    Config {
        paths: Paths {
            game_dir,
            leowenya_exe,
            data_dir,
            bindings,
            cache_dir,
            shader_replace: from_env("LEOWENYA_SHADER_REPLACE").unwrap_or_default(),
            mods_dir: PathBuf::new(),
        },
        ..Config::default()
    }
}
/// `<dir>/<name>` when `dir` is absolute and already holds that folder:
/// the `data` and `cache` folders of a packaged or portable install.
pub(crate) fn existing_subdir(dir: &Path, name: &str) -> Option<PathBuf> {
    let sub = dir.join(name);
    (sub.is_absolute() && sub.is_dir()).then_some(sub)
}

/// On a drive letter that is neither a network share nor a removable drive.
pub(crate) fn fixed_drive(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows::{Win32::Storage::FileSystem::GetDriveTypeW, core::HSTRING};
    const DRIVE_FIXED: u32 = 3;
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let root = HSTRING::from(format!("{}:\\", char::from(letter)));
    // SAFETY: a terminated root path.
    unsafe { GetDriveTypeW(&root) == DRIVE_FIXED }
}

const SAVE_TITLE: &str = "7952987A";

/// Display name for an AppData folder that actually contains this title's
/// saves. Unknown forks keep their own folder name instead of being hidden.
fn appdata_label(name: &str) -> String {
    let display = match name.to_ascii_lowercase().as_str() {
        "leowenya" => "Leowenya",
        "larp" => "LARP",
        "victory" => "Victory",
        "vodka" => "Leowenya legacy",
        _ => name,
    };
    format!("{display} (AppData)")
}

fn has_game_saves(data: &Path) -> bool {
    data.join(SAVE_TITLE).join("saves").is_dir()
}

/// Find save data roots belonging to this title under a local AppData folder.
///
/// The old launcher forks used their own product-named folders (`larp`,
/// `victory`, …) directly under LocalAppData. Every immediate `data\<title>\saves`
/// tree is recognised regardless of the brand in the folder name, so renamed
/// or future forks appear without another allowlist entry. Known historical
/// names also keep the older nested layout that earlier discovery accepted.
/// No configuration or save file is modified, and unrelated application data
/// is ignored.
fn save_candidates_in(local: &Path) -> Vec<(PathBuf, String)> {
    use std::collections::HashSet;
    use std::fs;

    let mut candidates = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |path: PathBuf, label: String| {
        // Windows paths are case-insensitive. Folders may differ only by
        // casing between an old shortcut and the real installation.
        if seen.insert(path.to_string_lossy().to_lowercase()) {
            candidates.push((path, label));
        }
    };
    push(local.join("leowenya").join("data"), appdata_label("leowenya"));
    let Ok(entries) = fs::read_dir(local) else {
        return candidates;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let original = entry.file_name().to_string_lossy().into_owned();
        let name = original.to_ascii_lowercase();
        let data = path.join("data");
        if has_game_saves(&data) {
            push(data, appdata_label(&original));
            continue;
        }
        let historical = name.contains("leowenya")
            || name.contains("americas")
            || name.contains("gta")
            || name.contains("larp")
            || name.contains("victory")
            || name.contains("vodka")
            || name.contains("dotka");
        if !historical {
            continue;
        }
        for sub in fs::read_dir(&path).into_iter().flatten().flatten() {
            let nested = sub.path().join("data");
            if has_game_saves(&nested) {
                push(nested, appdata_label(&original));
            }
            for deeper in fs::read_dir(sub.path()).into_iter().flatten().flatten() {
                let nested = deeper.path().join("data");
                if has_game_saves(&nested) {
                    push(nested, appdata_label(&original));
                }
            }
        }
    }
    candidates
}

pub(crate) fn save_candidates() -> Vec<(PathBuf, String)> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|local| save_candidates_in(&local))
        .unwrap_or_default()
}

#[cfg(test)]
mod save_candidate_tests {
    use super::*;

    fn story(data: &Path) {
        let slot = data
            .join(SAVE_TITLE)
            .join("saves/0009000000000001/00000000-0000-0000-0000-00007952987a/SARC0015");
        std::fs::create_dir_all(&slot).unwrap();
        std::fs::write(slot.join("save"), b"story").unwrap();
    }

    #[test]
    fn local_appdata_finds_victory_larp_and_renamed_fork_save_roots() {
        let temp = tempfile::tempdir().unwrap();
        let local = temp.path().join("LocalAppData");
        for brand in ["Victory", "larp", "Leowenya", "CustomFork", "Vodka"] {
            story(&local.join(brand).join("data"));
        }
        // Other applications' data, a cache, and an unrelated nested data
        // folder are not save candidates.
        std::fs::create_dir_all(local.join("Unrelated/data")).unwrap();
        std::fs::create_dir_all(local.join("Victory/cache")).unwrap();
        let found = save_candidates_in(&local);
        let roots: std::collections::BTreeMap<_, _> = found
            .iter()
            .map(|(path, label)| (path.strip_prefix(&local).unwrap().to_string_lossy().replace('\\', "/"), label.as_str()))
            .collect();
        let expected = std::collections::BTreeMap::from([
            ("leowenya/data".to_owned(), "Leowenya (AppData)"),
            ("Victory/data".to_owned(), "Victory (AppData)"),
            ("larp/data".to_owned(), "LARP (AppData)"),
            ("CustomFork/data".to_owned(), "CustomFork (AppData)"),
            ("Vodka/data".to_owned(), "Leowenya legacy (AppData)"),
        ]);
        assert_eq!(roots, expected);
        assert_eq!(found.len(), 5, "own root is not listed twice by casing");
    }

    #[test]
    fn historical_nested_layout_still_finds_data_under_a_known_fork_name() {
        let temp = tempfile::tempdir().unwrap();
        let local = temp.path().join("LocalAppData");
        story(&local.join("Victory-wrapper/package/data"));
        story(&local.join("americas_launcher/container/inner/data"));
        std::fs::create_dir_all(local.join("OtherWrapper/package/data")).unwrap();
        let found = save_candidates_in(&local);
        let names: std::collections::BTreeMap<_, _> = found
            .iter()
            .filter(|(path, _)| path.exists())
            .map(|(path, label)| (path.strip_prefix(&local).unwrap().to_string_lossy().replace('\\', "/"), label.as_str()))
            .collect();
        let expected = std::collections::BTreeMap::from([
            ("Victory-wrapper/package/data".to_owned(), "Victory-wrapper (AppData)"),
            ("americas_launcher/container/inner/data".to_owned(), "americas_launcher (AppData)"),
        ]);
        assert_eq!(names, expected);
    }
}

pub(crate) fn base_dir(
    launcher: &Path,
    fallback: impl FnOnce() -> anyhow::Result<PathBuf>,
) -> anyhow::Result<PathBuf> {
    use crate::{portable_directory, use_legacy_directory};
    let legacy = Path::new("F:/UserData/leowenya-launcher");
    let portable = launcher.parent().map(Path::to_owned)
        .filter(|dir| portable_directory(dir));
    let base = if let Some(dir) = portable {
        dir
    } else if use_legacy_directory(legacy, cfg!(debug_assertions)) {
        legacy.to_owned()
    } else {
        fallback()?
    };
    Ok(base)
}

pub(crate) fn shader_dir(root: &Path) -> Option<PathBuf> {
    let source_shaders = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    [root.join("shader-replace"), source_shaders]
        .into_iter()
        .find(|p| p.is_dir())
}

pub(crate) use crate::config::validate_path as check_path;

pub(crate) use crate::config::migrate_core_exe as migrate_core;
