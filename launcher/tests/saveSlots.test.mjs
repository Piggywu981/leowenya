import assert from 'node:assert/strict'
import test from 'node:test'
import { saveSlotView } from '../src/saveSlots.ts'
import zhCN from '../src/locales/zh-CN.ts'
import zhTW from '../src/locales/zh-TW.ts'

const autosave = {
  slot: 'SARC0015',
  savedAt: 1798120440,
  nodeName: '公务车',
  autosave: true,
  storyProgress: 66,
  overallProgress: 52,
}

test('a readable story slot shows its localized node name, story progress and overall progress', () => {
  assert.deepEqual(saveSlotView(autosave), {
    slot: 'SARC0015',
    title: '公务车',
    autosave: true,
    savedAt: 1798120440,
    primaryProgress: 66,
    primaryLabel: 'story',
    secondaryProgress: 52,
  })
})

test('manual saves keep their real mission name without an autosave badge', () => {
  const view = saveSlotView({ ...autosave, slot: 'SARC0003', nodeName: ' 公务车 ', autosave: false, savedAt: 1798119929 })
  assert.equal(view.title, '公务车')
  assert.equal(view.autosave, false)
  assert.equal(view.savedAt, 1798119929)
})

test('overall-only, opaque and missing-label slots degrade without inventing a node or percent', () => {
  assert.deepEqual(saveSlotView({ ...autosave, storyProgress: null, overallProgress: 7 }), {
    slot: 'SARC0015', title: '公务车', autosave: true, savedAt: 1798120440,
    primaryProgress: 7, primaryLabel: 'overall', secondaryProgress: null,
  })
  assert.deepEqual(saveSlotView({ slot: 'SARC0009', savedAt: null, nodeName: null, autosave: false, storyProgress: null, overallProgress: null }), {
    slot: 'SARC0009', title: 'SARC0009', autosave: false, savedAt: null,
    primaryProgress: null, primaryLabel: null, secondaryProgress: null,
  })
  const blank = saveSlotView({ ...autosave, nodeName: '   ', overallProgress: null })
  assert.equal(blank.title, 'SARC0015')
  assert.equal(blank.secondaryProgress, null)
})

test('progress percentages are finite whole numbers clamped to the in-game range', () => {
  assert.equal(saveSlotView({ ...autosave, storyProgress: 66.4 }).primaryProgress, 66)
  assert.equal(saveSlotView({ ...autosave, storyProgress: 66.6 }).primaryProgress, 67)
  assert.equal(saveSlotView({ ...autosave, storyProgress: 205 }).primaryProgress, 100)
  assert.equal(saveSlotView({ ...autosave, storyProgress: -3 }).primaryProgress, 0)
  assert.equal(saveSlotView({ ...autosave, storyProgress: Number.NaN }).primaryProgress, 52)
})

test('Chinese save-slot labels explain progress, node type and fallback', () => {
  for (const [key, value] of Object.entries({
    'Save slots': '存档位',
    'Story progress': '剧情进度',
    'Overall progress': '总进度',
    'Autosave': '自动保存',
    'Manual save': '手动存档',
    'Progress unavailable': '无法读取进度',
  })) {
    assert.equal(zhCN[key], value, key)
    assert.equal(typeof zhTW[key], 'string', key)
  }
})
