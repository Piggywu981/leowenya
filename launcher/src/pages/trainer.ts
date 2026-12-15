import { icons } from '../controls'
import { setNotice } from '../feedback'
import { t } from '../i18n'
import { el, formatBytes, isBusyProcess, leowenyaRootDir, tx } from '../render'
import { state } from '../state'
import { type TrainerStatus } from '../types'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'

type TrainerAction = 'enable' | 'disable' | 'update'

function trainerState(): string {
  return state.trainerLoading ? 'checking' : (state.trainer?.state ?? 'unconfigured')
}

function stateText(): string {
  switch (trainerState()) {
    case 'on': return tx('Trainer On')
    case 'off': return tx('Trainer Off')
    case 'partial': return tx('Trainer Partial')
    case 'missing':
    case 'unconfigured': return tx('Trainer Not Installed')
    default: return tx('Checking…')
  }
}

function stateDot(): string {
  switch (trainerState()) {
    case 'on': return 'ok'
    case 'off': return 'hollow'
    case 'partial': return 'warn'
    case 'checking': return 'live'
    default: return 'hollow'
  }
}

function fileRow(title: string, detail: string, present: boolean, verified: boolean): string {
  const status = state.trainerLoading ? 'Checking…' : verified ? 'Verified' : present ? 'Needs repair' : 'Not installed'
  const dot = verified ? 'ok' : present ? 'warn' : 'hollow'
  return `
    <article class="runtime-row">
      <div class="runtime-info">
        <div class="runtime-title-line">
          <span class="dot ${dot}"></span>
          <h3 class="runtime-title">${esc(title)}</h3>
        </div>
        <p class="runtime-detail">${esc(detail)}</p>
      </div>
      <div class="runtime-actions" role="group" aria-label="${esc(title)}">
        <span class="component-status" data-status="${esc(status)}">${tx(status)}</span>
      </div>
    </article>`
}

function renderTrainer(): string {
  const root = leowenyaRootDir()
  const tr = state.trainer
  const busy = state.trainerBusy || state.trainerLoading || isBusyProcess() || !root
  const installed = !!tr && (tr.loaderPresent || tr.vicehookPresent || tr.asiPresent)
  const updateLabel = !installed ? tx('Install Trainer') : tr?.updateAvailable ? tx('Update Trainer') : tx('Reinstall Trainer')
  const versionLine = tr ? `Kerosene ${esc(tr.version)}${tr.root ? ` · ${esc(tr.root)}` : ''}` : ''
  return `
    <div class="runtimes-stack">
      <div class="runtimes-header-bar">
        <div>
          <h2 class="section-title" id="trainer-heading" tabindex="-1">${tx('Trainer')}</h2>
          <p class="section-sub">${versionLine || tx('Kerosene trainer files beside leowenya.exe; switch them on or off without uninstalling.')}</p>
        </div>
        <div class="header-actions">
          <span class="dot ${stateDot()}"></span>
          <span class="component-status" data-status="${esc(trainerState())}">${stateText()}</span>
          <button type="button" class="btn sm ghost" id="trainer-recheck" data-action="refresh-trainer" ${busy ? 'disabled' : ''}>${icons.shieldCheck}${tx('Verify trainer')}</button>
        </div>
      </div>
      <div class="card runtime-card">
        ${fileRow('xinput1_4.dll', tx('Loader beside leowenya.exe (enabled only when on)'), !!tr?.loaderPresent, !!tr?.loaderVerified)}
        ${fileRow('ViceHook.dll', tx('ViceHook plugin under mods/'), !!tr?.vicehookPresent, !!tr?.vicehookVerified)}
        ${fileRow('Kerosene.asi', tx('Kerosene plugin under mods/'), !!tr?.asiPresent, !!tr?.asiVerified)}
        ${fileRow('mods/Kerosene/', tx('Trainer settings and saved locations (kept when switching off)'), !!tr?.modsPresent, !!tr?.modsPresent)}
        <div class="runtime-progress-slot" id="trainer-progress-slot" hidden role="status">
          <div class="runtime-progress-meta">
            <span id="trainer-progress-label"></span>
            <span id="trainer-progress-pct"></span>
          </div>
          <div class="progress-track indeterminate" id="trainer-progress-track">
            <div class="progress-fill" id="trainer-progress-fill"></div>
          </div>
        </div>
      </div>
      <div class="trainer-actions">
        ${tr?.state === 'on'
          ? `<button type="button" class="btn" data-action="trainer-disable" ${busy ? 'disabled' : ''}>${tx('Disable Trainer')}</button>`
          : `<button type="button" class="btn primary" data-action="trainer-enable" ${busy ? 'disabled' : ''}>${tx('Enable Trainer')}</button>`}
        <button type="button" class="btn" data-action="trainer-update" ${busy ? 'disabled' : ''}>${updateLabel}</button>
        <button type="button" class="btn sm ghost" id="trainer-open-folder" ${!root ? 'disabled' : ''}>${icons.folder}${tx('Open folder')}</button>
        <button type="button" class="btn sm ghost" data-action="copy-runtime-dir" ${!root ? 'disabled' : ''}>${icons.copy}${tx('Copy runtime path')}</button>
      </div>
      <p class="runtime-files-note">${tx('Disabling only parks the trainer files in .leowenya-trainer-disabled/ beside leowenya.exe; enabling moves them back. Nothing is deleted.')}</p>
      <p class="runtime-files-note">${tx('In game, press F4 for the trainer menu. Logs: mods/ViceHookLoader.log and mods/ViceHook.log.')}</p>
    </div>`
}

function drawTrainerProgress(): void {
  const slot = el('trainer-progress-slot')
  const recheck = el<HTMLButtonElement>('trainer-recheck')
  if (recheck) recheck.disabled = state.trainerBusy || state.trainerLoading || !leowenyaRootDir()
  if (!slot) return
  const update = state.trainerProgress
  if (state.trainerBusy && update?.id === 'kerosene') {
    slot.hidden = false
    const labelEl = el('trainer-progress-label')
    const pctEl = el('trainer-progress-pct')
    const track = el('trainer-progress-track')
    const fill = el('trainer-progress-fill')
    const sizeText = update.total
      ? `${formatBytes(update.bytes)} / ${formatBytes(update.total)}`
      : update.bytes > 0
        ? formatBytes(update.bytes)
        : ''
    if (labelEl) labelEl.textContent = sizeText ? `${update.message} · ${sizeText}` : update.message
    const hasTotal = update.total != null && update.total > 0
    const pct = hasTotal ? Math.min(100, Math.round((Math.min(update.bytes, update.total!) / update.total!) * 100)) : null
    if (pctEl) pctEl.textContent = pct != null ? `${pct}%` : '…'
    if (track && fill) {
      track.classList.toggle('indeterminate', !hasTotal)
      fill.style.width = pct != null ? `${pct}%` : '34%'
    }
  } else {
    slot.hidden = true
  }
}

async function refreshTrainer(rerender = true): Promise<void> {
  const request = ++state.trainerRequest
  state.trainerLoading = true
  if (rerender && state.tab === 'Trainer') views.renderPane()
  try {
    const next = await invoke<TrainerStatus>('trainer_status', { leowenyaExe: state.config.paths.leowenyaExe })
    if (request === state.trainerRequest) state.trainer = next
  } catch (error) {
    if (request === state.trainerRequest && rerender) setNotice(error, true)
  } finally {
    if (request === state.trainerRequest) {
      state.trainerLoading = false
      if (state.tab === 'Trainer') views.renderPane()
      else views.updateChrome()
    }
  }
}

async function runTrainerAction(action: TrainerAction): Promise<void> {
  if (state.trainerBusy || isBusyProcess() || !state.config.paths.leowenyaExe) return
  const leowenyaExe = state.config.paths.leowenyaExe
  state.trainerBusy = true
  setNotice()
  state.trainerProgress = { id: 'kerosene', message: t('Preparing…'), bytes: 0, total: null }
  views.updateChrome()
  drawTrainerProgress()
  try {
    const next = action === 'update'
      ? await invoke<TrainerStatus>('trainer_update', { leowenyaExe })
      : await invoke<TrainerStatus>('trainer_set_enabled', { leowenyaExe, enabled: action === 'enable' })
    state.trainer = next
    setNotice(t(action === 'enable' ? 'Trainer enabled.' : action === 'disable' ? 'Trainer disabled.' : 'Trainer updated.'))
  } catch (error) {
    setNotice(error, true)
    await refreshTrainer(false)
  } finally {
    state.trainerBusy = false
    state.trainerProgress = undefined
    if (state.tab === 'Trainer') views.renderPane()
    else views.updateChrome()
  }
}

const trainerPage: Page = {
  render: renderTrainer,
  restoreFocus: true,
  mounted() {
    drawTrainerProgress()
    el<HTMLButtonElement>('trainer-open-folder')?.addEventListener('click', () => {
      void invoke('open_runtime_folder', { leowenyaExe: state.config.paths.leowenyaExe, id: null })
        .catch(error => setNotice(error, true))
    })
  },
}

export { drawTrainerProgress, refreshTrainer, runTrainerAction, trainerPage }
