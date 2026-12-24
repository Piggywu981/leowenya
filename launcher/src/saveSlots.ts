import type { SaveSlotDetails } from './api/saves'

export interface SaveSlotView {
  slot: string
  title: string
  autosave: boolean
  savedAt: number | null
  primaryProgress: number | null
  /** Which game metric is primary, or null when the header is unreadable. */
  primaryLabel: 'story' | 'overall' | null
  /** The other completion metric when both are readable. */
  secondaryProgress: number | null
}

function wholePercent(value: number | null | undefined): number | null {
  if (typeof value !== 'number' || !Number.isFinite(value)) return null
  return Math.max(0, Math.min(100, Math.round(value)))
}

/**
 * Turns one backend slot into the values shown on its card. The game's own
 * localized node name wins; opaque/older saves fall back to their SARC id.
 * Story completion is primary like the completion value written by the game,
 * and overall completion stays visible as the secondary figure.
 */
export function saveSlotView(slot: SaveSlotDetails): SaveSlotView {
  const story = wholePercent(slot.storyProgress)
  const overall = wholePercent(slot.overallProgress)
  const node = slot.nodeName?.trim()
  return {
    slot: slot.slot,
    title: node || slot.slot,
    autosave: slot.autosave,
    savedAt: slot.savedAt,
    primaryProgress: story ?? overall,
    primaryLabel: story != null ? 'story' : overall != null ? 'overall' : null,
    secondaryProgress: story != null ? overall : null,
  }
}
