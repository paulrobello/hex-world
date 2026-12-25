# Straw tufts: evidence and how to use the rim rule

`straw_tuft` and `straw_tuft_b` are low clumps of dry straw that stand where a tile's grass thins into its open ground (the owner's follow-up to DEQ1 O1). Owner approved 2026-12-24 (STR1, STQ1, STQ2, all O1). `sheet.jpg` holds the stills, each "before" from the base commit's build at the same camera.

## Why a piece and not thicker blades

The runtime grass thins from 16 m and is gone at 58 m from the camera (`grass.rs` `THIN_START`, `FADE_END`, at the default grass distance). The two play views on the sheet stand 49 m (one tile) and 109 m (a group) from their subject, so no change to the rim's blades can show in the group view, and little of it in the other. No still was made, because the distances settle it.

## Using the rim rule on another tile

The rule places a piece family along a rim. Nothing in it names the desert except two table rows.

1. `rim_line(def, p)` (`scatter/bands.rs`): add an arm for the tile's biome that returns how far from the border the grass gives way to the open ground on the ray through `p`, with no edge covered. The desert returns `SandRim::default().contours(p)[1]`.
2. `RIM_FLOORS`: append the base's `_rim` and `_edge` slots. `excluded_slot` refuses both suffixes otherwise.
3. `data/pieces.ron`: add those slots and the base's open-ground slot to the piece's `floor_slots`.
4. `rim_band(piece)`: a family has a `RimBand` row: `out` and `inner`, metres past the line toward the border and toward the middle (the straw's are 0.6 and 2.1), then `clump`, `taper` and `thin`, which set how much of the rim stays bare, how a clump's depth varies and how the inner side thins. A new family needs its own row, so tuning it never moves another's tufts (`rim_tufts_move_no_other_prop`).
5. `data/tiles/<tile>.ron`: append `(piece: "straw_tuft", density: ...)` **last**, so the rules before it keep their draws. Density counts per 100 m2 of the whole cap (665 m2), not of the rim.

Covered edges need nothing: `covered_rim` reads any pair edge piece on the edge (`data/sockets.ron` `pair_edge_pieces`), `keep_open_rim` drops the tufts whose ground reaches into the sixth of the tile behind it, and `scatter::sync` redraws the tile when that changes. The filter runs after the darts, so the tufts on the open edges, and every other prop, stay where they were. The ghost applies it too.

`rim_keep` makes the clumps and gaps from the tile's seeded noise and the family's row, and thins them toward the middle so the inner side frays. The tundra's sedge is the second user (`docs/checkpoints/tundra-tufts/README.md`).

## Measured

MiniMac, 1600x1000, seed 1, the 16-tile desert world of `straw-tuft.json`, host load 3.5 to 5.5. The build is `192b1db`'s; the "without" build is `599b437`'s. 273 tufts stand in that world (134 `straw_tuft`, 139 `straw_tuft_b`), about 38,500 triangles if every one drew its LOD0.

| View | Kit draws without | with | of which camera | of which shadow |
|---|---|---|---|---|
| Group, play camera | 409 | 423 | 204 to 212 | 205 to 211 |
| Group from above | 397 | 407 | 204 to 208 | 193 to 199 |
| Meadow border, close | 325 | 335 | 130 to 134 | 195 to 201 |
| 180 m | 432 | 446 | 276 to 284 | 156 to 162 |
| 430 m | 432 | 448 | 290 to 298 | 142 to 150 |

The draws are instanced per piece and LOD, so more tufts add triangles, not draws. Frame time was not measured.

Flicker (`straw_motion.py`, the share of a piece's own contrast that changes over 16 frames), camera held, then drifting 5 cm a frame:

| Piece | 60 m held | 60 m drift | 110 m held | 110 m drift |
|---|---|---|---|---|
| `straw_tuft` | 0.067 to 0.075 | 0.110 to 0.114 | 0.040 to 0.054 | 0.081 to 0.100 |
| `straw_tuft_b` | 0.047 to 0.052 | 0.075 | 0.037 to 0.045 | 0.066 to 0.075 |
| `shrub_desert`, `_b` | 0.132 to 0.189 | 0.161 to 0.216 | 0.163 to 0.236 | 0.216 to 0.285 |
| `cactus_barrel`, `sandstone_small` | 0.036 to 0.040 | 0.091 to 0.104 | 0.041 to 0.048 | 0.103 to 0.128 |

| Piece | LOD0, LOD1, LOD2 triangles | GLB bytes | Texture |
|---|---|---|---|
| `straw_tuft` | 188, 72, 20 | 26,548 | one 512 px atlas, about 0.39 MB per KTX2 family |
| `straw_tuft_b` | 96, 38, 10 | 18,288 | borrows `straw_tuft`'s |
