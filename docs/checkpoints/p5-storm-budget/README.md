# P5 storm frame budget (owner PFQ4 O1)

Archived 2026-12-23. This is the measurement study behind owner SBQ3 O1; the shipped build and its numbers are in `docs/checkpoints/p5-storm-quarter/`. The variant code (`HEXW_SKY_TUNE` and the half-resolution pass) never merged and its branch is gone, so the scripts here do not run on `main`. The raw `stills/` were not kept; the sheets and crops are.

Status: measurement only, nothing merged. Owner asked 2026-12-22 to measure O1 variations and O4 on the MiniMac. The branch carries the switchable variants (below), not a chosen fix. The budget is +0.75 ms over clear at the `transparent` p95.

## Variant measurements (2026-12-22, MiniMac M6, High, 2560x1440)

One variant binary and one main binary (`ef35a01`), `e2e/perf-precip-native.mjs`'s camera, world, seed and fixed clocks, 900 frames per sample, driver `variants.mjs`. Five rounds, every round runs every (variant, arm) once in a fixed order, so drift hits all arms alike. Each sample is guarded: host 1-minute load at most 15 before and after (the maximum over all 160 samples was 5.6, none discarded) and no other tree's `hex-app`, `hex-world`, `perf-precip`, `cargo` or `make` process running (it waited once, for a `git clone`, which is not a build). `gpu_trusted` is false on Metal: the `transparent` segment is the script's own split, and the total p95 and total p50 are the cross-check (below). Raw: `perf/variants.json`, `perf/variants.log`; table from `python3 aggregate.py`.

Switches (`HEXW_SKY_TUNE=early,fine,bend,div`, `SkyTune` in `crates/hex-render/src/sky.rs`; `main` runs the main binary, every other row the variant binary):

- **early** (O1a): stop summing lobes once the optical depth reaches it. `a8`, `a5` and `a3` use 8, 5 and 3. The test is at the clump level and inside the lobe loop, so no further noise runs.
- **fine = 0** (O1b, `b`): the fine `bank_noise` octave is dropped from the billow. It is the second of the two 8-corner noise evaluations per lobe hit.
- **O1c**: `c5` and `c3` are fine = 0 with early 5 and 3.
- **bend = 0** (`nb`): the three `weather_noise3` domain-bend samples per lobe hit are dropped. Not requested, added because it is the other per-hit noise cost. `x3` is early 3 with fine and bend both off, the cheapest look-altering O1 point.
- **O1d** (once per lobe hit instead of per step): not built. The noise is already sampled once per lobe hit, at the ray's closest approach (`sky_lobe_tau` is a closed form with no steps), so there is no per-step noise to hoist.
- **O4** (`h2`, `h4`): the cloud term (`sky_cloud_view`, the lobes plus the cover veil) is drawn by a fullscreen pass into an `Rgba16Float` target at 1/2 (`h2`) or 1/4 (`h4`) of the view's width and height, storing (opacity, opacity times shade). The sky fragment samples it with a plain bilinear filter at its pixel's uv and composites exactly as before. The sky gradient, sun, moon, stars and the replaced background stay at full resolution. The upsample is plain bilinear: no depth or edge awareness.

Segment `transparent` p95 in ms, median of 5 rounds, delta over the clear arm of the same variant (clear is 0.61 on main, 0.61 on `vbase`, 0.60 on `h2`, 0.59 on `h4`; variants with no clear arm use main's):

| Variant | Storm 1.0 | Clouds 0.85 | Clouds 0.6 | Storm total p95 | Max load |
|---|---|---|---|---|---|
| main (main binary) | 2.09 (+1.48) | 2.03 (+1.42) | 1.07 (+0.46) | 21.05 | 5.6 |
| vbase (variant binary, switches off) | 2.12 (+1.51) | 2.07 (+1.46) | | 21.85 | 5.2 |
| a8: early 8 | 1.91 (+1.30) | 1.85 (+1.24) | | 21.57 | 4.5 |
| a5: early 5 | 1.81 (+1.20) | 1.72 (+1.11) | | 21.50 | 3.9 |
| a3: early 3 | 1.71 (+1.10) | 1.65 (+1.04) | | 21.34 | 3.9 |
| b: no fine octave | 1.85 (+1.24) | 1.77 (+1.16) | | 21.39 | 3.2 |
| c5: early 5, no fine | 1.60 (+0.99) | 1.53 (+0.92) | | 21.16 | 4.4 |
| c3: early 3, no fine | 1.52 (+0.91) | 1.46 (+0.85) | | 21.04 | 4.4 |
| nb: no bend | 1.93 (+1.32) | 1.88 (+1.27) | | 21.50 | 4.5 |
| x3: early 3, no fine, no bend | 1.41 (+0.80) | 1.34 (+0.73) | | 21.10 | 4.6 |
| h2: O4 half resolution | 0.88 (+0.28) | 0.70 (+0.10) | 0.70 (+0.10) | 20.92 | 4.6 |
| h4: O4 quarter resolution | 0.88 (+0.29) | 0.71 (+0.12) | 0.70 (+0.11) | 20.59 | 4.6 |

Main's other arms (same run): clear 0.61, rain 1.0 1.10 (+0.49).

Findings:

- **Under +0.75 ms over clear: only O4.** `h2` and `h4` storm are +0.28 and +0.29 ms, with the clouds-alone arms near +0.1. No O1 variant gets there. `x3`, which drops both noise octaves and stops at optical depth 3, is +0.80 (storm) and +0.73 (clouds 0.85): it clears the line on clouds alone and misses it on the storm by 0.05 ms, within the spread, at a visible look change (below).
- **Costs of each O1 piece at the storm** (against main's 2.09): early 8, 5, 3 save 0.18, 0.28, 0.38; dropping the fine octave saves 0.24; dropping the bend saves 0.16; fine off plus early 5 saves 0.49 and plus early 3 saves 0.57. The pieces add roughly, so O1 alone costs look to reach the line.
- **O4 costs nothing when the sky is clear**: `h2` clear is 0.60 and `h4` clear 0.59 against 0.61 on main, because the pass is skipped without cover. On the segment quarter resolution buys nothing over half (+0.29 against +0.28 on the storm): what remains is the rain particles and the full-resolution composite, not the lobes.
- **The overcast sky gets cheaper too**: cover 0.6 drops from +0.46 over clear to +0.10 with O4.
- **The totals back the direction and not the size.** `gpu_trusted` is false, so I compared storm minus clear on the frame total, same variant, median of 5 rounds. p50: main 1.65 ms, `h2` 1.06, `h4` 0.65. p95: main 1.13, `h2` 0.44, `h4` -0.08. The segment says main 1.48 and `h2` and `h4` +0.28. So the total saves 0.6 ms (`h2`) and 1.0 ms (`h4`) of a 1.65 ms storm overage at p50, against the segment's 1.2, and on the total p50 `h2` is still +1.06 over clear, above the line, where the segment has it at +0.28. The total p95 delta is noisy (round spread about 0.5 ms on a 20 ms frame, and the unsplit totals carry segment moves that are Metal artefacts, for example shadow and prepass moving by +2.6 and -3.5 ms p50 between clear and storm on every variant). Read the segment as the ranking, the totals as a sign that the real saving is between 0.6 and 1.2 ms for O4, and do not take `h2` as proven under +0.75 on the total p50. `h4` is.
- **The variant binary with every switch off (`vbase`) costs 0.03 to 0.04 ms over main** at the storm, the price of the `tune` branches. It is inside the 0.15 ms run-to-run spread, so a merged version would drop the unused switches.

## What O4 costs in code

New: `crates/hex-render/src/sky_cloud_pass.rs` (241 lines) and `assets/shaders/sky_cloud_pass.wesl` (19 lines). The cloud code moved verbatim to the library `crates/hex-render/src/sky_cloud.wesl` so the new pass and the sky fragment share it (a rename of about 330 lines in `sky.wesl`, which keeps the fragment). The pass is one fullscreen render pass in the main pass, between the transmissive and transparent passes. It adds a render target (`Rgba16Float`: 7.4 MB at half resolution and 1.8 MB at quarter, for a 2560x1440 view), sized from the game camera each frame (`SkyCloudPassFrame`, extracted to the render world), a pipeline, a bind group per frame (view uniform plus the sky uniform) and two bindings on the sky material (texture 101, sampler 102), which is one sampled texture on the sky fragment (the budget is 16 per stage, the sky uses 1 plus the view's). The upsample is bilinear: edges soften to the target's texel, and thin features lose contrast. A depth- or edge-aware upsample would need the cloud opacity gradient, not scene depth, because the clouds sit behind all geometry, so a joint-bilateral on the target's own opacity is the natural next step. Not built, and the look numbers and the zoomed crops below are the plain bilinear's.

## Look difference against main

Stills at 1280x800, noon, `variant-stills.json` (`stills.py` writes it), each variant under its own `HEXW_SKY_TUNE` on the same fixed clocks, in `stills/<variant>/` (`main` is the main binary's). The sky region is the set of pixels the sky layer draws, taken from a mask run of the same script with the sky drawn flat magenta (`HEXW_SKY_TUNE` divisor -1, `stills/mask/`): 32.7% of the horizon frames, **0% of the play-camera frames, which look down at the town and show no sky**. So the play camera's storm and clouds 0.85 stills are in `stills/` for the owner, and their sky difference is not defined. Mean and maximum absolute difference per channel value (0 to 255) over the sky pixels, from `compare.py` (`look-diff.json`):

| Variant | Horizon, storm 1.0 (mean / max) | Horizon, clouds 0.85 | Horizon, clouds 0.6 |
|---|---|---|---|
| a8 | 0.2 / 8 | 0.23 / 9 | 0.05 / 6 |
| a5 | 0.31 / 11 | 0.33 / 11 | 0.05 / 7 |
| a3 | 0.44 / 17 | 0.45 / 17 | 0.06 / 10 |
| b | 0.71 / 40 | 0.75 / 38 | 0.14 / 26 |
| c5 | 0.84 / 40 | 0.88 / 38 | 0.16 / 26 |
| c3 | 0.94 / 40 | 0.96 / 38 | 0.15 / 25 |
| nb | 1.33 / 71 | 1.33 / 75 | 0.25 / 57 |
| x3 | 1.53 / 68 | 1.55 / 69 | 0.25 / 47 |
| h2 | 0.64 / 28 | 0.66 / 22 | 0.15 / 20 |
| h4 | 1.23 / 45 | 1.27 / 49 | 0.29 / 39 |

How to read them: the sky in these frames is dark (the storm dims it), so a mean of 1 is about 1% of full scale and the maximum is what a cloud edge or a dimmed lobe moves. Early out at 8 and 5 changes almost nothing (max 8 and 11) and early 3 is max 17. Dropping the fine octave (`b`) moves the edges (max 40). Dropping the bend (`nb`, `x3`) changes the cloud shapes most (max 71 and 68). O4 half resolution (`h2`) is a mean 0.64 and max 28, all of it edge softening, and quarter resolution (`h4`) is mean 1.23 and max 45.

## Sheets

- `crop-sv-horizon-storm.jpg`, `crop-sv-horizon-c85.jpg`, `crop-sv-horizon-c60.jpg`: a zoomed 320x200 native-resolution crop of the cloud edges (nearest-neighbour to 640x400), every variant in a grid with main first and its sky diff in the label. This is where O4's soft edges show: `h2` softens the cloud edges slightly and `h4` blurs them visibly into blocky steps. Both leave the cloud interiors alone. This is a reading of the crops, not a measured edge width.
- `sheet-sv-*.jpg`: the same shots as whole frames at half size, for all five (`sv-play-storm`, `sv-horizon-storm`, `sv-play-c85`, `sv-horizon-c85`, `sv-horizon-c60`).
- Rebuild: `python3 compare.py` (Pillow and numpy).

## Not done

- The play camera frames no sky, so the play stills carry no sky difference. A camera pitched toward the horizon would have, but the owner asked for the play camera as it is.
- O1d was not built (there is no per-step noise to hoist, above).
- O4 uses a plain bilinear upsample. A depth- or edge-aware upsample was not built, and the sky has no depth to key on, so only a joint-bilateral on the cloud target's own opacity is a candidate.
- Timing ran only at High 2560x1440 on the one camera and world. Nothing was measured on Low, on the web build or in a browser, and no variant was run through `make checkall-ci` (only `cargo test -p hex-render`, 212 passed).
- The scaffolding (`SkyTune`, the early-out and fine/bend switches, the `HEXW_SKY_TUNE` environment variable, the sky mask) is measurement code, not shippable: a merge of any variant would carry only that variant.


## Earlier session: main against the restructured branch (superseded)

The first measurement, before the owner's 2026-12-22 request. The branch's lobe restructure (`3d1a8a3`, `4b35503`) measured equal to main on the storm, so it was dropped from this branch (`f2993d9` restores main's `sky.wesl` and `sky.rs`) and the variants above build on main's lobes.

### What was measured

Native `e2e/perf-precip-native.mjs`, High tier, 2560x1440 offscreen, the saved 2066-tile world, `river` camera, fixed clocks, GPU timing `transparent` segment, p95 in ms. MiniMac (Apple M6). Main (`9358c02`) and the branch (`4b35503`) alternated per round, 3 rounds each, so drift hits both. Both arms run one binary: the sky shader is a runtime asset read from the checkout's `assets/`, so each arm ran from its own checkout. The 1-minute load was at or below 15 before and after every sample (the maximum is in the last column). Raw files: `perf/base-r{1,2,3}/precip-perf.json` (main) and `perf/A-r{1,2,3}/` (branch).

`gpu_trusted` is false on Metal in both arms: the per-segment split is the script's own reading, and the total p95 is the cross-check. The budget reads as the delta over clear (PQ11 O1).

| Arm | Main transparent p95 (3 runs, median) | Branch (3 runs, median) | Main delta over clear | Branch delta over clear | Load before/after max (main / branch) |
|---|---|---|---|---|---|
| clear | 0.63 0.65 0.64 (0.64) | 0.62 0.65 0.59 (0.62) | 0 | 0 | 14.58 to 12.07 / 6.37 to 5.90 |
| rain 1.0 | 1.09 1.12 1.25 (1.12) | 1.21 1.10 1.08 (1.10) | +0.48 | +0.48 | 12.07 to 10.30 / 5.90 to 5.31 |
| storm 1.0 | 2.22 2.09 2.11 (2.11) | 2.28 2.15 2.06 (2.15) | +1.47 | +1.53 | 10.30 to 8.71 / 5.31 to 5.38 |
| clouds 0.85 alone | 2.24 2.07 2.05 (2.07) | 2.42 2.11 2.04 (2.11) | +1.43 | +1.49 | 8.71 to 7.38 / 5.38 to 7.92 |

Run-to-run spread is about 0.15 ms, so the branch and main are equal on the storm. The sky's cloud lobes at cover 0.85 cost almost the whole storm overage (clouds 0.85 alone: +1.4 to +1.5 ms; rain particles add about 0.1 ms on top).

### What this session found

- `3d1a8a3` (deferring each clump's amplitude until a lobe met the ray) made plain rain and cover 0.6 slower than main: rain 1.38 vs 1.08, clouds 0.6 1.24 vs 1.06 on the first comparison. `4b35503` restores the eager amplitude early-out, which puts those arms back at main.
- Culling in `sky_cloud_lobes` is used up. The restructure buys at most 0.07 ms at a storm. The cost sits in the noise inside `sky_lobe_tau` for lobes that really meet the ray.
- Single-round probes on the branch (noisy, one sample each, not recorded as results): an early out at optical depth 8 saved about 0.1 to 0.15 ms of 2.0; pinning the billow noise to a constant dropped clouds 0.85 from 2.0 to about 1.5 and clouds 0.6 from 1.05 to 1.0.

### Not done

- Criterion 1 (storm p95 particle segment at most 0.75 ms over clear): not met. Storm is +1.5 ms on both main and the branch.
- Criterion 2 (storm still reads as heavy rain in in-engine shots, owner sees them before merge): not done. `storm-budget.json` is committed and `sheet.py` is ready, but no before/after stills exist because MiniMac stayed occupied by other agents' perf and capture chains. Rebuild with `make shots-precip` on the branch and on main's binary into `before/` and `after/`, then `python3 sheet.py`.
- Criterion 3 (`make checkall-ci` green): not run.

### Owner questions

- **SBQ1.** How should the storm get under 0.75 ms over clear? Options: O1 cut the sky cloud lobes' noise cost for the storm only (drop the fine octave, lower the early-out optical depth) and re-check the look against main in stills; O2 lower the storm's minimum cloud cover from 0.85 toward 0.75 (measure `clouds75` first), a visible change to the storm's sky; O3 accept the storm as a rare state over budget (PFQ4 O2). Recommendation: O1, because the particles are not the cost and the rain is untouched, then O2 only if O1 cannot reach the line.
- **SBQ2.** Should the rain stay as is? Rain 1.0 costs +0.48 ms and the particles add only about 0.1 ms in a storm. Options: O1 leave the rain alone (recommended); O2 fewer, longer streaks. Recommendation: O1, since thinning the rain buys almost nothing.
