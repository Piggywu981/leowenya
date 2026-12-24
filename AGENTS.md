# AGENTS.md — Contributor & AI Agent Rules for `leowenya`

leowenya is a tuned larp-family build: an Xbox Series compatibility layer that
runs a title natively on Windows from files the user supplies. Base:
Vodka v0.9.2 (`330ec304`, recovered from surviving public fork objects after
the official GitHub and self-hosted sites went offline; published releases
through v0.2.5 remain on v0.9.1 `b97d1a94`, while this experimental branch
is synced to v0.9.2),
wholesale-imported and renamed larp->leowenya (imported 2026-12-13 at
v0.7.0, synced to v0.7.5 on 2026-12-15, to v0.7.7 on 2026-12-17 and to
v0.9.1 on 2026-12-24; experimental v0.9.2 sync on 2026-12-25); the earlier DelusionFix/CNF
per-item grafts were
rolled back (`backup/pre-rollback-20261213`). The Tauri launcher under
`launcher/` follows the upstream v0.9.2 architecture on this experimental branch, with the fork's
Trainer page, Subtitles page (`subtitles.rs` + `pages/subtitles.ts`, a
control panel for an optional Veyra/GameSub captions mod outside the repo),
one-click component installs, fork release self-update and Setup/Portable
split re-applied on top. The new `leowenya-overlay` crate holds the in-game
performance HUD/settings drawing that upstream extracted from `leowenya-gpu`.
Origin note in README.

## 1. Layout

- `apps/leowenya/` — the `leowenya` binary (`run`, `translate`, `inspect`, …).
- `crates/leowenya-{core,pe,loader,hle,gpu,shader,formats,pipeline,game,tracy,deflate,opus,ultrawide,overlay}/`
- `shaders/replace/` — our replacement shaders (`.hlsl` + `.views`/`.interface` notes, plus `.cbvs`/`.srvs`/`.tsrvs`/`.tuavs` sidecars).
- `xtask/` — asset-policy checker (`cargo xtask policy`).
- Env prefix is `LEOWENYA_`; user data lives outside the repo
  (`%LOCALAPPDATA%\leowenya\{cache,data}`, overridable).

## 2. Hard Invariants (Never Violate)

- **Asset policy (Rule #1):** the repo holds only small text files we wrote.
  Never commit game files, dumps, caches, `.exe`/`.dll`/`.pdb`/`.zip`, or
  proprietary SDKs. `cargo xtask policy` must pass; the pre-commit hook runs
  it on staged files (`cargo xtask install-hooks` installs the hook).
- **Runtime side of Rule #1:** every tool that writes game-derived output must
  call `leowenya_core::policy::ensure_outside_repo` on the destination first.
- **PSO blob scoping** (`crates/leowenya-gpu/src/pipeline/blobs.rs`): never
  weaken per-adapter / per-driver scoping (the host refuses blobs from
  another adapter, driver or vkd3d-proton). The former
  `legacy_windows_blobs_...` test name never matched a real test; the
  manifest tests below cover this area since the Vodka v0.7.5 sync.
- **Shader cache impact:** touching `crates/leowenya-shader/`, `shaders/`, or
  `crates/leowenya-gpu/src/shader_cache.rs` invalidates user shader caches —
  batch such changes and say so in the commit message.

## 3. Gates (all must pass)

Local equivalents of `.github/workflows/ci.yml`:

1. `cargo xtask policy`
2. `cargo test --workspace`
3. `cargo test -p leowenya-gpu --lib -- scan_uses_metadata_and_load_validates_payload only_graphics_and_mesh_record_warm_manifest_names cache_summary_reads_cumulative_counters_without_resetting`
4. `cargo check --workspace --features diagnostics`
5. `cargo build --release -p leowenya`

Fix code, not gates. `cargo test --workspace` takes several minutes; run it in
the background and keep working.

## 4. Working Rules

- One focused change per commit; no formatting sweeps (`rustfmt.toml` exists,
  but do not reformat unrelated files).
- Canonical development executables are
  `target\release\leowenya.exe` and
  `launcher\src-tauri\target\release\leowenya-launcher.exe`. Build both from
  the current working tree with `scripts\build-dev.ps1`; do not leave these
  paths on an older dev build when using an alternate Cargo target directory.
  Real `scripts\build-release.ps1` builds automatically refresh both canonical
  paths after packaging. A running launcher keeps its mapped old image until
  restarted, even when its executable path has been replaced.
- Keep `docs/` truthful: if a change alters CLI, env vars, or setup, update
  the matching doc in the same commit.
- Commit messages: `feat:`/`fix:`/`chore:`/`docs:` prefix, one line, then body
  if the change needs justification (rulings, benchmarks, cache impact).
- Never push. The owner pushes.

## 5. Issues & PRs

- Search open issues/PRs before filing; append hardware + commit + logs
  (`leowenya.exe zip-logs`) to an existing thread instead of duplicating.
- Bug reports need: commit, GPU + driver, OS, profile (`series-s`/`series-x`),
  env vars/mods, and logs.
- One focused change per PR; `gpu`/`shader` PRs need before/after numbers
  (FPS/frame-time, DXIL bytes, VRAM) and a regression test for bugfixes.
- Verify against the exact head SHA; cite `file:line`.
