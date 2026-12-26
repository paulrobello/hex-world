# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Hex World is a browser world-building game on hexagon tiles: Rust workspace compiled to WASM, Bevy 0.20 (pinned `=0.20.1`, `default-features = false`) rendering through WebGPU, served by Trunk, deployed to GitHub Pages at hex-world.pardev.net. A native desktop build of `hex-app` is kept working for fast iteration, screenshots and profiling.

## Authoritative docs (read before the relevant work)

- `PRD.md` — product plan. §15 is the phase list, §10 perf/size budgets, §12 architecture as built, §14 gates.
- `docs/agent-operability.md` — every native CLI flag, web query parameter, `window.hexWorld` API, script command and state field. The reference for driving, screenshotting and measuring the game.
- `handoff.md` — current orchestrator state: standing owner rules, open work, blocked cards. Read this first in a fresh session.
- `docs/decisions/` — ADRs (engine, asset pipeline, render/play crate split). `docs/kit/` — water bed and shader-hooks contracts. `docs/save-format.md` — `.hexworld` format.
- `.claude/skills/blender-asset/` — project skill for all 3D kit-piece work (Blender generators, bakes, LODs, provenance, gates).
- `DESIGN.md` — the UI design system; `design/` — brand and UI sources.

## Commands

```bash
make run ARGS="--scenario play"   # native release run; all flags in docs/agent-operability.md
make build-web                    # Trunk release build into dist/
trunk serve                       # dev server on 127.0.0.1:8094 (rebuilds live, includes HUD)
python3 scripts/dev/serve.py 8094 dist   # static serve of dist/ (8095 serves the repo for review pages)
./scripts/worktree-bootstrap.sh [--web]   # fresh worktree: clone target/, node_modules, KTX tools from main

make checkall                     # fast gate, in order: fmt-check, ui-check, shots-test (needs Pillow), py-lint (ruff), lint (clippy -D warnings, native and wasm32), typecheck (native, wasm32 and the gate-tools-off hex-render/hex-play), doc (rustdoc, broken intra-doc links fail), test (cargo test --workspace)
make checkall-ci                  # push gate: checkall + check-wgpu (single wgpu version) + web-size (12 MiB gzip wasm) + initial-download (30 MiB)

# Single tests
cargo test -p hex-core socket                     # one Rust test by name
cargo test -p hex-app bridge::schema              # the bridge-schema contract test
node --test web/ui/test/rules.test.ts             # one UI test (Node type stripping, no runner build)
node e2e/smoke.mjs dist                           # one e2e script (after make build-web; e2e deps: cd e2e && npm ci)
```

- UI overlay gates: `make ui-check` (tsc, Biome, node --test, esbuild bundle). If the bridge contract test fails after a Rust enum change, run `make ui-schema` to regenerate `web/ui/src/bridge-schema.json`.
- Browser e2e/perf (`e2e/*.mjs`, Playwright) run **locally on GPU Chromium only, never in CI**. CI runs the make gates per concern (`.github/workflows/ci.yml`), with `test` on ubuntu + macos.
- Perf/timing runs are load-guarded: host 1-minute load ≤ 15 immediately before and after each run or the run is discarded (`e2e/perf-load.mjs` enforces it). The same guard waits, on macOS, for an idle GPU and no Screen Sharing session before each run, which the load does not show, and marks a sample taken during a Time Machine backup (`backup_ran`): leave marked samples out of a verdict or say they are in. Timing without the guard is not evidence.
- Unattended native captures (`make thumbs`, `make shots-*`) run under `caffeinate -d -u` — a sleeping display produces black frames. Capture runs render offscreen by default (`--offscreen`), so an occluded, minimized or other-Space window still captures; `--offscreen off` captures the window, which must then be visible.
- Asset gates: `make kit-build`, `kit-compress`, `kit-check`, `kit-provenance` (see the blender-asset skill). `make brand` rebuilds icons/favicon from `design/brand/`.

## Architecture

Workspace (crates/, dependency order):

- `hex-core` — grid math (axial coords), sockets, tile definitions, placement rules, undo/redo, save encode/decode. No Bevy, no GPU deps; native-testable.
- `hex-sim` — networks (roads/rivers), car routing, fixed-tick simulation. Depends only on hex-core.
- `hex-assets` — kit manifest parsing, meshopt GLB loading, KTX2 texture-family selection (BC7/ASTC/PNG by GPU). Bevy behind a feature flag.
- `hex-play-state` — shared Bevy presentation data (view, kit/spawn state, grass density, rise components), with no renderer or play dependency.
- `hex-render` — Bevy rendering primitives: materials, kit scene, water primitives, lighting, tilt-shift and photo post passes. Embedded WESL shader libraries (`wind.wesl`, `grass_common.wesl`). Benchmark geometry and instancing require `gate-tools`.
- `hex-play` — play presentation (affordances/ghost/rise/scatter/grass), play-water adapter, boids, cars, walking and tier coordination. Diagnostics, GPU timing and overlays require `gate-tools`, explicitly enabled by `hex-app`. See ADR 0003.
- `hex-app` — the Bevy app: scenario wiring, input actions, camera, persistence, the wasm JS bridge (`bridge.rs`). Entry for both native and web.

Key cross-cutting flows:

- **Tiles are data-driven**: `data/tiles/*.ron` + `data/sockets.ron` validated by `crates/hex-core/tests/data_validator.rs`; each tile references kit pieces from `assets/kit/manifest.json`. Changing sockets or pieces requires rerunning `make thumbs` (the validator checks every (tile, rotation) has a thumbnail and that equal-socket rotations share it).
- **Kit streaming**: pieces load by pack (`core`, `props`, `forest`, `hero`, `village`, `water`, `desert`, `tundra`, `swamp` in `hex_assets::PACKS`); `core` loads before READY, others stream on demand. A piece may sample only texture sets in packs already loaded (the manifest parser enforces core purity). WebGPU's default 16 sampled textures per shader stage is the design target — `make web-smoke` clamps the device to it; keep new pipelines under it.
- **Web shell**: Trunk builds `index.html` + wasm; its `pre_build` hook runs `make ui-build` (the TypeScript HUD overlay in `web/ui/src`, bundled by esbuild into `web/ui/dist`), and its `post_build` hook content-hashes every URL (`?v=` cache busting, `scripts/web/version-dist.mjs`). The HUD talks to the engine only through the typed `window.hexWorld` bridge (commands/events), whose schema is contract-tested against the Rust enums. `web/ui` also owns the audio layer and IndexedDB autosave/worlds.
- **Rust ↔ UI changes are two-sided**: a command/event enum change in `hex-app` needs `make ui-schema`, then matching `web/ui/src/bridge.ts` work; `make checkall` fails until both sides agree. A `data/tiles` change the inventory carries (a tile's scatter rules) also needs `make ui-schema`.
- **Saves**: `.hexworld` = postcard payload behind `HEXWORLD` magic, u16 format version, CRC-32 (`hex-core/src/save.rs`). Agents (cars/boids) are re-derived on load, never saved. Fixtures for every historical version load in tests — new format versions need a fixture and a migration.

## Conventions and traps

- `.blend` sources live only in the main checkout's gitignored `assets-source/blend/<piece-id>/` (worktrees share them; they are never committed). Generated kit artifacts under `assets/kit/` are committed and must pass the provenance gates.
- `make thumbs` is byte-reproducible: thumbs mode holds `Time` and the water clock at one fixed value for every capture, and kit draws bin on their mesh family rather than the load-order mesh `AssetId` (equal-depth seam pixels go to the later draw), so a run dirties only the tiles whose look changed (plus the contact sheet). Committed thumbnails are rendered on the MiniMac (Apple M6) reference (owner 2026-12-10); other GPU families, such as macdaddy's M4 Max, render the same commit with small speckle differences (up to about 18/255 on foliage, rock and shadow edges). On that reference, any dirtied thumbnail is a real render change.
- Shaders: kit shaders live in `assets/shaders/*.wesl`; some shader libraries are embedded in hex-render source (`.wesl` files beside `.rs`). Safari 27 compat is handled at runtime by `web/wgsl-compat.js`. WebGPU rejects `textureSample`, `dpdx`/`dpdy` and `fwidth` where control flow varies per pixel; native builds and `make checkall-ci` do not catch it, and in Chrome the game then never becomes ready. Sample ahead of the branch (or use `textureSampleLevel`), and run `make web-smoke` before merging any shader change.
- Every merge to `main` is followed by `make build-web` (owner rule; `dist/` is the play build).
- Pushing: Paul has granted a standing push approval for significant additions once `make checkall-ci` is green, with CI watched after; small or doc-only commits ride along with the next push. Check `handoff.md` "Standing rules" for whether it is still in force, otherwise queue commits locally.
- A new kit piece is registered in `data/pieces.ron` (parsed by `hex_core::piece`, embedded at build; the header comment documents every field). The kit gate fails for a manifest prop, tree or hero piece without an entry and for an entry without a piece (`every_kit_piece_has_a_pieces_entry`), and an entry with a missing field does not parse. Its fields: `label` (what walk and photo mode report: `every_collider_piece_has_a_label`), `rise`, `walk` (`Obstacle`, `WalkThrough` or `Ground`: `every_prop_piece_is_classified`), `variants` and their weights (seeded: append, never reorder), `hero_variants`, `footprint` (`every_prop_piece_has_a_footprint_row`, measured against the GLB), `ground_box`, `fence`, `posts`, `declared_parts`, `showcase` (`Placed` by a `block_*` function of `crates/hex-render/src/kit_scene.rs`, whose `tile_counts` in `lib.rs` follows the layout, or `NotShowcased(reason)`: `every_showcase_piece_is_placed_or_listed`), `perches` (set exactly when `boids/plan.rs` `canopy_perches` has points: `perches_match_the_canopy_perches`), `herd` (a farm animal's walking body), `rock_base` (the outline grass clears) `floor_slots` (where a scatter rule's piece may stand: `every_scatter_piece_has_floor_slots`) and `grows_through` (the centre grass keeps clear around a soft scatter piece it grows in among: `grows_through_sits_inside_the_footprint`). Top-level lists hold non-piece collider `parts`, `not_ground` and `car_ground` slots (a raised deck with a new slot name needs a `car_ground` row), `centre_obstacles` and `footprint_obstacles`, and `hedgerow_oak` names the tree a hedge run carries. Per-piece Rust that remains outside it: perch geometry (`boids/plan.rs` `canopy_perches`), an animal's rig (`hex_render::animal::RIGS`) and the family-keyed scatter bands in `scatter/bands.rs` (`ring_band`, `verge_band`, the beach band, the river-bank offsets and the pool shore band `pool_band`). Asset agents hand back their piece's `data/pieces.ron` entry, plus any of that Rust, in `docs/checkpoints/<piece>/` for the orchestrator to land.
- Checkpoint evidence (owner review images) goes to `docs/checkpoints/<feature>/` via the `make shots-*` targets, the scripted ones as rows of the manifest `scripts/shots/targets.json` (one manifest-driven runner; `docs/agent-operability.md`, Make targets); `e2e/test-results/` is uncommitted scratch. Evidence media (`docs/checkpoints/**` `.jpg`/`.png`/`.mp4` and `docs/perf/**` `.jpg`/`.png`) is Git LFS-tracked (2026-11-18): CI and skip-smudge clones get pointers, so nothing in CI may read those files' bytes — readers today are all local (review pages, capture writers, `assets/thumbs` validator excluded from the patterns).
