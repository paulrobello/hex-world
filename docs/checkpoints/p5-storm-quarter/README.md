# P5 storm clouds at quarter resolution, with an edge-aware upsample (owner SBQ3 O1)

The sky's cloud lobes are drawn by a pass at a quarter of the view's width and height, and the sky layer upsamples them. Lobes, colours, cover and rain (SBQ2 O1) are unchanged. Code commit `c4f73d3`, measured against main at `5be987f` on the MiniMac M6. Not merged.

## Result

**Timed again 2026-12-26** with the timing fix `fc2bfc8` (`docs/perf/retime-2026-12-26/`), in frame time without markers. At the timing camera a storm adds +0.46 ms p50, within the budget. At p95 it adds +0.75 ms (+0.21 to +1.29 over 12 rounds, 4 of them over 0.75), or +0.81 without the one round that overlapped a backup, so **whether p95 meets the 0.75 ms budget is not settled**. The horizon camera reads +1.55 p50 and +1.63 p95. All other figures in this file were measured before the timing fix, and the merge was approved on them.

- **Card bar (a storm at most +0.75 ms over clear at High): met at the timing camera.** Frame time without timing markers: +0.44 ms mean, +0.46 p50, +0.51 p95 (main +1.38, +1.43, +1.19). The marked segments the bar was set on (`opaque` plus `transparent`) agree: +0.45 p50 and +0.67 p95, though one of the five rounds read +0.81 at p95 and their clear-sky reading is off (see "The clear-sky reading").
- **The horizon camera, mostly sky, is over it:** +1.35 ms mean, +1.20 p50 and **+2.59 p95** without markers (main +3.81, +3.84, +3.83). The slowest frames gain least there, and why is not known (SCQ2).
- **A clear sky costs nothing more than main** without markers: +0.04 ms and -0.01 ms mean at the two cameras.

## What it is

- **The pass** (`crates/hex-render/src/sky_cloud_pass.rs`, `assets/shaders/sky_cloud_pass.wesl`): one fullscreen draw into an `Rgba16Float` target of 640x360 (1.8 MB) for a 2560x1440 view. It follows the game camera's size, so window resizes and photo exports are covered. The game has no separate render scale. Under a clear sky there is no draw and the target is one texel.
- **The upsample** (`cloud_at` in `assets/shaders/sky.wesl`):
  1. The target stores the lobes' optical depth to the power 0.4. That is close to linear across a lobe's edge, so one bilinear fetch keeps an edge that a fetch of the opacity would smear.
  2. Four more fetches measure how much the opacity varies over two texels. Where that is high (standard deviation 0.08 to 0.16) the pixel evaluates its own lobes, blended in over the range so that no pixel switches between frames.
  3. The target ignores the antialiasing jitter, and the sky finds its texel through the unjittered projection.
- **Not ready yet:** a target the pass has not drawn reads 0, and each pixel then evaluates its own lobes.
- **Bindings:** one more sampled texture. The sky layer samples 10 beside refracting water (limit 16), now asserted in `make web-smoke`.

### The pass-order fix

**Timed again 2026-12-26** with the timing fix `fc2bfc8` (`docs/perf/retime-2026-12-26/`), one build with the pin and one without: leaving the pin out costs +0.96 ms p50 at the timing camera (+0.93 to +0.98 over four rounds) and +0.18 at the horizon (+0.14 to +0.19), under a clear sky. The cost is real, and smaller than the figures below, which were measured before the timing fix. The pin stays.

Bevy 0.20.1 leaves its light clustering (`cluster_on_gpu`) unordered against the early shadow passes. Adding the cloud pass to the schedule moved it from after them to the front of the frame, which cost **+1.32 ms** (timing camera) and **+0.71 ms** (horizon) under a clear sky, although the cloud pass drew nothing. `c4f73d3` pins the prepass set after the early shadow passes, where main runs it. Storm minus clear hides this, because both sides carry it. The prototype's builds show the same extra `preprocess` time, so its numbers probably carried it too. Any new `Core3d` system could cause it again on a branch without the pin.

## Timing

MiniMac M6, High, 2560x1440, offscreen, the saved 2,066-tile world, main and the branch interleaved (`timing.mjs`). Every sample had a 1-minute load of 15 or lower before and after, with no build or CI job running. `gpu_trusted` is **false** on Metal.

### Segments, over the same build's clear sky (5 rounds, 100 samples, load 1.7 to 4.1, none discarded)

| Camera | Weather | Build | `opaque`+`transparent` p50 | p95 | Whole frame p50 | p95 |
|---|---|---|---|---|---|---|
| timing | storm | main | +1.24 | +1.58 | +1.56 | +0.81 |
| timing | storm | **branch** | **+0.45** (0.45 to 0.63) | **+0.67** (0.39 to 0.81) | +0.39 | -0.22 |
| timing | rain | main | +0.39 | +0.63 | +0.75 | -0.09 |
| timing | rain | branch | +0.45 | +0.68 | +0.28 | -0.38 |
| timing | clouds 0.85 | main | +1.14 | +1.51 | +1.45 | +0.81 |
| timing | clouds 0.85 | branch | +0.32 | +0.43 | +0.19 | -0.43 |
| timing | clouds 0.6 | main | +0.18 | +0.55 | +0.52 | -0.27 |
| timing | clouds 0.6 | branch | +0.31 | +0.44 | +0.06 | -0.52 |
| horizon | storm | main | +3.94 | +3.15 | +3.83 | +3.59 |
| horizon | storm | branch | +0.97 | +1.01 | +1.14 | +0.84 |
| horizon | clouds 0.6 | main | +1.47 | +0.66 | +1.29 | +1.14 |
| horizon | clouds 0.6 | branch | +0.29 | +0.30 | +0.16 | -0.02 |

`python3 table.py` prints every row and range from `perf/timing.json`.

### Frame time without the markers (`GPU_TIMING=off`, real clock, 5 rounds, load 3.1 to 7.6)

Frame time in ms, medians of the rounds:

| Camera | Weather | main mean | p50 | p95 | branch mean | p50 | p95 |
|---|---|---|---|---|---|---|---|
| timing | clear | 17.99 | 17.90 | 18.76 | 17.99 | 17.91 | 18.58 |
| timing | storm | 19.37 | 19.33 | 19.95 | 18.43 | 18.37 | 19.09 |
| horizon | clear | 13.51 | 13.45 | 13.98 | 13.55 | 13.49 | 13.98 |
| horizon | storm | 17.32 | 17.29 | 17.81 | 14.90 | 14.69 | 16.57 |

Storm over the same build's clear sky, with the range over the rounds:

| Camera | Build | mean | p50 | p95 |
|---|---|---|---|---|
| timing | main | +1.38 (1.37 to 1.60) | +1.43 (1.30 to 1.50) | +1.19 (1.07 to 2.11) |
| timing | **branch** | **+0.44** (0.07 to 0.47) | **+0.46** (0.05 to 0.48) | **+0.51** (0.12 to 0.60) |
| horizon | main | +3.81 (3.77 to 3.83) | +3.84 (3.76 to 3.85) | +3.83 (3.52 to 3.99) |
| horizon | branch | +1.35 (1.35 to 1.50) | +1.20 (0.96 to 1.32) | +2.59 (2.44 to 2.78) |

In a horizon storm the branch's p95 sits 1.7 ms above its mean, against 0.5 ms on main. Two other runs show the same (`perf/order-only-frame.json`: p95 +2.77; `perf/frame-before-order-fix.json`: +2.84), so it is not noise. The segments did not show it (+1.01 p95). The branch is still 1.2 ms faster than main at that p95.

`python3 frame.py perf/frame.json` prints both tables. `perf/frame-before-order-fix.json` is the run that found the order problem.

### The clear-sky reading

With the markers on, the branch's own clear sky reads higher than main's: `opaque` plus `transparent` p50 6.17 ms against 4.24, and the whole frame 19.28 against 17.98. A higher clear reading makes storm minus clear smaller. Against main's clear sky the branch's storm would read +2.38 ms p50 and +0.66 p95.

This is not a cost the frame pays: without the markers the clear skies are equal, in two separate runs. A control build (main plus only the order fix, 3 rounds, `perf/order-only-*.json`) also equals main without markers. With them its whole frame reads 0.3 to 0.4 ms high, but its `opaque` does not rise as the branch's does. So the order fix explains part of the whole-frame reading, and **why the branch's `opaque` reads high under a clear sky is not explained**. The marker-free frame time is the number to trust.

## Look

Three columns throughout: main, quarter resolution with plain bilinear, this branch. The branch was shot at `c4f73d3`. Main and plain bilinear are from the earlier pilot run, and plain bilinear was built from the branch before the order fix, which changes no shader. Crops are native pixels enlarged 3x without smoothing.

- `crop-sq-horizon-{storm,c85,c60}-{2560x1440,1280x800}.jpg` and `crop-sq-sky-*`: cloud edges.
- `sheet-sq-{horizon,play,sky}-{storm,c85,c60}.jpg`: whole frames. The play camera frames no sky.
- `strip-pan.jpg`, `strip-drift.jpg`: consecutive frames, and what changes between them beyond main's own change.

| Mean difference from main over the cloud rows (0 to 255) | Plain bilinear | This branch |
|---|---|---|
| Horizon storm, 2560x1440 | 0.98 | 0.52 |
| Horizon storm, 1280x800 | 1.89 | 0.76 |
| Horizon cover 0.6, 1280x800 | 0.42 | 0.23 |

What I see:

- **Storm and cover 0.85:** the crisp, ragged edges are back and close to main. Plain bilinear is blurred, with stair steps at 1280x800.
- **Lost:** faint texture inside the clouds and the finest wisps are a little softer than main.
- **Weakest case, cover 0.6 at 1280x800:** the large cloud keeps its edge, but small dim clouds near the horizon stay soft, not much better than plain bilinear (SCQ1).
- **Motion:** no crawl or popping in the pan or the drift. Pixels changing by more than 8 beyond main's own change, in the 1280x800 pan: 0.147% with plain bilinear, 0.012% here.
- **At whole-frame size** the three are hard to tell apart.

## Clear sky, first frames and resize

- **Clear frames** (`storm-quarter-clear.json`, agents paused, two runs of each build, two sizes): for every camera and size a branch frame is byte-identical to a main frame. Not every run pair is. Repeat runs of one build, main included, differ by one level in up to 179 pixels of the horizon and play frames, so the capture is not fully repeatable, and the branch differs from main by no more than that. With the agents running (`look-diff.json`) all builds differ from each other in a few hundred pixels around moving things.
- **First cloud frames** (`strip-onset.jpg`, `storm-quarter-onset.json`): shot 0, 1, 2 and 4 frames after clouds appear, the branch shows the same clouds as main each time. No black or cloudless frame.
- **Resize:** after a 2x photo export has sized the target up and back and the clouds have moved, the frame matches main as closely as before (`sq-export-2x`, `sq-horizon-resized` in `look-diff.json`). A live window drag was not tested.
- **Not forced:** a frame drawn while the pass's pipeline is still compiling. That path is covered by the design above and not by a capture.

## Gates (MiniMac, commit `c4f73d3`)

`make checkall-ci` exit 0 (initial download 23.90 MiB of 30). `make web-smoke` exit 0 in GPU Chromium. `make thumbs` in its own clone exit 0, no committed file changed. Later commits hold only evidence, scripts and documents.

## After the rebase onto `a4f6192` (the shelter mask)

Commit `45e18bd`, MiniMac, 2026-12-23: the `checkall-ci` legs (`checkall`, `check-wgpu`, `web-size`, `initial-download`) and `make web-smoke` exit 0, and `make thumbs` changed no committed file. Marker-free frame time against main at `a4f6192`, 3 rounds, 24 samples, load 1.7 to 3.5 (`perf/frame-rebased.json`):

- **Clear sky:** equal to main (timing camera 17.97 ms p50 against 18.00, horizon 13.62 against 13.62).
- **Storm over clear, timing camera:** +0.45 p50 and +0.72 p95 (+0.44 to +0.78 over the rounds), main +1.39 and +1.29. The p95 is closer to the 0.75 ms bar than the 5-round run's +0.51.
- **Storm over clear, horizon camera:** +1.29 p50 and +2.80 p95, main +3.81 and +3.92.

## Not done

- No timing on Low or Medium, or in a browser. The look was captured at High only.
- Only noon was shot. Dusk and night clouds use the same pass and were not compared.
- Two readings are not explained: the high clear-sky `opaque` with markers on, and the uneven frame times in a horizon storm.
- The segments and stills were not redone after the rebase, only the marker-free frame time above. Storm minus clear cannot show a pass-order regression, so compare **clear-sky frame time without markers** after any later rebase.

## Owner questions

- **SCR1.** Approve the look for merge? O1 approve (recommended) / O2 another pass.
- **SCQ1.** Small dim clouds near the horizon are softer than main at low cover. O1 accept (recommended: visible only enlarged) / O2 let fainter edges evaluate their own lobes, which costs some of the headroom and needs re-timing.
- **SCQ2.** At the horizon camera a storm costs 1.2 to 1.35 ms over clear on a typical frame and 2.6 ms at p95 (main 3.8). O1 accept, since the bar is set at the timing camera and every figure beats main (recommended) / O2 drop the per-pixel edge step and keep only the sharper stored form: in the pilot it took the horizon segments from +0.99 to +0.47 ms p50, and its edges are softer / O3 find out why the slowest frames gain least before deciding. Raising the edge thresholds is not worth offering: +0.92 against +0.99. Pilot figures are two rounds from before the order fix.

Owner answer, 2026-12-23 ("approved, accepted, accepted"): O1 for all three.

## Rebuild

`python3 make_shots.py` writes the scripts and `make shots-storm-quarter` shoots them. To compare trees: `variant.py` makes the plain bilinear one, `capture.sh` shoots each tree, `sheet.py` builds the sheets and `look-diff.json`. `variant.py` can also make the `field` (SCQ2 O2) and `edge-LO-HI` trees; `perf/pilot.json` has a two-round run of them from before the order fix.
