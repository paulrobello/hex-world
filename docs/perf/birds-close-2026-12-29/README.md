# Birds reworked for close range

MiniMac (Apple M6), 2026-12-29, High, noon, 2560x1440, uncapped, offscreen, no GPU markers, `docs/perf/post-arc001-2026-10-16/local-world.hexworld` from its opening camera: 516 birds flying in 525 slots, 300 fish. Four rounds with the arms alternating, 600 frames a sample, GPU checked idle before each launch (`times.json`, `time.mjs`). Old is main at `7101633`, new the rework at `17bbd13` (LOD0 184 to 298 triangles for the songbirds, 184 to 318 for the gull).

New less old in ms, median of the rounds and their range:

| mean | p50 | p95 |
|---|---|---|
| 0.02 (-0.11 to 0.06) | 0.04 (0.01 to 0.06) | 0.00 (-0.66 to 0.10) |

- The world itself takes 17.8 ms (p50) from this camera with either set of birds, over the 16.6 ms target.
- Not measured: the browser, lower tiers, 750 birds (a world without water), a close view of a flock.
