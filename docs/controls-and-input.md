# Controls and input

## 1. In-game panels

| Key | Panel |
| --- | --- |
| **F7** | Switch the camera mode (first-person where the build supports it). |
| **F9** | The layer's own panel: render and output size, upscaler, frame generation, VRAM. |
| **F10** | The title's settings menu, including **Picture** (graphics) and **Controls** (bindings). |

`panel_scale` (75 %–200 %, or `LEOWENYA_PANEL_SCALE`) resizes the F9 panel; it
shrinks to fit smaller windows.

## 2. `bindings.ini`

`data\bindings.ini` is the authoritative mapping for keys and pads. The
**F10 → Controls** editor writes it; the file is plain text, so you can also fix
a binding by hand, and the game reloads saved changes while it runs — no restart
needed. Deleting the file restores the defaults.

Notes that matter in practice:

- Prompts do not follow rebinding: key-cap and PlayStation symbols follow the
  last device that reported input (`crates/leowenya-game/src/prompts.rs:10`).
- If two physical devices send the same action at once (a remapper plus a real
  pad, for instance), the layer treats it as a duplicate and can delay the
  PlayStation path by about 16 ms. Close the remapper, or set
  **Settings → Controls → DualSense Controller → PlayStation input** to
  **Native** so the pad that reports input takes priority.

## 3. Native keyboard and mouse

The layer drives the title's own input, so mouse aim and keyboard movement are
native rather than emulated from a virtual pad:

- Raw mouse aiming, with the pointer hidden while playing
  (`LEOWENYA_HIDE_PAD_CURSOR=1` if it stays visible on a pad).
- Per-context bindings: on foot, driving, boat and aircraft each have their own
  set, so `W` can mean "forward" and "throttle" without a mode switch.
- Title actions stay available on their own keys — headlights, quick throw, the
  camera shoulder swap, diving, drive-by aim without braking, weapon switching
  on the wheel, and the minigame right-stick detection.
- Key-cap and PlayStation button prompts follow the last device that reported
  input.

## 4. Gamepads

- **Xbox**: works without extra runtimes.
- **PlayStation (DualSense / DualShock)**: install **SDL3** under **Runtimes**
  and set **Settings → Controls → DualSense Controller → PlayStation input** to
  **SDL**. **Native** gives the pad priority and pauses other controllers while
  it reports input; **Auto** respects your existing environment overrides.
  Switching modes keeps saved trigger and vibration preferences.
- DualSense adaptive triggers and vibration are the title's own effects, so they
  need no extra mapping.

## 5. First-person camera

First-person needs the supported 1.0.2.1 executable. Turn it on in
**Settings → Graphics → First-person FOV** (or **F10 → Picture**), then choose
`70`–`120`. The number is the base horizontal angle on a 16:9 screen; zoom and
camera effects change the visible angle. `game` keeps the original camera. The
same setting exists as `first_person` / `first_person_fov` in `settings.ini`
(`first_person_fov` has no environment override).

## 6. Ultrawide

`LEOWENYA_ULTRAWIDE=1` (the launcher's Ultrawide toggle) starts the built-in
VI-Ultrawide fix. An explicit 21:9 or 16:10 `resolution` only changes the output
size and leaves the ultrawide fix off, which is the right choice when the title
already renders that aspect correctly.
