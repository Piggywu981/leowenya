# CLI Commands & Environment Variables Reference

---

## 1. CLI Subcommands (`larp.exe`)

| Command | Description |
|---|---|
| `larp.exe run "<game_exe>" --execute [--console series-x\|series-s] [--stream-budget <MB>]` | Runs the title (normally invoked via `series-s.cmd` / `series-x.cmd`). |
| `larp.exe nv-profile` | Shows the current NVIDIA driver shader heap (`0x001ABC0F`) setting for `larp.exe` (no Admin needed). |
| `larp.exe nv-profile --mb 2048` *(or `1024`)* | Creates/updates the `"Larp (shader heap)"` NVIDIA driver profile (run from **Administrator** PowerShell/CMD). |
| `larp.exe nv-profile --remove` | Removes the `"Larp (shader heap)"` NVIDIA profile (requires Administrator). |
| `larp.exe zip-logs` | Bundles `logs/*.log`, `options.ini`, `controls.ini`, `crashes.log`, and `settings.ini` into `Larp\logs\larp-logs-<timestamp>.zip` with your Windows username stripped out. |
| `larp.exe config` | Displays active `LARP_GAME_DIR`, `LARP_CACHE_DIR`, and `LARP_DATA_DIR` paths. |

---

## 2. Environment Variables (`LARP_*`)

Set these in `Larp\bin\launch.ps1` (or in your shell before running `larp.exe run`):

### Input, Mouse & DualSense
| Variable | Values | Default | Description |
|---|---|---|---|
| `LARP_CONTROLS` | `auto`, `mnk`, `pad` | `auto` | `mnk` forces PC Mouse & Keyboard mode; `pad` disables Raw Input mouse capture; `auto` uses KB+M until a gamepad is used. |
| `LARP_MOUSE_SENS` | float (e.g. `1.0`, `1.5`) | `1.0` | Mouse look sensitivity multiplier (can also be set in `controls.ini`). |
| `LARP_MOUSE_INVERT_Y` | `0`, `1` | `0` | Inverts vertical mouse look when `1`. |
| `LARP_WHEEL_SCROLL_INVERT` | `0`, `1` | `0` | Inverts scroll-wheel weapon/radio cycling direction. |
| `LARP_VEHICLE_AUTO_CENTER` | `0`, `1` | `1` | Set `0` to keep the vehicle camera where you left it (no auto-center; build 1.0.2.1). Also `vehicle_auto_center` in `controls.ini`. |
| `LARP_KEYBOARD_DRIVING` | `0`, `1` | `0` | Set `1` for keyboard driving: at the wheel W / S are gas / brake, Shift / Ctrl lean, right / left mouse buttons are LB / RB (build 1.0.2.1). Also `keyboard_driving` in `controls.ini`. |
| `LARP_PROMPTS` | `auto`, `playstation`, `keys`, `xbox` | `auto` | In-game button icon style, chosen once at start. `auto` = key caps with `LARP_CONTROLS=mnk` or when no controller is connected, PlayStation symbols if a DualSense/DS4 is connected, otherwise Xbox; `keys` = PC keyboard key caps. |
| `LARP_DS_TRIGGERS` | `0`, `1`, `2`, `3` | on when a PlayStation pad is connected | The title's PS5 effects on a DualSense over USB & Bluetooth: adaptive triggers (L2/R2), light bar colours, the R2 vehicle notch and the PS5 rumble curve. `0` turns them off; `2` = fixed strong resistance on both triggers (a test that the pad takes trigger reports); `3` = the PS5 build's brake / rifle presets. |
| `LARP_DS_HAPTICS` | `0`, `1` | on when a PlayStation pad is connected | The PS5 build's haptic sounds on the DualSense's actuators. Needs the pad on **USB** (it plays on the pad's 4-channel USB audio device); `0` turns it off. |
| `LARP_HAPTICS_GAIN_DB` | dB (e.g. `8`, `14`) | `8` | Haptics gain. |
| `LARP_HAPTICS_LOG` / `LARP_PAD_EFFECTS_LOG` | `1` | off | Log the haptics group's levels / the R2 vehicle notch, for bug reports. |
| `LARP_DS_TRIGGER_RUMBLE` | `wall` | vibration | How Xbox-style trigger rumble levels are played on a DualSense: a rigid wall instead of a trigger vibration. |
| `LARP_DUALSENSE` | `0`, `1` | auto | `0` reads no PlayStation pad over HID (SDL reads it instead, without the PS5 effects). With a PlayStation pad connected at start, pads otherwise come from XInput and HID rather than SDL. |
| `LARP_DS_LIGHTBAR` | `RRGGBB` hex or `off` | blue | Custom DualSense LED lightbar color (e.g. `FF0080`) or `off`. |

### Display, HDR, Upscaling & Frame Generation
| Variable | Values | Default | Description |
|---|---|---|---|
| `LARP_RESOLUTION` | `<WxH>` | title default | Selects the output at startup. On retail build 1.0.2.1, `3440x1440` enables native ultrawide output. `LARP_NATIVE_OUTPUT` and `LARP_NATIVE_SIZE` take precedence, in that order. |
| `LARP_DISPLAY_MODE` | `windowed`, `borderless`, `fullscreen` | `windowed` | Automatically enters Borderless or Exclusive Fullscreen at startup. |
| `LARP_DISPLAY_REFRESH` | `<Hz>` (`24..500`) | desktop | Target refresh rate when `LARP_DISPLAY_MODE=fullscreen`. |
| `LARP_DARK_TITLE` | `auto`, `1`, `0` | `auto` | Applies Windows 10/11 dark title bar (`auto` follows system theme). |
| `LARP_SKIP_INTRO` | `0`, `1` | `0` | Skips the intro movie at start (the 3840x2160, 450-frame first movie), straight to the menu. No later movie is skipped. |
| `LARP_SKIP_BINK` | `0`, `1`, `all` | `0` | Skips Bink movies: `1` those that play once (logos, intros), `all` the looping ones too (menu backgrounds, which then stay dark). Movies looked up by `GetProcAddress` are not wrapped. |
| `LARP_EXPOSURE` | `-2.0` .. `+2.0` | `0.0` | Live brightness offset in EV (also adjustable live in the `F10` menu). |
| `LARP_HDR` | `0`, `1` | `0` | Enables native HDR10 (`DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020`) when Windows HDR is on. |
| `LARP_HDR_MAX_NITS` | `200..10000` | EDID | Overrides display peak luminance reported to the title in HDR10 mode. |
| `LARP_HDR_PAPER_WHITE` | `80..500` | `150` | SDR HUD / UI brightness in nits when `LARP_HDR=1`. |
| `LARP_MFG_UNLOCKER` | `0`, `1` | `0` | Loads `winmm.dll` from `mfg\` before D3D12/NGX init to unlock DLSS Frame Gen on RTX 30-series GPUs. |
| `LARP_MFG_UNLOCKER_DLL` | `<path>` | unset | Explicit path to MFGUnlocker `winmm.dll`. |
| `LARP_CVV` | `0`, `1`, `off`, `on` | `0` (`off`) | Opt-in NVIDIA NVAPI CPU-Visible VRAM (CVV) for NVIDIA GPUs with Resizable BAR / expanded BAR1 (> 256 MiB) when D3D12 `GPU_UPLOAD` is unavailable (e.g. RTX 20 Turing or Windows 10 / pre-24H2 RTX 30/40/50; also toggleable in `F10` -> `nvapi_cvv`, applies on next start). |
| `LARP_FG_HUDLESS` | `0`, `off`, `false`, `no` to disable | on | Frame generation excludes the title's interface (DLSS-G `HUDLess` / FSR `HUDLessColor`) by capturing the frame before the UI composite. Set to `0` only if that capture misbehaves; frame generation then works as before it existed. |
| `LARP_FG_PACE_MADE` | `0` to disable | on | Frame generation paces the shown frames from when the GPU has made the first generated one, not from the title's present. Before, the generated frame reached the screen a generation's GPU time late while the title's own frame kept its slot, so the gaps alternated short and long (judder at an even frame count). `0` restores the old timing. |
| `LEOWENYA_PLANE_COMPOSITE` | `0`, `1` | `1` | Fuses the scaled video plane and a single premultiplied UI overlay into one draw when both use the same viewport and the backbuffer uses a supported UNORM format. `0` restores separate draws. |
| `LARP_UPSCALER` | `off`, `dlss`, `fsr`, `dittosr`, `dlss-rr` | default (DLSS if ready, else FSR) | Upscaler selection (also in `F10`). `dlss-rr` enables **DLSS Ray Reconstruction** (`nvngx_dlssd.dll`, G-buffer guide decode & camera matrices, falling back to DLSS Super Resolution when a frame lacks guides/camera). |
| `LARP_DLSS_RR_PRESET` | `default`, `d`, `e`, `f` | `default` | Ray Reconstruction preset (`NVSDK_NGX_RayReconstruction_Hint_Render_Preset`) when `LARP_UPSCALER=dlss-rr`. |
| `LARP_SHARPEN_MODE` | `nis`, `cas` | `nis` | Sharpener pass used on DLSS / DLSS-RR output (`NIS` or AMD `FidelityFX CAS`, same strength from `F10` / `LARP_SHARPENING`). |
| `LARP_LUMASHARPEN` | `0.0..3.0` | `0` (off) | Post-composite `LumaSharpen` pass on the tone-mapped picture (`LARP_LUMASHARPEN_CLAMP` sets edge clamp, default `0.035`). |
| `LARP_VIBRANCE` | `-1.0..1.0` | `0` (off) | Post-composite colour vibrance adjustment (`LARP_VIBRANCE_BALANCE=r,g,b`, default `1,1,1`). |
| `LARP_NO_VIGNETTE` | `0`, `1` | `0` | Leaves out the vignette multiply on `PS_Composite` shader variants when `1`. |
| `LARP_FG_BACKEND` | `ngx`, `streamline` | `ngx` | Backend of DLSS frame generation. `ngx` is larp's own path (Windows and Wine alike). `streamline` is opt-in: NVIDIA Streamline (`sl.interposer.dll` + `sl.dlss_g`/`sl.reflex`/`sl.pcl`/`sl.common`, `nvngx_dlssg.dll`) is loaded before the device, the direct queue and swap chain are made through its proxies, and DLSS-G generates and paces frames at each present; Reflex then goes through Streamline. Without it, nothing of Streamline is loaded. Anything missing: a warning and the plain present. |
| `LARP_STREAMLINE_DIR` | `<path>` | first holding `sl.interposer.dll` of `<exe>\streamline`, `<exe>\dlss`, `LARP_DLSS_PATH` | Streamline's folder (`LARP_FG_BACKEND=streamline` only). |
| `LARP_STREAMLINE_VERIFY` | `0` to skip | on | Authenticode signature check of `sl.interposer.dll` before it is loaded (`LARP_FG_BACKEND=streamline` only). |
| `LARP_STREAMLINE_LOG` | `<folder>` | unset | Streamline's own verbose log in that folder (`LARP_FG_BACKEND=streamline` only). |
| `LARP_SL_BUFFERS` | `2..8` | `4` | Back buffers of the swap chain while Streamline owns it (`LARP_FG_BACKEND=streamline` only). |
| `LARP_DITTOSR_PATH` | `<folder>` | `dittosr\` beside `larp.exe` | Folder holding DittoSR's `amd_fidelityfx_dx12.dll` (and its `dittosr.ini`): the upscaler `dittosr` and the frame generator `ditto` in the `F10` menu. DittoSR's frame generation is given the frame without the interface and the interface is put back over its frames unmoved (off with `LARP_FG_HUDLESS=0`). |
| `LARP_MOUSE_CAMERA` | `direct`, `stick` (`0`) | direct on the known build | Direct raw mouse camera look when using keyboard and mouse. The weapon wheel and the right-stick modifier still use analog input. Override the file's `native_aim` setting here. `LARP_MOUSE_CAMERA_SENS` overrides `aim_sensitivity` (default `0.0015` radians per count before the sensitivity multiplier). |
| `LARP_MAP_MOUSE` | `0` to disable | on (mouse & keyboard) | Mouse on the world map: click = waypoint, drag = pan, wheel = zoom, right click = back. |
| `LARP_FIRST_PERSON` | `0`, `1` | `0` | The title's own first-person view (also the `F10` `first_person` row and `F7` in game). Game build 1.0.2.1 only. |

### Mods, AMD Workarounds, Performance & Diagnostics
| Variable | Values | Default | Description |
|---|---|---|---|
| `LARP_NO_MODS` | `0`, `1` | `0` | Skips loading `.dll`/`.asi` files from `mods\` when `1`. |
| `LARP_DENORMALS` | `keep` | flushed | The game's threads (and the XMA decoder) run with denormal floats flushed to zero (MXCSR FTZ/DAZ), as on the console. Without it the game's audio decays into denormals that are 10–100× slower to compute: CPU time climbs over a session and after 20–30 minutes the sound crackles. `keep` turns it off (for comparison only). |
| `LARP_HOST_NAME` | `<file name>` (e.g. `host.exe`) | unset | From the start of `run --execute` until the mods are loaded (a `winmm.dll` proxy beside `larp.exe`, MFG Unlocker, `mods\`; a library loaded early, such as NVIDIA's, can pull the proxy in on its own), the process' main module goes by this file name, in the same folder, for mods that only start in a host program they know (`GetModuleFileNameW(NULL)` in their `DllMain`). Put back right after, so larp's own path is unchanged. `winmm.dll` is delay-loaded, so a proxy beside `larp.exe` is loaded by full path at that point instead of at process start; the log and the run summary name the `winmm.dll` in use. |
| `LARP_AGILITY` | `0` | unset (Agility SDK 1.620 from `bin\D3D12\`) | `0` runs on Windows' own D3D12 runtime instead of the bundled Agility SDK; buffer views then fall back to by-element. Without a `bin\D3D12\D3D12Core.dll`, or with one of another version, larp also asks Windows for that runtime or version. For bisecting `0x887A0005`. |
| `LARP_TRAINER` | `0`, `1` | `0` | Maps Z-ROX shared controller-hold page at `0x5A52_4F58_0000`. |
| `LARP_AMD_GLASS_PREPASS` | `0`, `1` | `0` | Keeps breakable-glass shader `cad3ecfdcdcf2a7d` on AMD GPUs when `1` (skipped by default on AMD to prevent `amdxc64` crash). |
| `LARP_LEAVE_OUT` | `<hash1>,<hash2>` | unset | Comma-separated 16-hex-char shader hashes whose pipelines should be skipped. |
| `LARP_PRELOAD_THREADS` | `low`, `medium`, `high`, `max`, `<1..32>` | `high` (75%; capped at 6 on AMD) | Worker thread count for background shader/pipeline compilation. |
| `LARP_COMPILER_GUARD` | `0` | on | A crash of the driver's shader compiler on a pipeline worker (an access of the first pages, `amdxc64.dll`, #208) is caught: the worker is replaced, the pipeline is left out and listed in `warm-bad.txt` beside the pipeline blobs, and the next runs pass over it until the translator, the build or the driver changes. |
| `LARP_WARM_BAD` | `0` | on | `0` leaves `warm-bad.txt` unread: pipelines the driver's compiler crashed on are tried again. |
| `LARP_PRELOAD` | `0`, `1` | `0` | Pipeline preload run: makes the pipelines earlier runs listed, saves the list and blobs, then exits before any input, so the next start's menu hold is short. `LARP_PRELOAD_FLUSH_S` (default `10`) is the wait for the blob writer before exiting. |
| `LARP_WORKER_STACK_MB` | `0`, `<1..1024>` | `64` under Wine, Rust default elsewhere | Stack size of the pipeline worker threads. Under Wine, vkd3d-proton's DXIL to SPIR-V translation can recurse past the 2 MiB default. Reserved, not committed. `0` = Rust default (2 MiB). |
| `LARP_GUARD_HOT` | `<ms>`, `0` | `20` under Wine, `0` elsewhere | A guarded memory block the title writes again within this time of its guarding stays unguarded that long and is re-copied at each refresh instead. Fewer write faults and protection changes, which are far more costly under Wine. `0` = off. |
| `LARP_WINE_NO_SPARSE` | `0`, `1` | `1` under Wine, `0` elsewhere | No reserved (tiled) buffers: ray tracing structure memory, the positions pool and streamed geometry buffers are made whole. Works around an NVIDIA driver GPU VA mapping failure under Proton + vkd3d-proton (`intermapRegisterDmaMapping: Failed to insert new mapping node`) that took the whole PC down. `0` = keep reserved buffers. |
| `LARP_PIPELINE_WAIT_MS` | `<ms>` (e.g. `8`) | `0` (off) | Opt-in per-frame wait budget (ms) for non-lasting graphics pipelines to eliminate shader-compilation hitches while driving. |
| `LARP_VIEW_SHAPES` | `report`, `1` | unset (off) | Reports permanent shape counts and eligible transient views (`report`); `1` reuses generation-checked slots for transient placed buffer views. Use the `placed-view shapes` log line to compare long sessions. `expired` should stay zero. |
| `LARP_SKIP_STATIC_SAMPLER_PSO_BLOBS` | `1` | unset (off) | Windows NVIDIA workaround for square shadows that return after restarting the game. Recreates compute pipelines with static samplers without reading or writing their PSO blobs. Other pipeline blobs and translated shaders are still cached. Startup can take several extra minutes. |
| `LEOWENYA_MEMORY_EXPERIMENT` | `1` | unset (off) | Experimental idle cleanup for cache-only pipelines, shaders and unused read-only placed textures that can be rebuilt. Compare a long session with and without this switch using the same save, route and settings. Recreating an evicted pipeline or texture can add a first-use hitch. |
| `LARP_PIPELINE_DROP_GRACE_MS` | `<ms>` | `2500` | With `LARP_PIPELINE_WAIT_MS`: for this long after a pipeline's first dropped draw, its draws keep being dropped (the object appears a moment later) instead of the frame freezing until the driver has compiled it; after that they wait for it, so one-time draws are not lost (#335). `0` restores v1.1.6, where the second draw already waited the whole compile (0.2–2 s hitches while driving). |
| `LARP_LANGUAGE` | `auto`, `en`, `de`, `fr`, `es`, `pl`, `pt-BR`, `tr`, `zh-CN`, `zh-TW` | `auto` (OS UI) | UI/overlay/CLI language (also switchable live in the `F10` menu or via `--lang`). |
| `LARP_DSTORAGE_WORKERS` | `<1..64>` | logical cores | Worker thread count for DirectStorage decompression. |
| `LARP_DSTORAGE_STAGING_MB` | `<16..512>` | `32` | DirectStorage staging buffer size in MiB for fast NVMe drives. |
| `LARP_STACKS_AT_KILL` | `0`, `1` | `0` | `1` prints every thread's stack when the title's 30 s watchdog kills the run (write to address 0, `+0x23cf683`), to name what the frame loop was stuck in. |
| `LARP_TITLE_WATCHDOG` | `0` | unset (left alone) | `0` tells the title's 30 s watchdog to quit (1.0.2.1 only), so a long stall is not ended as a crash at `+0x23cf683`. A real hang then stays a hang. |
| `LARP_NO_ADVISOR` | `0`, `1` | `0` | Silences startup NVIDIA shader heap and XMP/EXPO RAM speed warnings. |
| `LARP_D3D12_DEBUG` | `0`, `1` | `0` | Enables the Windows D3D12 debug layer (requires Graphics Tools optional feature). |
| `LARP_D3D12_DRED` | set / unset | unset | Device-removed data: on a device removal the log names the command each list stopped at and the faulting GPU address. Small CPU cost. |
| `LARP_BYTE_VIEWS` | `0` | unset (on where supported) | `0` makes every buffer view by element instead of `ID3D12Device15::TryCreateShaderResourceView` byte-offset views. For bisecting `0x887A0005`. |
| `LARP_SHADER_REPLACE` | `<folder>`, `0` | `bin\shader-replace` | Folder of replacement shaders; `0` runs every shader as translated (no folder needed). For bisecting `0x887A0005`. |
| `LARP_FAST_HEAP_TABLES` | `0`/`off` to disable (takes effect on restart) | on | Fast-path `(list.id(), heaps)` cache check in `draw::State::heap_buffers` and `view_shifts`. |
| `LARP_OPT_COPY_BATCH` | `0`/`off` to disable (takes effect on restart) | on | Unifies disjoint `pieces_send` + `small_send` + `heapfeed` copies into one `copy_send`, sorts/coalesces contiguous copies, and orders overlapping runs on one `ID3D12GraphicsCommandList7` with a `COPY_DEST` global enhanced barrier. |
| `LEOWENYA_HEAP_COPY_COMPACT` | `0`, `1` | `0` | Experimental: queued uploads to the graphics heap keep only the last write to each byte within a submission. Requires `LEOWENYA_OPT_COPY_BATCH` on. |
| `LEOWENYA_COPY_TIMINGS` | `0`, `1` | `0` | Adds `copy queue CPU per frame` to `logs\play.log`: CPU time for planning and submitting, plus copy counts, lists, and bytes uploaded. This excludes GPU execution and CPU time capturing the original uploads. For an A/B test, leave timings on and run the same warmed-up save and route with `LEOWENYA_HEAP_COPY_COMPACT=0` and `1`. Save each log before the next launch and compare overall frame time as well as upload timings. |
| `LARP_OPT_VIEW_MIRROR` | `0`/`off` to disable (takes effect on restart) | on | Skips redundant `null_for` D3D12 calls via per-slot `null_kind`, shadows `strides` to avoid no-op WC GPU memory flushes, and uses a lock-free `is_buffer` bitset in `HostHeap::note_buffer` (on top of 64-stripe `HostHeap::made`). |
| `LARP_OPT_LIST_REUSE` | `0`/`off` to disable (takes effect on restart) | on | Skips redundant `HostList::clear()` in `HostList::reset()` on already-released lists, guards empty `own_back()`, and batches `SPARE_STATES`/`IDLE` locks in `list::recycle()`. |
| `LARP_OPT_RELEASE_HELD` | `0`/`off` to disable (takes effect on restart) | on | Skips contending on `RELEASING` during speculative `queue::release_held` calls (`try_lock` + `RECHECK` handoff), and drops completed release-only COM uploads/shadows on a bounded low-priority `larp-reaper` thread. |
| `LARP_SCOPED_COPY_BARRIER` | `1`, `on`, `true`, `yes` to enable | `0` (off) | Opt-in scoped global barriers for buffer-only copies (`copy_owned`, `owned_footprint_source`, `passrec` constant copies): narrows `SYNC_ALL` to buffer/shader/copy/RT stages so unrelated `RENDER_TARGET`, `DEPTH_STENCIL`, and `RESOLVE` work is not drained, while texture-involved readback copies always keep full `SYNC_ALL`. |
| `LARP_CULL_FIRST` | `0`, `1` | `0` | Skips non-culling pipelines until the culling chain finishes warming (`cullfirst`). |
| `LARP_FILLED_LEVELS` | `0`, `1` | `1` | Tracks filled mip levels on placed textures and promotes views once finer levels are streamed (`texlevels` / `texevents`). |
| `LARP_WARM` | `all`, `used`, `off` | `all` | Controls startup PSO warmup scope: every recorded PSO (`all`, compiles at first launch so gameplay avoids runtime shader stutters), only shaders used in previous runs (`used`), or skip warmup (`off`). |
| `LEOWENYA_KEEP_DRAWN` | `no-bake`, `1`, `0` | `no-bake` | On builds with the render-phase hook, pre-creates and keeps graphics pipelines used in earlier runs after render phases are built. Known decoration/bake pipelines are made on demand by default. `1` includes those pipelines in warmup; `0` restores the original warmup policy. |
| `LARP_COMPILE_ASYNC` | `0`, `1` | `0` | Skips blocking on unready non-essential PSOs while background compilation catches up (`LARP_REFUSE_PIPELINES` lets you test/skip specific feature flags/hashes). |
| `LARP_D3D12_ADAPTER` | `<index>` or `<name>` | auto discrete | Picks a specific DXGI adapter by index or substring (defaults to discrete GPU over integrated on multi-GPU laptops). |
| `LARP_HOST_MAX_WAVE` | `32`, `64` | auto | Overrides host maximum wave size detected per GPU vendor; paired with AMD shader lowering switches (`LARP_BVH_FENCES`, `LARP_JOIN_EDGES`, `LARP_LOOP_EXIT`, `LARP_MAD64_CARRY_DWORDS`, default on for AMD Windows). |
| `LEOWENYA_HOST_FLOAT` | `0`/`off`, `1`/`on`, bitmask `1..7` | `0` (off) | Opt-in NVIDIA-only float lowering fast-paths (`1` / `on` enables `0b111`; bit `0` = native `FMax`/`FMin`, bit `1` = `legacy_mul` normal non-zero constant shortcut, bit `2` = `med3` clamp for two non-NaN constants). Gated strictly to DXGI `VendorId == 0x10de` at runtime (no-op on AMD/Intel) and folded into `shader_cache.rs` `build()` so `=0` and `=1` shader caches stay isolated. |
| `LEOWENYA_HOST_NVIDIA` | `1`/`on`/`true`, `0`/unset | unset (`false`) | Manual CLI-only override for offline `leowenya translate` (e.g. testing `LEOWENYA_HOST_MAX_WAVE=32` with `LEOWENYA_HOST_FLOAT=1` without a live GPU). Not a runtime GPU-detection substitute; `leowenya-gpu` always checks DXGI `VendorId == 0x10de`. |
| `LARP_RT_FAST_TRACE` | `0`, `1`, `2` | `0` | Opt-in ray tracing acceleration structure `PREFER_FAST_TRACE` build flag mode. |
| `LARP_DRIVER_CACHE_TRIM` | `0`, `1` | `1` | Unlocks NVIDIA DXCache `.nvph` mapped views from the working set to save system RAM (`VirtualUnlock`). |
| `LARP_THREADS_AUTO` | `0`, `1` | `1` | Affinity/topology-aware sizing for `larp-wide`, `dstorage`, `pipelines`, and `recording` thread pools (`0` restores legacy flat core counts). |
| `LARP_AUDIO_PRIORITY` | `0`, `1` | `1` | Elevates audio worker thread to MMCSS `"Pro Audio"` + `THREAD_PRIORITY_TIME_CRITICAL`. |
| `LARP_AUDIO_BUFFER_MS` | `<ms>` (`<= 500`) | `60` | PCM buffer decoded ahead per XMA ring; `LARP_XMA_HOLD_MS` (default `50`) holds starvation recovery briefly before cold reset; `LARP_XMA_REFILL=0|1` refills XMA buffers on read. |
| `LARP_PRETEND_GPU` | `pascal` | unset | Diagnostic mode simulating a pre-Turing GTX GPU (disables DLSS/mesh shaders/expanded feature tiers, uses Pascal VRAM budget). |
| `LARP_COPY_SLABS` | `0`/`off`, `report`, `verify`, `1` | `1` (on) | Pools `< 1 MiB` placed shadow/card copy buffers (`LARP_COPY_SLABS_MEM=pc|card`, `LARP_COPY_SLABS_MB=256`, `LARP_COPY_SLABS_CARD_MB=1024` or `256` on 8–12 GB GPUs) to avoid kernel resource creation stalls on recording threads. |
| `LARP_ONE_MAKER` | `0`/`off`, `report`, `1` | `1` (on) | Deduplicates concurrent creation of the same shadow copy across recording threads. |
| `LARP_HEAP_AHEAD` | `0`/`off`, `report`, `1` | `1` (on) | Pre-allocates 128 MiB `heaps.rs` placed-buffer heaps on a background worker (`LARP_HEAP_AHEAD_UPLOAD_MB=1024`, `LARP_HEAP_AHEAD_UPLOAD_HEAPS=4`), capped at 0 spare VRAM heaps when over target (1 max on 8–12 GB GPUs). |
| `LARP_BUFFER_AHEAD` | `0`/`off`, `report`, `1` | `1` (on) | Pre-warms newly written heap buffer copies on a background worker ahead of draws (`LARP_BUFFER_AHEAD_FRAME_MB=32`, `LARP_BUFFER_AHEAD_FRAME_N=32`, `LARP_BUFFER_AHEAD_IDLE_MB=128`, `LARP_BUFFER_AHEAD_LEAD_MS=5`). |
| `LARP_VIEW_FINISH_GUARD` | `0`/`off`, `report`, `1` | `1` (on) | Guards the title's view-finish instance-map probe against infinite loops when a key is absent from the frame's instance map. |
| `LARP_KEEP_GAME_TAA` | `1`/`on`/`true`/`yes` | `0` (off) | Opt-in to keep the title's own TAA pass enabled when DLSS or FSR is active instead of bypassing it automatically. |
| `LARP_COPY_MEMO` | `1`/`on`/`true`/`yes` | `0` (off) | Opt-in 64-slot thread-local weak memo (`Weak<Shadow>`) per draw/dispatch bind scope to reduce repeated `shadow::find` lock lookups without pinning idle windows. |
| `LARP_AUDIO_LOCK` | `1`/`on`/`true`/`yes` | `0` (off) | Opt-in `VirtualLock` on APU heap blocks (up to 1 GiB) to prevent audio crackling caused by working-set paging in long sessions. |
| `LARP_REFLEX_SLEEP` | `0`/`off`/`false`/`no` | `1` (on) | Set `0` to skip Reflex pre-tick CPU sleep while keeping Streamline PCL frame markers active for DLSS Frame Generation. |
| `LARP_HOST_RAM_FLOOR_MB` | `<MB>` | `2048` | System RAM floor (MiB) below which the host background sweep trims idle shadows, staging uploads, and descriptor pools aggressively. |
| `LARP_KEPT_MAX_MB` | `<MB>` | `512` (`<10 GiB`) / `1024` (`10+ GiB`) | Hard cap on kept mip-texture store bytes (`Store::kept_bytes`) so unreferenced textures cannot hoard gigabytes under the DXGI budget ceiling. |
| `LEOWENYA_STREAM_AUTO` | `1` | off | With no stream budget asked for, ask a third of the card's memory on cards under 10 GiB, at least 1536 MB (larpcity/larp #1122, #2136). |
| `LEOWENYA_TEX_BLOCK_MB` | `8..256`, `auto` | `64` (`32` in the 8 GB card mode) | Size of the streamed textures' pool heaps. `auto` picks 32 MB when the card's budget is 8 GiB or less. Smaller heaps go back to the card sooner (larpcity/larp #2073). |
| `LEOWENYA_ALIAS_RESIDENCY` | `high` | off | Give the alias pool's heaps high residency priority, so the driver evicts them last (larpcity/larp #2073). |
| `LEOWENYA_MEM_WATCH` | `0`, `1` | on | A background thread checks VRAM against the DXGI budget, RAM, commit and the layer's pools once a minute. Every 10 minutes it logs the 30-minute growth rate and the three fastest-growing categories, and the summary goes into every crash report. Once the card's use passes its budget it trims kept mip textures and spare texture heaps, and shows a "Memory running low" notice if the use stays over the budget, or the commit stays near its limit, for 3 minutes. Nothing is added to the frame (larp-dilih 1.2.4). |
| `LEOWENYA_MEM_WATCH_WARN_MB_MIN` | `<MB/min>` | `20` | Memory-watch warning threshold: average growth over a 30-minute window, after the first 10 minutes. |
| `LEOWENYA_MEM_TRIM_PCT` | `0..100` | `100` | Memory-watch trim point as a percentage of the card's budget (`0` never trims). The default waits for the use to pass the budget itself: 8 GB cards sit at 90-98% by design, and `90` keeps trimming them. The notice appears when the use stays over the budget after a trim, or the commit stays over 92%, for 3 looks a minute apart. |
| `LEOWENYA_RESIDENCY_PRIORITY` | `0`, `off` | on | Tiered WDDM residency priorities: render targets, depth, frame generation, sharpening and card buffer heaps HIGH; UAV textures and card-mapped buffers above NORMAL; streamed textures left at NORMAL, so the driver evicts cold textures first. Set `0` to turn off for A/B tests. |
| `LEOWENYA_KEPT_SWEEP` | `0`, `1` | off | Once a second, constant and buffer descriptor slots that still pin a buffer the title has released are made null so the GPU can reclaim the memory. Targets slow VRAM creep in long sessions. Off by default: it cost about 3.5 fps on one RX 6650 XT (larpcity/larp #905 via larp-dilih 1.2.4). |
