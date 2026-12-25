//! Filesystem operations run off the webview thread. Hold the same operation
//! and shutdown guards as installation until a save swap or rollback finishes.

use super::*;
use crate::{Launcher, Reply, begin_operation, reply};
use tauri::{State, async_runtime};

async fn read<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Reply<T> {
    async_runtime::spawn_blocking(move || reply(work()))
        .await
        .map_err(|error| error.to_string())?
}

async fn change<T: Send + 'static>(
    state: State<'_, Launcher>,
    busy: &'static str,
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Reply<T> {
    let state = state.inner().clone();
    read(move || {
        let (_operation, _settings) =
            begin_operation(&state, "Another launcher operation is in progress")
                .map_err(anyhow::Error::msg)?;
        ensure!(!state.runner.busy(), busy);
        let _transaction = crate::updater::begin_file_transaction()?;
        work()
    })
    .await
}

fn title(data_dir: &Path) -> Result<PathBuf> {
    Ok(crate::config::data_dir(data_dir)?.join(TITLE))
}

#[tauri::command]
pub(crate) async fn current_saves(data_dir: PathBuf) -> Reply<CurrentSaves> {
    read(move || super::current_saves(&data_dir)).await
}

#[tauri::command]
pub(crate) async fn list_save_slots(
    data_dir: PathBuf,
    source: SlotSource,
) -> Reply<Vec<SaveSlotDetails>> {
    read(move || super::source_slot_details(&data_dir, &source)).await
}

#[tauri::command]
pub(crate) async fn activate_save_slot(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    source: SlotSource,
    slot: String,
) -> Reply<ActivatedSlot> {
    change(state, SAVE_BUSY, move || {
        super::activate_slot(&data_dir, &source, &slot)
    })
    .await
}

#[tauri::command]
pub(crate) async fn list_save_backups(data_dir: PathBuf) -> Reply<Vec<backup::Backup>> {
    read(move || backup::list(&title(&data_dir)?)).await
}

#[tauri::command]
pub(crate) async fn backup_saves(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
) -> Reply<backup::Backup> {
    change(state, SAVE_BUSY, move || {
        backup::snapshot(&title(&data_dir)?, Reason::Manual)
    })
    .await
}

#[tauri::command]
pub(crate) async fn restore_saves(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    backup_id: String,
) -> Reply<Option<String>> {
    change(state, SAVE_BUSY, move || {
        let title = title(&data_dir)?;
        let undo = backup::restore(&title, &backup_id)?;
        super::clear_launch_slot(&title)?;
        Ok(undo)
    })
    .await
}

#[tauri::command]
pub(crate) async fn preview_save_import(
    source: PathBuf,
    data_dir: PathBuf,
) -> Reply<ImportPreview> {
    read(move || {
        check_importable(&data_dir)?;
        preview(&source, &data_dir)
    })
    .await
}

#[tauri::command]
pub(crate) async fn check_save_folder(source: PathBuf, data_dir: PathBuf) -> Reply<()> {
    read(move || check_usable(&source, &data_dir)).await
}

#[tauri::command]
pub(crate) async fn import_save_slots(
    state: State<'_, Launcher>,
    preview: ImportPreview,
    label: Option<String>,
) -> Reply<Imported> {
    change(state, IMPORT_BUSY, move || {
        import(
            &preview.source,
            &preview.data_dir,
            Some(&preview),
            label.as_deref(),
        )
    })
    .await
}

/// Export the complete active save tree to one portable, integrity-checked
/// bundle. Blocked while Play/update operations are active for a consistent
/// snapshot; the source saves are never modified.
#[tauri::command]
pub(crate) async fn export_save_bundle(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    path: PathBuf,
) -> Reply<bundle::ExportedBundle> {
    change(state, SAVE_BUSY, move || bundle::export_bundle(&data_dir, &path)).await
}

/// Read-only validation/extraction for the bundle confirmation dialog.
#[tauri::command]
pub(crate) async fn preview_save_bundle(
    data_dir: PathBuf,
    path: PathBuf,
) -> Reply<ImportPreview> {
    read(move || bundle::preview_bundle(&data_dir, &path)).await
}

/// Merge a previously previewed bundle after an automatic full backup.
#[tauri::command]
pub(crate) async fn import_save_bundle(
    state: State<'_, Launcher>,
    preview: ImportPreview,
) -> Reply<Imported> {
    change(state, IMPORT_BUSY, move || bundle::import_bundle(&preview)).await
}

// Keep the string reply for the pre-redesign picker.
#[tauri::command]
pub(crate) async fn import_saves(
    state: State<'_, Launcher>,
    source: PathBuf,
    data_dir: PathBuf,
) -> Reply<String> {
    change(state, IMPORT_BUSY, move || {
        super::import_saves(&source, &data_dir)
    })
    .await
}

#[tauri::command]
pub(crate) async fn open_saves_folder(data_dir: PathBuf, backup_id: Option<String>) -> Reply<()> {
    read(move || {
        let title = title(&data_dir)?;
        let path = match backup_id {
            Some(id) => backup::lookup(&title, &id)?.path,
            None => title.join("saves"),
        };
        ensure!(regular_directory(&path)?, "No saves at {}", path.display());
        crate::open_directory(&path)
    })
    .await
}
