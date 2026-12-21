# P5 weather: precipitation, fog and storms

**Approved scope:** Draft, pending owner approval (card `01a2962f7557`; owner questions PQ4 to PQ12 in `docs/review/2026-12-20-owner-queue.md`). The target is the second playable milestone of [P5](../../../PRD.md#p5--atmosphere)'s Weather line, after the approved moving clouds. Rain and snow fall around whichever camera is drawing, slanted by the shared wind. Surfaces get wet and snow builds on up-facing faces over game time, then dries or melts. Rain rings the water. Weather fog softens the distance without covering the island, and a storm darkens the sky and pushes the wind harder. Clear remains the default and changes nothing.

## Approach

The weather has two layers, and they stay apart.

1. **Intensity is what the sky is doing now.** `hex_render::precip::Precipitation` holds `rain`, `snow`, `fog` and `storm`, each from 0 to 1. It is a new resource, separate from `hex_render::weather::WeatherFrame`. That frame stays the cloud snapshot: cover, offset and wind. Its roughly 22 struct-literal sites in cloud code and tests are left alone.
2. **Accumulated state is what the ground remembers.** `hex_render::surface_weather::SurfaceWeather` holds `wetness`, `snow_accum` and `season_snow`. `drive_surface` integrates it on game time and is its only writer. Wetness rises toward the rain intensity and dries back afterwards. Snow accumulates while it snows and melts once it stops, and rain speeds the melt.

**One owner for the snow level.** `SurfaceWeather` owns the single surface snow level, and every receiver reads `SurfaceWeather::snow()`, which is `(season_snow + snow_accum).clamp(0, 1)`. The seasons card writes only `season_snow`: its winter cover, eased on game time from `Season`. Precipitation writes only `snow_accum`. Melting reduces `snow_accum` alone, so a winter's cover never melts below the season floor, and snowfall in summer melts back to bare ground. There is no other snow resource.

Whichever card lands first creates `crates/hex-render/src/surface_weather.rs`. The seasons card is in progress now and this one waits on owner approval, so seasons will most likely create it. In that case it creates `SurfaceWeather { season_snow }`, `snow()`, and the receiver plumbing for the snow word, and precipitation's Task 1 later adds `wetness` and `snow_accum`. If precipitation lands first, it creates the whole struct and seasons fills `season_snow`. In both cases the type name, the field names, `snow()` and the `KitWeather.surface` layout are as given here.

`KitParams::snow`, `KitParams::wetness` and `CarParams` keep their current job: the static `kit_hooks=snow|wet` verification values, set once per material. The kit shader reads the larger of the static value and the live value, so the hook shots keep working unchanged. Cars have no separate live slot, so their writer writes `max(surface_hooks(kit_hooks), live)` into the same fields.

**System order.** `drive_surface` runs with the advances, after `hooks::advance_time_of_day` and before the `app_plugins::in_commands_slot` systems, as `advance_weather` does. A scripted `wetness` or `snow_cover` is therefore exactly the value asked for in the frame it runs, and is not stepped by that frame's delta. Publication into the buffers runs after `apply_time_of_day`, with the receivers.

**The untouched-noon guard.** `apply_time_of_day` returns early while `sky::leaves_default` is false, and that check reads only the clock and `cloud_cover`. Precipitation must not depend on clouds to pass that guard, so the design does two things. First, `leaves_default` also takes `&Precipitation` and returns true whenever it is not clear, which covers fog on its own. Second, wherever intensities are set (the command and the start flags), rain and snow raise the cover to at least `PRECIP_MIN_COVER × max(rain, snow)` and a storm to at least `STORM_MIN_COVER × storm`, through one `storm_cover` rule, because falling rain under a cloudless sky reads wrong.

**Game time.** Everything advances by `Time` (virtual time), the clock `hooks::advance_weather` uses, and never by the time-of-day slider or wall time.
- A held capture pauses all of it.
- `--clock fixed` steps it 1/60 s per frame, so a scripted run replays identically.
- Thumbnails run under `pin_clocks`, which pins elapsed time but keeps a nonzero delta. `drive_surface` therefore does nothing while every intensity and every accumulated value is 0, and leaves the resource unchanged, following the guard in `advance_weather`. Clear spawns no particle entity and writes no buffer, so `make thumbs` stays byte-identical by construction.

**The surface reaches the shaders with no per-material writes.**
- **Kit:** kit materials already bind one shared storage buffer for the clouds, `receivers::KIT_WEATHER` at binding 103 in the fragment stage, which holds one `vec4` today. It grows to a `KitWeather` struct of two `vec4`s, `cloud` and `surface`, where `surface` is (snow, wetness, rain, 0). It is rewritten in place under the existing step thresholds, so no kit bind group is rebuilt. The cloud path reads `kit_weather.cloud` and is otherwise unchanged.
- **Cars** have no shared binding and only a few materials (one per car slot). A quantized write sets them, only when the published value moves by `receivers::LEVEL_STEP`. That is at most about 200 writes over a whole build-up and none at steady state.
- **Grass:** `GrassParams` gains a `surface: Vec4`, merged at extraction like `wind_a` and `wind_b`.
- **Water:** the two pad words `WaterParams::_pad1` and `_pad2` become `rain` and `snow`, and `TerrainParams::_pad` becomes `wetness`. They are written by the existing `apply_receiver_weather` scan, which runs only when the value changes.

**Particles: one draw, stateless, in the vertex stage.** `hex_play::precip` builds one mesh of N camera-facing quads per (tier, reduced motion) pair, ordered by a hash so that any prefix is spatially uniform. It draws them with one `PrecipMaterial`, following the fall mist precedent (`water/mist.rs`, `fall_mist.wesl`): blended, `NoFrustumCulling`, no prepass, no shadows, depth test on, depth write off.
- **Position.** `assets/shaders/precip.wesl` places each particle as a pure function of `globals.time` and the drawing view. Each particle has a world-anchored lattice position that falls and drifts with the wind, wrapped into a box around an anchor on the view (`fract` wrap). It never swims with the camera, and each view (orbit, walk or photo) gets its own box with no CPU work.
- **Anchor and box.** The anchor is the camera for walk and photo eyes. For a high orbit it moves down the view ray to `min(hooks::view_anchor(..) * 0.5, ANCHOR_MAX)`. The box half-size grows with that distance, and particle size grows with it, so the screen density holds from the walker's eye to the overview.
- **Rain and snow.** Particle index ranges pick the kind. Rain streaks stretch along their screen-space velocity, and snow flakes are round, slow and sway. Indices beyond `count × intensity` collapse to a degenerate quad, so intensity changes only a uniform.
- **Wind.** The drift reads the shared wind through `wind::KIT_WIND` (`WindParams`, a vertex-stage storage binding that becomes `pub`). Wind slants the rain and carries the snow, and a storm's stronger wind comes through the existing cover path, capped at `wind::PEAK_MAX` (1.5 times summer).
- **Shading.** Particles are lit by a cheap term built from the mesh-view bindings: the key light's colour and direction, a fixed ambient share, the view's exposure, and the scene fog. The full `apply_pbr_lighting` cluster loop is not run.
- **Textures.** The material binds no texture. Its own count is zero, so the pipeline samples only the mesh view's textures, as `FallMistMaterial` does. That is strictly fewer than the kit forward pipeline, which adds its StandardMaterial maps and masks to the same view set. Plan Task 5 measures the count and pins it in `e2e/webgpu-probes.mjs` rather than quoting one here.

**Occlusion.** This milestone keeps rain out of tunnels, where a walker can stand.
- **Particles.** Particles inside a complete tunnel bore are killed in the vertex stage, but only when the particle's height is between the bore floor and its crown. Rain over the turf cover keeps falling. A small storage buffer holds the bore boxes: axis ends, half width, floor, and ceiling, where the ceiling is the floor plus the arch crown (3.15 m road and 5.0 m rail, per `docs/superpowers/specs/2026-11-14-open-tunnels-design.md` and PRD P4). They come from the walker's bores through a new `WalkGround::bores()`, which returns the private `Bore` data that `WalkGround::set_tunnels` already computes from `hex_core::tunnels`, plus the kind's crown.
- **Surfaces.** A new `FLAG_SHELTERED` (4096, the next free kit flag bit) zeroes the live surface terms, so a bore's interior stays dry and snow-free. It is set on the interior slots only:
  - `road_tunnel_bore_stone`, `rail_tunnel_bore_stone`, `rail_tunnel_bore_glass` and `rail_tunnel_bore_iron`.
  - The road and rail surface slots, which these pieces share with open track (`road_asphalt`, `rail_ballast` and the others), sheltered only on the bore pieces, through a per-(piece, slot) rule in `kit_material::params_for`.
  - Not `rail_tunnel_bore_turf`. It is the exterior ridge over the rail bore (`scripts/blender/kit/rail_tunnel_bore.py`, and one of the grass slots in `play/grass.rs`), so it takes snow and rain like any meadow.
- Bridge, viaduct and shelter undersides are out of this milestone. Each would need a ceiling box per piece in `data/pieces.ron`, an asset-data change best made once together with its gate. Under a viaduct the depth test hides rain behind the deck from the eye, but rain still falls in the gap below it. This is filed as follow-up work and offered in PQ4.

**Fog stays one writer.**
- `hooks::apply_time_of_day` stays the only system that inserts and removes `DistanceFog`. It composes the hour's fog with `hooks::weather_fog(hour_fog, &Precipitation, sky)`, which returns the hour's value exactly when `fog`, `rain` and `snow` are all 0. All four fog tests in `hooks.rs` pass unchanged.
- Weather fog keeps the horizon model, a linear range moved out by `view_anchor` through `fog_range`. Its start never comes nearer than `WEATHER_FOG_MIN_START`. The recommended value equals `FOG_START`: 1,500 m past where the view meets the ground. Fog inside editing range is the owner's decision (PQ5) because the owner rejected island-covering fog on 2026-12-08.
- The fog colour is a neutral grey scaled by the hour's sky intensity, so night weather fog stays dark. Fog is mixed in after exposure.

**Storms.** A storm reuses what already exists.
- `set_weather` with `storm` raises the cloud cover to at least `STORM_MIN_COVER × storm` in the same command, a single write (`storm_cover`). The key light then darkens through the existing global cloud dimming (`hooks::KEY_GLOBAL_DIM`), and the wind strengthens through `wind::wind_target`, already capped at `PEAK_MAX`.
- A storm implies rain at `max(rain, storm)`.
- Lightning is optional and off by default (PQ6). `hooks::lightning_flash(t, storm, seed)` gives a single-pulse envelope: about 60 ms rise and 300 ms decay, at most one flash per `LIGHTNING_MIN_GAP_SECS` (8 s). A flash brightens the sky layer's cloud radiance (`sky::SkyParams::cloud_color`) and boosts the image-based light by at most `LIGHTNING_MAX_BOOST` (+60%). It is never a strobe or a double flicker.
- That cadence keeps every frame far under WCAG 2.3.1's limit of three flashes in any one second. Lightning is forced off under reduced motion. The schedule hashes from game time, so fixed-clock captures replay it and held captures freeze it.
- Thunder is a web/ui one-shot triggered by a `Thunder` bridge event that follows each flash after a hashed delay. Both the audio and the event wait for PQ7.

**Water response.**
- Rain adds procedural ring ripples to `water.wesl`'s detail normal. Each 0.5 m cell holds at most one ring, active where its hash is below the rain intensity, phased on the water clock (`WaterClock`). `--water_clock fixed` therefore replays the rings.
- Medium and Low use one ring layer, and High and Ultra use two. The swash sheet over the wet band is water surface, so it takes rings too.
- On the sand, rain wetness already multiplies by `1 - shore_wet` (`kit_material.wesl`), so rain wets only what the swash left dry and the band never darkens twice. The terrain bed mirrors this with its new `wetness` word.
- Frozen water belongs to the seasons card. `WaterParams::freeze` selects the `WATER_FREEZE` pipeline variant, and flipping it compiles a pipeline, so precipitation never touches it. Inside the `WATER_FREEZE` branch, the ice sheet takes `snow` as a white, rough cover. On open water, snow is not drawn as lying.

**Grass.**
- Under snow, blades are buried: their height scales by `1 - SNOW_BURY × snow`, with `SNOW_BURY` of 0.7, and the remaining tips tint toward the snow colour. The bury goes in the shared `blade` function in `grass_common.wesl`, so `grass.wesl` and `grass_prepass.wesl` displace identically.
- Wet blades darken by up to 0.75 and lose roughness.
- Grass is High and Ultra only, as today.

## Rejected alternatives

1. **A boids-style compute pass** (`boids_compute.wgsl`, `dispatch_boids`). It needs persistent per-particle state, a double-buffered copy to avoid the read/write race the boids header describes, another render-graph system, and a readback for capture determinism. A stateless vertex function gets determinism for free, adds no pass, and costs about the same at these counts.
2. **CPU-simulated particles or a per-frame mesh rebuild.** The 2,066-tile world's main thread is already the tight side at the reference (PRD §10), so a per-frame particle loop works against that budget.
3. **A full-screen rain post pass.** It has no parallax or depth in walk mode and reads as a flat overlay. It also needs the depth texture in yet another pass and interacts badly with the tilt-shift ordering. It remains a fallback for the overview veil only if review asks for one.
4. **Per-material snow and wetness writes** (the `apply_night_emissive` pattern). Every step would mark thousands of kit materials dirty and re-extract them, the cost `receivers.rs` was built to avoid. Cars are the bounded exception.
5. **Extending `WeatherFrame` with precipitation fields.** It mixes intensities into the cloud drift snapshot and touches about 22 literal sites in cloud code. A separate resource leaves the approved cloud files untouched.
6. **A second snow level for weather.** Rejected by the brief. One `SurfaceWeather::snow()` feeds every receiver.
7. **A spatial wetness or snow map, or a shelter height-field texture.** These add a sampled texture to a kit forward pipeline that is already at WebGPU's 16 next to refracting water. Storage buffers and per-slot flags cover sheltering without it.
8. **Ramping the water freeze.** `WATER_FREEZE` is a pipeline variant, and a runtime ramp would compile on the first frame. Freeze stays discrete and owned by seasons.
9. **A second `DistanceFog` writer.** It would fight `apply_time_of_day` every frame. Fog is composed inside the single writer instead.
10. **A rain loop bed.** The owner hears generated loop beds as fan noise. It is offered in PQ7 only as an option, not as the recommendation.
11. **Snowflake or streak sprite textures.** Analytic shapes in the fragment stage avoid a texture binding and an asset.

## Constraints

- Bevy `=0.20.1`, with native and WebGPU/WASM both supported. No compute pass is added for weather.
- No new sampled texture in any kit, car, grass or water pipeline. The particle pipeline binds no texture of its own. `make web-smoke` keeps its pinned per-pipeline counts under the 16-texture clamp, and plan Task 5 adds the particle pipeline's measured count to the pins.
- Clear is the default.
  - Every intensity and accumulated value is 0, there is no particle entity and no buffer write, and `make thumbs` stays byte-identical on the MiniMac M6 reference.
  - `--thumbs` ignores weather flags.
  - Default captures, the cloud look and the wind tuning do not move.
- Everything moves on capture-aware game time (`Time`). The water rings use the water clock. Nothing reads wall time or the time-of-day slider.
- The surface snow level has one owner, `SurfaceWeather`. Season writes `season_snow` and precipitation writes `snow_accum`.
- The approved horizon fog behaviour holds at zero weather. Weather fog never starts inside the editing range unless the owner chooses otherwise in PQ5.
- No wind cap is raised. Storms reach at most `PEAK_MAX` through cloud cover.
- Lightning is off by default and under reduced motion. It flashes at most once per 8 s, as a single pulse.
- Land ambience uses one-shots, and every new cue waits for owner approval by ear.
- Weather is session state, like `Season` and the clouds. There is no save-format change unless PQ10 says otherwise, and no new player UI unless PQ9 says otherwise.
- Verification:
  - Perf: paired clear and weather arms on the actual 2,066-tile save at 2560×1440 High, with host 1-minute load ≤15 before and after every sample.
  - Hosts: the MiniMac M6 is the perf host. The M4 Max reference needs an authorized window because of the macdaddy high-load hold.
  - Budget: measured against PRD §10's 16.6 ms p95 target and the accepted 16.9/17.1/12.7 ms reference.
  - Review: owner review in the local play build.
- Mobile (P7) is out of scope, but nothing here blocks it. Particle counts scale per tier, no texture or compute is added, and vertex-stage storage is already required by the kit wind (binding 104). The real mobile risk is blended overdraw, which the per-tier counts and box size control.

## Interfaces

```rust
// crates/hex-render/src/precip.rs (new): what the sky is doing now. Session state, not saved.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Precipitation { pub rain: f32, pub snow: f32, pub fog: f32, pub storm: f32 }
impl Precipitation {
    pub fn is_clear(&self) -> bool;               // every field exactly 0
    pub fn clamped(self) -> Self;                  // 0..=1, NaN -> 0
    pub fn rain_now(&self) -> f32;                 // max(rain, storm)
}
pub const STORM_MIN_COVER: f32 = 0.85;
pub const PRECIP_MIN_COVER: f32 = 0.6;
pub fn storm_cover(cover: f32, p: &Precipitation) -> f32; // max(cover, STORM_MIN_COVER * storm, PRECIP_MIN_COVER * max(rain, snow))

// crates/hex-render/src/surface_weather.rs (new): what the ground remembers. Sole owner of the snow level.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfaceWeather { pub wetness: f32, pub snow_accum: f32, pub season_snow: f32 }
impl SurfaceWeather {
    pub fn snow(&self) -> f32;                     // (season_snow + snow_accum).clamp(0, 1)
    pub fn is_dry_and_bare(&self) -> bool;
    pub fn step(self, p: &Precipitation, season_target: f32, dt: f32) -> Self; // no-op for dt <= 0 or non-finite
    pub fn uniform(&self, p: &Precipitation) -> Vec4; // (snow(), wetness, rain_now, 0); Vec4::ZERO when clear
}
pub const WET_TAU_SECS: f32 = 20.0;     // wetness eases toward rain_now
pub const DRY_TAU_SECS: f32 = 120.0;    // and back to 0
pub const SNOW_FILL_SECS: f32 = 180.0;  // full snow_accum at snow 1
pub const MELT_TAU_SECS: f32 = 240.0;   // snow_accum melt, faster in rain; never touches season_snow
pub fn season_snow_target(season: Season) -> f32; // the seasons card's winter cover (0 outside winter until it lands)
pub fn drive_surface(time: Res<Time>, season: Res<Season>, precip: Res<Precipitation>, s: ResMut<SurfaceWeather>);
// Ordered with the advances: after hooks::advance_time_of_day, before app_plugins::in_commands_slot.
// crates/hex-render/src/sky.rs: leaves_default(t, weather) also takes &Precipitation and is true when it is not clear.

// crates/hex-render/src/receivers.rs: KIT_WEATHER grows from one vec4 to this layout. The initial insert
// before the first frame is already this 32-byte layout (as WindPlugin inserts KIT_WIND), so no kit material
// ever binds a 16-byte buffer against the larger struct.
pub struct KitWeather { pub cloud: Vec4, pub surface: Vec4 }
// crates/hex-render/src/hooks.wesl: matching `struct KitWeather { cloud: vec4<f32>, surface: vec4<f32> }`
// and `fn live(snow: f32, wetness: f32, surface: vec4<f32>, sheltered: bool) -> Live` (max of static and live).

// crates/hex-render/src/hooks.rs
pub fn weather_fog(hour: Option<HorizonFog>, p: &Precipitation, sky: f32) -> Option<HorizonFog>; // identity when clear
pub const WEATHER_FOG_MIN_START: f32 = FOG_START; // pending PQ5
pub fn lightning_flash(t: f32, storm: f32, seed: u32) -> f32; // 0..=1, single pulse, >= LIGHTNING_MIN_GAP_SECS apart
pub const LIGHTNING_MIN_GAP_SECS: f32 = 8.0;
pub const LIGHTNING_MAX_BOOST: f32 = 0.6;

// crates/hex-render/src/kit_material.rs
pub const FLAG_SHELTERED: u32 = 4096; // tunnel bore slots: live surface terms are zero

// crates/hex-play/src/precip.rs (new): the particles.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct PrecipMaterial {
    #[uniform(100)] pub params: PrecipParams,                                  // rain, snow, box/size scale, alpha
    #[storage(101, read_only, visibility(vertex))] pub wind: Handle<ShaderBuffer>,     // wind::KIT_WIND (made pub)
    #[storage(102, read_only, visibility(vertex))] pub shelters: Handle<ShaderBuffer>, // tunnel bore capsules
}
pub fn particle_cap(tier: QualityTier) -> (u32, u32); // (rain streaks, snow flakes)
pub fn sync(/* tier, ReducedMotion, Precipitation, WalkGround */); // one entity while precipitating, none otherwise

// crates/hex-play/src/walk/ground.rs
impl WalkGround { pub fn bores(&self) -> impl Iterator<Item = (Vec2, Vec2, f32, f32, f32)>; } // a, b, half width, floor, ceiling (floor + crown)

// crates/hex-app/src/control.rs: `Command::SetWeather` gains optional fields
//   rain, snow, fog, storm (intensities), wetness, snow_cover (accumulated, set directly for evidence), lightning (bool).
// Flags --rain/--snow/--fog/--storm (web ?rain= ...), a `play.weather` state field, and a `Thunder` GameEvent (PQ7).
```

Per-tier particles (first values, tuned at review):

| Tier | Rain streaks | Snow flakes | Box half-size at the eye | Water rings | Grass response |
|---|---|---|---|---|---|
| Low | 2,000 | 1,500 | 20 m | 1 layer | none (no grass) |
| Medium | 4,000 | 3,000 | 25 m | 1 layer | none (no grass) |
| High | 8,000 | 6,000 | 30 m | 2 layers | bury, wet |
| Ultra | 12,000 | 9,000 | 30 m | 2 layers | bury, wet |

**Expected cost (an estimate, not a measurement).**
- Clear costs nothing measurable: no entity, zero uniforms, and the branches are already gated. This must be shown by a paired clear arm equal to main.
- Under heavy High rain, the GPU load is dominated by blended streak overdraw: about 8,000 streaks of about 40 px² each, roughly 9% of a 2560×1440 frame, with a lighting term about ten times cheaper than PBR. That is about 0.2–0.4 ms on the M4 Max.
- Water rings add about 0.05–0.15 ms where water fills the view. The surface terms add one storage read and a `max` per kit fragment. Fog is a uniform.
- Total: about 0.3–0.6 ms at the reference during heavy weather, which would put the close camera at about 17.4–17.7 ms p95 against the accepted 17.1. Whether active weather may add that is PQ11.

## Work split

Task 1 is the shared contract: `Precipitation`, `SurfaceWeather` with its season slot, and the `KitWeather` buffer layout. The orchestrator relays the names and layout to the seasons agent now, before it writes a snow path. Whichever card lands first creates `surface_weather.rs` (see One owner for the snow level), so neither card waits on the other's approval.

After Task 1, the work splits as follows:
- **Run in parallel:** the particle lane, the fog, storm and lightning lane, and the controls lane are file-disjoint.
- **Sequence with the seasons card:** the kit, grass and water surface lanes touch the files the seasons card is also editing (`kit_material.wesl`, `hooks.wesl`, the grass shaders and `grass.rs`, `water.wesl` and `water.rs`). Whichever lands second rebases.
- **After its owner answer:** audio follows PQ7.
- **Last:** integration proves the slice on GPU hosts and asks for owner review.

Bridge, viaduct and shelter undersides, puddles, adaptive weather music and any automatic weather cycle are follow-ups, not part of this milestone.
