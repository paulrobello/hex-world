# P5 Weather Clouds Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add opt-in moving clouds that cast shadows and soften sun and moon lighting.

**Architecture:** An immutable weather snapshot feeds one procedural cloud field. After that contract lands, sky and ground integrations are file-disjoint and can run in parallel, alongside read-only precipitation design. Wire debug controls and run combined verification after both integrations are present.

**Tech Stack:** Rust, Bevy `=0.20.1`, WESL, WebGPU/WASM, native Bevy.

**Spec:** `docs/superpowers/specs/2026-12-11-p5-weather-clouds-design.md`.

## Global Constraints

- Bevy `=0.20.1`; native and WebGPU/WASM remain supported.
- No new sampled texture, shadow pass or per-frame pipeline variant. The existing WebGPU limit is 16 sampled textures per shader stage.
- Clear is the default and preserves the existing look and reference thumbnails.
- Cloud drift uses capture-aware game time, not the time-of-day slider or wall time. A held capture fixes the cloud phase.
- Preserve the current sun/moon handover, ambient floor, exposure, emissives and horizon glow. A walk or photo camera must not show a second, baked sun when dynamic clouds are active.
- Verify close and overview performance on the actual 2,066-tile world at 2560×1440 High, with host 1-minute load ≤15 before and after each sample. Record measured cost against PRD §10 and obtain owner review in the local play build.

## Review Focus

- Held replay and parked hour: time-of-day scrubbing cannot change cloud phase; Task 1.
- Low sun/moon angle: finite projected coordinates and smooth loss of local shadow; Task 1.
- Untouched noon in walk/photo: no baked sun or second disc when clouds are enabled; Task 2.
- Raised ground and refracting water: shadows use world height and do not re-darken reflection/transmission; Task 3.
- Clear render and low tier: no visual change in reference thumbnails and no texture limit regression across water tiers; Task 4.

---

### Task 1: Shared weather field

**Files:** Create `crates/hex-render/src/weather.rs` and `crates/hex-render/src/weather.wesl`. Modify `crates/hex-render/src/lib.rs` for module registration only.

**Interfaces:** Expose `WeatherFrame` as a Bevy resource, with `cloud_cover: f32`, `cloud_offset_xz: Vec2`, and `wind_xz_mps: Vec2`. Expose `WeatherFrame::advance(&mut self, delta_seconds: f32)`, `cloud_opacity(world_xz: Vec2, offset_xz: Vec2, cover: f32) -> f32`, and `receiver_shadow(world_pos: Vec3, light_dir: Vec3, frame: &WeatherFrame) -> f32`. `light_dir` points toward the light. Mirror both samplers in `hex_render::weather` WESL with the same constants and an explicit offset and cover. A returned value of zero means no occlusion. Do not define precipitation fields before their first consumer is designed.

- [ ] Write tests `clear_weather_has_no_cloud_opacity`, `cloud_phase_only_advances_with_game_delta`, and `receiver_shadow_stays_finite_and_fades_at_horizon`. Assert zero opacity for clear, same offset after repeated zero steps, nonzero displacement for one positive step with wind, and values in `0.0..=1.0` falling to zero as the light reaches the horizon. Include a raised receiver in a known nonuniform field and check that its projected position differs from ground level.
- [ ] Run `cargo test -p hex-render weather::tests` and confirm the tests fail before the implementation.
- [ ] Implement the public interfaces and embedded WESL registration. Use one stationary world-space horizontal cloud plane and an advected, texture-free field. Bound the projection and fade the local shadow near the horizon. Keep sky-ray and receiver projection conventions identical and pin sample points for CPU/GPU parity evidence in Task 4.
- [ ] Run `cargo test -p hex-render weather::tests` and `make checkall`. Require nonzero executed weather tests and a green fast gate.
- [ ] Commit the verified weather contract. Use this commit as the base for both rendering lanes.

### Task 2: Sky and key light

**Files:** Modify `crates/hex-render/src/hooks.rs`, `crates/hex-render/src/sky.rs`, `assets/shaders/sky.wesl`, and `crates/hex-app/src/walk.rs` only if needed for the skybox handoff.

**Interfaces:** Consume Task 1's `WeatherFrame`, samplers and game-time advance. Publish current frame cloud inputs before consumers and use the same phase for the active disc and key lux. Do not edit receiver files.

- [ ] Add `cloud_occlusion_only_scales_key_lux` and `clouds_enable_sky_at_noon_without_baked_sun`: compare a clear and occluded frame, preserve direction, ambient, and exposure while key lux drops, and require the procedural sky and sun-stripped walk skybox when clouds are enabled at untouched noon.
- [ ] Run `cargo test -p hex-render cloud_occlusion_only_scales_key_lux` and `cargo test -p hex-render clouds_enable_sky_at_noon_without_baked_sun`. Confirm each fails before implementing.
- [ ] Advance from capture-aware game delta before `apply_time_of_day`. Composite clouds only over the background, attenuate procedural discs behind them, preserve the clear path, and use the same sample for key lux. Order the walk/photo skybox handoff before sky sync where required.
- [ ] Rerun both filtered tests and `make checkall`. Commit the verified sky lane.

### Task 3: Ground shadow receivers

**Files:** Modify `assets/shaders/{kit_material,grass,water,water_terrain}.wesl` and the Rust bindings that own these paths, starting with `crates/hex-render/src/kit_instances.rs` and `crates/hex-play/src/play/grass_gpu.rs`. Do not edit `hooks.rs`, `sky.rs` or `walk.rs`.

**Interfaces:** Consume the Task 1 `WeatherFrame` and WESL receiver sampler. Bind cover and offset as uniform data and use the existing key direction where available. Do not use ambient or emissive output as the shadow input.

- [ ] Add a shader contract test that checks every receiver imports and calls the shared sampler in its forward path. Assert kit's entity and production instanced draws still share that path. Verify grass exposes the uniform to the fragment stage. Add the raised-ground and refracting-water rendered checks in Task 4.
- [ ] Run the new filtered shader contract test and confirm it fails before the implementation.
- [ ] Integrate projected shadows into direct kit, grass and water lighting. Preserve emissives, don't re-darken composited reflection/transmission, and return the existing result for clear weather. Keep prepasses and cascades untouched.
- [ ] Rerun the new shader contract test and `make checkall`. Commit the verified receiver lane.

### Task 4: Integrate and prove the playable slice

**Files:** `crates/hex-app/src/app_plugins.rs` plus the existing script/debug command owners, `scripts/shots/targets.json`, `docs/agent-operability.md`, `docs/checkpoints/p5-weather/`, `docs/perf/p5-weather/`, `PRD.md`, and `handoff.md`.

**Interfaces:** Consume the integrated Task 1–3 candidate. Provide a scripted cover override (`0.0` clear, `1.0` maximum) and fixed world-offset override for repeatable captures; do not add player UI or change save format.

- [ ] Add a test for a scripted override taking effect in the same observed frame and remaining unchanged during a held capture. Run it red, implement the script inputs using the existing app order, then run it green.
- [ ] Capture two phases at the same hour across a scene with kit, grass, raised land, river and coast. Show shadow alignment across receivers under orbit and no double dimming in High water. Capture day and night walk/photo frames showing soft disc and key dimming without a second sun. Compare CPU and GPU samples at the chosen fixed phases. Run clouds-off reference `make thumbs` on the designated GPU and require no asset changes.
- [ ] Run local GPU Chromium smoke under the 16-texture clamp, exercise Low and High water, and verify forced WGSL compatibility and Safari 27. Run paired weather off/on `world2066` High 1440p close and overview samples, parked hour first and Auto separately. Record draw counts, CPU, mean and p95 frame time with both loads per valid sample. Use the actual workload and PRD budgets, not a reduced demo.
- [ ] Run `make checkall-ci` on the combined candidate and prepare the local play build. Document evidence and request owner review before closing cloud card `01a262fd3f48`. Leave unmet criteria open and do not claim broad P5 completion.

### Parallel lane: Precipitation design only

Once Task 1's interface is settled, independently design deterministic rain/snow emission, fog/storm behavior and wetness/snow accumulation using existing mask channels. Keep intensity separate from accumulated surface state. Identify any eventual shared shader edits for a sequenced integration, and do not change cloud files or implement precipitation in this slice.
