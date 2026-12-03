# Far-cascade shadow proxies (design, 2026-12-02)

Card: "Large worlds: far shadow cascades draw every slot at up to three LODs". Owner A51 option, approved to start 2026-12-02: a coarser per-chunk shadow mesh, built once rather than per frame.

## Problem and history

A shadow cascade casts each settled kit part at the part's main-camera LOD, one draw per (slot, LOD). A far cascade covers a large part of the world, so it draws every slot at up to three LODs. On the 2,066-tile save (`docs/perf/post-arc001-2026-10-16/local-world.hexworld`), the close camera drew 1,535 native draws on `041ad32`, 717 of them in cascades 2 and 3.

The per-cell cascade skip (2026-10-27, PRD 9.1) has since taken that camera to 1,328 draws, with cascade 3 down to 538 tiles and 3.1 M indices. So most of the far-cascade work left is in cascade 2. Phase 2 re-baselines on current main, and this design promises a mechanism, not a number.

Two runtime rules were built and rejected (PRD 9.1, `docs/checkpoints/far-cascade-lod/`):

- The one-LOD pin (`e06edcf`) and the far-cascade clamp (`d8cd4cd`) both cut draws by raising some parts to a finer LOD. That added shadow triangles (up to 2.8 times the indices), and on MiniMac they ran 1 to 7 ms slower.
- A third rule (LOD1 in cascade 2, LOD2 in cascade 3) changed 129 tile thumbnails. The thumbnail camera sits 108 m from its tile, which is inside cascade 2's read range.

**In short (measured 2026-12-03, `docs/perf/shadow-proxies-2026-12-02/`):** owner O4 chose bigger proxy chunks and a 150 m default. 169-hex chunks were picked from the exploratory census (fewer draws than 331 over both cameras, the same shots). On the 2,066-tile save that cuts draws from 1,406 to 1,316 at the close camera and from 941 to 814 at the overview, and cascade 2 and 3 indices by 7 to 16%. The web overview frame is 0.40 ms faster (close unchanged), native frame time is unchanged, thumbnails are byte-identical, and far shadow edges change in a few hundred pixels (owner review pending). `off` builds no proxies. The first version, 19-hex chunks at 405 m: at that threshold the shadow maps are byte-identical, but far-cascade draws rise (2,066-tile close camera 1,406 to 1,460, overview 941 to 1,052) and frame time does not change. At 150 m, draws fall to 1,350 and 876, cascade 2 and 3 indices fall 6 to 16%, the web frame is 0.14 to 0.43 ms faster, and far shadow edges change slightly, which needs owner review.

Card criterion 1 is met only for cells past the threshold. In cascade 2 from 86 to 150 m, cells keep casting each slot at its main-camera LOD, LOD0 or LOD1 (at the first version's 405 m, cascade 2 from 86 to 405 m and cascade 3 from 371 to 405 m kept up to three LODs per slot).

So a new rule must:

- never cast a part at a finer LOD than it casts today,
- cut draws below one per slot, and
- leave every caster within about 150 m of the camera alone.

## Cascade read ranges in play

Play uses 4 cascades to 2,000 m, with the first ending at 25 m and bevy's default overlap of 0.2. The bounds are 25, 107.7, 464.2 and 2,000 m. A fragment reads cascade *i* from 0.8 × bound(*i* − 1) up to bound(*i*) (`cascade_sampled`):

| Cascade | Read range |
|---|---|
| 2 | 86 to 464 m |
| 3 | 371 to 2,000 m |

The LOD bands are LOD0 below 145 m, LOD1 from 155 to 395 m, and LOD2 from 405 m on.

## Design

### Proxy chunks

- **Grouping.** Settled kit cells (one per tile) group into 169-hex chunks (`hex_render::chunks::chunk_center(cell, 169)`, radius-7 super-hexes; `PlayChunks::dirty` groups by 19). The first version used 19-hex chunks. A far cascade's proxy draws are at least one run per chunk it reads, so bigger chunks mean fewer draws (R5).
- **Groups.** Each chunk has one proxy mesh per shadow-pipeline group. A group is a (cull mode, depth bias) pair from the slot's `StandardMaterialKey`, so each part casts with the raster state it uses today.
- **Contents.** The world-space, positions-only geometry of every eligible part in the chunk. Each part contributes the mesh that draws its slot's LOD2 range: `slot_lod_map(slot)[2]`, taken through the coalesced family's `meshes_of`.
- **Layout.** Cells are laid out in `(q, r)` order, and each cell records its index sub-range, so a draw can take any run of consecutive cells.
- **Welding.** Vertices weld on exact equal world-space bits. No positions move, so the geometry is the LOD2 mesh's own.

A slot is **eligible** when its material has all three of these properties:

- It is opaque (`AlphaMode::Opaque`, so no `MAY_DISCARD`).
- It has no wind flag (`FLAG_WIND_TREE` or `FLAG_WIND_PLANT`). The owner kept foliage sway in every cascade (PRD 9.1, the sway-cut bullet), and a static world-space proxy cannot sway.
- It has a LOD2-range mesh.

Masked and swaying slots, mostly trees, reeds and wildflowers, keep their per-slot draws.

### Where and when proxies are built

They are built in hex-play's `chunks::rebuild`, which runs once per settle wave, not per frame, and are cached per chunk centre. Each chunk carries a content signature: a hash of each eligible part's mesh id, group and world-transform bits, in order. A chunk is re-merged only when its signature changes, so placing a tile rebuilds one or two chunks.

The proxy meshes are `RenderAssetUsages::RENDER_WORLD`. The main world keeps no CPU copy, because a re-merge reads the cached parts and the kit's LOD meshes, which the main world already holds.

### How cascades 2 and 3 select a proxy

Each frame the queue marks a cell **proxied** when all four of these hold:

- the proxy is on (`shadow_proxy` is not `off`),
- no debug LOD is forced,
- the cascade index is 2 or more, and
- the cell's nearest part origin is at least the threshold away from the main camera. That distance is measured the way `kit_chunk_lod` measures it.

In a proxied cell, the eligible slots' parts leave `kit_view_ranges` for that cascade. Their shadow comes from the chunk's proxy instead.

The proxy draws are the runs of consecutive proxied cells that also pass the cascade's frustum test and its per-cell cascade mask. Each run is one `draw_indexed` of its index sub-range. The cell granularity keeps the per-cell skip's triangle cut. A chunk is never drawn whole because one of its cells is read.

The default threshold is 150 m (owner O4, 2026-12-03). The first version defaulted to 405 m, the end of the LOD1-to-LOD2 band:

- A proxied cell's parts all cast LOD2 there today. The proxy draws the same triangles from the same LOD2 meshes, so the shadow maps match to float rounding.
- Triangles do not change.
- Draws rise (measured). A slot's far cells already share one instanced (slot, LOD2) draw, and the proxies split them over 127 chunks, one draw per run of visible cells. At the close camera, cascade 2 loses 35 slot draws and gains 68 proxy runs.

Lowering the threshold is the triangle lever. Cells between the threshold and 405 m then cast LOD2 instead of their LOD0 or LOD1, so far-cascade triangles fall, and their slot draws go away too. At 150 m the 108 m single-tile thumbnail camera is inside the threshold, and the 320 m mega-tile thumbnails force LOD0, which turns the proxies off, so thumbnails cannot change by construction (measured: all 249 byte-identical).

### Draw path

The draw path reuses the instanced kit machinery, so the shadow pipelines stay identical:

- **Pipeline and shader.** The same `KitPrepassPipeline` and `kit_prepass.wesl` (`KIT_INSTANCED`). With positions only, the pipeline defines only `VERTEX_POSITIONS`, the wind branch compiles out (no `VERTEX_UVS_B`), and `UNCLIPPED_DEPTH_ORTHO` emulation on the web works unchanged.
- **Records.** One identity record is appended to the instance records. One zero metadata entry is appended to the (slot, LOD) metadata, for the uncompressed positions.
- **Material.** Group 3 binds the material of one eligible slot of the proxy's group. Opaque depth-only shadow pipelines never sample it.
- **Draw entities.** Each proxy is a `KitShadowProxyDraw` entity, binned in the `Shadow` phase as a `NonMesh` item with its own draw-function id from the `Shadow` registry.
- **Bin key.** The key sorts after the slot draws (family `u32::MAX`).
- **Unqueue.** The entity is unqueued every frame like the slot draws.

### Switch and census

- **Switch.** The new `shadow_proxy` flag (native `--shadow_proxy`, URL `?shadow_proxy=`) takes `off` or a threshold in metres, and defaults to 150. With `off`, `chunks::rebuild` builds no proxies and marks no slot eligible, so it costs no memory or merge time, and the ranges equal today's exactly, which gives a same-build A/B.
- **Census.** `diag.kit_queue` (`HEXW_KIT_QUEUE`) reports `proxy_draws` and `proxy_indices` per view. They are counted in that view's `draws` and `indices`. It also reports the number of proxies and their GPU bytes.
- **Pass census.** In the `diag.passes` census, a proxy item's `non_mesh` entry counts its runs in that cascade (`KitProxyRuns`), so the draw totals the perf harnesses and the scatter gate read stay true.
- **Readiness.** A cell is proxied only once every proxy holding it has its mesh and material on the GPU. So when a placement re-merges a chunk, that chunk keeps its slot draws until the new mesh can draw, and far shadows never drop out.

## Memory

The proxies hold the eligible LOD2 geometry of the whole world, because selection is per frame and any far cell may be read. GPU cost is 12 bytes per welded vertex plus 4 bytes per index. Welding drops the normal and UV seams of the LOD2 meshes.

An estimate puts the world's LOD2 geometry at about 10 M indices. It extrapolates the clamp census of 2026-10-26: 14.3 M indices over 37,922 cascade-3 instances at LOD1-2, scaled to the world's roughly 41,000 instances at LOD2. That is about 40 MB of indices, plus the vertices, before eligibility removes masked and swaying foliage. Phase 2 reports the real figure (`proxy_bytes`).

The re-merge builds one chunk at a time, so the transient heap is one chunk's buffers. The main world keeps no copy.

## Risks

- **R1 Coverage.** Trees, reeds and other swaying or masked slots stay per slot. If they dominate the far cascades' draws and indices, the gain is bounded. The coverage share is the difference in per-slot far-cascade draws and indices between `shadow_proxy=off` and the default, read from `kit_queue`.
- **R2 No gain at 405 m (happened).** At the default threshold the proxies add draws and cut no triangles. MiniMac frame time was unchanged (web overview −0.17 ms, native +0.11 ms, both within run spread). The gain needs the lower threshold, which changes far shadows from LOD0 or LOD1 to LOD2 for cells between it and 405 m.
- **R3 Settle-time cost.** A world load merges every chunk once, about 10 M indices. On the web this is a one-time cost of perhaps hundreds of ms at load or pack arrival. A placement re-merges one or two chunks. Phase 2 times it.
- **R4 GPU memory** (see Memory).
- **R5 Per-run draws (happened).** Proxy runs outnumber the slot draws they replace whenever the proxied cells already cast LOD2. Exploratory 169- and 331-hex chunks cut the runs (150 m: 1,316 and 814 draws against 1,350 and 876). O4 adopted 169 hexes.

## Tests (criterion 1, for cells past the threshold)

The tests are pure functions next to `kit_view_ranges`:

- A far cell's eligible slots leave cascades 2 and 3 and are covered by proxy runs.
- Cascades 0 and 1 and the main view are unchanged.
- Masked and wind slots stay per slot.
- A cell at 108 m is never proxied at the default threshold.
- Consecutive proxied cells coalesce into one run, and a culled cell splits a run.
- With `shadow_proxy=off`, the ranges equal today's.
- A proxy whose mesh is not on the GPU yet leaves its cells on their slot draws.

hex-play tests cover the proxy build:

- Geometry is merged in world space from the LOD2-range mesh.
- Welding is exact.
- A no-LOD2 slot is ineligible.
- An unchanged chunk keeps its mesh handle across a rebuild, and a changed one is re-merged.
- With the proxies off, a rebuild builds no proxy and marks no slot eligible (`proxies_off_builds_no_proxy`).

hex-render's `every_tile_lands_in_exactly_one_compact_chunk` covers the 169-hex grouping: each tile in exactly one chunk, within radius 7 of its centre, and interior chunks full.

## Phase 2 results (MiniMac, 2026-12-03)

All in `docs/perf/shadow-proxies-2026-12-02/README.md`. In brief:

- **Shots.** 405 m is byte-identical to `off`. 250 m changes 533 and 1,762 pixels (max 10 of 255), 150 m 9,450 and 7,109 (max 16, 52 over 8).
- **Thumbnails.** All 249 are byte-identical between main and the branch.
- **Memory and merge.** 19.3 MB of proxies and about 51 ms of native merge time over the load's settle waves. They were built even with `shadow_proxy=off` (O4 stops that).
- **Frame time (web, overview).** 405 m −0.17 ms, 250 m −0.31 ms, 150 m −0.43 ms mean (−1.0 ms p95). Natively, 405 m against main is +0.11 ms.

## O4 results (MiniMac, 2026-12-03)

169-hex chunks, 150 m default, the branch's default against its own `off` (`docs/perf/shadow-proxies-2026-12-02/README.md`, O4 section, and `o4/`):

- **Draws.** Close camera 1,406 to 1,316 (−6.4%), overview 941 to 814 (−13.5%). Cascade 2 and 3 indices 8.93 M / 3.14 M to 7.96 M / 2.89 M (close) and 7.18 M / 4.01 M to 6.00 M / 3.75 M (overview).
- **Off.** 0 proxies, 0 bytes, no merge, and draws and indices equal to main's.
- **Memory and merge.** 19 proxies, 19.10 MB. The load merged them in 56 ms natively over four settle waves (28.0 ms the longest).
- **Shots** (against `off`). Above the run-to-run noise of 2 of 255, 11 pixels change at the close camera and 829 at the overview (max 10 and 16 of 255, 1 and 52 over 8 in luminance), all specks on far shadow edges. Owner review pending.
- **Thumbnails.** All 249 byte-identical with main.
- **Frame time.** Web overview −0.40 ms mean (4 of 5 rounds), −0.44 ms p95; web close +0.04 ms. Native close −0.07 ms and overview +0.02 ms, unchanged within run spread.
