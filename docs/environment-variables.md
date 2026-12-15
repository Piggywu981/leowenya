# Environment variables, `settings.ini` and the command line

Everything on this page was checked against the v0.7.5 base (`leowenya.exe`) on
the machine that runs the title. Names that the launcher writes itself are
marked **launcher**, names a person normally sets by hand are marked **manual**.

Set a variable for the current PowerShell session before starting either the
launcher or `leowenya.exe`:

```powershell
$env:LEOWENYA_LOG = 'leowenya_loader=trace,info'
$env:LEOWENYA_RESOLUTION = '2560x1440'
.\leowenya.exe run 'F:\Games\Xbox Series Title\game_scarlett_master.exe' --execute --console series-x
```

A variable always wins over the same option in `settings.ini`, and the launcher
only fills in variables for the options it owns, so anything you set by hand
survives a launcher launch.

## 1. Paths

| Variable | Meaning |
| --- | --- |
| `LEOWENYA_GAME_DIR` **(manual)** | The title's folder: where `game_scarlett_master.exe` (or the folder the launcher calls *game folder*) lives. `run <EXE>` also takes the path directly, so this is only needed when something else looks the game up. |
| `LEOWENYA_CACHE_DIR` **(manual)** | Root for everything derived and rebuildable: pipeline caches, shader caches, cooked data. Default `%LOCALAPPDATA%\Leowenya\cache`, or `<exe>\cache` in a portable install. |
| `LEOWENYA_DATA_DIR` **(manual)** | Root for everything that must survive a cache delete: saves, `settings.ini`, `bindings.ini`. Default `%LOCALAPPDATA%\Leowenya\data`, or `<exe>\data` in a portable install. |

`.\leowenya.exe config` prints the three paths that are actually in effect —
always trust it over this table. A `data` or `cache` folder beside the
executable makes the install portable (see `crates/leowenya-core/src/config.rs`).
Neither directory may live inside the source checkout; the layer refuses a cache
root inside the repository.

## 2. Logging and diagnostics

| Variable | Meaning |
| --- | --- |
| `LEOWENYA_LOG` **(manual)** | Log filter, `tracing` syntax; falls back to `RUST_LOG`. Default `info` (a `--features diagnostics` build defaults to the layer's own debug). Example `LEOWENYA_LOG=leowenya_loader=trace,info`. |
| `LEOWENYA_D3D12_DEBUG=1` **(manual)** | Turns on the D3D12 debug layer. The debug layer makes the run **much** slower and can grow the log to hundreds of megabytes; use it for one short run, then delete the log. |
| `LEOWENYA_D3D12_DRED=1` **(manual)** | Turns on Device Removed Extended Data (breadcrumbs + page-fault data) so a device-removal line can name the GPU work that was in flight. Cheap enough to leave on while chasing a crash. |

## 3. Runtime components (upscalers and system DLLs)

The launcher's **Runtimes** page downloads and pins these; the variables exist so
a portable or scripted install can point somewhere else. All of them take a
folder, except `LEOWENYA_MFG_UNLOCKER`, which takes the DLL path.

| Variable | Meaning |
| --- | --- |
| `LEOWENYA_DLSS_PATH` **(launcher)** | Folder with `nvngx_dlss.dll` / `nvngx_dlssd.dll` (`dlss\`). |
| `LEOWENYA_STREAMLINE_DIR` **(launcher)** | Folder with the Streamline pair `sl.interposer.dll` + `sl.common.dll` and the DLSS-G/Reflex plugins (`streamline\`). |
| `LEOWENYA_LATEWARP_PATH` **(launcher)** | Folder with NVIDIA Latewarp (`latewarp\`). |
| `LEOWENYA_MFG_UNLOCKER` **(launcher)** | Full path to `MFGUnlocker.dll` (`mfg\MFGUnlocker.dll`), used for DLSS Frame Generation on cards that do not ship it. |
| `LEOWENYA_FSR_PATH` **(launcher)** | Folder with AMD's FidelityFX DLLs (`fsr\`). |
| `LEOWENYA_XESS_PATH` **(launcher)** | Folder with Intel's `libxess_fg.dll` and `libxell.dll` (`xess\`). |

## 4. Switches that change what the layer does

These are opt-in; leaving them unset keeps the default behaviour.

| Variable | Meaning |
| --- | --- |
| `LEOWENYA_MODS_DIR` **(manual)** | Extra folder of native mods (`.dll` / `.asi`), searched before `mods\` beside the executable. |
| `LEOWENYA_NO_MODS=1` **(manual)** | Skips native mod loading entirely (troubleshooting). |
| `LEOWENYA_ULTRAWIDE=1` **(launcher)** | Starts the built-in VI-Ultrawide fix. |
| `LEOWENYA_AMD_GLASS_PREPASS=0` **(manual)** | Radeon only: skips the car-glass pre-pass shader if the driver crashes while preparing it. |
| `LEOWENYA_HIDE_PAD_CURSOR=1` **(manual)** | Hides the mouse pointer while a gamepad drives the game. |
| `LEOWENYA_RT=off` **(manual)** | Turns hardware ray tracing off, using the layer's own inputs for the ray queries it can answer itself. |
| `LEOWENYA_BVH_FENCES` **(manual)** | Extra synchronisation around BVH builds; slow, for chasing ray-tracing crashes only. |
| `LEOWENYA_ALIAS_SHARE=1` / `=0` **(manual)** | Forces the aliased-memory sharing decision for this run regardless of what the card reports. |
| `LEOWENYA_HOST_FLOAT=1` **(manual)** | Uses NVIDIA's direct float instruction forms when lowering (FMax/FMin, `med3`-style clamp, legacy multiply). |
| `LEOWENYA_SHADER_OPT` **(manual)** | Bit mask of shader optimisation passes; `--help`-visible default is the full set. Touching it invalidates the shader cache. |
| `LEOWENYA_SHADER_REPLACE=<folder>` **(manual)** | Folder of replacement DXIL instead of the one beside the executable. |
| `LEOWENYA_SUBRENDER_WORKERS=<6..8>` **(manual)** | Number of threads the layer uses for its own sub-render passes; 5 leaves the title as it is. |
| `LEOWENYA_KEPT_MIPS_MB=<n>` **(manual)** | Override for the kept-mip budget, in MiB. |
| `LEOWENYA_MIP_BIAS=<x>` **(manual)** | Opt-in texture LOD bias added to the title's samplers. |
| `LEOWENYA_CAPTURE=<folder>` **(manual)** | Writes a frame capture for every power-of-two frame into that folder. Large. |
| `LEOWENYA_CARD_TIMES=1` **(manual)** | Prints per-frame GPU zone timings as sums, grouped by what ran. Used for the numbers in the README. |
| `LEOWENYA_VSYNC=1` **(manual)** | Requests explicit VSync instead of the display mode's own interval. |
| `LEOWENYA_MOUSE_RAW_THREAD` **(manual)** | Raw-mouse thread tuning for the KBM path; see `crates/leowenya-hle/src/mouselook.rs`. |
| `LEOWENYA_WEATHER_FIX=1` **(launcher)** | Installs the weather fixes (off by default). |
| `LEOWENYA_DXIL` **(manual)** | Validates emitted DXIL with `dxil.dll` when running `translate`; development only. |

## 5. `settings.ini`

The launcher writes the keys below into `settings.ini` in the data folder; the
in-game **F10** menu writes the same keys. Every key can be overridden for one
run by its variable.

| Key | Variable | Values (default first) |
| --- | --- | --- |
| `resolution` | `LEOWENYA_RESOLUTION` | the title's saved size | any `WIDTHxHEIGHT` the launcher or F10 offers (`3840x2160`, `3440x1440`, `2560x1440`, `1920x1080`, `1280x720`, …) |
| `display_mode` | `LEOWENYA_DISPLAY_MODE` | `borderless` | `windowed` |
| `hdr` | `LEOWENYA_HDR` | `off` | `on` |
| `frame_rate` | `LEOWENYA_FRAME_RATE` | the title's value | `20`, `30`, `40`, `60` |
| `upscaler` | `LEOWENYA_UPSCALER` | `DLSS where the card has it, else FSR` | `off`, `dlss`, `fsr`, `xess` |
| `upscaler_mode` | `LEOWENYA_UPSCALER_SCALE` | `performance` | `native`, `ultra quality`, `quality`, `balanced`, `ultra performance` |
| `upscaler_sharpening` | `LEOWENYA_SHARPENING` | `0.2` | `off` … `1` |
| `upscaler_sharpener` | `LEOWENYA_SHARPENER` | `rcas` | `cas` |
| `ray_reconstruction` | `LEOWENYA_RR` | `off` | `on` |
| `frame_generation` | `LEOWENYA_FRAME_GENERATION` | `off` | `2x`, `3x`, `4x` |
| `frame_generator` | `LEOWENYA_FRAME_GENERATOR` | `DLSS where the card has it, else FSR` | `dlss`, `fsr`, `xess` |
| `reflex` | `LEOWENYA_REFLEX` | `on` | `off`, `boost` |
| `frame_warp` | — | `off` | `on` |
| `texture_detail` | `LEOWENYA_TEXTURE_DETAIL` | `full` | `1 level down`, `2 levels down` |
| `depth_of_field` | `LEOWENYA_DEPTH_OF_FIELD` | `on` | `off` |
| `vignette` | `LEOWENYA_VIGNETTE` | `on` | `off` |
| `aim_vignette` | `LEOWENYA_AIM_VIGNETTE` | `on` | `off` |
| `dark_edges` | `LEOWENYA_DARK_EDGES` | `on` | `off` |
| `heat_haze` | `LEOWENYA_HEAT_HAZE` | `on` | `off` |
| `first_person` | `LEOWENYA_FIRST_PERSON` | `off` | `on` |
| `first_person_fov` | — | `game` | `70`…`120` |
| `draw_scale` | `LEOWENYA_DRAW_SCALE` | `100%` | `50%`…`100%` |
| `crowd_density` | `LEOWENYA_CROWD_DENSITY` | `100%` | `50%`…`100%` |
| `traffic_density` | `LEOWENYA_TRAFFIC_DENSITY` | `100%` | `50%`…`100%` |
| `panel_scale` | `LEOWENYA_PANEL_SCALE` | `100%` | `75%`…`200%` |
| `scaling_mode` | — | `1/1` | `1/2`, `2/3`, `3/4`, `4/5`, `5/6`, `7/8`, `9/10`, `11/12`, `14/15`, `29/30` |
| `taa` | — | `0` | `1`, `2` |
| `motion_blur` | — | the title's value | `off`, `on` |
| `motion_blur_limit` | — | the title's value | `4`, `8`, `12`, `16`, `24`, `32` |
| `motion_blur_scale` | — | the title's value | `0.25`, `0.5`, `0.75`, `1`, `1.5`, `2` |
| `gamma` | — | the title's value | `0`…`30` |
| `sync_interval` | — | `1` | `2`, `3`, `4` |

Keys marked — have no environment override on this base.

## 6. Command line

```
leowenya inspect <EXE> …
leowenya census <EXE> …
leowenya lib-exports <EXE> …
leowenya shader-info [PATHS]…
leowenya translate [PATHS]… [--validate] [--pipelines] [--list] [--jobs <N>]
leowenya prepare-shaders [PATHS]… [--pipelines] [--prepare-mode <fast|balanced|full>] [--jobs <N>]
leowenya run <EXE> [--unimplemented <trap|zero>] [--strict] [--execute]
                  [--console <series-x|series-s>] [--stream-budget <MB>] [--card-budget <MB>]
                  [-- <TITLE ARGS>…]
leowenya config
leowenya nvprofile            (alias: nv-profile)
```

- `run --execute` actually starts the title; without it the layer only loads and
  reports. `--console series-s` picks the Series S profile, `series-x` the
  Series X one (the default).
- `prepare-shaders` is the offline prewarm: `--prepare-mode fast` touches only
  what the next launch needs, `full` warms everything.
- `nvprofile` writes the NVIDIA profile the launcher's **PC Setup** page asks
  for. It exits 0 when the profile is set, 2 when it needs an administrator
  prompt, 1 when it failed for another reason — the launcher maps those to
  *done* / *needs admin* / *warning*.
- `config` prints the paths from section 1.

## 7. Everything else

The layer reads over a hundred more `LEOWENYA_*` names that are internal
tuning knobs rather than user options (frame pacing, capture, streaming
budgets, shader-compiler experiments; the v0.7.5 sync alone added roughly
120, including the `LEOWENYA_FRAME_WARP_*`, `LEOWENYA_PROMOTE_*` sidecar,
`LEOWENYA_SUBRENDER_*`/`LEOWENYA_LIGHTING_*` scheduling and
`LEOWENYA_REPLAY_*` diagnostic families — all default to the behaviour the
layer ships with). List them on your own tree instead of trusting a
hand-written table:

```powershell
rg -o 'LEOWENYA_[A-Z0-9_]+' -N --no-filename crates apps | Sort-Object -Unique
```

Each hit's doc comment is the reference: `crates/leowenya-gpu/src/<file>.rs`.
