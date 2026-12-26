# Swamp: evidence

Approved for merge by the owner 2026-12-25 (SWR1, SWQ5 to SWQ8, all O1). References approved 2026-12-24 (SWQ1 to SWQ4, all O1). `sheet.jpg` holds the stills (`make shots-swamp`), `pair.jpg` ref-1 beside the engine from its angle, and `swamp-state.json` the state at the road view, with its kit draws by piece (`diag.kit_draws`). `web-check.mjs` draws both tiles in GPU Chromium in summer and winter (`make build-web`, then `node docs/checkpoints/swamp/web-check.mjs dist`). `docs/checkpoints/swamp-props/` shows the props alone.

## The pools

- `swamp_pool` has 14 overlapping discs in three pools, all at one waterline 0.16 m under the tile's level, at most about 0.3 m deep. The engine draws the water and the kit gate holds the base to the same bed (water contract §3c).
- Seen from above, real water mirrors 2% of the sky, and the clear sky is dimmer than sunlit ground, so the first pools read as holes. Tea water now mirrors 70% of a soft sky head-on, tinted brown by the shore and pale in the middle. That sky comes from the two environment maps the lighting already binds, so no texture is added. At eye level it mirrors as a river does.
- The bed under it is smooth mud, so no peat grain breaks the waterline.
- `crater_pool` draws as before. Ten stills, two runs of main (`d6b3c3e`) against two of this branch: the closest pair of each still is identical or differs by at most 1 of 255, except the overview (3 of 255, 26 pixels) and the play view (2 of 255, 107 pixels). Two runs of main differ from each other by up to 7 of 255.

## The ground

- The peat and moss shader takes two noise samples per pixel in the main pass and two in the prepass. The tundra takes seven in the main pass.
- The moss's clumps and tufts ride in spare channels of the `peat` set, so the ground binds no new texture.
- A film of water on the peat gives its sheen. Rain stands in its hollows as smooth puddles, by the noise the moss already reads.
- The rim's tall dark grass is drawn in the ground, in patches, because blades draw only near the camera.

| Piece | LOD0 | LOD1 | LOD2 |
|---|---|---|---|
| `swamp_base` | 3,712 | 1,362 | 508 |
| `swamp_pool_base` | 3,956 | 1,766 | 574 |
| each `swamp_swamp_edge` | 614 | 159 | 51 |

## The props

Over 128 tiles of each kind, on average a tile: 1.3 dead trees and 0.6 broken ones (at most 3 together), 0.8 logs (1.3 on a pool tile, each along a bank), 0.5 stumps, 1.2 roots, 7 sedge tussocks and, on a pool tile, 35 cattail clumps.

## Frame time

24 swamp tiles with their props against the same world with Meadow in their place: MiniMac, High tier, noon, uncapped frames with no GPU markers, 600 frames a sample, three rounds (`perf/`, script `timing.mjs`), host load 2.0 to 4.4 (limit 15). Median p50 in ms.

| Camera | Meadow 1440p | Swamp 1440p | Meadow 4K | Swamp 4K |
|---|---|---|---|---|
| Group from the high play camera | 9.2 | 12.5 | 16.2 | 20.3 |
| Play distance | 11.9 | 11.7 | 19.0 | 19.4 |
| At a pool | 11.6 | 12.2 | 18.6 | 20.7 |
| Near the ground | 10.8 | 11.5 | 16.6 | 19.0 |

From the high play camera the swamp costs 3.3 ms more than Meadow at 1440p and 4.1 ms more at 4K. The parts of that cost were not measured apart.

Kit draws at the road view, 61 tiles: 709 in all, of which the swamp's ground is 113, its props 47 and the cattails 36.

## Differences from ref-1

- **Pools:** they are cloudier and paler than ref-1's, whose water is clear and dark and mirrors the reeds and trees sharply. Reflections of trees show only where the tree is on screen, and not at the Low tier.
- **Rim:** ref-1 has standing tufts of tall dark grass. Here the ground is painted with ragged dark patches, and the tall blades draw only near the camera, so from far off a lone tile still shows its hexagon in meadow. Rim tufts through scatter are a follow-up.
- **Peat:** it glints toward the sun and is matt away from it. In ref-1 the sheen is even.
- **Sedge:** the tussocks read at 50 m and nearly vanish at 110 m, where they are as dark as the moss. A paler, more olive leaf would help, as on the tundra's rim.
- **Cattails:** clumps stand along the banks, less dense than ref-1's stands.
- **Winter:** the frozen pools have straight-edged, scalloped outlines and a thin dark line at the bank.

## Not measured

Frame time on other tiers, at night or in winter, the tea water at Low (it blends without refraction there), phones, Safari.

## Gates

All on `e43c42f`, on the MiniMac, each with exit code 0: `make thumbs` (no tracked file changed), `make checkall-ci`, `make kit-check`, `make build-web`, `make web-smoke`, `e2e/ui.mjs` and `web-check.mjs` (no errors, at most 16 sampled textures in a stage, summer and winter). First load is 24.35 MiB against 30. The commit after it changes only this file.
