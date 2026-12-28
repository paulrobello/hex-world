# Steering a boat

MiniMac (Apple M6), 2026-12-28, High, noon, 2560x1440, uncapped, offscreen, no GPU markers, `docs/checkpoints/boats-play/boats.hexworld`. Three rounds with the arms rotating, 600 frames a sample, GPU checked idle before each launch, no backup running (`times.json`, `time.mjs`). `sea-old` is main at `f489f15`, `sea-new` the shared wave table and the hull sections, same camera. `ashore` stands on the beach, `sailing` steers from there at 4.8 m/s.

Difference in ms, median of the rounds and their range:

| Change | p50 | p95 |
|---|---|---|
| sea-new less sea-old | -0.16 (-0.21 to -0.10) | -0.25 (-1.10 to -0.11) |
| sailing less ashore | -1.96 (-1.96 to -1.95) | -1.91 (-1.93 to -1.90) |

- The second row compares two different views, so it does not isolate the cost of steering: it shows only that a steered frame (p95 8.97 ms) stays under the 16.6 ms target. Boat work on the browser's CPU is 0.01 to 0.03 ms a frame, and the search for a place to bring a boat 2.1 ms at worst.
- Not measured: the browser's frame time, lower tiers, night.
