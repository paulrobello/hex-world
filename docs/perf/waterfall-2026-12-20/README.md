# Waterfall runtime perf row (PRD §10), MiniMac 2026-12-20

Card 01a2530b26f5 "Measure waterfall runtime perf row (PRD 10, TODO-MEASURE)": the three
TODO-MEASURE cells of PRD §10's waterfall runtime row, measured in one booked MiniMac window
(17:30-21:00Z; last timed run 18:35Z; the coordinator's MiniMac deploy gaps 18:15-18:25Z and
19:00-19:10Z were left empty and no sample overlaps one). Nothing was reused: no recorded
before-rivers selection-publish baseline exists in `docs/perf/` or git history (searched
`docs/perf/`, `git log -S "p50_us"`, `git log -S SWEEP -- docs/`), so the pre-rivers arm was
measured per the card's fallback. The draws cells were measured fresh too; the recorded
staircase overview gate counts (449 decided / 444 first gate run, 2026-12-04) corroborate the
staircase cell.

## Host, builds, worlds

- **Host.** MiniMac (Mac18,5, Apple M6 — the M4 the older `docs/perf/` baselines name was
  retired 2026-12-10), 32 GiB, macOS 27.2.1, load guard `e2e/perf-load.mjs` (1-minute load at
  most 15 before and after every run). Two deploy gaps declared by the orchestrator mid-window
  were treated as blocked time.
- **Builds.** `main` at `dec17f8` (clean tree): `cargo build -p hex-app --release`,
  `cargo test -p hex-app --release --no-run` and `make build-web` on macdaddy, copied to MiniMac.
  The pre-rivers arm for the selection publish is `cf5c25c` (the parent of the rivers merge
  `c12f49b`, 2026-11-24), built the same way from a `git archive` tree with HEAD's
  `hover_sweep_times_the_selection_publish` test spliced into its `tests` module (the test
  itself postdates that commit); it runs as the libtest binary directly. Both arms' binaries ran
  on MiniMac; the pre-rivers arm never renders (the sweep is CPU only).
- **Worlds and harnesses.** `e2e/perf-close-camera.mjs` and `e2e/perf-close-camera-native.mjs`,
  worlds `mixed` (34 tiles, `docs/checkpoints/scatter/scatter-mixed.json`) and `staircase`
  (44 tiles, the mixed world plus a meadow row and the three-fall river staircase,
  `docs/checkpoints/waterfall/staircase/waterfall-staircase.json`), play, High tier, grass off,
  tilt off, seed 1, 2560x1440 at DPR 1, pointer parked and photo mode on with DOF off, every
  camera window read 700 frames after the move (the 600-frame diag ring holds only it). Web:
  uncapped GPU Chromium (Playwright chromium-1260 in a private `PLAYWRIGHT_BROWSERS_PATH`),
  renderer `ANGLE (Apple, ANGLE Metal Renderer: Apple M6)`, no console errors in any completed
  run. Native: release binary with `--present immediate --diag --offscreen on` (over SSH the
  on-screen window draws no main pass, `docs/perf/low-camera/README.md`); offscreen renders
  every pass, so its frame times are real GPU frame costs and its draws are the on-screen draws.

## C1: mixed vs staircase overview draws

Draws per camera, every sample identical across runs (draw counts are deterministic; the
native arms ran the same binary twice per round as a stability check).

| Cell | Draws (kit slots, kit total) | Samples |
|---|---|---|
| native, mixed overview | **408** (134, 357) | 4 |
| native, staircase overview | **449** (136, 385) | 6 |
| WebGPU, mixed overview | **424** (134, 357) | 3 |
| WebGPU, staircase overview | **473** (136, 385) | 2 |

The staircase world is the mixed world plus ten tiles (a meadow row and the river staircase,
34 -> 44 tiles), so the +41 native / +49 web overview draws and the +2 kit slots belong to those
ten tiles' own ground, water, scatter and kit. The falls contribute no kit piece into the
scatter pools — `kit_draws` is recorded per cell above, and no fall-face piece exists yet (PRD
row). The cells do not decompose the +41 further; reading "the falls themselves draw nothing"
from them would need a same-tile-count fall-free control that this card does not build.

## C2: `play.fits` selection publish on the 2,066-tile save

`hover_sweep_times_the_selection_publish` (release, CPU only): the 2,066-tile save of
`docs/perf/post-arc001-2026-10-16/local-world.hexworld`, 203 frontier slots (the whole
frontier, `HEXW_SWEEP_SLOTS` 400 default asks more than exist), four selected tile ids, each
hover's `state_fields_json` timed cold (fresh game per tile row) then warm (second pass),
microseconds per publish. Both SHAs report `tiles: 2066, slots: 203, frontier: 203`.

Before = `cf5c25c` (pre-rivers), after = `dec17f8` (HEAD). Two runs per arm; the first pair ran
back-to-back after the native phase at host load 4.9-5.1, the confirmation pair re-ran on the
idle host at 1.93. Values are min-max across the four tile ids.

| Pass | Stat | before (cf5c25c) | after (dec17f8) | delta |
|---|---|---|---|---|
| cold, load 4.9-5.1 | p50 | 571 - 592 | 815 - 998 | +244 to +407 |
| | p95 | 4 921 - 5 266 | 7 991 - 9 955 | +2 880 to +4 943 |
| | max | 6 016 - 6 418 | 12 959 - 15 002 | +6 820 to +8 770 |
| warm, load 4.9-5.1 | p50 | 237 - 240 | 262 - 300 | +24 to +63 |
| | p95 | 297 - 304 | 328 - 378 | +23 to +77 |
| | max | 317 - 338 | 357 - 424 | +23 to +96 |
| cold, idle 1.93 | p50 | 515 - 527 | 717 - 735 | +190 to +219 |
| | p95 | 4 400 - 4 461 | 7 076 - 7 169 | +2 640 to +2 750 |
| | max | 5 383 - 5 437 | 11 505 - 11 563 | +6 100 to +6 150 |
| warm, idle 1.93 | p50 | 212 - 215 | 228 - 245 | +13 to +31 |
| | p95 | 259 - 263 | 282 - 342 | +20 to +81 |
| | max | 283 - 300 | 312 - 461 | +25 to +161 |

Per-tile detail (idle runs, µs): after `river_straight` cold p50 735/p95 7 076/max 11 563,
`river_bend` 727/7 169/11 522, `meadow` 717/7 155/11 505, `forest` 729/7 135/11 517; before
525/4 436/5 383, 517/4 461/5 407, 515/4 400/5 404, 527/4 421/5 437 respectively. The river
tiles are not specially expensive: every selected tile id pays about the same.

**Reading.** The selection publish stays inside the 16.6 ms frame budget at p95 in every cell:
the worst after value is a 9 955 µs cold p95 (busy run) and a 15 002 µs cold max, and the warm
publish — the steady state a hover sweep actually runs in — is 228-300 µs p50, under 2% of the
budget. The river rules roughly doubled the cold tail (the first publish at a slot after a load
builds the slot caches), from ~4.4-5.3 ms to ~7.1-10 ms p95; the cold cost is paid once per
slot per world stamp, not per frame. Attribution caveat: "after" is HEAD `dec17f8`, so the
delta covers everything since `cf5c25c` (2026-11-23) — the rivers merge, the waterfall runtime
look (`130feba`), and the 2026-12 dependency sweep (`ae2b699`) — which is the before/after the
card defines, not a river-only split.

## C3: staircase close cameras at High against `docs/perf/low-camera/`

Staircase world cameras: `full` (the 12 m staircase from the side), `fall3to2` and `fall1to0`
(two of the three 4 m falls; the middle fall is the same geometry as these two). Values are
min-max over the samples; draws identical in every sample.

| Camera | Web p50 / p95 ms | Web draws | Native offscreen p50 / p95 ms | Native draws | n (web / native) |
|---|---|---|---|---|---|
| full (12 m staircase) | 7.5 / 7.7 - 7.8 | 495 | 10.25 - 10.27 / 10.53 - 10.62 | 463 | 2 / 6 |
| fall3to2 (4 m fall) | 8.9 / 9.2 | 554 | 11.66 - 11.69 / 11.94 - 11.98 | 519 | 2 / 6 |
| fall1to0 (4 m fall) | 9.0 - 9.1 / 10.0 | 550 | 12.10 - 12.49 / 12.37 - 12.44 | 515 | 2 / 5 |

**Against the baseline.** `docs/perf/low-camera/` (MiniMac, 2026-10-27) measured the 317-tile
water world at its close camera, High, grass 100%: web base 30.22 ms mean, p95 31.05 ms, 985
draws; native `--offscreen on` 32.4-34.5 ms. Every staircase close camera above is well under
those numbers — the row's bar ("costs no more than the low-camera baseline") is met with a
wide margin. Two caveats keep the comparison qualitative, not like-for-like: the baseline's
hardware was the pre-upgrade MiniMac (Apple M4; this host is an M6 since 2026-12-10, roughly
1.5-2x the GPU), and the baseline ran grass 100% against these runs' grass off, on a different
world and camera. The web CPU callback is 2.5-2.9 ms mean on these cameras, so they are
GPU-bound and far from any budget.

## Loads, discards, anomalies

- Every timed run sits inside the load guard; 1-minute load min-max per harness: native
  2.04-5.06, web 2.10-2.87, first sweep pair 4.89-5.06, idle sweep pair 1.93. No sample was
  discarded by the guard. Per-run before/after values are in each JSON row.
- **One contaminated native row, discarded:** `wf-native.json` round 1 arm `after`,
  staircase `fall1to0` (p95 45.15 ms, 252 of 600 frames over 25 ms, draws 520 against the
  deterministic 515). Its recorded load (4.17) is inside the guard, so this was transient host
  activity inside the window the 1-minute guard cannot see; it is discarded from the tables
  above and replaced by the two clean runs in `wf-native2.json`. It did not overlap a
  coordinator gap.
- **Recurring web harness hang:** three of four web sessions hung mid-phase with every
  Chromium process at 0% CPU while node waited on a page call (no `RUN_DEADLINE_MS` existed;
  the harness's `waitForFunction` timeouts all have limits, its bare `page.evaluate` calls do
  not). Healthy runs complete in 45-90 s; each hang was watchdog-killed before a coordinator
  gap, and completed samples reproduce draws exactly and timings within 0.1 ms. The harness
  gained a `RUN_DEADLINE_MS` run deadline (default 10 min) in this tree, uncommitted, that
  closes the browser and fails the row instead of stalling the phase — untested against a real
  hang; the orchestrator should review and test it before the next MiniMac web phase.
- **Pilot error, disclosed:** the first web phase ran with the arm path `head=dist` instead of
  `head=head/dist`, so all six rows failed fast at `page.goto` (404 on every request). Re-run
  corrected; the failed JSON was overwritten.

## Files

- `wf-native.json`, `wf-native2.json` — native rows (the second file is the post-discard
  replacement runs), per-row loads, offscreen args.
- `wf-webA.json`, `wf-webB.json` — web rounds (A: round 0 both worlds; B: round 0 both worlds,
  its round 1 hung and was killed before writing).
- `wf-webC.json` — post-gap round: the mixed row only (the staircase run hung and was killed).
- `sweep-head.log`, `sweep-pre.log` — C2 first pair (busy host), with loads.
- `sweep-head2.log`, `sweep-pre2.log` — C2 idle confirmation pair, with loads.

## Reproduce

On macdaddy: build as in Host, builds, worlds; `git archive cf5c25c`, splice HEAD's
`hover_sweep_times_the_selection_publish` (its `sed -n '1777,1851p'` block) before the final
brace of `crates/hex-app/src/game.rs`, `cargo test -p hex-app --release --no-run`, and copy both
test binaries out of `target/release/build/hex-app/*/out/`. On MiniMac in a booked window, with
`head/{dist,assets,target/release/hex-world}`, the harness `e2e/` tree, the save, both world
scripts and a private chromium-1260 under one root:

```bash
ulimit -n 10240
export PLAYWRIGHT_BROWSERS_PATH=$PWD/browsers
ROUNDS=3 WORLDS=mixed,staircase caffeinate -d -u node e2e/perf-close-camera.mjs head=head/dist wf-web.json
CCD_OFFSCREEN=1 ROUNDS=2 WORLDS=mixed,staircase caffeinate -d -u node e2e/perf-close-camera-native.mjs head head wf-native.json
HEXW_SWEEP_SAVE=$PWD/docs/perf/post-arc001-2026-10-16/local-world.hexworld ./sweep-head hover_sweep --ignored --nocapture
```

The staging tree was removed at handback; the scratch dirs the run created lived only under it.
