# Steering the ship

MiniMac (Apple M6), 2026-12-28, High, 2560x1440, uncapped, offscreen, native build, `bay.hexworld`. Three rounds of 600
frames, each build in its own tree (before: main `fc4e81e`; after: `dad2ba9`). `time.mjs` writes `results.json`.

| View | p50 ms (rounds) | p95 ms (rounds) |
|---|---|---|
| Sea, before the ship | 12.07, 12.27, 12.25 | 12.32, 12.48, 12.43 |
| Sea, the ship at anchor | 11.98, 12.03, 11.99 | 12.46, 12.37, 12.23 |
| Ashore, noon | 10.33, 10.34, 10.32 | 10.58, 10.66, 10.58 |
| Steering her, noon | 9.05, 9.05, 9.04 | 9.44, 9.45, 9.45 |
| Ashore, 10 PM | 10.37, 10.38, 10.36 | 10.68, 10.72, 10.71 |
| Steering her, 10 PM | 9.30, 9.32, 9.30 | 9.72, 9.74, 9.70 |

The ship adds no measurable cost (sea p50 0.24 ms lower at the median of the paired rounds, p95 0.11 lower). Ashore and
steering look at different views, so their difference is not her cost. A Time Machine backup ran during round 0's two sea
samples; rounds 1 and 2 alone say the same. Host load was under 5 throughout. Not measured: the browser, lower tiers.
