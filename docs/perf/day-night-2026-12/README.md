# Day/night cost on the 2,066-tile world (P5, 2026-12-07)

The cost of the P5 day/night cycle natively on MiniMac. Two arms ran the same binary (`df0e5e6`, the main commit after Tasks 1-7 landed), on the 2,066-tile save (`docs/perf/post-arc001-2026-10-16/local-world.hexworld`), with `e2e/perf-close-camera-native.mjs` (`WORLDS=world2066`, `ROUNDS=2`, `CCD_OFFSCREEN=1`):

- **noon** (the `before` arm): the default clock, 12:00 with Auto off, which is main's look before P5.
- **night** (`CCD_TOD_AFTER='{"hour":0,"auto":false}'`): parked at midnight, the moon as the key light, night exposure, stars and lit windows.
- **moving** (`CCD_TOD_AFTER='{"hour":17,"auto":true,"speed":"min1"}'`): Auto at the fastest speed (one game day per real minute, 0.4 game hours per second), reset to 17:00 before every camera window. The diag ring holds the last 600 of the 700 frames after the move. The dumped clock at the end of each window reads 02:16 (close) and 06:06 (overview), and at the measured frame times those 600 frames began near 18:20 and 18:45. So the measured frames are the moonlit night, after the 18:05 sun-to-moon swap, with the moon as a key light turning at the same 6° per second the sun would. The overview window ends just past the dawn swap (about 05:55).

Flags as the script sets them: `--scenario play --tier high --grass off --tilt off --seed 1 --fps off --present immediate --size 2560x1440 --diag --offscreen on`. Each camera window is the 600-frame diag ring read 700 frames after the camera move. The arms alternate order each round. `--offscreen on` because MiniMac's screen is locked over SSH, so a window-backed run draws no main pass.

## Hardware and load

MiniMac: Mac mini, Apple M4 (10 CPU and 10 GPU cores), 32 GB, macOS, native Metal. The run sat inside a booked load-sensitive window. Every run went through `e2e/perf-load.mjs`'s guard (1-minute load at most 15 immediately before and after), and none was discarded. The self-hosted CI runner (`Runner.Worker`) was idle before and after both invocations.

| Invocation | Round | Arm | Load before | Load after |
|---|---|---|---|---|
| noon vs night | 0 | noon | 3.34 | 2.25 |
| noon vs night | 0 | night | 2.25 | 2.14 |
| noon vs night | 1 | night | 2.14 | 2.63 |
| noon vs night | 1 | noon | 2.63 | 2.21 |
| noon vs moving | 0 | noon | 2.21 | 2.47 |
| noon vs moving | 0 | moving | 2.47 | 2.13 |
| noon vs moving | 1 | moving | 2.13 | 2.96 |
| noon vs moving | 1 | noon | 2.96 | 2.64 |

## Results

Frame time in ms, mean of the two rounds' 600-frame windows. Draws are summed over every pass and cascade (the script's census), and kit draws are play's instanced kit (`diag().kit_draws.total`). The noon rows are each invocation's own noon arm.

| Camera | Arm | p50 | p95 | Mean | Draws | Kit draws |
|---|---|---|---|---|---|---|
| close | noon | 31.91 | 36.70 | 32.32 | 1316 | 1125 |
| close | night | 31.20 | 35.23 | 31.54 | 1316 | 1125 |
| overview | noon | 45.92 | 49.94 | 46.11 | 814 | 621 |
| overview | night | 45.78 | 50.83 | 46.45 | 814 | 621 |
| close | noon | 34.06 | 37.72 | 34.11 | 1316 | 1125 |
| close | moving | 32.60 | 37.48 | 32.80 | 1299-1300 | 1107 |
| overview | noon | 46.28 | 49.83 | 46.61 | 814 | 621 |
| overview | moving | 46.61 | 54.27 | 47.24 | 836-844 | 634-636 |

- **Parked night costs nothing measurable.** Every number sits inside the noon arm's own spread between rounds (close noon p50 30.2 and 33.6 ms in the two rounds), and the draw census is identical: night lighting changes uniforms, not draws.
- **A running clock costs about 4.4 ms at the overview p95 (49.8 to 54.3 ms) and 0.6 ms of mean.** Both moving rounds agree (54.26 and 54.27), and the frame maximum read 65.6 and 67.5 ms against 55.1 and 68.7 at noon. The census moves with the key light: as its direction changes, the shadow cascades re-cull the kit (`kit_instances` sun sweep), adding 22-30 overview draws and dropping 16-17 close ones. The likely cause of the p95 rise (inferred, not profiled) is the key light's direction being rewritten whenever it moves past `KEY_RECOMPUTE_RAD` (0.5°), which re-culls the shadow cascades. At `min1` the key light sweeps 6° per second (24 h a minute, 180° over 12 h), so at about 30 fps that happens every two to three frames. Slower speeds rewrite it proportionally less often.
- The close camera ran no slower while moving (mean 32.8 against 34.1). The noon arm's close mean drifted between invocations (32.3 and 34.1 ms), so differences under about 2 ms there are noise.

Frame times at this size are GPU-bound. The base M4 runs the 2,066-tile world at 2560x1440 High around 30-47 ms whatever the hour, so every row is over the 25 ms budget at noon too (`dropped_over_25ms` is 599-600 of 600 frames in every window).

## Caveats

- The binary is `df0e5e6`, before `fix(app): photo mode exposure follows the time of day` on this branch. The script's settle step enters photo mode at noon, so on this binary the night and moving arms kept noon's exposure (`ev100`) while photo mode held it, rendering darker than the night exposure would. Exposure is one uniform and does not change GPU work, so the timings stand: a run on the fixed binary renders brighter night frames at the same cost.
- `--offscreen on` renders unpaced into an image. Compare these numbers with other offscreen MiniMac runs only.

## Files

- `noon-vs-night.json`, `noon-vs-moving.json`: the script's output, each row with its load before and after and each camera's dumped `time_of_day`.
