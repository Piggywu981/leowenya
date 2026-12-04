// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding the Leonwenya repository the launcher runs from.

use std::path::{Path, PathBuf};

/// The files that mark this repository's root: the Cargo workspace and the launcher script.
pub const MARKERS: [&str; 2] = ["Cargo.toml", "tools\\launch-all-inputs.ps1"];

/// The game's executable when none is chosen.
pub const DEFAULT_EXE: &str = "game_scarlett_master.exe";

/// The repository: `--repo PATH` if given (it must hold the markers), or the first folder holding
/// them walking up from the launcher's own executable, then from the current folder.
pub fn find(
    given: Option<&Path>,
    exe: Option<&Path>,
    cwd: Option<&Path>,
) -> Result<PathBuf, String> {
    let has_markers = |folder: &Path| {
        folder.join(MARKERS[0]).is_file()
            && folder.join("tools").join("launch-all-inputs.ps1").is_file()
    };
    if let Some(given) = given {
        return if has_markers(given) {
            Ok(given.to_path_buf())
        } else {
            Err(format!(
                "--repo {}: no Cargo.toml and tools/launch-all-inputs.ps1 there",
                given.display()
            ))
        };
    }
    exe.and_then(Path::parent)
        .and_then(walk_up)
        .or_else(|| cwd.and_then(walk_up))
        .ok_or_else(|| {
            "no Leonwenya repository found above the launcher or the current folder: run it \
             from inside one, or pass --repo PATH"
                .to_owned()
        })
}

/// The first folder from `start` up that holds the markers.
fn walk_up(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|folder| {
            folder.join("Cargo.toml").is_file()
                && folder.join("tools").join("launch-all-inputs.ps1").is_file()
        })
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn tree(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "leonwenya-repo-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("launcher/native/target/release")).unwrap();
        fs::create_dir_all(root.join("tools")).unwrap();
        fs::write(root.join("Cargo.toml"), "").unwrap();
        fs::write(root.join("tools/launch-all-inputs.ps1"), "").unwrap();
        root
    }

    #[test]
    fn the_repository_is_found_above_the_executable() {
        let root = tree("exe");
        let exe = root.join("launcher/native/target/release/leonwenya");
        assert_eq!(find(None, Some(&exe), None), Ok(root.clone()));
        let elsewhere = std::env::temp_dir().join("leonwenya-nowhere/bin/x");
        let cwd = root.join("launcher/native");
        assert_eq!(find(None, Some(&elsewhere), Some(&cwd)), Ok(root.clone()));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn repo_given_must_hold_the_markers() {
        let root = tree("given");
        assert_eq!(find(Some(&root), None, None), Ok(root.clone()));
        let wrong = root.join("launcher/native");
        let error = find(Some(&wrong), None, None).unwrap_err();
        assert!(error.contains("--repo"), "{error}");
        let none = find(None, None, None).unwrap_err();
        assert!(none.contains("--repo"));
        let _ = fs::remove_dir_all(root);
    }
}
