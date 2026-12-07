# AGENTS.md — Contributor & AI Agent Rules for `leowenya`

leowenya is a tuned larp-family build: an Xbox Series compatibility layer that
runs a title natively on Windows from files the user supplies. Base:
DelusionFix `larp-src` (`d788ce2`, 2026-12-07); origin note in README.

## 1. Layout

- `apps/leowenya/` — the `leowenya` binary (`run`, `translate`, `inspect`, …).
- `crates/leowenya-{core,pe,loader,hle,gpu,shader,formats,pipeline,game,tracy}/`
- `shaders/replace/` — our replacement shaders (`.hlsl` + `.views`/`.interface` notes).
- `locales/` — UI strings (must stay valid UTF-8 JSON).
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
  weaken per-adapter / per-driver scoping.
  `legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
  must pass.
- **Shader cache impact:** touching `crates/leowenya-shader/`, `shaders/`, or
  `crates/leowenya-gpu/src/shader_cache.rs` invalidates user shader caches —
  batch such changes and say so in the commit message.

## 3. Gates (all must pass)

Local equivalents of `.github/workflows/ci.yml`:

1. `cargo xtask policy`
2. `cargo test --workspace`
3. `cargo test -p leowenya-gpu --lib legacy_windows_blobs_are_ignored_and_incomplete_identity_reuses_only_memory`
4. `cargo check --workspace --features diagnostics`
5. `cargo build --release -p leowenya`

Fix code, not gates. `cargo test --workspace` takes several minutes; run it in
the background and keep working.

## 4. Working Rules

- One focused change per commit; no formatting sweeps (`rustfmt.toml` exists,
  but do not reformat unrelated files).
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
