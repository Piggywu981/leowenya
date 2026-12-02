# High-FPS 8 GB Profile

Machine-validated default for **leowenya**, tuned for one machine and kept to it:

| | |
| --- | --- |
| CPU | Intel Core Ultra 9 275HX (24 cores: 8 P + 16 E) |
| GPU | NVIDIA GeForce RTX 5070 Laptop, **8 GB** of its own memory |
| Memory | 32 GB DDR5 |
| Host | Series S, Windows 11 |

The 8 GB is the whole reason this profile exists. A desktop card with 12 or
16 GB runs the Series X picture without a care; this one has to be given a
budget and held to it. Every number below was measured on that machine, not
copied from a faster one.

## Measured: Series S, DLSS Quality (1280x720 -> 1920x1080), FG 2

From `victory-nvidia-play-20261202-043958-35808.log`, 104 one-second samples,
with `VICTORY_TEXTURES_IN_PC=1` and `VICTORY_TEXTURES_BACK=1`:

- Frame times: **median 33.3 ms, p95 34.1 ms, p99 34.4 ms, no frame over 50 ms**.
- The card's own memory: **1325 MB of a 7123 MB budget**; the PC's shared with
  the card 1001 MB; **committed 8839 MB, flat for the whole run**.
- 898 host textures (591 MB), of which **161 (56 MB) were made in the PC's
  memory**, all of them in the first nine seconds. Nothing leaked afterwards.

The earlier "6.3 -> 8.3 GB" figure in this document was the *committed* total,
which includes the share the PC lends the card; it is not the card filling up.
The card's own memory stays at 1.3 GB on this profile because the picture is
720p inside: **the 8 GB fix only acts when the card is three quarters full**,
so at Quality it catches the first seconds and then does nothing, which is the
correct outcome. Run the Series X picture (1707x960, 7-12 fps) to see it carry
the run instead.

## Launch

Three of these, slowest and best-looking first. All of them turn every
optimization on and take a keyboard, a mouse and a controller at the same time.

| Launcher | Picture | Frame rate on this machine |
| --- | --- | --- |
| `PLAY_FOXHOUND_INPUTS.cmd` | ~1707x960 inside, DLSS Quality | 7-12 fps |
| `PLAY_QUALITY.cmd` | 1280x720 inside, DLSS Quality | 14-15 fps |
| `PLAY_ALL_INPUTS.cmd` | 960x540 inside, DLSS Performance | 20-23 fps |

Double-click one of them. The script below is the plain profile they are built
from:

```powershell
.\tools\launch-highfps-8gb.ps1 -GameExe 'C:\path\to\game_scarlett_master.exe'
```

Dry-run the exact argument list:

```powershell
.\tools\launch-highfps-8gb.ps1 -GameExe 'C:\path\to\game_scarlett_master.exe' -PreviewOnly
```

## Profile

- Series S, DLSS Performance (960x540 internal -> 1920x1080 output)
- Frame Generation 2
- `VICTORY_LATE_WAIT=3`
- `VICTORY_ASYNC_SUBMIT=1`
- `VICTORY_CARD_ROOM_FOR_TARGETS_MB=3072`
- `VICTORY_CARD_ROOM_FOR_BUFFERS=1`
- `VICTORY_SLOT_EVICT=1` (on; essential — see Crash note below)
- `VICTORY_WATER_LIGHT=1`
- `VICTORY_VIEW_REMAP=1`
- Texture fill/catchup/pool enabled; THIN and JOIN_PARTS disabled
- VICTORY_TEXTURES_IN_PC=1, VICTORY_TEXTURES_BACK=1 (what the card cannot hold is made in the PC's memory, then handed back)

## Level of detail: the cheapest frames in this profile

`crates\victory-loader\src\detail.rs` (the places are ToLIManl/VIctory-Hydra's,
"Stage 14") stores the title's own three LOD settings over where
`CSettingsManager::ApplySettings` (+0x22434a0) copies them into the globals the
engine reads, and keeps them there: the title's LOD start-up stores 1.0 back
some 40 s into a run, so a loader thread puts the value back twice a second.
Nothing of the title's files changes.

| Switch | Range | The title's own | What it moves |
| --- | --- | --- | --- |
| `VICTORY_LOD_SCALE` | 0.05-1.0 | 1.0 | distance detailed models reach: `clamp(s,0,1)*950+50` m, so 1.0 is 1,000 m and 0.35 is 382 m |
| `VICTORY_SMALL_CULL` | 0.25-16 | 1.0 | small objects cull sooner the higher it is |
| `VICTORY_VEHICLE_LOD_BIAS` | -2-4 | 0.0 | distant vehicles use lower models the higher it is |

`PLAY_ALL_INPUTS.cmd` leaves all three unset. `-Detail hydra` (0.35 / 2.5 / 0.5)
or `-Detail low` (0.25 / 3.5 / 1.5) sets them; `-Detail custom` takes the three
one by one; `0` or `off` means the title's own values. Setting the same values in
`settings.xml` (`advancedGraphics`: `lodScale`, `smallCullThreshold`,
`vehicleLodBias`) does the same with the title closed and no code at all.

What Hydra measured (RTX 3060, Ryzen 5 5600X, 1080p at 0.667 scale): world draws
4,069 -> 2,674 a frame with the hydra set, median 17.4 -> 21.7 fps. Issue #446
measured the settings-file route at 5,945 draws / 172 ms -> 4,212 / 125 ms. Not
measured on this machine yet; on an 8 GB card the draws it removes are also the
textures and buffers those draws needed, so the gain here should be no smaller.

The picture does lose something: models go coarse nearer, small objects vanish
sooner, distant cars are simpler. 0.35 is the mildest setting worth having, and
below 0.25 the pop-in is hard to miss in the city.
## Measured result (launcher run, 2026-12-01)

A 240-second live run produced a 20.6 fps steady-state median. The final eight steady samples were 22.15 fps / 45.2 ms with 42-46 generated display fps, zero DLSS failures and zero hard errors.

Heavy texture scenes can still dip to 8-14 fps because the 8 GB texture room remains under pressure. Frame Generation doubles display cadence; it does not double real render fps.

## Crash note: `SLOT_EVICT=0` exhausts the 8 GB card

A 26-minute run with `VICTORY_SLOT_EVICT=0` ended in `host GPU failure: a host command list did not close (0x80070057)`. The log showed `225106 textures uploaded (88686 MB)` onto an 8 GB card, the texture queue at `9279 MB in use ... no room, new textures wait`, and 25623 `Exceeded VRAM budget` warnings; textures accumulated without ever being released. Turning `VICTORY_SLOT_EVICT=1` on (`crates/victory-gpu/src/resource.rs:3369`, the memory-stack sweep; the historical deadlock was fixed by dropping the texture-table lock at `resource.rs:3237` before the sweep) keeps usage around 6.9 GB with zero `Exceeded VRAM budget` warnings and no crash.

Note: this title samples most textures by index, so many idle textures are protected by a slot a draw reads (`14853 not to be taken`), and the eviction counter can read 0 while usage still plateaus below the ceiling. Keep `SLOT_EVICT=1` on; do not revert it to 0 to "reduce churn".
