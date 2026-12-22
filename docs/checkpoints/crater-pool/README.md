# crater_pool (P6): owner review

Status: built and gated on the agent branch. Owner answers 2026-12-22
(`docs/review/2026-12-20-owner-queue.md` on main): CPR1 approve after the teal rebake, CPQ1 b,
CPQ2 a, CPQ3 a, CPQ4 a, CPQ5 b as a follow-up card. The teal bed (CPQ1 b) is rebaked, re-shot and
gated, and the thumbnails are rendered (M6 MiniMac). CPQ2-CPQ4 keep what this branch built, and
CPQ5's reed and pebble band is built in `docs/checkpoints/crater-pool-reeds/`.
Decision: owner CR5 O1 (2026-12-21), "the ref-2 floor pool as a new engine water kind, its own
variant of the crater". References: `assets-source/refs/crater/` (approved PQ16; ref-2 the pool).

## What was built

- **Engine water kind `WaterKind::Pool`** (`crates/hex-play/src/water/tiles.rs`, water contract
  §3c). A tile's data may carry a still pool (`TileDef::pool`: centre, radius, waterline, depth).
  Its surface stands at its own waterline, not at the -1.4 m water level. The water is still: river
  weight 1 (no waves or swash, the river's absorption and the river's rain rings, not the sea's 10x
  rings), no flow. The bed is an analytic dish (`still_pool_height`). The walker wades it (0.5 m),
  fish count it as fresh water, boats skip it, and the ghost shows its disc in the river tint.
  The edges stay Grass, so the tile seams, places and sounds as land.
- **Tile `crater_pool`** (`data/tiles/crater_pool.ron`). Pool centre (0, -0.3), radius 3.8 m,
  waterline -3.0 m under the tile's level, 0.5 m deep at the centre. It has the crater's scatter,
  is raisable, and shares one picker entry, `craters`, with the dry crater (R steps between them).
  The dry `crater` is unchanged. Its thumbnails are rendered on the M6 MiniMac (`make thumbs`), and
  `AWAITING_THUMBNAILS` is empty.
- **Piece `crater_pool`** (kind base, pack hero). Built by `scripts/blender/kit/_crater_pool.py`,
  which drives the approved `_crater` without editing it. It keeps the crater's bowl and eight
  ledges, raises the floor to 2.7 m down and cuts the dish in. The basin is the engine's bed:
  198 LOD0 vertices sit 0.000 m off it, held by `kit_gate`
  `still_pool_bases_hold_the_engine_basin`, which also checks that the bake report records the
  tile's pool. The bed under the water bakes as teal granite gravel (CPQ1 b): the scree times
  `WET_TINT` (linear 0.26, 0.80, 1.0), baked sRGB (82, 134, 140), hue 186°. The wet line stays at
  the waterline and the geometry is unchanged (only the albedo maps changed). The bank eases to
  gradient 1, so the walker never meets ground steeper than its limit.
  - LOD0/1/2: 3615/1725/477 tris.
  - Rock: 42.6 px/m (scoped floor 40 px/m in `kit_gate.rs`).
  - Walker obstacles: 12 hulls, 94 m², measured with `walk_measure.py split`.
  - Friction log: `assets-source/kit/crater_pool/friction.md`.

## Evidence

- `review-sheet.jpg`: ref-2 beside the play, bowl, close, rain and beside-the-dry-crater shots,
  then a before and after row for the teal bed (`review_sheet.py`).
- In-engine shots, re-taken with the teal bed on MiniMac by `make shots-crater-pool` from
  `crater-pool-shots.json` at load 10.8 before and 5.12 after:
  - `crater-pool-overview`, `crater-pool-play`, `crater-pool-bowl`, `crater-pool-close`,
    `crater-pool-shore-low`, `crater-pool-beside-dry` and `crater-pool-raised-play` (level 1).
  - Under rain 0.6: `crater-pool-rain-play`, `crater-pool-rain-bowl` and
    `crater-pool-rain-close`.
  - `crater-pool-world-state.json`: no boats, `assets.failed` empty, two fresh-water fish regions
    with 0 fish.
  - The dark-bed shots from before CPQ1 b, kept for comparison: `crater-pool-play-before`,
    `crater-pool-close-before`, `crater-pool-bowl-before`, `crater-pool-shore-low-before`,
    `crater-pool-beside-dry-before` and `crater-pool-rain-close-before`.
- Look check, measured. Each value is the hue (degrees) and HSV saturation of a region's mean
  colour. The pool is an ellipse inside the water's edge, the granite a patch of a lit rock in the
  same frame, and ref-2's pool an ellipse over its water.

  | Region | Before (dark bed) | After (teal bed) |
  |---|---|---|
  | Pool, `crater-pool-close` | 106°, 0.07 | 185°, 0.46 |
  | Pool, `crater-pool-play` | 96°, 0.07 | 185°, 0.46 |
  | Granite, `crater-pool-close` | 65°, 0.07 | 65°, 0.07 |
  | Granite, `crater-pool-play` | 65°, 0.07 | 65°, 0.07 |
  | ref-2's pool | 180°, 0.35 | 180°, 0.35 |

  The pool is blue-green (160-200°), over six times as saturated as the granite, and 4-5° from
  ref-2's hue, on the first bake.
- Gates after the teal rebake, all on MiniMac with the 1-minute load before and after:
  `make kit-provenance` exit 0 (3.11, 13.01), `make kit-check` exit 0 (13.01, 11.91), `make thumbs`
  exit 0 (11.91, 3.26: only the six `crater_pool` thumbnails, the manifest and the contact sheet
  changed), and `make checkall-ci` exit 0 (3.26, 4.92).
- Six-view kit renders: `assets-source/kit/crater_pool/renders/`.

## Owner questions

- **CPQ1. Water colour.** The pool reads dark, still and charcoal over its wet gravel bed.
  ref-2's pool is clear teal-blue. The engine water is clear, so its colour is mostly the bed's.
  - a: accept the dark pool. Recommended, because it matches the brief's dark, still, reflective
    look.
  - b: tint the bed teal under the water. This is a bake change.
  - c: give still pools their own water tint. This is a shader term with a Rust mirror test.
  - **Owner 2026-12-22: b**, the teal bed, like the pool in ref-2. Done: the bed bakes teal under
    the water (see What was built and the look check under Evidence).
- **CPQ2. Rain on the pool.** The pool takes the river's rain rings, as asked. At play distance
  they are faint, because a 7.6 m pool is small.
  - a: keep the river rings. Recommended, as the card asked.
  - b: use the sea's larger rings on pools.
- **CPQ3. Picker.** The pool shares the Crater picker entry, and R steps from the dry bowl to the
  pool.
  - a: keep one entry. Recommended.
  - b: give the pool its own picker entry.
- **CPQ4. Fish.** A lone pool is a fresh-water fish region that gets no fish today.
  - a: leave it empty. Recommended.
  - b: give a small pool a few fish. This is a boids change.
- **CPQ5. Wet margin.** A pale gravel ring, 0.2 m above the waterline, edges the water. ref-2
  shows reeds and stones there.
  - a: keep it.
  - b: add a reed and pebble band as a runtime scatter rule, never baked. Recommended, as a
    follow-up card.
  - **Owner 2026-12-22: b.** Built: `docs/checkpoints/crater-pool-reeds/` (`scatter::pool_band`).
