import { invoke } from '@tauri-apps/api/core'
import type { SaveSource } from '../types'

export interface SaveSlotDetails {
  /** Storage id such as SARC0015. */
  slot: string
  /** The game's saved time from the story header, when readable. */
  savedAt: number | null
  /** Localized mission/checkpoint name without an autosave prefix. */
  nodeName: string | null
  autosave: boolean
  /** Percentages decoded from the same packed word the in-game load menu uses. */
  storyProgress: number | null
  overallProgress: number | null
}

/** A save set to browse. Only validated, discovered locations are accepted. */
export type SlotSource =
  | { kind: 'current' }
  | { kind: 'backup'; id: string }
  | { kind: 'folder'; dataDir: string }

export interface ActivatedSlot {
  /** Automatic backup of the complete previous save tree, or null if none existed. */
  backupId: string | null
  slot: string
}

// All dates are Unix seconds. Labels come from the save itself and may be absent.
export interface CurrentSaves {
  dataDir: string
  path: string
  /** Only those the game shows. */
  slots: number
  otherProfiles: number
  newest: number | null
  label: string | null
  /** Readable story slots, newest first; metadata is absent on opaque saves. */
  slotDetails: SaveSlotDetails[]
}

export interface SaveBackup {
  id: string
  path: string
  created: number
  slots: number
  /** Slots the game would show after a restore. */
  readable: number
  reason: string
}

export interface SaveSlot {
  profile: string
  title: string
  name: string
}

export interface ImportPreview {
  source: string
  dataDir: string
  slots: number
  newest: number | null
  currentNewest: number | null
  older: boolean
  replacedSlots: SaveSlot[]
}

export interface ImportResult {
  slots: number
  files: number
  /** Null on a first import with no existing saves directory. */
  backupId: string | null
  message: string
}

export interface ExportedSaveBundle {
  path: string
  bytes: number
  files: number
  slots: number
  createdAt: number
}

export const currentSaves = (dataDir: string) =>
  invoke<CurrentSaves>('current_saves', { dataDir })

/** Readable story slots in the active saves, a backup, or another save folder. */
export const listSaveSlots = (dataDir: string, source: SlotSource) =>
  invoke<SaveSlotDetails[]>('list_save_slots', { dataDir, source })

/**
 * Back up the complete active tree, then make only `slot` from `source`
 * visible to the game. The caller refreshes inventory and starts the game.
 */
export const activateSaveSlot = (dataDir: string, source: SlotSource, slot: string) =>
  invoke<ActivatedSlot>('activate_save_slot', { dataDir, source, slot })

/** Without `previous` only `extra`, the picked folder, is looked at. */
export const findSaves = (dataDir: string, extra: string | null, previous: string[] | null) =>
  invoke<(SaveSource & { chosen: boolean })[]>('find_saves', { dataDir, extra, previous })

/** Fails unless the launcher can switch to `source`. Changes nothing. */
export const checkSaveFolder = (dataDir: string, source: string) =>
  invoke<void>('check_save_folder', { dataDir, source })

export const previewSaveImport = (dataDir: string, source: string) =>
  invoke<ImportPreview>('preview_save_import', { dataDir, source })

/** Pass the confirmed preview unchanged. A changed comparison requires another review. */
export const importSaves = (preview: ImportPreview, label: string | null = null) =>
  invoke<ImportResult>('import_save_slots', { preview, label })

/** One portable, checksummed file containing every active save-tree file. */
export const exportSaveBundle = (dataDir: string, path: string) =>
  invoke<ExportedSaveBundle>('export_save_bundle', { dataDir, path })

/** Read-only validation of a chosen .leosave file, with the normal import comparison. */
export const previewSaveBundle = (dataDir: string, path: string) =>
  invoke<ImportPreview>('preview_save_bundle', { dataDir, path })

/** Import a confirmed bundle, backing up the destination and retaining unrelated slots. */
export const importSaveBundle = (preview: ImportPreview) =>
  invoke<ImportResult>('import_save_bundle', { preview })

export const backupSaves = (dataDir: string) =>
  invoke<SaveBackup>('backup_saves', { dataDir })

export const listSaveBackups = (dataDir: string) =>
  invoke<SaveBackup[]>('list_save_backups', { dataDir })

/** Returns the undo backup ID, or null if there was no active tree. */
export const restoreSaves = (dataDir: string, backupId: string) =>
  invoke<string | null>('restore_saves', { dataDir, backupId })

export const openSavesFolder = (dataDir: string, backupId: string | null = null) =>
  invoke<void>('open_saves_folder', { dataDir, backupId })
