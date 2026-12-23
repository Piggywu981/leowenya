# Setup and quick start

This page is the short path from "I have a copy of the title" to "the launcher
starts it". The upstream README has the long version with the benchmark numbers;
this page only says what to do, in order, on the base this fork actually ships
(Vodka v0.9.1, `b97d1a94`).

## 1. What you need

- **Windows 10/11 x64** on an **x86-64-v3** CPU (AVX2).
- A **Direct3D 12** GPU and driver with enhanced barriers, Shader Model 6.6,
  Resource Binding Tier 3 and 32-lane waves. Hardware ray tracing needs DXR.
  NVIDIA RTX is the tested configuration; RDNA 2 and newer is experimental —
  start with FSR and leave the NVIDIA features off. GPUs without mesh shaders
  can show missing objects.
- The **D3D12 Agility runtime** beside the executable (the launcher's
  **Runtimes** page installs it, pinned by SHA-256).
- Your own copy of the title. Nothing in this repository, and nothing in a
  release ZIP, is a game file.
- Free space: the cache grows to several gigabytes on first launch (pipeline
  and shader caches), and the launcher refuses to install runtimes when the
  target drive is nearly full.

## 2. Folder layout

Two supported layouts; both work, pick one and stay in it.

```
D:\Games\Leowenya\                 (portable: everything beside the exe)
├── leowenya.exe
├── leowenya-launcher.exe
├── D3D12\                         Agility runtime
├── dlss\ streamline\ fsr\ xess\ mfg\ latewarp\
├── shaders\                       replacement DXIL
├── data\                          saves, settings.ini, bindings.ini
└── cache\                         pipeline + shader caches (safe to delete)
```

```
%LOCALAPPDATA%\Leowenya\           (per-user: the default)
├── data\                          saves, settings.ini, bindings.ini
└── cache\                         pipeline + shader caches (safe to delete)
```

The per-user layout is the default. A `data` or `cache` folder beside
`leowenya.exe` switches that half to portable, and the launcher notices on its
first run. `leowenya.exe config` always prints the truth; `LEOWENYA_DATA_DIR`
and `LEOWENYA_CACHE_DIR` override both. See
[environment-variables.md](environment-variables.md) for the full table.

Keep the launcher beside `leowenya.exe`. It also works from another folder, but
then you have to point it at the executable once.

## 3. First run with the launcher

1. Start `leowenya-launcher.exe`. If Windows complains about a missing **Edge
   WebView2 Runtime**, install the Evergreen Runtime and reopen it — the
   command-line path works without WebView2.
2. **Play** page: choose the game folder (the one with
   `game_scarlett_master.exe`), then choose `leowenya.exe` if the launcher did
   not find it.
3. **Runtimes** page: install **D3D12** (required), then **DLSS**,
   **Streamline**, **MFG-Unlocker**, **FidelityFX** and **XeSS** for the
   upscalers you intend to use. The launcher downloads from the official
   upstream sources, verifies pinned SHA-256 digests and keeps the licence text
   beside the DLLs. **Repair** re-checks the files, **Browse** points at a
   folder you already have.
4. **PC Setup** page: **Apply all recommended**. It fixes pagefile, the NVIDIA
   shader-cache profile, which GPU runs the executable, hardware-accelerated GPU
   scheduling, and it picks a graphics preset for your card's VRAM. The pagefile
   and GPU-scheduling fixes ask for administrator approval and a restart.
5. **Graphics**: pick the **Series S** preset on 8 GB cards, **Series X** on
   11 GB and up, then choose an upscaler. Press **Play**.

Portable settings: the Portable ZIP already contains `Leowenya-portable.txt`
beside `Leowenya-launcher.exe`; in a Setup install you can create the empty
file yourself if you want the launcher's own configuration next to it
instead of in `%APPDATA%`.

## 4. First run without the launcher

```powershell
.\scripts\get-runtimes.ps1 -Components D3D12,DLSS,Streamline,MFG,FSR
$env:LEOWENYA_DLSS_PATH     = Join-Path $PWD 'dlss'
$env:LEOWENYA_STREAMLINE_DIR = Join-Path $PWD 'streamline'
$env:LEOWENYA_MFG_UNLOCKER   = Join-Path $PWD 'mfg\MFGUnlocker.dll'
$env:LEOWENYA_FSR_PATH       = Join-Path $PWD 'fsr'
$env:LEOWENYA_RESOLUTION     = '1920x1080'
$env:LEOWENYA_FRAME_RATE     = '60'
.\leowenya.exe run 'F:\Games\Xbox Series Title\game_scarlett_master.exe' --execute --console series-s
```

`--console series-s` picks the Series S profile, `series-x` the Series X one
(default). Drop `--execute` to load the title without starting it. Offline
prewarm, if you want the first launch to be short:

```powershell
.\leowenya.exe prepare-shaders --prepare-mode fast --jobs 8
```

## 5. What the first launch does

The first launch cooks what the title ships in console form and fills the
pipeline caches; expect a long, CPU-bound first run and much shorter later ones.
The cache is disposable: deleting `cache\` costs you that first run again, and
nothing else. Do not delete `data\` — that is your saves and settings.

## 6. Updating

This build does not self-update: the launcher's update path is disabled, so
nothing is downloaded behind your back. To move to a newer build, replace
`leowenya.exe`, the launcher and the `shaders\` folder, and keep `data\` and
`cache\` (a new `leowenya.exe` invalidates the shader cache by itself).

## 7. Building from source

```powershell
cargo build --release -p leowenya            # the runtime
cargo build --release --manifest-path launcher\src-tauri\Cargo.toml
cargo xtask policy                          # asset-policy gate
cargo test --workspace                      # several minutes
cargo check --workspace --features diagnostics
.\scripts\get-runtimes.ps1 -Components D3D12,DLSS,Streamline,MFG,FSR
.\scripts\build-release.ps1                 # portable ZIP + installer into dist\
```

`scripts\check.ps1` runs the same gates in one go. Keep `data\` and `cache\`
outside the checkout; the layer refuses a cache root inside it.
