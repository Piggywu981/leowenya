import assert from 'node:assert/strict'
import test from 'node:test'
import {
  captionBoxGeometry,
  captionPreviewLines,
  formatOffsetReadout,
  formatPercentMetric,
  normalizeOffsetPercent,
  previewOffsetPercent,
} from '../src/captionPreview.ts'

const near = (actual, expected, epsilon = 1e-9) => assert.ok(Math.abs(actual - expected) < epsilon, `${actual} != ${expected}`)

test('offset percentages clamp to the plugin range, round away from zero and ignore bad numbers', () => {
  assert.equal(normalizeOffsetPercent(30), 25)
  assert.equal(normalizeOffsetPercent(-30), -25)
  assert.equal(normalizeOffsetPercent(3.14159), 3.14)
  assert.equal(normalizeOffsetPercent(-2.345), -2.35)
  assert.equal(normalizeOffsetPercent(2.345), 2.35)
  assert.equal(normalizeOffsetPercent(Number.NaN), 0)
  assert.equal(normalizeOffsetPercent(Number.POSITIVE_INFINITY), 0)
  assert.ok(Object.is(normalizeOffsetPercent(-0.00001), 0))
})

test('an in-progress draft moves the preview, while empty, invalid or extreme drafts use the saved offset', () => {
  assert.equal(previewOffsetPercent(undefined, 0.05), 5)
  assert.equal(previewOffsetPercent('', 0.05), 5)
  assert.equal(previewOffsetPercent(' 8.5 ', 0.05), 8.5)
  assert.equal(previewOffsetPercent('-2.345', 0.05), -2.35)
  assert.equal(previewOffsetPercent('30', 0.05), 5)
  assert.equal(previewOffsetPercent('-30', 0.05), 5)
  assert.equal(previewOffsetPercent('abc', 0.05), 5)
  assert.equal(previewOffsetPercent('1e999', 0.05), 5)
  assert.equal(previewOffsetPercent('-0', 0.05), 0)
})

test('the readout carries an explicit plus sign for positive offsets', () => {
  assert.equal(formatOffsetReadout(5), '+5%')
  assert.equal(formatOffsetReadout(2.5), '+2.5%')
  assert.equal(formatOffsetReadout(0), '0%')
  assert.equal(formatOffsetReadout(-2.345), '-2.35%')
  assert.equal(formatOffsetReadout(30), '+25%')
})

test('two sample lines use the plugin default position and hug the two lines', () => {
  const box = captionBoxGeometry(0, true)
  near(box.line1Percent, 70)
  near(box.line2Percent, 74)
  near(box.topPercent, 69.2)
  near(box.heightPercent, 7.2)
  assert.equal(formatPercentMetric(box.topPercent), '69.2%')
  assert.equal(formatPercentMetric(box.heightPercent), '7.2%')
})

test('positive offsets lift both lines and negative offsets lower them', () => {
  const raised = captionBoxGeometry(5, true)
  near(raised.line1Percent, 65)
  near(raised.line2Percent, 69)
  near(raised.topPercent, 64.2)
  near(raised.heightPercent, 7.2)
  const lowered = captionBoxGeometry(-2.35, true)
  near(lowered.line1Percent, 72.35)
  near(lowered.line2Percent, 76.35)
  near(lowered.topPercent, 71.55)
  near(lowered.heightPercent, 7.2)
})

test('the backend clamps mirror the overlay at both ends of the offset range', () => {
  const high = captionBoxGeometry(25, true)
  near(high.line1Percent, 45)
  near(high.line2Percent, 49)
  near(high.topPercent, 44.2)
  near(high.heightPercent, 7.2)
  const low = captionBoxGeometry(-25, true)
  near(low.line1Percent, 94)
  near(low.line2Percent, 95)
  near(low.topPercent, 93.2)
  near(low.heightPercent, 4.2)
  assert.equal(captionBoxGeometry(40, true).topPercent, high.topPercent)
})

test('a single line removes the second line and its 0.4% vertical pitch', () => {
  for (const [percent, twoLineHeight] of [[-25, 4.2], [0, 7.2], [5, 7.2], [25, 7.2]]) {
    const one = captionBoxGeometry(percent, false)
    const two = captionBoxGeometry(percent, true)
    near(two.heightPercent, twoLineHeight)
    near(one.topPercent, two.topPercent)
    near(one.line2Percent - one.line1Percent, percent === -25 ? 1 : 4)
    near(one.heightPercent, 3.6)
  }
})

test('sample captions follow the bilingual switch and real captions replace both samples', () => {
  assert.deepEqual(captionPreviewLines('', true, '译文', 'Original'), { lines: ['译文', 'Original'], live: false })
  assert.deepEqual(captionPreviewLines('', false, '译文', 'Original'), { lines: ['译文'], live: false })
  assert.deepEqual(captionPreviewLines('第一行\r\nSecond line\r\nIgnored third', false, '译文', 'Original'), {
    lines: ['第一行', 'Second line'],
    live: true,
  })
  assert.deepEqual(captionPreviewLines('  \n\n  ', true, '译文', 'Original'), { lines: ['译文', 'Original'], live: false })
})
