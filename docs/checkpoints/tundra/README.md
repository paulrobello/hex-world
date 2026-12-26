# Tundra: evidence

Owner approved 2026-12-24 (TUR1, TUQ4 to TUQ9, all O1; `docs/review/2026-12-20-owner-queue.md`). `sheet.jpg` holds the stills (`make shots-tundra`), `birch-motion-measured.json` the props' flicker on the tundra ground in the kit scene, and `docs/checkpoints/tundra-props/` the props alone.

## Frame time

21 tundra tiles against the same world with Meadow in their place: MiniMac, High tier, 2560x1440, noon, uncapped frames with no GPU markers, 600 frames a sample, two runs of three rounds (`perf/timing-1.json`, `perf/timing-2.json`, script `timing.mjs`), commit `5e06af4`, host load 2.1 to 4.4 (limit 15). p50 in ms.

| Camera | Meadow | Tundra |
|---|---|---|
| Group from the high play camera | 8.96 to 9.33 | 11.52 to 11.54 |
| Closer play distance | 10.86 to 11.31 | 10.52 to 10.57 |
| Near the ground | 10.67 to 10.99 | 9.85 to 9.87 |

- **Corrected 2026-12-26:** these runs let frames pile up on the GPU, which added time to the tundra world that players should not pay (`docs/perf/swamp-meadow-gap-2026-12-26/`). Timed again without that, the tundra costs 0.8 ms more than Meadow from the high play camera at 1440p (10.15 against 9.33) and 1.4 ms more at 4K (17.50 against 16.06). The other two cameras were not timed again. The desert was, and now costs less than Meadow (`docs/perf/retime-2026-12-26/`).
- As first measured, from the high play camera the tundra costs 2.2 to 2.6 ms more, against about 1.4 ms for the desert in a similar view. The cause is below.
- Not measured: other tiers, night, winter, larger areas of tundra, browser timing, phones, Safari.

## Why the high view costs more (TUQ9)

**Timed again 2026-12-26** with the timing fix `fc2bfc8` (`docs/perf/retime-2026-12-26/`), three rounds at 4K: edge overlays +0.70 ms, props +1.14, the bare ground +1.08 (of which the colour noise and swell are 0.57), and Meadow's own props -1.44. They add up to the whole gap, +1.48, so nothing is left unexplained. The figures below were measured before the timing fix.

MiniMac, High tier, host load under 15 before and after every sample, 2026-12-24. Parts were switched off one at a time in a throwaway build, so `perf/cost/` holds the raw numbers but no script on this branch reproduces them. At 1440p a sample jumps by about 1.6 to 2.5 ms between runs of the same setup, so the parts were measured at 3840x2160, two rounds each.

| 21-tile group, high play camera, 4K | p50 (ms) |
|---|---|
| Meadow | 16.1, 16.4 |
| Desert | 17.8, 17.9 |
| Tundra | 18.8, 18.8 |

- The ground's own props cost about 0.6 to 0.7 ms on each.
- The edge overlays cost about 0.8 ms on the desert and 0.4 to 0.8 ms on the tundra.
- The tundra's colour noise costs about 0.8 ms (nine samples a pixel).
- About 0.5 to 0.7 ms of the tundra's cost was not explained. Corrected 2026-12-26: the timing run itself added about 1.5 ms to the tundra at 4K (`docs/perf/swamp-meadow-gap-2026-12-26/`). That is more than the unexplained part, so some of the parts above were off as well. They were timed again (above).

| World of 127 tiles of one ground, p50 (ms) | 1440p | 4K |
|---|---|---|
| Meadow | 10.0, 10.0 | 17.7, 17.8 |
| Desert | 9.5, 9.4 | 17.7, 18.0 |
| Tundra | 10.7, 10.6 | 20.4, 20.8 |

A large desert costs the same as meadow. A large tundra costs about 0.6 ms more at 1440p and 3 ms at 4K.

**Change made:** the moss swell takes its slope from one noise sample instead of three (`wind::value_noise_slope`), so the tundra takes seven samples a pixel, not nine. At 4K, four alternating pairs of launches (`ab.mjs`, `perf/swell-4k.json`): 18.81, 19.49, 20.24, 18.71 ms before and 18.59, 18.56, 19.13, 18.52 ms after, so 0.2 to 1.1 ms less in every pair. In 25 stills the largest mean difference is 1.2 of 255, the 99th percentile at most 6, and no still changes more than 16 levels in 0.005% of its pixels or more.

## Gates

`5e06af4` on MiniMac, 2026-12-24: `thumbs`, `kit-check`, `checkall-ci` and `web-smoke` exit 0. `web-smoke` places no tundra tile, so three were drawn in GPU Chromium in summer and winter, with no errors and at most 16 sampled textures a stage. Later commits change docs, evidence and approval records only. First load 25,495,394 bytes.
