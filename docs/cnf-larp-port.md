# What of CNF-Larp came across, and what was already here

[CNF-Larp](https://git.gtahub.st/recklessfish/CNF-Larp/) is a fork of this
project's upstream (GPL-3.0-or-later, as this tree is) with a different
emphasis: its own compiled shaders in place of the translation, host ray
tracing by rewriting the console's inlined BVH walk, and a memory architecture
built around the title's own pool. This note is the ledger of what was taken
from it, what this tree already had, and what cannot come across without the
retail title.

Its core is **older** than ours, not newer: `descriptor/host.rs` 166,678 bytes
against our 549,746, `shadow.rs` 207,120 against 511,665, `texture.rs` 24,544
against 193,693, `emit/mod.rs` 52,458 against 237,307, `resource.rs` 135,040
against 401,213. Its advantage is the modules it adds, so nothing of our core
was replaced by anything of theirs.

## Taken across

| Mechanism | Commit | What it does |
|---|---|---|
| Replacement shaders (`shader_replace`) | `4563f90a` | `VICTORY_SHADER_REPLACE=<folder>`: a file `<16 hex>.<stage>.dxil` replaces the translation's code for that program. The translation still runs and only its `dxil` is swapped, so a replacement may bind less than the translation but never more — each `PSV0` register is checked against what the translation declared (`b0 space0` user data, `b1..` root views, `s<n> space0` static samplers). A replacement that binds a structure or carries `RTS0` is refused. |
| Placement: the cache tie-break | `3bc77594` | Between cores of one efficiency class, the ones under the larger third-level cache are the better cores (`VICTORY_TITLE_AFFINITY`). Their console-processor table is not needed: ours maps every processor. |
| Aftermath | `3809edfc` | `VICTORY_AFTERMATH=<folder>`: the driver's own record of a stopped card, written as `<pid>-<date>_<time>.nv-gpudmp` for Nsight Graphics. Needs `GFSDK_Aftermath_Lib.x64.dll`, which is not in this tree and not on the machine this was written on, so only the paths that need no library are tested. |
| The driver's shader heap | `420886ce` | `docs/driver-shader-heap.md`: NVIDIA setting `0x001ABC0F` reserved up front instead of grown under the title's submissions. Their 1 GiB figure is their report, not measured here. |

## Already here, in our own vocabulary

| Their module | Ours |
|---|---|
| `emit/by_hash` — code patches keyed by length and FNV-1a, lowering rules keyed by the container's digest | `emit/water_tile_append.rs` (a patch keyed by `PROGRAM_ID`/`PROGRAM_BYTES`, applied from `emit/mod.rs:725`), `emit/mod.rs:1437 wide_by_default` with `GROUPS_OF_64`/`GROUPS_OF_128`/`GROUPS_OF_512`, `:783 known_write_only_kernel` — all keyed by the container's digest |
| `loader/detour.rs` — a detour that makes the caller name the displaced instructions, because it has no decoder | `victory-loader/callhook.rs` — decodes the prologue itself, saves volatile registers, flags and `xmm0-5`, runs the replaced bytes, can intercept the return (`after_stub`), and checks the bytes before writing |
| `loader/tls_watch.rs`, `replay.rs`, `relocate.rs` | `loader/tls.rs` redirects every `gs:[0x58]` load to a thunk and zeroes `_tls_index`; `write_sites.rs` patches write-sites from a data file; the other three need the retail exe's addresses (below) |
| `gpu/regions.rs` — the console's memory flags, kept | `shadow.rs:3910-3944 mem_class` (`gpu-ro`, `wc`, `coherent`, `noncoherent`, `cpu-only`, from the protection bits the title asks for), fed by `title_memory_protection` at `:3954` and read per shadow (`Shadow::write_combined`) |
| `gpu/descriptor/stage.rs` — a record's host view made once, a draw copies its 32-byte record | `descriptor/host.rs:138` "the record each slot of a heap was last made from", `:761 record_key`, `:1142 record` with its ranges journal and `REMAP_LIMIT`, per-slot locks at `:239`, deferred slot flips at `:707` |
| `gpu/barriers.rs`, `gpu/sparse.rs` | barrier groups (47 uses), `CreateReservedResource`/`UpdateTileMappings` (20) |
| `hle/dstorage`, `hle/gameinput` | ours are 188 KB and 205 KB against their 44 KB and 52 KB: porting would be a regression |
| `tracy` + `cardzones` | GPU clock and markers are here (`GetTimestampFrequency`/`GetClockCalibration`/`SetMarker`, breadcrumb history in `host.rs`); only the macro shell that compiles to nothing is missing, and its value is diagnostic |

## Cannot come across without the retail title

- `loader/relocate.rs` moves a static table out of the image to grow it and
  patches every RIP-relative reference it finds by decoding from each
  function's start. It needs the address of the table in that build.
- `loader/replay.rs` runs a title setter again per added thread slot. It needs
  the setter's address.
- `loader/tls_watch.rs` is a DR0-DR2 write watch on three TLS words. It needs
  the offsets, and it handles `#DB`.
- `gpu/poolheap.rs` packs the title's alias pool so that resources whose passes
  do not overlap share physical pages (their drive: 1,739 MiB of addresses over
  360 MiB of pages; a host copy each would be 1,072 MiB for the 530 resources of
  one run). Two things are needed here that this tree does not have: a resource
  created *at a title address* (`resource.rs` has no `create_at_address`), and
  their barrier discipline, which puts every resource sharing a page back to the
  undefined layout at the barrier that takes one into use. Without the second,
  overlapping placements in one heap are not legal.
- `gpu/rt.rs`, `gpu/bvh.rs`, `shader/emit/sites.rs` answer the title's own BVH
  prebuild with the host device's sizes and substitute a host `RayQuery` for the
  console's inlined walk. It needs the title's shaders to recognise.
- `larp-game` (`hooks.rs` 88 KB of per-build detour tables, `mips.rs`,
  `settings.rs`) is keyed to that build's offsets.

## Numbers that are theirs, not ours

The 1,739 / 360 / 1,072 / 387 MiB pool figures, the replacement shader counts,
and Aftermath's fault records are all reports from that fork. Nothing here has
run a title, so no frame time, memory saving or fault was measured on this
machine.
