# Frame times measured again after the timing fix

MiniMac (Apple M6), 2026-12-26, High tier, noon, `c716b5d`, `--offscreen on`, uncapped, no GPU markers unless a table says so. Where a row does not say which statistic it is, it is p50. Every sample is 600 frames with a 1-minute host load of at most 15 before and after.

Uncapped offscreen runs from before `fc2bfc8` let about 30 frames wait for the GPU, which could add up to about 3 ms a frame (`docs/perf/swamp-meadow-gap-2026-12-26/`). Every build here keeps at most 3 frames waiting, except where a table says otherwise. The old figures also come from older commits, so a change from old to new is not all due to the fix.

## In short

| What | Before the timing fix | Now | Verdict |
|---|---|---|---|
| Volcano, whole tile, p95 | +0.33 (from 4 s) | +0.42 (12 to 16 s, the most costly part) | within 0.75; one of six rounds read 0.78, during a backup |
| Volcano, close, p95 | +0.40 (from 4 s) | +0.18 (from 4 s, the most costly part) | within 0.75 |
| Storm, timing camera, p50 | +0.45 | +0.46 | within 0.75 |
| Storm, timing camera, p95 | +0.72 | +0.75 (+0.81 without a round that overlapped a backup), rounds +0.21 to +1.29 | **not settled** |
| No clustering pin, timing camera, clear sky, mean | +1.32 | +0.95 | real, keep the pin |
| Desert less Meadow, from above, 1440p, p50 | about +1.4 | -0.53 | the desert is cheaper |
| Swamp less Meadow, high camera, 4K, p50 | +4.08 | +2.10 | the parts add up to within 0.15 |
| Tundra less Meadow, high camera, 4K, p50 | +2.5 to +2.8 | +1.48 | the parts add up |

All in ms. `main` has since changed the swamp's ground (`d4a48c6`), which is not in these builds.

**The host.** A Screen Sharing session opened at 12:14:30 PM PST and kept the GPU 29 to 36% busy with no game running, at a load the guard accepts. The rounds taken during it are void (`discarded/`). From 12:35 PM every launch in these scripts waited for an idle GPU (`gpu-idle.mjs`), and the two volcano repeats checked once, before their first launch. The runs before 12:14 had no such check: the six storm and clustering rounds, the marked segments, the first whole-tile volcano run and the close volcano run.

## Light clustering: the pin still matters

`c4f73d3` keeps Bevy's light clustering behind the early shadow passes. Two builds of the same commit, one without the pin (`no-pin.patch`), launches alternating, six rounds, the saved 2,066-tile world at 2560x1440, host load 1.7 to 7.9 (`storm-*.json`). The traces show that the order really differs (`pass-order.txt`): without the pin, clustering runs before the shadow cascades, and with it, after them.

Cost of leaving the pin out, p50 in ms, median of the rounds and their range. The repeat checks that the GPU is idle before each launch (4 rounds, clear sky, host load 1.2 to 2.5, `pin-repeat-0.json`). The six rounds before it had no such check:

| Camera | Sky | Before the timing fix | Now, 6 rounds | Now, repeat, GPU idle |
|---|---|---|---|---|
| Timing | clear | +1.32 (mean) | +0.91 (+0.74 to +0.98) | **+0.96** (+0.93 to +0.98), mean +0.95 |
| Horizon | clear | +0.71 (mean) | +0.19 (+0.18 to +0.31) | **+0.18** (+0.14 to +0.19), mean +0.18 |
| Timing | storm | not reported | +1.22 (+0.57 to +1.40) | not repeated |
| Horizon | storm | not reported | +0.14 (+0.07 to +0.21) | not repeated |

- The build without the pin was slower in all 32 pairs at p50. The last horizon pair of the repeat ran during a backup and reads +0.14.
- So the cost is real and not only the timing fault, but it is smaller than first reported. Keep the pin.
- The old figures compared two different builds (main against the cloud pass branch), and these compare one build with and without the pin.

## Storm: p95 is at the budget, and not settled

A storm against a clear sky, the saved 2,066-tile world, 2560x1440. The budget is +0.75 ms at the timing camera. Each figure is the difference of the medians, with the range of the single rounds, in ms.

| Timing camera | p50 | p95 | Rounds over 0.75 at p95 |
|---|---|---|---|
| Before the timing fix, 3 rounds (`45e18bd`) | +0.45 (+0.37 to +0.48) | +0.72 (+0.44 to +0.78) | 1 of 3 |
| **Now, GPU checked idle, 12 rounds** (`control-*.json`, `limit`) | **+0.46** (+0.34 to +0.63) | **+0.75** (+0.21 to +1.29) | 4 of 12 |
| Now, no GPU check, 6 rounds (`storm-*.json`, `pin`) | +0.58 (+0.36 to +1.11) | +1.43 (+0.16 to +1.95) | 4 of 6 |
| Now, no frame limit, 12 rounds (`control-*.json`, `nolimit`) | +0.51 (+0.42 to +0.82) | +0.66 (+0.39 to +3.14) | 3 of 12 |

- **p50 is within the budget**, and the same as before.
- **p95 is not settled.** Resampling the 12 rounds gives a 95% range of +0.39 to +1.04, with the budget inside it. The number of rounds was fixed before they ran.
- **The first of the 12 rounds overlapped a Time Machine backup:** its clear-sky sample ran while the backup copied and its storm sample after it, which makes the storm look cheaper. It is the +0.21 round. Without it, 11 rounds read +0.81 at p95 (+0.35 to +1.29, 4 over 0.75, resampled +0.49 to +1.06) and +0.47 at p50. The median of the single rounds is +0.65 either way.
- The six rounds without a GPU check came first. Four read high and the last two low. The cause is not known, so they are shown and not pooled with the 12. Host load was 1.7 to 7.9 there and 1.5 to 4.8 in the 12.
- The timing fix does not explain a change in the storm's cost: with and without the limit, the 12 rounds agree within their spread. The limit makes the frame itself 0.34 ms shorter under a clear sky (p50, +0.21 to +0.58).
- **Marked segments** (`opaque` plus `transparent`, which the budget was first read on, 5 rounds, `segments-0.json`): +0.67 p50 (+0.67 to +0.90) and +0.05 p95 (0.00 to +0.22). Before the fix they read +0.45 and +0.67. Metal's markers are not trusted, so read the frame time.
- **Horizon camera** (6 rounds, no GPU check): +1.55 p50 (+1.54 to +1.90) and +1.63 p95 (+1.62 to +1.94). Before: +1.29 and +2.80. The owner accepted a cost over the budget here (SCQ2 O1). The slow frames there that nobody could explain are gone.

## Volcano: within the limit

One eruption against the same view at rest, 2560x1440. The limit is +0.75 ms at p95. Six rounds a camera, median of the rounds and their range, in ms (`volcano-live-*.json`, `volcano-live.mjs`, host load 1.6 to 3.6):

| Sampled, seconds into the eruption | Whole tile, p50 | Whole tile, p95 | Close, p50 | Close, p95 |
|---|---|---|---|---|
| 4 to 8 (close: to 9) | +0.09 (+0.08 to +0.22) | +0.12 (+0.05 to +0.26) | +0.19 (+0.19 to +0.23) | +0.18 (+0.16 to +0.26) |
| 8 to 12 (13) | +0.23 (+0.21 to +0.43) | +0.30 (+0.23 to +0.51) | +0.17 (+0.16 to +0.23) | +0.16 (+0.11 to +0.24) |
| 12 to 16 (17) | +0.40 (+0.37 to +0.66) | **+0.42** (+0.33 to +0.78) | +0.18 (+0.16 to +0.25) | +0.17 (+0.12 to +0.33) |
| 16 to 20 (21) | +0.34 (+0.31 to +0.58) | +0.39 (+0.33 to +0.57) | +0.17 (+0.15 to +0.23) | +0.14 (+0.12 to +0.31) |
| at rest again (noise) | -0.01 (-0.04 to +0.03) | +0.01 (-0.06 to +0.06) | 0.00 (-0.01 to +0.11) | 0.00 (-0.05 to +0.21) |
| Before the fix, from 4 s | +0.31 (+0.28 to +0.34) | +0.33 (-0.26 to +0.37) | +0.35 (+0.34 to +0.36) | +0.40 (+0.32 to +0.51) |

- **One round is over the limit:** +0.78 at p95, whole tile, 12 to 16 s. A Time Machine backup was copying in that round and the one before it, which read +0.71. The four rounds without a copy read +0.33 to +0.44. The backup is the likely cause and was not tested.
- **The most costly part is later than the old test looked.** The old script counts 600 frames from 4 s. Frames are faster now, so its window ends at 7.6 s in the whole-tile view and misses most of the lava. The new script samples four windows.
- At rest the whole-tile view takes 5.94 ms at p50 and the close view 8.29, against 8.86 and 10.80 before the fix.
- The old script, run again, agrees where it samples the same thing. Held flow reads +0.29 at p95 (+0.14 to +0.35, six rounds) in the whole-tile view and +0.15 (-0.10 to +0.27) close (`volcano-tile-repeat.json`, `volcano-close-repeat.json`). The close repeat has five rounds: the host load rose to 22 in the sixth, the guard discarded it, and I stopped there. `volcano-tile.json` is an earlier run, noisier, during a backup.

## Desert: cheaper than Meadow at every camera

16 desert tiles against the same world with Meadow in their place, three rounds, the GPU checked idle before each launch, host load 1.1 to 2.8 (`desert-*.json`, `desert.mjs`). p50 in ms, with the range of the rounds:

| Camera | Before the timing fix, 1440p: Meadow, desert | Now, 1440p: Meadow, desert | Desert less Meadow | Now, 4K: Meadow, desert | Desert less Meadow |
|---|---|---|---|---|---|
| Group from above | 8.62 to 8.70 (10.65 to 10.67 in two of six), 10.06 to 10.11 | 8.54, 8.01 | **-0.53** (-0.54 to -0.43) | 15.52, 15.04 | **-0.48** (-0.51 to -0.46) |
| Play distance | 9.56 to 9.65 (11.95 to 11.96 in two), 9.32 to 9.37 | 9.42, 6.74 | **-2.68** (-2.69 to -2.66) | 16.02, 13.40 | **-2.57** (-2.62 to -2.48) |
| Near the ground | 10.60 to 10.76 (13.01 to 13.04 in two), 9.95 to 10.00 | 10.44, 7.49 | **-2.95** (-3.01 to -2.91) | 17.28, 14.17 | **-3.07** (-3.11 to -2.64) |

- The desert's 1.4 ms over Meadow from above is gone.
- Meadow no longer jumps by 2 ms between launches, in three rounds a size. Before, it did in two of six.
- 4K was not timed before from these cameras.
- The desert has gained rim tufts since the old runs, which add work, so the drop does not come from them.
- A backup was copying during the first round at 1440p. That round agrees with the other two.

## Swamp and tundra: where the high view's cost goes, 4K

High play camera, 3840x2160, three rounds, the GPU checked idle before each launch, no backup running, host load 0.8 to 4.0 (`parts-*.json`, `parts.mjs`, `arms/`). `probe.patch` hides one kind of part in the swamp's or the tundra's cells. The unmodified world less the world without the part gives the part's cost, p50 in ms, median and range:

| Part | Swamp, before the fix | Swamp, now | Tundra, before the fix | Tundra, now |
|---|---|---|---|---|
| Pools: the water and its pass | +1.30 | **+0.76** (+0.74 to +0.78) | | |
| Edge overlays | +0.76 | **+0.71** (+0.68 to +0.72) | 0.4 to 0.8 | **+0.70** (+0.70 to +0.77) |
| Own props | +0.75 | **+1.12** (+1.11 to +1.17) | 0.6 to 0.7 | **+1.14** (+1.12 to +1.19) |
| Bare ground less Meadow's | +0.9, and 1.8 not a cost | **+0.81** (+0.75 to +0.88) | not split | **+1.08** (+1.08 to +1.10) |
| Meadow's own props, which these tiles do without | -1.50 | **-1.46** (-1.47 to -1.40) | not split | **-1.44** (-1.45 to -1.40) |
| Parts that do not add up | +0.06 | +0.15 (+0.10 to +0.17) | 0.5 to 0.7 | 0.00 (-0.06 to 0.00) |
| **World less Meadow** | **+4.08** | **+2.10** (+2.07 to +2.15) | +2.5 to +2.8 | **+1.48** (+1.47 to +1.58) |

Part of the bare ground's cost, measured in the full scene:

| Shading switched off | Before the fix | Now |
|---|---|---|
| The swamp's peat and moss shading, noise included | +0.66 | +0.33 (+0.30 to +0.35) |
| The tundra's colour noise and swell | about 0.8, nine samples | +0.57 (+0.57 to +0.66), seven samples |

- **Both splits now add up**, to about 0.15 ms for the swamp and 0.06 or less for the tundra. Nothing large is left unexplained.
- The old rows were timed on older builds. The swamp has gained rim tufts and cheaper water since, and the tundra rim tufts and a cheaper swell, so props and water did not change through the fix alone.
- **Not timed again:** the finer shader rows of the swamp README (the reflection march, the mirrored sky, the noise by pass, coarser meshes), its before and after of the saving, the tundra's swell saving and tufts, and the worlds of 127 tiles. They were all measured before the timing fix.

## Not measured

Other tiers, night, winter, the browser, several volcanoes at once, and the play and ground cameras of the swamp and tundra.

## Reproduce

Each script's header gives its usage. `no-pin.patch` and `probe.patch` apply to `c716b5d`, for scratch builds only. The `nolimit` build is `c716b5d` with `crates/hex-app/src/offscreen.rs` from `ba9d7b5`. `trace.sh` makes the traces that `pass-order.py` reads, and `python3 docs/perf/retime-2026-12-26/summary.py` prints the figures of every table here from the raw files, except the old ones and the marked segments (`docs/checkpoints/p5-storm-quarter/table.py` prints those).
