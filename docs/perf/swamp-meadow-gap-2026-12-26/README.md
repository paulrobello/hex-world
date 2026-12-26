# The 1.8 ms between the swamp and Meadow worlds at 4K

MiniMac (Apple M6), 2026-12-26, High tier, noon, high play camera, on `ba9d7b5`. All times are p50 in ms over 600 frames. Every timing sample had a 1-minute host load of at most 15 before and after.

## Answer

**The gap comes from how the timing runs worked. It is not a cost of the swamp.** The runs used `--offscreen on` with uncapped frames, and nothing limited how many frames waited for the GPU. The GPU ran 340 to 480 ms behind, about 30 frames. In that state it stood idle for about 1.9 ms of every frame in the swamp world, and hardly at all in the Meadow world.

With at most 3 frames waiting, as in a window and in the browser, the gap is gone. `--offscreen on` timing runs now keep that limit (`crates/hex-app/src/offscreen.rs`).

## The emptied worlds, 3840x2160

Ground, props, overlays and water of the 24 tiles are hidden in both worlds.

| Frames allowed to wait | Swamp world | Meadow world | File |
|---|---|---|---|
| No limit | 13.83, 13.84, 13.82 | 12.09, 12.25, 12.10 | `inflight-empty.json` |
| 100,000 (the same code, no real limit) | 13.83, 13.86 | 12.07, 12.13 | `inflight-control.json` |
| 8 | 11.98, 12.19 | 11.94, 12.36 | `inflight-control.json` |
| 3 | 11.97, 12.30, 11.81 | 12.01, 12.14, 12.15 | `inflight-empty.json` |
| 2 | 12.04, 11.78, 12.15 | 12.02, 11.77, 12.11 | `inflight-empty.json` |

Host load 2.0 to 7.1. The 100,000 row shows that the limit removes the gap, not the code that applies it.

## The full worlds

Before: no limit (`full-*.json`). After: the fixed build `5cc016b`, without the probe (`fixed-build.json`, host load 1.2 to 3.1).

| World | Before | After |
|---|---|---|
| Swamp, 4K | 20.24, 20.25, 20.32 | 18.27, 18.29, 18.27 |
| Same world as Meadow, 4K | 16.24, 16.23, 16.23 | 16.09, 16.17, 16.12 |
| **Gap, medians** | **4.0** | **2.2** |
| Swamp, 1440p | 12.73, 12.77 | 10.15, 10.47, 9.92 |
| Same world as Meadow, 1440p | 9.00, 9.07 | 9.27, 9.35, 8.92 |
| **Gap, medians** | **3.7** | **0.9** |
| Tundra, 4K | 19.14, 19.30, 19.14 | 17.50, 17.80, 17.43 |
| Same world as Meadow, 4K | 16.19, 16.21, 16.20 | 16.06, 16.43, 16.02 |
| **Gap, medians** | **2.9** | **1.4** |
| Tundra, 1440p | not timed | 10.15, 10.17, 9.56 |
| Same world as Meadow, 1440p | not timed | 9.34, 9.33, 8.87 |
| **Gap, medians** | | **0.8** |

- The swamp README's explained parts add up to 2.2 ms at 4K without the 1.8 ms. That is the gap measured now.
- The probe build with a limit of 3 gives the same gaps for the swamp: 2.1 at 4K and 1.0 at 1440p.
- Two rounds of the swamp at 1440p without a limit, not three: I stopped that batch early to free the host.
- One tundra round with the probe's limit of 3 read 19.22 and 17.11, against 17.5 to 17.7 and 16.0 to 16.3 in the other two. My own file copy and `npm ci` ran outside the lock during the 19.22 sample. The 17.11 came just after and is not explained. The table uses only that batch's rows without a limit, which were finished before the copy began.

**Browser** (`web.json`, GPU Chromium, 4K, uncapped, host load 1.9 to 4.3). With the page's own limit of 3 frames the swamp takes 19.3, 19.9 and 19.4 and Meadow 17.9, 17.9 and 17.7: a gap of 1.4 to 2.0 ms, about the real cost. With `?frame_latency=off` the p50 is not usable, because frames come in bursts.

## What the GPU does

Metal System Traces, one launch each (`idle.txt`, `timeline-*.json`):

| World, 4K | Frame | GPU busy | GPU idle |
|---|---|---|---|
| Swamp emptied, no limit | 14.01 | 12.14 | 1.87 |
| Meadow emptied, no limit | 12.09 | 12.02 | 0.07 |
| Swamp emptied, limit 3 | 11.91 | 11.84 | 0.07 |
| Meadow emptied, limit 3 | 12.09 | 11.93 | 0.17 |
| Swamp full, no limit | 20.39 | 18.75 | 1.64 |
| Same world as Meadow, no limit | 16.92 | 16.81 | 0.11 |
| Tundra full, no limit | 19.41 | 17.78 | 1.63 |
| Same world as Meadow, no limit | 16.25 | 15.95 | 0.29 |

- The two emptied worlds commit the same encoders in the same order (`order.txt`, one frame of each), and their busy time differs by 0.12 ms.
- The idle time is about a dozen short gaps between the small passes ahead of SSAO: mesh preprocessing, shadow cascades and light clustering. No other process uses the GPU in them.
- Shadows, four cascades and the post passes were needed for the gap in the earlier runs. They add passes to that part of the frame, which fits, but I did not test it.

## Ruled out

- **The mesh in the third cascade.** In these runs both worlds have it. By its position it is the cliff under the one raised tile, at (-5, 2). With every Bevy mesh's shadow off, the swamp still took 13.79 and 13.78 in two of three launches and 12.08 in the third; Meadow stayed at 12.05 to 12.07 (`2x2.json`).
- **The camera.** The gap is 1.6 to 1.8 ms at six camera positions (`cameras.json`).
- **Launch order.** Rounds alternate, and the gap follows the world.
- **Time within a launch.** It stays through five windows, a trip to another view and two tier changes (`steps.json`).

## Which worlds pay it

None that a player sees should. A native window has three drawables, and the web page allows 3 frames. Of these, I timed only the browser. A visible native window was not timed, because the MiniMac's screen is locked.

## Older numbers

Every uncapped `--offscreen on` timing before this change could carry the same error, of 0 to about 3 ms a frame. Do not compare it with later runs. That covers the frame times in the swamp, swamp-rim, tundra, desert, volcano eruption and storm cloud checkpoints, and any `docs/perf/` run that used the flag. Only the high camera of the swamp and tundra was timed again. The "light clustering ahead of the shadows costs 1.3 ms" finding came from such runs too. It may be the same effect, and it was not tested again. **Since then** the volcano, storm, desert, light clustering and the parts of the swamp and tundra were timed again: `docs/perf/retime-2026-12-26/`.

## The change

An explicit `--offscreen on` run starts a frame only when fewer than 3 earlier ones are unfinished on the GPU. Capture runs that turn offscreen on by themselves, the window and the web are not touched.

**The picture does not change.** Stills of both worlds at 4K and 1440p, two runs a build (`stills.jpg`, `stills.json`): the builds differ by at most 8 of 255, and two runs of the old build by up to 13.

`make kit-check`, `make checkall-ci` and `make thumbs` exit 0 on `91d69b3` on the MiniMac, and `thumbs` changed no tracked file. Later commits change only docs and one code comment. No shader changed, so `web-smoke` was not run.

## Not known

- Why Metal leaves those gaps when many frames wait, and why the swamp and tundra worlds trigger it almost every time and Meadow does not.
- The split of the swamp's and the tundra's cost into parts was not timed again with the limit here. It was later: `docs/perf/retime-2026-12-26/`.

## Reproduce

`probe.patch` applies to `ba9d7b5` and adds the switches (hide cells, stop shadows, limit waiting frames, keep every frame's time). From the repo root, with a release build:

```bash
node docs/perf/swamp-meadow-gap-2026-12-26/run.mjs target/release/hex-world docs/perf/swamp-meadow-gap-2026-12-26/arms/inflight-empty.json out.json
```

`arms/<name>.json` made `<name>.json`. In some files the emptied Meadow world is `meadow-empty`, in others `swamp-as-meadow-empty`; it is the same world. `TRACE=<folder>` records a trace of each launch, and those launches' second windows (`#1`) are slowed by it. `idle.py`, `timeline.py` and `order.py` read the exported traces, `web.mjs` times the browser, and `stills.sh` with `stills.py` compares pictures.
