# Town crossings and street bends

MiniMac (Apple M6), 2026-12-28, High, noon, 2560x1440, uncapped, `--offscreen on`, no GPU markers. Three rounds with the arms rotating, 600 frames a sample, GPU checked idle before each launch, 1-minute load 1.1 to 2.2, no backup running (`times.json`, `time.mjs`). `streets` is the 2,066-tile world with 36 town streets and 200 people, `crossings` makes 18 of them crossings. `road` is the small town of `town-bends-play` with its two bends as country road bends, `bends` has them as town bends with their people.

Difference in ms, median of the rounds and their range:

| Camera | Change | p50 | p95 |
|---|---|---|---|
| Overview, 90 m up | crossings less streets | +0.11 (-0.01 to +0.18) | +0.36 (+0.07 to +1.48) |
| Along a street, 9 m up | crossings less streets | +0.04 (-0.01 to +0.58) | -0.02 (-0.09 to +0.87) |
| Both bends from above | bends less road | +0.05 (+0.03 to +0.05) | +0.04 (+0.01 to +0.05) |
| Close to the wide bend | bends less road | -0.44 (-0.44 to -0.41) | -0.54 (-0.60 to -0.49) |

- The highest p95 of any sample is 14.64 ms, under the 16.6 ms target.
- The big-world samples of the third round are 0.7 to 1.4 ms slower at the median in both arms, cause unknown, and one overview sample of the second round has a p95 of 14.14 ms. The crossings' p95 is therefore known only to about a millisecond.
- Not measured: the browser, the lower tiers, night, and the sharp bend close up.
- An animated macOS wallpaper held the GPU at 12 to 17 % and blocked the idle check. A still one brought it to 0 %.
