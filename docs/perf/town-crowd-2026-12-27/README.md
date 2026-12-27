# A town and its crowd in the 2,066-tile world

MiniMac (Apple M6), 2026-12-27, High, noon, 2560x1440, uncapped, `--offscreen on`, no GPU markers. Three rounds with the arms rotating, 600 frames a sample, GPU checked idle before each launch, 1-minute load 1.4 to 2.5, no backup running (`crowd.json`, `crowd.mjs`). `roads` is the saved world, `town` swaps 36 of its straight roads for town streets with nobody out, `people` adds the 200 (six looks).

Difference in ms, median of the rounds and their range:

| Camera | Town less roads, p50 | People less town, p50 | People less town, p95 |
|---|---|---|---|
| Overview, 90 m up | +0.30 (+0.29 to +0.36) | +0.32 (+0.27 to +0.36) | +0.23 (+0.19 to +0.36) |
| Along a street, 9 m up | -1.80 (-1.80 to -1.78) | +0.62 (+0.59 to +0.63) | +0.52 (+0.35 to +0.63) |

- With everyone out, p50 is 12.4 ms from above and 11.3 ms along the street.
- Along the street the town is cheaper than the plain roads. The likely reason is that its buildings hide grass and ground; that was not tested.
- Not measured: the browser, the lower tiers, night.
