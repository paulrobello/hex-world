# crater (P6): owner review

Status: built and gated on the agent branch, pending the owner. Nothing here is an owner approval.
References: `assets-source/refs/crater/` (approved PQ16, 2026-12-21; ref-1 the dry bowl, ref-2 the
pool, ref-3 bowl depth only).

## What was built

- **Piece `crater`** (kind base, pack hero): `scripts/blender/kit/crater.py` through the family file
  `scripts/blender/kit/_crater.py`, which drives the massif pipeline (`_massif.build`) as `_hills.py`
  does, without editing either approved helper. A slightly off-round bowl 19.6 m across at its rim
  crest, its floor 3.51 m under the meadow, a low raised rim up to 1.0 m, grassy inner slopes broken
  by eight granite ledges (the long ones split by a joint), a flat grassy floor; the six edges are
  plain Meadow at the tile's level. LOD0/1/2 3569/1713/471 tris; one 1024 atlas, the rock at
  48.1 px/m (scoped floor 45 px/m in `kit_gate.rs`); granite, moss and lichen are the massif and
  peak granite shader (A55), its moss band moved to the bowl's depths.
- **Tile `crater`** (`data/tiles/crater.ron`): six Grass edges, Meadow's five scatter rules at
  Meadow density per m² of free grass (the third single-tile landform, `scatter::LANDFORMS`),
  `look_period: Some(6)`, raisable.
- **Runtime:** walker obstacles are the six visible rock islands' hulls (99 m², measured on LOD0 by
  `walk_measure.py`, rows in `data/pieces.ron` `footprint_obstacles`); the walker walks over the rim
  and down to the floor without a refused step (steepest grass under gradient 2), and stops at a
  ledge or reaches the floor. Grass and scatter keep off the rock and scree (`excluded_slot`).
  All-Grass edges carry no lanes, so no road or car crosses the bowl. The rise carries the bowl
  like any base. Not tunnel cover. Thumbnails await the M6 run (`AWAITING_THUMBNAILS`).

## Evidence

- `review-sheet.jpg`: ref-1 beside the in-engine play, bowl, rim, floor and level-1 shots
  (`review_sheet.py`).
- In-engine shots (`make shots-crater`, `crater-shots.json`, MiniMac, load 14.62 before and 9.80
  after): `crater-overview`, `crater-play`, `crater-bowl`, `crater-rim-low`,
  `crater-floor-ledges`, `crater-from-forest`, `crater-seam-low`, `crater-raised-play`,
  `crater-raised-low`, plus `crater-world-state.json`.
- Six-view kit renders: `assets-source/kit/crater/renders/`.

## Pool variant (ref-2): not built, options for the owner

The pool is a separate tile and piece, `crater_pool`, not a hero variant: `hero_variants` swap hero
prop slots, not the base, and a tile's water comes from its definition (`water_kind`), so a
variant cannot carry water. The bowl form exists (`_crater.FORMS["crater_pool"]`: the floor 0.47 m
higher, a basin 8 m across cut into it, its bed on the scree slot, so no runtime grass under the
water); a skip-bake spike built it (LOD0/1/2 3637/1713/470, floor -3.47 m, waterline -3.03 m,
written to its bake report as `poolWaterlineM`). Its generator is not committed, because the
orphan gate refuses a generator without a manifest entry; it is `crater.py` with the id
`"crater_pool"` in the `_crater.build` call. What is missing is engine water, which no current
water kind can give:

- `water_kind` returns water only for River networks and Ocean edges. A River node makes a spring,
  whose surface is fixed at `water_y(level)` = level − 1.4 m and whose stream must run to a River
  edge; a crater pool is 3 m under the meadow with no outflow.
- Every water consumer reads the surface as `water_y(level)`: the walker's wading, grass's water
  margin, boats, fish and boids, the rise's water fill and the ghost.

| Option | What it is | Cost | Risk |
|---|---|---|---|
| O1 | A new `WaterKind::Pool` with its own surface height (the waterline as an offset under `water_y`, carried in UV_1.x as `water_lift` already is), an analytic bowl bed matched to the kit within 0.03 m, still water (flow 0, river weight 1 as the spring pool), and each consumer taught the per-kind level | A focused Rust slice in `water/tiles.rs`, walk, grass, boids and rise, about half a day with gates and a water-contract section | Touches the shared water layer; every consumer that assumes `water_y(level)` must be found |
| O2 | The pool as a baked still-water mesh on the piece (a flat glossy slot), no engine water | Small: one more slot and material | Breaks the water contract (§5: the engine draws all water): no waves, reflections or wading, and a second water look |
| O3 | Defer the pool; ship the dry crater only | None now | ref-2 stays unbuilt |

Recommendation: O1, as its own card after the dry crater is approved.

## Owner questions

- **CR1. Depth.** ref-1 asks for about 4 m below the meadow; the floor is 3.51 m down, because the
  base gate reads the lowest LOD0 vertex as the skirt bottom (-4 m) and the rock and floor must
  stay above it. Accept 3.5 m (a), or deepen the skirt for this piece (b: a gate change)?
- **CR2. Width.** The rim crest is 19.6 m across (the brief: about 22 m), which keeps about 2 m of
  plain meadow past the outer flank inside the 27.7 m hex. Accept (a) or widen to 22 m with the
  rim's outer flank meeting the border band (b)?
- **CR3. Loose boulders on the floor.** ref-1 has boulders on the bowl floor. The crater uses
  Meadow's scatter at Meadow density, so few land on the floor. Keep (a), or add a bowl-floor
  boulder band as a runtime scatter rule (b: a `scatter/bands.rs` band, as the peak's pines)?
- **CR4. Ledges.** Eight flat-topped granite ledges, the long ones jointed in two, round the upper
  inner slope. Accept the count and placement (a), or fewer and larger blocks as ref-1's far wall
  (b)?
- **CR5. Pool.** Choose the pool table's O1, O2 or O3.
