# Tundra rim tufts: evidence

`sedge_tuft` and `sedge_tuft_b` are low clumps of dull olive sedge that stand where the tundra's moss meets the grass (the owner's follow-up to the tundra, TUQ4 O1). Owner approved 2026-12-25 (TTR1, TTQ1, TTQ2, all O1). `sheet.jpg` holds the stills, ref-1 first, each "before" from the base commit's build at the same camera. Regenerate the stills with `make shots-tundra-tufts` and the sheet with `sheet.py`.

## Why new geometry and not the straw in olive

The straw's meshes sample an atlas in the desert pack, which a tundra does not load, so a tint on them is not possible. The straw's helper code is reused (`_sedge_tuft.py` takes the atlas layout, the tone ramp and the wind from `_straw_tuft.py`, which is not edited). The cards are new and took six rounds. The first four read as crossed sticks, mushroom caps or solid lumps at one of the game's distances, the fifth settled the shape, and the sixth lightened it because the rim hardly showed from 109 m. The final tuft is a low solid body with three tiers of narrow fans, drawn with 74 coarse blades so they survive the four to five mip levels the atlas drops at 26 to 49 m.

## Placement

The rule is the straw's rim rule (`docs/checkpoints/straw-tuft/README.md`) with a tundra row. It is the last rule in `data/tiles/tundra.ron`, and tests prove that no other prop moved, that the straw's own layout is unchanged, that an edge under `tundra_tundra_edge` has no tufts, and that the same tufts return when the neighbour goes. The band runs 1.2 m into the green and 2.8 m into the moss. 12.5% of the open rim is bare, against 44% on the desert.

## Against ref-1

- One tile from the play camera (49 m): a ragged olive rim of uneven depth that does not trace the hexagon.
- A group from the play camera (109 m): the rim shows as a pale broken line of clumps. It is still the weakest view, because each tuft is a few pixels wide.
- The tufts are 1.82 times as bright as the moss they cover at 49 m, 1.71 times at 109 m and 1.72 times from above (round five: 1.51, 1.43 and 1.45). In ref-1 they are about 1.3 times as bright (1.1 to 1.8, depending on the patch of moss), so the lighter tone was chosen to show from 109 m and not to match ref-1.
- At eye level the tufts look paler than ref-1's olive. That is the price of showing from 109 m.
- The blades are stiffer and coarser than ref-1's, and the rim is a little narrower.
- Winter: the tufts keep their colour under a light dusting, so they stand out against the snow more than anything else on the tile. Autumn turns them straw-coloured.

## Measured

MiniMac, 1600x1000, seed 1, the world of `tundra-tufts.json`, host load 2.4 to 7.9. The "with" build has this branch's final pieces and placement, the "without" build is `9721208`'s. 650 tufts stand in that world (354 `sedge_tuft`, 296 `sedge_tuft_b`), about 108,000 triangles if every one drew its LOD0. Every other piece's count is the same in both builds.

| View | Kit draws without | with |
|---|---|---|
| Group, play camera | 576 | 590 |
| Group from above | 565 | 579 |
| Meadow border, close | 381 | 391 |
| 180 m | 408 | 422 |
| 430 m | 456 | 472 |

Draws are instanced per piece and LOD, so more tufts add triangles, not draws. Frame time, the 21-tile tundra group from the high play camera (High tier, noon, four alternating pairs of launches of `docs/checkpoints/tundra/ab.mjs`, both builds with the one-sample moss swell, host load at most 6.5; `tuft-1440.json`, `tuft-4k.json`, where "before" is without the tufts):

| p50 (ms) | Without tufts | With tufts |
|---|---|---|
| 2560x1440 | 11.44 to 11.46 | 11.79 to 11.80 |
| 3840x2160 | 18.59 to 18.70 | 19.05 to 19.21 |

| Piece | LOD0, LOD1, LOD2 triangles | GLB bytes | Texture |
|---|---|---|---|
| `sedge_tuft` | 216, 92, 20 | 32,164 | one 512 px atlas, about 0.34 MB per KTX2 family |
| `sedge_tuft_b` | 108, 46, 10 | 20,880 | borrows `sedge_tuft`'s |

Flicker (`tuft_motion.py`, the share of a piece's own contrast that changes over 16 frames), camera held, then drifting 5 cm a frame. In brackets, the same change in brightness levels of 255:

| Piece | 60 m held | 60 m drift | 110 m held | 110 m drift |
|---|---|---|---|---|
| `sedge_tuft` | 0.103 to 0.114 (1.9 to 2.0) | 0.192 to 0.198 (3.4 to 3.6) | 0.099 to 0.106 (1.6) | 0.200 to 0.221 (3.1 to 3.2) |
| `sedge_tuft_b` | 0.098 to 0.100 (1.5 to 1.6) | 0.173 to 0.216 (2.7 to 3.3) | 0.098 to 0.109 (1.1 to 1.4) | 0.215 to 0.231 (2.6 to 2.8) |
| `birch_dwarf` | 0.102 (1.9) | 0.160 (2.9) | 0.113 (1.3) | 0.191 (2.1) |
| `boulder_frost_large`, `_small` | 0.034 to 0.054 (1.2 to 1.3) | 0.079 to 0.129 (3.0 to 3.1) | 0.056 to 0.074 (1.4 to 1.9) | 0.098 to 0.153 (2.8 to 3.3) |
| bare moss, no piece | (0.9 to 1.0) | (2.8) | (1.0) | (2.1) |

Held, a tuft's share is about the birch's. Drifting, it is up to 45% higher than the birch's, and about twice the straw's on the desert. In plain brightness the drifting tufts change by 2.6 to 3.6 levels, against 2.1 to 2.9 for the birch, 2.8 to 3.3 for the boulders and 2.1 to 2.8 for the bare moss.

## In the browser

`make web-smoke` places no tundra tile, so a meadow and three tundras were drawn in GPU Chromium in summer and winter, with the device limited to 16 sampled textures a stage: 162 tufts drew, with no console or WebGPU errors.

## Placing and removing a neighbour

The stills before a neighbour is placed and after it is removed differ in about 1% of their pixels. A difference image shows the change along the blades of the grass, the sedge and the desert's straw alike, and no whole tuft or prop, which fits the wind having moved on between the two stills. The placement test shows that the tufts come back exactly.
