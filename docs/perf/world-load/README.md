# World-load responsiveness (2026-12-07)

`e2e/load-probe.mjs` on MiniMac (base M4, GPU Chromium, High tier, 2560x1440, paced), host 1-minute load 2.7 to 6.6 before and after every run (none discarded). Worlds: generated water worlds of radius 9, 15 and 18 (259, 698 and 997 tiles) and the 2,066-tile `local-world.hexworld` save. `fresh` loads into a just-started page, `replace` over the same world already open. Rows are worst rAF interval in ms, rAF intervals over 100 ms, and seconds to fully loaded.

`base2-*` is the baseline build (`c916d38`, run in the same session as the candidate) and `new2-*` is `18e54ca`. Single runs: the earlier agent saw 617 and 1150 ms on the same 698-tile world, so treat differences under about 150 ms as noise.

| World | Mode | Worst frame ms | Frames over 100 ms | Fully loaded s |
|---|---|---|---|---|
| 259 | fresh | 500 -> 467 | 11 -> 9 | 3.2 -> 3.5 |
| 698 | fresh | 900 -> 567 | 12 -> 14 | 4.2 -> 4.4 |
| 997 | fresh | 1217 -> 800 | 13 -> 12 | 5.0 -> 4.9 |
| 2,066 | fresh | 2783 -> 2283 | 12 -> 17 | 8.4 -> 8.3 |
| 259 | over open | 233 -> 133 | 1 -> 1 | 0.8 -> 0.9 |
| 698 | over open | 667 -> 367 | 1 -> 1 | 1.3 -> 1.5 |
| 997 | over open | 917 -> 467 | 1 -> 1 | 1.6 -> 1.7 |
| 2,066 | over open | 3350 -> 1783 | 1 -> 2 | 4.0 -> 4.5 |

The ~100 ms target is not reached in any row.

## What changed

- Scatter ground preparation (`prepare_cell`) is a resumable `PrepareJob` and the web build runs it, each tile's layout and each spawned group under an 8 ms frame budget, nearest the camera first. The 25 to 80 ms `prepare_cell` frames of the fresh profile are gone (the post-change profile has no frame over 80 ms in any Bevy system on the 259-tile world).
- `FishWorld::new`/`best_point` read only the chunks around a region and skip chunks that cannot win (exact: tested against the whole-field scan), and the boid plan keeps its water while the tile list is unchanged.
- The scatter revision that wakes the walk ground and the roosts is throttled while tiles trickle in.

## What is still over budget, with evidence

- Fresh loads: the profile of the new build (`prof-new1-r9`) shows the long main-thread blocks are now KTX2 zstd decode tasks (`ruzstd`, 240 ms in one task at 3.0 s), WebGPU pipeline compiles (`PipelineCache::process_queue`, 115 to 158 ms in one frame at 1.1 s and 2.7 s) and `extract_render_asset<RenderMesh>`. None is scatter. Splitting the decode below one file, and pre-warming pipelines, were not attempted.
- Over an open world at 2,066 tiles: after the change the 1.7 s frame is `extract_render_asset<RenderMesh>` (578 ms: it clones every new mesh's vertex data in one frame, Bevy's own system) plus `play::sync` (the all-tiles redraw on epoch change, 70 to 110 ms a frame) and `allocate_and_free_meshes` (115 ms). The redraw spread over frames (phase 3) was not done: it needs deferred tiles routed through the hidden/pack-waiting path with an honest pending field in the ready condition, and the time budget ran out.
- Pointer round trip while loading (a real mouse move every 40 ms, delay from the event's timestamp to its handler, `inb-*` baseline and `inn-*` candidate): 259 fresh p95 158 -> 257 ms, max 514 -> 437 ms, 4 -> 6 events over 100 ms; 2,066 over open max 3033 -> 1744 ms. The HUD stays blocked behind the same long frames, so it is not interactive during a fresh load.
- Shader compile (item 3): left alone. `tier_warm` already pre-warms neighbouring tiers after READY, and a first-load pre-warm needs a camera and materials that exist only once the world is built.

`PROBE_MAX_FRAME_MS=100` fails every row above. It is the local gate, not a CI check.
