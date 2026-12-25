import {
  activateSaveSlot, backupSaves, checkSaveFolder, currentSaves, exportSaveBundle, findSaves, importSaveBundle, importSaves,
  listSaveBackups, listSaveSlots, openSavesFolder, previewSaveBundle, previewSaveImport, restoreSaves,
  type ImportResult, type SaveBackup, type SaveSlotDetails, type SlotSource,
} from '../api/saves'
import { backendText } from '../backend-text'
import { icons } from '../controls'
import { setNotice } from '../feedback'
import { getLanguage, listSeparator, t } from '../i18n'
import { el, isBusyProcess, tx } from '../render'
import { state } from '../state'
import { saveSlotView } from '../saveSlots'
import type { SaveSource } from '../types'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'
import { open, save } from '@tauri-apps/plugin-dialog'
import { confirmSaveImport, confirmSaveRestore, confirmSaveSlotLaunch, confirmUseFolder, saveDate, slotCount } from './saves/confirm'
import './saves.css'

export { confirmSaveImport } from './saves/confirm'

// The data folders this launcher used before, newest first.
const FOLDERS_KEY = 'leowenya-data-folders'
const SELECTED_SLOT_KEY = 'leowenya-selected-save-slot'

type SlotSetState = { loading?: boolean; slots?: SaveSlotDetails[]; error?: string }
const slotSets = new Map<string, SlotSetState>()
const openSlotSets = new Set<string>()

function slotSetKey(dataDir: string, source: SlotSource): string {
  if (source.kind === 'backup') return JSON.stringify([dataDir, 'backup', source.id])
  if (source.kind === 'folder') return JSON.stringify([dataDir, 'folder', source.dataDir])
  return JSON.stringify([dataDir, 'current'])
}

function formerFolders(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(FOLDERS_KEY) ?? '[]')
    return Array.isArray(saved) ? saved.filter(dir => typeof dir === 'string' && dir !== '') : []
  } catch {
    return []
  }
}

function rememberFolder(dataDir: string): void {
  const folders = [dataDir, ...formerFolders().filter(dir => dir !== dataDir)].slice(0, 10)
  try { localStorage.setItem(FOLDERS_KEY, JSON.stringify(folders)) } catch { /* The notice names it too. */ }
}

type SelectedSaveSlot = { dataDir: string; source: SlotSource; slot: string }

function normalSavePath(path: string): string {
  return path.replaceAll('\\', '/').replace(/\/+$/, '').toLowerCase()
}

function selectedSlotRecord(): SelectedSaveSlot | undefined {
  try {
    const record: unknown = JSON.parse(localStorage.getItem(SELECTED_SLOT_KEY) ?? 'null')
    if (!record || typeof record !== 'object') return undefined
    const candidate = record as { dataDir?: unknown; source?: { kind?: unknown; id?: unknown; dataDir?: unknown }; slot?: unknown }
    if (typeof candidate.dataDir !== 'string' || typeof candidate.slot !== 'string' || !candidate.slot) return undefined
    if (candidate.source?.kind === 'current') return { dataDir: candidate.dataDir, source: { kind: 'current' }, slot: candidate.slot }
    if (candidate.source?.kind === 'backup' && typeof candidate.source.id === 'string') {
      return { dataDir: candidate.dataDir, source: { kind: 'backup', id: candidate.source.id }, slot: candidate.slot }
    }
    if (candidate.source?.kind === 'folder' && typeof candidate.source.dataDir === 'string') {
      return { dataDir: candidate.dataDir, source: { kind: 'folder', dataDir: candidate.source.dataDir }, slot: candidate.slot }
    }
  } catch { /* No stored selection yet, or local storage is unavailable. */ }
  return undefined
}

function rememberSelectedSlot(dataDir: string, source: SlotSource, slot: string): void {
  const record: SelectedSaveSlot = { dataDir, source, slot }
  try { localStorage.setItem(SELECTED_SLOT_KEY, JSON.stringify(record)) } catch { /* A denied storage write must not turn a completed activation into an error. */ }
}

function clearSelectedSlot(): void {
  try { localStorage.removeItem(SELECTED_SLOT_KEY) } catch { /* Nothing else to clear. */ }
}

function isSelectedSet(dataDir: string, source: SlotSource): boolean {
  const selected = selectedSlotRecord()
  if (!selected || normalSavePath(selected.dataDir) !== normalSavePath(dataDir) || selected.source.kind !== source.kind) return false
  if (selected.source.kind === 'backup' && source.kind === 'backup') return selected.source.id === source.id
  if (selected.source.kind === 'folder' && source.kind === 'folder') return normalSavePath(selected.source.dataDir) === normalSavePath(source.dataDir)
  return true
}

function isSelectedSlot(dataDir: string, source: SlotSource, slot: string): boolean {
  return isSelectedSet(dataDir, source) && selectedSlotRecord()?.slot === slot
}

function redrawSaves(): void {
  if (state.tab === 'Saves') views.renderPane()
}

function clearSaveSourcesNotice(): void {
  if (state.saveSourcesNotice && state.notice === state.saveSourcesNotice) setNotice()
  state.saveSourcesNotice = undefined
}

// Each section settles independently. A slow discovery must not block recovery.
async function refreshSaveSources(): Promise<void> {
  const request = ++state.saveSourcesRequest
  const dataDir = state.config.paths.dataDir
  if (!dataDir) return
  slotSets.clear()
  openSlotSets.clear()
  const active = () => request === state.saveSourcesRequest && dataDir === state.config.paths.dataDir
  const extra = state.savesExtra
  const overview: NonNullable<typeof state.saveOverview> = { dataDir }
  const reads: Promise<void>[] = []
  if (state.tab === 'Saves') {
    state.saveOverview = overview
    reads.push(
      currentSaves(dataDir).then(value => { overview.current = value }, error => { overview.currentError = String(error) }),
      listSaveBackups(dataDir).then(value => { overview.backups = value }, error => { overview.backupsError = String(error) }),
    )
    const selected = selectedSlotRecord()
    if (selected?.source.kind === 'backup' && normalSavePath(selected.dataDir) === normalSavePath(dataDir)) {
      const key = slotSetKey(dataDir, selected.source)
      openSlotSets.add(key)
      slotSets.set(key, { loading: true })
      reads.push(listSaveSlots(dataDir, selected.source).then(
        slots => { if (active()) slotSets.set(key, { slots }) },
        error => { if (active()) slotSets.set(key, { error: String(error) }) },
      ))
    }
    for (const read of reads) void read.then(() => { if (active()) redrawSaves() })
  }
  state.saveSources = null
  redrawSaves()
  // The backend also checks filesystem identity, including aliases and nested paths.
  const find = async (previous: string[] | null) =>
    (await findSaves(dataDir, extra, previous)).filter(src => src.dataDir !== dataDir)
  try {
    if (extra) {
      // The picked folder does not wait for the search.
      const picked = await find(null)
      if (!active()) return
      if (picked.length) {
        state.saveSources = picked
        clearSaveSourcesNotice()
        redrawSaves()
      } else {
        setNotice(t('No saves found in that folder. Choose another install or a backup folder.'), true)
        state.saveSourcesNotice = state.notice
      }
    }
    const others = await find(formerFolders())
    if (!active()) return
    state.saveSources = others
    if (!extra) clearSaveSourcesNotice()
  } catch (error) {
    if (!active()) return
    state.saveSources ??= []
    overview.sourcesError = String(error)
    if (state.tab === 'Saves') {
      clearSaveSourcesNotice()
    } else {
      setNotice(error, true)
      state.saveSourcesNotice = state.notice
    }
  }
  redrawSaves()
  await Promise.all(reads)
}

function saveError(message: string): string {
  return `<div class="runtime-actions save-error"><p class="runtime-files-note" role="alert">${esc(backendText(message))}</p>
    <button type="button" class="btn sm" data-action="saves-refresh">${tx('Try again')}</button></div>`
}

function saveReason(reason: string): string {
  if (reason === 'Manual backup') return t('Manual backup')
  if (reason === 'Before restore') return t('Before restore')
  if (reason === 'Before import') return t('Before import')
  if (reason === 'Before launching a save slot') return t('Before launching a save slot')
  const from = /^Before import from (.+)$/.exec(reason)
  if (from) return t('Before import from {0}', from[1])
  const version = /^Before update to (.+)$/.exec(reason)
  return version ? t('Before update to {0}', version[1]) : reason
}

function backupRow(backup: SaveBackup, destination: string, disabled: string): string {
  const date = saveDate(backup.created)
  const attrs = `data-backup="${esc(backup.id)}" data-destination="${esc(destination)}"`
  return `<article class="runtime-row" data-backup-row="${esc(backup.id)}">
    <div class="runtime-info">
      <h3 class="runtime-title">${esc(saveReason(backup.reason))}</h3>
      <p class="runtime-detail">${esc([date, slotCount(backup.slots)].join(listSeparator()))}</p>
    </div>
    <div class="runtime-actions" role="group" aria-label="${esc(date)}">
      ${backup.readable ? `<button type="button" class="btn ghost" data-action="saves-slots" data-slot-source="backup" data-backup="${esc(backup.id)}" ${destination}${disabled}>${tx('Choose a slot')}</button>` : ''}
      <button type="button" class="btn ghost" data-action="saves-restore" ${attrs}${disabled}>${tx('Restore backup')}</button>
      <button type="button" class="btn icon-only ghost" data-action="saves-open" ${attrs} title="${tx('Open folder')}" aria-label="${tx('Open folder')}">${icons.folder}</button>
    </div>
  </article>`
}

function saveChangesBlocked(): boolean {
  return !!state.setupBusy || state.updateInstalling || state.runtimeBusy || isBusyProcess()
}

function otherProfiles(slots: number): string {
  return slots ? `<p class="runtime-detail save-warning">${tx('{0} belong to another player profile. The game does not show them.', slotCount(slots))}</p>` : ''
}

function slotLaunchAttrs(dataDir: string, source: SlotSource, disabled: string): string {
  const origin = source.kind === 'backup'
    ? `data-backup="${esc(source.id)}"`
    : source.kind === 'folder' ? `data-source="${esc(source.dataDir)}"` : ''
  return `data-action="saves-launch" data-slot-source="${source.kind}" data-destination="${esc(dataDir)}" ${origin}${disabled}`
}

function expandedSlots(dataDir: string, source: SlotSource, disabled: string): string {
  const key = slotSetKey(dataDir, source)
  if (!openSlotSets.has(key)) return ''
  const loaded = slotSets.get(key)
  if (!loaded || loaded.loading) return `<div class="save-set-slots" role="status"><p class="runtime-detail">${tx('Checking…')}</p></div>`
  if (loaded.error) return `<div class="save-set-slots">${saveError(loaded.error)}</div>`
  if (!loaded.slots?.length) return `<div class="save-set-slots"><p class="save-empty">${tx('No story saves yet.')}</p></div>`
  return slotCards(loaded.slots, dataDir, source, disabled)
}

function slotCards(slots: SaveSlotDetails[], dataDir: string, source: SlotSource, disabled: string): string {
  const attrs = slotLaunchAttrs(dataDir, source, disabled)
  return `<div class="save-set-slots"><div class="save-slot-list">${slots.map(slot => saveSlotRow(slot, attrs, isSelectedSlot(dataDir, source, slot.slot))).join('')}</div></div>`
}

function saveSlotRow(slot: SaveSlotDetails, launch = '', selected = false): string {
  const view = saveSlotView(slot)
  const kind = view.autosave ? tx('Autosave') : tx('Manual save')
  const date = saveDate(view.savedAt)
  const hasProgress = view.primaryProgress != null
  const primaryLabel = view.primaryLabel === 'story' ? tx('Story progress')
    : view.primaryLabel === 'overall' ? tx('Overall progress') : tx('Progress unavailable')
  const primary = hasProgress
    ? `${view.primaryProgress}<span class="save-slot-unit">%</span>`
    : '<span class="save-slot-unknown">—</span>'
  return `<article class="save-slot${view.autosave ? ' save-slot-autosave' : ''}${selected ? ' save-slot-selected' : ''}" data-slot="${esc(view.slot)}" data-selected="${selected}" data-story-progress="${slot.storyProgress ?? ''}" data-overall-progress="${slot.overallProgress ?? ''}">
    <div class="save-slot-meter">
      <div class="save-slot-percent">${primary}</div>
      <div class="save-slot-meter-label">${esc(primaryLabel)}</div>
    </div>
    <div class="save-slot-copy">
      <div class="save-slot-title-line">
        <h3 class="save-slot-name"><bdi>${esc(view.title)}</bdi></h3>
        <span class="save-slot-kind">${esc(kind)}</span>
        ${selected ? `<span class="save-selected-badge">${tx('Selected')}</span>` : ''}
      </div>
      <p class="save-slot-meta"><bdi dir="ltr">${esc(view.slot)}</bdi><span aria-hidden="true">·</span><time>${esc(date)}</time></p>
      ${hasProgress ? `<div class="save-slot-track" role="progressbar" aria-label="${esc(primaryLabel)}" aria-valuemin="0" aria-valuemax="100" aria-valuenow="${view.primaryProgress}"><span style="width:${view.primaryProgress}%"></span></div>` : ''}
      ${view.secondaryProgress != null ? `<p class="save-slot-secondary">${esc(tx('Overall progress'))} <strong>${view.secondaryProgress}%</strong></p>` : ''}
      ${launch ? `<button type="button" class="btn sm save-slot-launch" data-slot="${esc(view.slot)}" ${launch}>${tx('Launch with this slot')}</button>` : ''}
    </div>
  </article>`
}

function renderSaves(): string {
  const dataDir = state.config.paths.dataDir
  if (!dataDir) return `<button type="button" class="btn sm" data-jump-settings="launcher" data-focus-path="dataDir">${tx('Choose data folder')}</button>`
  const overview = state.saveOverview?.dataDir === dataDir ? state.saveOverview : undefined
  if (overview?.currentError && overview.currentError === overview.sourcesError && overview.currentError === overview.backupsError) {
    return `<section class="card save-current" id="saves-heading" tabindex="-1">
      <bdi dir="ltr" class="runtime-detail save-path">${esc(dataDir)}</bdi>
      ${saveError(overview.currentError)}
      <button type="button" class="btn sm" data-jump-settings="launcher" data-focus-path="dataDir">${tx('Choose data folder')}</button>
    </section>`
  }
  const current = overview?.current
  const backups = overview?.backups
  const undo = state.saveUndo?.dataDir === dataDir ? state.saveUndo.backupId : null
  const disabled = saveChangesBlocked() ? ' disabled' : ''
  const destination = `data-destination="${esc(dataDir)}"`
  const sources = (state.saveSources ?? []).filter(src => src.dataDir !== dataDir)
  const inlineSourceCards = sources.some(src => src.slotDetails?.length)
  const lost = current && !current.slots ? backups?.find(b => b.readable) : undefined
  const currentLaunch = slotLaunchAttrs(dataDir, { kind: 'current' }, disabled)
  const currentSource: SlotSource = { kind: 'current' }
  const slotRows = (current?.slotDetails ?? []).map(slot => saveSlotRow(slot, currentLaunch, isSelectedSlot(dataDir, currentSource, slot.slot))).join('')
  const rows = sources.map((src, index) => {
    const older = !!(current?.newest && src.newest && src.newest < current.newest)
    const result = state.setupResults['saves:' + JSON.stringify([dataDir, src.dataDir])]
    const attrs = `data-source="${esc(src.dataDir)}" ${destination}${disabled}`
    return `<article class="runtime-row save-source">
      <div class="runtime-info">
        <div class="runtime-title-line">
          <h3 class="runtime-title">${tx(src.label)}</h3>
        </div>
        <p class="runtime-detail">${src.slots ? esc(slotCount(src.slots)) : src.checked ? tx('No story saves yet.') : tx('Not checked: this folder is on a network or removable drive.')}</p>
        <bdi dir="ltr" class="runtime-detail save-path">${esc(src.dataDir)}</bdi>
        ${src.slots ? `<p class="runtime-detail">${tx('Newest save {0}', saveDate(src.newest))}</p>` : ''}
        ${otherProfiles(src.otherProfiles)}
        ${older ? `<p class="runtime-detail save-warning">${tx('Older than your current saves')}</p>` : ''}
        ${result ? `<p class="runtime-files-note">${esc(backendText(result))}</p>` : ''}
      </div>
      <div class="runtime-actions" role="group" aria-label="${esc(src.dataDir)}">
        ${src.slots && !src.slotDetails?.length ? `<button type="button" class="btn sm" data-action="saves-slots" data-slot-source="folder" ${attrs}>${tx('Choose a slot')}</button>` : ''}
        ${src.importable ? `<button type="button" class="btn sm primary" id="save-source-${index}" data-action="saves-import" ${attrs}>
          ${icons.download}<span>${tx('Import…')}</span>
        </button>` : ''}
        ${src.slots ? `<button type="button" class="btn sm${src.importable ? '' : ' primary'}" id="save-use-${index}" data-action="saves-use" ${attrs}>${tx('Use this folder')}</button>`
          : `<button type="button" class="btn sm" data-jump-settings="launcher" data-focus-path="dataDir">${tx('Choose data folder')}</button>`}
      </div>
    </article>${src.slotDetails?.length
      ? slotCards(src.slotDetails, dataDir, { kind: 'folder', dataDir: src.dataDir }, disabled)
      : expandedSlots(dataDir, { kind: 'folder', dataDir: src.dataDir }, disabled)}`
  }).join('')
  const busy = state.setupBusy === 'saves-preview' ? tx('Checking…')
    : state.setupBusy === 'saves-import' ? tx('Importing saves…')
    : state.setupBusy === 'saves-backup' ? tx('Backing up saves…')
    : state.setupBusy === 'saves-restore' ? tx('Restoring saves…')
    : state.setupBusy === 'saves-export' ? tx('Exporting saves…')
    : state.setupBusy === 'saves-bundle-import' ? tx('Importing save bundle…')
    : state.setupBusy === 'saves-launch' ? tx('Preparing the selected save slot…') : ''
  return `
    <section class="save-current" aria-labelledby="saves-heading">
      <div class="page-head">
        <div>
          <h1 id="saves-heading" tabindex="-1">${overview?.currentError ? tx('Current saves') : !current ? tx('Loading saves…')
            : !current.slots ? tx('No story saves yet.') : current.slots === 1 ? tx('1 save slot') : tx('{0} save slots', current.slots)}</h1>
          ${overview?.currentError ? saveError(overview.currentError)
            : current?.slots ? `<p>${tx('Newest save {0}', saveDate(current.newest))}${current.label ? ` · <bdi>${esc(current.label)}</bdi>` : ''}</p>` : ''}
          <p class="runtime-detail" id="total-playtime" hidden></p>
          ${current ? otherProfiles(current.otherProfiles) : ''}
        </div>
        <div class="runtime-actions">
          <button type="button" class="btn ghost" data-action="saves-open" ${destination} title="${esc(current?.path || dataDir)}">${icons.folder}<span>${tx('Open folder')}</span></button>
          <button type="button" class="btn" id="saves-export" data-action="saves-export" ${destination}${current?.slots || current?.otherProfiles ? disabled : ' disabled'}>${tx('Export saves')}</button>
          <button type="button" class="btn" id="saves-import-bundle" data-action="saves-import-bundle" ${destination}${disabled}>${tx('Import save bundle')}</button>
          <button type="button" class="btn" id="saves-backup" data-action="saves-backup" ${destination}${current?.slots || current?.otherProfiles ? disabled : ' disabled'}>${tx('Back up now')}</button>
        </div>
      </div>
      ${lost ? `<p class="save-warning">${tx('There are no readable saves here, but the backup from {0} has {1}. You can restore it below.', saveDate(lost.created), slotCount(lost.readable))}</p>` : ''}
      ${busy ? `<p class="runtime-detail" role="status">${busy}</p>` : ''}
      ${undo ? `<div class="runtime-actions save-undo" role="status">
        <span class="runtime-detail">${tx('Previous saves backed up as {0}', undo)}</span>
        ${backups?.some(b => b.id === undo) ? `<button type="button" class="btn sm" data-action="saves-restore" data-backup="${esc(undo)}" ${destination}${disabled}>${tx('Restore backup')}</button>` : ''}
      </div>` : ''}
    </section>
    ${slotRows ? `<section class="card save-slots" aria-labelledby="save-slots-heading">
      <div class="card-head save-slots-head"><h2 class="card-title" id="save-slots-heading">${tx('Save slots')}</h2><span class="save-slots-order">${tx('Newest first')}</span></div>
      <div class="save-slot-list">${slotRows}</div>
    </section>` : ''}
    <div class="page-cols${inlineSourceCards ? ' save-source-cards' : ''}">
    <section class="page-main" aria-labelledby="save-backups-heading">
      <div class="card-head"><h2 class="card-title" id="save-backups-heading">${tx('Backups')}</h2></div>
      ${backups?.length ? backups.map(b => backupRow(b, dataDir, disabled) + expandedSlots(dataDir, { kind: 'backup', id: b.id }, disabled)).join('')
        : overview?.backupsError ? saveError(overview.backupsError)
        : `<p class="save-empty">${backups ? tx('No backups yet.') : tx('Loading backups…')}</p>`}
    </section>
    <section class="side-card" aria-labelledby="save-source-heading">
      <h2 id="save-source-heading">${tx('Other save folders')}</h2>
      <p>${sources.some(src => src.slots && !src.importable) ? tx('Import is only possible while the folder in use has no saves. You can use the other folder instead.') : tx('Is your progress gone after an update? Switch to the folder that has it.')}</p>
      ${rows || (overview?.sourcesError ? saveError(overview.sourcesError)
        : `<p>${state.saveSources === null ? tx('Looking for saves…') : tx('No other saves found. Pick a folder to search another location.')}</p>`)}
      <button type="button" class="btn" id="saves-browse" data-action="saves-browse"${state.setupBusy ? ' disabled' : ''}>${icons.folder}<span>${tx('Pick folder')}</span></button>
    </section>
    </div>`
}

function playtimeLabel(seconds: number | null): string {
  if (seconds == null || !Number.isSafeInteger(seconds) || seconds < 60) return ''
  const minutes = Math.floor(seconds / 60)
  const unit = (value: number, unit: 'hour' | 'minute') =>
    new Intl.NumberFormat(getLanguage(), { style: 'unit', unit, unitDisplay: 'short' }).format(value)
  const parts = []
  if (minutes >= 60) parts.push(unit(Math.floor(minutes / 60), 'hour'))
  if (minutes % 60) parts.push(unit(minutes % 60, 'minute'))
  return t('Total playtime: {0}', parts.join(' '))
}

let playtimeRequest = 0

export async function refreshPlaytime(): Promise<void> {
  const label = el('total-playtime')
  if (!label) return
  const request = ++playtimeRequest
  const seconds = await invoke<number | null>('playtime_seconds').catch(() => null)
  if (request !== playtimeRequest || !label.isConnected) return
  label.textContent = playtimeLabel(seconds)
  label.hidden = !label.textContent
}

const savesPage: Page = {
  render: () => `<div class="runtimes-stack saves-page">${renderSaves()}</div>`,
  restoreFocus: true,
  mounted() {
    void refreshPlaytime()
    if (document.activeElement?.id === 'saves-heading') document.activeElement.scrollIntoView({ block: 'start' })
  },
  update() {
    for (const button of document.querySelectorAll<HTMLButtonElement>('.saves-page .save-source [data-action], .saves-page [data-action="saves-restore"]')) {
      button.disabled = saveChangesBlocked()
    }
    for (const button of document.querySelectorAll<HTMLButtonElement>('.saves-page [data-action="saves-launch"], .saves-page [data-action="saves-slots"]')) {
      button.disabled = saveChangesBlocked()
    }
    for (const button of document.querySelectorAll<HTMLButtonElement>('.saves-page [data-action="saves-export"], .saves-page [data-action="saves-import-bundle"]')) {
      button.disabled = saveChangesBlocked()
    }
    const exportButton = el<HTMLButtonElement>('saves-export')
    const current = state.saveOverview?.current
    if (exportButton) exportButton.disabled = saveChangesBlocked() || !(current?.slots || current?.otherProfiles)
    const backup = el<HTMLButtonElement>('saves-backup')
    if (backup) backup.disabled = saveChangesBlocked() || !(current?.slots || current?.otherProfiles)
  },
}

async function changeSaves<T>(action: string, work: () => Promise<T>): Promise<T> {
  const focus = state.tab === 'Saves' ? document.activeElement?.id : undefined
  state.setupBusy = action
  views.renderPane()
  try {
    return await work()
  } finally {
    state.setupBusy = null
    if (state.tab === 'Saves' || state.tab === 'System' || state.tab === 'Play') views.renderPane()
    else views.updateChrome()
    if (focus && state.tab === 'Saves' && document.activeElement === document.body) el(focus)?.focus({ preventScroll: true })
  }
}

function rememberBackup(dataDir: string, backupId: string | null): void {
  if (dataDir !== state.config.paths.dataDir) return
  state.saveUndo = backupId ? { dataDir, backupId } : undefined
  void refreshSaveSources()
}

// Also used by first run. Never commit a preview after a path change or a cancelled dialog.
async function importSaveSource(src: SaveSource): Promise<ImportResult | null> {
  const dataDir = state.config.paths.dataDir
  const tab = state.tab
  if (!dataDir || src.dataDir === dataDir || saveChangesBlocked()) return null
  const key = 'saves:' + JSON.stringify([dataDir, src.dataDir])
  const active = () => state.config.paths.dataDir === dataDir && state.tab === tab
  try {
    return await changeSaves('saves-preview', async () => {
      const preview = await previewSaveImport(dataDir, src.dataDir)
      if (!active() || !await confirmSaveImport(preview)) return null
      if (!active() || isBusyProcess() || state.updateInstalling || state.runtimeBusy) return null
      state.setupBusy = 'saves-import'
      // Update the existing live region after the confirmation dialog closes.
      const status = el('setup-import-status')
      if (status) status.textContent = t('Importing saves…')
      redrawSaves()
      const result = await importSaves(preview, src.label)
      state.setupResults[key] = result.message
      rememberBackup(dataDir, result.backupId)
      return result
    })
  } catch (error) {
    state.setupResults[key] = String(error)
    if (active()) {
      setNotice(error, true)
      redrawSaves()
    }
    return null
  }
}

// Changes one setting. Both folders stay as they are. Also used by first run.
async function useSaveSource(src: SaveSource): Promise<boolean> {
  const dataDir = state.config.paths.dataDir
  const tab = state.tab
  if (!dataDir || src.dataDir === dataDir || saveChangesBlocked()) return false
  const active = () => state.config.paths.dataDir === dataDir && state.tab === tab &&
    !isBusyProcess() && !state.updateInstalling && !state.runtimeBusy
  try {
    await changeSaves('saves-preview', async () => {
      const current = await currentSaves(dataDir).catch(() => undefined)
      if (!active() || !await confirmUseFolder(dataDir, current, src) || !active()) return
      await checkSaveFolder(dataDir, src.dataDir)
      await views.changePath('dataDir', src.dataDir, active)
    })
  } catch (error) {
    if (active()) setNotice(error, true)
  }
  return state.config.paths.dataDir === src.dataDir
}

async function runSaveAction(name: string, triggerBtn?: HTMLButtonElement): Promise<boolean | void> {
  const dataDir = state.config.paths.dataDir
  if (!dataDir || state.updateInstalling) return
  const { destination, source, backup, slot, slotSource } = triggerBtn?.dataset ?? {}
  if (state.setupBusy && name !== 'saves-open') return
  try {
    if (name === 'saves-refresh') return await refreshSaveSources()
    if (name === 'saves-browse') {
      const chosen = await open({ title: t('Select a save folder'), directory: true, multiple: false, defaultPath: state.savesExtra || dataDir || state.boot?.platform?.dataDir })
      if (typeof chosen === 'string' && dataDir === state.config.paths.dataDir && !state.setupBusy) {
        state.savesExtra = chosen
        await refreshSaveSources()
      }
      return
    }
    if (destination !== dataDir) return
    const snapshot = state.saveOverview
    const entry = snapshot?.dataDir === dataDir ? snapshot.backups?.find(b => b.id === backup) : undefined
    if (backup && !entry) return
    if (name === 'saves-open') return await openSavesFolder(dataDir, backup ?? null)
    const selectedSource: SlotSource | undefined = slotSource === 'current' ? { kind: 'current' }
      : slotSource === 'backup' && backup && entry ? { kind: 'backup', id: backup }
      : slotSource === 'folder' && source && state.saveSources?.some(src => src.dataDir === source) ? { kind: 'folder', dataDir: source }
      : undefined
    if (name === 'saves-slots' && selectedSource) {
      if (saveChangesBlocked()) return false
      const key = slotSetKey(dataDir, selectedSource)
      if (openSlotSets.delete(key)) {
        redrawSaves()
        return false
      }
      openSlotSets.add(key)
      slotSets.set(key, { loading: true })
      redrawSaves()
      try {
        const slots = await listSaveSlots(dataDir, selectedSource)
        if (state.config.paths.dataDir === dataDir) slotSets.set(key, { slots })
      } catch (error) {
        if (state.config.paths.dataDir === dataDir) slotSets.set(key, { error: String(error) })
      }
      if (dataDir === state.config.paths.dataDir && openSlotSets.has(key)) redrawSaves()
      return false
    }
    if (saveChangesBlocked()) return
    if (name === 'saves-launch' && selectedSource && slot) {
      const key = slotSetKey(dataDir, selectedSource)
      const details = selectedSource.kind === 'current'
        ? snapshot?.current?.slotDetails
        : selectedSource.kind === 'folder'
          ? state.saveSources?.find(src => src.dataDir === selectedSource.dataDir)?.slotDetails ?? slotSets.get(key)?.slots
          : slotSets.get(key)?.slots
      const chosen = details?.find(item => item.slot === slot)
      if (!chosen) return false
      const origin = selectedSource.kind === 'backup' && entry
        ? `${t('Backups')} · ${saveDate(entry.created)}`
        : selectedSource.kind === 'folder'
          ? `${t('Other save folders')} · ${t(state.saveSources?.find(src => src.dataDir === source)?.label ?? '')}`
          : t('Current saves')
      if (!await confirmSaveSlotLaunch(chosen, origin) || saveChangesBlocked() || dataDir !== state.config.paths.dataDir) return false
      let activated = false
      await changeSaves(name, async () => {
        const result = await activateSaveSlot(dataDir, selectedSource, slot)
        if (dataDir !== state.config.paths.dataDir) return
        rememberSelectedSlot(dataDir, selectedSource, slot)
        rememberBackup(dataDir, result.backupId)
        setNotice(t('Launching the selected save slot.'))
        activated = true
      })
      return activated
    }
    if (name === 'saves-import' || name === 'saves-use') {
      const src = state.saveSources?.find(s => s.dataDir === source)
      if (src) await (name === 'saves-use' ? useSaveSource(src) : importSaveSource(src))
    } else if (name === 'saves-export') {
      const now = new Date()
      const two = (value: number) => String(value).padStart(2, '0')
      const stamp = `${now.getFullYear()}${two(now.getMonth() + 1)}${two(now.getDate())}-${two(now.getHours())}${two(now.getMinutes())}`
      const path = await save({
        title: t('Export saves for another device'),
        defaultPath: `Leowenya-saves-${stamp}.leosave`,
        filters: [{ name: t('Leowenya save bundle'), extensions: ['leosave'] }],
      })
      if (typeof path !== 'string' || saveChangesBlocked() || dataDir !== state.config.paths.dataDir) return false
      await changeSaves(name, async () => {
        const result = await exportSaveBundle(dataDir, path)
        if (dataDir !== state.config.paths.dataDir) return
        setNotice(t('Exported {0} saves to {1}.', result.slots, result.path))
      })
      return true
    } else if (name === 'saves-import-bundle') {
      const chosen = await open({
        title: t('Import save bundle'),
        multiple: false,
        directory: false,
        filters: [{ name: t('Leowenya save bundle'), extensions: ['leosave'] }],
      })
      if (typeof chosen !== 'string' || saveChangesBlocked() || dataDir !== state.config.paths.dataDir) return false
      const tab = state.tab
      const active = () => state.config.paths.dataDir === dataDir && state.tab === tab
      try {
        await changeSaves('saves-bundle-preview', async () => {
          const preview = await previewSaveBundle(dataDir, chosen)
          if (!active() || !await confirmSaveImport(preview)) return
          if (!active() || isBusyProcess() || state.updateInstalling || state.runtimeBusy) return
          state.setupBusy = 'saves-bundle-import'
          redrawSaves()
          const result = await importSaveBundle(preview)
          if (dataDir !== state.config.paths.dataDir) return
          clearSelectedSlot()
          setNotice(t('Imported {0} save slots from the bundle.', result.slots))
          rememberBackup(dataDir, result.backupId)
        })
        return true
      } catch (error) {
        if (dataDir === state.config.paths.dataDir) {
          setNotice(error, true)
          redrawSaves()
        }
        return false
      }
    } else if (name === 'saves-backup') {
      await changeSaves(name, async () => {
        await backupSaves(dataDir)
        if (dataDir !== state.config.paths.dataDir) return
        setNotice(t('Saves backed up.'))
        void refreshSaveSources()
      })
    } else if (name === 'saves-restore' && entry) {
      if (!await confirmSaveRestore(entry) || saveChangesBlocked() || dataDir !== state.config.paths.dataDir) return
      await changeSaves(name, async () => {
        const undo = await restoreSaves(dataDir, entry.id)
        if (dataDir !== state.config.paths.dataDir) return
        clearSelectedSlot()
        for (const src of state.saveSources ?? []) delete state.setupResults['saves:' + JSON.stringify([dataDir, src.dataDir])]
        setNotice(t('Saves restored.'))
        rememberBackup(dataDir, undo)
      })
    }
  } catch (error) {
    if (dataDir === state.config.paths.dataDir) setNotice(error, true)
  }
}

export { importSaveSource, refreshSaveSources, rememberFolder, runSaveAction, savesPage, useSaveSource }
