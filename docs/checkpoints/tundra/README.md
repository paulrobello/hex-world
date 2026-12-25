# Tundra: evidence

Owner approved 2026-12-24 (TUR1, TUQ4 to TUQ9, all O1; `docs/review/2026-12-20-owner-queue.md`). `sheet.jpg` holds the stills (`make shots-tundra`), `birch-motion-measured.json` the props' flicker on the tundra ground in the kit scene, and `docs/checkpoints/tundra-props/` the props alone.

## Frame time

21 tundra tiles against the same world with Meadow in their place: MiniMac, High tier, 2560x1440, noon, uncapped frames with no GPU markers, 600 frames a sample, two runs of three rounds (`perf/timing-1.json`, `perf/timing-2.json`, script `timing.mjs`), commit `5e06af4`, host load 2.1 to 4.4 (limit 15). p50 in ms.

| Camera | Meadow | Tundra |
|---|---|---|
| Group from the high play camera | 8.96 to 9.33 | 11.52 to 11.54 |
| Closer play distance | 10.86 to 11.31 | 10.52 to 10.57 |
| Near the ground | 10.67 to 10.99 | 9.85 to 9.87 |

- From the high play camera the tundra costs 2.2 to 2.6 ms more, against about 1.4 ms for the desert in a similar view. The cause is not traced (TUQ9, follow-up).
- Not measured: other tiers, night, winter, larger areas of tundra, browser timing, phones, Safari.

## Gates

`5e06af4` on MiniMac, 2026-12-24: `thumbs`, `kit-check`, `checkall-ci` and `web-smoke` exit 0. `web-smoke` places no tundra tile, so three were drawn in GPU Chromium in summer and winter, with no errors and at most 16 sampled textures a stage. Later commits change docs, evidence and approval records only. First load 25,495,394 bytes.
