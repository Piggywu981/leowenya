# Mods and plugins

Leowenya loads native mods and the ViceHook plugin stack from a `mods` folder.
Kerosene, the popular GTA VI trainer menu, runs on that stack and is supported
as a third-party plugin. It is **not** part of Leowenya: nothing of it is in this
repository, and the installer script below downloads the official release,
verifies it, and copies its files beside `leowenya.exe`.

## 1. How mod loading works

`apps/leowenya/src/mods.rs` loads every `.dll` and `.asi` file, in file-name
order, from:

1. the folder named by `LEOWENYA_MODS_DIR`, if set;
2. `mods\` beside `leowenya.exe`.

A file name already seen in an earlier folder is skipped. `LEOWENYA_NO_MODS=1`
turns the whole thing off for one run. A mod that fails to load is logged
(`Mod <name> did not load (Windows error <code>)`) and the game runs without it.

One exception: a folder containing **ViceHook.dll** is a plugin host. The `.asi`
files beside it are left to ViceHook, which loads them itself; loading them
twice would run a plugin twice (or fail with error 126 when the `.asi` sorts
before the DLL it imports). If ViceHook itself fails to load, the `.asi` files
are loaded directly as a fallback.

## 2. Installing Kerosene

```powershell
.\scripts\get-kerosene.ps1
```

The script pins Kerosene **0.14.5-alpha** (the `larp` build, which covers Vodka
and its forks), downloads
`Kerosene-0.14.5-alpha-larp.zip` from the official GitHub release, verifies the
SHA-256 (`499CDBD3…63EA`), and installs into `target\release` by default —
`-Destination` points it at any folder containing `leowenya.exe`. Set
`LEOWENYA_GITHUB_MIRROR` to a mirror prefix (or `off`) to download through the
same mirror the launcher uses. It refuses to run while the game is open, and
anything it replaces is first copied to `Kerosene-backup\<timestamp>\` beside
the executable.

The launcher's **Trainer** page carries the same pin for the archive and the
three extracted members (loader, `ViceHook.dll`, `Kerosene.asi`). With an
older trainer installed its button reads **Update Trainer** and replaces the
verified files in place, keeping `settings.ini`. The page also edits the
trainer's `mods\Kerosene\settings.ini` directly while the game is closed:
`menu_key`, `clean_key`, `ghost_key`, `noclip_key`, `first_person_key`,
`language`, `remember_options`, `show_hints`, `pricedown_headings`,
`experimental` and `update_check`. Every other key, comment and line ending is
kept; when the trainer is parked off, the parked copy in
`.leowenya-trainer-disabled\` is the one edited.

Resulting layout:

```
leowenya.exe
xinput1_4.dll                  Kerosene's loader (beside the exe, Vodka-style)
mods\
├── ViceHook.dll               the script hook (0.3.4)
├── Kerosene.asi               the menu
└── Kerosene\                  its data: locales, vehicle lists, settings.ini, ...
```

That is the whole integration: `leowenya.exe` imports `xinput1_4.dll`, Windows
loads the copy beside the executable first, the loader brings in
`mods\ViceHook.dll`, and ViceHook loads `Kerosene.asi`. Leowenya's own mod
loader sees the same `ViceHook.dll` and leaves the `.asi` files to it.

### Manual install / official installer

The upstream `install.bat` in the Kerosene zip targets folders containing
`vodka.exe` / `larp.exe`; against a renamed `leowenya.exe`, copy by hand
instead: the zip's `bin\xinput1_4.dll` beside `leowenya.exe`, and the zip's
`mods` folder next to it. Do not copy the zip's `sdl3\SDL3.dll`: the official
installer only adds it for pads the layer cannot read itself, and Leowenya
installs its own SDL3 beside the executable.

### Menu keys

Kerosene picks its key map by recognising the host ("flavour") from the
executable's **file-name prefix**: `vodka*` gets the Vodka map (menu F4),
`larp*` the larp map, anything else — including `leowenya.exe` — falls back to
the VIctory map (`mods\ViceHook.log` confirms: `... VIctory): F7 opens the
menu`). Every VIctory-map key collides with the layer's own (F7 first person,
F8 camera auto-center, F9 perf panel, F5 on-foot), so the installer writes a
preset `mods\Kerosene\settings.ini` (only when none exists yet) with the
Vodka map, which avoids all of the layer's keys:

| Action | Key |
| --- | --- |
| Menu | **F4** (Xbox pad: RB + d-pad left; PlayStation: R1 + left) |
| Clean recording (hides the overlay) | F3 |
| Ghost Observer | F2 |
| Noclip | F11 |
| First Person | F12 |

The layer keeps F5 (on-foot), F6 (cursor lock), F7 (first person), F8 (camera
auto-center), F9 (perf panel) and F10 (settings menu). Remap any Kerosene key
in game under **Settings → Hotkeys**; the choice lands in the same
`settings.ini`. Keys the layer itself uses cannot be kept as hotkeys either
way — Kerosene says so itself when you try.

ViceHook's own defaults are also live: <code>`</code> opens its console and
**Insert** reloads plugins. Kerosene's full key set is remappable in
**Settings → Hotkeys**, and its settings live in `mods\Kerosene\settings.ini`.

### Updating and uninstalling

- Update: rerun `.\scripts\get-kerosene.ps1`. Files the zip ships are
  overwritten (the ones being replaced are backed up); files the zip does not
  ship — `settings.ini`, saved outfits and bookmarks, `ViceHook.ini`, other
  addons — are never touched. Kerosene's own `mods\Kerosene\update.bat` also
  works and checks downloads against the release SHA-256 list.
- Uninstall:
  `.\scripts\get-kerosene.ps1 -Destination <folder> -Uninstall` moves the
  loader, `ViceHook.dll`, `Kerosene.asi` and the `Kerosene` data folder into
  `Kerosene-backup\<timestamp>\` and leaves every other mod alone. By hand:
  delete `xinput1_4.dll` beside the executable and those three entries from
  `mods\`.

### Logs

- `mods\ViceHookLoader.log` — one line saying the loader found and loaded
  ViceHook.
- `mods\ViceHook.log` — ViceHook's own log: `plugin Kerosene.asi loaded`,
  overlay lines, and per-plugin errors. Send both logs with any plugin problem.

### Notes

- **Windows Defender** may flag `Kerosene.asi` as `Trojan:Win32/Wacatac.B!ml`.
  That is a machine-learning heuristic hit, reported upstream as a false
  positive; the source is on GitHub. Restore the file from Protection history
  and exclude the `mods` folder if you install it.
- **Offline only.** Kerosene is a story-mode menu; it never touches online play.
- **Addons**: copy an addon's `.asi` into the same `mods` folder; ViceHook
  loads it next to `Kerosene.asi`, and **Insert** reloads plugins in game. Only
  install addons you trust — they run inside the game process.
- **One copy only**: two `Kerosene.asi` files (or two ViceHooks) make everything
  happen twice. Kerosene detects the second copy and names it in a notification.
- Licences for Kerosene and ViceHook are copied to `mods\Kerosene\licenses\` by
  the install script.

## 3. Subtitles (Veyra / GameSub)

The launcher's **Subtitles** page is the control panel for an optional
Veyra/GameSub captions mod. It owns nothing in this repository: the mod tree
lives in `_veyra_mod` (inside the folder holding `leowenya.exe` or in a
parent folder), holding `sidecar\feeder.py` with its Python environment,
`GameSub\resources.json` and the caption libraries, and
`subtitle-settings.json`. The overlay `gamesub_caption.asi` sits in `mods\`
beside `ViceHook.dll`, which loads it.

- **Status**: the overlay is present and enabled, ViceHook is enabled, the
  sidecar files exist, and every library declared in `resources.json` (for
  example `radio`, `npc`, `music`, `police_unified`) points at an existing
  database.
- **Enable / Disable**: renames `gamesub_caption.asi` to `.disabled` and
  back, the same way the Mods page parks plugins. Nothing is deleted.
- **Install / Update**: one button installs the component when missing,
  updates an older or manually installed tree, and can reinstall the current
  version. From launcher v0.2.5 it downloads the separately published
  `Leowenya-Subtitles.zip.001` and `.002` assets from the
  [Leowenya Subtitles](https://github.com/Piggywu981/leowenya-subtitles)
  `v2.4.0` release, verifies each part against that release's
  `SHA256SUMS.txt`, joins them into the full ZIP, and verifies its assembled
  SHA-256 row before unpacking into a staging folder. While downloading, the
  Subtitles page shows cumulative progress across both parts, smoothed speed
  in MiB/s and estimated time remaining. A numbered `[1/12]`–`[12/12]` event
  list remains visible through completion; the extraction event reports live
  unpacked bytes and `files done / 2032`, followed by separate settings,
  commit/backup, overlay/host and completion events
  beside `_veyra_mod`. The archive must contain only `_veyra_mod/` members and
  a `subtitle-package.json` marker whose version matches the launcher. The
  launcher preserves `subtitle-settings.json` and `caption-offset.txt`,
  installs the overlay plugin (and ViceHook when no host is present), and
  keeps the previous tree as a `_veyra_mod-backup-*` folder for recovery.
  Installation and updates require the game to be closed; progress is shown
  in the component status card. The subtitle bundle is not committed to the
  source tree or packed inside the base Setup/Portable archives.
- **Live captions**: while the game runs, the overlay's feeder keeps the
  mutex `Local\leowenya_gamesub_feeder` and writes the current caption to
  `gamesub_caption.txt` beside the overlay.
- **Caption box preview**: a 16:9 illustration of the game window, placed at
  the top of the page. Without live text it shows a sample; while captions
  are live it replaces the sample with the actual one or two lines (refreshed
  every 1.5 seconds while the page is open). The box uses the overlay v2.3
  geometry: default text lines at 70% and 74% of the window height, clamped
  at extreme offsets, with the black backing sized to the lines shown. Typing
  a valid offset moves the box immediately, before saving. The dashed label
  below it marks the game's native subtitle band at an approximate position.
  The in-game box hugs the measured text width, so this remains an
  illustration rather than a pixel-exact capture.
- **Settings**: `_veyra_mod\subtitle-settings.json` keeps `show_source`
  (bilingual captions, default `true`) and `device` (`auto` follows the
  current default playback loopback; `loopback:N` pins one). The sidecar
  reads it at game start. With `auto`, the feeder also watches for default
  output changes while the game runs: about every 0.5 s it asks Windows for
  the current default output and, when it changes, opens the new loopback,
  advances the audio epoch, sends a fresh CONFIG and RESET to the same
  recognition worker (no model reload), and ignores late audio from the old
  stream. A pinned `loopback:N` does not follow. Changing the saved device
  selection, including switching to Auto, still takes effect at the next
  game launch. Other keys in the file are preserved.
- **Caption vertical offset**: `_veyra_mod\caption-offset.txt` holds one
  signed decimal fraction of the window height (`-0.25`..`0.25`, default
  `0`). The launcher edits and shows it as a percentage (`-25%`..`25%`).
  Positive values lift the overlay above the game's own subtitle band;
  negative values move it down. Overlay plugin v2.3 polls the file about
  every 100 ms while the game runs, so edits from the launcher apply live
  during play without a restart (the field stays enabled while the game is
  running; the sidecar settings above are read at startup, though an Auto
  capture that is already active keeps following default-output changes).
  Removing the file or writing malformed or out-of-range content returns the
  captions to the plugin's built-in position.

With the overlay enabled, the plugin starts the hidden sidecar together with
the game and stops it when the game exits. See the README section
**Subtitles (Veyra / GameSub)** for the user-facing description.
