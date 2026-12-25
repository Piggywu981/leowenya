import assert from 'node:assert/strict'
import test from 'node:test'
import { setImmediate as tick } from 'node:timers/promises'
import { Script } from 'node:vm'
import ts from 'typescript'
import { launcherScript, statements } from './launcher-source.mjs'
import { saveSlotView } from '../src/saveSlots.ts'

// Exercise the launcher handlers with deferred IPC and no native dialogs or file access.
const names = ['formerFolders', 'rememberFolder', 'useSaveSource', 'clearSaveSourcesNotice', 'redrawSaves', 'saveError', 'otherProfiles', 'saveSlotRow', 'saveReason', 'backupRow', 'saveDate', 'slotCount', 'saveChangesBlocked', 'changeSaves',
  'rememberBackup', 'importSaveSource', 'isBusyProcess', 'refreshSetup', 'shaderFolderIssue', 'refreshPcChecks', 'refreshSaveSources', 'renderSaves', 'setNotice', 'runAction', 'runSaveAction', 'changePath', 'savePath',
  'slotSetKey', 'slotLaunchAttrs', 'slotCards', 'expandedSlots', 'normalSavePath', 'selectedSlotRecord', 'rememberSelectedSlot', 'clearSelectedSlot', 'isSelectedSet', 'isSelectedSlot']
const handlers = statements.filter(node => ts.isFunctionDeclaration(node) && names.includes(node.name?.text))
assert.equal(handlers.length, names.length)
const script = new Script(launcherScript(`const FOLDERS_KEY = 'leowenya-data-folders', SELECTED_SLOT_KEY = 'leowenya-selected-save-slot'\nconst slotSets = new Map(), openSlotSets = new Set()\n` + handlers.map(node => node.getText().replace(/^export /, '')).join('\n')), { filename: 'launcher:save-picker' })

const automatic = { dataDir: 'source', label: 'Automatic', slots: 1, otherProfiles: 0, chosen: false, importable: true, checked: true }
const chosen = { ...automatic, label: 'Chosen folder', chosen: true }

function fixture() {
  const requests = []
  const kept = {}
  const state = {
    kept, localStorage: { getItem: key => kept[key] ?? null, setItem: (key, value) => { kept[key] = value }, removeItem: key => { delete kept[key] } },
    config: { paths: { dataDir: 'A' }, launch: {} }, tab: 'Saves', requests,
    setupLoading: false, setupBusy: null, setupResults: {}, saveSources: [automatic],
    savesExtra: null, saveSourcesRequest: 0, saveSourcesNotice: undefined, notice: undefined,
    updateInstalling: false, updateRevision: 0, cacheEdit: undefined, pathStates: { cacheDir: { state: 'ok' } },
    settingsRequest: 0, pathFields: [], icons: {},
    bindingsRevision: 0, bindingsState: { keys: {} }, bindingsSource: { path: 'A/bindings.ini' },
    bindingsLoading: false, capturingBind: null, bindingsReloads: 0,
    document: {}, getLanguage: () => 'en', settingValue: () => '', t: key => 'translated ' + key, tx: key => key, listSeparator: () => ', ', esc: String, backendText: String, saveSlotView,
    el() {}, renderNotice() {}, updateSetupBadge() {}, updateSystemBadge() {}, flushPendingWrites() {},
    // Like the real one: a staged value counts only once it is written.
    saveConfig: async (_label, edit) => { await state.write?.(); if (edit) state.config.paths[edit.key] = edit.value },
    refreshSettings() {}, refreshDisplays() {}, refreshReady() {}, updateChrome() { state.refreshedChrome = true }, renderPane() { state.html = state.renderSaves() },
    refreshBindings() { state.bindingsReloads++ },
    open: async () => state.pick,
    save: async () => state.savePath,
    currentSaves: async dataDir => ({ path: dataDir, slots: 2, newest: null }),
    listSaveBackups: async () => state.backups ?? [],
    findSaves: (dataDir, extra, previous) => state.invoke('find_saves', { dataDir, extra, previous }),
    checkSaveFolder: (dataDir, source) => state.invoke('check_save_folder', { dataDir, source }),
    confirmUseFolder: async (...args) => { state.confirmed = args; return true },
    previewSaveImport: (dataDir, source) => state.invoke('preview_save_import', { dataDir, source }),
    confirmSaveImport: async preview => { state.confirmed = preview; return true },
    importSaves: (preview, label) => state.invoke('import_save_slots', { preview, label }),
    exportSaveBundle: (dataDir, path) => state.invoke('export_save_bundle', { dataDir, path }),
    previewSaveBundle: (dataDir, path) => state.invoke('preview_save_bundle', { dataDir, path }),
    importSaveBundle: preview => state.invoke('import_save_bundle', { preview }),
    confirmSaveRestore: async () => true,
    confirmSaveSlotLaunch: async (...args) => { state.confirmedSlot = args; return state.confirmSlot !== false },
    listSaveSlots: (dataDir, source) => state.invoke('list_save_slots', { dataDir, source }),
    activateSaveSlot: (dataDir, source, slot) => state.invoke('activate_save_slot', { dataDir, source, slot }),
    launchProcess: async kind => { state.launched = kind },
    restoreSaves: (dataDir, backupId) => state.invoke('restore_saves', { dataDir, backupId }),
    backupSaves: dataDir => state.invoke('backup_saves', { dataDir }),
    openSavesFolder: (dataDir, backupId) => state.invoke('open_saves_folder', { dataDir, backupId }),
    invoke(command, args) {
      const request = Promise.withResolvers()
      requests.push({ command, args, ...request })
      return request.promise
    },
  }
  script.runInNewContext(state)
  state.renderPane()
  return state
}

async function browse(s, path) {
  s.pick = path
  const done = s.runAction('saves-browse')
  await tick()
  const scan = s.requests.at(-1)
  assert.equal(scan.command, 'find_saves')
  assert.equal(scan.args.extra, path)
  assert.equal(scan.args.previous, null)
  assert.doesNotMatch(s.html, /data-action="saves-import"/)
  return { scan, done }
}

// The search of the other folders starts once the picked one is answered.
async function searched(s, sources) {
  await tick()
  const search = s.requests.at(-1)
  assert.equal(search.command, 'find_saves')
  assert.deepEqual([...search.args.previous], [])
  search.resolve(sources)
}

test('a pick during startup reports a miss despite automatic saves, then clears only its own warning', async () => {
  const s = fixture()
  const startup = s.refreshSetup()
  const [checks, old] = s.requests
  const bad = await browse(s, 'invalid')
  bad.scan.resolve([])
  await searched(s, [automatic])
  await bad.done
  assert.match(s.notice.text, /^translated No saves found in that folder/)
  assert.match(s.html, /Automatic/)
  const good = await browse(s, 'source')
  good.scan.resolve([chosen])
  await tick()
  // Shown and usable while the search still runs.
  assert.match(s.html, /Chosen folder[^]*data-action="saves-use"/)
  await searched(s, [chosen, automatic])
  await good.done
  assert.equal(s.notice, undefined)
  old.resolve([])
  checks.resolve([])
  await startup
  assert.equal(s.refreshedChrome, true)
  assert.match(s.html, /Chosen folder/)
  assert.equal(s.notice, undefined)

  const stale = await browse(s, 'older')
  const latest = await browse(s, 'newer')
  s.setNotice('unrelated', true)
  latest.scan.resolve([chosen])
  await searched(s, [chosen])
  await latest.done
  stale.scan.reject('stale error')
  await stale.done
  assert.equal(s.notice.text, 'unrelated')
  assert.match(s.html, /Chosen folder/)
})

test('startup names an old shader folder and never covers another notice', async () => {
  for (const earlier of [undefined, 'unrelated']) {
    const s = fixture()
    if (earlier) s.setNotice(earlier)
    const startup = s.refreshSetup()
    const [checks, sources] = s.requests
    sources.resolve([])
    checks.resolve([{ id: 'shader-folder', status: 'bad', fix: 'Use bundled shaders', detail: 'The selected shader folder F:/old holds files.' }])
    await startup
    assert.equal(s.notice.text, earlier ?? 'The selected shader folder F:/old holds files.')
    if (!earlier) assert.equal(s.notice.actions[0].action, 'setup-shader-folder')
  }
})

test('a finished save replaces the destination, and the old folder and its buttons count until then', async () => {
  const s = fixture()
  s.tab = 'Settings'
  const write = Promise.withResolvers()
  s.write = () => write.promise
  const change = s.changePath('dataDir', 'B')
  s.tab = 'Saves'
  const stale = s.refreshSaveSources()
  const [validation, oldScan] = s.requests
  validation.resolve()
  await tick()
  assert.match(s.html, /data-action="saves-open" data-destination="A"/)
  assert.doesNotMatch(s.html, /data-destination="B"/)
  write.resolve()
  await change
  assert.match(s.html, /data-action="saves-open" data-destination="B" title="B"/)
  assert.doesNotMatch(s.html, /data-action="saves-import"/)
  const fresh = s.requests.at(-1)
  assert.equal(fresh.command, 'find_saves')
  assert.equal(fresh.args.dataDir, 'B')
  fresh.resolve([automatic])
  await tick()
  oldScan.resolve([])
  await stale
  assert.match(s.html, /data-destination="B"/)
  await s.runAction('saves-import', { dataset: { source: 'source', destination: 'A' } })
  assert.equal(s.requests.length, 3)
})

const use = { dataset: { source: 'source', destination: 'A' } }

test('using another folder checks it, changes only the setting and lists the old folder', async () => {
  const s = fixture()
  s.savesExtra = 'source'
  const done = s.runAction('saves-use', use)
  await tick()
  assert.deepEqual([s.confirmed[0], s.confirmed[1].slots, s.confirmed[2]], ['A', 2, automatic])
  assert.equal(s.requests.at(-1).command, 'check_save_folder')
  s.requests.at(-1).resolve()
  await tick()
  assert.equal(s.requests.at(-1).command, 'check_path')
  s.requests.at(-1).resolve()
  await done
  assert.equal(s.config.paths.dataDir, 'source')
  const scan = s.requests.at(-1)
  assert.deepEqual([scan.command, scan.args.dataDir, scan.args.extra, [...scan.args.previous]], ['find_saves', 'source', null, ['A']])
  assert.match(s.notice.text, /Your earlier saves remain/)
  assert.deepEqual(s.requests.map(request => request.command), ['check_save_folder', 'check_path', 'find_saves'])
})

test('a switch that is cancelled or fails at any step keeps the old folder', async () => {
  const steps = {
    cancelled: s => { s.confirmUseFolder = async () => false },
    'other tab': s => { s.confirmUseFolder = async () => { s.tab = 'System'; return true } },
    check_save_folder: () => {},
    check_path: () => {},
    'disk full': s => { s.write = async () => { throw 'disk full' } },
  }
  for (const [step, prepare] of Object.entries(steps)) {
    const s = fixture()
    prepare(s)
    const bindings = s.bindingsState
    const done = s.runAction('saves-use', use)
    for (const command of ['check_save_folder', 'check_path']) {
      await tick()
      const request = s.requests.find(entry => entry.command === command)
      if (step === command) request.reject('refused')
      else request?.resolve()
    }
    await done
    assert.equal(s.config.paths.dataDir, 'A', step)
    assert.deepEqual(s.kept, {}, step)
    assert.equal(s.bindingsState, bindings, step)
    assert.equal(s.setupBusy, null, step)
    assert.ok(!s.requests.some(request => request.command === 'find_saves'), step)
    if (!['cancelled', 'other tab'].includes(step)) assert.ok(s.notice.error, step)
  }
})

test('a switch stays busy until it is written and looks once more right before that', async () => {
  const changes = {
    none() {},
    tab(s) { s.tab = 'System' },
    folder(s) { s.config.paths.dataDir = 'B' },
    game(s) { s.process = { active: true } },
  }
  for (const [name, change] of Object.entries(changes)) {
    const s = fixture()
    const busy = []
    s.write = () => { busy.push(s.setupBusy) }
    s.flushPendingWrites = async () => change(s)
    const done = s.runAction('saves-use', use)
    await tick()
    s.requests.at(-1).resolve()
    await tick()
    const check = s.requests.at(-1)
    assert.equal(check.command, 'check_path')
    assert.equal(s.setupBusy, 'saves-preview', name)
    check.resolve()
    await done
    assert.deepEqual(busy, name === 'none' ? ['saves-preview'] : [], name)
    assert.equal(s.config.paths.dataDir, { none: 'source', folder: 'B' }[name] ?? 'A', name)
    assert.equal(s.setupBusy, null, name)
  }
})

test('a folder without a save the game shows keeps its path and points to the settings', () => {
  const s = fixture()
  const row = { ...automatic, label: 'Used before', slots: 0, newest: 0, importable: false }
  for (const [src, text] of [[row, /No story saves yet/], [{ ...row, checked: false }, /Not checked/],
    [{ ...row, otherProfiles: 2 }, /belong to another player profile/]]) {
    s.saveSources = [src]
    const html = s.renderSaves()
    assert.match(html, text)
    assert.match(html, /save-path">source<[^]*data-jump-settings="launcher" data-focus-path="dataDir"/)
    assert.doesNotMatch(html, /data-action="saves-(use|import)"|Newest save|Import is only possible/)
  }
})

test('import is offered only for a folder without saves, and a lost folder points at its backup', () => {
  const s = fixture()
  assert.match(s.html, /data-action="saves-import"[^]*data-action="saves-use"/)
  assert.doesNotMatch(s.html, /Import is only possible/)
  s.saveSources = [{ ...automatic, importable: false }]
  assert.doesNotMatch(s.renderSaves(), /data-action="saves-import"/)
  assert.match(s.renderSaves(), /Import is only possible[^]*data-action="saves-use"/)

  const hint = /There are no readable saves here/
  const backups = [{ id: 'damaged', slots: 4, readable: 0, created: 3, reason: 'Before import' }, { id: 'full', slots: 4, readable: 4, created: 2, reason: 'Manual backup' }]
  s.saveOverview = { dataDir: 'A', current: { slots: 0, newest: null }, backups }
  assert.match(s.renderSaves(), hint)
  s.saveOverview.current.slots = 1
  assert.doesNotMatch(s.renderSaves(), hint)
  s.saveOverview = { dataDir: 'A', current: { slots: 0, newest: null }, backups: backups.slice(0, 1) }
  assert.doesNotMatch(s.renderSaves(), hint)
  assert.deepEqual(s.requests, [])
})

test('a data folder change refreshes only bindings that follow the default location', async () => {
  for (const file of ['', 'custom.ini', 'missing.ini']) {
    const s = fixture()
    s.config.paths.bindings = file
    const pinned = file === 'custom.ini'
    if (pinned) s.bindingsSource.path = file
    const initial = s.bindingsState
    const change = s.changePath('dataDir', 'B')
    s.requests.at(-1).resolve()
    assert.ok(await change)
    assert.equal(s.bindingsState, pinned ? initial : undefined)
    assert.equal(s.bindingsReloads, pinned ? 0 : 1)
    s.requests.at(-1).resolve([automatic])
    await tick()
  }
})

test('first-run confirmation updates the live status before import settles', async () => {
  const s = fixture()
  s.tab = 'Play'
  const live = { textContent: 'Checking…' }
  s.el = id => id === 'setup-import-status' ? live : null
  const decision = Promise.withResolvers()
  s.confirmSaveImport = () => decision.promise
  const done = s.importSaveSource(automatic)
  s.requests[0].resolve({ source: 'source', dataDir: 'A' })
  await tick()
  assert.equal(live.textContent, 'Checking…')
  decision.resolve(true)
  await tick()
  assert.equal(s.requests[1].command, 'import_save_slots')
  assert.equal(s.setupBusy, 'saves-import')
  assert.equal(live.textContent, 'translated Importing saves…')
  s.requests[1].resolve({ message: 'Imported', slots: 1 })
  await done
  assert.equal(s.setupBusy, null)
  s.requests.at(-1).resolve([])
})

test('import success and late errors belong only to the original source and destination', async () => {
  const s = fixture()
  const button = { dataset: { source: 'source', destination: 'A' } }
  const imported = s.runAction('saves-import', button)
  const first = s.requests.at(-1)
  assert.equal(first.command, 'preview_save_import')
  assert.equal(first.args.dataDir, 'A')
  const preview = { dataDir: 'A', source: 'source', slots: 1, replacedSlots: [] }
  first.resolve(preview)
  await tick()
  const commit = s.requests.at(-1)
  assert.equal(commit.command, 'import_save_slots')
  assert.equal(s.confirmed, preview)
  assert.equal(commit.args.preview, preview)
  assert.equal(commit.args.label, automatic.label)
  commit.resolve({ message: 'imported into A', backupId: 'undo-123' })
  await imported
  const refresh = s.requests.at(-1)
  assert.equal(refresh.command, 'find_saves')
  refresh.resolve([automatic])
  await tick()
  assert.equal(s.saveUndo.backupId, 'undo-123')
  assert.match(s.html, /imported into A/)
  const late = s.runAction('saves-import', button)
  s.requests.at(-1).resolve(preview)
  await tick()
  const second = s.requests.at(-1)
  assert.equal(second.command, 'import_save_slots')
  const change = s.changePath('dataDir', 'B')
  s.requests.at(-1).resolve()
  await change
  s.requests.at(-1).resolve([automatic])
  await tick()
  assert.doesNotMatch(s.html, /imported into A/)
  second.reject('late failure for A')
  await late
  assert.doesNotMatch(s.html, /late failure for A/)
  s.config.paths.dataDir = 'A'
  assert.match(s.renderSaves(), /late failure for A/)
  s.saveSources = [{ ...automatic, dataDir: 'different source' }]
  assert.doesNotMatch(s.renderSaves(), /late failure for A/)
})

test('discovery ignores the active directory, isolates read errors and preserves recovery', async () => {
  const s = fixture()
  s.currentSaves = async () => { throw Error('Unreadable current folder') }
  s.backups = [{ id: 'backup', slots: 2, created: 1, reason: 'Manual backup' }]
  const scan = s.refreshSaveSources()
  s.requests.at(-1).resolve([{ ...chosen, dataDir: 'A' }, automatic])
  await scan
  assert.match(s.html, /Unreadable current folder/)
  assert.match(s.html, /data-backup="backup"/)
  assert.match(s.html, /data-source="source"/)
  assert.doesNotMatch(s.html, /data-source="A"/)
  assert.deepEqual(s.saveSources, [automatic])
  await s.runAction('saves-import', { dataset: { source: 'A', destination: 'A' } })
  assert.equal(s.requests.length, 1)
})

test('changing paths, switching tabs, cancellation and double-clicks cannot approve an import', async () => {
  for (const reason of ['path', 'tab', 'cancel', 'running']) {
    const s = fixture()
    const decision = Promise.withResolvers()
    s.confirmSaveImport = () => decision.promise
    const button = { dataset: { source: 'source', destination: 'A' } }
    const done = s.runAction('saves-import', button)
    s.requests.at(-1).resolve({ source: 'source', dataDir: 'A' })
    await tick()
    assert.equal(s.setupBusy, 'saves-preview')
    await s.runAction('saves-import', button)
    if (reason === 'path') s.config.paths.dataDir = 'B'
    if (reason === 'tab') s.tab = 'System'
    if (reason === 'running') s.process = { active: true }
    decision.resolve(reason !== 'cancel')
    await done
    assert.equal(s.setupBusy, null)
    assert.deepEqual(s.requests.map(r => r.command), ['preview_save_import'])
  }
})

test('backup, folder and restore actions use the current inventory and the returned undo ID', async () => {
  const s = fixture()
  const button = { dataset: { destination: 'A' } }
  const backup = s.runAction('saves-backup', button)
  assert.equal(s.requests.at(-1).command, 'backup_saves')
  assert.equal(s.requests.at(-1).args.dataDir, 'A')
  s.backups = [{ id: 'b1', slots: 3, created: 1, reason: 'Manual backup' }]
  s.requests.at(-1).resolve(s.backups[0])
  await backup
  s.requests.at(-1).resolve([])
  await tick()
  assert.match(s.html, /data-backup="b1"/)
  for (const id of [null, 'b1']) {
    button.dataset.backup = id ?? undefined
    const opened = s.runAction('saves-open', button)
    assert.equal(s.requests.at(-1).command, 'open_saves_folder')
    assert.equal(s.requests.at(-1).args.backupId, id)
    s.requests.at(-1).resolve()
    await opened
  }
  const count = s.requests.length
  s.confirmSaveRestore = async () => false
  await s.runAction('saves-restore', button)
  assert.equal(s.requests.length, count)
  s.confirmSaveRestore = async () => true
  await s.runAction('saves-restore', { dataset: { destination: 'A', backup: 'unknown' } })
  assert.equal(s.requests.length, count)
  const restore = s.runAction('saves-restore', button)
  await tick()
  const request = s.requests.at(-1)
  assert.equal(request.command, 'restore_saves')
  assert.equal(request.args.backupId, 'b1')
  assert.equal(request.args.dataDir, 'A')
  s.backups.unshift({ ...s.backups[0], id: 'b2', reason: 'Before restore' })
  request.resolve('b2')
  await restore
  s.requests.at(-1).resolve([])
  await tick()
  assert.equal(s.saveUndo.backupId, 'b2')
  assert.match(s.html, /class="runtime-actions save-undo"[\s\S]*?data-backup="b2"/)
  assert.equal(s.setupBusy, null)
})

test('slot browser reads readable slots from a backup and another save folder without switching saves', async () => {
  const s = fixture()
  s.backups = [{ id: 'b1', slots: 3, readable: 3, created: 100, reason: 'Manual backup' }]
  const slots = [
    { slot: 'SARC0001', savedAt: 90, nodeName: 'Checkpoint', autosave: false, storyProgress: 42, overallProgress: 35 },
    { slot: 'SARC0002', savedAt: 95, nodeName: 'Autosave', autosave: true, storyProgress: 48, overallProgress: 40 },
  ]
  s.saveOverview = {
    dataDir: 'A',
    current: { dataDir: 'A', path: 'A/saves', slots: 2, otherProfiles: 0, newest: 95, label: 'Autosave', slotDetails: slots },
    backups: s.backups,
  }
  s.saveSources = [automatic, chosen]
  s.renderPane()
  assert.match(s.html, /data-action="saves-slots" data-slot-source="backup" data-backup="b1"/)
  assert.match(s.html, /class="btn sm save-slot-launch" data-slot="SARC0002" data-action="saves-launch" data-slot-source="current"/)
  assert.match(s.html, /Launch with this slot/)

  const backup = { dataset: { action: 'saves-slots', destination: 'A', backup: 'b1', slotSource: 'backup' } }
  const show = s.runAction('saves-slots', backup)
  assert.equal(s.setupBusy, null, 'reading slot metadata is not a save mutation')
  let request = s.requests.at(-1)
  assert.equal(request.command, 'list_save_slots')
  assert.deepEqual(JSON.parse(JSON.stringify(request.args)), { dataDir: 'A', source: { kind: 'backup', id: 'b1' } })
  request.resolve(slots)
  await show
  assert.match(s.html, /Launch with this slot/)
  assert.match(s.html, /class="btn sm save-slot-launch" data-slot="SARC0001" data-action="saves-launch" data-slot-source="backup" data-destination="A" data-backup="b1"/)
  assert.equal(s.requests.filter(item => item.command === 'activate_save_slot').length, 0)
  await s.runAction('saves-slots', backup)
  assert.match(s.html, /data-action="saves-slots"[\s\S]*?>Choose a slot</)
  assert.doesNotMatch(s.html, /data-action="saves-launch"[^>]*data-backup="b1"/)

  const folder = { dataset: { action: 'saves-slots', destination: 'A', source: 'source', slotSource: 'folder' } }
  const showFolder = s.runAction('saves-slots', folder)
  request = s.requests.at(-1)
  assert.equal(request.command, 'list_save_slots')
  assert.deepEqual(JSON.parse(JSON.stringify(request.args)), { dataDir: 'A', source: { kind: 'folder', dataDir: 'source' } })
  request.resolve([slots[0]])
  await showFolder
  assert.match(s.html, /class="btn sm save-slot-launch" data-slot="SARC0001" data-action="saves-launch" data-slot-source="folder" data-destination="A" data-source="source"/)
})

test('discovered AppData folders show every story slot immediately as launchable cards', () => {
  const s = fixture()
  const victory = {
    ...automatic, dataDir: 'C:/Users/Player/AppData/Local/victory/data', label: 'Victory (AppData)', slots: 1, newest: 95,
    slotDetails: [{ slot: 'SARC0015', savedAt: 95, nodeName: 'Old checkpoint', autosave: false, storyProgress: 48, overallProgress: 40 }],
  }
  const larp = {
    ...automatic, dataDir: 'C:/Users/Player/AppData/Local/larp/data', label: 'LARP (AppData)', slots: 1, newest: 90,
    slotDetails: [{ slot: 'SARC0015', savedAt: 90, nodeName: 'Earlier checkpoint', autosave: true, storyProgress: 41, overallProgress: 32 }],
  }
  s.saveSources = [victory, larp]
  s.config.paths.dataDir = 'C:/Users/Player/AppData/Local/leowenya/data'
  s.renderPane()
  assert.match(s.html, /Victory \(AppData\)/)
  assert.match(s.html, /LARP \(AppData\)/)
  assert.match(s.html, /class="page-cols save-source-cards"/, 'inline cards use the full-width multi-column layout')
  assert.equal(s.html.match(/class="btn sm save-slot-launch"/g)?.length, 2)
  assert.match(s.html, /Old checkpoint[\s\S]*?data-source="C:\/Users\/Player\/AppData\/Local\/victory\/data"[\s\S]*?Launch with this slot/)
  assert.match(s.html, /Earlier checkpoint[\s\S]*?data-source="C:\/Users\/Player\/AppData\/Local\/larp\/data"[\s\S]*?Launch with this slot/)
  assert.doesNotMatch(s.html, /data-action="saves-slots"/, 'already provided slot cards need no second click to reveal them')
  assert.equal(s.requests.filter(item => item.command === 'list_save_slots').length, 0)
})

test('an inline Victory slot starts without opening or switching to its folder first', async () => {
  const s = fixture()
  const victory = {
    ...automatic, dataDir: 'C:\\Users\\Player\\AppData\\Local\\victory\\data', label: 'Victory (AppData)', slots: 1, newest: 95,
    slotDetails: [{ slot: 'SARC0015', savedAt: 95, nodeName: '序幕', autosave: true, storyProgress: 2, overallProgress: 1 }],
  }
  s.saveSources = [victory]
  s.renderPane()
  const button = {
    dataset: {
      action: 'saves-launch', destination: 'A', slot: 'SARC0015', slotSource: 'folder', source: victory.dataDir,
    },
  }
  const done = s.runAction('saves-launch', button)
  await tick()
  assert.equal(s.confirmedSlot?.[0]?.nodeName, '序幕', 'the inline card must be found and confirmed')
  const activation = s.requests.at(-1)
  assert.equal(activation.command, 'activate_save_slot', 'clicking the inline card must not be a silent no-op')
  assert.deepEqual(JSON.parse(JSON.stringify(activation.args)), {
    dataDir: 'A', source: { kind: 'folder', dataDir: victory.dataDir }, slot: 'SARC0015',
  })
  activation.resolve({ backupId: 'before-victory', slot: 'SARC0015' })
  await tick()
  await done
  assert.equal(s.launched, 'play')
  const selected = JSON.parse(s.localStorage.getItem('leowenya-selected-save-slot'))
  assert.equal(selected.source.kind, 'folder')
  assert.equal(selected.source.dataDir, victory.dataDir)
  assert.equal(selected.slot, 'SARC0015')
})

test('launching a chosen slot confirms first, backs up through IPC, and only then starts the game', async () => {
  for (const reason of ['cancel', 'error']) {
    const s = fixture()
    s.backups = [{ id: 'b1', slots: 3, readable: 3, created: 100, reason: 'Manual backup' }]
    s.saveOverview = {
      dataDir: 'A', current: { dataDir: 'A', path: 'A/saves', slots: 1, otherProfiles: 0, newest: 90, label: 'Checkpoint', slotDetails: [] }, backups: s.backups,
    }
    const back = { dataset: { action: 'saves-slots', destination: 'A', backup: 'b1', slotSource: 'backup' } }
    const opening = s.runAction('saves-slots', back)
    s.requests.at(-1).resolve([{ slot: 'SARC0001', savedAt: 90, nodeName: 'Checkpoint', autosave: false, storyProgress: 42, overallProgress: 35 }])
    await opening
    const button = { dataset: { action: 'saves-launch', destination: 'A', backup: 'b1', slotSource: 'backup', slot: 'SARC0001' } }
    if (reason === 'cancel') {
      s.confirmSlot = false
      await s.runAction('saves-launch', button)
      assert.equal(s.confirmedSlot.length, 2)
      assert.equal(s.requests.at(-1).command, 'list_save_slots')
      assert.equal(s.launched, undefined)
      continue
    }
    const before = s.requests.length
    const done = s.runAction('saves-launch', button)
    await tick()
    assert.equal(s.confirmedSlot[0].slot, 'SARC0001')
    const activation = s.requests.at(-1)
    assert.equal(s.requests.length, before + 1, 'no launch before the save transaction finishes')
    assert.equal(activation.command, 'activate_save_slot')
    assert.deepEqual(JSON.parse(JSON.stringify(activation.args)), { dataDir: 'A', source: { kind: 'backup', id: 'b1' }, slot: 'SARC0001' })
    assert.equal(s.launched, undefined)
    if (reason === 'error') {
      activation.reject('disk full')
      await done
      assert.equal(s.launched, undefined)
      assert.match(String(s.notice?.text), /disk full/)
      assert.equal(s.saveUndo?.backupId, undefined)
      continue
    }
  }

  const s = fixture()
  s.backups = [{ id: 'b1', slots: 3, readable: 3, created: 100, reason: 'Manual backup' }]
  s.saveOverview = {
    dataDir: 'A', current: { dataDir: 'A', path: 'A/saves', slots: 1, otherProfiles: 0, newest: 90, label: 'Checkpoint', slotDetails: [] }, backups: s.backups,
  }
  const opening = s.runAction('saves-slots', { dataset: { destination: 'A', backup: 'b1', slotSource: 'backup' } })
  s.requests.at(-1).resolve([{ slot: 'SARC0001', savedAt: 90, nodeName: 'Checkpoint', autosave: false, storyProgress: 42, overallProgress: 35 }])
  await opening
  const button = { dataset: { destination: 'A', backup: 'b1', slotSource: 'backup', slot: 'SARC0001' } }
  const done = s.runAction('saves-launch', button)
  await tick()
  const activation = s.requests.at(-1)
  const afterConfirm = s.requests.length
  s.backups.unshift({ id: 'b2', slots: 1, readable: 1, created: 110, reason: 'Before launching a save slot' })
  activation.resolve({ backupId: 'b2', slot: 'SARC0001' })
  await tick()
  assert.equal(s.saveUndo.backupId, 'b2')
  assert.equal(s.notice.text, 'translated Launching the selected save slot.')
  const persisted = JSON.parse(s.localStorage.getItem('leowenya-selected-save-slot'))
  assert.deepEqual(JSON.parse(JSON.stringify(persisted)), { dataDir: 'A', source: { kind: 'backup', id: 'b1' }, slot: 'SARC0001' })
  await done
  assert.equal(s.launched, 'play')
  // The activation is ahead of any inventory refresh it triggers.
  assert.equal(s.requests[afterConfirm - 1].command, 'activate_save_slot')
  assert.ok(s.requests.slice(afterConfirm).some(item => item.command === 'find_saves'))
  // The chosen backup is reopened automatically after refresh, so the exact
  // slot card remains visible and marked without highlighting the archive.
  const reopened = s.requests.filter(item => item.command === 'list_save_slots').at(-1)
  assert.deepEqual(JSON.parse(JSON.stringify(reopened.args)), { dataDir: 'A', source: { kind: 'backup', id: 'b1' } })
  reopened.resolve([{ slot: 'SARC0001', savedAt: 90, nodeName: 'Checkpoint', autosave: false, storyProgress: 42, overallProgress: 35 }])
  await tick()
  assert.match(s.html, /class="runtime-row" data-backup-row="b1"/)
  assert.match(s.html, /class="save-slot save-slot-selected" data-slot="SARC0001" data-selected="true"/)
  assert.equal(s.html.match(/class="save-selected-badge"/g)?.length, 1, 'only the selected slot carries a badge')
  assert.doesNotMatch(s.html, /save-set-selected|data-selected="true"[^>]*data-backup-row/)
})

test('a persisted selection highlights only the slot card after reopening the launcher', () => {
  const current = fixture()
  const currentSlots = [
    { slot: 'SARC0001', savedAt: 80, nodeName: 'Old checkpoints', autosave: false, storyProgress: 20, overallProgress: 13 },
    { slot: 'SARC0003', savedAt: 90, nodeName: 'Chosen checkpoint', autosave: false, storyProgress: 42, overallProgress: 35 },
  ]
  current.saveOverview = {
    dataDir: 'A', current: { dataDir: 'A', path: 'A/saves', slots: 2, otherProfiles: 0, newest: 90, label: 'Chosen checkpoint', slotDetails: currentSlots }, backups: [],
  }
  current.localStorage.setItem('leowenya-selected-save-slot', JSON.stringify({ dataDir: 'a', source: { kind: 'current' }, slot: 'SARC0003' }))
  current.renderPane()
  assert.match(current.html, /class="save-current" aria-labelledby="saves-heading"/)
  assert.match(current.html, /class="save-slot save-slot-selected" data-slot="SARC0003" data-selected="true"/)
  assert.match(current.html, /class="save-slot" data-slot="SARC0001" data-selected="false"/)
  assert.equal(current.html.match(/save-slot-selected/g)?.length, 1)
  assert.equal(current.html.match(/class="save-selected-badge"/g)?.length, 1)

  const folder = fixture()
  folder.localStorage.setItem('leowenya-selected-save-slot', JSON.stringify({
    dataDir: 'A', source: { kind: 'folder', dataDir: 'c:\\users\\player\\appdata\\local\\victory\\data\\' }, slot: 'SARC0015',
  }))
  const victory = {
    ...automatic, dataDir: 'C:\\Users\\Player\\AppData\\Local\\victory\\data', label: 'Victory (AppData)', slots: 1, newest: 95,
    slotDetails: [{ slot: 'SARC0015', savedAt: 95, nodeName: '序幕', autosave: true, storyProgress: 2, overallProgress: 1 }],
  }
  const larp = {
    ...automatic, dataDir: 'C:\\Users\\Player\\AppData\\Local\\larp\\data', label: 'LARP (AppData)', slots: 1, newest: 90,
    slotDetails: [{ slot: 'SARC0015', savedAt: 90, nodeName: '序幕', autosave: true, storyProgress: 1, overallProgress: 1 }],
  }
  folder.saveSources = [victory, larp]
  folder.renderPane()
  assert.match(folder.html, /class="runtime-row save-source"[\s\S]*?Victory \(AppData\)/)
  assert.match(folder.html, /data-source="C:\\Users\\Player\\AppData\\Local\\victory\\data"[^>]*>Launch with this slot/)
  assert.match(folder.html, /class="runtime-row save-source"[\s\S]*?LARP \(AppData\)/)
  assert.equal(folder.html.match(/save-slot-selected/g)?.length, 1, 'same SARC id in another archive is not selected')
  assert.equal(folder.html.match(/class="save-selected-badge"/g)?.length, 1)
  assert.doesNotMatch(folder.html, /save-set-selected/, 'archive rows and current header are not highlighted')
})

test('inline discovery failure replaces only the startup save notice and offers data folder repair', async () => {
  for (const unrelated of [false, true]) {
    const s = fixture()
    s.tab = 'Play'
    const startup = s.refreshSaveSources()
    s.requests.at(-1).reject('Folder unavailable')
    await startup
    assert.equal(s.notice, s.saveSourcesNotice)
    assert.equal(s.notice.text, 'Folder unavailable')
    s.tab = 'Saves'
    s.currentSaves = s.listSaveBackups = async () => { throw 'Folder unavailable' }
    const retry = s.refreshSaveSources()
    if (unrelated) s.setNotice('Other error', true)
    s.requests.at(-1).reject('Folder unavailable')
    await retry
    assert.equal(s.notice?.text, unrelated ? 'Other error' : undefined)
    assert.equal(s.saveSourcesNotice, undefined)
    assert.equal(s.html.match(/Folder unavailable/g)?.length, 1)
    assert.match(s.html, /data-action="saves-refresh"/)
    const repair = /data-jump-settings="launcher" data-focus-path="dataDir">Choose data folder/
    assert.match(s.html, repair)
    s.config.paths.dataDir = ''
    assert.match(s.renderSaves(), repair)
  }
})

test('Export saves writes one portable bundle to the chosen file and reports completion', async () => {
  const s = fixture()
  s.savePath = 'D:\\Sync\\My progress.leosave'
  const done = s.runAction('saves-export', { dataset: { destination: 'A' } })
  await tick()
  const request = s.requests.at(-1)
  assert.equal(request.command, 'export_save_bundle')
  assert.deepEqual(JSON.parse(JSON.stringify(request.args)), { dataDir: 'A', path: s.savePath })
  assert.equal(s.setupBusy, 'saves-export')
  assert.match(s.html, /Exporting saves…/)
  request.resolve({ path: s.savePath, bytes: 123456, files: 57, slots: 13, createdAt: 1700000000 })
  await done
  assert.equal(s.setupBusy, null)
  assert.equal(s.notice.text, 'translated Exported {0} saves to {1}.')
  assert.equal(s.requests.filter(item => item.command === 'export_save_bundle').length, 1)
})

test('cancelling the export destination leaves saves and notices untouched', async () => {
  const s = fixture()
  s.savePath = null
  s.setNotice('existing')
  await s.runAction('saves-export', { dataset: { destination: 'A' } })
  assert.equal(s.requests.some(item => item.command === 'export_save_bundle'), false)
  assert.equal(s.notice.text, 'existing')
  assert.equal(s.setupBusy, null)
})

test('Import save bundle previews first, backs up the destination, then imports and clears the old marker', async () => {
  const s = fixture()
  s.localStorage.setItem('leowenya-selected-save-slot', JSON.stringify({ dataDir: 'A', source: { kind: 'current' }, slot: 'SARC0001' }))
  s.pick = 'D:\\Sync\\My progress.leosave'
  const preview = {
    source: s.pick, dataDir: 'A', slots: 2, newest: 200, currentNewest: 100, older: false,
    replacedSlots: [{ profile: 'p', title: 't', name: 'SARC0001' }], archiveSha256: 'a'.repeat(64),
  }
  const done = s.runAction('saves-import-bundle', { dataset: { destination: 'A' } })
  await tick()
  const inspect = s.requests.at(-1)
  assert.equal(inspect.command, 'preview_save_bundle')
  assert.deepEqual(JSON.parse(JSON.stringify(inspect.args)), { dataDir: 'A', path: s.pick })
  inspect.resolve(preview)
  await tick()
  assert.equal(s.confirmed, preview, 'the normal import confirmation describes slots that will be replaced')
  const commit = s.requests.at(-1)
  assert.equal(commit.command, 'import_save_bundle')
  assert.deepEqual(JSON.parse(JSON.stringify(commit.args)), { preview })
  assert.equal(s.setupBusy, 'saves-bundle-import')
  assert.match(s.html, /Importing save bundle…/)
  commit.resolve({ slots: 2, files: 7, backupId: 'backup-before-bundle', message: 'Imported 7 save files' })
  await done
  await tick()
  assert.equal(s.setupBusy, null)
  assert.equal(s.notice.text, 'translated Imported {0} save slots from the bundle.')
  assert.equal(s.localStorage.getItem('leowenya-selected-save-slot'), null)
  assert.equal(s.saveUndo.backupId, 'backup-before-bundle')
})

test('a damaged or foreign bundle reports its error before any import or backup occurs', async () => {
  const s = fixture()
  s.pick = 'D:\\Sync\\broken.leosave'
  const done = s.runAction('saves-import-bundle', { dataset: { destination: 'A' } })
  await tick()
  s.requests.at(-1).reject('This is not a valid Leowenya save bundle.')
  await done
  assert.equal(s.notice.text, 'This is not a valid Leowenya save bundle.')
  assert.equal(s.notice.error, true)
  assert.equal(s.requests.some(item => item.command === 'import_save_bundle'), false)
  assert.equal(s.setupBusy, null)
})
