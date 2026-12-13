# Troubleshooting and crashes

Start with `leowenya.exe config` (paths) and the log. Logs go to stderr, so a
launcher launch captures them in the launcher's own log file, and a command-line
launch captures them in whatever you redirected to:

```powershell
.\leowenya.exe run 'F:\...\game_scarlett_master.exe' --execute --console series-x 2> run.log
```

Raise the detail with `LEOWENYA_LOG=debug` (or
`LEOWENYA_LOG=leowenya_loader=trace,info` for one subsystem).

## 1. The title does not start

| Symptom | What to check |
| --- | --- |
| Launcher says the runtime is missing | **Runtimes → D3D12**, then **Repair**. The Agility DLLs must sit in `D3D12\` beside `leowenya.exe`. |
| "game folder" not found | The folder holding `game_scarlett_master.exe`; `LEOWENYA_GAME_DIR`, or the path argument to `run`. |
| Launcher window is blank | Install the **Edge WebView2 Evergreen Runtime**. |
| Starts, then exits with a log line | Read the last lines: a missing `nvngx_dlss.dll` or `sl.interposer.dll` means the launcher has not installed that runtime yet. |
| Immediate CUDA/GPU driver error | Update the GPU driver; **PC Setup** checks the version it considers safe. |

## 2. Device removed (`DXGI_ERROR_DEVICE_REMOVED`)

The line to look for starts:

```
host GPU device removed after N submissions sent ahead of M lists
```

and continues with whatever the runtime could say:

- `; no GPU diagnostics requested. Enable GPU crash details in Settings > Advanced to collect DRED data.`
  — DRED was off, so nothing more is known. Set `LEOWENYA_D3D12_DRED=1` (or the
  launcher's **GPU crash details** switch) before the next run.
- `; no page fault recorded` — the card was reset without a faulting access,
  which usually means driver or power, not a bad command.
- `; page fault at GPU address 0x…` followed by `; allocations it lies in: …` and
  `; recently freed allocations it lay in: …` — a real bad access; the named
  allocations and the `; breadcrumbs (commands done/recorded): …` list are what a
  bug report needs.
- `; breadcrumbs` missing with a `no breadcrumbs (…)` reason means the runtime could
  not produce them on this driver.

`LEOWENYA_D3D12_DEBUG=1` turns on the debug layer instead: it prints the exact
API misuse (state mismatches, descriptor aliasing, invalid barriers) but the run
becomes very slow and the log can reach hundreds of megabytes. Use it for one
short run, keep the first occurrence of each message id, then delete the log.

## 3. Stutter, low frame rate, wrong resolution

- Press **F9** for the game's real render and output size, and **F10 → Picture**
  for the settings the title is actually using. `panel_scale` resizes the F9
  panel.
- Choosing an upscaler does nothing when the card lacks it: check **Runtimes**
  and the log line naming the upscaler that was loaded.
- A long first launch is cache cooking, not a hang (see
  [setup-and-quickstart.md](setup-and-quickstart.md#5-what-the-first-launch-does)).
- `LEOWENYA_CARD_TIMES=1` prints per-frame zone timings, which is how the README
  numbers were measured.

## 4. The cache

`cache\` can always be deleted: it holds pipeline and shader caches and is
rebuilt on the next launch. Delete it when

- a shader or pipeline error repeats after an update,
- the title crashes while compiling pipelines,
- you changed `LEOWENYA_SHADER_OPT`, the `shaders\` folder or anything under
  `crates/leowenya-shader/` in a source build — those all invalidate the cache by
  design, and a stale cache is the usual cause of a "new" shader crash.

Do not delete `data\`: that is saves, `settings.ini` and `bindings.ini`.

## 5. Controllers and mouse

- A PlayStation pad that does nothing: install **SDL3** under **Runtimes**, then
  **Settings → Controls → DualSense Controller → PlayStation input = SDL** and
  restart the game.
- Remapping software (DS4Windows and friends) can look like a duplicate
  controller, which delays PlayStation input by about a frame. Close it or set
  the pad's input mode to **Native**.
- A mouse pointer that stays visible while a pad drives the game:
  `LEOWENYA_HIDE_PAD_CURSOR=1`.
- Keys and pad mapping: edit `bindings.ini` in `data\` while the game runs; it
  reloads saved changes.

## 6. Settings that seem to do nothing

Every key in `settings.ini` has the value domain listed in
[environment-variables.md](environment-variables.md#5-settingsini). A value
outside that domain is ignored rather than guessed. An environment variable
beats the file, so a stale `$env:LEOWENYA_*` in the shell that starts the game
can quietly override what you set in the launcher — `leowenya.exe config` and
**F10** show the effective values.

## 7. What a useful report contains

- `leowenya.exe` version/commit and whether the launcher or a shell started it.
- GPU, driver version, Windows build, CPU, RAM, and free space on the cache
  drive.
- Series S or Series X profile, upscaler and frame-generation choices.
- The full log around the failure, and the `settings.ini` in effect.
- Every `LEOWENYA_*` variable set in that shell, plus native mods in `mods\`.
