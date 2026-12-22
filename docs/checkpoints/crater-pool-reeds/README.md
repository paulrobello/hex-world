# crater_pool shore (P6, owner CPQ5 b): owner review

Status: owner-approved 2026-12-22 (`docs/review/2026-12-20-owner-queue.md`: "approved go with all
recomended options"): RPR1 O1, RPQ1 O1, RPQ2 O1, RPQ3 O3 (about double the reeds, applied and
re-shot here).

**RPQ3 O3 is applied but not yet re-shot or re-gated.** The reed density is 1.2 on this branch, and
the tests and local checks pass on it. The shots, `review-sheet.jpg`, the six `crater_pool` thumbnails
and the MiniMac `make checkall-ci` below are still from the density-0.6 build (`739bcdd`, before the
rebase): MiniMac carried other agents' perf-precip measurements from 12:32 to past 13:20, so the
re-shoot, `make thumbs` and `make checkall-ci` wait for a clear window. Decision: owner CPQ5 b
(2026-12-22, `docs/checkpoints/crater-pool/README.md`): "add a reed and pebble band as a runtime
scatter rule, never baked", after ref-2 (`assets-source/refs/crater/ref-2.jpg`), which shows reeds
and stones at the pool's edge.

## What was built

- **Pool shore band** (`crates/hex-play/src/play/scatter/bands.rs` `pool_band`). On a tile with a
  still pool (`TileDef::pool`), the river's reed clumps (`river_reeds`, `_b`) and the beach's pebble
  clusters (`beach_pebbles`, `_b`, `_c`) stand at the water's edge. No new mesh was authored, and
  nothing is baked into the tile.
  - A centre stands within 1.3 m past the waterline radius (`POOL_REACH`), on a height band over the
    waterline: reeds 0.10-0.36 m, pebbles 0.08-0.30 m. This is how the river bank's reeds are placed
    (`bank_band`), measured from the pool's waterline instead of the river's.
  - The whole footprint (centre, rim and half rim at the largest scale) stands at or above the
    waterline. Its rim point nearest the water rests on the pale gravel margin
    (`crater_pool_scree`). Nothing stands in the water, so the walker still wades the pool.
  - Reeds lie along the bank's contour, as on a river. Pebble clusters take a free yaw.
  - The gravel margin is only 0.65-0.95 m wide, narrower than a reed stand's 0.83 m reach. A piece
    therefore sits on the gravel at its water side and reaches back onto the grass at its centre:
    about a third of centres are on the gravel itself.
- **Rules** (`data/tiles/crater_pool.ron`). `river_reeds` at density 1.2 (owner RPQ3 O3: about
  double the first 0.6) and `beach_pebbles` at 1.0 are appended after Meadow's five rules, so every
  Meadow dart keeps its place. Over 64 seeds a pool averages 7.3 reed clumps (4.0 at 0.6) and 6.5
  pebble clusters (6.7 before), 94% of the planned count. The margin is close to full there:
  density 1.35 and 1.45 place 7.6 and 7.8 reed clumps and squeeze the pebbles to 6.1, so 1.2 is
  where the doubling stops costing pebbles.
- **Floors** (`data/pieces.ron`). `river_reeds` and `beach_pebbles` list `crater_pool_scree` and
  `crater_pool_cap` (`POOL_FLOORS`). The river and beach bands are switched off on a pool tile
  (`river_band`, `coast_band`), and no tile without a pool takes the pool band.
- **Tests** (`crates/hex-play/src/play/scatter/tests.rs`).
  - `pool_shore_dressing_stands_on_the_dry_margin`: every band instance lies inside the ring, on
    its height band and on the pool's floors. Its whole footprint is out of the water, its water
    side is on the gravel, and reeds lie along the contour.
  - `landform_scatter_matches_meadow_density` now holds the new rules to the pool's floors.

## Evidence

- `review-sheet.jpg` (`review_sheet.py`): ref-2 beside the new low shore frames, then before and
  after pairs from the same cameras. The before frames are `docs/checkpoints/crater-pool/`'s, which
  `make shots-crater-pool` rendered at `df3c5b1` on MiniMac with the same world and cameras.
- In-engine shots on MiniMac (`make shots-crater-pool-reeds`, `crater-pool-reeds-shots.json`),
  exit 0, 1-minute load 14.31 before and 9.37 after:
  - The same cameras as the crater pool set: `crater-pool-reeds-play`, `-bowl`, `-close`,
    `-shore-low`, `-beside-dry` and `-raised-play`.
  - New frames: `crater-pool-reeds-shore-south` and `-shore-west` (low across the pool) and
    `crater-pool-reeds-ring` (over the whole margin).
  - `crater-pool-reeds-world-state.json`: `assets.failed` is empty and no pack is waiting. Scatter
    drew 1186 pieces, against 1164 before. The difference is exactly the 22 band pieces on the two
    pools (8 reed clumps, 14 pebble clusters). Every other piece's `drawn_by_piece` count is
    unchanged.

## Gates (density 0.6 build, before RPQ3 O3)

- Local (macdaddy, tests only): `cargo test -p hex-play --lib` 470 passed, `cargo test -p hex-core`
  passed, clippy `-D warnings` and `cargo fmt --check` clean, `make shots-test` OK, `make ui-schema`
  regenerated `web/ui/src/bridge-schema.json` for the new rules.
- MiniMac (M6, the thumbnail reference), 1-minute load before and after:
  - `make shots-crater-pool-reeds`: exit 0 (14.31, 9.37).
  - `make thumbs`: exit 0 (9.50, 3.11). Only `assets/thumbs/crater_pool-r0` to `-r5` and the
    contact sheet changed; `assets/thumbs/manifest.json` and every other tile's thumbnails did not.
  - `make checkall-ci` at `739bcdd`: exit 0 (2.20 before, 42.01 after from the gate's own build),
    initial download 23.73 MiB of 30 MiB.

## Owner questions

- **RPQ1. Pebble size.** The beach pebble clusters are small (stones 0.07-0.18 m) and dark. They
  read in the low shore shots but are hard to see from the play camera. ref-2's stones at the
  water are fist to football sized.
  - a: keep the beach pebbles.
  - b: use the river's bank stone clusters (`river_stones`, 1.05-1.3 m reach) at the edge too.
    They are walker obstacles (`walk: Obstacle`), so they would ring part of the shore with rocks
    the walker steps around.
  - c: a new, larger and paler pebble cluster for the pool edge. This is a kit piece.
  - **Recommended: a.** The brief asked for existing pieces, and b would block the walker's path to
    the water.
  - **Owner 2026-12-22: O1 (a), keep the beach pebbles.**
- **RPQ2. Reeds over the water.** Every reed clump stands with its whole footprint above the
  waterline, so the reeds sit just back from the water. In ref-2 the grass clumps root right at the
  water's edge, with leaves over it.
  - a: keep every footprint dry, as the brief asked.
  - b: let a reed stand's centre sit on the gravel at the waterline, with its outer stems over the
    water (only the centre dry).
  - **Recommended: a.** It matches the rule that nothing stands in the water, and the reeds already
    read at the edge in `crater-pool-reeds-close` and `-shore-south`.
  - **Owner 2026-12-22: O1 (a), keep the reed footprints dry.**
- **RPQ3. Density.** Each pool averages about 4 reed clumps and 7 pebble clusters (density 0.6 and
  1.0). The two pools in the shots drew 8 clumps and 14 clusters together.
  - a: keep it.
  - b: fewer, a seeded 0 to 4 per pool, as the river tiles do.
  - c: more reeds, about 6 a pool.
  - **Recommended: a.** It is close to ref-2's handful of clumps, and the band is narrow enough
    that more would crowd the edge. The orchestrator recommended "about double the reeds so the
    edge reads from the play camera" (queued as O3).
  - **Owner 2026-12-22: O3, about double the reeds.** Done: reed density 0.6 to 1.2, about 7.3 reed
    clumps a pool (was 4.0), pebbles 6.5 (was 6.7). See What was built, Rules.
