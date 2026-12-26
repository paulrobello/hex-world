# Swamp peat edge and rim: evidence

Two look fixes to the swamp's ground (SWQ10 O1, 2026-12-26). Approved for merge by the owner 2026-12-26 (SWR3, SWQ13 and SWQ14, all O1): the six sides that remain and the softer edge up close stay as they are. `sheet.jpg` holds every still, before (`ba9d7b5`'s build) and after, from the same cameras, with the 110 m views enlarged first. Regenerate the stills with `make shots-swamp-blend`, the sheet with `sheet.py` and the figures below with `measure.py`.

Look at `one-110`, `pool-110`, `group` and `eye-late` first.

## What changed

Only the ground's shader changed (`kit_common.wesl` `bog`, `bog_line`, `bog_spill`), with one new manifest flag. No piece was rebuilt, no prop moved, and no texture or texture binding was added.

- **Peat into moss.** The moss covered the peat in a narrow step that followed the texture's small clumps, so from 110 m it broke into hard dark flecks. The step is now about three times as wide and follows the large patches, and the clumps and tufts only fray it.
- **The film of water** now reaches under thin moss and leaves only thick moss. If it followed the moss's edge, that edge would glint toward the sun.
- **The swamp's edge.** The dark grass began right on the line where the grass and peat textures meet, and that line keeps the hexagon's corners. The shader now draws an edge of its own: a rough round shape with bays a few metres long and a frayed border. It cuts the corners back by up to about 1.3 m.
- **Moss outside the line.** The slots of dark grass just outside the peat carry `"bogRim": true`, which lets the moss spill up to 0.44 m over them. It fades out before the grass turns plain, so it never reaches the tile's border.

## Figures

The stills and the timing are of `a0e543a`. Later commits change comments, docs, thumbnails and evidence, and no shader code. From the committed stills, `measure.py`:

| Figure | Before | After |
|---|---|---|
| Pixels with a hard step, group at 110 m, near | 17.5% | 6.4% |
| The same, group at 110 m, far | 19.7% | 10.2% |
| The same, lone tile at 110 m | 13.5% | 6.9% |
| The same, pool tile at 110 m | 16.0% | 12.4% |
| Six-fold swing of the lone tile's outline, from above | 8.3 px | 6.2 px |
| Ground brighter than 120 of 255, toward the noon sun | 0.38% | 0.38% |
| The same at 17:00 | 2.0% | 1.6% |
| The same in rain | 4.0% | 3.6% |

A hard step is a change of more than 8 of 255 from one pixel to the next. The swing is how far the outline, tufts included, still follows six sides. It fell by a quarter.

On the meadow, forest, desert and tundra beside the swamp the largest difference is 9 of 255, in at most 0.22% of the pixels. In winter 0.15% of the lone tile's still and 0.84% of the group's differ by more than 3 of 255. Enlarged, those are faint differences round the props, with no specks in the snow. The winter tufts stand and look as before.

## Frame time

MiniMac, High tier, noon, the review world's 24 swamp tiles from the high play camera, uncapped, 600 frames a sample, launches alternating (`docs/checkpoints/swamp-rim/ab.mjs`, raw rows in `perf/*-fixed*.json`). Both builds hold the timing fix of `docs/perf/swamp-meadow-gap-2026-12-26/`. The 1-minute load was at most 7.2 before and after every sample (limit 15). p50 in ms:

| Size | Before | After | Median difference of the pairs |
|---|---|---|---|
| 1440p, three pairs | 9.89, 9.93, 9.92 | 9.91, 9.91, 9.94 | 0.02 |
| 4K, nine pairs | 18.83, 18.56, 18.36, 18.26, 19.16, 19.14, 18.34, 18.32, 18.25 | 18.96, 18.83, 18.28, 18.27, 18.75, 18.86, 18.54, 18.23, 18.26 | 0.01 |

At 4K a pair differs by up to 0.4 ms either way, so a cost under about 0.1 ms would not show. The band along an open edge takes two more noise samples a pixel and the dark grass outside it four. The group draws 669 kit draws, as before.

The first timing, before the fix, is kept in `perf/ab-1440p.json` and `perf/ab-4k.json`. It read 12.9 ms at 1440p and 20.2 ms at 4K for both builds, which is too high.

## What still falls short

- **The hexagon is weaker, not gone.** From straight above, and on the pool tile from 110 m, six sides can still be guessed. The shader can move the edge only within the 1.9 m between plain grass and open peat, and the tufts still stand along the old line. Going further needs a rebuilt base with a wider rim, which would also move the tufts.
- **Some tufts at the cut corners** now stand on grass, a little apart from the moss.
- **The grass blades** near the camera still follow the old line, so up close a strip of short grass shows between the blades and the moss in places (`forest-seam`).
- **Up close the peat's edge is softer** than ref-1's, whose moss ends in clear clumps.
- **Rain** still stands in hard-edged puddles on the open peat. That is the approved look and was left alone.

## Not measured

Flicker in motion, other tiers, phones, Safari, and frame time at eye level or in winter.

## Gates

All on the MiniMac on `193b1df0`. The commit after it adds only this section.

| Gate | Exit code |
|---|---|
| `make kit-check` | 0 |
| `make checkall-ci` | 0 |
| `make build-web` | 0 |
| `make web-smoke` | 0 |
| `docs/checkpoints/swamp/web-check.mjs` (both tiles, summer and winter, 16 sampled textures, no errors) | 0 |
| `make thumbs` (no tracked file changed; the 12 new swamp thumbnails are committed) | 0 |
