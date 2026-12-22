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

## Pool variant (ref-2)

Owner CR5 O1 (2026-12-21) chose the engine pool. It is built as its own tile and piece,
`crater_pool`, sharing the picker's Crater entry with this dry crater (`hero_variants` swap prop
slots, not the base, and a tile's water comes from its definition). The engine draws its water
as `WaterKind::Pool` (water contract §3c); the kit base holds the engine's analytic basin. Build
notes, shots and owner questions: [`docs/checkpoints/crater-pool/`](../crater-pool/README.md).
The sketch `_crater.FORMS["crater_pool"]` (floor 0.47 m higher, a flooded hollow) was not used:
its shore wandered ±0.10 m round the waterline (`assets-source/kit/crater_pool/friction.md` 1).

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
- **CR5. Pool.** Answered O1 (2026-12-21): the engine pool, built as `crater_pool`.
