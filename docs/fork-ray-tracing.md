# Ray tracing in this fork: what the title does and what has been built

Status, 2026-11-25: **nothing is lit by ray tracing yet.** Most of the
machinery translates and is unit-tested; it has not yet run end to end in the
game. Everything here is off by default.

## On the card's ray-tracing hardware (`VICTORY_HW_RT=1`, off)

In place of `VICTORY_BVH_BUILDER=1`, on a card with DXR 1.1 (ported from
Leslie-d-a/VIctory-NVIDIA-HWRT 61e389e0 and 5f55bca8; original by dakisback2,
ecc49d5b and 72f8316a):

- the title's `XboxBvhBuilder.dll` is ours (`victory-hle` `xboxbvh.rs`): its
  calls become host DXR 1.1 bottom and top levels keyed by the console
  structure's address (`victory-gpu` `hwrt.rs`), with refits, a scratch pool,
  the instances' addresses remapped on the card, and eviction when the title
  frees the memory. The title's own builder programs do not run; with both
  switches set, the hardware path is kept and the builder is turned off.
- the translator lifts the traversal loops of the trace programs to
  `RayQuery` (`victory-shader` `emit/rayquery.rs`) where every value a loop
  leaves behind is accounted for. A loop that is not keeps the software walk
  below; a program whose lifted form is refused is translated again without
  lifting. The structure is bound as root SRV `t230..t241`.
- the light stand-ins (`VICTORY_AMBIENT`, the reflection estimate) stand aside,
  as with the title's builder.
- the log has, per ray-tracing program, "ray queries lifted N of M ..., fell
  back: <reason>", and every 5 s "ray queries: lifted shaders N, partly N,
  fell back N (software)" and "hardware RT: BLAS live ...".

`VICTORY_HW_RT_REFIT=0` builds dynamic bottom levels whole every time instead
of refitting them; `VICTORY_HW_RT_WHY=1` (`=2`: more) logs why a loop is not
lifted. `VICTORY_HW_RT_LIFT=0` (diagnostic, #3706) keeps all of the
hardware path's structure work (the HLE builder, bottom/top level builds and
refits, the instances' remap, the index/vertex copies) but lifts no loop, so
every ray takes the software walk's forced miss: a device removal that stays
with it is in the structure work, one that goes is in the lifted traversal
(read in `victory-shader` `emit/mod.rs` `hw_rt_lift`, in the shader-cache key
when set). On an RTX 4090 (house scene, 300 s): Series S 35 to 37 ms a frame
against 43 to 94 for the builder and the software walk, Series X 1440p 46
against 70.

## What the title does

The title's indirect light (probes, bounce, reflections) and the
shadows of its lamps and sun are ray traced. Without them, anything the sun
does not hit directly is black: interiors, the shadowed side of a face, rooms
lit only by lamps.

The title does not use a ray-tracing API:

- Traversal is ordinary compute-shader code: a per-thread stack in shared
  memory, and loads through raw 40-bit addresses of title memory.
- The static world's acceleration structures ship pre-built in the title's
  data, in the console GPU's native node format (64-byte nodes: box nodes with
  four children and 16-bit float bounds, 128-byte box nodes with 32-bit float
  bounds, triangle nodes, instance nodes). They are unpacked on the GPU.
- A set of builder programs (from the title's `XboxBvhBuilder.dll`, 52 compute
  programs) builds and refits the dynamic structures on the GPU every frame.
- Only the per-node test is hardware: the instructions
  `image_bvh64_intersect_ray` and `image_bvh_intersect_ray`. One call tests a
  ray against a box node's four children (returning the hit children, nearest
  first) or against a triangle node (returning the intersection's numerator,
  denominator and barycentric numerators).

So mapping this onto the host's own ray tracing (DXR) is not practical: the
layer would have to know the geometry behind structures the title never
describes to it, and the traversal loops live in 64 of the title's own
programs. This fork runs the title's builder and traversal as translated
shaders and emulates the one instruction.

## What this fork adds

1. **The builder programs translate** (49 of 52; all that the title creates in
   the scenes tested). They pass buffer addresses in a spilled parameter table
   rather than in descriptors. Added: the spilled user-data table, root
   unordered-access views (translator and host binding), byte and 16-bit buffer
   accesses, and several control-flow shapes.
2. **Title memory by raw address from shaders.** A directory with one entry per
   64 KiB of title address space leads a shader to the layer's host copy of
   that memory; loads, stores, atomic add/sub and float min/max go through it.
   Before a dispatch the host makes ready the memory its root views and root
   constants name.
3. **The ray test, emulated in DXIL.** Four slab tests and a sorting network
   for box nodes; a watertight ray/triangle test for triangle nodes; both forms
   of the instruction. A plain Rust reference lives in
   `crates/victory-shader/src/bvh.rs`; tests run the emitted DXIL on the GPU
   over 311 ray/node cases and compare with the reference bit for bit.
4. **The trace and shading programs translate** (59 of 64 trace programs, and
   the irradiance-cache shading program). This needed lane masks treated as
   plain numbers on some paths, and exact forms for programs written for
   64-lane waves running on a GPU with 32-lane waves.
5. **A safety rule on the host side.** The builder's stages run only while
   every builder pipeline the title has created has a host pipeline; otherwise
   none run (`VICTORY_BVH_BUILDER=1` asks for it; `VICTORY_BVH_QUARANTINE=1`
   also keeps the builder's stores out of title memory, for a first test). A
   partly working builder wrote garbage bounds into title memory and crashed
   the title.

## Known gaps

- With `VICTORY_BVH_BUILDER=1` the builder still stays off in a real run: a few
  of its pipelines are refused by the host (they still ask for 64-lane waves on
  a 32-lane GPU) or do not translate.
- Five shadow-mask trace programs do not translate yet.
- An access to a title page that has no host copy is lost (a read gives zero, a
  store is dropped).
- Not publicly documented, and assumed: the instruction's rounding, the order
  of two boxes entered at the same distance, and the result for a ray exactly
  through an edge.
- Cost on the GPU is unmeasured.

## Where to look

- `crates/victory-shader/src/bvh.rs`: the reference for the node test.
- `crates/victory-shader/src/emit/lower.rs`: the lowering of the two
  instructions and of memory by address (`Lower::memory`).
- `crates/victory-shader/src/resource.rs`: address tracking for descriptors
  and raw addresses.
- `crates/victory-gpu/src/pipeline.rs`, `draw.rs`: the builder rule and the
  host side of root views and title memory.
