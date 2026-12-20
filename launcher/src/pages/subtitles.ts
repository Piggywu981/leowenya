import { icons } from '../controls'
import { setNotice } from '../feedback'
import { t } from '../i18n'
import { el, isBusyProcess, leowenyaRootDir, tx } from '../render'
import { state } from '../state'
import { type SubtitleDevice, type SubtitleLibrary, type SubtitleOffset, type SubtitleSettings, type SubtitleSettingsValues, type SubtitleStatus } from '../types'
import { esc } from '../ui'
import { type Page, views } from '../views'
import { invoke } from '@tauri-apps/api/core'

type SubtitlesAction = 'enable' | 'disable'

type Overall = 'on' | 'off' | 'partial' | 'missing' | 'checking'

const MAX_OFFSET_PERCENT = 25

/** Converts the stored window-height fraction to a percentage without float noise. */
function formatOffsetPercent(offset: number): string {
  const percent = Math.round(offset * 10000) / 100
  return String(Object.is(percent, -0) ? 0 : percent)
}

/** Subtitle tab: a single place to see the overlay `.asi`, its ViceHook host and sidecar. */
function overallState(s: SubtitleStatus | undefined): Overall {
  if (state.subtitlesLoading && !s) return 'checking'
  if (!s || !s.root || !s.asiPresent) return 'missing'
  if (!s.asiEnabled) return 'off'
  const librariesOk = s.libraries.length > 0 && s.libraries.every(library => library.ready)
  const ready = s.vicehookEnabled && s.feederPresent && s.pythonPresent && s.resourcesPresent && librariesOk
  return ready ? 'on' : 'partial'
}

function overallText(): string {
  switch (overallState(state.subtitles)) {
    case 'on': return tx('Ready')
    case 'off': return tx('Disabled')
    case 'partial': return tx('Needs repair')
    case 'missing': return tx('Not installed')
    default: return tx('Checking…')
  }
}

function overallDot(): string {
  switch (overallState(state.subtitles)) {
    case 'on': return 'ok'
    case 'off': return 'hollow'
    case 'partial': return 'warn'
    case 'checking': return 'live'
    default: return 'hollow'
  }
}

function row(title: string, detail: string, status: string, dot: string): string {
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
        <span class="component-status" data-status="${esc(status === 'Enabled' || status === 'Verified' || status === 'Ready' ? 'ok' : status === 'Disabled' ? 'off' : status === 'Not installed' ? 'missing' : 'warn')}">${tx(status)}</span>
      </div>
    </article>`
}

function librariesDetail(libraries: SubtitleLibrary[]): string {
  if (!libraries.length) return t('No caption libraries found under _veyra_mod/GameSub.')
  return libraries.map(library => `${library.id} ${library.ready ? '✓' : '—'}`).join(' · ')
}

function captionPreview(caption: string): string {
  if (!caption) return `<span class="subtitles-caption-empty">${tx('No caption yet.')}</span>`
  return esc(caption).split('\n').map(line => `<span class="subtitles-caption-line">${line}</span>`).join('')
}

function liveText(s: SubtitleStatus | undefined): string {
  return s?.engineRunning ? tx('Overlay loaded in game') : tx('Waiting for the game')
}

function renderSettings(s: SubtitleStatus | undefined, root: string | null, settings: SubtitleSettings | undefined): string {
  const heading = `<div class="card-head"><h2 class="card-title" id="subtitles-settings-heading">${tx('Subtitle settings')}</h2></div>`
  if (!root || !settings) {
    return `
      <section class="card trainer-settings" aria-labelledby="subtitles-settings-heading">
        ${heading}
        <p class="runtime-files-note">${tx('Restore the _veyra_mod folder before editing caption settings.')}</p>
      </section>`
  }
  const busy = state.subtitlesBusy || state.subtitlesLoading || state.subtitlesSettingsBusy || state.subtitlesOffsetBusy || isBusyProcess() || !leowenyaRootDir()
  const disabled = busy ? ' disabled' : ''
  const v = settings.values
  const offset = state.subtitlesOffset
  // The overlay polls its offset file while the game runs, so this field stays
  // editable during play; the two sidecar settings above still need a restart.
  const offsetLocked = state.subtitlesBusy || state.subtitlesLoading || state.subtitlesSettingsBusy || state.subtitlesOffsetBusy || !leowenyaRootDir()
  const offsetDisabled = offsetLocked || !offset ? ' disabled' : ''
  const offsetValue = formatOffsetPercent(offset?.offset ?? 0)
  const devices = state.subtitlesDevices
  let deviceOptions = `<option value="auto"${v.device === 'auto' ? ' selected' : ''}>${tx('Auto')}</option>`
  if (devices && devices.length) {
    if (v.device !== 'auto' && !devices.some(device => device.id === v.device)) {
      deviceOptions += `<option value="${esc(v.device)}" selected>${esc(v.device)}</option>`
    }
    deviceOptions += devices
      .map(device => `<option value="${esc(device.id)}"${device.id === v.device ? ' selected' : ''}>${esc(device.name)}</option>`)
      .join('')
  } else if (v.device !== 'auto') {
    deviceOptions = `<option value="${esc(v.device)}" selected>${esc(v.device)}</option>`
  }
  const deviceNote = state.subtitlesDevicesBusy ? tx('Looking for audio output devices…') : ''
  return `
    <section class="card trainer-settings" id="subtitles-settings" aria-labelledby="subtitles-settings-heading">
      ${heading}
      <div class="flat-rows inset">
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><span class="setting-label" id="subtitles-setting-showSource-label">${tx('Bilingual captions')}</span></div>
            <p class="runtime-detail">${tx('Show the original line under the translation. Off keeps Chinese only.')}</p>
          </div>
          <div class="setting-control-cell">
            <span class="switch">
              <input type="checkbox" role="switch" id="subtitles-setting-showSource" data-subtitles-toggle="showSource" aria-labelledby="subtitles-setting-showSource-label"${v.showSource ? ' checked' : ''}${disabled}>
              <span class="switch-track" aria-hidden="true"></span>
            </span>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><label class="setting-label" for="subtitles-setting-device">${tx('Audio capture device')}</label></div>
            <p class="runtime-detail">${tx('The speaker loopback the sidecar listens to. Auto follows the current Windows default output while the game runs; a specific device stays pinned.')}</p>
          </div>
          <div class="setting-control-cell">
            <div class="select-wrap">
              <select id="subtitles-setting-device" class="select-native" data-subtitles-select="device"${disabled || state.subtitlesDevicesBusy ? ' disabled' : ''}>${deviceOptions}</select>
              <span class="select-chevron">${icons.chevron}</span>
            </div>
          </div>
        </div>
        <div class="setting-row">
          <div class="setting-info">
            <div class="setting-label-row"><label class="setting-label" id="subtitles-setting-offset-label" for="subtitles-setting-offset">${tx('Caption vertical offset')}</label></div>
            <p class="runtime-detail">${tx("Percent of the window height. Positive moves captions up, away from the game's own subtitles; negative moves them down.")} ${tx('Applies immediately, even while the game is running.')}</p>
          </div>
          <div class="setting-control-cell">
            <div class="num-wrap has-unit subtitles-offset-wrap">
              <input type="number" class="input" id="subtitles-setting-offset" data-subtitles-offset="offset" value="${esc(offsetValue)}" min="-${MAX_OFFSET_PERCENT}" max="${MAX_OFFSET_PERCENT}" step="0.5" inputmode="decimal" aria-labelledby="subtitles-setting-offset-label"${offsetDisabled}>
              <span class="num-unit" aria-hidden="true">%</span>
            </div>
          </div>
        </div>
      </div>
      <p class="runtime-files-note">${deviceNote ? `${esc(deviceNote)} ` : ''}${tx('Saved to _veyra_mod. Caption offset applies live, and Auto audio keeps following the Windows default output while the game runs; other subtitle settings are read when the game starts.')}</p>
    </section>`
}

function renderSubtitles(): string {
  const root = state.subtitles?.root ?? null
  const s = state.subtitles
  const busy = state.subtitlesBusy || state.subtitlesLoading || state.subtitlesSettingsBusy || state.subtitlesOffsetBusy || isBusyProcess() || !leowenyaRootDir()
  const rootLine = root ? `Veyra · ${esc(root)}` : ''
  const asiOke = !!s?.asiEnabled
  const pythonOk = !!s && s.feederPresent && s.pythonPresent
  const pythonAny = !!s && (s.feederPresent || s.pythonPresent)
  const librariesOk = !!s && s.resourcesPresent && s.libraries.length > 0 && s.libraries.every(library => library.ready)
  const warning = s?.warning ? `<p class="runtime-files-note">${esc(s.warning)}</p>` : ''
  return `
    <div class="runtimes-stack">
      <div class="runtimes-header-bar">
        <div>
          <h2 class="section-title" id="subtitles-heading" tabindex="-1">${tx('Subtitles')}</h2>
          <p class="section-sub">${rootLine || tx('Veyra voice translation shown over the game: the caption plugin, its host and the audio sidecar.')}</p>
        </div>
        <div class="header-actions">
          <span class="dot ${overallDot()}"></span>
          <span class="component-status" data-status="${esc(overallState(s) === 'on' ? 'ok' : overallState(s) === 'off' ? 'off' : overallState(s) === 'missing' ? 'missing' : overallState(s) === 'partial' ? 'warn' : 'checking')}">${overallText()}</span>
          <button type="button" class="btn sm ghost" id="subtitles-recheck" data-action="refresh-subtitles" ${busy ? 'disabled' : ''}>${icons.refresh}${tx('Refresh')}</button>
        </div>
      </div>
      <div class="card runtime-card">
        ${row('gamesub_caption.asi',
          !s?.asiPresent ? t('Not found under mods/.') : asiOke ? t('Caption overlay loaded by ViceHook when the game starts.') : t('Parked as .disabled; enable it to load with the game.'),
          !s?.asiPresent ? 'Not installed' : asiOke ? 'Enabled' : 'Disabled',
          !s?.asiPresent ? 'hollow' : asiOke ? 'ok' : 'hollow')}
        ${row('ViceHook.dll',
          s?.vicehookEnabled ? t('Plugin host under mods/ that loads .asi overlays such as the subtitles.') : t('Disabled. Turn ViceHook.dll on under Mods; the subtitle overlay loads through it.'),
          s?.vicehookEnabled ? 'Enabled' : 'Disabled',
          s?.vicehookEnabled ? 'ok' : 'hollow')}
        ${row(t('Audio sidecar'),
          t('Captures game audio and turns speech into Chinese captions; started by the plugin with the game.'),
          !pythonAny ? 'Not installed' : pythonOk ? 'Verified' : 'Needs repair',
          !pythonAny ? 'hollow' : pythonOk ? 'ok' : 'warn')}
        ${row(t('Caption libraries'),
          librariesDetail(s?.libraries ?? []),
          !s?.resourcesPresent ? 'Not installed' : librariesOk ? 'Verified' : 'Needs repair',
          !s?.resourcesPresent ? 'hollow' : librariesOk ? 'ok' : 'warn')}
      </div>
      ${warning}
      <div class="trainer-actions">
        ${asiOke
          ? `<button type="button" class="btn" data-action="subtitles-disable" ${busy ? 'disabled' : ''}>${tx('Disable')}</button>`
          : `<button type="button" class="btn primary" data-action="subtitles-enable" ${busy || !s?.asiPresent ? 'disabled' : ''}>${tx('Enable')}</button>`}
        <button type="button" class="btn sm ghost" id="subtitles-open-folder" ${!root ? 'disabled' : ''}>${icons.folder}${tx('Open folder')}</button>
      </div>
      <p class="runtime-files-note">${tx('The overlay starts with the game when gamesub_caption.asi is enabled. Disabling renames it to .disabled; nothing is deleted.')}</p>
      <section class="card runtime-card subtitles-live" aria-labelledby="subtitles-live-heading">
        <div class="card-head"><h2 class="card-title" id="subtitles-live-heading">${tx('Live captions')}</h2></div>
        <div class="subtitles-live-row">
          <span class="dot ${s?.engineRunning ? 'ok' : 'hollow'}" id="subtitles-live-dot"></span>
          <span class="subtitles-live-text" id="subtitles-live-text">${liveText(s)}</span>
        </div>
        <p class="runtime-files-note">${tx('The overlay only draws while the game is running.')}</p>
        <div class="subtitles-caption-preview" id="subtitles-caption-preview" aria-live="polite">${captionPreview(s?.caption ?? '')}</div>
      </section>
      ${renderSettings(s, root, state.subtitlesSettings)}
    </div>`
}

function updateSubtitlesLive(): void {
  const s = state.subtitles
  const dot = el('subtitles-live-dot')
  const text = el('subtitles-live-text')
  const preview = el('subtitles-caption-preview')
  const running = !!s?.engineRunning
  if (dot) dot.className = `dot ${running ? 'ok' : 'hollow'}`
  if (text) text.textContent = liveText(s)
  if (preview) {
    const caption = s?.caption ?? ''
    const signature = preview.dataset.caption ?? ''
    if (caption !== signature) {
      preview.dataset.caption = caption
      preview.innerHTML = captionPreview(caption)
    }
  }
}

async function loadSubtitlesDevices(rerender = false): Promise<void> {
  if (state.subtitlesDevicesBusy) return
  state.subtitlesDevicesBusy = true
  if (rerender && state.tab === 'Subtitles') views.renderPane()
  try {
    state.subtitlesDevices = await invoke<SubtitleDevice[]>('subtitles_devices', { config: state.config })
  } catch {
    state.subtitlesDevices = []
  } finally {
    state.subtitlesDevicesBusy = false
    if (state.tab === 'Subtitles' && rerender) views.renderPane()
  }
}

async function refreshSubtitles(rerender = true): Promise<void> {
  if (state.subtitlesSettingsBusy || state.subtitlesOffsetBusy || state.subtitlesBusy) return
  const request = ++state.subtitlesRequest
  state.subtitlesLoading = rerender
  if (rerender && state.tab === 'Subtitles') views.renderPane()
  try {
    const config = state.config
    const [next, settings, offset] = await Promise.all([
      invoke<SubtitleStatus>('subtitles_status', { config }),
      invoke<SubtitleSettings>('subtitles_settings', { config }).catch(() => undefined),
      invoke<SubtitleOffset>('subtitles_offset', { config }).catch(() => undefined),
    ])
    if (request === state.subtitlesRequest) {
      state.subtitles = next
      if (settings) state.subtitlesSettings = settings
      if (offset) state.subtitlesOffset = offset
      if (!state.subtitlesDevices && !state.subtitlesDevicesBusy) {
        state.subtitlesDevicesBusy = true
        void invoke<SubtitleDevice[]>('subtitles_devices', { config })
          .then(devices => { state.subtitlesDevices = devices })
          .catch(() => { state.subtitlesDevices = [] })
          .finally(() => {
            state.subtitlesDevicesBusy = false
            if (state.tab === 'Subtitles' && rerender) views.renderPane()
          })
      }
    }
  } catch (error) {
    if (request === state.subtitlesRequest && rerender) setNotice(error, true)
  } finally {
    if (request === state.subtitlesRequest) {
      state.subtitlesLoading = false
      if (state.tab === 'Subtitles') {
        if (rerender) views.renderPane()
        else updateSubtitlesLive()
      } else {
        views.updateChrome()
      }
    }
  }
}

async function saveSubtitleSetting(field: keyof SubtitleSettingsValues, value: string | boolean): Promise<void> {
  const settings = state.subtitlesSettings
  if (state.subtitlesSettingsBusy || state.subtitlesOffsetBusy || state.subtitlesBusy || state.subtitlesLoading || isBusyProcess()) return
  state.subtitlesSettingsBusy = true
  if (state.tab === 'Subtitles') views.renderPane()
  try {
    const next = await invoke<SubtitleSettings>('subtitles_save_settings', {
      config: state.config,
      values: { ...(settings?.values ?? { showSource: true, device: 'auto' }), [field]: value },
    })
    state.subtitlesSettings = next
    setNotice(t('Subtitle settings saved.'))
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.subtitlesSettingsBusy = false
    if (state.tab === 'Subtitles') views.renderPane()
  }
}

async function saveSubtitleOffset(input: string): Promise<void> {
  if (state.subtitlesOffsetBusy || state.subtitlesSettingsBusy || state.subtitlesBusy || state.subtitlesLoading) return
  const text = input.trim()
  const percent = Number(text)
  if (!text || !Number.isFinite(percent) || percent < -MAX_OFFSET_PERCENT || percent > MAX_OFFSET_PERCENT) {
    setNotice(t('Enter a percentage between -25 and 25.'), true)
    if (state.tab === 'Subtitles') views.renderPane()
    return
  }
  state.subtitlesOffsetBusy = true
  if (state.tab === 'Subtitles') views.renderPane()
  try {
    const next = await invoke<SubtitleOffset>('subtitles_save_offset', {
      config: state.config,
      offset: percent / 100,
    })
    state.subtitlesOffset = next
    setNotice(t('Caption offset saved.'))
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.subtitlesOffsetBusy = false
    if (state.tab === 'Subtitles') views.renderPane()
  }
}

async function runSubtitlesAction(action: SubtitlesAction): Promise<void> {
  if (state.subtitlesBusy || state.subtitlesLoading || state.subtitlesSettingsBusy || state.subtitlesOffsetBusy || isBusyProcess()) return
  state.subtitlesBusy = true
  setNotice()
  views.updateChrome()
  if (state.tab === 'Subtitles') views.renderPane()
  try {
    const next = await invoke<SubtitleStatus>('subtitles_set_enabled', { config: state.config, enabled: action === 'enable' })
    state.subtitles = next
    state.subtitlesRequest++
    setNotice(t(action === 'enable' ? 'Subtitle overlay enabled.' : 'Subtitle overlay disabled.'))
  } catch (error) {
    setNotice(error, true)
  } finally {
    state.subtitlesBusy = false
    try {
      state.subtitles = await invoke<SubtitleStatus>('subtitles_status', { config: state.config })
    } catch {
      // Keep the last known status; the notice already reports the failure.
    }
    if (state.tab === 'Subtitles') views.renderPane()
    else views.updateChrome()
  }
}

const subtitlesPage: Page = {
  render: renderSubtitles,
  restoreFocus: true,
  mounted() {
    el<HTMLButtonElement>('subtitles-open-folder')?.addEventListener('click', () => {
      void invoke('subtitles_open_folder', { config: state.config }).catch(error => setNotice(error, true))
    })
  },
}

export { loadSubtitlesDevices, refreshSubtitles, runSubtitlesAction, saveSubtitleOffset, saveSubtitleSetting, subtitlesPage, updateSubtitlesLive }
