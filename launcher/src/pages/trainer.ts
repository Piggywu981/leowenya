import { icons } from '../controls'
import { setNotice } from '../feedback'
import { t } from '../i18n'
import { el, formatBytes, isBusyProcess, leowenyaRootDir, tx } from '../render'
import { state } from '../state'
import { type TrainerSettings, type TrainerSettingsValues, type TrainerStatus } from '../types'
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

/** Editable subset of `mods/Kerosene/settings.ini` (the trainer's own menu). */
function renderTrainerSettings(): string {
  const settings = state.trainerSettings
  if (!settings?.exists) {
    return `
      <section class="card trainer-settings" aria-labelledby="trainer-settings-heading">
        <div class="card-head"><h2 class="card-title" id="trainer-settings-heading">${tx('Trainer settings')}</h2></div>
        <p class="runtime-files-note">${tx('Install the trainer before editing its settings.')}</p>
      </section>`
  }
  const locked = state.trainerBusy || state.trainerLoading || state.trainerSettingsBusy || isBusyProcess() || !leowenyaRootDir()
  const disabled = locked ? ' disabled' : ''
  const keyRow = (field: keyof TrainerSettingsValues, label: string, value: string): string => `
    <div class="setting-row">
      <div class="setting-info">
        <div class="setting-label-row"><label class="setting-label" for="trainer-setting-${field}">${esc(label)}</label></div>
      </div>
      <div class="setting-control-cell">
        <input type="text" class="input trainer-key-input" id="trainer-setting-${field}" data-trainer-input="${field}" value="${esc(value)}" maxlength="32" spellcheck="false" autocomplete="off"${disabled}>
      </div>
    </div>`
  const toggleRow = (field: keyof TrainerSettingsValues, label: string, checked: boolean): string => `
    <div class="setting-row">
      <div class="setting-info">
        <div class="setting-label-row"><span class="setting-label" id="trainer-setting-${field}-label">${esc(label)}</span></div>
      </div>
      <div class="setting-control-cell">
        <span class="switch">
          <input type="checkbox" role="switch" id="trainer-setting-${field}" data-trainer-toggle="${field}" aria-labelledby="trainer-setting-${field}-label"${checked ? ' checked' : ''}${disabled}>
          <span class="switch-track" aria-hidden="true"></span>
        </span>
      </div>
    </div>`
  const v = settings.values
  const languageOptions = settings.languages
    .map(code => `<option value="${esc(code)}"${code === v.language ? ' selected' : ''}>${esc(code)}</option>`)
    .join('')
  return `
      <section class="card trainer-settings" id="trainer-settings" aria-labelledby="trainer-settings-heading">
        <div class="card-head"><h2 class="card-title" id="trainer-settings-heading">${tx('Trainer settings')}</h2></div>
        <div class="flat-rows inset">
          ${keyRow('menuKey', tx('Menu key'), v.menuKey)}
          ${keyRow('cleanKey', tx('Clean key'), v.cleanKey)}
          ${keyRow('ghostKey', tx('Ghost key'), v.ghostKey)}
          ${keyRow('noclipKey', tx('Noclip key'), v.noclipKey)}
          ${keyRow('firstPersonKey', tx('First-person key'), v.firstPersonKey)}
          <div class="setting-row">
            <div class="setting-info">
              <div class="setting-label-row"><label class="setting-label" for="trainer-setting-language">${tx('Trainer language')}</label></div>
            </div>
            <div class="setting-control-cell">
              <div class="select-wrap">
                <select id="trainer-setting-language" class="select-native" data-trainer-select="language"${disabled}>${languageOptions}</select>
                <span class="select-chevron">${icons.chevron}</span>
              </div>
            </div>
          </div>
          ${toggleRow('rememberOptions', tx('Remember options'), v.rememberOptions)}
          ${toggleRow('showHints', tx('Show hints'), v.showHints)}
          ${toggleRow('pricedownHeadings', tx('Pricedown headings'), v.pricedownHeadings)}
          ${toggleRow('experimental', tx('Experimental features'), v.experimental)}
          ${toggleRow('updateCheck', tx('Update check'), v.updateCheck)}
        </div>
        <p class="runtime-files-note">${tx('Kerosene reads settings.ini while the game is closed; changes here save immediately.')}</p>
      </section>`
}

function renderTrainer(): string {
  const root = leowenyaRootDir()
  const tr = state.trainer
  const busy = state.trainerBusy || state.trainerLoading || state.trainerSettingsBusy || isBusyProcess() || !root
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
      ${renderTrainerSettings()}
    </div>`
}

function drawTrainerProgress(): void {
  const slot = el('trainer-progress-slot')
  const recheck = el<HTMLButtonElement>('trainer-recheck')
  if (recheck) {
    recheck.disabled = state.trainerBusy || state.trainerLoading || state.trainerSettingsBusy || !leowenyaRootDir()
  }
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
  if (state.trainerSettingsBusy) return
  const request = ++state.trainerRequest
  state.trainerLoading = true
  if (rerender && state.tab === 'Trainer') views.renderPane()
  try {
    const leowenyaExe = state.config.paths.leowenyaExe
    const [next, settings] = await Promise.all([
      invoke<TrainerStatus>('trainer_status', { leowenyaExe }),
      invoke<TrainerSettings>('trainer_settings', { leowenyaExe }).catch(() => undefined),
    ])
    if (request === state.trainerRequest) {
      state.trainer = next
      if (settings) state.trainerSettings = settings
    }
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

async function saveTrainerSetting(field: keyof TrainerSettingsValues, value: string | boolean): Promise<void> {
  const settings = state.trainerSettings
  const leowenyaExe = state.config.paths.leowenyaExe
  if (!settings?.exists || state.trainerSettingsBusy || state.trainerBusy || state.trainerLoading
    || isBusyProcess() || !leowenyaExe) return
  state.trainerSettingsBusy = true
  if (state.tab === 'Trainer') views.renderPane()
  try {
    const next = await invoke<TrainerSettings>('trainer_save_settings', {
      leowenyaExe,
      values: { ...settings.values, [field]: value },
    })
    state.trainerSettings = next
    setNotice(t('Trainer settings saved.'))
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.trainerSettingsBusy = false
    if (state.tab === 'Trainer') views.renderPane()
  }
}

async function runTrainerAction(action: TrainerAction): Promise<void> {
  if (state.trainerBusy || state.trainerLoading || state.trainerSettingsBusy || isBusyProcess() || !state.config.paths.leowenyaExe) return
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
  } finally {
    state.trainerBusy = false
    state.trainerProgress = undefined
    state.trainerLoading = true
    try {
      const [next, settings] = await Promise.all([
        invoke<TrainerStatus>('trainer_status', { leowenyaExe }),
        invoke<TrainerSettings>('trainer_settings', { leowenyaExe }).catch(() => undefined),
      ])
      state.trainer = next
      if (settings) state.trainerSettings = settings
    } catch {
      // Keep the last known status; the notice already reports the failure.
    } finally {
      state.trainerLoading = false
      if (state.tab === 'Trainer') views.renderPane()
      else views.updateChrome()
    }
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

export { drawTrainerProgress, refreshTrainer, runTrainerAction, saveTrainerSetting, trainerPage }
