# FAQ

**Where are my saves?**
`%LOCALAPPDATA%\Leowenya\data` unless a `data` folder sits beside `leowenya.exe`
(portable install). `leowenya.exe config` prints the exact path. Saves survive a
cache delete; deleting `data` deletes your saves.

**Can I delete the cache?**
Yes. `cache` holds pipeline and shader caches only, and the next launch rebuilds
them (slowly). See
[troubleshooting-and-crashes.md](troubleshooting-and-crashes.md#4-the-cache).

**Why is the first launch so slow?**
It cooks the console-form data and fills the pipeline cache. Later launches are
much shorter. `leowenya.exe prepare-shaders --prepare-mode fast` does the same
work ahead of time.

**Which preset should I pick?**
Series S on 8 GB cards, Series X on 11 GB and up. **PC Setup** suggests one from
your VRAM; the launcher shows the expected render size beside each upscaler
mode.

**Does frame generation work on an RTX 30-series card?**
Yes, through the bundled MFG-Unlocker plus Streamline: `frame_generator = dlss`
and `frame_generation = 2x`. XeSS frame generation needs **Intel XeSS** from
**Runtimes**; FSR frame generation needs **FidelityFX**.

**Does it self-update?**
No. The update path is disabled in this build; replace the files yourself and
keep `data`. See [releases.md](releases.md).

**Where is the log?**
Logs go to stderr. A launcher launch writes the launcher's log file; for a
command-line launch, redirect stderr (`2> run.log`). Raise the level with
`LEOWENYA_LOG=debug`.

**Is AMD supported?**
RDNA 2 and newer is experimental: start with FSR, leave the NVIDIA features
off. On RX 6000/7000 the launcher enables the car-glass pre-pass shader; if the
driver crashes while preparing it, set `LEOWENYA_AMD_GLASS_PREPASS=0`.

**My GPU has no mesh shaders — why are objects missing?**
The layer relies on mesh shaders for some geometry paths. Missing objects on
such a GPU is expected rather than a setting problem.

**Can I run it from a portable folder?**
Yes: put `data` and `cache` beside `leowenya.exe`, or set
`LEOWENYA_DATA_DIR` / `LEOWENYA_CACHE_DIR`. Neither may point inside the source
checkout.

**Where do native mods go?**
`mods\` beside `leowenya.exe`, or a folder named by `LEOWENYA_MODS_DIR`;
`LEOWENYA_NO_MODS=1` disables them for one run.

**How do I install the Kerosene trainer menu?**
Run `.\scripts\get-kerosene.ps1`: it downloads the pinned official release,
verifies its SHA-256 and installs the loader beside `leowenya.exe` plus
`mods\ViceHook.dll`, `mods\Kerosene.asi` and its data folder. Press **F7** in
game for the menu (Kerosene auto-detects the host flavour and falls back to the
VIctory key map against the renamed executable; remap under Settings → Hotkeys
if you want F4). Kerosene is a third-party plugin — nothing of it is committed
to this repository. See [mods-and-plugins.md](mods-and-plugins.md).

**Does it upload anything?**
No telemetry. The launcher only downloads the runtimes you ask it to install,
from the official upstream sources, and verifies their pinned digests.
