# Releases and lineage

## Version line

| Version | What it is |
| --- | --- |
| **v0.2.5 (this tree)** | Launcher-only subtitles installer update. Fetches the independently hosted `v2.4.0` subtitle bundle from [Leowenya Subtitles](https://github.com/Piggywu981/leowenya-subtitles) as two verified parts, joins them in order and verifies the full ZIP before installing. Users on v0.2.4 need this update because GitHub's 2 GiB asset cap cannot hold the 3.67 GB component in one file. Game/core binaries and shaders are unchanged from v0.2.4. |
| v0.2.4 | Vodka **v0.9.1** (`skuza-oss/vodka` `b97d1a94`, official mirror) synced over v0.7.7 and renamed to Leowenya. Brings the CPU/VRAM/streaming pass, Raw reflections, smooth frame pacing, NIS/16x AF, PS5 Pro profile, redesigned single-window launcher, F9/F10 overlays and Benchmark tab. Re-applies Trainer, Subtitles, one-click component installs, fork self-update and Setup/Portable packaging. |
| v0.2.3 | Launcher-focused update on the v0.2.2 / Vodka v0.7.7 core. **Subtitles** gains a live caption vertical offset control, an illustrative 16:9 caption box preview driven by sample or live text, and updated Auto audio-capture wording. The overlay plugin and audio sidecar are separate third-party components outside this repository and are not in the release archives. |
| v0.2.2 | Vodka **v0.7.7** (`skuza-oss/vodka` `6a4f304`) imported wholesale and renamed `larp`→`leowenya`, carrying the fork's Trainer page and settings editor back onto the upstream v0.7.7 launcher: settings profiles, VRAM fit guide and budget advisor, HDR sliders, Photo Mode PNG capture, GPU-specific shader-cache manifest scaffolding, and the v0.7.6 pacing/streaming/Perf Alerts work. Also adds the launcher's **Subtitles** page for the third-party Veyra/GameSub captions mod. |
| v0.2.1 | Vodka **v0.7.5** (`skuza-oss/vodka` `926b76c`) imported wholesale and renamed `larp`→`leowenya`, including the upstream v0.7.5 Tauri launcher architecture under `launcher/` (with fork additions: Trainer page with settings editor and Kerosene v0.12.1-alpha pin, mirror downloads, self-update wired to `Piggywu981/leowenya` releases, Setup/Portable split). v0.2.0 was the first tagged release on this base. |
| — | The earlier DelusionFix/CNF per-item graft line on top of the 2026-12-10 base is **retired**: it is kept only as the git tag `backup/pre-rollback-20261213`. It is not the base of this tree and none of its commits are included. |

The rename covers the package names (`leowenya-*`), the binary
(`leowenya.exe`), the environment prefix (`LEOWENYA_`) and the user data
segment (`%LOCALAPPDATA%\Leowenya`). On Windows that segment is
case-insensitive, so saves written before the swap are still found.

## Compatibility notes for v0.2.1

- **Saves and settings** carry over unchanged: the `settings.ini` keys are the
  same ones the previous tree wrote (`resolution`, `frame_rate`, `upscaler`,
  `bvh_quality`, …). See
  [environment-variables.md](environment-variables.md#5-settingsini).
- **Environment variables** that only existed in the retired graft line
  (`LEOWENYA_PLACE_MOVE`, `LEOWENYA_SEND_AS_PREPARED`, `LEOWENYA_EVEN_PACING`,
  `LEOWENYA_PERF_OVERLAY`, …) are gone with it and are ignored if you leave them
  in a script. Everything in
  [environment-variables.md](environment-variables.md) exists on this base.
- **Launcher** keeps its own configuration under
  `%APPDATA%\app.leowenya.launcher` (or beside itself with
  `Leowenya-portable.txt`), and its **PC Setup** page still imports LarpCity
  saves.
- **Shader cache**: a new `leowenya.exe` invalidates it automatically; a cache
  built by the retired tree is never reused.

## Compatibility notes for v0.2.3

- **Upgrade from v0.2.2**: plug in the new launcher; saves, settings, installed
  runtimes and mods stay where they are. No core game or shader code changed
  in this release.
- **Subtitles page**: existing subtitle settings remain readable. The new
  caption offset is optional and lives in `_veyra_mod\caption-offset.txt`;
  a missing file means the default position. Saving an offset works during
  play only with the external overlay plugin v2.3 or later, which polls the
  file about every 100 ms. The preview is illustrative: it mirrors the
  placement of one or two caption lines, not the measured in-game box width.
- **Audio capture**: an Auto capture already running keeps following the
  current Windows default output when playback moves, without restarting the
  recognition worker. Choosing another device (or switching to Auto) in the
  launcher takes effect when the sidecar next starts.
- **Not bundled**: the Veyra/GameSub mod tree, caption overlay, Python
  sidecar, models and caption databases remain outside the installers and
  Portable ZIP.

## Compatibility notes for v0.2.4 (Vodka v0.9.1)

- **Upgrade from v0.2.3**: close the game and launcher before replacing them.
  Settings, saves, profiles, installed runtimes and the external mods folder
  remain in place. Keep the cache folder: compatible entries are reused, but
  this sync changes shader and pipeline inputs, so allow a one-time shader
  translation/startup refresh. Raw reflections are off by default and need
  an NVIDIA RTX card with DLSS Ray Reconstruction.
- **AMD**: Radeon RDNA 2 or newer remains experimental. Start with FSR and
  frame generation off. Upstream v0.9.x includes RDNA 3/4 road, lighting and
  ray-query fixes, but hardware/driver coverage is still incomplete.
- **Launcher/settings**: upstream v0.9.0+ adds themes, PS5 Pro, Raw
  reflections, remappable overlay/menu shortcuts, texture sharpness and
  overlay opacity. Profiles from older launchers are upgraded on load. The
  fork still stores its config in the Leowenya app-data folder or beside
  `Leowenya-portable.txt`, and keeps the old fork folder migration.
- **Self-update**: checks only `Piggywu981/leowenya` releases and expects
  `Leowenya-Portable.zip` with a matching `SHA256SUMS.txt`. Official Vodka
  source channels are not treated as fork updates.
- **Translation table**: upstream's precomputed game-derived digest table is
  still excluded by asset policy. Builds fall back to source keys; release
  packaging skips the embedded-manifest probe unless a local generated table
  exists.
- **Subtitles one-click update**: the launcher-side installer is present, but
  the optional `Leowenya-Subtitles.zip` bundle and its checksum entry must be
  published as a fork release asset before the online button can succeed.

## Compatibility notes for v0.2.5

- **Update before installing subtitles**: v0.2.4 expects one ZIP smaller than
  GitHub's 2 GiB asset ceiling. The complete four-library component is 3.67 GB
  compressed and is published in the separate subtitle repository's `v2.4.0`
  Release as `.zip.001` plus `.zip.002`. v0.2.5 authenticates each part and
  the joined archive before using the existing extractor and rollback path.
- **Assets are cross-repository now**: the subtitle ZIP and its checksum
  manifest live under `Piggywu981/leowenya-subtitles`, not on this launcher's
  Release. No `.zip` fragment is required in the launcher's own Release.
- **No runtime/game update**: core code, shaders, profiles, saves and caches
  are the same as v0.2.4. Only the launcher binary, version metadata and
  subtitle downloader change.

## Compatibility notes for v0.2.2 (Vodka v0.7.7)

- **Upgrade from v0.2.1**: keep the shader cache and allow one shader
  translation pass plus a startup manifest refresh. v0.7.7 changed VSH5
  translations, water replacements, pixel-discard cleanup and Radeon
  translation; compatible driver PSO blobs stay reusable.
- **GPU-specific shader-cache table**: upstream ships a 14 MB precomputed
  digest table built from game shaders. The fork does not commit it (asset
  policy); the build falls back to source keys, which is functionally
  equivalent but translates instead of skipping unchanged outputs.
- **Frame Warp (Reflex 2)** stays off by default; the v0.7.6/v0.7.7 pacing and
  stability fixes apply to the normal frame-generation paths.
- **Launcher**: settings profiles are new; existing settings load as the
  active profile. The Trainer page, settings editor and Kerosene v0.12.1-alpha
  pin are unchanged. Launcher config stays under
  `%APPDATA%\app.leowenya.launcher`.
- **Subtitles page**: new in this release. It is a control panel for a
  separately installed Veyra/GameSub captions mod (`_veyra_mod` beside
  `Leowenya.exe` or in a parent folder). The mod tree, its Python sidecar and
  the caption databases are not part of the release archives.

## Updating

The launcher updates itself from this repository's GitHub Releases
(`Piggywu981/leowenya`): checking for updates reads the latest release, verifies
`Leowenya-Portable.zip` against `SHA256SUMS.txt`, and installs the program,
launcher, shader notes and docs in place. Runtimes, mods, `data\`, `cache\`,
trainer settings and the launcher config are kept. **Previous versions** rolls
back to older paired releases, v0.1.0 onward. Fresh installs use
`Leowenya-Setup.exe` (lean installer) or `Leowenya-Portable.zip` (unzip and
run; the full package bundles every runtime and ships the trainer parked off
until enabled on the Trainer page).

## Credits

The runtime is a fork of **Vodka** by `skuza-oss` (GPL-3.0-or-later), which is
itself a fork of **LarpCity/Leowenya**. The launcher began as Vodka's launcher
and was adapted to this tree. Replacement HLSL under `shaders/replace/` is
hand-written or adapted from the layer's own translation output; the licence and
the per-file origins are in `shaders/replace/README.md`.
