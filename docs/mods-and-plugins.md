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

The script pins Kerosene **0.11.1-alpha** (the `larp` build, which covers Vodka
and its forks), downloads
`Kerosene-0.11.1-alpha-larp.zip` from the official GitHub release, verifies the
SHA-256 (`8E30717A…3D9C`), and installs into `target\release` by default —
`-Destination` points it at any folder containing `leowenya.exe`. Set
`LEOWENYA_GITHUB_MIRROR` to a mirror prefix (or `off`) to download through the
same mirror the launcher uses. It refuses to run while the game is open, and
anything it replaces is first copied to `Kerosene-backup\<timestamp>\` beside
the executable.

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

Kerosene picks its key map by recognising the host ("flavour"): under Vodka
(final build) the menu is **F4**; under VIctory it is **F7**. Against a renamed
`LEOWENYA.exe` the recognition falls back to VIctory — `mods\ViceHook.log` says
so at load (`v0.11.1-alpha ready (..., VIctory): F7 opens the menu`), verified
2026-12-14. So on this build:

| Action | Key |
| --- | --- |
| Menu | **F7** (Xbox pad: RB + d-pad left; PlayStation: R1 + left) |
| Clean recording (hides the overlay) | F8 — note: the layer uses F8 for camera auto-center |
| Ghost Observer | F9 — note: the layer uses F9 for its perf overlay |
| Noclip | F11 |
| First Person | F5 — note: the layer uses F5 for the vehicle on-foot toggle |

If you would rather have the Vodka map (F4 menu), open the menu once and
remap under **Settings → Hotkeys**; Kerosene saves the choice in
`mods\Kerosene\settings.ini` and stops auto-detecting. Keys the layer itself
uses (F5–F10) cannot be kept as hotkeys on this host either way — Kerosene
says so itself when you try.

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
