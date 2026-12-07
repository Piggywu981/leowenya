# CLAUDE.md

leowenya: tuned larp-family Xbox Series compatibility layer (Windows).
Full contributor rules: [AGENTS.md](AGENTS.md).

Quick reference:

- Build: `cargo build --release -p leowenya`
- Tests: `cargo test --workspace` (minutes; background it)
- Policy: `cargo xtask policy` (must pass; pre-commit hook runs `--staged`)
- Diagnostics build: `cargo check --workspace --features diagnostics`
- Env prefix `LEOWENYA_`; user data under `%LOCALAPPDATA%\leowenya\`.

Hard lines: no game files in the repo, never weaken PSO blob scoping,
shader-tree changes invalidate user caches (say so in the commit), never push.
