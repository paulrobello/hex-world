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

Small worlds and far views have few instances per group, so they merge. A dense view keeps each member's own draw. The threshold was chosen on the census: at 1,024 the mixed world with two farms (B2 branch, 549 draws without sharing) measured 487, too close to 500; at 2,048 it measured 454, and 4,096 measured 421 with 13.6% more kit vertices. At 2,048 the 2,066-tile cameras fetch under 1% more vertices. `HEXW_SHARE_DRAW_VERTICES` overrides it natively for tuning.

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

- One array per channel, with one layer per distinct member image, so shared maps such as the bark set are stored once.
- The arrays are created empty and filled on the GPU (`KitArraysPlugin`, `copy_texture_to_texture` of every mip of every member map, once both are uploaded). No texel is copied in the main world, so wasm memory does not grow by the arrays, and nothing is downloaded twice. The arrays do cost GPU memory, measured below.
- The fragment finds its layers through the member index. The vertex stage passes it in the high 16 bits of the flat `instance_index` varying (`kit_instances::kit_flat_tag`); the low bits keep the season tag, and every season read masks them.
- `kit_material.wesl`'s `pbr_input_from_kit_arrays` copies bevy 0.20's `pbr_input_from_standard_material` (its non-bindless, non-meshlet branches) with each 2D map sample made with the same `textureSampleBias` on the member's layer. The prepass (alpha discard, unique normal map) and the masks hooks sample the arrays the same way. Same texels, same sampler, same expressions, so the pixels match. `crates/hex-render/tests/bevy_prepass_tripwire.rs` pins the upstream file.

### LODs, bands and alpha-masked pieces

Each group has a merged mesh per LOD holding the members present at that LOD. Its (group, LOD) draw takes the instances each member draws at that LOD. Since members share a LOD pattern, every instance's LOD is what its own slot would pick. A band draw is taken when any member's part lies in a band, and a whole part's dither level is 0, as for a single slot. Alpha-masked families group only with the same cutoff and draw in the `AlphaMask3d` phases. Their prepass and shadow passes discard on the array's albedo alpha.

### O4

O4 is unchanged and runs first. Shared groups take O4's output as their units, so a coalesced group's merged mesh joins a shared group whole, with its slot colours and roughness kept in COLOR_0. `kit_ablate=shared` (native flag and web key) turns shared groups off for a same-build comparison.

## Results

(Native: `--size 1600x1000` for the scatter worlds and the 2,066-tile save at 2560x1440 with grass off, as `make shots-scatter` and `e2e/perf-close-camera-native.mjs`; draws over every pass and cascade as `check.mjs` counts them; kit vertices summed over views from `diag.kit_queue`.)

RESULTS_TABLE

## Evidence

- `make thumbs`: byte-identical to `main`, run twice. Negative control: tinting `KIT_SHARED` fragments red for one run changed 63 thumbnails and the contact sheet (forest, meadow, farm, river bends and springs, rail and road tiles with wildflowers), so the thumbnails do draw through the shared groups.
- `make shots-scatter`: SHOTS_LINE
- `make web-scatter` (GPU Chromium, WebGPU clamped to 16 sampled textures): WEB_LINE
- Unit tests: `kit_instances::shared_groups_merge_where_the_waste_is_worth_a_draw`; `play::shared` stems.

## MiniMac

MINIMAC
