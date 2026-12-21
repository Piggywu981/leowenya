/** Mirror of the caption overlay's placement, used by the Subtitles page preview. */

export const CAPTION_OFFSET_LIMIT_PERCENT = 25

/** Plugin v2.3 defaults; values are fractions of the game window height/width. */
const LINE1_Y = 0.70
const LINE1_SIZE = 0.020
const LINE2_Y = 0.74
const LINE2_SIZE = 0.016
const LINE1_MIN_Y = 0.05
const LINE1_MAX_Y = 0.94
const LINE2_MIN_Y = 0.05
const LINE2_MAX_Y = 0.95
const BOX_PAD_Y = 0.008

export interface CaptionPreviewLines {
  lines: string[]
  live: boolean
}

export interface CaptionBoxGeometry {
  offsetPercent: number
  line1Percent: number
  line2Percent: number
  topPercent: number
  heightPercent: number
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value))
}

/** The overlay stores an offset in whole tenths of a percent, clamped to ±25%. */
export function normalizeOffsetPercent(value: number): number {
  if (!Number.isFinite(value)) return 0
  const clamped = clamp(value, -CAPTION_OFFSET_LIMIT_PERCENT, CAPTION_OFFSET_LIMIT_PERCENT)
  // Match Rust's f64::round (half away from zero), including on negative input.
  const rounded = Math.sign(clamped) * Math.round(Math.abs(clamped) * 100) / 100
  return Object.is(rounded, -0) ? 0 : rounded
}

/**
 * Reflect an in-progress edit immediately. Empty, malformed or out-of-range
 * input falls back to the saved offset, just like reopening the page would.
 */
export function previewOffsetPercent(draft: string | undefined, savedFraction: number): number {
  const saved = normalizeOffsetPercent((Number.isFinite(savedFraction) ? savedFraction : 0) * 100)
  if (draft === undefined) return saved
  const text = draft.trim()
  if (!text) return saved
  const value = Number(text)
  if (!Number.isFinite(value) || value < -CAPTION_OFFSET_LIMIT_PERCENT || value > CAPTION_OFFSET_LIMIT_PERCENT) return saved
  return normalizeOffsetPercent(value)
}

/** Signed percentage shown beside the preview, e.g. "+5%" or "0%". */
export function formatOffsetReadout(percent: number): string {
  const value = normalizeOffsetPercent(percent)
  return `${value > 0 ? '+' : ''}${value}%`
}

/** Real lines take precedence; otherwise the sample follows the bilingual switch. */
export function captionPreviewLines(
  caption: string,
  showSource: boolean,
  sampleTranslation: string,
  sampleOriginal: string,
): CaptionPreviewLines {
  const live = caption.split(/\r?\n/).map(line => line.trim()).filter(Boolean).slice(0, 2)
  if (live.length) return { lines: live, live: true }
  return {
    lines: showSource ? [sampleTranslation, sampleOriginal] : [sampleTranslation],
    live: false,
  }
}

/**
 * Port of gamesub_caption.cpp: the two text lines move together with the
 * offset, while the black backing hugs whichever lines are drawn.
 */
export function captionBoxGeometry(offsetPercent: number, hasSecondLine: boolean): CaptionBoxGeometry {
  const offset = normalizeOffsetPercent(offsetPercent) / 100
  const line1 = clamp(LINE1_Y - offset, LINE1_MIN_Y, LINE1_MAX_Y)
  const line2 = clamp(LINE2_Y - offset, LINE2_MIN_Y, LINE2_MAX_Y)
  const boxTop = line1 - BOX_PAD_Y
  const textBottom = hasSecondLine ? line2 + LINE2_SIZE : line1 + LINE1_SIZE
  const boxBottom = textBottom + BOX_PAD_Y
  return {
    offsetPercent: normalizeOffsetPercent(offsetPercent),
    line1Percent: line1 * 100,
    line2Percent: line2 * 100,
    topPercent: boxTop * 100,
    heightPercent: (boxBottom - boxTop) * 100,
  }
}

/** Stable CSS percentage with enough precision for sub-pixel placement. */
export function formatPercentMetric(value: number): string {
  return `${Math.round(value * 1000) / 1000}%`
}
