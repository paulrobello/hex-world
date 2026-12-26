# Swamp rim tufts, paler sedge and frozen pools: evidence

The three look fixes the owner asked for after the swamp merged (SWQ6 O1, SWQ7 O1, 2026-12-25). Approved for merge by the owner 2026-12-26 (SWR2, SWQ9 to SWQ12, all O1). `sheet.jpg` holds the stills, each "before" from `0627fd5`'s build at the same camera, and `pair.jpg` ref-1 beside the engine before and after. The "after" stills also hold the peat's darker film (`docs/checkpoints/swamp/`, `glint.jpg`), merged into this branch later. The brightness figures below were measured before it. Regenerate the stills with `make shots-swamp-rim` and the sheets with `sheet.py`.

## Rim tufts

- **New mesh, no new texture.** The straw's and the tundra sedge's atlases are in packs a swamp does not load, and a manifest colour belongs to the piece, so a dark tint would darken them on their own tiles too. `swamp_tuft` is a clump of three standing tufts, about 1.2 m tall, on `sedge_swamp`'s atlas under a dark slot colour. One piece, no variant, so one more slot to draw.
- **Placement.** The straw's rim rule (`docs/checkpoints/straw-tuft/README.md`) with a swamp row: 0.8 m into the grass and up to 3.8 m into the peat, in stands of very uneven depth, with 28% of the open rim bare (44% on the desert, 13% on the tundra). About 60 stand round a tile with every edge open. It is the last rule of both tiles.
- **Tests.** No other prop moved on the swamp, the tundra or the desert, and the approved straw and sedge stand where they stood. An edge between two swamp tiles of either kind has none, and the same tufts return when the neighbour goes.
- **Tone.** In the 50 m still a tuft is 0.37 times as bright as the open meadow. In ref-1 the tufts are 0.37 to 0.51 times as bright as its grass.

**Does a lone tile still show its hexagon?** At 50 m its outline is broken up on every side. At 110 m it is only partly met: the edge is ragged, but the six sides can still be made out. What is left is the ground's own painted rim and the colour change from peat to grass, which the ground shader draws, and a tuft may not cross the tile's border to hide it. The ground's rim was changed afterwards (`docs/checkpoints/swamp-blend/`).

## Sedge

Only the atlas's tones changed, and each card now ends 16 px lower in the atlas, below a strip that drew specks over the tips. Brightness against the ground beside a tussock, linear, from the stills:

| Distance | Before | After |
|---|---|---|
| 26 m (`sedge-26`, on dark peat) | 1.43 | 2.35 |
| 50 m (`one-50`) | 1.12 | 1.81 |
| 110 m (`pool-110`) | 0.85 | 1.28 |

At 26 m a tussock is olive with dark roots and 0.44 times as bright as the meadow, so it does not read as pale straw, though it is the lightest plant on the peat. It is paler than ref-3's sedge.

## Frozen pools

The bank under a pool is a coarse mesh, and opaque ice cut it in straight lines. The dark line was the strip of bank at the waterline that the base's masks keep bare of snow. A tea pool's ice now stands 4.5 cm over its water, which covers the strip, and snow lies on it from the bank in. The edge that shows is the snow's, drawn from the smoothed distance to the shore (water contract §3c).

All of it is in the frozen variant of the water shader and behind the swamp's tag. The tea water's open shading is untouched: in summer a 250 by 270 px crop of a swamp pool's open water differs from main's by at most 1 of 255. The only larger differences on the pools are reflections of the new tufts and the paler sedge. `water_check.py`, largest difference of 255 between frames, two runs of main and two of this branch, with no pixel over 2 in any pair:

| View | Main against main | Main against this branch |
|---|---|---|
| Crater pool, summer, two views | 0 and 1 | 1 and 1 |
| Crater pool, winter, two views | 0 and 0 | 2 and 2 |
| Spring, summer and winter | 1 and 0 | 1 and 0 |
| River, summer and winter | 0 and 0 | 0 and 0 |

The swamp tile behind the crater pool, whose tufts and sedge did change, is cut off the top of the crater views.

## Cost

| Piece | LOD0, LOD1, LOD2 triangles | GLB bytes | Texture |
|---|---|---|---|
| `swamp_tuft` | 169, 49, 15 | 25,172 | borrows `sedge_swamp`'s |
| `sedge_swamp` | 431, 138, 18 (unchanged) | 37,832 | one 512 px atlas, about 0.21 MB per KTX2 family (0.20 before) |

635 tufts stand in the review world, about 107,000 triangles if every one drew its LOD0. The group view draws 669 kit draws against 662, and all 7 are the tuft's (4 camera, 3 shadow).

Frame time on MiniMac, the review world's 24 swamp tiles from the high play camera at 3840x2160 (High tier, noon, uncapped, `ab.mjs`, launches alternating, 600 frames a sample, 1-minute host load 2.7 to 9.6 before and after every sample, limit 15; `perf/`). p50 in ms. "Without" is `0627fd5`, so the difference holds the sedge's new atlas too, whose triangles did not change.

| Pair | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|
| Without | 20.04 | 20.46 | 20.25 | 20.05 | 20.31 | 20.35 | 20.35 | 20.29 |
| With | 20.76 | 21.20 | 20.31 | 20.38 | 20.63 | 20.63 | 20.66 | 20.62 |
| Difference | 0.72 | 0.74 | 0.06 | 0.33 | 0.32 | 0.28 | 0.31 | 0.33 |

The median difference is 0.33 ms (mean 0.39). The first block of four pairs was noisy, so a second was run, and its pairs agree within 0.05 ms. The tundra's tufts cost about 0.5 ms at 4K.

With the cost and film change merged in, against `0627fd5`, three alternating launches each, host load 2.1 to 11.0 (`perf/combined-*.json`), p50 in ms:

| High play camera | `0627fd5` | Both follow-ups |
|---|---|---|
| 1440p | 12.65, 12.66, 12.65 | 12.76, 12.75, 12.75 |
| 4K | 20.24, 20.41, 20.41 | 20.11, 20.12, 20.20 |

## Differences from ref-1

- ref-1 has about seven large stands with wide gaps. Here there are more and smaller ones, because a lone tile kept its hexagon with fewer.
- The blades are stiffer and coarser than ref-1's, and more olive. ref-1's tufts turn brown at the tips.
- From 110 m a stand is a dark, slightly knobbly clump.
- Up close, the frozen pool's snow meets the bank in a faint straight-edged line, white on white. Rounding it needs a denser bank mesh.
- In winter the tufts keep a grey-green under a light dusting and stand out against the snow, as the tundra's do.

## Not measured

Flicker in motion, frame time on other tiers, at 1440p or in winter, the frozen pools at the Low tier, phones, Safari.

## Gates

All on the MiniMac on `63498072`. The commit after it changes only this section.

| Gate | Exit code |
|---|---|
| `make thumbs` (no tracked file changed) | 0 |
| `make kit-check` | 0 |
| `make checkall-ci` | 0 |
| `make web-smoke` | 0 |
| `docs/checkpoints/swamp/web-check.mjs` (both tiles, summer and winter, 16 sampled textures, no errors) | 0 |
| `make ui-e2e` | 0 |
