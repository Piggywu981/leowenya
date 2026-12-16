# Releases and lineage

## Version line

| Version | What it is |
| --- | --- |
| **v0.2.0 (this tree)** | Vodka **v0.7.5** (`skuza-oss/vodka` `926b76c`) imported wholesale and renamed `larp`→`leowenya`, including the upstream v0.7.5 Tauri launcher architecture under `launcher/` (with fork additions: Trainer page, mirror downloads, self-update wired to `Piggywu981/leowenya` releases, Setup/Portable split). |
| — | The earlier DelusionFix/CNF per-item graft line on top of the 2026-12-10 base is **retired**: it is kept only as the git tag `backup/pre-rollback-20261213`. It is not the base of this tree and none of its commits are included. |

The rename covers the package names (`leowenya-*`), the binary
(`leowenya.exe`), the environment prefix (`LEOWENYA_`) and the user data
segment (`%LOCALAPPDATA%\Leowenya`). On Windows that segment is
case-insensitive, so saves written before the swap are still found.

## Compatibility notes for v0.2.0

- **Saves and settings** carry over unchanged: the `settings.ini` keys are the
  same ones the previous tree wrote (`resolution`, `frame_rate`, `upscaler`,
  `bvh_quality`, …). See
  [environment-variables.md](environment-variables.md#5-settingsini).
- **Environment variables** that only existed in the retired graft line
  (`LEOWENYA_PLACE_MOVE`, `LEOWENYA_SEND_AS_PREPARED`, `LEOWENYA_EVEN_PACING`,
  `LEOWENYA_PERF_OVERLAY`, …) are gone with it and are ignored if you leave them
  in a script. Everything in
  [environment-variables.md](environment-variables.md) exists on this base.
- **Launcher** keeps its own configuration under
  `%APPDATA%\app.leowenya.launcher` (or beside itself with
  `Leowenya-portable.txt`), and its **PC Setup** page still imports LarpCity
  saves.
- **Shader cache**: a new `leowenya.exe` invalidates it automatically; a cache
  built by the retired tree is never reused.

## Updating

This build does not self-update. To move to a newer build, replace
`leowenya.exe`, `leowenya-launcher.exe`, `scripts\` and `shaders\`, and keep
`data\` and `cache\`. The launcher's **Previous versions** view is part of the
disabled update path and does nothing here.

## Credits

The runtime is a fork of **Vodka** by `skuza-oss` (GPL-3.0-or-later), which is
itself a fork of **LarpCity/Leowenya**. The launcher began as Vodka's launcher
and was adapted to this tree. Replacement HLSL under `shaders/replace/` is
hand-written or adapted from the layer's own translation output; the licence and
the per-file origins are in `shaders/replace/README.md`.
