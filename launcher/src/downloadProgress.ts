/** Fields emitted by the subtitle downloader for its progress row. */
export interface DownloadProgressFields {
  bytes: number
  total: number | null
  speedBps?: number | null
  etaSeconds?: number | null
  step?: number
  steps?: number
  detail?: string | null
  filesDone?: number | null
  filesTotal?: number | null
}

/** Compact countdown for a large download: mm:ss, or h:mm:ss past an hour. */
export function formatEta(seconds: number): string {
  const total = Math.max(0, Math.ceil(seconds))
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const secs = total % 60
  const pad = (value: number) => String(value).padStart(2, '0')
  return hours > 0 ? `${hours}:${pad(minutes)}:${pad(secs)}` : `${pad(minutes)}:${pad(secs)}`
}

/**
 * Size, smoothed transfer rate and remaining time for the progress row.
 * Producers that do not measure a rate (small runtime installs) simply omit
 * the optional fields and keep the original size-only display.
 */
export function downloadProgressDetails(
  update: DownloadProgressFields,
  formatBytes: (bytes: number) => string,
  translate: (source: string, ...args: (string | number)[]) => string,
): string[] {
  const details: string[] = []
  if (update.total && update.total > 0) {
    details.push(`${formatBytes(update.bytes)} / ${formatBytes(update.total)}`)
  } else if (update.bytes > 0) {
    details.push(formatBytes(update.bytes))
  }
  if (typeof update.speedBps === 'number' && Number.isFinite(update.speedBps) && update.speedBps > 0) {
    details.push(`${formatBytes(Math.round(update.speedBps))}/s`)
  }
  if (typeof update.etaSeconds === 'number' && Number.isFinite(update.etaSeconds) && update.etaSeconds >= 0) {
    details.push(translate('{0} left', formatEta(update.etaSeconds)))
  }
  if (typeof update.filesDone === 'number' && Number.isFinite(update.filesDone)
    && typeof update.filesTotal === 'number' && Number.isFinite(update.filesTotal) && update.filesTotal > 0) {
    details.push(translate('{0}/{1} files', Math.max(0, Math.min(update.filesDone, update.filesTotal)), update.filesTotal))
  }
  return details
}

/** One visible installer event: [step/total], translated activity, detail and live measurements. */
export function formatProgressEvent(
  update: DownloadProgressFields & { message: string },
  formatBytes: (bytes: number) => string,
  translate: (source: string, ...args: (string | number)[]) => string,
): string {
  const prefix = typeof update.step === 'number' && typeof update.steps === 'number'
    ? `[${update.step}/${update.steps}] ` : ''
  let label = prefix + translate(update.message)
  if (update.detail) label += ` · ${update.detail}`
  const details = downloadProgressDetails(update, formatBytes, translate)
  return details.length ? `${label} · ${details.join(' · ')}` : label
}
