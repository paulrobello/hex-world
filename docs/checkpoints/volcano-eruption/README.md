# Volcano eruption: evidence

Owner approved 2026-12-24 (VER1, VEQ1 to VEQ5, all O1; `docs/review/2026-12-20-owner-queue.md`). Stills: `make shots-volcano-eruption`. The runtime is described in `docs/agent-operability.md`, Volcano.

## Frame time

**Timed again 2026-12-26** with the timing fix `fc2bfc8` (`docs/perf/retime-2026-12-26/`): at its most costly, 12 to 16 s in, an eruption adds +0.42 ms at p95 in the whole-tile view (+0.33 to +0.78 over six rounds) and +0.17 close (+0.12 to +0.33). The limit of 0.75 holds. The one round over it ran during a Time Machine backup. The table below was measured before the timing fix, and the merge was approved on it.

One erupting volcano against the same view at rest: MiniMac, High tier, 2560x1440, noon, uncapped frames with no GPU markers, 600 frames a sample. Limit 0.75 ms at p95 (the spec's). Commit `fe5db3d`, host load 2.7 to 11.9 (limit 15). `timing.mjs` runs it.

| Camera | Arm | p50 over rest (median, range) | p95 over rest (median, range) |
|---|---|---|---|
| Whole tile (3 rounds) | live | +0.31 (0.28 to 0.34) | +0.33 (-0.26 to 0.37) |
| Close (4 rounds) | live | +0.35 (0.34 to 0.36) | +0.40 (0.32 to 0.51) |
| Close | burst, held | +0.25 (0.23 to 0.26) | +0.22 (0.18 to 0.31) |
| Close | flow, held | +0.17 (0.15 to 0.17) | +0.15 (0.07 to 0.18) |
| Close | cool, held | +0.10 (0.08 to 0.12) | +0.09 (0.06 to 0.35) |
| Close | rest again (noise) | 0.00 (-0.01 to 0.02) | +0.03 (-0.03 to 0.12) |

- `live` is the eruption running, sampled over its flow phase: it also pays the per-frame uniform writes and the camera shake.
- The close rows come from `perf/timing-close.json`, a repeat. In the first run (`perf/timing-both-cameras.json`) the close camera's third round was disturbed (34 ms a frame, even at rest) and one held flow sample read +1.07 ms at p95. The repeat did not show it.
- Not measured: night, Low, Medium and Ultra, more than one volcano erupting, browser timing, Safari.

## Gates

Commit `fe5db3d` on MiniMac, 2026-12-24: `kit-check`, `checkall-ci` (1,721 tests), `web-smoke` and `thumbs` all exit 0, and `thumbs` changed no committed file. Later commits change docs, evidence and the piece's approval records only.
