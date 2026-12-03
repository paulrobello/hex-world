# Far-cascade shadow proxies: MiniMac measurement (2026-12-02)

Card: "Large worlds: far shadow cascades draw every slot at up to three LODs". Design: `docs/superpowers/specs/2026-12-02-far-cascade-shadow-proxies-design.md`. Arms: main `5a8e85e` and the branch (`c115011`, `bac091c`, `c49689e`), with `--shadow_proxy off|<m>` (`?shadow_proxy=` on the web); `on` is the 405 m default.

Run on MiniMac (Mac mini, Apple M4, 10-core GPU, macOS 27) on 2026-12-03 from 03:38 to 04:52 UTC (7:38 to 8:52 PM PST, 2026-12-02), in a booked window. Every run passed the load guard (1-minute load 15 or less before and after). Recorded loads were 1.8 to 9.9, and no sample was discarded or failed. Both checkouts were built on MiniMac (`driver.sh build`).

**Result.** At the 405 m default, the proxies leave the shadow maps byte-identical and the thumbnails identical, but they raise the draws (close camera +54, overview +111), and frame time does not change. At 150 m they cut draws (−56 and −65) and the cascade 2 and 3 indices (by 6 to 16%), make the web frame 0.14 to 0.43 ms faster, and change a few thousand pixels slightly.

## Draw census (native, `census.json`)

`census.sh` runs `docs/checkpoints/far-cascade-lod/world2066.json` on the 2,066-tile save: play, High, grass off, 2560x1440, fixed clocks, offscreen, `HEXW_KIT_QUEUE=1`. Draws count every pass and cascade, with a proxy counted as the runs it draws. Indices are the kit's indices in cascades 2 and 3, proxy indices included.

| Arm | Close draws | Cascade 2 + 3 draws | Cascade 2 / 3 indices | Overview draws | Cascade 2 + 3 draws | Cascade 2 / 3 indices |
|---|---|---|---|---|---|---|
| main, and branch `off` | 1,406 | 327 + 218 | 8.93 M / 3.14 M | 941 | 262 + 223 | 7.18 M / 4.01 M |
| 405 m (default) | 1,460 | 360 + 239 | 8.93 M / 3.14 M | 1,052 | 319 + 277 | 7.18 M / 4.01 M |
| 250 m | 1,383 | 348 + 174 | 8.28 M / 2.89 M | 953 | 297 + 200 | 6.38 M / 3.75 M |
| 150 m | 1,350 | 315 + 174 | 7.96 M / 2.89 M | 876 | 220 + 200 | 6.00 M / 3.75 M |
| 169-hex chunks, 405 m (exploratory) | 1,452 | 360 + 231 | as 405 m | 1,001 | 287 + 258 | as 405 m |
| 169-hex chunks, 150 m (exploratory) | 1,316 | 301 + 154 | as 150 m | 814 | 177 + 181 | as 150 m |
| 331-hex chunks, 150 m (exploratory) | 1,313 | 299 + 153 | as 150 m | 828 | 193 + 179 | as 150 m |

- **Why 405 m adds draws.** A slot's far cells already draw in one instanced (slot, LOD2) draw. The proxies split the same cells across 127 chunk proxies, one draw per run of visible cells. At the close camera, cascade 2's slot draws fall by 35 (310 to 275) while its proxy runs add 68. A far cascade spans most of the world, so a per-chunk proxy cannot beat per-slot instancing on draw count. Only cells that today cast LOD0 or LOD1 (a threshold below 405 m) gain, because their slot draws go away too.
- **Bigger chunks** (exploratory builds, not committed: `PROXY_CHUNK` 169 or 331 with `chunk_radius` extended) cut the runs. At 150 m they reach 1,316 and 814 draws, 6% and 13% under main. Their frame time was not measured.
- **Memory and merge time.** The 19-hex proxies hold 19.3 MB (127 proxies, `proxy_bytes`). The load merge took 3.4, 26.7 and 20.5 ms natively over its three settle waves (`chunks::rebuild` log in `census.json` `merge_log`). The proxies are built even with `shadow_proxy=off`. The web merge time was not measured.

## Shots (`shotdiff.json`, `docs/checkpoints/far-cascade-lod/proxies/`)

Each arm's `draws-close` and `draws-overview` shots compared with a second `off` run (`off2`):

| Arm | Close | Overview |
|---|---|---|
| 405 m (default) | byte-identical | byte-identical |
| main | 0 pixels differ by luminance (one channel by 1) | byte-identical |
| 250 m | 533 pixels, max 10 of 255 | 1,762 pixels, max 9 |
| 150 m | 9,450 pixels, max 10, 1 over 8 | 7,109 pixels, max 16, 52 over 8 |

The first `off` run after the build differs from every later run by 8,777 pixels at most 2 of 255 (close), so `off2` is the base. The 250 and 150 m changes are shadow-edge pixels of far rocks, trees and houses (`*-diff-x32.jpg`, the difference times 32). They need owner review before any threshold under 405 m ships.

## Thumbnails (`thumbs.json`)

`thumbs.sh` ran the thumbs capture (`--thumbs`) with main's and the branch's binaries on MiniMac. All 249 PNGs and `plan.json` are byte-identical (`diff -rq` exit 0).

## Frame time

Paired deltas, branch arm minus base, per round. Means are over the rounds. Close is the 2,066-tile close camera, overview its overview.

**Web** (`web-off-on.json`, `perf-close-camera.mjs`, one branch dist, 5 rounds, HeadlessChrome 159, WebGPU on Metal, 2560x1440):

| | Close mean | Close p95 | Overview mean | Overview p95 |
|---|---|---|---|---|
| off | 31.78 ms | 34.00 | 44.62 | 47.56 |
| 405 m | 31.84 (median delta +0.08) | 34.08 (+0.1) | 44.46 (−0.17, all 5 rounds ≤ −0.02) | 47.20 (−0.3) |

**Web sweep** (`web-sweep.json`, 3 rounds, against `off` in the same session):

| | Close mean | Close p95 | Overview mean | Overview p95 |
|---|---|---|---|---|
| off | 31.84 | 33.97 | 44.62 | 47.63 |
| 250 m | 31.72 (−0.08) | 33.80 (−0.2) | 44.30 (−0.31) | 47.37 (−0.3) |
| 150 m | 31.66 (−0.14) | 33.77 (−0.2) | 44.16 (−0.43, 3 of 3) | 46.70 (−1.0, 3 of 3) |

**Native** (`native-main-branch.json`, `perf-close-camera-native.mjs` with `CCD_OFFSCREEN=1`, main against the branch default, 5 rounds):

| | Close mean | Close p95 | Overview mean | Overview p95 |
|---|---|---|---|---|
| main | 34.05 | 37.44 | 46.33 | 49.88 |
| branch, 405 m | 34.17 (+0.09) | 37.92 (+0.04) | 46.72 (+0.11; two rounds +0.85, +1.01) | 50.51 (+0.54) |

## O4: 169-hex chunks, 150 m default (2026-12-03, `o4/`)

Owner O4: bigger proxy chunks at 150 m. The branch now groups proxies into 169-hex chunks (radius-7 super-hexes), defaults `shadow_proxy` to 150 m, and builds no proxies with `off`. 169 was chosen over 331 from the exploratory census above. It has fewer draws over both cameras (close 1,316 + overview 814 = 2,130, against 1,313 + 828 = 2,141), the same shots (byte-identical between the two), and a placement re-merges a 169-hex chunk rather than a 331-hex one.

Run on MiniMac on 2026-12-03 from 07:50 to 08:31 UTC (11:50 PM to 12:31 AM PST), in the booked load-sensitive window (`driver.sh <dir> census2 thumbs web native2`). The arms are the branch's 150 m default (`on`) against its own `--shadow_proxy off` and main `5a8e85e`. Every run passed the load guard. Recorded loads were 1.6 to 3.2, and no sample was discarded or failed. Before the window, the branch passed `cargo fmt --check`, `cargo test -p hex-render -p hex-play -p hex-app` (in a `git init` copy, which `kit_gate` needs for `git ls-files`), clippy `-D warnings` natively and for wasm32, and `cargo check` of hex-render and hex-play without `gate-tools` (`prep.log` steps, not committed).

| | Close draws | Cascade 2 + 3 draws | Cascade 2 / 3 indices | Overview draws | Cascade 2 + 3 draws | Cascade 2 / 3 indices |
|---|---|---|---|---|---|---|
| main, and branch `off` | 1,406 | 327 + 218 | 8.93 M / 3.14 M | 941 | 262 + 223 | 7.18 M / 4.01 M |
| branch default (150 m) | 1,316 (−90, −6.4%) | 301 + 154 | 7.96 M / 2.89 M (−11%, −8%) | 814 (−127, −13.5%) | 177 + 181 | 6.00 M / 3.75 M (−16%, −7%) |

- **Off costs nothing.** With `off`, the census reports 0 proxies and 0 proxy bytes, the log has no merge line, and the draws and indices equal main's.
- **Memory and merge time.** The default builds 19 proxies holding 19.10 MB (`proxy_bytes`), against 19.28 MB in 127 proxies for 19-hex chunks. The load's settle waves merged 1, 11, 19 and 11 chunks in 0.0, 3.5, 28.0 and 24.5 ms natively (56 ms in all, `o4/census.json` `merge_log`). The web merge time was not measured.
- **Shots** (`o4/shotdiff.json` against `off`, `docs/checkpoints/far-cascade-lod/proxies/*-o4*.jpg`). This run's `off2` was the odd one: it differs from both `off` and main by 8,774 and 10 pixels at most 2 of 255, while main matches `off` (49 pixels at most 1, overview byte-identical). So `off` is the base, and differences of 2 or less in a channel are run-to-run noise. Close: 9,400 pixels differ at all, but only 11 by more than 2 (max 10 of 255, 1 over 8 in luminance). Overview: 7,108 pixels, 829 by more than 2 (max 16, 52 over 8 in luminance). The changes are specks on far shadow edges of rocks, trees and houses. The `*-o4-diff-x32.jpg` images drop differences of 2 or less and multiply the rest by 32. Owner review is pending.
- **Thumbnails** (`o4/thumbs.json`). All 249 PNGs and `plan.json` are byte-identical between main and the branch (`diff -rq` exit 0). Single tiles are captured from 108 m, inside the threshold. The mega-tile (massif) thumbnails are captured from 320 m but force LOD0, which turns the proxies off (`thumbs.rs` `force_lod`).

**Frame time.** Paired deltas per round, default minus `off`, 5 rounds, both arms from one build.

| | Close mean | Close p95 | Overview mean | Overview p95 |
|---|---|---|---|---|
| Web `off` (`o4/web-off-on.json`) | 31.44 ms | 33.68 | 43.96 | 46.72 |
| Web 150 m | 31.48 (+0.04) | 33.66 (−0.02) | 43.56 (−0.40, 4 of 5 rounds faster) | 46.28 (−0.44) |
| Native `off` (`o4/native-off-on.json`, `CCD_ARGS_BEFORE="--shadow_proxy off"`) | 34.10 | 37.66 | 46.41 | 49.84 |
| Native 150 m | 34.03 (−0.07) | 37.70 (+0.04) | 46.43 (+0.02) | 50.03 (+0.19) |

Per-round web overview mean deltas were +0.36, −0.91, −0.38, −0.46 and −0.61 ms; close +0.43, −0.26, +0.04, −0.01 and +0.01. Natively every per-round delta is within ±0.5 ms, and the close and overview means are unchanged within run spread.

## Files

- `census.sh`, `thumbs.sh`, `shotdiff.py`, `driver.sh`: the run (`driver.sh <dir> build census thumbs web native sweep`). Its first build gave the branch tree main's binary (the shared target dir counted the older archive tree as fresh), and the first two census runs used it. They were discarded, the branch was rebuilt, and `driver.sh` now touches each tree's sources before building.
- `census.json`, `shotdiff.json`, `thumbs.json`, `web-off-on.json`, `web-sweep.json`, `native-main-branch.json`: the Phase 2 results.
- `o4/`: the O4 results (`census.json`, `shotdiff.json`, `thumbs.json`, `web-off-on.json`, `native-off-on.json`).
