# Leowenya

Leowenya (by **Piggywu981**) is a high-performance standalone Windows x64 fork of **Vodka** (experimental `experiment/vodka-0.9.2` branch synced to **v0.9.2**, `330ec304`; published releases remain based on **v0.9.1**, `b97d1a94`), an Xbox Series compatibility layer. It runs the title from a copy you supply and focuses on pushing rendered frame rates, VRAM stability, and effortless PC setup. Releases are published on GitHub; the launcher can check them for updates and install in place.

**New in 0.2.4 (Vodka v0.9.1):** upstream's redesigned single-window launcher with six themes, the PS5 Pro profile, live VRAM estimator and built-in Benchmark tab; compact F9 performance HUD and F10 settings overlay; **Raw reflections** for RTX; smoother frame pacing and Reflex improvements; faster texture streaming on the road; reduced VRAM pressure and fixes for AMD RDNA road/lighting artifacts, shadows, DLSS RR and Frame Generation. The fork's Trainer, Subtitles, one-click component installs and self-update remain in place. See [CHANGELOG.md](CHANGELOG.md) for the sync notes and cache impact.

**Update in 0.2.5:** the separate [Leowenya Subtitles](https://github.com/Piggywu981/leowenya-subtitles) component is now installable in one click. The launcher downloads its two verified runtime parts in resilient byte ranges, joins them to the full `Leowenya-Subtitles.zip`, checks the assembled SHA-256 and installs the four caption libraries. The Subtitles page shows cumulative size, download speed and estimated time remaining, plus a visible twelve-step event history; extraction reports live bytes and files extracted instead of a generic installing message. Update from 0.2.4 first; no game or shader files changed in this update.

**This repository and its release ZIP contain no original game files, game code, game assets, saves, caches, or proprietary SDK binaries.** Supply your own copy of the Xbox Series title. The project is independent of the game's developer and publisher. The layer uses replacement HLSL written by hand or adapted from the layer's own shader translation output. See `shaders/replace/README.md` in the source tree.

## Community & support

- Downloads: [GitHub Releases](https://github.com/Piggywu981/leowenya/releases) (`Leowenya-Setup.exe`, `Leowenya-Portable.zip`, `SHA256SUMS.txt`)
- Mirror (code and releases, used by the launcher when GitHub is down): [git.gtahub.st/Piggywu981/leowenya](https://git.gtahub.st/Piggywu981/leowenya)

## Requirements

- **NVIDIA GeForce RTX** is the tested Windows configuration. **AMD Radeon RDNA 2 and newer** support is experimental. Start with FSR and leave NVIDIA features off. GPUs without mesh shaders may show missing objects. Intel graphics remain unverified.
- On supported Radeon RX 6000 and 7000 cards, the launcher and game enable the car glass shader by default. If the driver crashes while preparing this shader, set `LEOWENYA_AMD_GLASS_PREPASS=0` before starting the launcher. The shader stays off by default on RX 9000 and unrecognized Radeon devices.
- Windows 10 or 11 x64 and an x86-64-v3 CPU with AVX2. For experimental Linux support, see the [Linux guide](linux/README.md).
- A Direct3D 12 GPU and driver with enhanced barriers, Shader Model 6.6, Resource Binding Tier 3 for direct descriptor indexing, and support for 32-lane waves. Hardware ray tracing requires DXR. The benchmark below used an RTX 3070 and the Series S preset. Other GPUs, drivers, and the Series X preset may behave differently. [Direct3D 12 descriptor indexing requirements](https://microsoft.github.io/DirectX-Specs/d3d/HLSL_SM_6_6_DynamicResources.html#device-capability).
- On Windows, Microsoft Direct3D 12 Agility SDK 1.620.2 beside the executable. The downloader also offers DLSS (including Ray Reconstruction and DLSS 5 neural rendering), FidelityFX, Intel XeSS, Streamline, and SDL3 for the features you use.

## Quick start

For a per-user Windows installation, download `Leowenya-Setup.exe` and `SHA256SUMS.txt` from the same release. Compare the installer hash using `Get-FileHash -Algorithm SHA256 .\Leowenya-Setup.exe` before running it. Choose a dedicated Leowenya folder.

For a portable installation, download `Leowenya-Portable.zip` and `SHA256SUMS.txt` from the same release. Compare the listed hash with the output of `Get-FileHash -Algorithm SHA256 .\Leowenya-Portable.zip`, then extract the ZIP to a writable folder outside your game directory. Double-click `Leowenya-launcher.exe` in the extracted folder: `Leowenya.exe` sits beside it, so no executable path needs configuring by hand. The released Portable ZIP already carries the full verified runtime set — every component, including DLSS 5 neural rendering — plus the Kerosene trainer (parked disabled; enable it on the launcher's Trainer page), so a fresh extraction runs with nothing to download first.

To keep launcher settings beside the executable, keep the `Leowenya-portable.txt` marker file included in the ZIP next to `Leowenya-launcher.exe` (in a Setup install, create the empty file yourself before first launch). Existing saves and settings stay where they are.

New installations follow the Windows display language. Choose **Settings → Game & Paths → Launcher Language** to switch languages or return to **System Default**. This setting only changes the launcher. The game has its own text and subtitle setting.

With multiple controllers connected, Auto checks for duplicate input from remapping software. This can delay PlayStation buttons and triggers by about 16 ms. Two simultaneous button presses on different controllers can look like a duplicate.

If a PlayStation controller does not respond, install **SDL3** under **Runtimes** and choose **SDL** under **Settings → Controls → DualSense Controller → PlayStation input**. Restart the game. **Native** gives the controller priority and pauses other controllers while it reports input. **Auto** respects your existing environment overrides. Switching input modes keeps your saved trigger and vibration preferences.

If the mouse pointer stays visible while you use a controller, try setting `LEOWENYA_HIDE_PAD_CURSOR=1`. You can also edit `bindings.ini` during play. The game reloads saved changes automatically.

### GUI launcher

Keep `Leowenya-launcher.exe` beside `Leowenya.exe`. Start on **Play**, choose your game folder and install the recommended files under **Runtimes**. Use **Repair** for files that fail verification. Set graphics options on **Play** and remap keys in **Settings → Controls**. Changes save automatically. If the launcher reports a missing Microsoft Edge WebView2 Runtime, install or repair the Evergreen Runtime and reopen the launcher. The `Leowenya.exe` command line works without WebView2.

To watch the opening videos, turn off **Settings → Game & Paths → Skip Intro Movies** before starting the game.

**Go back to an older version** in **Settings → Game & Paths → Previous versions**. Select an eligible stable release from v0.1.0 onward, then confirm **Install and restart**. This replaces the launcher and core together while your runtimes, game files, saves, settings and caches stay in place. Older launchers may ignore newer settings, so keep a copy of custom settings and shaders. Use **Check updates** to return to the latest release: it looks at this repository's GitHub Releases, verifies the download against `SHA256SUMS.txt`, and installs in place.

### First-person camera

First-person FOV requires the supported 1.0.2.1 game executable. Open **Settings → Graphics → First-person FOV** or use **F10 → Picture** in the game. Select **Default** to keep the original camera, or choose 70° to 120°. The number is the base horizontal angle on a 16:9 screen. Zoom and camera effects can change the visible angle. **F7** switches camera mode on supported builds.

### Linux preview

Use a portable ZIP that includes the `linux` directory. Follow the [Linux guide](linux/README.md) to set up Proton with umu or a configured Wine prefix with vkd3d-proton. If you need the verified compiler, run `bash linux/setup.sh --install-compiler`. Then run `bash linux/setup.sh --check` and `bash linux/run.sh --config`. This launches the command-line runtime. Full gameplay testing is still needed.

### Command line

Open PowerShell in the extracted folder. This example downloads the Direct3D runtime, DLSS, Streamline, MFG-Unlocker (for RTX 20/30/40 DLSS Frame Generation), FidelityFX, Intel XeSS, and SDL3. Use `-Components D3D12` for the Direct3D runtime alone. The downloader verifies pinned SHA-256 digests and saves upstream license terms beside them.

```powershell
.\scripts\get-runtimes.ps1 -Components D3D12,DLSS,Streamline,MFG,FSR,XeSS,SDL3
$env:LEOWENYA_DLSS_PATH = Join-Path $PWD.Path 'dlss'
$env:LEOWENYA_STREAMLINE_DIR = Join-Path $PWD.Path 'streamline'
$env:LEOWENYA_MFG_UNLOCKER = Join-Path $PWD.Path 'mfg\MFGUnlocker.dll'
$env:LEOWENYA_FSR_PATH = Join-Path $PWD.Path 'fsr'
$env:LEOWENYA_RESOLUTION = '1920x1080'
$env:LEOWENYA_FRAME_RATE = '60'
.\Leowenya.exe run 'F:\Games\Xbox Series Title\game_scarlett_master.exe' --execute --console series-s
```

Run `.\Leowenya.exe config` to see the active data and cache paths. On Windows they default to `%LOCALAPPDATA%\Leowenya\data` and `%LOCALAPPDATA%\Leowenya\cache`. If a `data` or `cache` folder already exists beside `Leowenya.exe`, as in a portable installation, that folder is used instead, and the launcher picks it up on first run too. Set `LEOWENYA_DATA_DIR` and `LEOWENYA_CACHE_DIR` to use other locations outside the source checkout.

### Native DLSS Frame Generation on RTX 20/30/40/50 (Built-in MFG-Unlocker)

On NVIDIA RTX GPUs (including RTX 20/30/40 series), the launcher integrates [Universal MFG-Unlocker v1.7.3](https://github.com/dashdogy/MFG-Unlocker) directly alongside NVIDIA Streamline so you get **native DLSS Frame Generation (2×–4×) + NVIDIA Reflex** with much higher visual quality than FSR Frame Generation:

```ini
upscaler = dlss
upscaler_mode = quality
frame_generator = dlss
frame_generation = 2x
reflex = on
```

Game Default (TAAU) uses the game’s own upscaler. At 1920×1080 it renders at 1280×720. Existing `upscaler = off` settings keep this behavior.

`upscaler_mode` takes `native` (DLAA with DLSS), `ultra quality`, `quality`, `balanced`, `performance` or `ultra performance`.

For Series S DLAA, select an output resolution up to 2560×1440, then choose DLSS and Native / DLAA. Auto works if it selects DLSS. Native mode is experimental on Series S and falls back to Quality if the memory checks fail.

On either profile, DLSS at 1920×1080 uses 1920×1080 for DLAA, 1280×720 for Quality and 960×544 for Performance. Scaled modes round to whole 16-pixel tiles to keep reflection buffers aligned. The launcher shows the expected input size beside each mode. Press F9 to see the game’s actual render and output sizes. The separate DLSS model preset changes how DLSS processes the image.

Choose **Performance overlay size** in **Graphics** or **F10 → Picture** to resize the F9 panel from 75% to 200%. The panel shrinks to fit smaller windows. The default is 100%. An explicit `LEOWENYA_PANEL_SCALE` value such as `125%` overrides the saved size.

**XeSS frame generation** — Install **Intel XeSS** under **Runtimes**, set **Frame generation** to **2x**, then select **XeSS** as the **Frame generator** on NVIDIA or AMD. Restart the game. You can keep DLSS as your upscaler. This selects Intel’s swap chain and skips MFG Unlocker. It does not load a separate XeSS engine from an external SM86 pack.

FSR is also available for both upscaler and frame generator (`frame_generator = fsr`, `frame_generation = 2x`). The benchmark figures below count native rendered frames with frame generation disabled.

### PC Setup

The launcher's **PC Setup** page checks the usual causes of crashes and low frame rates: pagefile, NVIDIA shader cache profile, which GPU runs `Leowenya.exe` on PCs with two GPUs, hardware-accelerated GPU scheduling, driver version, game files, controller remappers, overlays, RAM and disk space, plus settings for your card's VRAM. **Apply all recommended** fixes them in one go (pagefile and GPU scheduling ask for administrator approval and a restart). Coming from LarpCity? The same page finds your LarpCity saves and imports them, backing up Leowenya's own saves first.

### Mods

Open **Mods** in the launcher and select **Open folder**. Copy trusted `.dll` or `.asi` files directly into the `mods` folder beside `Leowenya.exe`. Return to the launcher to refresh the list. Mods can access your files and run code on your PC.

Close the game before switching mods on or off. The next launch uses the enabled files. Check **Console** for load errors. The optional extra folder is searched first. Duplicate names can be skipped, and ViceHook manages nearby ASI files.

**Native mods** and **VISE** are separate. Disabling native mods leaves VISE active. If VISE is installed, manage its loader, plugins and scripts in its own section. Luau scripts need `vise-luau.asi`. The launcher leaves conflicting files alone.

For command-line use, `LEOWENYA_MODS_DIR` adds a search folder and `LEOWENYA_NO_MODS=1` disables native mods. Native loading is based on LarpCity.

Caption overlays get their own page: **Subtitles** manages a Veyra/GameSub captions mod installed in `_veyra_mod` (overlay, ViceHook host, audio sidecar, libraries and subtitle settings). See [Subtitles (Veyra / GameSub)](#subtitles-veyra--gamesub) below.

### Trainer (Kerosene)

The launcher's **Trainer** page manages the third-party [Kerosene](https://github.com/ACDevkit/Kerosene) trainer (pinned v0.14.5-alpha, SHA-256 verified): check its state, install, enable or disable it, update or reinstall the pinned build in one click, and edit the trainer's own `settings.ini` (hotkeys, language, remember-options, hints, headings, experimental features, update check) right in the page. When no trainer is installed the button reads **Install Trainer**; when an older or modified trainer is present it becomes **Update Trainer**, which swaps in the verified pinned files and keeps your settings. Disabling only parks the loader and `mods\` plugins in `.leowenya-trainer-disabled\` beside `Leowenya.exe`; nothing is deleted and your trainer settings stay put. In the released Portable ZIP the trainer ships parked off. With it enabled, press **F4** in game for the menu (preset: `F3` clean, `F2` ghost, `F11` noclip, `F12` first-person). Logs land in `mods\ViceHookLoader.log` and `mods\ViceHook.log`.

### Subtitles (Veyra / GameSub)

The launcher's **Subtitles** page manages the Veyra/GameSub captions mod: community Chinese translations of radio talk shows, radio songs, NPC conversation and police dispatch are drawn live over the lower part of the game window, above the game's own subtitle band (overlay plugin v2.2 and later). Changes to the caption offset apply immediately, even while the game is running. With the default **Auto** audio device, the sidecar also follows Windows when playback moves to another output during play. The mod tree, its audio sidecar, models and caption databases remain separate third-party components rather than being committed to this repository or packed inside the base Setup/Portable archives. From launcher v0.2.5, the **Subtitles** page installs or updates the component from the independent [Leowenya Subtitles](https://github.com/Piggywu981/leowenya-subtitles) `v2.4.0` release in one click, showing **Install Subtitles**, **Update Subtitles** or **Reinstall Subtitles** as appropriate. GitHub's 2 GiB per-asset limit means the 3.67 GB ZIP is published as two parts; the launcher verifies each part and the joined archive against that release's `SHA256SUMS.txt` before extraction. The game must be closed. Existing settings and caption offset survive, and the previous tree is kept beside the install as a recovery backup.

The page looks for `_veyra_mod` in the folder that holds `Leowenya.exe` and in its parent folders (a fresh launcher-driven install goes into `_veyra_mod` beside `Leowenya.exe`), and reports on four pieces: the caption overlay `gamesub_caption.asi` under `mods\`, its host `ViceHook.dll`, the audio sidecar (`sidecar\feeder.py` and its Python environment), and the caption libraries declared in `_veyra_mod\GameSub\resources.json` (radio, NPC, music, police). **Enable** / **Disable** only renames the overlay to `.disabled` and back; nothing is deleted, and the game has to be closed while switching.

The **Live captions** block shows whether the overlay is loaded in the running game (`Local\leowenya_gamesub_feeder`). The **Caption box preview** at the top of the page is a 16:9 stand-in for the game window: it draws either a sample caption (**Sample**) or the text currently on screen (**Live**, refreshed every 1.5 seconds while the page is open). Its black-backed box mirrors the overlay v2.3 geometry for one or two lines and moves as you type a valid offset, before you save. The dashed label underneath marks the game's own subtitle band as an approximate reference. This is an illustration only: in game the box hugs the measured text width, and nothing is drawn by the overlay while the game is closed.

**Subtitle settings** are stored in `_veyra_mod\subtitle-settings.json` and read by the sidecar when the game starts:

- **Bilingual captions** (`show_source`, default on) — show the original line under the Chinese translation; turn it off for Chinese only.
- **Audio capture device** (`device`, default `auto`) — the sidecar listens to a speaker loopback. `auto` follows the current default Windows playback device at startup and keeps following it while the sidecar runs: if the default output changes, the feeder rebinds capture to the new loopback (checked about every 0.5 s) without restarting the recognition worker, and drops audio and captions left over from the old endpoint. A pinned `loopback:N` endpoint stays on that device.

The same card has **Caption vertical offset**, stored in `_veyra_mod\caption-offset.txt` as a signed decimal fraction of the game window's height (`-0.25` to `0.25`; the launcher edits and shows it as a percentage from `-25%` to `25%`). `0` keeps the overlay plugin's default position: `gamesub_caption.asi` v2.2 and later draws its two lines at 70% and 74% of the window height, leaving room above the game's own subtitles. Positive values move our captions further up (away from the game's subtitles); negative values move them down. Overlay plugin v2.3 polls this file about every 100 ms while the game runs, so a change saved in the launcher moves the captions right away without a restart; the field stays editable during play. The two sidecar settings above are read when the sidecar starts: changing the device selection (including switching to Auto) during play needs a game restart, while an Auto capture that is already running keeps following default-output changes on its own. A missing, malformed or out-of-range file returns the captions to the default position.

With the overlay enabled, the plugin starts the sidecar (hidden) together with the game and stops it when the game exits. The sidecar captures what the speakers play, matches it against audio fingerprints (about 2.35 seconds behind live speech), looks up the `zh-Hans` caption in the library and writes it to a shared caption file that the overlay draws through ViceHook. The sidecar log is `_veyra_mod\sidecar\feeder.log`.

### Ultrawide (built-in VI-Ultrawide)

Turn on **Ultrawide** in the launcher's Graphics page (or set `LEOWENYA_ULTRAWIDE=1`) to play at your monitor's own resolution: 21:9, 32:9 or any other shape, with the HUD and menus laid out for it and the loading art fitted. It is [VI-Ultrawide](https://github.com/outcome/VI-Ultrawide) by **outcome**, built into `Leowenya.exe` (no `dxgi.dll` needed). Its options (a fixed `res_x`/`res_y` instead of the monitor's, `fov_scale`, `hud_scale`, `disable_upscaling`, ...) are in `ultrawide\uw-options.ini` beside `Leowenya.exe`, created on the first start with it on. Off by default; 16:9 players need nothing.

**Ultrawide and 16:10 monitors** — Choose **3440×1440** or a 16:10 size under **Resolution**, or set `LEOWENYA_RESOLUTION` to a preset such as `3440x1440`. These presets use VI-Ultrawide’s resolution, aspect ratio and UI fixes automatically, even with the Ultrawide toggle off. They ignore `uw-options.ini`. To return to a standard mode, turn off Ultrawide and choose Default or a 16:9 resolution.

### Native PC Keyboard & Mouse Controls

Leowenya ships with native 1:1 raw mouse aiming, context-aware per-seat driving/boat/aircraft controls, surgical native RAGE actions (`H` headlights, `G` quick throw/detonate, `X` swap camera shoulder, `Ctrl` underwater dive, `RMB` drive-by aim without braking, scroll-wheel weapon switching, 0 ms minigame right-stick detection), PC keyboard key-cap / PlayStation button prompts, and a live in-game **`F10 → Controls`** editor (ported from `CNF-Mouse-Keyboard`, `Night6767/NativeKeyboardandMouse`, `Darner`, and `larpcity/Leowenya`, GPL-3.0-or-later).

Keep your current controller scheme. With the default keyboard bindings, use **Shift** to run, **Space** to jump or use the handbrake, **Ctrl** to crouch or lean, **N** for the horn, and **Enter** to confirm menus. For automatic repeated taps, assign **Shift** to **Auto-Sprint Key** and choose **Tap A** under **Sprint Mode**. To mute controller feedback, set **Vibration & Haptics Strength** to **0** in the game's controller settings.

**Partial trigger pressure** — For a minigame that needs a steady trigger, hold **U** for LT or **O** for RT. Each starts at 50%. For a single-trigger prompt, a vehicle interaction, or a minigame that doesn't detect these keys, hold **Alt** as well (the default **RightStickMouse** modifier).

| Hold | Decrease | Increase |
| --- | --- | --- |
| **U** for LT | **7** | **8** |
| **O** for RT | **9** | **0** |

Use the top row of number keys. Release the number to keep that pressure, then release **U** or **O** to let go of the trigger. You can hold both triggers at different levels. For example, to steady engine RPM, hold **Alt + O**, tap **9** or **0** until the gauge is in range, then keep holding **Alt + O**. Existing key assignments take priority. In detected two-trigger minigames, the mouse buttons also raise pressure gradually while held and lower it on release.

**Aircraft** — With keyboard driving enabled, pilots use **W/S** for throttle, **Shift/Ctrl** for pitch, **Q/E** for yaw and **G** for landing gear. Throttle follows the forward and back bindings. Choose two non-conflicting pitch keys under **Vehicles & Aircraft** to keep those keys on throttle. If either direction has no usable key, forward and back control pitch instead.

- **Live hotkeys:** `F5` Force On-Foot toggle · `F6` cursor lock/unlock · `F7` First-Person View · `F8` cycle vehicle camera auto-center (`auto` 1.5 s / `off` / `on`) · `[` / `]` live AimSensitivity · `F9` performance HUD · `F10` settings & live Controls · `Alt+Enter` borderless fullscreen toggle.

### Post-Processing & Screen Effects

In **Settings → Graphics → Post-Processing & Screen Effects** (also in `settings.ini` and the in-game `F10` menu), you can toggle:

- **Motion Blur** (`motion_blur`) — camera and object motion blur.
- **Depth of Field** (`depth_of_field` / `LEOWENYA_DEPTH_OF_FIELD=0`) — *experimental*; disables depth-of-field blur so everything stays in focus.
- **Vignette** (`vignette` / `LEOWENYA_VIGNETTE=0`) — *experimental*; disables final-pass corner darkening (re-translates only the ~13 composite shaders on next launch).
- **Aim & Speed Vignette** (`aim_vignette` / `LEOWENYA_AIM_VIGNETTE=0`) — *experimental, build 1.0.2.1*; disables the extra dark vignette and exposure shift while aiming or driving fast.
- **Dark Screen Edges** (`dark_edges` / `LEOWENYA_DARK_EDGES=0`) — *experimental, partial*; disables the dark top/bottom/side screen gradients in both the composite and local-exposure grid.
- **Heat Haze** (`heat_haze` / `LEOWENYA_HEAT_HAZE=0`) — *experimental*; takes the built-in zero-heat-haze skip path in `PS_EarlyComposite_HeatHaze_*` and `CS_*ApplyDiffusionInScattering_HeatHaze`, removing heat shimmer distortion while keeping sky and atmospheric scattering intact.

All five shader/hook toggles default to **On** (leaving the title's look and full shader cache untouched until toggled off).

## Performance

Measured on an **RTX 3070 8 GB** + **Ryzen 5 7600 (6C/12T)**, Xbox Series S preset, **1920×1080**, **DLSS Quality (Preset K)**, **Hardware Ray Tracing ON**, **Native / Frame Generation OFF**, 8 subrender workers, warm caches:

### Leowenya v0.4.0 vs LarpCity `v1.2.6-rc.2` (Back-to-Back Warm Runs, `-NoCardTimes`)

| Benchmark | **Leowenya v0.4.0** | LarpCity `v1.2.6-rc.2` (`06c7b857`) | Gain |
| --- | ---: | ---: | ---: |
| **City — Median (120 s open world)** | **`30.4 fps`** (`33.0 ms`) | `25.4 fps` (`39.4 ms`) | **+19.7%** (`+5.0 fps` / `-6.4 ms`) |
| **City — Matched Draws (`8.4k–9.1k`)** | **`29.8 fps`** | `26.0 fps` | **+14.6%** (`+3.8 fps`) |
| **City — 1% Low (p99 frametime)** | **`23.4 fps`** (`42.8 ms`) | `20.4 fps` (`49.1 ms`) | **+14.7%** (`+3.0 fps`) |
| **City — CPU Frame Prep** | **`3.9 ms`** | `6.3 ms` | **-38.1%** (`-2.4 ms`) |
| **Prologue — Median (best of 2 `rc.2`)** | **`47.0 fps`** | `43.2 fps` | **+8.8%** (`+3.8 fps`) |
| **Prologue — 1% Low (p99 frametime)** | **`36.2 fps`** | `33.0 fps` | **+9.7%** (`+3.2 fps`) |
| **Prologue — Peak VRAM** | **`6,122 MB`** | `6,414 MB` | **-292 MB** |

### Deterministic Prologue Cutscene (Historical Progression, `-NoCardTimes`)

| Metric / Draw Band | Original `cnf` v2 (`ce75e9b`) | **Leowenya v0.2.2** | **Leowenya v0.3.0 (Fat LTO + PGO)** | Gain vs `cnf` v2 |
| --- | --- | --- | --- | --- |
| **Overall Median FPS** | `40.20 fps` (`25.60 ms`) | `49.70 fps` (`20.10 ms`) | **`49.70 fps`** (`20.10 ms`) | **+23.6%** (`-5.50 ms`) |
| **Overall Mean FPS** | `36.34 fps` | `45.59 fps` | **`47.11 fps`** | **+29.6%** |
| **500–2000 draws** (interior / close-ups) | `43.80 fps` (`23.90 ms`) | `52.50 fps` (`19.10 ms`) | **`55.20 fps`** (`18.10 ms`) | **+26.0%** (`-5.80 ms`) |
| **3000–4500 draws** (heavy outdoor / water) | `27.60 fps` (`36.20 ms`) | `35.90 fps` (`27.80 ms`) | **`38.60 fps`** | **+39.9%** |
| **4500–7000 draws** (peak complexity) | `31.50 fps` (`31.70 ms`) | `35.90 fps` (`27.80 ms`) | **`36.90 fps`** | **+17.1%** |
| **Time to World Entry** | `60.5 s` | `52.4 s` | **`42.4 s`** | **-29.9%** (`-18.1 s`) |
| **Peak VRAM** | `7511 MB` | `7428 MB` | **`6415 MB`** | **-1096 MB** |

### Apples-to-Apples Same-Path `v0.2.2` → `v0.3.0` Progression (`LEOWENYA_CARD_TIMES=1`, `-Fast`)

| Build (same binary path & warm cache) | Overall Median | Mean | 1% Low | CPU Prep Median | `500–2000` draws | `3000–4500` draws |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Leowenya v0.2.2** baseline | `38.70 fps` (`26.00 ms`) | `39.67 fps` | `25.40 fps` | `6.20 ms` | `49.50 fps` (`22.00 ms`) | `30.20 fps` |
| **Leowenya v0.3.0 (Fat LTO + PGO)** | **`50.00 fps`** (`20.00 ms`) | **`47.14 fps`** | **`33.40 fps`** | **`3.00 ms`** | **`55.70 fps`** (`18.40 ms`) | **`37.60 fps`** |
| **Net `v0.3.0` Gain vs `v0.2.2`** | **+11.30 FPS (+29.2%)** | **+7.47 FPS** | **+8.00 FPS (+31.5%)** | **-3.20 ms (>2×)** | **+6.20 FPS (-3.60 ms)** | **+7.40 FPS (+24.5%)** |

### Open-World City Stress Test (`v0.3.0`, 15 s warmup + 120 s measurement, `-NoCardTimes`, 7000+ draws)

- **Overall:** **`33.00 fps` median** (`30.30 ms`), **`32.96 fps` mean**, **`48.4 s` world entry**, **`5867 MB` peak VRAM** (with NVIDIA DXCache trimmer reclaiming up to **~3.0 GB** of system RAM working set and `sendprep` gaining up to **1.29 ms/frame** of CPU/GPU overlap).
- **By draw band:** `3000–4500`: **`37.70 fps`** · `4500–7000`: **`33.10 fps`** · `7000+`: **`32.00 fps`** (`31.30 ms`).

In addition to Sprints 1–8 (which cut D3D12 command-list submissions from **152.5 to 78 lists/frame** and stripped >28,000 static DXIL instructions while keeping bit-exact unfused `SV_Position` invariance), `v0.3.0` adds Fat LTO + Prologue/City PGO (`x86-64-v3`), `RaytraceVBuffer` release-counter removal & `RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES` across 81 compute RT shaders, VRAM `LiveSlab` + `PREFER_FAST_TRACE` DXR acceleration, lock-free descriptor & region hot paths, 8 GB VRAM size-segregated heaps + `ownedslab` + `placeline`, split `sendprep` submissions, the complete **Gimzzy v3.0.0** audio-crackling and RAM/VRAM leak fix pack, and `leowenya-shader` exact mesh output counts & native f16/interp fixes. See the [changelog](CHANGELOG.md) for full details.

### Offline shader prewarming

To pre-translate shaders into the active `LEOWENYA_CACHE_DIR\shaders` cache before launching (also integrated into the GUI launcher):

```powershell
.\Leowenya.exe prepare-shaders 'F:\Games\Xbox Series Title' --pipelines
```

Choose **Settings → Advanced → Shader preparation**. **Full** is the launcher default. **Balanced** prepares compute shaders and graphics shaders used in previous draws. **Fast** translates shaders without preparing pipelines. On the command line, use `--prepare-mode full`, `--prepare-mode balanced` or `--prepare-mode fast`. The CLI defaults to Fast. The existing `--pipelines` flag selects Full and cannot be combined with `--prepare-mode`.

## Diagnosing long frames

For a repeatable GPU crash, enable **Settings → Advanced → GPU crash details** before launching again. This adds diagnostic overhead. Turn it off after collecting the log. Command-line users can set `LEOWENYA_D3D12_DRED=hw` for hardware breadcrumbs on supported devices.

Keep the shader cache when updating. The first launch can take longer while Leowenya refreshes the pipeline manifest. It loads previously used pipelines and shadow casters while there is enough free RAM and Windows commit space.

The log reports frame intervals of 65 ms or more after startup. Search for `hitch: frame interval` and `DLSS frame generation: paused`. Times are in milliseconds. The preparation, wait and presentation counters can overlap, so adding them can overstate the delay.

Each hitch report shows the time and volume of data copied from the game's memory during preparation (`copies_ms`, `copies_mb`). `copyback_ms` measures time spent comparing and copying results back, and `copyback_mb` counts the data that changed. Both pairs measure activity between consecutive presents. Worker activity can cross frame boundaries, so compare several reports from the same view before attributing a slowdown to copying or streaming.

Optional environment variables for troubleshooting are listed below. Restart the game after changing one.

| Variable | Effect |
| --- | --- |
| `LEOWENYA_HITCH_MS=100` | Log frames of 100 ms or longer. Set to `0` to disable these reports. |
| `LEOWENYA_HOST_RAM_FLOOR_MB=768` | Skip new optional GPU copies when free system memory drops below 768 MiB. Off by default. Host copies may take more memory and run slower. |
| `LEOWENYA_THIN_PRIORITY=normal` | Restore the previous translator thread priority and Windows power policy. |
| `LEOWENYA_BG_ECORES=0` | Disable background efficiency-core placement on hybrid CPUs. |
| `LEOWENYA_IN_WORLD_PIPELINE_WORKERS=2` | Limit pipeline workers after startup to two, capped by the startup worker count. |
| `LEOWENYA_LAZY_PIPELINES=1` | Skip replay of the full pipeline list. Compute, bake, cull and previously used graphics pipelines still load at startup. Leave Lazy Pipeline Compilation off for the smoothest first visit to a scene. |
| `LEOWENYA_PIPELINE_BANNER=startup` | Show compilation progress only during startup. The launcher's hide option still takes precedence. |
| `LEOWENYA_KEEP_GRAPHICS_PIPELINES=base` | Keep extra base pipelines in RAM. `all` adds quad variants. Both can increase startup time and memory use. Extra retention stops below 4 GiB of physical or commit headroom. Leave unset for selective preloading. |
| `LEOWENYA_RR_PREWARM_SR=0` | Skip early creation of the fallback upscaler on high-memory GPUs. |
| `LEOWENYA_DLSS_KEEP_SR=0` | Release Super Resolution while Ray Reconstruction is active to conserve VRAM. A transition can take longer. |

Scheduling, pipeline retention and long-frame diagnostics incorporate work from [recompdev/Tequila v0.1.0](https://github.com/recompdev/tequila/tree/b1bafc74a939a183e36f98b175cb277c15a50b1f) under the GNU GPL.

## Build from source

Install Rust via rustup, Visual Studio Build Tools with the C++ x64 workload and Windows SDK, and an x64 DirectX Shader Compiler. This checkout specifies its Rust toolchain in `rust-toolchain.toml`. Set `DXC` to select a specific compiler. The launcher also needs Node.js 24, pnpm 11 and WebView2. Install NSIS for the Windows installer.

Run checks from the repository root in PowerShell. The launcher check installs the locked dependencies and builds the web UI before compiling the Tauri tests. These checks do not require game files.

```powershell
.\scripts\check.ps1                   # Runtime and launcher
.\scripts\check.ps1 -Scope Runtime    # Runtime only
.\scripts\check.ps1 -Scope Launcher   # Launcher only
.\scripts\tests\build-release.ps1     # Temporary packaging fixtures
```

Keep `shader-replace` beside `Leowenya.exe` when moving a build. If you use a custom Cargo target directory, build with that directory selected to stage the matching shaders. You can also point `LEOWENYA_SHADER_REPLACE` to an existing compiled shader folder.

Keep Cargo build outputs separate for each checkout. Sharing a target directory between checkouts can reuse stale binaries. Cargo's registry cache can still be shared. Replacement shaders compile with up to four DXC workers. Use `cargo build -j 1` to compile them serially.

To package a clean checkout, run the release script. For a local test build with uncommitted changes, pass `-AllowDirty`.

```powershell
.\scripts\build-release.ps1
```

The script builds `Leowenya.exe` with `-C target-cpu=x86-64-v3` and bundles it with `Leowenya-launcher.exe` and the replacement shaders. It writes the Portable folder and ZIP, the Setup installer and checksums under `dist\`. Use `-SkipInstaller` for a Portable-only build. This also removes any previous installer from `dist\`. Use `-BundledPortable` to fill the Portable ZIP with the verified runtime set plus the pinned Kerosene trainer (downloaded at build time and SHA-256 verified; the Setup installer always stays lean). Use `-FullPortable` for the foolproof bundle: every runtime component plus the DLSS 5 neural-rendering DLLs. Use `-TargetDir` for a dedicated Cargo output directory or `-SkipBuild` to repackage an existing compatible release build. Extract the resulting ZIP outside the checkout and follow the quick start.

## License and credits

Leowenya is licensed under **GPL-3.0-or-later**. Third-party source retains its upstream notices. Publish each binary release alongside equivalent access to the complete corresponding source for that exact build at no additional charge, including its build scripts, shader sources, and launcher sources when applicable. See [LICENSE](LICENSE) and [GPLv3 section 6](https://www.gnu.org/licenses/gpl-3.0.html#section6).

- **VIctory**, by Marvisak and contributors, provides the original Xbox Series compatibility layer. [VIctory](https://github.com/Marvisak/VIctory).
- **XCL**, by ivall and contributors, served as a reference for title behavior. The resulting fixes were written in VIctory's code. [XCL](https://github.com/ivall/xcl).
- **Darner**, by TrustNo1 and contributors, provided mouse and keyboard bindings, 1:1 mouse look, map and menu hooks, and post-processing shader/hook strips (`depth_of_field`, `vignette`, `aim_vignette`, `dark_edges`, originally by way of VIda and ZiZc3's VI-Patch) ported from `v2026.12.04.01`. Darner also provided the benchmark baseline. [Darner](https://git.gtahub.st/TrustNo1/Darner).
- **Leowenya (CNF build)** and its contributors provided the direct source base for this fork. [CNF-leowenya-GTA-6](https://github.com/roystonfernz21/CNF-leowenya-GTA-6).
- **Community Enhanced Leowenya** (`gamingwithhomie/Leowenya`) and its contributors provided several ported correctness, stability, performance, and screen-effect toggles (save recovery, indirect-record validation, BC7 dictionary decoding, GPU buffer sync/readback, `Wait32BitValueX` mask, Chapter 1 hang fix, upload deduplication, VRAM/RT/query optimizations, and PR #591 screen-effect wiring). [gamingwithhomie/Leowenya](https://github.com/gamingwithhomie/Leowenya).
- **VI-Ultrawide**, by outcome, provides ultrawide and any-resolution support with a scaled HUD (v0.1.9, built in as `crates/leowenya-ultrawide`). [outcome/VI-Ultrawide](https://github.com/outcome/VI-Ultrawide).
- **Universal MFG-Unlocker** (`dashdogy/MFG-Unlocker`), downloaded on demand with pinned SHA-256 verification by the launcher and `scripts/get-runtimes.ps1`, unlocks native Streamline DLSS Frame Generation on RTX 20/30/40 GPUs. [dashdogy/MFG-Unlocker](https://github.com/dashdogy/MFG-Unlocker).
- **OceanDrive**, by SpaYco and contributors (GPL-3.0), provided async depth-tested geometry / depth-only / shadow / quad-mask PSO compilation, slow PSO stall diagnostics, Series S native TAAU upscaler fallback, and automatic NVIDIA shader-heap profile setup. [OceanDrive](https://oceanport.site/SpaYco/OceanDrive).
- **Upstream `larpcity/Leowenya`** contributors (GPL-3.0-or-later) provided dozens of ported CPU/GPU/DXR/shader/correctness improvements integrated across `v0.3.0`–`v0.4.0` (including `#930`, `#1017`, `#1092`, `#1127`, `#1140`, `#1400`, `#1403`, `#1418`, `#1432`, `#1436`, `#1437`, `#1444`, `#1447`, `#1459`, `#1465`, `#1477`, `#1526`, `#1549`, `#1585`, `#1640`, `#1679`, `#1684`, `#1700`, `#1712`, `#1713`, `#1716`, `#1717`, `#1719`, `#1735`, `#1755`, `#1769`, `#1774`, `#1818`, `#1820`, `#1837`, `#1860`, `#1864`, `#1874`, `#1965`, `#2458`, `#3096`, `#3121`, `#3145`, `#3251`, `#3531`). [larpcity/Leowenya](https://github.com/larpcity/Leowenya).
- **GIMZZY** (`GimzzyLeowenyaSrcV3.0.0`, GPL-3.0-or-later) provided the audio crackling fix suite (MMCSS `"Pro Audio"` + `THREAD_PRIORITY_TIME_CRITICAL`, x86_64 MXCSR FTZ+DAZ denormal flushing, 60 ms XMA decoded-ahead lead buffer, pooled XMA/Opus buffers, non-blocking refill, 50 ms dry-hold), RAM/VRAM leak & settle-hitch cures (`drivercache` NVIDIA DXCache working-set trimmer, `sweepfree`, `cardwait`, placed-view shape ring & descriptor normalization), GPU overlap/RT improvements (`sendprep`, `placeline`, `cullfirst`, `LEOWENYA_RT_FAST_TRACE`), and `leowenya-shader` passes (`meshexact`, `interphigh`, `f16native`).
- **DropItLikeItsHot** (`RicerBoy/DropItLikeItsHot`, GPL-3.0-or-later), **MiniXS** (`Androtim/MiniXS`, GPL-3.0-or-later), and **Boxon** (`CaullenOmdahl/Boxon`, GPL-3.0-or-later) provided `LEOWENYA_FILLED_LEVELS` (`#764`), the `descriptor::remake` / `with_host_or_pending` fixes (`#469`/`#471`), 64-way address-striped `watch.rs` + 4 KiB dirty tracking + 2 MiB `cold_skip` + hybrid `frame.rs` spin-sleep + dynamic MMCSS `"Games"` worker boost (`MiniXS #482`).
