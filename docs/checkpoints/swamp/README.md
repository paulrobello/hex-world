# Swamp: evidence

Approved for merge by the owner 2026-12-25 (SWR1, SWQ5 to SWQ8, all O1). The peat's darker film (`7740cc6`, `glint.jpg`) came after that approval and was approved 2026-12-26 (SWR2, SWQ9, both O1). References approved 2026-12-24 (SWQ1 to SWQ4, all O1). `sheet.jpg` holds the stills (`make shots-swamp`), `pair.jpg` ref-1 beside the engine from its angle, and `swamp-state.json` the state at the road view, with its kit draws by piece (`diag.kit_draws`). `web-check.mjs` draws both tiles in GPU Chromium in summer and winter (`make build-web`, then `node docs/checkpoints/swamp/web-check.mjs dist`). `docs/checkpoints/swamp-props/` shows the props alone.

## The pools

- `swamp_pool` has 14 overlapping discs in three pools, all at one waterline 0.16 m under the tile's level, at most about 0.3 m deep. The engine draws the water and the kit gate holds the base to the same bed (water contract §3c).
- Seen from above, real water mirrors 2% of the sky, and the clear sky is dimmer than sunlit ground, so the first pools read as holes. Tea water now mirrors 70% of a soft sky head-on, tinted brown by the shore and pale in the middle. That sky comes from the two environment maps the lighting already binds, so no texture is added. At eye level it mirrors as a river does.
- The bed under it is smooth mud, so no peat grain breaks the waterline.
- `crater_pool` draws as before. Ten stills, two runs of main (`d6b3c3e`) against two of this branch: the closest pair of each still is identical or differs by at most 1 of 255, except the overview (3 of 255, 26 pixels) and the play view (2 of 255, 107 pixels). Two runs of main differ from each other by up to 7 of 255.

## The ground

- The peat and moss shader takes two noise samples per pixel in the main pass and two in the prepass. Since `docs/checkpoints/swamp-blend/` the band along an open edge takes four in the main pass, and so does the dark grass just outside it. The tundra takes seven in the main pass.
- The moss's clumps and tufts ride in spare channels of the `peat` set, so the ground binds no new texture.
- An even, dark film of water on the peat gives its sheen. The first film followed the peat's roughness, so its smooth texels mirrored ten times what their neighbours did and broke into pale specks toward the sun. `glint.jpg` shows both, before on the left: dry, in rain, late and at night. In winter the old specks showed through the snow as yellowish dots, and those are gone. The other stills here, `sheet.jpg` and `pair.jpg` were shot again with it and with the rim tufts and paler sedge (`docs/checkpoints/swamp-rim/`). From the high camera the darker peat met the moss in hard-edged dark flecks; it grades into it since `docs/checkpoints/swamp-blend/`. Rain stands in its hollows as smooth puddles, by the noise the moss already reads.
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

**Corrected 2026-12-26:** these runs let frames pile up on the GPU, which added time to the swamp world that players should not pay (`docs/perf/swamp-meadow-gap-2026-12-26/`). Timed again without that, after the changes since, the swamp costs 0.9 ms more than Meadow from the high play camera at 1440p (10.15 against 9.27) and 2.2 ms more at 4K (18.27 against 16.12), not the 3.3 and 4.1 ms in this table. The other three cameras were not timed again. The parts were (`docs/perf/retime-2026-12-26/`). The table is the merged swamp (`0627fd5`); the parts and the saving since are below.

### Where the high camera's cost goes

**Timed again 2026-12-26** with the timing fix `fc2bfc8` (`docs/perf/retime-2026-12-26/`), three rounds at 4K: pools +0.76 ms, edge overlays +0.71, props and cattails +1.12, the ground +0.81, and Meadow's own props -1.46. That is within about 0.15 ms of the whole gap, +2.10. These runs came before the softer ground (`docs/checkpoints/swamp-blend/`, `d4a48c6`). The table and the notes below were measured before the timing fix, on an older build.

MiniMac, High, noon, 3840x2160, 2026-12-25, median p50 of two launches an arm, host load 1.3 to 9.2 before and after every sample. Parts were switched off in a throwaway build and in edited shader copies, so `perf/cost/` holds the raw rows but no script on this branch reproduces them.

| Part | ms |
|---|---|
| Pools: the water and its pass | +1.30 |
| Edge overlays | +0.76 |
| Swamp props and cattails | +0.75 |
| Ground shading, swamp against Meadow | +0.9 |
| Lost by the timing run, not a cost of the swamp (below) | +1.8 |
| Meadow's own props, which the swamp tiles do without | -1.50 |
| Parts that do not add up | +0.06 |
| **Swamp (20.31) less Meadow (16.23)** | **+4.08** |

- **Meadow's props** are worked out from two pairs of arms: 1.81 ms in the Meadow world, less the 0.31 ms the Meadow tiles round the swamp still cost.
- **It grows with the pixels.** At 640x360 the swamp costs 0.2 ms more than Meadow, so draws and CPU are not the cause.
- **Pools:** shading the water is 0.80 ms, of which its reflection march is 0.28 and its mirrored sky nothing measurable. The other 0.5 ms is the rest of drawing it. Bevy copies the whole frame for refracting water and skips that when none is in view, as in the Meadow world, which probably is most of it; one pool alone was not timed.
- **Ground:** the grounds alone differ by 2.71 ms, and 1.8 of that stays when both are removed. The two noises cost 0.5 ms with the ground alone and 0.34 ms in the full scene (0.12 in the main pass, 0.23 in the prepass).
- **The 1.8 ms, explained 2026-12-26:** it came from the timing run, not the swamp. With no limit on the frames waiting for it, the GPU stood idle for part of each frame in the swamp world. With at most 3 waiting, as in a window or the browser, both emptied worlds take about 12.0 ms (`docs/perf/swamp-meadow-gap-2026-12-26/`). The other parts add up to 2.2 ms, which is the gap measured now. They were timed in the same way, and again since (above). What was seen before the cause was known: with each world's ground, props, overlays and water all taken out, the two draw nearly the same picture, yet take 13.15 and 11.37 ms. The gap is gone with shadows off (10.68 and 10.68), with two shadow cascades for four (11.04 and 11.09), without TAA, SSAO and bloom (2.78 and 2.75) and at 640x360 (2.83 and 2.83). The birds, the selected tile and the season warm-up are not the cause, nor is any swamp piece's shadow. The one difference seen in the passes is a Bevy mesh that the Meadow world draws into the third cascade and the swamp world does not; it has since been ruled out.
- **No gain:** masking off the shader features the ground does not use saves 0.2 ms at most.

### The saving

Two changes, neither of which alters a pixel by design: water skips its wave sum and its caustics where their weight is zero (rivers and tea pools), and the swamp's ground no longer samples a mean colour it discards. Before and after alternate, three launches each, host load 2.6 to 13.1 (`perf/cost/before-after.json`). The peat's new film is in the after build.

| High play camera, p50 ms | Before | After | Meadow, same run |
|---|---|---|---|
| 1440p | 12.54, 12.52, 12.49 | 12.36, 12.37, 12.34 | 9.46, 9.50, 9.05 |
| 4K | 20.28, 20.28, 20.30 | 19.95, 20.00, 19.98 | 17.03, 16.94, 16.25 |

The swamp is 0.16 ms cheaper at 1440p and 0.30 ms at 4K, 0.25 of it from the water. In these runs, about 3 ms of the gap to Meadow stays at 1440p and about 3.8 ms at 4K (0.9 and 2.2 without the timing error above), against the 16.2 to 16.4 ms Meadow took in the other batches: it ran slow in two of the three launches here. Only the high camera was timed again. The film adds no cost: 20.03 ms with the water change alone, 19.98 with everything. Meadow moved by 0.8 ms between launches at 4K, more than the saving, while the swamp's launches stayed within 0.05 ms of each other.

Two runs of main (`0627fd5`) against two of the change, 22 stills of river mouths, beaches and springs: the closest pair differs by at most 4 of 255, where two runs of main differ by up to 5. In 15 of them main repeats itself exactly and the change still differs, by 1 to 3 of 255. In a box on the desert, tundra and forest beside the swamp, and on the desert in winter, the change is at most 2 of 255.

### Options that would show (`options.jpg`)

- **O1, no reflection march on tea water** (middle column): 0.28 ms at 4K. The pools lose the reflections of trees and reeds.
- **O2, coarser meshes nearer the camera** (right column, everything at LOD1): 1.5 ms at 4K in the swamp world and 1.1 ms in the Meadow world, both with their own props, overlays and water removed and the forest, desert and tundra still drawn. It is a change to every tile, not to the swamp, and was not timed on the full scene.

Kit draws at the road view, 61 tiles: 709 in all, of which the swamp's ground is 113, its props 47 and the cattails 36.

## Differences from ref-1

- **Pools:** they are cloudier and paler than ref-1's, whose water is clear and dark and mirrors the reeds and trees sharply. Reflections of trees show only where the tree is on screen, and not at the Low tier.
- **Rim:** the standing tufts of tall dark grass are in `docs/checkpoints/swamp-rim/`. From 110 m a lone tile showed its hexagon in meadow, because the ground's painted rim showed between them; `docs/checkpoints/swamp-blend/` frays and rounds that rim.
- **Peat:** its film is now even and dark, without ref-1's fine bright glints on the wettest mud.
- **Sedge:** paler and more olive since (`docs/checkpoints/swamp-rim/`), and paler than ref-3's.
- **Cattails:** clumps stand along the banks, less dense than ref-1's stands.
- **Winter:** close up, the snow on a frozen pool meets the bank in a faint straight-edged line.

## Not measured

Frame time of the change from the other three cameras, on other tiers, at night or in winter, the tea water at Low (it blends without refraction there), phones, Safari.

## Gates

The cost and film change, all on `d161157`, on the MiniMac, 2026-12-25, each with exit code 0: `make kit-check`, `make checkall-ci`, `make web-smoke`, `web-check.mjs` (no errors, at most 16 sampled textures in a stage, summer and winter) and `make thumbs` (no tracked file changed; the commit holds the swamp's 12 new thumbnails). First load is 24.35 MiB against 30. Later commits change only this folder.

The swamp as merged: all on `e43c42f`, on the MiniMac, each with exit code 0: `make thumbs` (no tracked file changed), `make checkall-ci`, `make kit-check`, `make build-web`, `make web-smoke`, `e2e/ui.mjs` and `web-check.mjs` (no errors, at most 16 sampled textures in a stage, summer and winter). First load is 24.35 MiB against 30. The commit after it changes only this file.
