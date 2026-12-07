# Shared scatter materials (owner A34 Q3, 2026-10-27)

Card: "Shared scatter materials: mixed river/beach/ocean world must fit 500 overview draws". Owner decision A34 Q3 starts A28 option O2. Colour-only pieces share a material, textured pieces share texture arrays per variant group, and the scatter props of a group can draw in one instanced draw per (group, LOD) instead of one per (piece, slot, LOD).

## Design

### Why a merged mesh, and why per-instance members

The instanced path (`crates/hex-render/src/kit_instances.rs`) draws one `draw_indexed` per (slot, LOD, band) per pass, binding the slot's mesh and material. A shared material alone saves nothing, because two pieces still have two meshes. WebGPU has no real multi-draw: wgpu's `multi_draw_indexed_indirect` is one `drawIndexedIndirect` per entry on the web. An indexed draw also gives every instance the same index range. So a group draws one merged mesh holding every member's geometry, and each instance keeps only its own member's triangles:

- Every vertex of a group's merged mesh carries its member index (`kit_material::ATTRIBUTE_KIT_MEMBER`, a `u32` at shader location 10).
- Every instance record of a member carries that index in its spare word (`GpuKitInstance::_pad`).
- The vertex stage (`KIT_SHARED`, in `kit_vertex.wesl` and `kit_prepass.wesl`) compares the two before any other work. A vertex of another member goes to `DROPPED_POSITION` (x = 2w), outside the clip volume in every pass. A triangle never mixes members, so the GPU drops the other members' triangles before rasterisation. The cost is the fetch and the compare for those vertices.

### Merging only where it pays

Always merging would multiply vertex work. On the 2,066-tile save, a census of `diag.kit_queue.per_draw` (`always-merge-waste.py` on `HEXW_KIT_QUEUE=1` dumps) put scatter at about 90% of the kit's vertices, and merging every variant family always would fetch about 3 times the kit's vertices in every pass (trees alone 2.9 M to 8.9 M at the close camera's main view). The far-cascade LOD rules were rejected for the same trade, fewer draws for more geometry (PRD §9.1).

So the member slots keep their own meshes, materials and draws, and each view decides per (group, LOD) (`kit_view_ranges`):

- Take the members' visible instance ids, emitted one member after another, so they form one contiguous range.
- The wasted vertices are each instance times (merged-mesh vertices minus its member's).
- Merge when that waste is at most `SHARE_DRAW_VERTICES` (2,048) times the draws merging saves (members drawn minus one). Otherwise every member draws on its own as before.

Small worlds and far views have few instances per group, so they merge. A dense view keeps each member's own draw. The threshold was chosen on the census, before the boulders were thinned: at 1,024 the mixed world with two farms and B2 (549 draws without sharing) measured 487, too close to 500; at 2,048 it measured 454, and at 4,096 421 with 13.6% more kit vertices. At 2,048 the 2,066-tile cameras fetch under 1% more vertices. `HEXW_SHARE_DRAW_VERTICES` overrides it natively for tuning.

### Which pieces group

Candidates are the `prop` and `tree` pieces of one pack, rotor pieces excepted (`play::shared::candidates`, `finish_kit`). They cover scatter, B2's boundaries and the bank, beach and water props. The unit is a family as slot coalescing left it: an O4 group or a single slot. Families group when their built materials are equal apart from:

- base colour and roughness, which move into COLOR_0 as O4 does (`FLAG_SLOT_COLORS`, `FLAG_VERTEX_ROUGHNESS`);
- the content of their maps. Images with byte-identical pixels, layout and sampler are one image (the constant 16-32 px masks of the colour-only props). Such "plain" groups keep a `KitMaterial`, may span stems inside the pack (`reed_bed` with `river_reeds`), and need no array.
- their own maps of one size, format, mip count and sampler per channel, which then become texture arrays. These groups also share the piece stem (`tree_forest`, `_b`, `_c`), so a group stays one variant family.

A group also needs the same LOD pattern (O4's "chain" rule), the same vertex layout apart from COLOR_0, no other COLOR_0 on its meshes, none of O4's excluded flags (animal, blossom, wet band, seabed) nor the world-space tileable flag, no blending, no emissive map, and at most 16 members. `rock_small`'s albedo is 512 px against `_b` and `_c`'s 1,024 px, so it stays apart and `_b` and `_c` group. `tree_forest_b`'s bark tiles at 40 against 32, so it stays apart from the other barks.

### Texture arrays

A textured group binds `KitArrayMaterial` (`crates/hex-render/src/kit_arrays.rs`) instead of `KitMaterial`:

- StandardMaterial's uniform at binding 0, so `pbr_bindings::material` and every function reading it keep working.
- `KitParams` at 100.
- Four `texture_2d_array` bindings with their samplers at 110-117 (albedo, ORM, normal, masks), and the per-member layer table at 118.

That is 4 sampled textures against `KitMaterial`'s 6. On WebGPU, clamped to 16, the array pipelines bind 13 (11 with BC hidden), against the kit's 16.

- One array per channel, with one layer per distinct member image, so shared maps such as the bark set are stored once. Only the BC7 and ASTC families build arrays (see Costs).
- The arrays are created empty and filled on the GPU (`KitArraysPlugin`, `copy_texture_to_texture` of every mip of every member map, once both are uploaded). No texel is copied in the main world, so wasm memory does not grow by the arrays, and nothing is downloaded twice. The arrays do cost GPU memory, measured below.
- The fragment finds its layers through the member index. The vertex stage passes it in the high 16 bits of the flat `instance_index` varying (`kit_instances::kit_flat_tag`); the low bits keep the season tag, and every season read masks them.
- `kit_material.wesl`'s `pbr_input_from_kit_arrays` copies bevy 0.20's `pbr_input_from_standard_material` (its non-bindless, non-meshlet branches) with each 2D map sample made with the same `textureSampleBias` on the member's layer. The prepass (alpha discard, unique normal map) and the masks hooks sample the arrays the same way. Same texels, same sampler, same expressions, so the pixels match. `crates/hex-render/tests/bevy_prepass_tripwire.rs` pins the upstream file.

### LODs, bands and alpha-masked pieces

Each group has a merged mesh per LOD holding the members present at that LOD. Its (group, LOD) draw takes the instances each member draws at that LOD. Since members share a LOD pattern, every instance's LOD is what its own slot would pick. A band draw is taken when any member's part lies in a band, and a whole part's dither level is 0, as for a single slot. Alpha-masked families group only with the same cutoff and draw in the `AlphaMask3d` phases. Their prepass and shadow passes discard on the array's albedo alpha.

### O4

O4 is unchanged and runs first. Shared groups take O4's output as their units, so a coalesced group's merged mesh joins a shared group whole, with its slot colours and roughness kept in COLOR_0. `kit_ablate=shared` (native flag and web key) turns shared groups off for a same-build comparison.

## Results

(Native: `--size 1600x1000` for the scatter worlds and the 2,066-tile save at 2560x1440 with grass off, as `make shots-scatter` and `e2e/perf-close-camera-native.mjs`; draws over every pass and cascade as `check.mjs` counts them; kit vertices summed over views from `diag.kit_queue`.)

Draws over every pass and cascade, natively, with shared groups off (`--kit_ablate shared`, the same build) and on. Kit vertices are the instanced kit's vertex fetches summed over the views (`diag.kit_queue`; a camera's view counts once although its prepass draws it again).

| World and camera | Draws off | Draws on | Kit vertices off | Kit vertices on |
|---|---|---|---|---|
| Mixed world, every-tile overview (gated at 500) | 485 | **389** | 839,907 | 903,012 (+7.5%) |
| Mixed world from the 20-tile pose | 455 | 368 | 732,870 | 787,762 (+7.5%) |
| Mixed world with two farms, overview (gated at 500) | 529 | **427** | 861,539 | 927,348 (+7.6%) |
| The same with B2's walls and hedges (gated since B2 landed) | 547 | **445** | 875,587 | 941,396 (+7.5%) |
| 2,066-tile save, close camera | 1,398 | 1,260 | 13,262,633 | 13,382,171 (+0.9%) |
| 2,066-tile save, overview | 933 | 838 | 8,453,172 | 8,510,464 (+0.7%) |
| 20-tile world, overview (gated at 500) / forest cluster / meadow | 344 / 448 / 509 (`main`'s shots) | 314 / 420 / 473 | | |

The rows without B2 are on `main` at `4897f2e` (the boulders seven times sparser) with this branch, the B2 row and its gate on `main` at `e18fe60` (B2 landed) with this branch (`98d8cc2`); before B2 landed the same B2 numbers were measured on a trial merge. At seed 1 the two farms' boundaries are all walls (B2 picks wall or hedge per edge from the seed), and `check.mjs` asserts boundaries draw. The 2,066-tile rows were measured on the trial merge with B2 and match the runs before it.

On the web (GPU Chromium, WebGPU, `make web-scatter`, 1280x800, the device clamped to 16 sampled textures, on `98d8cc2` with B2): the 20-tile overview draws 322 and the mixed world with two farms 461, with the kit's non-mesh draws equal to the native dump (WebGPU's `PreprocessingOnly` mode turns the multi-draw sets of the rest into batchable bins). The ASTC family (BC hidden) draws the same, with array pipelines binding 11 sampled textures against BC7's 13. The PNG family (BC and ASTC hidden) builds no arrays, so its array groups draw per piece: 340 at the 20-tile overview and 528 at the mixed world with two farms, over 500 there, which `web-scatter` tracks rather than gates on PNG. Every family draws its trees, oaks and rocks textured, with no console or WebGPU error. At 2560x1440 (`e2e/perf-close-camera.mjs` dry run on macdaddy, draws only) the mixed world goes 501 -> 405 and the mixed world with two farms 545 -> 443.

Costs:

- **GPU memory.** The arrays hold their members' maps again, on top of the members' own 2D maps, which the per-entity paths still draw: 304.2 MiB with the BC7 or ASTC family (37 groups of 102 families, 29 of them with arrays), resident whenever their packs are, merged or not. No budget covers GPU memory today. With the PNG fallback's uncompressed RGBA8 maps they measured 908.4 MiB, so arrays are built for the compressed families only (orchestrator decision, 2026-10-27, `play::shared::arrays_for`, tested by `the_png_family_builds_no_texture_arrays`): on PNG, groups whose members need arrays draw member by member as before, and groups with byte-identical maps still share. On PNG the mixed world with two farms then draws 528 on the web, over 500: the PNG fallback's draws are tracked, report only, not gated (owner A44 Q2 O3, 2026-10-28).
- **wasm.** No texel passes through wasm memory (the arrays fill on the GPU). The wasm grows by about 76 KB gzipped (28.33 MB to 28.66 MB raw against the main checkout's `dist/` built at 13:06 local, inferred to be `4897f2e`), most likely `MaterialPlugin::<KitArrayMaterial>`'s code. The PNG fallback's counted initial download reads 29.63 MiB of 30 (`make checkall-ci`, report only).
- **Download.** Nothing new is downloaded.

## Evidence

- `make thumbs`: byte-identical to `main`, run twice. Negative control: tinting `KIT_SHARED` fragments red for one run changed 63 thumbnails and the contact sheet (forest, meadow, farm, river bends and springs, rail and road tiles with wildflowers), so the thumbnails do draw through the shared groups.
- `make shots-scatter`: every check passes, and both mixed overviews are gated at 500. Run with `ARGS="--kit_ablate shared"` it fails the mixed world with two farms at 529, as it should. Its stills differ from the run with sharing off no more than two runs differ: against `main`'s committed stills, the shared run and the unshared run differ alike (close cameras up to 190 of 255 on under 0.07% of pixels, from boids and timing; the overviews within 16 shared and 63 unshared).
- `make web-scatter` (GPU Chromium, WebGPU clamped to 16 sampled textures): passes, with the mixed world with two farms on a fresh page (its own IndexedDB, so no autosave returns) and the array pipelines checked; `FAMILY=astc` and `FAMILY=png` pass too.
- Unit tests: `kit_instances::shared_groups_merge_where_the_waste_is_worth_a_draw`; `play::shared` stems.

## MiniMac (criterion 3)

Measured 2026-10-28 02:30-02:52Z on MiniMac (M4, 10-core GPU), headless GPU Chromium at 2560x1440, uncapped, play, High, grass off, `98d8cc2` (main `e18fe60` with B2). One build timed against itself: `base` (shared groups on) and `noshared` (`?kit_ablate=shared`), 4 rounds with the arms rotated, one warm-up discarded, loads 2.86-5.59 before and after every run, none discarded or failed, no console errors (`minimac/shared-web.json`, `minimac/shared-web-summary.json`). Deltas are on minus off, median [min, max] over the rounds; "real" is the close-camera-draws rule (every round the same sign and the median larger than the spread).

| Camera | Draws off -> on | Mean ms off -> on | Mean delta | p95 delta | Main-thread `cpu` delta |
|---|---|---|---|---|---|
| 2,066-tile close | 1,472 -> 1,334 | 37.09 -> 37.13 | +0.04 [0, +0.19] | +0.1 | -0.20 |
| 2,066-tile overview | 962 -> 867 | 44.84 -> 45.11 | **+0.24 [+0.11, +0.33], real** | +0.35 | +0.08 |
| Mixed world overview | 501 -> 405 | 15.67 -> 15.81 | +0.13 [+0.07, +0.25], every round slower but not real | +0.1 | +0.01 |
| Mixed world, 20-tile pose | 473 -> 386 | 16.58 -> 16.67 | +0.04 [-0.01, +0.24] | +0.05 | -0.03 |
| Mixed world with two farms (B2) | 563 -> 461 | 16.01 -> 16.00 | +0.03 [-0.02, +0.09] | -0.05 | -0.05 |

Criterion 3 ("no worse") is **not met at the 2,066-tile overview**: sharing costs 0.24 ms of a 45 ms GPU-bound frame (0.5%) there, every round, while it removes 95 draws. The mixed world's overview leans the same way (+0.13 ms, all four rounds) without clearing the rule. The other cameras are unchanged. The frames are GPU-bound, so the main-thread saving of the fewer draws does not show; the likely cost is the merged draws' extra vertex fetches (+0.7% of the kit's vertices at that overview, +7.5% in the mixed world), not measured per pass here. A smaller `SHARE_DRAW_VERTICES` would trade some of the draw cut for less waste: on the census, 1,024 cut the overview's extra vertices to about a quarter and still saved most of the gated worlds' draws. Whether that removes the 0.24 ms needs another MiniMac run (the threshold is a native environment knob today; a web key would be needed to time it in one build).

### Threshold run (owner A44 Q1 O1, 2026-10-28)

The owner's bar: land a threshold only if no camera is slower than sharing off. MiniMac, 04:25-05:02Z, `bded363` (main `3042d83`, matte foliage and B2), one build with four arms rotated each round: `noshared` (`kit_ablate=shared`) and the thresholds 2,048, 1,536 and 1,024 (`share_draw_vertices=`, the new web key). 4 rounds plus a warm-up, loads 2.99-5.68 before and after every run, none discarded or failed, no console errors (`minimac/a44-web.json`, `minimac/a44-web-summary.json`). Frame times are lower than in the first run for every arm (main moved in between); only the paired deltas compare.

| Camera | Off: draws, mean ms | 2,048: draws, delta | 1,536: draws, delta | 1,024: draws, delta |
|---|---|---|---|---|
| 2,066-tile close | 1,472, 31.31 | 1,334, +0.08 [-0.17, +0.16] | 1,382, -0.03 [-0.11, 0] | 1,404, +0.05 [-0.15, +0.26] |
| 2,066-tile overview | 962, 39.72 | 867, +0.12 [+0.06, +0.18] | 875, **+0.12 [+0.08, +0.13] real** | 893, **+0.09 [+0.04, +0.11] real** |
| Mixed world overview | 501, 13.78 | 405, +0.05 [-0.01, +0.08] | 430, +0.05 [0, +0.10] | 445, +0.05 [-0.02, +0.12] |
| Mixed world, 20-tile pose | 473, 14.43 | 386, +0.02 | 410, +0.03 [+0.01, +0.05] | 422, +0.03 |
| Mixed world with two farms | 563, 13.96 | 461, +0.08 [+0.02, +0.10] | 486, +0.08 [+0.03, +0.15] | 501, +0.08 [+0.03, +0.15] |

**No threshold meets the bar.** The 2,066-tile overview is slower in every round at every threshold (+0.09 to +0.12 ms of 39.7, real at 1,536 and 1,024), and the mixed world with two farms is +0.08 ms in every round at all three. The cost barely moves with the threshold although the wasted vertices shrink about fourfold from 2,048 to 1,024, so it is not mainly the waste: something every merged draw pays, most likely its pipeline (the `KIT_SHARED` member test on every vertex, the texture-array sampling) or the shading of fewer, larger draws. That was not traced. At 1,024 the web count of the mixed world with two farms is 501 (`make web-scatter`, BC7; 485 natively), one over the gate, and 1,536 measures 486 on MiniMac's web run and 470 natively.

Reproduce: `make build-web`, copy `dist/`, `e2e/` (without `node_modules`), `web/ui/src/`, `scripts/perf/`, `docs/checkpoints/scatter/scatter-mixed.json`, `docs/checkpoints/scatter/scatter-mixed-farms.json` and `docs/perf/post-arc001-2026-10-16/local-world.hexworld` to `minimac:perf/shared-scatter/`, `npm ci` in `e2e`, then:

```bash
ulimit -n 10240
WORLDS=world2066,mixed,mixed_farms ROUNDS=4 WARMUP=1 caffeinate -d -u node e2e/perf-close-camera.mjs \
  base=dist "noshared=dist?kit_ablate=shared" results/shared-web.json
node e2e/perf-close-camera-summary.mjs results/shared-web.json noshared results/shared-web-summary.json
```

Native timing is not covered: `e2e/perf-close-camera-native.mjs` has no `--offscreen on` option, without which MiniMac's locked screen draws no main pass.

## Known gaps

- A view merges a group as soon as its rule says so. If the group's pipeline variant is still compiling that frame, the merged draw is skipped and the members, which that view does not draw on their own, vanish for those frames. Every capture waits long enough that no gate sees it; it is unverified either way.
