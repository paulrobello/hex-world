# Shared scatter materials (owner A34 Q3, 2026-10-27)

Card: "Shared scatter materials: mixed river/beach/ocean world must fit 500 overview draws". Owner decision A34 Q3 starts A28 option O2: colour-only pieces share a material, textured pieces share texture arrays per variant group, and the scatter props of a group draw in one instanced draw per (group, LOD) instead of one per (piece, slot, LOD).

## Design

### Why a merged mesh, and why per-instance members

The instanced path (`crates/hex-render/src/kit_instances.rs`) draws one `draw_indexed` per (slot, LOD, band) per pass, binding the slot's mesh and material. A shared material alone saves nothing: two pieces still have two meshes. WebGPU has no real multi-draw (wgpu's `multi_draw_indexed_indirect` is one `drawIndexedIndirect` per entry on the web), and an indexed draw gives every instance the same index range. So a group draws one merged mesh holding every member's geometry, and each instance keeps only its own member's triangles:

- Every vertex of a group's merged mesh carries its member index (`ATTRIBUTE_KIT_MEMBER`, a `u32` at location 10).
- Every instance record carries its piece's member index in its spare word (`GpuKitInstance::_pad`).
- The vertex stage (`KIT_SHARED`, in `kit_vertex.wesl` and `kit_prepass.wesl`) compares the two first and sends a vertex of another member to a degenerate clip position (w = 0), before any other work. A triangle never mixes members, so the GPU drops the other members' triangles before rasterisation. The cost is the vertex fetch and the compare for those vertices.

That waste scales with the members' vertex counts, so groups are kept to variant families (the same piece stem, `tree_forest`, `_b`, `_c`) plus the small colour-only props, and the census (`diag.kit_queue`, instances times merged-mesh vertices) reports the vertices fetched before and after.

### Which pieces group

Candidates are the `prop` and `tree` pieces of one pack (scatter, B2 boundaries and the bank, beach and water props). Slots group when their built materials are equal apart from:

- base colour and roughness, which move into COLOR_0 as O4 does (`FLAG_SLOT_COLORS`, `FLAG_VERTEX_ROUGHNESS`);
- their texture images, when the group uses texture arrays (below);
- texture images with identical content (the constant 16-32 px masks of the colour-only props), which are the same texture to the sampler.

A group also needs the same LOD pattern (the O4 "chain" rule), the same vertex layout, no COLOR_0 already on the mesh, none of O4's excluded flags (animal, blossom, wet band, seabed), and no blending. The group key adds the piece stem for textured groups; colour-only groups (no unique maps) may join across stems inside the pack.

### Texture arrays

A textured group binds `KitArrayMaterial` instead of `KitMaterial`: StandardMaterial's uniform at binding 0 (so `pbr_bindings::material` keeps working), `KitParams` at 100, and four `texture_2d_array` bindings with their samplers at 110-117 (albedo, ORM, normal, masks) plus a per-member layer table at 118. That is 4 sampled textures against `KitMaterial`'s 6, so the forward pipeline stays at or under WebGPU's 16 per stage.

- One array per channel, with one layer per distinct member image. The members of a channel must agree on size, format, mip count and sampler, which is part of the group key (so `rock_small`, whose albedo is 512 px against `_b` and `_c`'s 1024 px, stays apart).
- The array is built in the main world when the pack arrives, by concatenating the members' already loaded image data (KTX2 BC7, ASTC or PNG, whichever family loaded), and uploaded once with `RENDER_WORLD` usage. Nothing is downloaded twice; the arrays cost GPU memory, measured below.
- The fragment reads its layers through the member index, which the vertex stage passes in the high 16 bits of the flat `instance_index` varying (the low bits keep the season tag, which the instanced path always writes as 0).
- `kit_arrays.wesl` (hex-render) holds the array bindings and a copy of bevy 0.20's `pbr_input_from_standard_material` (non-bindless, non-meshlet branches) with each 2D sample replaced by the same `textureSampleBias` on the member's layer. The prepass (alpha discard, unique normal map) and the masks hooks sample the arrays the same way. Same texels, same sampler, same expressions, so the pixels match.

### LODs, bands and alpha-masked pieces

Each group has a merged mesh per LOD holding the members present at that LOD, and its (group, LOD) draw takes every member instance whose part is at that LOD, as an O4 group does. Band draws dither the same way. Alpha-masked members group only with members of the same cutoff (their phase is `AlphaMask3d`), and the masked prepass and shadow passes discard on the array's albedo alpha.

### O4

O4 still merges the slots of a piece that is not in a shared group. A piece in a shared group gives its grouped slots to the group: slots of one piece with the same key land in the same merged mesh under that piece's member index, with their colours in COLOR_0, which is O4's merge done across pieces. `kit_ablate=shared` turns shared groups off for a same-build comparison.

## Results

(Filled in as measured.)
