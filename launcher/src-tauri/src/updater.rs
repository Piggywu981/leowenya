// Self-update is intentionally not wired up for leowenya: there is no
// release channel to check against, and silently downloading the upstream
// Vodka/LarpCity builds this launcher was adapted from would replace the
// user's own leowenya.exe with a foreign binary. The API surface is kept so
// the UI's update button reports "up to date" instead of failing.

use anyhow::Result;
use serde::Serialize;
use std::path::Path;
use tauri::AppHandle;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_name: String,
    pub release_url: String,
    pub notes: String,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    pub checksums_url: Option<String>,
    /// Which release host this came from ("GitHub" or "git.gtahub.st").
    pub source: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)] // kept for the update path, disabled in this build
pub struct UpdateProgress {
    pub stage: String,
    pub message: String,
    pub bytes: u64,
    pub total: Option<u64>,
}

fn up_to_date() -> UpdateInfo {
    UpdateInfo {
        current_version: CURRENT_VERSION.to_owned(),
        latest_version: CURRENT_VERSION.to_owned(),
        update_available: false,
        release_name: String::new(),
        release_url: String::new(),
        notes: String::new(),
        asset_url: None,
        asset_size: None,
        checksums_url: None,
        source: "local".to_owned(),
    }
}

pub fn check() -> Result<UpdateInfo> {
    Ok(up_to_date())
}

pub fn install_and_restart(_app: &AppHandle, _base: &Path, _core_exe: &Path) -> Result<UpdateInfo> {
    Ok(up_to_date())
}

pub fn cleanup_old_launcher() {}
