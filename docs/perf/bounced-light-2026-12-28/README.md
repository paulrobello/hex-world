# Bounced light test

Owner, 2026-12-28: "then do some bounced light testing". MiniMac (Apple M6), High. The owner chose to leave it out the same day (BLR1 O1), so the prototype and its scripts were removed: only these results are kept. Pictures: https://artifacts.pardev.net/a/01a2be1a528277aab9e52933491a95ef

- `on`: half-size screen-space gather (4 directions, 6 steps, 3 m reach) and a full-size composite before the anti-aliasing. `strong`: three times the strength, 6 m reach. `flat`: one green ground colour from below, no gather.
- No albedo survives the forward pass, so the composite tints by the lit colour's own hue. A finished version would need a better source.

Frame time against `main`, 2560x1440, uncapped, noon, the 2,066-tile town world, three rounds with the arms rotating (`timing.json`), median of the paired differences in ms:

| Arm | overview p50 | overview p95 | street p50 | street p95 |
|---|---|---|---|---|
| built in, unset | -0.03 | -0.09 | 0.00 | 0.12 |
| idle (scheduled, draws nothing) | 0.26 | 0.33 | 0.18 | 0.21 |
| flat | 0.37 | 0.36 | 0.26 | 0.29 |
| on | 1.31 | 1.35 | 2.69 | 2.75 |

A Time Machine backup ran during 7 of the 15 runs (`backup` in the rows): all of round 1 and `idle` and `flat` of round 2. Round 0 had none: `on` 1.31 and 2.84, `flat` 0.28 and 0.26, `idle` 0.01 and 0.02 (p50), so the `idle` medians are probably the backup.

Mean change of the picture at noon (of 255, largest channel), barn / street / forest close views: `on` 0.6 / 0.6 / 0.1, `strong` 2.3 / 2.5 / 0.4, `flat` 2.8 / 4.6 / 3.4.

Not measured: `strong`'s frame time, the browser, Ultra, night.
