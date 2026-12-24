import assert from 'node:assert/strict'
import test from 'node:test'
import { downloadProgressDetails, formatEta, formatProgressEvent } from '../src/downloadProgress.ts'
import zhCN from '../src/locales/zh-CN.ts'
import zhTW from '../src/locales/zh-TW.ts'

const mib = bytes => `${(bytes / 1048576).toFixed(1)} MiB`
const translate = (source, ...args) => source.replace(/\{(\d+)\}/g, (_, i) => String(args[Number(i)]))

test('download ETA rounds up to whole seconds and switches to hours when needed', () => {
  assert.equal(formatEta(0), '00:00')
  assert.equal(formatEta(0.01), '00:01')
  assert.equal(formatEta(59.1), '01:00')
  assert.equal(formatEta(125), '02:05')
  assert.equal(formatEta(3600), '1:00:00')
  assert.equal(formatEta(3725), '1:02:05')
  assert.equal(formatEta(-5), '00:00')
})

test('subtitle progress shows cumulative size, smoothed speed and whole-download ETA', () => {
  assert.deepEqual(downloadProgressDetails({
    bytes: 1_073_741_824,
    total: 3_669_789_087,
    speedBps: 12_582_912,
    etaSeconds: 206.2,
  }, mib, translate), [
    '1024.0 MiB / 3499.8 MiB',
    '12.0 MiB/s',
    '03:27 left',
  ])
})

test('small runtime progress stays size-only and invalid rates are omitted', () => {
  assert.deepEqual(downloadProgressDetails({ bytes: 1024, total: 2048 }, mib, translate), ['0.0 MiB / 0.0 MiB'])
  assert.deepEqual(downloadProgressDetails({ bytes: 1024, total: null, speedBps: 0, etaSeconds: -1 }, mib, translate), ['0.0 MiB'])
  assert.deepEqual(downloadProgressDetails({ bytes: 0, total: null, speedBps: Number.NaN, etaSeconds: Number.POSITIVE_INFINITY }, mib, translate), [])
})

test('Chinese launchers localize the remaining-time label', () => {
  assert.equal(zhCN['{0} left'], '剩余 {0}')
  assert.equal(zhTW['{0} left'], '剩餘 {0}')
})

test('numbered download events show part, cumulative bytes, smoothed speed and whole-download ETA', () => {
  assert.equal(formatProgressEvent({
    message: 'Downloading part 2/2',
    step: 4,
    steps: 12,
    detail: 'Leowenya-Subtitles.zip.002',
    bytes: 2_147_483_648,
    total: 3_669_789_087,
    speedBps: 12_582_912,
    etaSeconds: 121,
  }, mib, translate), '[4/12] Downloading part 2/2 · Leowenya-Subtitles.zip.002 · 2048.0 MiB / 3499.8 MiB · 12.0 MiB/s · 02:01 left')
})

test('extraction events expose file and byte counts instead of a generic installing message', () => {
  const update = {
    message: 'Extracting subtitle files',
    step: 8,
    steps: 12,
    bytes: 1_073_741_824,
    total: 6_967_654_458,
    filesDone: 812,
    filesTotal: 2032,
  }
  assert.equal(formatProgressEvent(update, mib, translate),
    '[8/12] Extracting subtitle files · 1024.0 MiB / 6644.9 MiB · 812/2032 files')
  assert.deepEqual(downloadProgressDetails(update, mib, translate),
    ['1024.0 MiB / 6644.9 MiB', '812/2032 files'])
})

test('Chinese catalog covers every numbered subtitle installation event', () => {
  const messages = [
    'Checking subtitle package', 'Downloading part 1/2', 'Verifying part 1/2',
    'Downloading part 2/2', 'Verifying part 2/2', 'Joining subtitle parts',
    'Verifying complete subtitle package', 'Extracting subtitle files',
    'Preserving saved settings and caption offset', 'Committing subtitle component',
    'Enabling subtitle overlay and host', 'Subtitle installation complete',
  ]
  for (const message of messages) {
    assert.equal(typeof zhCN[message], 'string', message)
    assert.notEqual(zhCN[message], message, message)
  }
  assert.equal(zhCN['{0}/{1} files'], '{0}/{1} 个文件')
})
