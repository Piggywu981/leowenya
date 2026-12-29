# Changelog

## 0.2.7-alpha.4 - 2026-12-29

> **Alpha test build.** Stable remains v0.2.6. Automatic translator sizing
> from alpha.3 is unchanged. This batch adds one memory-pressure technique
> from the official Vodka Continued source and corrects one of our earlier
> ports using newer Larp More Better evidence. Neither has been road-tested
> in Leowenya yet.

- **Empty pages in the title's heaps can leave RAM when the PC is short**
  (Vodka Continued `dea345e`, ClemEsBot1, GPL-3.0-or-later). Below 6 GiB of
  free physical RAM, an idle-priority thread walks the title's committed
  heaps in small steps and identifies 64 KiB blocks whose resident pages are
  all zeros. It takes those pages out of the process working set with
  `VirtualUnlock` on memory that is not locked. Their bytes, contents and
  commit are not discarded or changed; the next access brings them back.
  Blocks that return twice are treated as in use and left alone. Walking
  pauses while pipelines are bulk-building and stops once RAM recovers to
  8 GiB. The upstream session found about 2.4 GB of zero-only title heap
  pages; the author tested the mechanism on small allocations, not yet on a
  road session, so benefit here is a hypothesis. Read-back and shared
  host-memory heaps also start at 32 MiB instead of the previous larger
  automatic allocation, because continued measured two write-back heaps
  staying at least 95% zeros. `LEOWENYA_TRIM_EMPTY_PAGES=0` disables the
  walker. The PC-memory summary reports `let_go_empty_mb`.
- **Title graphics-heap HIGH residency is now limited to large cards.**
  Continued measured the ~174 MB title-heap priority on a 12 GB card. Larp
  More Better v0.9.0 reports that Windows residency priority below 10 GiB
  lowered frame rate and leaves it off there. Our alpha.2/alpha.3 ports
  enabled it on this 8 GB laptop too; that was not supported by evidence.
  Alpha.4 enables it only when the sampled DXGI budget is at least 10 GiB.
  The recorded 7123 MiB budget therefore leaves this heap at default. This
  correction is a precaution supported by the other project's result, not a
  claim that it alone explains our alpha.2 regression.

GPU tests: 2805 passed, 85 ignored. The first start of the new executable
still rebuilds its own warm manifest once; alpha.3's cache is left intact for
rollback. No stable release is being promoted from this experiment.

## 0.2.7-alpha.3 - 2026-12-29

> **Alpha test build.** Stable remains v0.2.6. This build replaces alpha.2's
> fixed higher translator budget with automatic sizing.

- **Deferred-list translators: restore automatic selection.** With
  `LEOWENYA_THIN_THREADS` unset (or `0`), the worker count is again chosen by
  the v0.2.6 processor-size rules. On the tested 24-logical-processor Core
  Ultra 9 275HX this automatically selects **8** translators. Alpha.1 and
  alpha.2 raised the large-CPU cap to 12; that experiment is withdrawn.
  The automatic rule is not a blanket eight for every machine: it chooses by
  logical and physical processors, while explicit
  `LEOWENYA_THIN_THREADS=N` still overrides it. Affinity, streaming boost and
  yield tests are restored to their original expectations.
  Live alpha.2 A/B: 12 threads averaged 34.89 FPS across 888 gameplay samples
  and recorded 3.59 hitches/min (0.559/min over 100 ms); the same executable
  restarted with 8 translators averaged 35.72 FPS across 4063 samples and
  recorded 2.66 hitches/min (0.267/min over 100 ms). These were different
  routes and durations, so the figures justify withdrawing 12, not claiming
  alpha is a proven overall win over stable.
- **Other alpha experiments are still present.** This alpha.3 package keeps
  the alpha.2 continued-derived memory/streaming ports and the alpha.1
  FgReserve-only gentler thinning policy; only the translator default is
  restored here, as requested. The first launch of a new executable rebuilds
  its host-pipeline warm manifest once; alpha.2's completed cache does not
  transfer to alpha.3's different executable hash. Alpha.3 has not been
  road-tested yet.

## 0.2.7-alpha.2 - 2026-12-28

> **Alpha test build — continued-streaming integration.** Still an experiment;
> the stable channel remains v0.2.6. Includes everything from alpha.1 below.

Four fixes were read from the **official Vodka Continued source on GTA Hub /
CodeFloe**, never taken from the fake website or an unofficial binary upload.
They are adapted to Leowenya's renamed crates and environment variables; no
binaries from that project are bundled or executed.

- **Keep the title's graphics heap on the card when VRAM is tight**
  (`d4c75ba`, ClemEsBot1, from Baphomet's Darner work, GPL-3.0-or-later).
  The title's graphics heap (about 174 MB) contains data every frame reads.
  On a nearly full card Windows could move it to system memory while giving a
  different allocation high residency, and leave it there. On native NVIDIA,
  Leowenya now requests high residency for this heap too, provided the alias
  pool residency policy is enabled. The log line `class="TitleHeap"
  requested="high" applied=true` confirms the API accepted it.
  `LEOWENYA_RESIDENCY_TITLE_HEAP=0` restores the previous default for an A/B.
  This targets slow every-frame access after VRAM pressure, not a claim to
  create capacity or replace Frame Generation.
- **Order DLSS frame-generation work behind outstanding async compute**
  (`a41228f`, xicvz, GPL-3.0-or-later). Frame-generation lists that read the
  title's presented picture now use Leowenya's existing
  `run_own_over_picture` submission path; overlay-only lists keep the ordinary
  path. This closes a cross-queue ordering gap when async compute is active.
  The previously recorded Leowenya settings had async compute off, so this is
  protective integration rather than an expected win on that configuration.
- **Stop missing-mip probes at the first gap in the streaming estimate**
  (`3437750`, Ibn_razzi, GPL-3.0-or-later). The filled-level check only needs
  to know whether every 64 KiB sampled block is present. It now returns as
  soon as one is missing instead of querying all remaining blocks merely to
  reject the same mip. Diagnostic builds still count all missing bytes, and
  `mapped_bytes` retains its exact meaning for other callers. This reduces
  CPU/kernel probe work while texture levels are still arriving; it does not
  change which bytes are uploaded or the completeness criterion.
- **Stop tail trimming at the cap without scanning further live blocks**
  (`690d558`, Ibn_razzi, GPL-3.0-or-later). Once enough committed tail pages
  have been staged for decommit, pager trimming exits before the filter seeks
  another candidate. No policy, page count or decommit amount changes.

GPU tests: 2802 passed, 85 ignored, including the new graphics-heap switch and
sparse-block tests. Like alpha.1, this has not yet been road-tested; the
official continued releases themselves warn that most hardware and settings
were tested only automatically. Do not treat ported fixes as proven for every
8 GB laptop or as a complete solution to disappearing traffic and pedestrians.

## 0.2.7-alpha.1 - 2026-12-26

> **Alpha test build — driving / streaming experiment.** This build is for
> testing on the 8 GB RTX 5070 Laptop with DLSS Frame Generation 2× kept on.
> It is not a stable release and has not yet been play-tested on the road.
> The stable channel remains on v0.2.6.

- **GPU / VRAM pressure: stop pre-emptively dropping middle-distance mips
  when only the Frame Generation reserve is crossed.** With 2× FG on an 8 GB
  card, v0.2.6 raised streaming pressure straight to level 2 whenever use
  crossed the lower FG-adjusted target (about 6516 MiB in the recorded run)
  even though the ordinary target before FG reserve (about 6900 MiB) and the
  hardware budget (about 7123 MiB) were not reached. That repeated 106 times
  in the recorded session and thinned band 0 by two mip levels and bands 1
  and 2 by one. Alpha 0.2.7 uses a distinct level-1 floor for the FG reserve
  band: only the farthest two bands lose one mip each; bands 2 and 3 keep
  their title-chosen detail. Crossing the ordinary target still raises to
  level 2; sustained pressure and budget overruns still raise to levels 3/4,
  and allocation refusals and the FG burst reserve itself are unchanged.
  This is a visual-stability hypothesis to test, not a claimed frame-rate
  improvement or a reduction of the FG reservation.
- **CPU / submission: widen the deferred-list translator pool on large
  processors.** In the recorded Core Ultra 9 275HX (24 logical processors)
  session, preparation and waiting for list translation dominated long
  frames. Alpha uses up to 12 translator workers for 24+ logical processors
  instead of the previous cap of 8. The existing streaming yield policy,
  priority inheritance, explicit `LEOWENYA_THIN_THREADS` override and all
  other processor sizes are unchanged. Setting
  `LEOWENYA_THIN_THREADS=8` restores the v0.2.6 pool for an A/B comparison.
- **Alpha is labelled as alpha.** The version menu and manual update check
  identify this build as an alpha test build instead of claiming it is the
  latest stable release. The release builder accepts the alpha identifier.

Both runtime changes are isolated to the GPU crate; the stable v0.2.6 release
and its tag remain available for rollback. GPU policy tests cover the revised
levels, recovery, sustained emergency and refusal paths; processor-sizing
tests cover 24/32-thread defaults and explicit overrides. Real driving,
traffic density, texture visibility and frame-time results are still needed
from the alpha tester before deciding whether either change belongs in a
later stable build.

## 0.2.6 - 2026-12-25

**Leowenya v0.2.6 is the stable release of the Beta 1 / Beta 2 line.**
It promotes the verified Beta 2 code without feature changes, with release
artifacts rebuilt from this stable commit; existing Beta 1 and Beta 2
installations can update to it from the in-app stable channel.

### Highlights

- **Core — Vodka v0.9.2 sync.** The experimental two-stage frame pacer and
  frame-generation hitch diagnostics, native USB/Bluetooth DualSense input
  with haptics/controller speaker/remapping and controller-only mode,
  independent DLSS SR/RR presets, Raw Reflections and readback/residency
  improvements are now in the stable package. Leowenya branding, Trainer,
  Subtitles, save-slot cards, component installs and the fork's own
  GitHub/mirror update path are retained.
- **Saves — choose, move and protect your progress.** Launch directly from
  a chosen story slot, see every discovered save folder with its individual
  slots, keep only the chosen slot card highlighted, and move progress
  between devices with a verified one-file `.leosave` export/import bundle.
  Launching a chosen manual slot now allows the title to autosave into its
  fixed autosave container. Restore/import backs up the destination and
  clears the old launch hint.
- **Leowenya identity throughout.** The F9 performance HUD, game window
  title, F10 settings overlay, diagnostics and remaining product-facing
  surfaces say Leowenya. Upstream attribution and compatibility detection
  for historical save folders are preserved.
- **Clear updates.** Beta builds identify themselves as beta when checking
  for updates while still following the stable channel. Stable builds on
  v0.2.6 report that they are up to date when no newer stable release exists.

### Downloads and verification

Use `Leowenya-Portable.zip` for the complete offline package or
`Leowenya-Setup.exe` for the installer, and verify SHA-256 against this
release's `SHA256SUMS.txt`. Release binaries are built with fat LTO from the
tagged commit and the package includes 184 verified shader files.

Validation on this release line: launcher backend 700 passed (12 ignored),
frontend 520 passed, overlay 53, ultrawide 39, GPU 2800 passed (85 ignored),
HLE 922 passed (7 ignored). Both overlay layouts were rendered and
inspected, and the packaged launcher's update path was exercised against
the real release feed. Wider gameplay coverage of the upstream v0.9.2
controller and frame-pacing features remains welcome in issue reports.

## 0.2.6-beta.2 - 2026-12-25

> **Beta 2 test build.** Completes the Leowenya product branding and includes
> everything from Beta 1. The stable update channel remains on v0.2.5.

- **Leowenya branding throughout the running game and overlays.** The F9
  performance HUD header and the game window title now say `LEOWENYA`; the
  F10 settings footer says `LEOWENYA <version>`. The input window class,
  CLI help, ultrawide options header, shader-replacement diagnostics and
  legacy save-folder display label no longer present the old product name.
  Historical fork credits, upstream issue references and compatibility
  detection paths remain intact for attribution and save discovery.

## 0.2.6-beta.1 - 2026-12-25

> **Beta 1 test build.** This is the first published test build of the
> Vodka v0.9.2 sync and the new save tools. The stable update channel stays
> on v0.2.5; checking for updates from this build identifies it as beta.

- Launcher / Saves: **one-file export and import for moving saves between
  devices**. “Export saves” writes every file in the active save tree to one
  `.leosave` bundle through the native Save dialog; “Import save bundle”
  opens the native file picker on the other device, validates the bundle,
  shows the usual comparison/confirmation, backs up the complete
  destination tree, and merges the incoming slots. Slots only on the
  destination are kept; matching slot ids from the bundle replace their
  destination copy. The source device is never modified. Bundles are bounded
  ZIP archives with a versioned manifest and SHA-256 per file plus a
  whole-archive digest checked again at import; traversal/reserved paths,
  undeclared files, duplicate paths, truncated data and oversized expansion
  are rejected before any active save is touched. A destination change after
  preview or a swapped archive requires reviewing the import again. Existing
  manual/automatic backups remain available and the old launch-slot hint is
  cleared after import. Available in all 14 launcher languages.
- Runtime / Saves: **allow autosave while launching a chosen slot**. The
  first launch-slot filter refused writes to hidden sibling containers,
  including the title's fixed autosave slot, so a manual-slot launch showed
  “Unable to autosave”. Enumeration still hides existing siblings at startup
  (so the chosen progress is the one the title selects), but a successful
  update to one of them now makes that container visible to the running
  title again. The complete pre-launch tree remains available as the named
  automatic backup; manual saves in other slots are not rewritten just by
  launching.
- Launcher / Saves: **fix inline legacy-folder slot buttons doing nothing**.
  After slot cards became directly visible for Victory, LARP and other
  discovered folders, the click handler still looked them up only in the
  separate on-demand backup/slot cache. Inline cards now resolve their slot
  details from the discovered source itself, so clicking “Launch with this
  slot” opens the confirmation and completes the same backup/activation/Play
  flow without first choosing or switching to that folder. The confirmation
  now also states that other slots stay directly selectable in the current
  saves, rather than implying they exist only in the backup.
- Launcher / Saves: **highlight only the selected slot card**. After a slot
  is chosen successfully, that one progress card gets an accent outline,
  tinted background and “Selected” badge. Archive headers, backup rows and
  other-save-folder rows stay unhighlighted. The choice is stored across
  restarts and matched by archive plus slot, so the same SARC number in
  another archive is not highlighted. A selected backup is reopened
  automatically to keep its chosen card visible; restoring a whole backup
  clears the old slot marker.
- Launcher / Saves: **show the individual slots of every legacy save folder**.
  Windows discovery now checks each folder directly under Local AppData for
  the game's `data\7952987A\saves` tree, instead of recognising only a short
  brand-name allowlist. Existing Victory and LARP progress, Vodka, renamed
  forks and the historical nested layout are found; unrelated application
  data is ignored and aliases remain deduplicated. Each discovered folder
  carries its readable story slots with it, so the Other save folders
  section displays the same progress/name cards with “Launch with this slot”
  immediately, without first opening the folder or importing it.
- Launcher / Saves: **choose a specific story slot to launch**, not only a
  whole save folder. Every readable slot in the current saves, each automatic
  or manual backup, and each discovered other save folder can be expanded and
  launched directly. After confirmation the launcher backs up the complete
  active save tree, keeps every other active story slot and the non-story
  configuration, and installs/replaces only the chosen SARC slot. A Play
  launch forwards a validated selected-slot hint to the runtime; for that
  process the game's save enumeration hides the other story slots that
  existed at startup, so its “newest slot” rule cannot pick another
  progress. The launcher still reads and displays the whole active save set
  normally—no backup restore is needed to see or choose the other slots.
  New save containers created during the run remain visible. The title's
  fixed autosave container may be rewritten during play and then becomes
  visible to the game again; the full pre-launch tree is kept in the named
  automatic backup. Progress stays in the real active saves; backup and
  other-folder sources are read without changing them.
  Restore/import clears the launch hint. Available in all 14 launcher
  languages.
- **Experimental upstream sync — Vodka v0.9.2 (`330ec304`).** Ported the
  final public upstream tree over v0.9.1: the two-stage frame pacer and frame
  generation hitch diagnostics; native USB/Bluetooth DualSense inputs,
  haptics, controller speaker, button remapping and controller-only mode;
  independent DLSS SR/RR presets, readback ordering and Raw Reflections
  startup/residency fixes; launcher game-display selection and remembered
  placement, playtime counter, single-channel RAM warning, independent mod
  profiles with rollback, metadata-only mod release checks, Vietnamese UI;
  and the associated Linux, memory-reservation, crash/GPU diagnostics and
  release-script updates. Leowenya's branding, Trainer, Subtitles page,
  save-slot progress cards, component installs, fork GitHub/mirror
  self-update and alternate-target development build refresh are retained.
  Kept the fork's multi-source updater and existing benchmark downloader
  instead of adopting upstream's GTAHub-only endpoints. First published as
  this beta test build; wider real-game controller/frame-pacing and selected
  slot play testing is still welcome.
- Launcher / Updates: **identify beta builds when checking for updates**.
  The version menu labels a prerelease as beta, and a manual update check
  reports the installed beta and the latest stable version instead of
  claiming the launcher is up to date. Beta builds keep checking the stable
  release channel.
- Launcher / Saves: current story saves are listed as individual slot cards,
  newest first by the game's own saved time. Each readable slot shows its
  localized mission/checkpoint node name, an automatic/manual save badge,
  storage id and save date. Story and overall completion percentages are
  decoded from the same packed word in the plaintext ASAV v2 header that the
  in-game load menu reads, with the game's own header label supplying the
  localized node name. Opaque, legacy or unrecognised headers keep the slot
  visible without inventing a name or percentage. Read-only: no save bytes
  are changed. No core runtime or shader changes.

## 0.2.5 - 2026-12-24

- Launcher / Subtitles: download the complete `Leowenya-Subtitles.zip` runtime
  from the independent `Piggywu981/leowenya-subtitles` release `v2.4.0`.
  GitHub limits one Release asset to less than 2 GiB, so the 3.67 GB bundle is
  published as two byte-exact parts (`Leowenya-Subtitles.zip.001` and `.002`)
  with an independent `SHA256SUMS.txt` containing both part digests and the
  assembled ZIP digest.
- The updater fetches the checksum manifest first, downloads each part with
  its own size ceiling, verifies each part's SHA-256, appends it in ordinal
  order into the first temporary file, verifies the assembled ZIP's SHA-256,
  then runs the existing ZIP/version verification, staging, backup, overlay
  and host-install flow. The explicit single-URL staging override remains
  available through `LEOWENYA_SUBTITLES_URL`.
- Large parts are fetched directly as authenticated 64 MiB byte ranges with
  a per-range deadline and up to four attempts, then the whole part SHA-256
  is checked. This avoids long single-stream CDN stalls: a failed range is
  truncated back to the last completed boundary and retried without
  discarding the rest of the download.
- The Subtitles progress row now shows cumulative size across both parts,
  a smoothed transfer rate in MiB/s, and the estimated time remaining for the
  complete 3.67 GB download. A visible twelve-event history marks each
  numbered step from `[1/12]` checking the package through `[12/12]`
  completion. Extraction reports live extracted/total bytes and file counts
  instead of a generic “Installing subtitles” message, followed by separate
  events for preserving settings/offset, committing the component, enabling
  the overlay/host and finishing. Saved events remain visible after success
  until the next action.
- The subtitle component is now maintained in a separate repository; its
  bridge plugin and feeder were made relocatable and the runtime carries its
  own pinned Python environment and four libraries. Launcher/core game code
  is otherwise unchanged from 0.2.4. Users still on 0.2.4 should install this
  launcher update before using **Install Subtitles**, because 0.2.4 looks for
  one asset that cannot fit GitHub's per-file limit.
- No shader/cache changes.

## 0.2.4 - 2026-12-24

- Core: synced from Vodka v0.7.7 (`6a4f304`) to **v0.9.1** (`b97d1a94`),
  imported through the official `git.gtahub.st/skuza/vodka` mirror after the
  GitHub repository was blocked. The sync covers v0.8.0, v0.8.1, v0.9.0 and
  v0.9.1, renamed `larp`/`vodka`→`leowenya` for this fork.
- GPU/game: new `leowenya-overlay` crate; compact configurable F9 performance
  HUD and F10 settings overlay; Raw reflections (opt-in, RTX/DLSS RR),
  improved ray-reconstruction guides and local shadows; smooth frame pacing
  on by default, high-resolution frame waits, Reflex auto-sleep changes and
  triple-buffered native swapchains; direct texture streaming, low-RAM
  protection, descriptor/heap cleanup, NIS sharpening, 16x anisotropy and
  wide-tile/local-shadow/road-headlight shader fixes; PS5 Pro quality and
  wider NVIDIA/AMD stability work from upstream.
- Launcher: follows upstream v0.9.1's single-window redesign with Dawn
  splash, six syncable themes, PS5 Pro profile, live VRAM model/estimator,
  built-in Benchmark tab, reworked System health and 13 complete locales.
  Re-applied the fork's Leowenya branding, Trainer (Kerosene), Subtitles
  page, legacy config migration and fork-release self-update. The updater
  now accepts upstream's stricter paired-build checks, keeps its fork GitHub
  endpoint and 1 GiB Portable ZIP limit, and never queries Vodka's official
  update channels as a fork update.
- Launcher: one-click install/update for Trainer (Kerosene 0.14.5-alpha) and
  the external Veyra/GameSub subtitles bundle, with checksum verification,
  staged replacement, backup rollback and preservation of subtitle settings,
  caption offset and a disabled overlay. Frontend and backend progress are
  wired for both components; publishing `Leowenya-Subtitles.zip` remains a
  separate release-asset step.
- Scripts: merged upstream's release build changes (PGO/toolchain arguments,
  shader-pack SHA-256 gate, new licence files and Linux verification) while
  keeping Leowenya asset names, Setup/Portable split and fork runtime mirror
  handling. The manifest probe runs only when a local translation table is
  present, because the precomputed game-derived table is not committed.
- Policy/tests: allowlisted upstream's OFL overlay TTF faces, Virage icon and
  SVG brand marks, raised the per-source cap to 2 MiB for the 1.2 MiB GPU
  host module, and added normalized evidence replay helpers. Updated
  cache-compat/legacy pins and expected values for the renamed tree.
- Shader cache impact: the shader tree and GPU translation/cache inputs
  changed substantially. Keep existing settings, but expect a one-time
  shader translation/startup refresh on first launch; compatible warm
  entries may be reused and stale entries are rebuilt automatically.

## 0.2.3 - 2026-12-22

- Launcher / Subtitles: new **Caption vertical offset** control, saved in
  `_veyra_mod\caption-offset.txt` as a signed fraction of the game window
  height (`-0.25` to `0.25`; shown as `-25%` to `25%`). Positive values move
  the captions up and negative values move them down. Overlay plugin v2.3
  polls the file about every 100 ms, so a saved offset applies during play.
- Launcher / Subtitles: **Caption box preview**, a 16:9 stand-in that shows
  sample captions or the current live caption (refreshed every 1.5 s), with
  the main line, optional original-language line, and approximate native
  subtitle reference. It mirrors the overlay's one/two-line placement and
  moves as a valid offset is typed, before saving. The sample follows the
  Bilingual captions switch; the tight backing is illustrative.
- Launcher / Subtitles: the **Audio capture device** `auto` description and
  other page strings now explain that an Auto capture follows the Windows
  default output while the sidecar runs, rebinding loopback without
  restarting recognition. Pinning a `loopback:N` device stays fixed;
  changing the selection in the launcher is read at the next game start.
  Strings updated in all 13 languages.
- Docs: README, `docs/mods-and-plugins.md` and `docs/releases.md` describe the
  live caption offset, the preview and the Auto loopback behaviour. The
  overlay plugin and Python sidecar are maintained outside this repository
  and are not bundled in the release archives. No core game or shader code
  changed in this release.

## 0.2.2 - 2026-12-18

- Launcher: new **Subtitles** page for the third-party Veyra/GameSub captions
  mod. It reports whether `gamesub_caption.asi`, its ViceHook host, the audio
  sidecar and the caption libraries (`radio`, `npc`, `music`,
  `police_unified` from `_veyra_mod\GameSub\resources.json`) are ready,
  enables/disables the overlay without deleting it, previews the live caption
  while the game runs (1.5 s refresh), and edits
  `_veyra_mod\subtitle-settings.json`: bilingual captions (`show_source`)
  and the loopback capture device (`device`, default `auto`; `loopback:N`
  endpoints listed through the sidecar). Launcher strings in all 13 languages.
- Docs: README gains a **Subtitles (Veyra / GameSub)** section, and
  `docs/mods-and-plugins.md` and `docs/releases.md` describe the page.
- Core: synced from Vodka v0.7.5 (`926b76c`) to v0.7.7 (`6a4f304`) and renamed
  `larp`→`leowenya`. Brings the v0.7.6 driving texture-streaming/freeze fix,
  CPU prep and frame-pacing overhaul, HDR picture sliders, Auto Perf Alerts
  (F11) and the live `Limiter:` advisor, descriptor/heap-hardening work, and
  the v0.7.7 GPU memory/RT slab rework, Photo Mode PNG capture, shareable
  settings profiles and GPU-specific shader-cache scaffolding.
- Launcher: upstream v0.7.7 launcher (settings profiles, VRAM fit guide and
  budget advisor, expanded diagnostics, contract tests) with the fork's
  Trainer page, Trainer settings editor, Kerosene v0.12.1-alpha pin,
  fork-branded strings, mirror downloads and self-update
  (`Piggywu981/leowenya`, 1 GiB Portable cap) re-applied.
- Asset policy: the 14 MB precomputed GPU-specific shader digest table is not
  committed (game-derived, tied to upstream `LARP_*` profile signatures); the
  build falls back to source keys. New upstream CI helper scripts and
  `VOUCHED.td` are allowlisted in `xtask` policy.
- Shader tree changed: existing user shader caches are invalidated and one
  translation pass is expected on first launch.
- Docs: README, AGENTS.md, `docs/releases.md` and
  `docs/setup-and-quickstart.md` now name the v0.7.7 base.

## 0.2.1 - 2026-12-16

- Trainer: Kerosene pin moves to v0.12.1-alpha (archive, loader, ViceHook
  and Kerosene.asi SHA-256 pins updated in the launcher and
  `scripts/get-kerosene.ps1`). An older installed trainer now shows
  **Update Trainer** and is upgraded in place, settings kept.
- Trainer page: new **Trainer settings** card editing the trainer's
  `mods\Kerosene\settings.ini` (menu/clean/ghost/noclip/first-person keys,
  language, remember options, hints, Pricedown headings, experimental
  features, update check). Unknown keys, comments and line endings are kept;
  the parked copy is edited while the trainer is disabled. New launcher
  commands `trainer_settings` / `trainer_save_settings`.
- Docs: README and `docs/mods-and-plugins.md` cover the 0.2.1 launcher,
  the Kerosene v0.12.1-alpha pin, Update Trainer and the settings editor.

## 0.2.0 - 2026-12-16

First tagged fork release (Leowenya by Piggywu981), on the v0.7.5 sync
merged to main. Highlights since 0.1.0:

- Self-update wired to this repository's GitHub releases
  (`Piggywu981/leowenya`): the updater checks the latest release, verifies
  `Leowenya-Portable.zip` against `SHA256SUMS.txt`, and installs in place
  preserving user files; rollback to older paired releases (v0.1.0 onward)
  is available from the launcher.
- Distributions are split clearly: `Leowenya-Setup.exe` (lean installer)
  and `Leowenya-Portable.zip` (unzip and run).
  `scripts\build-release.ps1 -FullPortable` bundles every runtime (all
  `get-runtimes.ps1` components including DLSS Ray Reconstruction, Frame
  Warp and DLSS INT8, plus both DLSS 5 neural-rendering DLLs) for a
  foolproof portable zip.
- Pre-sync fork configs migrate on first run (the old
  `app.leowenya.launcher` location and the `appExe` key).
- The Fluxer/Ko-fi rail links stay hidden until the accounts exist.
- Shader sidecars (`.cbvs`/`.srvs`/`.tsrvs`/`.tuavs`) ship with the
  replacement shaders and are covered by the v072 cache-compatibility
  gates. Note: the v0.7.5 shader sync invalidated existing user shader
  caches (already seen in 0.1.0); caches rebuild on first run.

## 0.1.0 - 2026-12-14

First Leowenya release on the Vodka v0.7.5 base: whole-tree import renamed
larp -> leowenya, with the upstream v0.7.5 launcher architecture adopted, a
pinned third-party plugin installer (`scripts/get-kerosene.ps1`), and the
docs rewritten for this base. Earlier per-item grafts were rolled back. The
notes below are the upstream feature set this builds on.

Launcher additions on this base:

- New **Trainer** page for the Kerosene modifier: per-file SHA-256 status,
  enable/disable without deleting user files (disabled files park in
  `.leowenya-trainer-disabled\`; conflicts back up to `Kerosene-backup\`),
  and one-click update to the pinned build. The same pinned, hash-verified
  download path as the Runtimes page is reused, and no third-party binary
  is added to the repository.
- Distribution is now explicit: `Leowenya-Setup.exe` always ships the lean
  base payload, while `Leowenya-Portable.zip` (renamed from
  `Leowenya-win64.zip`) carries `Leowenya-portable.txt` beside
  `Leowenya-launcher.exe`. Unzip and double-click the launcher: `Leowenya.exe`
  is found beside it and settings/data/cache stay in the folder. The
  launcher now honours the documented marker file. `build-release.ps1
  -BundledPortable` additionally fills the Portable zip with the verified
  runtime set and the trainer, stashed disabled.
- Compatibility layer synced from Vodka v0.7.0 to v0.7.5 and renamed to
  leowenya throughout (functional `VODKA` strings included): zero-rebuild
  pipeline work, Frame Warp runtime support, and shader replacement
  sidecars (`.cbvs`/`.srvs`/`.tsrvs`/`.tuavs`) now ship with the promoted
  shaders and are carried by the packaging. **This sync invalidates
  existing user shader caches.**
- Launcher adopted the upstream v0.7.5 architecture (pages/modules split,
  unified Linux support); the fork's Trainer page, GitHub mirror downloads,
  stubbed self-update and Setup/Portable split were re-applied on top of
  it. All 13 language packs are complete, including the Trainer strings.
- Packaging gains the optional Linux tarball (`-WithLinux`), the DLSS
  LateWarp runtime component in `get-runtimes.ps1`, sums-driven mirror
  asset validation, and v0.7.2 cache-compatibility gates in `check.ps1`.

## 0.7.0 - Camera controls, background saves and experimental Radeon support

### Camera and launcher
- Resize the F9 performance overlay from Graphics or F10 → Picture to keep more of the HUD visible. Thanks to Christopher-Sundeby (#936).
- Accept both `Leowenya nv-profile` and `Leowenya nvprofile` so third-party launchers can use either spelling. Thanks to rinsrevenge (#906).
- Suggest verifying game files when repeated `packs.rpf` read failures immediately precede the matching crash (#927).
- Include the interface and tile padding when expanding Series X ultrawide back buffers. At 5440×1440 the output alone exceeded the old budget by 512 KiB (#940).
- Choose 3440×1440 directly in Resolution. Leowenya applies the ultrawide fixes automatically. Thanks to pskocir (#933).
- F10 saves Reflection Quality changes for the next launch to avoid a live renderer reset reported before a crash (#931). Ultra remains available.
- Roll back to a previous stable Leowenya release from Game & Paths. Verify the download and matching launcher and runtime before replacing files. If file replacement fails or Windows cannot start the new launcher process, the updater tries to restore the previous files.
- Choose Full, Balanced or Fast shader preparation. Show progress during discovery, explain incompatible processors, and offer optional GPU crash details.
- Adjust first-person FOV in Graphics or the F10 menu on the supported 1.0.2.1 game executable. Use Default for the original view. The slider uses horizontal degrees at 16:9.
- Manage native mods and detected VISE plugins and scripts from **Mods**. Check folder conflicts and disable native mods separately.
- Added shortcuts to repair Direct3D 12 or choose a supported game folder when startup fails. Opening the shader cache now waits for folder changes to save. Thanks to Altroo (#602, #634).
- Start on Play, review PC recommendations in the background, and find save imports and shader files directly from Game & Paths. Check required paths before preparing shaders.
- Use consistent switches, keyboard navigation and localized labels. Runtime recommendations follow graphics settings and flag files that need repair.
- Detect incomplete bundled shader packs, retain shader preparation results, and prevent multiple keys on single-key actions. Keep existing save locations and recognize more save folder layouts.
- Increased the default worker stack on Windows to prevent stack overflows during shader translation and gameplay. Thanks to rinsrevenge (#905).
- Scan large shader files in smaller chunks to limit memory use during preparation.
- Windows Setup now estimates its size from the packaged files, skipping scans of installed mods and caches. The updater writes all files before replacement and preserves files changed by another program during rollback.
- Release scripts check for NSIS early, handle bracketed checkout paths, restore unset build variables in PowerShell 7 and stop before pushing to the mirror if GitHub release lookup fails.

### Compatibility preview
- Added experimental Radeon support based on [VGLALALA/Leowenya-rdna](https://github.com/VGLALALA/Leowenya-rdna/tree/e096f26), with contributions from SousaTrashBin, ReVictory-RDNA3, shadow9owo and LarpCity. Shader preparation and play use the same adapter policy.
- Backported [reflection and ray tracing fixes](https://github.com/VGLALALA/Leowenya-rdna/pull/39) from [Leowenya-rdna v1.2.3](https://github.com/VGLALALA/Leowenya-rdna/tree/v1.2.3), including work by SousaTrashBin and frontier.
- Restored the [car glass shader](https://github.com/VGLALALA/Leowenya-rdna/pull/27) on selected RX 6000 and 7000 cards. It stays off by default on RX 9000 and unrecognized Radeon cards. Radeon texture remapping now waits for outstanding GPU copies.
- Added a [Radeon shader compiler safeguard](https://github.com/VGLALALA/Leowenya-rdna/commit/bbd26617eb06106b210224801d970312bcc14ff9) from iceboerg00 and Leowenya-rdna. On native Windows, certain read faults in `amdxc64.dll` during shader preparation or play now return a pipeline creation error. Affected effects may still be missing.
- Added experimental [Linux command-line support](linux/README.md) through Proton with umu or Wine with vkd3d-proton. A compute test passed on integrated Radeon graphics under Windows. Gameplay on Linux and Radeon still needs testing.
- CPU shader translations will rebuild once. Keep your existing cache so unaffected driver pipelines can be reused.

### Stability and controls
- Correct the allocation of local ray-traced shadow samples and the handling of shadow masks on GPUs that process 32 lanes at a time. These changes target grainy columns and square blocks in shadows.
- Prepare the Super Resolution fallback when Ray Reconstruction first succeeds and enough GPU memory is available. Discard old reflection inputs on a camera reset.
- Reduce repeated work when checking large NVIDIA shader-cache mappings, preparing graphics descriptors and waiting for command lists.
- Reuse GPU scratch buffers by size within the existing memory limit. Thanks to Altroo (#909).
- Release the audio mixer lock when no output is available. Thanks to SlyWater (#930) and larpcity/Leowenya#211.
- Skip redundant Ray Reconstruction work and refresh its inputs when a complete set of render targets follows an incomplete one. Thanks to Altroo (#695).
- Limit how long upload requests wait for another thread to reserve memory. Thanks to otormund (#677).
- Control aircraft throttle with W/S and pitch with Shift/Ctrl. Press G for landing gear. Rebind these controls from the launcher or F10.
- Reuse command buffers and free pending uploads when a recording is discarded. Avoid reading a released resource when clearing a graphics descriptor (#910).
- Prevent delayed work from running on a newer request after the game reuses an asynchronous operation. Thanks to s3lverd (larpcity/Leowenya#4913).
- Reduce repeated work when uploading data and looking up texture descriptors. Release excess temporary storage after large batches.
- Added an optional memory threshold for extra GPU copies. Thanks to dazacode (#919), larpcity/Leowenya#1162 and Kelvaroq.
- Use smaller texture memory blocks when the GPU budget is tight. This reduces unused space without lowering texture detail.
- Identify crashes inside the AMD shader compiler during shader preparation when Windows reports the faulting module.
- Keep the original crash report when C++ exception details are missing or unreadable, or when the launcher closes its log pipe (#894).
- Include copy time and data volume in individual hitch reports to help investigate frame drops (#315).
- Prevent copied button prompts from reusing character IDs and handle cache folders with missing path components.
- Auto now accepts PlayStation input alongside idle controllers and sends vibration to one controller at a time. Thanks to rinsrevenge (#898).
- Hold and adjust LT and RT independently on the keyboard, including in single-trigger minigames. Use U for LT and O for RT. Add Alt outside detected trigger pairs. Thanks to joldibaev (#667) and fuloskop (larpcity/Leowenya#1579) for the analog trigger work and ideas (#619, #650, #891).
- Driving and motorcycle prompts now account for handbrake, horn and lean bindings. On the standard layout, use **X** for controller X and **E + X** for Right + X. Space remains the handbrake (#920).
- When the launcher detects an existing TrueKeys installation, Play routes mouse input through the game window unless you chose a different route. Thanks to rinsrevenge (#400).
- Choose **Auto**, **Native** or **SDL** under **Controls → DualSense Controller → PlayStation input**. Try SDL if your controller stops responding (#862, #924). Thanks to Altroo (#635).
- Write saves on a separate worker so the game can keep rendering during disk writes. Save operations stay in order and report success only after the files are committed.
- Preserve old saves during migration, keep deleted slots from reappearing and rank imports by the newest readable save. F10 keeps unrelated settings and lets you retry failed saves.
- Limit background pipeline work when memory runs low, check memory separately for used and unseen pipelines, and wake workers that can run queued jobs. Count failed jobs so compilation can finish after a worker error.
- Shut down the game when its window closes or disappears to reduce crashes on exit.
- Apply mouse sensitivity shortcuts only after saving succeeds. Preserve edits made in the settings file.
- Log a warning when save storage or quota checks fail, without including file paths or player identifiers (#942).
- Check each listed save file before pruning an older version. Stop imports with unreadable save containers and show which ones need another backup (#886).
- Allow Shift to trigger repeated taps on foot when assigned to both Run and Auto-Sprint. Keep Enter available for menus.
- Follow the active controller layout for keyboard and mouse play. Keep menu confirmation separate and use N for the horn by default so leaning with Ctrl stays quiet.
- Respect zero Vibration & Haptics Strength and clear queued controller effects. Improve mouse input during long frames.
- Retry failed archive reads and recover short zlib trailers only when the full record and checksum verify. Thanks to ifaftertime for the report (#827).
- Fixed a cause of striped reflections when Global Illumination is set to Ultra. Thanks to MarkPorohnja (#902) and zeldapkmn (larpcity/Leowenya#5225).
- Corrected ray start distances, shader rounding and texture detail queries for array textures. Thanks to Jaerin (#893).
- Extended the indirect lighting dispatch limit to cover native 4K. Thanks to jokinclown1 (#502), KleynArt (#601) and upstream LarpCity. Diagnostic builds flag oversized lighting requests when command lists are reused. Thanks to rinsrevenge (#904).
- Reduced memory use during pipeline preparation, removed redundant work, and fixed stale descriptor handling. Rewrote the tiled shadow shader to address runaway driver memory use on Blackwell. Older and unrecognized packs retain the workaround on Windows drivers 616.00 through 620.99. Thanks to ly05010419 (#939), jstBRA (larpcity/Leowenya#5603) and KleynArt (#585).
- Improved save recovery, storage checks, audio fallback, Windows startup errors and ultrawide output handling. On the supported Series X 1.0.2.1 executable, enable the optional parachute recovery guard with `LEOWENYA_PARACHUTE_GUARD=1`.
- Improved driving input, short clicks, trigger minigames, and the accuracy of frame-time and frame-generation readouts.

### Contributors
- Shadow rendering, upscaler fallback and CPU optimizations adapted from Xmarc / recompdev's [Tequila v0.2.0](https://github.com/recompdev/tequila/tree/94e3ef884a2abf9ed48337ca2a23569587bf26ed). Thanks to Hoernchen (larpcity/Leowenya#3958), megafist-dragon (#468), ZerefDragnee1l (larpcity/Leowenya#3765) and vaststudios (#641, #669).
- Windows ultrawide tests — fromthemoonx (#564). Linux build testing — portastorta.
- Keyboard tap tests — mihalij (larpcity/Leowenya#3596) and byburak3525 (larpcity/Leowenya#3364). Camera research references — ChuangHoward902 and erfet.
- Keyboard flight controls — Altroo (#656) and rinsrevenge (#896).
- Deferred command recording and recycling — Altroo (#844, #889).
- Launcher translations and coverage tests (#842) and log attachment checks from #830 — kstaff123.
- Upload batching and descriptor lookups — Altroo (#758, #870) and parts of mpea3’s overlap handling (#435).
- Texture memory sizing — adapted from huesss (#793), with measurements informed by x0sman (#547) and the hospital report (#871).
- Paths, cache and decoder tests, prompt graphics and crash reporting — kstaff123 (#834, #835, #836, #837, #861).
- Installer, release scripts, updates and save recovery — kstaff123 (#828, #829, #858, #859) and SovietBearz0r (#848).
- Pipeline preparation and shutdown — kstaff123 (#857), Altroo (#743, #854), rinsrevenge (#385, #402) and vaststudios (worker scheduling from #670).
- Shader preparation, diagnostics and launcher fixes — v8816 (#805, #806), Altroo (#737, #804), MaybeMeibeMaybi (#819), rinsrevenge (#411) and kstaff123 (#838, #839, #840).
- Launcher, packaging and saves — Nickollasgarroio (#790), Yoshi-233 (#749, #752, #755, #776), Altroo (#600, #612, #613, #628, #634), druvrmenon (#788) and rinsrevenge (#399).
- Linux and graphics — XiRIseven (#204), freasy (#356), theolindqvistcode (#745, #746), justr4mzi (#527), KleynArt (#585, #591), Robilol (#598), Altroo and outcome (#651), adwen-007 (#729), rison1337 (#443), OmarAlaaeldein (#721), and vaststudios (#641).
- Pipelines and shaders — Altroo (#698, #701, #708, #716, #726, #765, #780, #783), Yoshi-233 (#754, #766, #767, #768, #771, #773, #774) and brunofgmag (#503).
- Input and stability — borxR (#802), LarpCity, aqu1nex (#528, #532), joldibaev (#667), Yoshi-233 (#769), Sans0001010 (#719) and bakdakonusuruz (#556). Some contributions were adapted or used for regression coverage.

## 0.6.3 - First menu input and reflections

- Fixed the first menu ignoring keyboard, mouse and controller input during startup compilation on supported builds. Thanks to the players who reported this in #756 and #781.
- Loading still waits for queued graphics work before gameplay. Unsupported builds retain the earlier startup check.
- Restored 16-pixel alignment for scaled DLSS to address lines on reflective surfaces (#807). At 3440×1440, Balanced now uses 2000×832 again. Native DLAA stays at the selected resolution.
- The shader pack is unchanged. Shader translation cache invalidation is 0%.

## 0.6.2 - Smoother aiming, Series S DLAA and Arabic support

### Smoother camera zoom
- Fixed a recurring hitch when zooming in to aim. The game now reuses recently decoded textures and avoids making rendering threads wait on unrelated texture updates.
- In our 11-zoom test on one PC, the median of the slowest frame per zoom fell from 62.8 ms to 45.1 ms. Over the full 44 seconds, frames slower than 60 ms fell from 14 to zero. We used the same 1080p DLSS Quality settings in both runs. Other causes of stutter can still occur.

### Easier setup
- The launcher follows your Windows display language on first use. Choose a different language in Settings → Game & Paths. Existing language choices stay in place.
- Added Arabic with a right-to-left layout. Translated more settings, PC checks, progress messages and buttons across all 13 launcher languages. Raw logs stay in their original language.
- Shortened setting descriptions. Moved detailed DLSS tuning and the sharpening filter to Advanced.
- Save imports check the new files before moving your saves and keep a backup. A blank `Leowenya-portable.txt` beside the launcher enables portable settings.
- PC Setup checks the game executable and counts pagefiles across drives. A declined administrator prompt is reported as a failure. The pagefile button changes only the pagefile.
- Crash notices preserve GPU error codes and distinguish internal errors from low video memory. The launcher can recover from a missing custom bindings file. It reloads settings if saving fails.

### Graphics and controls
- Texture streaming improvements include work by [s3lverd, LarpCity #4910](https://github.com/larpcity/Leowenya/pull/4910), [qwe4559999, LarpCity #5400](https://github.com/larpcity/Leowenya/pull/5400) and [MrHumanRebel, LarpCity #5698](https://github.com/larpcity/Leowenya/pull/5698).
- Renamed Off to Game Default (TAAU). This keeps the built-in upscaler. Existing settings stay the same.
- Added experimental Series S DLAA through **2560×1440** with DLSS. If memory checks fail, the renderer uses Quality. Both profiles now use pixel-accurate DLSS sizes. The launcher previews each mode’s input resolution and F9 shows the actual input and output.
- Reduced memory use when saving pipelines and avoided unnecessary work when binding textures. The game can reclaim more video memory after switching DLSS modes. Frame generation now reports when it fails to restart.
- Addressed crashes involving texture data and simultaneous memory allocations. F9 now distinguishes video memory use, target and budget.
- Fixed vehicle radio and horn controls, controller prompts, duplicate controller input and mouse clicks when switching back to the game. Saved keyboard bindings reload during play.
- Keep your shader cache. This update invalidates 0% of translated shaders and leaves replacement shaders unchanged. The warm-start list refreshes for the new executable.

### Other fixes
- Shader preparation reports progress during discovery and skips unrelated files on the second pass ([Altroo, #690](https://github.com/skuza-oss/Leowenya/pull/690)). Existing shader and pipeline caches remain valid.
- The van door minigame now recognizes mouse movement without holding Alt ([joldibaev, #683](https://github.com/skuza-oss/Leowenya/pull/683)).
- PC Setup leaves shader removal to its own button. Cleanup and updates preserve notes, backups and unrelated files. The updater checks for missing or empty executables before writing files ([rinsrevenge, #398](https://github.com/skuza-oss/Leowenya/pull/398), [Altroo, #632](https://github.com/skuza-oss/Leowenya/pull/632) and [#637](https://github.com/skuza-oss/Leowenya/pull/637)).

### Development
- Added Windows checks for pull requests and local builds, parallelized replacement shader compilation and tightened release package checks. The launcher permits esbuild's install step with pnpm 11 ([rinsrevenge, #353](https://github.com/skuza-oss/Leowenya/pull/353)).

### Community contributions
Thanks to everyone who contributed fixes, translations and testing. This build adapts work from the following pull requests.

- Altroo — [#603](https://github.com/skuza-oss/Leowenya/pull/603), [#614](https://github.com/skuza-oss/Leowenya/pull/614), [#615](https://github.com/skuza-oss/Leowenya/pull/615), [#616](https://github.com/skuza-oss/Leowenya/pull/616), [#629](https://github.com/skuza-oss/Leowenya/pull/629), [#630](https://github.com/skuza-oss/Leowenya/pull/630), [#631](https://github.com/skuza-oss/Leowenya/pull/631), [#633](https://github.com/skuza-oss/Leowenya/pull/633), [#652](https://github.com/skuza-oss/Leowenya/pull/652), [#653](https://github.com/skuza-oss/Leowenya/pull/653), [#654](https://github.com/skuza-oss/Leowenya/pull/654), [#655](https://github.com/skuza-oss/Leowenya/pull/655), [#657](https://github.com/skuza-oss/Leowenya/pull/657), [#659](https://github.com/skuza-oss/Leowenya/pull/659), [#682](https://github.com/skuza-oss/Leowenya/pull/682), [#688](https://github.com/skuza-oss/Leowenya/pull/688)
- Anon0ne — [#664](https://github.com/skuza-oss/Leowenya/pull/664)
- aqu1nex — [#529](https://github.com/skuza-oss/Leowenya/pull/529)
- bangforyourbuck-sudo — [#467](https://github.com/skuza-oss/Leowenya/pull/467), [#472](https://github.com/skuza-oss/Leowenya/pull/472)
- Bauboy — [#558](https://github.com/skuza-oss/Leowenya/pull/558)
- cergo666 — [#313](https://github.com/skuza-oss/Leowenya/pull/313)
- ChildishKauai — [#692](https://github.com/skuza-oss/Leowenya/pull/692)
- Dark3581 — [#345](https://github.com/skuza-oss/Leowenya/pull/345)
- Excaliburcccc — [#276](https://github.com/skuza-oss/Leowenya/pull/276)
- Fentom — [#703](https://github.com/skuza-oss/Leowenya/pull/703)
- Kal0s-design — [#363](https://github.com/skuza-oss/Leowenya/pull/363), [#364](https://github.com/skuza-oss/Leowenya/pull/364)
- rinsrevenge — [#360](https://github.com/skuza-oss/Leowenya/pull/360), [#367](https://github.com/skuza-oss/Leowenya/pull/367), [#369](https://github.com/skuza-oss/Leowenya/pull/369), [#370](https://github.com/skuza-oss/Leowenya/pull/370), [#371](https://github.com/skuza-oss/Leowenya/pull/371), [#373](https://github.com/skuza-oss/Leowenya/pull/373), [#376](https://github.com/skuza-oss/Leowenya/pull/376), [#377](https://github.com/skuza-oss/Leowenya/pull/377), [#384](https://github.com/skuza-oss/Leowenya/pull/384), [#386](https://github.com/skuza-oss/Leowenya/pull/386), [#387](https://github.com/skuza-oss/Leowenya/pull/387), [#388](https://github.com/skuza-oss/Leowenya/pull/388), [#389](https://github.com/skuza-oss/Leowenya/pull/389), [#390](https://github.com/skuza-oss/Leowenya/pull/390), [#391](https://github.com/skuza-oss/Leowenya/pull/391), [#392](https://github.com/skuza-oss/Leowenya/pull/392), [#393](https://github.com/skuza-oss/Leowenya/pull/393), [#394](https://github.com/skuza-oss/Leowenya/pull/394), [#396](https://github.com/skuza-oss/Leowenya/pull/396), [#397](https://github.com/skuza-oss/Leowenya/pull/397)
- xiuyanawa — [#294](https://github.com/skuza-oss/Leowenya/pull/294)
- Zerohoon00 — [#281](https://github.com/skuza-oss/Leowenya/pull/281)

Additional thanks to megumiss for the original Simplified Chinese translation, SlickAmogus for alias-pool work, fromthemoonx for save import testing, and rtho782, deebsy and vMohammad24 for upstream texture and allocation fixes.

## 0.6.1 - Nightclub lighting and aiming stutter

- Fixed bright blocks in nightclub fog by restoring the original lighting shader. Updates also ignore the affected file left by 0.6.0 ([#663](https://github.com/skuza-oss/Leowenya/issues/663), [#675](https://github.com/skuza-oss/Leowenya/issues/675)).
- Reduced texture loading stalls that can cause frame drops when aiming or during gunfights ([#680](https://github.com/skuza-oss/Leowenya/issues/680)). Thanks to [iPixzl](https://github.com/iPixzl/Leowenya/tree/ba78cbcbebeb9a236ac6ce1632a5e6ca3cdfb484) for the texture streaming work adapted for Leowenya.
- Keep your shader cache. Only pipelines that used the affected shader need to rebuild.

## 0.6.0 - Frame pacing, streaming and cutscene transitions

### Rendering and memory
- Leowenya keeps DLSS Super Resolution available while Ray Reconstruction runs. When the first upscale uses Ray Reconstruction and the GPU has enough spare memory, Leowenya prepares the fallback early. This reduces the risk of a pause when a cutscene needs Super Resolution. The renderer still checks that lighting and surface data are current.
- Fixed a startup race that could discard previously used graphics pipelines. Lazy Pipeline Compilation now prepares compute pipelines and previously drawn graphics during loading to reduce the risk of the opening cutscene dropping into an unfinished world during a long stall.
- Previously drawn pipelines and shadow casters load ahead of gameplay while memory permits. The runtime checks free RAM and Windows commit headroom before retaining more. Some startup work may take longer in exchange for fewer pipeline builds during play.
- Added GPU texture detiling, sparse texture allocation on supported hardware and compaction under VRAM pressure. Released unused shader data after warmup and reduced redundant graphics barriers.
- Reduced heap creation during busy transitions by allocating textures in larger blocks when VRAM permits. Limited GPU detiling scratch space to 16 MiB. Bursts can fall back to CPU detiling. Optional texture compaction now checks memory pressure before inspecting heaps and skips busy streaming queues.
- Fixed copy-queue and texture mapping races, shoreline color fringes and invalid ray-tracing geometry. Updated the volumetric lighting shader.

### Scheduling and diagnostics
- Fixed a delay where waiting on a CPU fence could start graphics-device initialization before there was any GPU work to finish.
- Adjusted command-list translation priority and CPU power policy. On supported hybrid CPUs, background decompression and in-game pipeline workers can use a separate set of efficiency cores. Worker counts now account for the processors available to the frame threads.
- Added timing details for long frames and reasons for DLSS Frame Generation pauses. The timing fields can overlap across threads. See the README for tuning and troubleshooting.
- These changes target stalls. Results depend on scene, driver, available memory and cache state.

### Installation and cache
- Use **Leowenya-Setup.exe** for a per-user Windows install or **Leowenya-win64.zip** for a portable install. Verify either download with **SHA256SUMS.txt**. Existing portable installations can continue using the launcher updater.
- **Keep your existing cache.** The shader translator is unchanged from 0.5.5. The new executable refreshes the warm pipeline manifest and changed shaders can rebuild affected pipelines. The first launch can take longer.

### Credits
Thanks to the upstream Leowenya and LarpCity contributors, OceanDrive, DarlingLucia, rison1337 for the shoreline fix (#443), and Xmarc / [recompdev](https://github.com/recompdev/tequila) for Tequila's scheduling, pipeline retention and hitch diagnostics work. Leowenya adapts those changes with its own memory limits and camera-data checks.

## 0.5.5 — Warm Pipeline Manifest, Red Smoke Compiler Fix, Ray Reconstruction Moiré Fix, 16:10, Languages & Launcher Polish

> **First launch after upgrading (~5–7 min one-time, >92% cache preserved):** Fixing the `narrow_guarded_selects` shader compiler bug triggers a one-time CPU DXIL re-translation and recompiles only the ~5% of pipelines (`~5,520` of `107,356`) whose DXIL actually changed — **over 92% of your existing D3D12 pipeline blobs remain cached on disk**. Every launch after that uses the new **Warm Pipeline Manifest** (`warm-manifest-v1.bin`) and completes startup in **~10 seconds**.

### Startup Speed & Pipeline Caching
- **Near-instant warm launches via `warm-manifest-v1.bin` (ported from `larpcity/Leowenya`):**
  - Persists a validated mapping from title pipeline keys to on-disk blob hashes (`crates/leowenya-gpu/src/pipeline/manifest.rs`), skipping ~97% of already-cached graphics pipelines (`~104,665` of `107,356` in ~70 ms) without re-translating shaders or rebuilding host descriptions (`LEOWENYA_WARM_MANIFEST=0|1|verify`, default on).
- **Hide "Compiling pipelines" banner option (#223):**
  - Added **Hide Compiling Pipelines Banner** in **Settings → Graphics** (`LEOWENYA_HIDE_PIPELINE_BANNER=1`) to hide the top-of-screen banner while background compilation continues.

### Visual & Shader Fixes
- **Fixed red/orange smoke & explosions at night and indoors (#222 — huge credit to Heyguys34 for isolating `6a17862db2c70793` and the `FOLD` pass):**
  - Fixed a live-arm corruption bug in `narrow_guarded_selects()` (`crates/leowenya-shader/src/emit/bitcode/opt.rs`) where dead `select` instructions (`uses == 0`) mutated operands shared with live arms during the backward pass, stripping the `Texture3D` volumetric ambient Red channel on `ptfx_PS_alphathreshold_mv_uvdistort` and ~5,500 affected pipeline permutations.
- **Fixed bright screen-door moiré in DLSS Ray Reconstruction (PR #242 by @Jaerin):**
  - Preserved the signed normal-to-view dot product in `crates/leowenya-gpu/src/rr/convert.rs` and clamped `saturate(abs(NoV))` inside `EnvBRDFApprox2` so back-facing normals no longer collapse to grazing angles.
- **Cleaned retired shader overrides from the release package (#227):**
  - Excluded 13 retired `.dxil` files from `Leowenya-win64.zip` (now ships 163 active shaders instead of 176).

### Frame Generation & Display
- **Fixed `frame_generator = xess` in `settings.ini` silently falling back to DLSS FG (#265):**
  - `dlssfg::ask_generator()` now retains `3` (`xess`) and `xefg::asked()` falls back to `settings.ini` when `LEOWENYA_XESS_FG` is unset.
- **Cleaner DLSS-G re-arm & fewer sync-present mutex skips (#227):**
  - Split `dlssg_rearm()` into a clean two-frame `Off → On` transition to eliminate same-frame duplicate `slDLSSGSetOptions` calls.
- **16:10 resolutions & auto-ultrawide support (PR #233 by @SixEyedVixen):**
  - Added `3840×2400`, `2560×1600`, `1920×1200`, `1680×1050`, and `1280×800` presets with automatic `leowenya-ultrawide` scaling and proper UI plane backbuffer budgeting.
- **Dynamic Default resolution label (#227):**
  - Resolution dropdown now shows `Default (3840×2160 · Series X)` or `Default (1920×1080 · Series S)` dynamically based on the active console profile.

### Languages, Controls & Launcher Quality-of-Life
- **In-game Language selector + 12-language Launcher UI (#231, building on PR #137 by @megumiss):**
  - Added **Game Language** in **Settings → Game & Paths** (`LEOWENYA_GAME_LANGUAGE`, supporting all 13 title locales via `GetUserDefaultLocaleName` and `XPackageGetUserLocale`).
  - Added **Launcher Language** selector supporting 12 languages: English, Simplified Chinese, Traditional Chinese, Spanish, Portuguese (Brazil), French, German, Russian, Italian, Polish, Turkish, and Korean.
- **Auto-minimize launcher while playing:**
  - Automatically minimizes `Leowenya-launcher.exe` when the game starts and restores it on exit (default on; helps prevent WebView2 from interfering with NVIDIA Instant Replay / ShadowPlay).
- **Configurable Texture Retention Cache Budget in Launcher (#263):**
  - Exposed **Texture Retention Cache Budget (MiB)** (`LEOWENYA_KEPT_MIPS_MB`) under **Settings → Advanced** so 16–32 GB GPUs can keep more streamed texture mips resident in VRAM.
- **Right-stick minigame KBM prompts & control-enabled detection:**
  - Replaced `(R)` right-stick prompt glyphs in KBM mode with `Mouse` / directional mouse labels (`crates/leowenya-game/src/prompts.rs`) and upgraded `native_actions.rs` to check the title's per-control resolved enabled bit (`[control + 0x158] & 2`).

## 0.5.4 — 8 GB VRAM DLSS Frame Gen Hotfix, 32 GB Compile RAM Guard & PC Setup Pagefile Fix (No Shader Recompile)

Drop-in hotfix over `v0.5.3` with **zero shader or pipeline cache invalidation** (all `v0.5.3` compiled shaders and pipelines stay intact):

- **Fixed DLSS Frame Generation shutting itself off past ~7 GB VRAM on 8 GB GPUs:**
  - Accepted `sl::Result::eWarnOutOfVRAM` (`39`) in `slDLSSGGetState` alongside `slDLSSGSetOptions` (`dlssg_result_ok`). Previously, Streamline's non-fatal VRAM warning made `dlssg_state()` return `None`, causing the stuck-FG watchdog to shut off working DLSS Frame Generation every 90 frames.
- **Fixed physical RAM exhaustion / pagefile thrashing during startup pipeline compilation on 32 GB PCs (#239):**
  - `wait_for_commit_headroom` now monitors both virtual commit (`ullAvailPageFile`) and available physical RAM (`ullAvailPhys`), throttling extra bulk compile workers whenever either drops below 2 GiB until both recover above 3 GiB, and caps default 32 GB RAM worker concurrency at 8.
- **Fixed false PC Setup pagefile free-space warning when the pagefile is on a non-`C:` drive (#236):**
  - PC Setup now reads the actual configured drive(s) from Windows `PagingFiles` / `ExistingPageFiles` instead of always checking free space on `C:`.

## 0.5.3 — Stability, Mouse Smoothness, Visual Fixes, GPU Crash Prevention & Faster Startup Compiles

> **Partial pipeline rebuild on first launch:** The mirror makeup shader fix (`larpcity/Leowenya` #3260 + #3261) triggers a quick one-time CPU DXIL re-translation and rebuilds ~6,000 affected pipelines through the GPU driver (~93% of existing pipeline blobs remain cached on disk). Startup worker scaling has also been upgraded to speed up that rebuild.

### Mouse & Camera Smoothness
- **Fixed mouse camera stepping/stutter at locked frame rates:**
  - Spawned a dedicated `HWND_MESSAGE` raw-input thread (`Leowenya-raw-mouse`, `RIDEV_INPUTSINK`) so raw mouse reports accumulate in real time instead of beating against the title's once-per-frame `PeekMessageA` pump (`LEOWENYA_MOUSE_RAW_THREAD=0` opt-out, automatic fallback).
  - Packed `(dx, dy)` into an indivisible lock-free `AtomicPair` and extended multi-camera latch sharing across the same engine tick (`ENGINE_TIME_MS`).
- **Fixed fast mouse-turn motion-vector breakup (#117 — ported from `larpcity/Leowenya` PR #3362 / SASKOMANDO):**
  - Removed the title's ~330 deg/s camera turn-rate clamp (`0x87_52D4`, opt-out `LEOWENYA_TURN_LIMIT=1`) so DLSS/XeSS and Frame Generation get accurate motion vectors during quick flicks.

### Visual Fixes
- **Fixed mirror makeup turning faces dark and glossy (#199 — ported from `larpcity/Leowenya` PRs #3260 + #3261 by @iPixzl):**
  - Routed compact pixel exports to the enabled `SV_Target` rows (`CB_SHADER_MASK`) and bounded the decoration blur's scalar table SRV reads so out-of-bounds reads return zero as on console.
- **Fixed blue/red/purple haloing & outlines around water and edges (#215 — ported from `larpcity/Leowenya` #1816 by @hasmangreg & @ivorycrayon):**
  - Bounded host alias-pool overlaps to each pair's common console bytes scaled to host size (`LEOWENYA_ALIAS_OVERLAP_LIMIT`, default on).

### Stability, Crashes & GPU Device-Removed Prevention
- **Fixed GPU device-removed (`0x887A0005` / `0x887A0006`) & async-compute illegal state barriers (#206, #165, #220):**
  - Stopped `PreludeWork::Fills`, `card_constants_at`, and `own_use`/`own_back` from emitting graphics-only resource states (`GENERIC_READ`, `PIXEL_SHADER_RESOURCE`, etc.) on `D3D12_COMMAND_LIST_TYPE_COMPUTE` command lists, hardened compute enhanced-barrier sanitization, and added an **Async Compute Queue** toggle in **Settings → Advanced** (`LEOWENYA_ASYNC_COMPUTE=0` when off).
  - Ported 11 upstream stability fixes from `Leowenya` / Clancy `v1.7.1`: cross-queue RT ordering (`rt_read`/`rt_write` in `Touch::meet`), `PERFORM_UPDATE` BLAS geometry/flag validation (`#5464`), owned `Shifts<B>` backing buffers + `VIEW_SLACK = 4096` for typed buffer views (`#5488`/`#5522`), post-refresh `HeapPass` stamp publication (`#5504`), relay-merge `write_mapped`/`take_stored` + off-lock shadow retirement (`#5122`/`#5470`), `wcheap` read-lock unlock guard (`#5466`), unaligned `Bytecode` reads in `create_stream` (`#5473`), `QueuedRequest` `IDStorageFile` lifetime pins (`#5461`), and `xasync` completion queue/routine retention (`#5490`).
- **Fixed pipeline compilation worker deadlock on low commit headroom (PR #209 adapted, thanks @Ioneelll):**
  - Moved `wait_for_commit_headroom` before popping work so workers `>= 2` never sleep while holding queued pipelines, exiting cleanly once bulk startup finishes (`COMMIT_LOW_BYTES = 2 GiB`, `RESUME_BYTES = 3 GiB`).
- **Faster & safer startup pipeline compilation (ported from `larpcity/Leowenya`):**
  - Scales startup menu-hold workers up to 100% of logical cores capped by installed RAM (4 on 16 GB, 6 on 24 GB, 12 on 32 GB, 16 on 64 GB, 24 on >64 GB; extra burst threads exit once gameplay begins) and accepts `LEOWENYA_PRELOAD_THREADS` / `LEOWENYA_PRELOAD_CPU` alongside `LEOWENYA_PIPELINE_WORKERS`.
- **Fixed 8 GB VRAM FPS collapse after 15–20 minutes (#210 — PR #186 by @Pharex38):**
  - Restored `D3D12_RESIDENCY_PRIORITY_HIGH` on alias-pool heaps for `<10 GiB` GPUs (`LEOWENYA_RESIDENCY_ALIAS_POOL`, default on).
- **Fixed XeSS FG + NVIDIA Reflex sleeper contention (#224):**
  - Automatically pauses raw NVAPI Reflex while Intel XeSS Frame Generation runs its own XeLL pacer (`LEOWENYA_REFLEX_WITH_XEFG=1` opt-in override).
- **Fixed DLSS-G stuck recovery & out-of-VRAM error code (#205, thanks @ghosted111):**
  - Corrected `RESULT_WARN_OUT_OF_VRAM` from `24` (`eErrorExceptionHandler`) back to `39` (`eWarnOutOfVRAM`), fed persistent `dlssg_state() == None` failures into stuck-FG recovery, and logged `dlssg_rearm()` results.
- **Fixed MFG-Unlocker 3×/4× detection on RTX 20/30/40 (#198, thanks @ancodctrl):**
  - Detects loaded MFG-Unlocker DLLs so 3×/4× stays selectable on older RTX cards (`LEOWENYA_MFG_STREAMLINE_MOST=1` opt-out, while still honoring `stepped_down_max`).
- **Fixed live F10 frame-rate cap changes applying the previous value (#219, thanks @41437y):**
  - `apply_live_fps()` now applies the new interval immediately and guards against stale `SetFrameIntervalX` calls from the title during commit.
- **Fixed DirectStorage audio/streaming slowdown on busy CPUs (#185, thanks @zaafonin):**
  - Restored decompression worker priority to `THREAD_PRIORITY_NORMAL` (while keeping audio threads protected at `HIGHEST` / `TIME_CRITICAL`).
- **Slab backing for oversized ray-tracing BLAS (#158 — RT fix from PR #178 by @Jaerin):**
  - Added dedicated slab backing for oversized bottom-level RT acceleration structures while keeping `LEOWENYA_WAIT_PIPELINES` non-blocking by default.
- **Fixed 1 px-short borderless window when tearing is disabled (#207 — PR #196 by @endcerro):**
  - Stopped `LEOWENYA_NO_TEARING` and oversized swap chains from forcing the 1 px-short composed borderless mode (`LEOWENYA_BORDERLESS_COMPOSED=1` opt-in).
- **Cross-platform release zip entry paths (PR #179 by @endcerro):**
  - Release archives now use forward-slash `/` paths cleanly on Windows PowerShell 5.1.

## 0.5.2 — DLSS Frame Gen Pacing Fix, Explicit VSync, Deferred-List Crash Fix, RT Compaction, Weather Fix & Community PRs (No Full Shader Recompile)

Drop-in update over `v0.5.0`/`v0.5.1` with **zero shader-translator cache invalidation** (all `v0.5.0` compiled shaders stay intact; only the single particle light-atlas replacement shader `2561af9577c47289` recompiles):

- **Fixed DLSS Frame Generation pacing, camera jumpiness, random cut-outs & inflated FPS overlay (#156, #157, #161):**
  - Restored the proven Streamline 2-buffer swap-chain and tagging path (re-enabling RTX 50 hardware flip metering and eliminating the `v0.5.0` sync-present mutex sawtooth), with optional `LEOWENYA_SL_BUFFERS` (`2..=8`, default `2`).
  - Expanded the DLSS-G input copy ring (`COPY_SLOTS = 12`), persisted `slDLSSGSetOptions` step-down so Ada/Ampere cards never churn options per present, auto-promoted Reflex `Off -> On` while DLSS FG is active, disabled Streamline debug text, cleanly disabled DLSS-G during `ResizeBuffers`, and replaced fabricated generated-frame counts with a honest 5-present post-rearm grace window.
- **Explicit VSync toggle + Streamline DLSS-G VSync support (#145, thanks @thesedperson):**
  - Added a dedicated **VSync** toggle (`LEOWENYA_VSYNC=1`) beside **Allow Tearing** in **Settings → Graphics**.
  - Wired `is_vsync_support_available` from `slDLSSGGetState` and switched presents to `Present(1, 0)` when VSync is on and supported (including Streamline DLSS-G), logging `tearing`, `vsync`, and `sync_interval`.
- **Fixed background / minimized crash in `nvwgf2umx.dll` on deferred list threads (`0xC0000005`):**
  - Pinned every COM object pointer (`Pipeline`, `Resource`, `Heap`, `Signature`, query heaps, barriers, copy textures) recorded into deferred command lists (`thin.rs`) via `IUnknown::AddRef` until translation finishes or drops.
- **Fixed cars vanishing when shot/crashed & RT copy refusals (#158, #66, #164 — PR #154 by @NAJEMWEHBE):**
  - Preserved `Structure::compactable` across in-place RT acceleration-structure updates, kept custom user `LEOWENYA_*` environment overrides intact (#57), and added `pnpm` preflight checks to `build-release.ps1` (#128).
- **Fixed 32 GB RAM exhaustion during shader/pipeline compilation (#149, #129 — PR #153 by @NAJEMWEHBE):**
  - Bounded the pipeline blob writer queue (`min(256 MiB, commit_headroom / 8)`) with Condvar backpressure and shared a single D3D12 device across offline shader preparation.
- **Ray Reconstruction descriptor ring & tight-budget VRAM headroom (#114, #99 — PR #150 by @NAJEMWEHBE):**
  - Replaced per-frame `CreateDescriptorHeap` + destroy in RR G-buffer conversion with a persistent shader-visible descriptor heap ring, lazy optional guides, and reserved tight-budget VRAM headroom.
- **DLSS / CPU polish (#67, #88, #40 — PR #151 by @NAJEMWEHBE) & particle light-atlas `precise` restore (#106 — PR #152 by @NAJEMWEHBE):**
  - Monotonic `DLSS_MOST` (never transiently drops 4× on resume), non-finite/non-positive `pre_exposure` sanitization, direct `list7.OMSetDepthBounds` (no per-call `QueryInterface`), zero-alloc stack tag arrays in `streamline::tag()`, and restored 1,721 `precise` qualifiers on `2561af9577c47289.compute.hlsl`.
- **Automatic foreign `shader-replace` safety & PC Setup cleanup:**
  - Automatically falls back to the unreplaced translated shader if D3D12 refuses a root signature or PSO using a foreign/stale `shader-replace` override, and flags foreign shader packs in **PC Setup** with one-click **Remove foreign shaders**.
- **Experimental Dynamic Weather Fix (opt-in, off by default):**
  - Ported from `sov87/leowenya-weather-fix` & LarpCity PR #3715 (`@sov87`, `@maxdoorman`, GPL-3.0-or-later) with atomic 11-hook install and full rollback on partial failure. Enable under **Settings → Game → Dynamic Weather Fix (Experimental)** (`LEOWENYA_WEATHER_FIX=1`).
- **Launcher & XeSS UX polish:**
  - Clarified Intel's hardware 2× cap for XeSS Frame Generation on NVIDIA/AMD GPUs (3×/4× require Intel Arc), auto-clamped 3×/4× to 2× in the launcher for FSR and non-Intel XeSS, and removed the broken `Ray Tracing: Off` toggle (migrating legacy `rt: "off"` configs to hardware RT).

## 0.5.1 — Audio Crackling & Frame-Pacing Hotfix (No Shader Recompile)

Drop-in hotfix over `v0.5.0` with **zero shader-cache or PSO-cache invalidation** (all `v0.5.0` compiled shaders stay intact):

- **Fixed audio crackling regression on 6-core / busy CPUs:**
  - `placement::SetThreadPriority` now always preserves `THREAD_PRIORITY_TIME_CRITICAL` so the game's real-time audio mixer is never clamped down to `ABOVE_NORMAL` on `<=12T` CPUs.
  - Restored `THREAD_PRIORITY_HIGHEST` for `leowenya-apu` (Opus audio decode) and `leowenya-dsp` (FFT convolution reverb) on all CPUs so heavy render/translator threads never preempt audio.
- **Fixed frame pacing & micro-stutter across 30/40/60 FPS caps and 8C+ CPUs:**
  - Restored frame-cap `SPIN_MARGIN` from `250 µs` back to `1500 µs` (`1.5 ms`) to absorb Windows `sleep()` timer overshoot for smooth capped frame pacing.
  - Restored `leowenya-relay` (GPU submit) and `leowenya-land` (fence landing) worker priority to `ABOVE_NORMAL` on `<=12T` CPUs and full MMCSS `"Games"` on `>12T` CPUs instead of dropping them to `NORMAL`.
  - Ported LarpCity `#5602`: raised `fence_wait_detour` `WaitOnAddress` safety-net timeout from `1 ms` to `25 ms`, eliminating tens of thousands of spurious 1 ms OS timer wakeups per session.
  - Restored DirectStorage decompression workers to `BELOW_NORMAL` priority so streaming bursts never preempt frame submission or audio.

## 0.5.0 — Massive City CPU Speedup (+27%), Intel XeSS 3.0.2 (SR & FG), RTX 50 White Cutscenes Fix & NVIDIA Visual Overhaul

> **One-time shader recompile:** This release includes DXIL compiler optimizations and the RTX 50 auto-exposure fix, so your shader cache will rebuild once after updating (click **Prepare Shaders** before playing). All saves, settings, and runtimes stay intact.

### Major Performance (+27.1% CPU-bound City FPS)
Measured in symmetric alternating A/B runs vs `v0.4.15` on an RTX 3070 + 6C/12T CPU (Series S, RT Hardware):
- **City Spin (CPU-bound, 720p DLSS Ultra Perf):** `30.60 → 38.90 FPS` (**+27.1%**), 1% low `28.10 → 34.80 FPS` (**+23.8%**), median CPU frame prep `9.00 → 5.90 ms` (**−34.4%**).
- **City Spin (1080p DLSS Quality):** `28.70 → 31.20 FPS` (**+8.7%**), 1% low `26.00 → 28.70 FPS` (**+10.4%**), median CPU frame prep `9.60 → 5.10 ms` (**−46.9%**).
- **Prologue (GPU-bound, 1080p DLSS Quality):** `50.20 → 51.40 FPS` (**+2.4%**).
- **What's under the hood:**
  - Multi-threaded deferred command lists + true async compute queue enabled by default, batch-stealing `thin::submitted` with priority promotion, lock-free `HostHeap::make_from` / `resource::hosted` / `DONE_WAITERS`, and `WaitOnAddress` fence waits.
  - Zero-copy standing descriptor table fast path, `byte_views` SRV cache (~2,500 SRVs/frame), `HostList` MRU/dirty-mask tracking, minimal-span `SetRoot32BitConstants`, sharded barrier-aware heap-feed coalescing, O(1) wave-batched `mips_send`, and 128-byte unrolled AVX2 `safecopy`.
  - 6-core scheduler pack (bounded watch backoff, empirical 6-translator default, 4-class DirectStorage priority, ToolHelp32 D3D Background Thread throttling, `NtQuery` overlay telemetry) and 8 GB VRAM shield (cold-residency tuning + fixed `0x887A0001` illegal `SetResidencyPriority` on placed mips).
  - Shader compiler upgrades: OceanDrive `fold_simple_diamonds` + 4-lane descriptor loads, CFG simplification (`#3758`), parallel shader indexing, and cold-compile dedup (`#4434`).

### Intel XeSS 3.0.2 Super Resolution & Frame Generation (2×–4×)
- **Full Intel XeSS 3.0.2 support:** Works on **NVIDIA GPUs** as well as Intel/AMD. Includes **XeSS Super Resolution** and **XeSS Frame Generation (2×, 3×, 4×)** with **1-click Install XeSS** in the launcher (Play, Settings, and Runtimes, verified via pinned SHA-256).
- **Recommended Frame Generation:** In testing on NVIDIA GPUs, **XeSS Frame Generation** currently delivers the smoothest frame pacing and cleanest horizontal camera pans compared to DLSS FG and FSR FG.
- **Streamline DLSS-G overhaul:** Upgraded Streamline swap chains to 4 back buffers (`LEOWENYA_SL_BUFFERS`, default `4`), proxied direct command queue + DXGI factory, automatic NVIDIA Reflex On when DLSS FG is active, `use_markers_to_optimize = false`, `VALID_UNTIL_PRESENT` tagging, and validated camera/projection constants (`LEOWENYA_SLFG_NO_CAMERA=1` toggle) + Alt-Tab and map-screen auto re-arm (`#67`).

### Visual & Stability Fixes
- **RTX 50 white cutscenes / auto-exposure runaway fixed (PR #142 by @nuntax; fixes #39, #40, #54, #90, #115, #146):** Stops `narrow_raw_loads` from shifting leading components on wide `rawBufferLoad` calls, fixing solid-white 21:9 letterboxed cutscenes on Blackwell / 610.x drivers while keeping trailing-component trimming.
- **NVIDIA black objects, tree model swapping & flickering fixed (#109, #31, #63):** Retired 13 hand-written graphics-stage shader replacements that lacked the `#2811` `USER_ZERO` fix and added automatic stale-shader pruning during launcher updates (all 92 compute replacements remain active).
- **Unbounded commit charge during shader/pipeline compilation fixed (#129):** Throttles bulk pipeline compilation workers automatically whenever Windows available commit headroom runs low (plus `LEOWENYA_PIPELINE_WORKERS` override).
- **Ray-traced sunlight leaks indoors fixed (#66):** Applied `fast_trace_flags` only to TLAS ray queries instead of BLAS geometry.
- **Prevent display sleep & zombie headless window (#96, #121):** Keeps the display awake during gamepad play (`SetThreadExecutionState`) and exits cleanly if the game window handle is destroyed externally.
- **20-second stall stack dumps & clearer crash diagnostics (#122, #119, os error 1455):** Captures thread stacks at 20 s (before the title's 30 s watchdog kills the process), classifies `0xC0000005` watchdog exits and Windows pagefile OOM (`os error 1455`) accurately, and moves noisy `RT-HOST` messages off stderr (`#42`).

### New Launcher Controls & Polish
- **World & Performance sliders (applied live):** Draw Distance, Crowd Density, and Traffic Density under **Settings → Graphics** to cut CPU load in the city.
- **Allow Tearing toggle (#145):** Turn Off under **Settings → Graphics** (`LEOWENYA_NO_TEARING=1`) if you see horizontal tearing on non-VRR or hybrid laptop displays.
- **20 FPS cap option (#144):** Added `20` to FPS Cap choices (Play, Graphics, and F10 menu) for lower-end CPUs pairing a 20 FPS base with 2×/3× Frame Generation.
- **Subrender Workers clamped to 5–8 (#95):** Matches the runtime bitmask cap so selecting higher values never silently falls back to 5.
- **Launcher fixes:** Clear `Experimental` badges (`#79`), `dataDir` path warning (`#60`), fixed failure banner action buttons (`refineFailureNotice`), and merged community PRs `#74` (window restore) and `#82` (runtime download polish).

## 0.4.15 — Fixed v0.4.14 Package (Correct Game Executable)

- **v0.4.14 shipped an old `Leowenya.exe`:** the v0.4.14 download had the new launcher but a game executable from before v0.4.12. Ultrawide, DualSense triggers and haptics, DLAA / Ultra Quality, the City CPU Pack, the NVIDIA black-objects fix and the `mods` folder did not work, even though the launcher showed their options. This release ships the right `Leowenya.exe` with everything listed for 0.4.12–0.4.14. Update and everything works as described; no settings change is needed.
- **Release check:** both programs now carry a build ID, and the release script refuses to package an executable from any other build, so this cannot happen again. `Leowenya.exe` writes its build ID at the top of its log.
- **VI-Ultrawide credits** are back in `licenses\` (left out of the v0.4.14 zip).

## 0.4.14 — City CPU Pack (+7% FPS), DualSense Adaptive Triggers & Haptics, DLAA / Ultra Quality, Simple F9 Overlay

Drop-in update over `v0.4.13` with **zero shader-cache or PSO-cache invalidation**:

- **City CPU Performance Pack (+2.25 fps / +7.4% median in city A/B benchmark on RTX 3070, even larger on CPU-bound setups):**
  - **8-shard fed graphics heap (`#3859`):** eliminates global mutex contention across worker threads and copies upload bytes outside the lock.
  - **Pager refusal spin-loop backoff (`#3746`):** stops streaming threads from burning a full CPU core when VRAM budget saturates in the city.
  - **Intel `CLZERO` load-time binary patching (`#4648`):** replaces Xbox `clzero` zeroing loops with native x86-64 thunks on Intel CPUs instead of trapping via Windows VEH exceptions.
  - **Multi-threaded row-band texture detile (`#3635`):** splits large (>= 16 MiB) texture detiles across up to 4 threads.
  - **Faster decompression, audio & memory:** `libdeflate 1.27` (3x faster zlib), `libopus 1.5.2`, XMA 2-level O(1) VLC + `quant_table()`, and 256 MB arena page retention (`LEOWENYA_ARENA_KEEP`, default 256 MB).
  - **Direct GPU alias copies (`LEOWENYA_ALIAS_DIRECT`):** copies same-family aliased textures directly on the GPU; opt-in `LEOWENYA_ASYNC_COMPUTE=1` for true compute queue.
- **DualSense adaptive triggers, PS5 rumble, light bar & USB haptics (#48, #52, #55):** ported from LarpCity (`#1525`, `#840`, `#1380`, `#1672`) with launcher controls under **Controls** (adaptive triggers, trigger strength, light bar, USB haptics).
- **Native / DLAA and Ultra Quality upscaler modes (PR #46 by @endcerro):**
  - **Native / DLAA (1.0):** renders at full output resolution (DLAA on DLSS, Native AA on FSR). Series X only (hidden and safely clamped to Quality on Series S).
  - **Ultra Quality (0.77):** 1472x832 at 1080p, between Quality and Native, works on both profiles.
- **Simple F9 Performance Overlay:** pressing **F9** now cycles **Off → Simple** (compact 2-row corner HUD: FPS, frame-gen rate, frame time, and 1% low) **→ Full** (graph, lows, GPU, CPU, busiest thread, RAM, VRAM breakdown, pipelines) **→ Off**. `LEOWENYA_PERF_OVERLAY=mini` starts in Simple mode.
- **Controller tutorial pop-ups fix:** detects connected Xbox/XInput controllers at startup (matching PlayStation detection) so tutorial pop-ups show controller prompts instead of keyboard keys.
- **Smarter crash banner & launcher guard (#32):** GPU reset (`0x887A0005`) banners only suggest fixes not yet applied in PC Setup (with 1-click **Apply missing fixes** / **Open Graphics Settings** / **Open Logs Folder** buttons), and the launcher refuses to spawn `Leowenya-launcher.exe` recursively if mistakenly selected instead of `Leowenya.exe`.

## 0.4.13 — Ultrawide, CPU in the Overlay

- **Ultrawide support (#35):** new **Ultrawide** toggle in the Graphics page. With it on, the game renders at your monitor's own resolution (21:9 such as 3440x1440, 32:9 such as 5120x1440, or any other shape) with the HUD, menus and loading art laid out for it. This is [VI-Ultrawide](https://github.com/outcome/VI-Ultrawide) v0.1.9 by **outcome**, built into `Leowenya.exe`; thanks to outcome for it. Options (fixed resolution, FOV, HUD size) are in `ultrawide\uw-options.ini`. Off by default.
- **CPU in the performance overlay (F9):** Leowenya's CPU use, the whole PC's, and the busiest thread as a share of one core (shown in orange from 90 %, where that thread limits the frame rate).

## 0.4.12 — Black Textures Fix, PC Setup, Mods Folder

- **Fewer black or flashing cars, faces, props and terrain on NVIDIA (#31, #36, #38):** ported LarpCity's fix (PR #2811) for an NVIDIA driver bug that hands some shaders an older draw's data, which got worse over a session and happens on every VRAM size. The shader cache is rebuilt once after updating.
- **New PC Setup page:** checks pagefile, NVIDIA shader cache profile, the GPU used on two-GPU PCs, hardware-accelerated GPU scheduling, driver, game files, controller remappers, overlays, RAM and disk, and the right settings for your VRAM (Series S; texture detail −2 on 6 GB cards). **Apply all recommended** fixes them in one go. Opens once on first start.
- **Import saves from LarpCity:** PC Setup finds LarpCity saves (or a folder you pick) and copies them in, backing up your Leowenya saves first.
- **Mods folder:** `.dll` / `.asi` mods in `mods\` beside `Leowenya.exe` load before the game starts (ported from LarpCity; `.asi` files beside ViceHook are left to it; `LEOWENYA_NO_MODS=1` turns it off).
- **MFG-Unlocker menu no longer pops up on first start:** Leowenya already configures it; open it with its hotkey when you need it.
- **Clearer crash messages:** `0xE06D7363` crashes now say what failed with a hint, and crashes while preparing shaders get their own advice (click Prepare Shaders again; it continues where it stopped).
- **NVIDIA only:** Leowenya is now stated as NVIDIA-only. AMD users: please use LarpCity's AMD build.

## 0.4.11 — Series S at 4K Crash Fix

- **Series S no longer crashes at start with a 4K output (`0x80000003` at `+0x247af2d`):** switching the console profile to Series S after playing on Series X (which saves a 3840x2160 output), or choosing 4K on Series S, crashed the game right away. Leowenya now sizes the title's back-buffer memory for 4K on both profiles.

## 0.4.10 — Update Mirror

- **Updates keep working when GitHub is down:** the launcher checks GitHub first and falls back to the mirror at [git.gtahub.st/skuza/Leowenya](https://git.gtahub.st/skuza/Leowenya) when GitHub cannot be reached or the download fails. Each download is still checked against the `SHA256SUMS.txt` of the release it came from.

## 0.4.9 — Foliage Vertex Explosion Fix

- **No more vertex explosions on palms, plants and ground cover (#16):** the four hand-written mesh shader replacements added in v0.4.6 (`adc5c689`, `89a62261` foliage, `a6a6702e` ground cover, `b7a81f5b` PBR mesh) are no longer shipped, and `Leowenya.exe` skips them even if an older copy is still in `shader-replace\` (the launcher update only adds files); the layer's own translated shaders are used for them again. The foliage ones mixed up meshlets in packed groups, so some triangles joined vertices from the wrong meshlet. Thanks to @dliedke for narrowing it down.

- **Clearer crash message (#12, #15):** when Leowenya itself stops on an internal error, the launcher now says so and shows where, instead of blaming VRAM, the pagefile or the GPU choice.

## 0.4.8 — Borderless Letterboxing on 16:10 & Ultrawide, Community & Support Links

- **Borderless fullscreen keeps the picture's shape (PR #22 by @SixEyedVixen):** on monitors that are not 16:9 (16:10 such as 2560x1600 or 1920x1200, ultrawide such as 3440x1440), borderless mode no longer stretches the 16:9 picture. The game window is sized to the picture and centred, with black bars over the rest of the monitor; the bars hide when the game is minimized and follow the window to another monitor or after a display or scaling change. 16:9 monitors behave as before. `LEOWENYA_BORDERLESS_STRETCH=1` brings back the stretched picture. Not applied under Wine.
- **Launcher:** new **Join Fluxer** (Leowenya community server) and **Support Leowenya** (Ko-fi) buttons at the bottom of the sidebar, above the version card. They open in your default browser.
- **README:** links to the [Leowenya Fluxer server](https://fluxer.gg/KWtkSeP9) and [Ko-fi](https://ko-fi.com/skuza).

## 0.4.7 — AMD RX 9070 XT `amdxc64.dll` Crash Fix, Async Opus/DSP Audio Crackling Cure, O(1) XMA Cursor & Fixed Launcher Crash Log Reader

Drop-in stability & audio hotfix over `v0.4.6` built with **Fat LTO (`x86-64-v3`)** and `Leowenya-launcher.exe` `0.4.7`:

- **AMD RDNA4 / RX 9070 XT `amdxc64.dll+0x861b9f` Crash Fix (Issue #8, LarpCity `#1723`):**
  - `getDimensions` on descriptor-heap buffers now uses a dedicated non-uniform handle (`size_view_handle` in `lower.rs`), `merge()` keeps uniform and non-uniform heap-handle indices apart (`heap_index_kinds` in `opt.rs`), and `fold_uniform_wave_reads` no longer clears `nonUniformIndex` on handles feeding `getDimensions`. Fixes the repeatable `0xC0000005` (`read 0x8`) crash in `amdxc64.dll` during shader compilation on RX 9070 XT (Adrenalin 25.x / 26.x).
- **Audio Crackling Fix — Async Opus Decode & DSP Reverb + O(1) XMA Reads (Issue #7, LarpCity `#3858` & `#3828`):**
  - **Async Opus & DSP Convolution (`apu.rs`, `dsp.rs`, `LEOWENYA_AUDIO_ASYNC`, default on):** Moves Opus packet decoding (`1..=4` `THREAD_PRIORITY_HIGHEST` workers) and 1024-frame FFT convolution reverb (`1..=2` `THREAD_PRIORITY_HIGHEST` workers) off the title's real-time audio mixing thread, preventing audio crackles during frame pacing or streaming spikes.
  - **O(1) Sequential XMA Frame Cursor (`xma.rs`, `audio.rs`):** Adds `PacketCursor` to carry the within-packet frame index across sequential XMA reads instead of rescanning from `first_frame_bit` on every frame (`O(N^2)` → `O(1)`).
- **Fixed Launcher Crash Log Lookup (`launcher/src-tauri/src/process.rs`, Issue #9):**
  - Fixed `read_recent_crash_tail` resolving `data\data\7952987A\crashes.log` instead of `data\7952987A\crashes.log`, so exact `0x80000003` offsets (like `+0x2237178` missing/corrupt `appdata0.rpf`) and faulting DLLs are now diagnosed reliably.

## 0.4.6 — Live Mid-Game KBM/PS5/Xbox Button Prompts, Native PS5/DS4 Controller Support (No SDL3 Needed), Crash Diagnostics & LarpCity Stability/Streaming PRs (0% Shader & PSO Cache Impact)

Drop-in update over `v0.4.5` with **0% DXIL shader-cache and 0% PSO-cache invalidation** (all cached shaders, pipelines, saves, settings, and runtimes stay intact). Built with **Fat LTO (`x86-64-v3`)** and `Leowenya-launcher.exe` `0.4.6`:

- **Live Mid-Game Auto-Switching Button Prompts (`Prompts = auto` — KBM ↔ PS5 ↔ Xbox, ported from LarpCity `#3135`):**
  - Embeds PC key caps, PlayStation symbols, and stock Xbox icons together into a single live Scaleform icon movie (`LEOWENYA_live.LiveIcon`) with an `ApplicationDomain.getDefinition` detour, so **every prompt already on screen** (HUD, instructional buttons bar, weapon wheel, map, settings, doors, vehicles, QTEs) switches live on the very next frame based on the last active input device, with stick-drift filtering and a 4-count raw mouse motion threshold so bumping the desk doesn't flip prompts.
- **Native Windows HID PlayStation Controller Support (`gameinput/playstation.rs`):**
  - DualSense, DualSense Edge, DualShock 4, and Sony Wireless Adapter now work out of the box over **USB and Bluetooth** with **zero `SDL3.dll` required** (automatically falls back to native HID whenever SDL3 is not installed or doesn't claim the pad), fixing "No controller input" reports on PS5/PS4 pads.
- **Ported LarpCity Stability & Streaming PRs:**
  - **`#3033` (`fence.rs`, `queue.rs`):** Held queue `Wait`/`Signal` entries now retain a COM reference (`FenceRef`), preventing `0xC0000005` use-after-free crashes when a fence is released while queued.
  - **`#3951` (`dstorage.rs`):** Per-worker `ReOpenFile` handle pool eliminates Windows `FILE_OBJECT` lock serialization across storage workers (~4× faster parallel archive reads during loading and driving).
- **Friendly Crash Diagnostics in Leowenya Launcher (`launcher/src-tauri/src/process.rs`):**
  - Automatically reads `data\7952987A\crashes.log` on non-zero exit and displays plain-English causes & fixes for `0xC0000005`, `0x887A0005`/`0x887A0006` (GPU device removed), `0xC0000409` (`WaterTarget`/iGPU/pagefile), `0x80000003` (exact `+0x...` game assertion offsets), and exit `78` (unsupported GPU).
- **Known Issue:**
  - **Glass RT reflections (#5):** Jason's body/clothes are missing in glass ray-traced reflections (only hair/cap/beard silhouette appears); tracked in [#5](https://github.com/skuza-oss/Leowenya/issues/5).

## 0.4.5 — HDR10 Output, Ray Tracing Off Moved to Advanced & Missing `shader-replace` Pre-Launch Guard (0% Shader & PSO Cache Impact)

Drop-in update over `v0.4.4` with **0% DXIL shader-cache and 0% PSO-cache invalidation** (all cached shaders, pipelines, saves, settings, and runtimes stay intact). Built with **Fat LTO (`x86-64-v3`)** and `Leowenya-launcher.exe` `0.4.5`:

- **HDR10 Output (`hdr = on` / `LEOWENYA_HDR=1`, ported from Darner/bandaid):**
  - Queries Windows HDR display luminance via `IDXGIOutput6` (`XDisplayTryEnableHdrMode`), sets `DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020` + HDR10 static metadata on 10-bit swap chains, and falls back cleanly to SDR when Windows HDR is off.
  - Handles two-plane HDR10 presentation (Series S HUD plane over HDR10 scene) with sRGB→BT.2020→PQ UI conversion at configurable paper white (`LEOWENYA_HDR_PAPER_WHITE`, default 150 nits), PQ-encodes the in-game `F9`/`F10` overlays, and wires `TRANSFER_PQ` into FSR Frame Generation.
  - Selectable via **Leowenya Launcher** (**Settings → Graphics → HDR10**), the in-game **F10 → Picture** menu, `settings.ini` (`hdr = on | off`), or `LEOWENYA_HDR=1`.
- **Moved Ray Tracing Off to Advanced (`launcher`):**
  - Removed **Ray tracing** from the **Play** screen Quick Settings and moved it to **Settings → Advanced** with a clear warning, since the title relies on hardware RTGI/reflections and turning RT Off causes broken indoor lighting and blown-out bloom.
- **Friendly Missing `shader-replace` Pre-Launch Check (`launcher`):**
  - Validates that the `shader-replace` folder exists beside `Leowenya.exe` before launching and shows a clear message telling users to extract the full `Leowenya-win64.zip` archive instead of failing with exit code 1.

## 0.4.4 — Redesigned Leowenya Launcher UI (Downhill Revived-Style Shell, Archivo Typography & Interface Scaling) (0% Shader & PSO Cache Impact)

Drop-in launcher update over `v0.4.3` with **0% DXIL shader-cache and 0% PSO-cache invalidation** (all cached shaders, pipelines, saves, settings, and runtimes stay intact; `Leowenya.exe` runtime is identical to `v0.4.3` Fat LTO `x86-64-v3`):

- **New Downhill Revived-Style Launcher Shell (`launcher/src/shell.css`, `main.ts`):**
  - Clean sidebar rail with the Leowenya wordmark and a persistent footer bar holding live status, **Prepare Shaders**, and the **Play / Stop** button.
  - Bundled **Archivo** webfont (`archivo-latin.woff2` / `archivo-italic-latin.woff2`, SIL OFL) and rebuilt layout strictly using the 14 existing theme tokens so every color theme continues to sync seamlessly.
  - Redesigned **Play** screen quick-settings rows, live FPS/stats panel, unified page headers, and cleaner **Settings** tab bar.
- **Interface Size / WebView Zoom (`Appearance → Interface size`):**
  - Added live UI scaling powered by Tauri's `getCurrentWebview().setZoom(...)` (with `core:webview:allow-set-webview-zoom` capability) and updated default window dimensions (`1040×700`, minimum `820×560`, dark `#0c0b0a` background on startup to prevent white flash).

## 0.4.3 — HDR-Safe AMD RCAS/CAS Sharpening (Replacing NIS) + Native Hybrid Rockstar PC Keyboard & Mouse + PC Key-Cap Prompts (0% Shader & PSO Cache Impact)

Drop-in update over `v0.4.2` with **0% DXIL shader-cache and 0% PSO-cache invalidation** (all cached shaders, pipelines, saves, settings, and runtimes stay intact). Built with **Fat LTO (`x86-64-v3`)**, `_Mtx_init_in_situ` verified, `384/384` unit tests passing, and `Leowenya-launcher.exe` `0.4.3`:

- **HDR-Safe AMD RCAS & CAS Sharpening (`leowenya-gpu/sharpen.rs`, replaces NVIDIA NIS):**
  - Dropped NVIDIA NIS (`nis/` removed) and added native compute shaders for **AMD FidelityFX RCAS** (default — analytical anti-ringing lobe bounds + single-pixel denoise damping for RT/DLSS) and **AMD FidelityFX CAS** (3×3 contrast-adaptive micro-contrast), selectable live via **Leowenya Launcher** (**Settings → Upscaling & Frame Gen**), the in-game **F10 overlay**, `settings.ini` (`upscaler_sharpener = rcas | cas`), or `LEOWENYA_SHARPENER`.
  - Both shaders wrap linear pre-tonemap HDR in a hue-preserving perceptual Reinhard transform with a local neighborhood radiance ceiling, eliminating NIS's dark halos, shimmering midtones, and bloom blowups.
  - Default upscaler sharpening is now subtle **`0.2` HDR-safe RCAS** (`Auto (0.2)`), easily adjustable (`0.1`–`1.0`) or disabled (`Off`) live.
- **Native Hybrid Rockstar PC Keyboard & Mouse Support (ported from `CNF-Mouse-Keyboard`, `Night6767/NativeKeyboardandMouse`, `Darner`, and `larpcity/Leowenya`, GPL-3.0-or-later):**
  - **Surgical Native RAGE Action Bridge (`leowenya-hle/native_actions.rs`):** Scroll-wheel weapon switching (`WheelUp`/`WheelDown` on foot and in Weapon Wheel, leaving Map zoom & Menus untouched), `H` headlights without ducking, `G` quick-throw / detonate explosives, `X` swap camera shoulder while aiming (suppresses jump), `Ctrl` underwater dive, `RMB` car/boat drive-by aim without braking or opening Weapon Wheel, and **0 ms** instant minigame right-stick detection (lockpicking, hotwiring, fishing).
  - **Per-Seat Driving, Boats, Aircraft & Smart Camera Auto-Center (`leowenya-hle/vehicle.rs`, `mouselook.rs`):** Land vehicles (`W`/`S` gas/brake, `Shift`/`Ctrl` lean, `Space` handbrake, `LMB` fire, `RMB` aim), boats (`Space` stays boat-to-boat jump), Cinematic Camera (`Space` Auto Drive, `LMB`/`RMB` speed), aircraft (`Q`/`E` rudder yaw, `Space` fire), wheelchair detection, and `VehicleAutoCenter = auto` (1.5 s GTA V PC free-look hold, `F8` cycles live).
  - **PC Keyboard Key-Cap & PlayStation Button Prompts (`leowenya-game/prompts.rs`, `Prompts = auto`):** Replaces on-screen Xbox icons with crisp vector PC key caps dynamically matching `bindings.ini` (switchable to `auto`, `keys`, `xbox`, or `playstation`).
  - **Live `F10 → Controls` Editor & Upgraded Launcher Keybinds Tab (`menu.rs`, `bindings.rs`, `launcher`):** Live in-game rebinding (including `Mouse1`–`Mouse5` and `CapsLock`) with atomic saves, `0xE000` extended scan codes, Settings header/separator hover skip & scroll-edge clipping, controller coexistence without stationary mouse stealing focus, automatic default `bindings.ini` creation, and `Classic` in-game controller scheme reminders.

## 0.4.2 — Borderless Fullscreen Default, Window Modes & Alt-Tab Pipeline Compilation Fix (0% Shader & PSO Cache Impact)

Drop-in update over `v0.4.1` with **0% DXIL shader-cache and 0% PSO-cache invalidation** (all cached shaders, pipelines, saves, settings, and runtimes stay intact). Built with **Fat LTO (`x86-64-v3`)**, `_Mtx_init_in_situ` verified, `274/274` unit tests passing, and `Leowenya-launcher.exe` `0.4.2`:

- **Window Modes (`Borderless Fullscreen` default + `Windowed`) — ported from `larpcity/Leowenya` (`#116`, `#804`, `#1650`, `#2533`):**
  - Launches into **Borderless Fullscreen** by default with Direct Flip / Independent Flip (MPO), G-SYNC/VRR support, and instant Alt+Tab.
  - Added **Window mode** (`Borderless` | `Windowed`) to the **Leowenya Launcher** (**Settings → Graphics**), the in-game **F10 overlay** (live switching, `When::Now`), `settings.ini` (`display_mode`), and `LEOWENYA_DISPLAY_MODE` env var, while keeping **Alt+Enter** instant toggling in sync.
  - Added **Per-Monitor DPI v2** borderless placement (`PerMonitorDpiAwareness`) so 125%/150%/200% Windows scaling places borderless windows at exact physical monitor pixels, plus oversized-swapchain / Composed Flip `WM_ACTIVATE` topmost Z-order handling so Alt+Tab never gets trapped behind the game.
- **Fixed Alt-Tab Pipeline Compilation Slowdown on Windows 11 (`leowenya-hle/runtime.rs`, `leowenya-gpu/pipeline/make.rs`):**
  - Opted the process out of `PROCESS_POWER_THROTTLING_EXECUTION_SPEED` (Windows 11 EcoQoS / background CPU throttling) in addition to `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION`.
  - Opted `leowenya-pipelines-*` compile workers out of `THREAD_POWER_THROTTLING_EXECUTION_SPEED` and kept them at `THREAD_PRIORITY_NORMAL` during bulk startup/loading pipeline compilation (`HOLD` / `AT_PHASES`), automatically dropping back to `THREAD_PRIORITY_BELOW_NORMAL` once gameplay begins so Alt-Tabbing to a browser no longer starves pipeline builds.

## 0.4.1 — Fixed Warm-Start & Startup Blocky Shadows + DLSS Ray Reconstruction Car-Window & Denoiser Fixes (0% Shader Cache Impact)

Drop-in update over `v0.4.0` with **0% DXIL shader-cache invalidation** (all 25,689 translated shaders stay cached; static-sampler PSO blobs re-save once on first launch via NVIDIA's driver cache). Built with **Fat LTO (`x86-64-v3`)**, `_Mtx_init_in_situ` verified, `211/211` `leowenya-gpu` + `leowenya-game` unit tests passing, and `Leowenya-launcher.exe` `0.4.1`:

- **Warm-Start Blocky Shadows & Scrambled Static Samplers Fix (ported `larpcity/Leowenya` `#1858` + `#3431`):**
  - Added [samplers.rs](crates/leowenya-gpu/src/pipeline/samplers.rs) priming all **27** static samplers in a fixed deterministic order right after `D3D12CreateDevice` on Windows NVIDIA and hashing their hardware table places into PSO blob names — permanently fixing warm-start blocky shadows and sampler mismatches across launches.
- **First-30s Blocky / Missing Shadows Fix (`pipeline/host.rs`):**
  - Kept depth-only shadow-map / static shadow-cache passes (`NumRenderTargets == 0`) synchronous while leaving depth-tested color world geometry (`NumRenderTargets > 0`) asynchronous, preventing dropped shadow casters during initial shadow-cache population.
- **DLSS Ray Reconstruction Car-Window Red Artifact & Shadow Grain Fix (`run.rs`, `leowenya-game`, `dlss.rs`, `rr.rs`, `rr/convert.rs`):**
  - Stopped automatically disabling the title's shadow and reflection spatial denoisers under `ray_reconstruction = on` (eliminating red/salmon car-window reflection blotches, stationary shadow grain, and `-16%` to `-34%` reflective-scene GPU regressions; `LEOWENYA_TITLE_DENOISERS=0` / `=reflections` kept as opt-in switches).
  - Wired `DLSS.Input.Bias.Current.Color.Mask` into DLSS Ray Reconstruction (preferring the title's reactive transparency mask with a computed `R8_UNORM` bright-specular reactive fallback).

## 0.4.0 — Open-World Performance Sprint (+19.7% City FPS vs LarpCity v1.2.6-rc.2), DLSS Ray Reconstruction, Lock-Free Recording & Water Foam Fix

Major performance, visual quality, and correctness release built with **Fat LTO (`x86-64-v3`)** and `_Mtx_init_in_situ` verified:

> **Note:** Because `v0.4.0` includes the `#3145` DXIL optimizer and water-foam shader fixes, shaders will re-translate once on first launch (or ahead of time via `Leowenya.exe prepare-shaders`). Your saves, settings, and runtimes are untouched.

- **Open-World CPU & GPU Performance Sprint (`leowenya-gpu`, `leowenya-formats`, `leowenya-hle`, `apps/Leowenya`):**
  - **Lock-Free Recording & Sharded Hot Maps (`subrender.rs`, `draw.rs`, `list.rs`, `passes.rs`, `texevents.rs`):** Sharded hot lookup maps, cached `DispatchMesh` List7 recording paths, and eliminated recording-thread mutex contention — cutting dense open-world City CPU frame prep by **38.1%** (`3.9 ms` vs `6.3 ms` on `LarpCity v1.2.6-rc.2`).
  - **GPU Queue Overlap & Coalesced Uploads (`host.rs`, `heapfeed.rs`, `fence.rs`, `mips.rs`):** Coalesced graphics uploads, early copy-fence dispatch, deferred detiling, `mimalloc` global allocator, **AVX2 BCPack** texture decompression, and 2-worker XMA audio decoding (`#2458`).
  - **DXIL Shader Optimizer (`larpcity/Leowenya` `#3145`, `#3096`, `#3121`, `#1965`):** Multi-pass bitcode optimizer (`opt.rs`) + updated hand-written compute shader replacements (`111` signed `.dxil` total, including `b1317a69b11072be`).
- **DLSS Ray Reconstruction & RTX 20/30 INT8 Acceleration (`leowenya-gpu`, `Leowenya-launcher.exe` `0.4.0`):**
  - Ported **DLSS Ray Reconstruction** (`PR #930`, `rr.rs` + G-buffer conversion) and RTX 20/30 **INT8 DLSS-G acceleration (`dlssg_sm86`)** with full launcher & `scripts/get-runtimes.ps1` support.
- **Expanding Water Foam Bug Fix & Upstream Water/SSR Fixes (`leowenya-shader`):**
  - **Water Foam Simulation Fix (`bitcode.rs`, `lower.rs`):** Guarded `v_mul_legacy_f32` (`0.0 * ±Inf` / `0.0 * NaN` always returns `0.0`), expanded `strict_fp_insts()` across the full backward dataflow cone of `dx.op.isSpecialFloat.*` / `ORD` / `UNO` and non-finite producers/consumers (`ShallowWaterSim:CS_SweepX/Y/Sweep`, `PS_FoamIntensity`, `PS_InteractionFoam`), and preserved the `< 1.0` clamp in `fract()` under `fast_fp` (`ShallowWaterSim:CS_AdvectionStep`) — fixing the expanding white foam band covering open water.
  - **Upstream Water/SSR Fixes:** Ported `larpcity/Leowenya` `#3251` (`rcp_quantized`/`rcp_rounded`, fixing 4×4 water/glass SSR squares on NVIDIA) and `#3531` (`CS_CullWaterPatchesUsingCalmingInfo` + plane-shot idle LDS read fault). All `148/148` `leowenya-shader` unit tests pass.

### Benchmark Summary (`v0.4.0` vs `LarpCity v1.2.6-rc.2` — Back-to-Back Warm Runs)
Measured on **RTX 3070 8 GB + Ryzen 5 7600**, Xbox Series S preset, **1920×1080 DLSS Quality (Preset K)**, **Hardware Ray Tracing ON**, **Native / Frame Generation OFF**, 8 workers, `-NoCardTimes`:

| Benchmark | **Leowenya v0.4.0** | LarpCity `v1.2.6-rc.2` (`06c7b857`) | Gain |
| --- | ---: | ---: | ---: |
| **City — Median (120 s open world)** | **`30.4 fps`** (`33.0 ms`) | `25.4 fps` (`39.4 ms`) | **+19.7%** (`+5.0 fps` / `-6.4 ms`) |
| **City — Matched Draws (`8.4k–9.1k`)** | **`29.8 fps`** | `26.0 fps` | **+14.6%** (`+3.8 fps`) |
| **City — 1% Low (p99 frametime)** | **`23.4 fps`** (`42.8 ms`) | `20.4 fps` (`49.1 ms`) | **+14.7%** (`+3.0 fps`) |
| **City — CPU Frame Prep** | **`3.9 ms`** | `6.3 ms` | **-38.1%** (`-2.4 ms`) |
| **Prologue — Median (best of 2 `rc.2`)** | **`47.0 fps`** | `43.2 fps` | **+8.8%** (`+3.8 fps`) |
| **Prologue — 1% Low (p99 frametime)** | **`36.2 fps`** | `33.0 fps` | **+9.7%** (`+3.2 fps`) |
| **Prologue — Peak VRAM** | **`6,122 MB`** | `6,414 MB` | **-292 MB** |

## 0.3.2 — Phone/Map/Shirt Streaming Fix, DLSS MIP Bias, Boxon CPU/Bandwidth Turbo, First-Person View & DualSense Touchpad (0% Shader & PSO Cache Impact)

Drop-in update over `v0.3.1` with **0% shader-cache and 0% PSO-cache invalidation** (keeps your entire warm shader/PSO cache, saves, settings, and runtimes). Built with **Fat LTO (`x86-64-v3`)**, `_Mtx_init_in_situ` verified, and **234+ unit tests passing**:

- **Phone/Map Stall & Stuck Low-Res Shirt/Textures Fix (`larpcity/Leowenya` `#2411`, fixes `#2026` & `#2062`):**
  - Preserves the native `3977 MB` total streaming pool on 8 GB GPUs while still scaling category targets (`2416 MB`), reserves large-block costs before allocation, and allows existing small-page slots to be reused at the budget limit — fixing black/delayed in-game phone & map screens and character clothing/world textures getting stuck blurry.
- **Automatic DLSS/FSR Texture Sharpness (`larpcity/Leowenya` `#2018`, `LEOWENYA_MIP_BIAS`):**
  - Applies NVIDIA's official `log2(render_w / display_w) - 1.0` sampler LOD bias (`auto`, `auto-soft`, or explicit float; `LEOWENYA_MIP_BIAS=0` to disable) while DLSS/FSR is active so textures stay crisp under DLSS Quality.
- **Black Phone Photos & Heap Leak Fixes (`larpcity/Leowenya` `#2259`, `#1836`, `#1903`):**
  - Brackets `copy_into_block` readbacks with `COPY_SOURCE` Enhanced Barriers (fixing black in-game phone camera photos on AMD), evicts per-heap caches when descriptor heaps are destroyed (`#1836`), and computes F9 1%/0.1% frame-time lows consistently in O(N) (`#1903`).
- **City CPU, Write-Watch & Copy-Queue Turbo (`Androtim/MiniXS` `#482` / `CaullenOmdahl/Boxon` + `larpcity/Leowenya` `#1066`, `#1073`, `#1161`, `#1566`, `#1602`, `#1926`, `#2158`, `#2159`, `#2167`):**
  - 64-way address-striped `watch.rs` (`JOURNALS[64]`, `WRITE_WATCH_LOCKS[64]`, two-level lock-free `PUBLISHED` bitmap, off-lock VEH block opening) + single-pass mapped-view alias lookup (`#1926`).
  - 4 KiB sub-page dirty tracking (`LEOWENYA_DIRTY_4K`) + 2 MiB `cold_skip` (`LEOWENYA_COLD_SKIP`) cutting shadow upload bandwidth, plus hybrid 1.5 ms frame-pacing spin tail (`frame.rs`) and dynamic `avrt.dll` MMCSS `"Games"` worker boost (zero static import).
  - Early copy-fence signaling during prep (`#1161`), preordered disjoint copy streaming (`#1066`/`#1073`), coalesced `heapfeed` copy regions (`#1602`), seqlock `finals` bounds (`#1566`), sorted-cursor RT instance scan (`#2167`), and retained allocator/query capacities (`#2158`/`#2159`).
  - **Measured gains (even before Fat LTO):** Prologue 1% low jumped to **`36.70 fps`** (new all-time record, **+11.30 FPS vs v0.2.2**), `3000–4500` draws broke **`40.70 fps`**, `cpu_med` hit **`2.90 ms`**, and City `7000+` draws 1% low jumped to **`27.60 fps`** (with `LEOWENYA_CARD_TIMES=1`).
- **HLE Stability & QOL Pack (`larpcity/Leowenya` `#86`, `#2151`, `#2215`, `#2217`, `#2287`, `#2392`, `#2485`, `#2514`):**
  - **First-Person View Toggle (`#86`):** Toggle first-person camera via **`F7`**, the **`F10` menu**, or `LEOWENYA_FIRST_PERSON=1` (diagnostic capture moved to `F6`).
  - **DualSense / DualShock 4 Touchpad (`#2485`):** Touchpad click now maps cleanly to `VIEW` (camera/interaction).
  - **Keep Compiled Pipelines on Exit/Restart (`#2514`)**, zero-alloc keyboard polling (`#2151`), `ID3D12Fence::SetEventOnCompletion(NULL)` blocking (`#2215`), `XTaskQueueTerminate` & `XAsyncGetStatus` race fixes (`#2217`/`#2287`), and `xmem` placeholder joins (`#2392`).

## 0.3.1 — Black Close-Up Terrain & Streamed Texture Fixes (0% Shader Cache Impact)

Fixes black ground/terrain textures appearing up close (and intermittent black placed-texture slots) with **zero shader-cache invalidation**:

- **First-Filled Mip Level View Clamping (`LEOWENYA_FILLED_LEVELS`, default ON; `=0` to disable) — ported from `DropItLikeItsHot` (`RicerBoy/DropItLikeItsHot`) / `larpcity/Leowenya` `#764`:**
  - When a placed texture's finer mip levels (`mip 0`/`mip 1`) have unmapped pages that would otherwise sample as zeros (rendering normal from afar on coarse mips, then black up close), views now clamp to the first mip level whose bytes are all present (`shown_from`) and re-check every 8 frames (`filled_watch`) to automatically upgrade the slot once finer mips arrive.
- **Placed Descriptor Remake & Pending Heap Queue Fix — ported from `larpcity/Leowenya` `#939` + `Androtim/MiniXS` `#469` / `#471`:**
  - Fixes a `normalize_placed_desc()` interaction where re-placing a texture of the same shape at the same address reused the prior normalized descriptor key, causing `mirror` / `texture_drain` to skip rebuilding the D3D12 SRV before `unmake_shown` nulled the old texture's slot (black squares/ground patches).
  - `placed_record()` and `texture_drain()` now force `descriptor::remake()`, and `remake()` shares `with_host_or_pending()` so slots written before a shader-visible heap materializes are queued in `heap.pending` instead of silently dropped.
- **DirectStorage Unrun Mip-Read Cleanup — ported from `larpcity/Leowenya` `#2231`:**
  - Calls `LEOWENYA_gpu::mips::landed(into, false)` whenever unrun mip reads are dropped in `close_lane` or early-return `queue`, preventing leaked transient mip buffers and stuck `reads_pending` state.

## 0.3.0 — Major FPS & 1% Low Overhaul, Audio Crackling Cure, RAM/VRAM Leak Fixes, Fat LTO + PGO & Themed Overlays

Massive performance, stability, audio, memory, and UX release built with **Fat LTO + real Prologue/City Profile-Guided Optimization (`x86-64-v3`)**, integrating verified fixes from upstream `larpcity/Leowenya` (GPL-3.0-or-later) and **GIMZZY v3.0.0** (GPL-3.0-or-later):

- **Audio Crackling Cure (`leowenya-hle` — ported from GIMZZY v3.0.0):**
  - Elevated the XMA decoder thread to `THREAD_PRIORITY_TIME_CRITICAL` with Windows MMCSS `"Pro Audio"` registration (`critical=true mmcss=true`) and preserved Windows wake priority boosts (`LEOWENYA_PRIORITY_BOOST=keep`).
  - Enabled x86_64 MXCSR Flush-to-Zero + Denormals-Are-Zero (`0x8040`, default ON; `LEOWENYA_DENORMALS=keep` to opt out) on all title and audio threads to eliminate denormal CPU spikes.
  - Added a 60 ms decoded-ahead XMA lead buffer, pooled `(VecDeque<i16>, Vec<i16>, Vec<u8>)` audio scratch wired to Leowenya's `xma::read_frame_into()`, non-blocking `try_lock()` instant refill in `advance_read()` (with ring wrap fix), 50 ms `dry_since` underrun hold + `refill` resume, and pooled `OpusDecoder` instances in `apu.rs`.
- **RAM & VRAM Leak Fixes + Hitch Elimination (`leowenya-gpu`, `leowenya-hle` — GIMZZY v3.0.0 + upstream `#1017`, `#1403`, `#1549`, `#1585`, `#1717`):**
  - Added NVIDIA DXCache working-set trimmer (`drivercache.rs`, `LEOWENYA_DRIVER_CACHE_TRIM`, default ON) using `VirtualUnlock` — reclaimed up to **2,992 MB (~3.0 GB)** of system RAM working set in live open-world runs.
  - Added non-blocking `sweepfree` retirement (`LEOWENYA_SWEEP`, `LEOWENYA_BURY_LAG=64`) eliminating multi-second GPU settle hitches, and `cardwait` (`LEOWENYA_CARD_WAIT`) with 1 s wait slices and device-removal watchdog.
  - Gated diagnostic `PLACED_RAW`/`PLACED_TWINS` tables behind `#[cfg(feature = "diagnostics")]`, normalized placed descriptors with an unconditional 1M ownerless cap, and added a lock-free epoch-validated per-frame placed-view shape ring (`LEOWENYA_VIEW_SHAPES`).
  - Ported size-segregated texture heaps (`#1017`, preserving Leowenya's 32 MiB compact mode), 16 MiB GPU-owned copy slabs (`#1717` `ownedslab.rs`), 4-arena idle staging cap (`#1403`), DirectStorage RAM-capped workers & exact 48-byte store keys (`#1549` + GIMZZY `dstorage/store.rs`), and BCPack/XMA/Opus/DSP scratch reductions (`#1585`).
  - Peak Prologue VRAM dropped by **>1.0 GB** (`7428 MB` → **`6415 MB`**); City open-world peak VRAM sits at **`5867 MB`** on RTX 3070 8 GB with Hardware RT ON.
- **CPU, GPU, DXR & Compute RT Performance (`leowenya-gpu`, `leowenya-formats`, `shaders/replace`):**
  - Optimized **81 compute-only RT & shadow HLSL replacements** (removed release `u252` counter atomics in all 6 `RaytraceVBuffer` shaders — dropping the #1 RT shader `6d7fe7745ab9c6d8` from `1.442 ms peak / 0.425 ms avg` to `< 0.10 ms`; added 253 `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` flags across 48 `RayQuery` shaders; kept all vertex/mesh/pixel `SV_Position` untouched). All 110 `.dxil` validated with Windows SDK `dxil.dll`.
  - Ported `#1444` 2 MiB VRAM `LiveSlab` + `RwLock` fast path + `INSTANCES` `Load4` + scoped UAV barriers, plus `LEOWENYA_RT_FAST_TRACE` (`PREFER_FAST_TRACE` for TLAS & static BLAS).
  - Ported scoped Enhanced `D3D12_BUFFER_BARRIER`s, `#1477` 64→1 group-aggregated clamp atomics, `#1437`/`#1447`/`#1459`/`#1526`/`#1713`/`#1716` (CLOCK-pinned RTV/DSV cache, seqlock `regions.rs`, `OnceLock` plans, macro-tile LUT detile/tile), `#1712` pre-decoded `[u64; 4]` records & lock-free `mirror_sampler_fast`, `#1432` chunk-stealing `WideBatch`, `#1400` `IN_AIR` fast path, `#1700` single-pass store classifier, `#1640` non-blocking quad-mask base-PSO fallback, and `#1684`/`#1719` sharded parallel PSO blob writers + 256-bucket `DiskIndex` (**world entry dropped from `52.4 s` → `42.4 s`**).
  - Ported GIMZZY `sendprep` (`LEOWENYA_SEND_AS_PREPARED`, splitting heavy submissions into up to 3 dependency-closed groups for up to **1.29 ms/frame** of CPU/GPU overlap and **+4–7 FPS 1% low**), `placeline` (`LEOWENYA_PLACE_MOVE`, promoting hot spilled read-only shadows back into VRAM up to 64 MiB/frame), and `cullfirst` (`LEOWENYA_CULL_FIRST`, preventing depth-pyramid/culling PSO skips).
- **Shader Translator & Correctness Fixes (`leowenya-shader`, `leowenya-gpu`, `leowenya-hle`):**
  - Ported GIMZZY `meshexact`/`meshcounts` (`LEOWENYA_MESH_EXACT`, exact `setMeshOutputCounts`), `interphigh` (`LEOWENYA_INTERP_HIGH_HALF`, fixing `v_interp_p2_f16` high half/clamp/omod), and `f16native` (`LEOWENYA_F16_NATIVE`), plus upstream `#1092`, `#1140`, `#1769`/`#1874`, `#1860`, `#1837` (signed overflow SCC), and `#1465` (barrier widening guard).
  - Ported `#1418` purple-outline NaN/visibility guards (`7c649c422f6208e4`, `b96880482a17f632`, `c4183d3cbee28e8e`) and 9 upstream stability/correctness fixes (`#1436` thick 3D mip layout, `#1127` APU checked bounds, `#1864` null staged SRVs, `#1755` `stage::changed`, `#1735` slot recycle race, `#1820` typed buffer validation, `#1818` neutral gray waiting texture fallback, `#1774` readback seqlock race, `#1679` zero-alloc replacement hash lookup).
- **Themed In-Game Overlays & Launcher UX (`Leowenya-launcher.exe` `0.3.0`):**
  - Synchronized all 3 in-game overlays (`F9` performance HUD, `F10` menu, Compiling Pipelines banner) to the launcher's active palette via `LEOWENYA_OVERLAY_THEME` (default Ember dark + orange).
  - Moved Palette Studio into **Settings → Game & Paths**, added an interactive **Settings → Keybinds** tab backed by `bindings.ini` (`bindings.rs`), and added a Lazy Pipelines visual-stutter warning.
- **Fat LTO + Profile-Guided Optimization (`Leowenya.exe`, `x86-64-v3`):**
  - Built with `lto = "fat"`, `codegen-units = 1`, and a merged `9.71 MB` LLVM PGO profile (`31,246` functions, `539B` counter hits) trained across both Prologue and dense 7000+ draw City — delivering an extra **+4.10 FPS median / +4.50 FPS on `500–2000` draws / −0.50 ms CPU prep** on top of Round 3.5 thin-LTO, with `_Mtx_init_in_situ` verified for full VC++ Redistributable compatibility.

### Benchmark Summary (`v0.3.0` — RTX 3070 8 GB + Ryzen 5 7600, 1080p Series S, DLSS Quality, Hardware RT ON, Native / No FG)

- **Apples-to-Apples Same-Path `v0.2.2` → `v0.3.0` (`LEOWENYA_CARD_TIMES=1`, `-Fast`):**
  - Overall Median: `38.70` → **`50.00 fps` (`20.00 ms`, +29.2% / +11.30 FPS)**
  - Overall Mean: `39.67` → **`47.14 fps` (+7.47 FPS)** · 1% Low: `25.40` → **`33.40 fps` (+31.5% / +8.00 FPS)**
  - CPU Prep Median: `6.20 ms` → **`3.00 ms` (>2× faster)** · `500–2000` draws: `49.50` → **`55.70 fps`** · `3000–4500` draws: `30.20` → **`37.60 fps`**
- **Full 120 s Prologue (`-NoCardTimes`):** `49.70 fps` median, **`47.11 fps` mean**, `55.20 fps` (`500–2000`), `38.60 fps` (`3000–4500`), `36.90 fps` (`4500–7000`), **`42.4 s` world entry (−10.0 s vs v0.2.2)**, **`6415 MB` peak VRAM (−1,013 MB vs v0.2.2)**.
- **Full 120 s City (`-NoCardTimes`, 7000+ draws):** **`33.00 fps` median**, **`32.96 fps` mean**, `37.70 fps` (`3000–4500`), `33.10 fps` (`4500–7000`), `32.00 fps` (`7000+`), **`48.4 s` world entry**, **`5867 MB` peak VRAM**.

## 0.2.2 — NVIDIA Shadow, Water & Reflection Fixes + GPU/CPU Perf Pack

Ported battle-tested shadow, graphics, ray-tracing, and CPU/GPU performance fixes from Community Enhanced Leowenya (`gamingwithhomie/Leowenya`, GPL-3.0-or-later):

- **Tiled Sun, Hair & Local-Light Shadow Fixes (`#432`, `#1249`, `1903165`, `b7a19c6`, `eae4837`, `11db1ac`, `4e4e005`):**
  - Fixed 16×16 blocky/staircase local-light shadows (`CS_ShadowRenderTiledMiscCB`) and dark square sun/hair shadows on 32-lane NVIDIA GPUs (`9` `CS_ShadowRenderTiled*` programs now translate in exact wave-exchanged form with `LOOPS_OPEN` + Darner's `CS_TransmissionVolumetrics_Tiled` stall guard).
  - Fixed `R32_UINT` shadow classifier UAV typing, cascade tile-list scalar `UINT` SRV reads (`191ecaed66eea3b1.compute.hlsl`), and heap-picked buffer atomics on typed `R32_UINT`/`R32_SINT` views.
- **Water Mosaic, Car/Window Reflections & Shader Correctness (`#1090`, `#1293`, `#1347`, `#1691`):**
  - Added hand-written `1aa247ed3653b616.compute.hlsl` (`CS_TransmissionVolumetrics_GenerateTiles`) fixing the dark water tile mosaic near lights on NVIDIA (110 replacement shaders total).
  - Fixed approximate wave32 reflection/probe/shadow passes (`CS_GenerateShadowMasks*`, `CS_DeferredFallback_*`, `CS_Gather_Reference`, `CS_ResolveVBuffer_Voxels`, `CS_IrradianceCache_Shade*`, `CS_TV_Tiled*`) for cleaner vehicle paint and glass reflections.
  - Emitted `textureLoad.i32` for integer `image_load` views and widened/non-uniformed scalar descriptors joined across per-lane skips.
- **Ray-Tracing Stability & Performance (`7e0a7f0`, `d6fd4bf`, `#1690`):**
  - Added `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` to translated `RayQuery` calls for faster hardware triangle traversal.
  - Stripped `ALLOW_COMPACTION` on in-place BLAS updates to prevent NVIDIA `Xid 109` / 10 s `CardWait` hangs.
  - Guarded heap-indexed RT light records with `SHIFT_STRUCTURE` (`shows_structure`) to prevent RDNA 2 world-entry crashes.
- **GPU/CPU Hot-Path Optimizations (`#1587`, `#1576`, `#1683`, `#1223`, `#1642`):**
  - Zero-allocation write-watch clean-guard scan, binary-searched ahead runs, and single-block VEH fast path (`watch.rs`).
  - Stamped prefix cursor in `slotfree.rs` eliminating $O(N^2)$ deferred-free rescans.
  - In-place resting-block settlement in `pager.rs`, lock-free `peek_host_pipeline()` for read-only draw probes, and symmetric dual-CCD L3 domain pinning in `placement.rs`.

## 0.2.1 — Zero-Stutter Async PSO Compilation, Auto `nvprofile` & Series S TAAU Fallback

- **Async Geometry / Shadow / Depth-Only / Quad-Mask PSO Compilation** *(ported from OceanDrive by SpaYco)*: Non-lasting depth-tested world geometry, depth-only/shadow, and quad-mask geometry pipelines now compile asynchronously on background workers instead of stalling the render thread, eliminating almost all mid-gameplay shader-compilation stutters while keeping compute, bake, fullscreen lighting, post-processing, and UI passes synchronous. Set `LEOWENYA_WAIT_PIPELINES=1` to force synchronous compilation for deterministic benchmarks.
- **Slow PSO Stall Telemetry:** Any remaining synchronous `wait_for` pipeline stall `>= 50 ms` now logs its duration, kind (`compute`, `bake`, `graphics_depth`, `graphics_no_depth`), render-target count, and whether it compiled inline.
- **Automatic NVIDIA Shader-Heap Profile (`nvprofile`) on Play:** On NVIDIA GPUs, `Leowenya-launcher.exe` now silently ensures the driver shader-heap profile is registered for `Leowenya.exe` before launching (prompting UAC once only if administrator permission is needed, and continuing cleanly if declined).
- **Series S Native TAAU Fallback:** Hooks `frame_upscaler_pick_mode` even when DLSS/FSR is off or unavailable so Series S cleanly falls back from `FFX_FSR4` to the title's native TAAU instead of stalling or failing on unsupported Xbox FSR4 shaders.

## 0.2.0 — Auto-Updater & `Leowenya.exe` Rename

- **GitHub Releases Auto-Updater:** `Leowenya-launcher.exe` now checks `skuza-oss/Leowenya` GitHub Releases automatically on startup (plus a manual **Check updates** button in the sidebar footer). When a newer release is available, clicking **Update & Restart** downloads `Leowenya-win64.zip`, verifies its SHA-256 digest against `SHA256SUMS.txt`, updates `Leowenya.exe`, `shader-replace/`, `scripts/`, and self-replaces `Leowenya-launcher.exe` atomically while preserving saves (`data/`), `settings.ini`, shader caches, and installed runtimes.
- **Renamed Core Executable to `Leowenya.exe`:** Renamed the core runner binary from `Leowenya.exe` to `Leowenya.exe` across Cargo packaging, release builds, and the launcher UI. Existing `launcher-config.json` files pointing to `Leowenya.exe` automatically migrate to `Leowenya.exe` on load.

## 0.1.1 — Heat Haze Toggle, App Icon & MSVC Compatibility Fix

- **Heat Haze Toggle (`heat_haze` / `LEOWENYA_HEAT_HAZE=0`):** Added an experimental **Heat Haze** toggle in **Leowenya → Settings → Graphics → Post-Processing & Screen Effects**, `settings.ini`, and the in-game `F10` menu. Patches the 4 `PS_EarlyComposite_HeatHaze_*` pixel shaders and 2 `CS_*ApplyDiffusionInScattering_HeatHaze` compute shaders to take their built-in zero-heat-haze paths — skipping heat shimmer distortion, motion-vector perturbation, and 6–8 spherical noise texture samples per pixel while keeping sky and atmospheric in-scattering intact.
- **Fixed `0xc0000005` in `MSVCP140.dll!_Mtx_lock` on older VC++ Redistributables:** Compiled `D3D12MemAlloc.cpp` with `_DISABLE_CONSTEXPR_MUTEX_CONSTRUCTOR` so `Leowenya.exe` initializes `std::mutex` safely on every Visual C++ 2015–2022 Redistributable version (`< 14.40` and `>= 14.40`).
- **Leowenya `V` App Icon:** Replaced the launcher executable icon with a multi-resolution (`16×16`–`256×256`) Ember dark + orange `V` icon.

## 0.1.0 — Leowenya (by skuza)

First standalone Windows x64 release of **Leowenya**. It includes an x86-64-v3 core binary (`Leowenya.exe`), the custom-titlebar **Leowenya** Tauri v2 desktop launcher (`Leowenya-launcher.exe`) with the default dark + ember-orange theme, 109 compiled replacement shaders, a SHA-256 manifest, and a verified runtime downloader (`scripts/get-runtimes.ps1`).

| Sprint | Changes |
| --- | --- |
| 1 | Removed recurring draw, barrier, and range allocations, reduced lock and COM traffic, and added 1080p output and DLSS controls. |
| 2 | Coalesced copy-queue drains, reduced descriptor allocation overhead, cached root signatures, and added integer-range DXIL optimizations. |
| 3 | Hoisted redundant descriptor operations, vectorized raw buffer loads, simplified sampler and lane operations, and added depth-of-field and foliage replacements. |
| 4 | Bypassed a redundant geometry-shader path, deferred state replay, and improved depth-twin and barrier handling. Added fast-math and native DXIL operations where applicable. |
| 5 | Coalesced command lists and batched ray-tracing BVH barriers. Widened more raw loads and added native SM 6.6 replacements for classification, terrain, and deferred lighting. |
| 6 | Coalesced maintenance lists, reused ray-tracing work, and made NIS sharpening zero-copy. Added native floating-point class tests, fold optimizations, and post-processing and foliage replacements. |
| 7 | Extended copy-back coalescing and read-only depth-twin synchronization. Removed redundant bitcasts, widened more loads, and added native SM 6.6 replacements for mesh and global illumination shaders. |
| 8 | Coalesced trailing copy-back and comparison work, tightened depth-twin subresource synchronization, and trimmed a 128 MiB spare DEFAULT heap. Added guarded select elimination and further Wave32 replacements for material masks, pedestrian meshes, cloud, and hair shaders. |
| Release Polish | Fixed `DepthFunc = EQUAL` Z-fighting black spots on character skin/clothing below the neck by keeping RDNA2 unfused `v_mad_*` / `v_mac_*` as separate `fmul + fadd` (disabling `FMad` contraction and LLVM `fast` `UnsafeAlgebra` flags in `leowenya-shader`, and using exact `precise` unfused `SV_Position` math in `ped_mesh_common.hlsli`). Restored `precise` qualifiers on the 83 stock RT/compute replacement shaders. Added `Leowenya prepare-shaders` for offline disk cache prewarming with live progress output. Built the player-first minimal monochrome Tauri v2 launcher with instant auto-save, clean underline settings tabs, contextual option dimming, quick graphics controls on Play, built-in **Universal MFG-Unlocker v1.7.3** (`dashdogy/MFG-Unlocker`) for native RTX 20/30/40 Streamline DLSS Frame Generation + Reflex, live palette studio, and verified runtime manager. Fixed `LEOWENYA_CAPTURE` (`note_gpu_work`) so full-res 1080p PNG captures work reliably. |
| Community Fixes | Ported 16 verified stability, accuracy, VRAM, and performance fixes from [gamingwithhomie/Leowenya](https://github.com/gamingwithhomie/Leowenya): save-slot recovery & identity checks (`d522834`, `4a13f4b`), unfilled indirect draw/mesh record guards (`037e2b7`), rebound descriptor stride-table lifetime retention (`a3eef66`), GPU-owned buffer copy synchronization (`c2821e4`), disjoint GPU write-range readback preservation (`eb7ea1f`), byte-exact BC7 dictionary index decoding (`7aecddd`), `Wait32BitValueX` guest mask enforcement (`7f6b7a3`), Chapter 1 boat/binoculars view-finish hang fix (`cf2ef8f`), per-submission buffer upload deduplication (`a7b8618`), auto-lowered stream budget on `<10 GiB` GPUs (`a086408`), earlier unused mip & idle upload arena reclamation (`e159429`), 64 MiB shadow snapshot pool cap with lock-free drops (`ed3d31d`), `RwLock` on RT structure map + cached `empty_gpu`/`counts_gpu` addresses (`da4376e`), hoisted 3×4 transform loads in the RT `TRIANGLES` compute shader (`8a84753`), and idle `query::drawn` fast-path + diagnostics-gated `halves` atomics (`de3ab30`). |

| Post-Processing | Ported experimental post-processing screen-effect toggles from Darner `v2026.12.04.01` / VIda / ZiZc3 VI-Patch & `gamingwithhomie/Leowenya` PR #591: **Depth of Field** (`depth_of_field`), **Vignette** (`vignette`), **Aim & Speed Vignette** (`aim_vignette`, build 1.0.2.1), and **Dark Screen Edges** (`dark_edges`), with per-program shader cache keying (so only the ~10–13 modified shaders re-translate when toggled off), composite shader-replacement bypass when stripped, in-game `F10` menu entries, and dedicated **Post-Processing & Screen Effects** toggles in **Leowenya → Settings → Graphics**. |

D3D12 submissions fell from **152.5 to 78 command lists per frame**. Level 1–5 DXIL compiler optimizations removed **more than 28,000 static DXIL instructions** from the benchmark shader corpus.

### Benchmark Summary (Prologue Cutscene — RTX 3070 8 GB, 1080p, Series S, DLSS Quality, Hardware RT ON, Native / No FG, 8 workers, Warm Cache)

- **Original `cnf` v2 (`ce75e9b`):** `40.20 fps` median (`25.60 ms`), `36.34 fps` mean, `60.5 s` load, `7511 MB` peak VRAM.
- **Leowenya Final (`x86-64-v3`):** **`49.70 fps` median (`20.10 ms`, +23.6%)**, **`45.59 fps` mean (+25.5%)**, **`52.4 s` load (-13.4%)**, **`7428 MB` peak VRAM (-83 MB)**.
  - `500–2000` draws: `43.80` → **`52.50 fps`** (+19.9%)
  - `2000–3000` draws: `32.70` → **`47.90 fps`** (+46.5%)
  - `3000–4500` draws: `27.60` → **`35.90 fps`** (+30.1%)
  - `4500–7000` draws: `31.50` → **`35.90 fps`** (+14.0%)

The project is GPL-3.0-or-later and credits VIctory, XCL, Darner, Leowenya (CNF build), and community contributors in the [README](README.md). The source and release archives contain no game files, game code, game assets, or proprietary SDK binaries. See [LICENSE](LICENSE) for the distribution terms.
