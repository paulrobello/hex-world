# Two soft headlight pools for every car

Status: owner approved 2026-12-23 (THS1 O1, "merge and continue"; card `01a2a580a5e1`, from THQ1 O2).

- **Look.** Every traffic car throws a soft pool from each lamp, as the player's car does, instead of one straight-edged panel.
  The two follow raised road and stop at the vehicle ahead. The engine keeps its single beam.
- **As the lamps come up** at dusk or a tunnel mouth, a car's pools lengthen and no longer widen: narrowed, they would close up
  into one.
- **Code.** `Pool` and `twin_light` in `crates/hex-play/src/headlights.rs`. Each kind of pool is lit once and shared. No shader
  change.

## Cost

CPU time of the lamps' systems, optimised build, MiniMac M6, three interleaved rounds, load 5.5 to 5.8
(`time_three_hundred_cars`, its car count changed for the 100-car rows). Median, with the range:

| Case | Before | After |
|---|---|---|
| 100 cars driving | 0.22 ms (0.21 to 0.25) | 0.28 ms (0.28 to 0.30) |
| 100 cars standing | 0.16 ms (0.16 to 0.29) | 0.20 ms (0.19 to 0.35) |
| 300 cars driving | 0.67 ms (0.65 to 0.70) | 0.81 ms (0.81 to 0.87) |
| 300 cars standing | 0.52 ms (0.50 to 0.53) | 0.62 ms (0.58 to 0.64) |

The owner's bar (2026-12-23): the old cost is not a limit, and about 100 cars is the case to judge.

In the game, at 22:00 in the 2,066-tile world with about 25 cars driving, High at 2560x1440, the frame time shows no difference
beyond the spread between runs. Not timed in the game with 100 cars, or in a browser.

## Stills

The crossing-queue world at 22:00, MiniMac, `before/` on `03ce488` and `after/` on `ced03ac`, from
`../traffic-headlights/headlights.json`. `make_shots.py check` there found every vehicle in the same place in all 17 pairs; seven
are kept here.

## Question for the owner

- **THS1.** Merge the soft headlights? O1 merge (recommended) / O2 another pass.
