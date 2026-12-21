# P5 Precipitation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rain, snow, weather fog and storms. Particles fall around the drawing camera, surfaces get wet and take snow over game time, rain rings the water, and every one of these is off and invisible under clear weather.

**Architecture:** Two resources sit apart. `Precipitation` holds the intensities (what the sky is doing now). `SurfaceWeather` holds the accumulated wetness and snow, and is the one owner of the surface snow level, with a slot the seasons card writes. Task 1 lands the contract that both P5 children build on. After it, the particle, fog/storm and controls lanes are file-disjoint and run in parallel. The kit, grass and water surface lanes share shader files with the seasons card, so they are sequenced with it. Integration and owner review come last.

**Tech Stack:** Rust, Bevy `=0.20.1`, WESL, WebGPU/WASM, native Bevy, TypeScript HUD bridge.

**Spec:** `docs/superpowers/specs/2026-12-20-p5-precipitation-design.md` (draft; owner questions PQ4–PQ12 in `docs/review/2026-12-20-owner-queue.md`). Do not start Tasks 2–9 before the owner approves the spec. Task 1 may start once the orchestrator and the seasons card agree its field names. If the seasons card lands `surface_weather.rs` first (with `season_snow` and `snow()`), Task 1 extends it rather than creating it.

## Global Constraints

- Bevy `=0.20.1`. Native and WebGPU/WASM both stay supported. No compute pass is added for weather.
- No new sampled texture in any kit, car, grass or water pipeline. The particle pipeline binds none of its own, and its measured count is pinned in `e2e/webgpu-probes.mjs` under the 16-texture clamp.
- Clear is the default.
  - Clear means zero intensities and zero accumulation, no particle entity, and no buffer write.
  - `make thumbs` stays byte-identical on the MiniMac M6 reference.
  - The cloud look and the wind tuning do not move.
- Intensities and accumulation advance on `Time` (virtual, capture-aware). The water rings advance on `WaterClock`. Neither reads wall time nor the time-of-day slider. A held capture holds everything, and `--clock fixed` replays it.
- One snow owner: `SurfaceWeather`. Seasons writes only `season_snow`, and precipitation writes only `snow_accum`.
- `hooks::apply_time_of_day` stays the only `DistanceFog` writer. The existing fog tests pass unchanged at zero weather.
- No wind cap is raised (`wind::PEAK_MAX`). Lightning is on by default in storms (owner PQ6 O2, 2026-12-21), off under reduced motion, and comes as one pulse at least 8 s apart.
- New audio cues are one-shots and wait for owner approval by ear. No save-format change (PQ10 O1). Player UI is in scope (PQ9 O2+O3, 2026-12-21): a Weather group in the photo panel and a weather button on the HUD bar, designed through the impeccable skill and `DESIGN.md`.
- Owner answers 2026-12-21 (`docs/review/2026-12-20-owner-queue.md`): PQ4 O1, PQ5 O1, PQ6 O2, PQ7 O1, PQ8 O1, PQ9 O2+O3, PQ10 O1, PQ11 O1, PQ12 O1. Seasons landed on main (`ff3132b`) with `SurfaceWeather` and `KitWeather { cloud, surface }`, so Task 1 extends those and Tasks 2-4 no longer wait on seasons.
- Perf evidence uses the 2,066-tile save at 2560×1440 High. Host 1-minute load must be ≤15 before and after every sample. MiniMac M6 is the perf host. The M4 Max reference needs an authorized window (macdaddy high-load hold).
- Sub-agents run no `kanban` command and push nothing. Every task's gate is `make checkall`, and the final integration's gate is `make checkall-ci`.

## Parallelism and Sequencing

| Task | Files (owned) | Runs |
|---|---|---|
| 1 Contract | `crates/hex-render/src/{precip,surface_weather}.rs` (new), `crates/hex-render/src/lib.rs` (module lines), `crates/hex-render/src/receivers.rs`, `crates/hex-render/src/hooks.wesl` (struct only) | first, alone; **shared with seasons** (`hooks.wesl`) |
| 2 Kit and car surface | `assets/shaders/{kit_material,car_material}.wesl`, `crates/hex-render/src/{kit_material,car_material}.rs`, `crates/hex-play/tests/hooks/mod.rs` | after 1; **sequenced with seasons** (`kit_material.wesl`, `hooks.wesl`) |
| 3 Grass surface | `crates/hex-render/src/grass_common.wesl`, `assets/shaders/{grass,grass_prepass}.wesl`, `crates/hex-play/src/play/{grass,grass_gpu}.rs` | after 1; **sequenced with seasons** (grass tint and snow) |
| 4 Water response | `assets/shaders/{water,water_terrain}.wesl`, `crates/hex-render/src/water.rs`, `receivers.rs` (scan only) | after 1; **sequenced with seasons** (freeze, `water.wesl`); `receivers.rs` sequenced after Task 1 |
| 5 Particles | `crates/hex-play/src/precip.rs` (new), `assets/shaders/precip.wesl` (new), `crates/hex-play/src/walk/ground.rs` (`bores()` only), `crates/hex-render/src/wind.rs` (`KIT_WIND` visibility only), hex-play plugin registration line | after 1; parallel with 6 and 7 |
| 6 Fog, storm, lightning | `crates/hex-render/src/hooks.rs`, `crates/hex-render/src/sky.rs`, `assets/shaders/sky.wesl` | after 1; parallel with 5 and 7 |
| 7 Controls | `crates/hex-app/src/{control,args,bridge,app_plugins}.rs`, `web/ui/src/{bridge.ts,bridge-schema.json}`, `docs/agent-operability.md` | after 1; parallel with 5 and 6 |
| 8 Audio | `web/ui/src/{audio-mix,audio-cues}.ts`, `assets/audio/` | after PQ7 and Task 7's `Thunder` event |
| 9 Integrate and prove | `scripts/shots/targets.json`, `docs/checkpoints/p5-precip/`, `docs/perf/p5-precip/`, `PRD.md`, `handoff.md` | last |

Kit `.rs` files: the seasons card may edit `kit_material.rs` (season index driving). Task 2 adds only `FLAG_SHELTERED` and its slot rule, and rebases on whichever lands first. Tasks 2, 3 and 4 are disjoint from each other and may run in parallel once their seasons counterpart has landed or agreed a merge order.

## Review Focus

- **Clear is a no-op:** zero buffers, no entity, byte-identical thumbnails, and `drive_surface` leaving the resource unchanged under the thumbs `pin_clocks` delta. Tasks 1 and 9.
- **Snow ownership:** winter cover never melts below `season_snow`, and summer snowfall melts to bare ground. Task 1.
- **Static hooks survive:** `kit_hooks=snow|wet` shots are unchanged, and the hooks gate's needles and `struct_errors` still pass. Task 2.
- **Wet band:** rain never darkens sand the swash already wets. Tasks 2 and 4.
- **Determinism:** the same particle positions and rings at the same fixed-clock frame, and a held capture is frozen. Tasks 5 and 4.
- **Fog:** none inside editing range at the recommended setting, and the existing fog tests are untouched. Task 6.
- **Photosensitivity:** flash spacing and the reduced-motion override. Task 6.
- **Textures:** the 16 clamp with water at every tier. Tasks 5 and 9.

---

### Task 1: Shared precipitation and surface contract

**Files:** Create `crates/hex-render/src/precip.rs`, and create `crates/hex-render/src/surface_weather.rs` unless the seasons card already has (then add `wetness`, `snow_accum`, `step` and the precipitation terms to it). Modify `crates/hex-render/src/lib.rs` (module lines), `crates/hex-render/src/receivers.rs` (`KIT_WEATHER` layout and publication), and `crates/hex-render/src/hooks.wesl` (the `KitWeather` struct and `live` helper only). Do not edit `weather.rs`, `weather.wesl` or `wind.rs`.

**Interfaces:**
- From the spec: `Precipitation` (`rain`, `snow`, `fog`, `storm`; `is_clear`, `clamped`, `rain_now`), `storm_cover`, `STORM_MIN_COVER`, `PRECIP_MIN_COVER`.
- `SurfaceWeather` (`wetness`, `snow_accum`, `season_snow`; `snow`, `is_dry_and_bare`, `step`, `uniform`), its time constants, `season_snow_target(Season)` (0 for every season until the seasons card sets winter's value), and `drive_surface`.
- `receivers::KitWeather { cloud: Vec4, surface: Vec4 }`, replacing the single `vec4` in `KIT_WEATHER`. `ReceiverWeatherPlugin` inserts the 32-byte buffer before the first frame, as `WindPlugin` inserts `KIT_WIND`.
- Register `drive_surface` with the advances: after `hooks::advance_time_of_day` and before the `app_plugins::in_commands_slot` systems, as `advance_weather` is. A scripted `wetness` or `snow_cover` is then exactly the value asked for in its frame. The surface word is published after `hooks::apply_time_of_day` by `publish_receiver_weather`.
- `kit_material.wesl`'s binding 103 declaration and its one `kit_weather` use change to `kit_weather.cloud` in this task. It is a single line, kept here so the buffer and its reader change together.

- [ ] Write tests:
  - `clear_weather_never_touches_the_surface`: 10,000 steps at the thumbs delta with clear intensities. `step` returns the input unchanged, `uniform` is `Vec4::ZERO`, and an `App` run shows `SurfaceWeather` not changed.
  - `snow_melts_back_to_the_season_floor_and_no_further`: `season_snow` 0.6, snowfall to full, then a melt. `snow()` ends at exactly 0.6. With `season_snow` 0, it ends at exactly 0.
  - `wetness_rises_with_rain_and_dries_on_game_time_only`: monotone toward `rain_now`, then back to 0. Zero, negative and non-finite `dt` are no-ops.
  - `storm_raises_cover_and_implies_rain`.
  - `kit_weather_buffer_keeps_the_cloud_word_and_adds_the_surface_word`: the cloud word equals today's `receiver_uniform` value for the same frame, and the buffer present before the first `Update` is already 32 bytes.
  - `precipitation_raises_a_minimum_cover`: `storm_cover` with rain 1 and cover 0 gives `PRECIP_MIN_COVER`, and leaves a higher cover alone.
- [ ] Run `cargo test -p hex-render surface_weather::tests precip::tests receivers::tests` and confirm the new tests fail before implementing.
- [ ] Implement. The `settle` thresholds (`receivers::OFFSET_STEP`, `LEVEL_STEP`) apply to the surface word too. A clear surface word is written exactly once, as 0.
- [ ] Rerun the filtered tests and `make checkall`. Confirm the existing cloud tests in `receivers.rs` and `hooks.rs` still pass unchanged.
- [ ] Commit. The orchestrator relays the contract to the seasons card, which writes `season_snow` through `season_snow_target` and adds no other snow path.

### Task 2: Kit and car surface response (sequenced with seasons)

**Files:** `assets/shaders/kit_material.wesl`, `assets/shaders/car_material.wesl`, `crates/hex-render/src/kit_material.rs`, `crates/hex-render/src/car_material.rs`, `crates/hex-play/tests/hooks/mod.rs`, `docs/kit/hooks-contract.md` (the channel table and uniform-block section: snow and wetness are now static material values or the live shared buffer, whichever is larger). Rebase on the seasons card's kit changes if they land first.

**Interfaces:**
- Consume `KitWeather.surface` through `hooks::live`. The effective snow is `max(kit.snow, surface.x)` and the effective wetness is `max(kit.wetness, surface.y)`, both zero on `FLAG_SHELTERED` slots.
- The inline masks math stays verbatim with the live values substituted for the operands, so the gate's needles (`.snow *`, `.wetness`, `m.g * `, `smoothstep(0.55, 0.85, pbr_input.N.y)`) still match.
- `FLAG_SHELTERED` (4096) is set for the interior slots of the bore pieces only: `road_tunnel_bore_stone`, `rail_tunnel_bore_stone`, `rail_tunnel_bore_glass`, `rail_tunnel_bore_iron`, and the road and rail surface slots when they belong to `road_tunnel_bore` or `rail_tunnel_bore` (a per-(piece, slot) rule in `kit_material::params_for`). Never `rail_tunnel_bore_turf`, which is the exterior ridge.
- Cars get the live values through `car_material::params_for`'s output fields, updated by a quantized write system, with no new binding. The writer writes `max(surface_hooks(kit_hooks), live)` so `kit_hooks=snow|wet` car shots keep their static value.

- [ ] Add these tests:
  - `live_surface_takes_the_stronger_of_static_and_live`, on the CPU twin of `hooks::live`.
  - `bore_interior_slots_are_sheltered_and_the_turf_ridge_is_not`.
  - A hooks-gate case `gate_catches_kit_ignoring_the_live_surface`: remove the `live` call and expect the failure.
  - `car_surface_writes_only_on_a_visible_step`: a slow ramp of 0.0001 per frame writes at most once per `LEVEL_STEP`.
- [ ] Run `cargo test -p hex-render kit_material` and `cargo test -p hex-play --test kit_gate hooks`. Confirm the new tests fail first.
- [ ] Implement. Keep `KitParams` and `CarParams` field for field with their WGSL structs (`struct_errors`). Add no `KitParams` field, because the live path lives in the shared buffer.
- [ ] Rerun the tests and `make checkall`. Rerun `docs/checkpoints/hooks/shots.sh` for `none`, `snow` and `wet` on the MiniMac and require `none` to be pixel-identical to main.
- [ ] Commit.

### Task 3: Grass under wetness and snow (sequenced with seasons)

**Files:** `crates/hex-render/src/grass_common.wesl`, `assets/shaders/grass.wesl`, `assets/shaders/grass_prepass.wesl`, `crates/hex-play/src/play/grass.rs`, `crates/hex-play/src/play/grass_gpu.rs`. The seasons card also changes grass (its tint and snow). Agree the order with it and rebase on whichever lands first.

**Interfaces:**
- `GrassParams` gains `surface: Vec4` (Rust and WGSL), merged from `SurfaceWeather::uniform` at extraction like `wind_a` and `wind_b`.
- `blade` in `grass_common.wesl` scales height by `1 - SNOW_BURY * snow`, so the forward pass and the prepass displace identically.
- The fragment stage tints the tips toward snow and darkens and smooths the blades when wet.

- [ ] Add these tests:
  - `grass_params_match_their_wgsl_struct`, extending the existing struct check.
  - `clear_surface_leaves_the_blade_pose_unchanged`, on the CPU twin.
  - `buried_blades_stay_above_the_ground`: the height at full snow is at least 0.3 of the original.
  - A shader-contract test that both `grass.wesl` and `grass_prepass.wesl` reach the bury through `blade`.
- [ ] Run `cargo test -p hex-play grass` and confirm the tests fail first.
- [ ] Implement. Clear is an exact identity, and the density prefix and the 4 ms build budget are untouched.
- [ ] Rerun the tests and `make checkall`. Commit.

### Task 4: Water rain rings and the wet band (sequenced with seasons)

**Files:** `assets/shaders/water.wesl`, `assets/shaders/water_terrain.wesl`, `crates/hex-render/src/water.rs`, and `crates/hex-render/src/receivers.rs` (the `apply_receiver_weather` scan only, after Task 1). The seasons card owns the freeze driving. This task adds only snow-on-ice inside the existing `@if(WATER_FREEZE)` branch, so sequence that edit with it.

**Interfaces:**
- `WaterParams::_pad1` and `_pad2` become `rain` and `snow`, and `TerrainParams::_pad` becomes `wetness`. The structs keep their size.
- Rings are added to the detail normal. Each 0.5 m cell holds at most one ring, active where its hash is below `rain`, phased on `water_time`. Medium and Low get one layer, High and Ultra two.
- The terrain bed's rain wetness is scaled by `1 - wet`, its own swash band, so it mirrors the kit's `1 - shore_wet`.
- No change to `WaterKey`. No new variant.

- [ ] Add these tests:
  - `water_params_still_match_wgsl_after_the_pad_rename` (`struct_errors`).
  - `rain_ring_field_is_zero_without_rain_and_deterministic_on_the_water_clock`, on the CPU twin of the ring function: zero at rain 0, identical at the same `water_time`, and a nonzero mean normal perturbation at rain 1.
  - `rain_never_rewets_the_swash_band`, on the terrain twin.
- [ ] Run `cargo test -p hex-render water` and confirm the tests fail first.
- [ ] Implement, including writing `rain`, `snow` and `wetness` in the change-driven receiver scan.
- [ ] Rerun the tests and `make checkall`. Commit.

### Task 5: Precipitation particles

**Files:** Create `crates/hex-play/src/precip.rs` and `assets/shaders/precip.wesl`. Modify `crates/hex-play/src/walk/ground.rs` (add `WalkGround::bores()` only), `crates/hex-render/src/wind.rs` (make `KIT_WIND` `pub`, no behaviour change), the hex-play plugin registration line, and `crates/hex-play/tests/hooks/mod.rs` (add `precip.wesl` to `HOOKED` with `Need::TimeOfDay`, as `fall_mist.wesl` is; this file is shared with Task 2, so append a separate line and let whichever lands second rebase).

**Interfaces:**
- `PrecipMaterial` (uniform 100 `PrecipParams`; storage 101 the wind buffer, vertex; storage 102 the shelter capsules, vertex). It is blended, with no prepass and no shadows, depth write off and cull off (the `FallMistMaterial::specialize` pattern).
- `particle_cap(QualityTier)` from the spec table.
- `sync` keeps exactly one entity while `Precipitation` has rain or snow and the scenario is a look-dev one. It removes the entity when the weather is clear and under `play::rise::ReducedMotion` (pending PQ8; the recommended O1 keeps a reduced, slowed field instead, in which case this becomes the reduced count). It rebuilds the mesh only on a (tier, reduced) change.
- The vertex stage:
  - Each particle has a world-anchored lattice position that falls and drifts by the wind sample, wrapped into the view-anchored box.
  - Indices at or beyond `count × intensity` collapse to a degenerate quad.
  - Rain streaks are stretched along screen velocity, and snow flakes sway.
  - Particles inside a shelter capsule are killed.
- The fragment stage draws an analytic shape lit by the key light, an ambient share and exposure, then the scene fog.

- [ ] Add these tests:
  - `no_entity_and_no_mesh_when_clear` (an `App` test).
  - `counts_scale_by_tier_and_low_is_cheapest`.
  - `the_particle_mesh_is_one_draw_of_quads` (vertex count equals 4 × the cap).
  - `particle_positions_are_a_pure_function_of_time_and_view`, on a CPU twin of the wrap: the same inputs give the same output, a camera move never moves a particle's world position inside the box, and no particle leaves the box.
  - `bores_match_the_walkers_tunnel_floors`: each ceiling is the floor plus the crown, 3.15 m for a road bore and 5.0 m for a rail bore.
  - `particles_die_inside_a_bore_and_not_over_its_cover`, on the CPU twin: killed between floor and ceiling, alive above the ceiling over the same xz.
- [ ] Run `cargo test -p hex-play precip` and the kit gate's `hooks` tests. Confirm the new tests fail first, and that the gate fails with `precip.wesl` unclassified.
- [ ] Implement. Add the particle pipeline to `e2e/webgpu-probes.mjs`'s pinned counts. Measure the count, then pin it.
- [ ] Rerun the tests and `make checkall`. Commit.

### Task 6: Weather fog, storm light and lightning

**Files:** `crates/hex-render/src/hooks.rs`, `crates/hex-render/src/sky.rs`, `assets/shaders/sky.wesl`. Do not touch `weather.rs` or `wind.rs`.

**Interfaces:**
- `weather_fog(hour_fog, &Precipitation, sky)` is composed inside `apply_time_of_day`. That system stays the only `DistanceFog` writer.
- `sky::leaves_default` also takes `&Precipitation` and returns true when it is not clear, so fog, rain or snow at untouched noon with no cloud still reaches the fog and lightning paths. Update its callers in `hooks.rs` and `sky.rs`.
- `WEATHER_FOG_MIN_START` uses the PQ5 answer, defaulting to `FOG_START`.
- `lightning_flash(t, storm, seed)`, `LIGHTNING_MIN_GAP_SECS`, `LIGHTNING_MAX_BOOST`.
- The flash scales `SkyParams::cloud_color` and the environment-light intensity for the pulse only, and is gated by a `lightning` switch on `Precipitation` plus `ReducedMotion`. The `ReducedMotion` flag is read through a `hex_render` mirror resource set by hex-play's existing system, since hex-render cannot depend on hex-play.
- `Precipitation` gains `lightning: bool` here if PQ6 is O1 or O2.

- [ ] Add these tests:
  - `weather_fog_is_the_hours_fog_when_clear`, over every hour.
  - `weather_fog_applies_at_untouched_noon_with_clear_clouds` (an `App` test: noon, auto off, cover 0, fog 1, so a `DistanceFog` is present).
  - `weather_fog_never_starts_inside_editing_range` (start ≥ `WEATHER_FOG_MIN_START` past `view_anchor`).
  - `weather_fog_stays_dark_at_night`.
  - `lightning_is_single_pulses_at_least_eight_seconds_apart`: scan 3,600 s at the fixed step, never more than one rising edge per 8 s, the peak boost at most `LIGHTNING_MAX_BOOST`, and zero at storm 0.
  - `lightning_is_off_under_reduced_motion`.
  - `lightning_replays_on_the_fixed_clock`.
- [ ] Run `cargo test -p hex-render hooks::tests` and confirm the new tests fail. The four existing fog tests must keep passing untouched.
- [ ] Implement. Commit after `make checkall`.

### Task 7: Evidence controls (script, URL, bridge)

**Files:** `crates/hex-app/src/control.rs`, `crates/hex-app/src/args.rs`, `crates/hex-app/src/bridge.rs`, `crates/hex-app/src/app_plugins.rs` (test rig), `crates/hex-app/src/game.rs` (the `Thunder` event, if PQ7 keeps thunder), `web/ui/src/bridge.ts`, `web/ui/src/bridge-schema.json` (generated), `docs/agent-operability.md`.

**Interfaces:**
- `Command::SetWeather` gains optional `rain`, `snow`, `fog`, `storm` (intensities, clamped 0..1), `wetness` and `snow_cover` (accumulated, written straight into `SurfaceWeather`, so evidence never depends on integration history), and `lightning`. Each is applied through an extended `weather_patched` with the existing finite-value warnings.
- `storm` also applies `storm_cover` to `WeatherFrame::cloud_cover` in the same write.
- Flags `--rain`, `--snow`, `--fog`, `--storm`, `--wetness` and `--snow_cover`, with web `?rain=` and friends, beside `--clouds`. The last two start the surface already wet or covered, for perf arms and captures. Every one of them applies `storm_cover` to the start cover.
- A `play.weather` state field reporting the intensities and the accumulated surface.
- HUD controls per PQ9 O2+O3: a Weather group in the photo panel and a weather button on the HUD bar (UI work through the impeccable skill).

- [ ] Add these tests:
  - `parses_set_weather_with_precipitation_fields` and `a_set_weather_surface_value_is_observed_the_same_frame`, in the `in_commands_slot` rig.
  - `thumbs_ignore_weather_flags`.
  - The bridge contract test after `make ui-schema`.
  - A `web/ui` node test for the new command keys.
- [ ] Run them red, implement, run `make ui-schema`, and run them green.
- [ ] Update the `set_weather` row and the flag table in `docs/agent-operability.md`. Commit after `make checkall`.

### Task 8: Rain and thunder audio (after PQ7)

**Files:** `web/ui/src/audio-mix.ts`, `web/ui/src/audio-cues.ts`, `assets/audio/` (generated cues, manifest and provenance under `assets-source/audio/`).

**Interfaces:**
- Rain uses the occasional one-shot scheduler (`oneShotDefs`), with variants whose rate and gain scale with `play.weather.rain`. Thunder is a one-shot fired by the `Thunder` event, with distance-scaled delay and gain.
- `oneShotGate` applies unchanged.

- [ ] Generate candidates (standing approval for generation), master them with `make audio-master`, and pass `make audio-check`.
- [ ] Add a node test: rain rows are silent at rain 0, and thunder plays only after a `Thunder` event.
- [ ] Queue the cues for owner approval by ear. Do not enable them by default before approval. Commit.

### Task 9: Integrate and prove the playable slice

**Files:** `scripts/shots/targets.json` (a `p5-precip` row), `docs/checkpoints/p5-precip/`, `docs/perf/p5-precip/`, `PRD.md`, `handoff.md`.

- [ ] Run `make checkall` on the combined candidate (Tasks 1–7, and 8 if approved).
- [ ] Clear proof. With every precipitation lane merged and no weather set, run `make thumbs` on the MiniMac M6 and require byte-identical output. Run the clear arm of the perf pairs equal to main.
- [ ] Captures. Use the manifest runner, booked load-sensitive windows, and `caffeinate -d -u`. Use fixed clocks with `"wind":[0,0]` and directly set `wetness` and `snow_cover`.
  - Orbit, walk and photo eyes in light rain, heavy rain, snowfall, settled snow, and wet-after-rain.
  - The coast wet band in rain, compared with dry.
  - Rings on river and sea at High and Low.
  - Grass buried and wet.
  - A tunnel bore in rain from inside.
  - Weather fog at the close and 2,500 m orbits.
  - Storm at noon and at night.
  - Lightning (if PQ6 allows), with its envelope sampled frame by frame.
- [ ] Web. Run `make web-smoke` with the 16-texture clamp and water at High, Medium and Low, the forced WGSL compat shim, and Safari 27.
- [ ] Perf. Run `e2e/perf-close-camera.mjs` arms `main=<main dist>?grass=on`, `clear=dist?grass=on`, `rain=dist?grass=on&rain=1`, `snow=dist?grass=on&snow=1&snow_cover=1` and `storm=dist?grass=on&storm=1` on `WORLDS=world2066` (close and overview). The script defaults to `grass=off`, so grass must be on in every arm to match the accepted PQ1 reference. Run at High, 2560×1440, and 5 rounds on the MiniMac M6.
  - Record mean, p95, CPU and the load before and after each sample.
  - Request an authorized M4 Max reference window for the rain and storm arms against PRD §10 and the PQ11 answer.
  - Use the actual workload only.
- [ ] Run `make checkall-ci`. Prepare the local play build (`make build-web`).
- [ ] Record the evidence and update PRD §15 P5 and `handoff.md`.
- [ ] Request owner review on 8094. Leave any unmet criterion open, and do not claim seasons or broad P5 completion.
