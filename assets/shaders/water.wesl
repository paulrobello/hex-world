// Hero water (crates/hex-render/src/water.rs, PRD §9.1). Custom Material: bindings 100-102 and the
// shelter boxes (hex_render::shelter, binding 105).
// Vertex: summed Gerstner displacement plus shoreline swash, at the vertex's world XZ. Fragment:
// analytic wave normal + scrolling ripple detail (sea) or two-phase flow-map ripples (river), foam,
// Bevy PBR lighting for the reflective surface (IBL, sun glints, shadows) and, under
// WATER_REFRACTION, refraction of the opaque pass with depth absorption and bed caustics. Water is
// not in the depth prepass, so the prepass depth under a water pixel is the bed. `freeze` is the
// §9.4 hook for frozen rivers, 0 (open water) in the MVP.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_bindings::mesh,
    mesh_view_bindings as vb,
    view_transformations as vt,
    pbr_types,
    pbr_functions,
};
import bevy_pbr::prepass::utils as prepass_utils;
import bevy_render::maths::quat_rotate;
import hex_render::{water_common as wc, shelter};
import hex_render::weather::receiver_direct_scale;

struct WaterParams {
    water_time: f32,
    wave_count: u32,
    sea_level: f32,
    wash_amp: f32,
    // §9.4 water freeze (crates/hex-render/src/hooks.rs): 0 is open water, the MVP value; 1 is a
    // frozen sheet. Read only by the WATER_FREEZE variant (water.rs `WaterKey::freeze`).
    freeze: f32,
    // Review-only churn foam offset (`--water_look churn=`, water.rs `WaterLook`): the churn term
    // is scaled by 1 + this, 0 in every shipped build.
    churn_delta: f32,
    // How much of `freeze` the open sea takes (water.rs `WaterParams::freeze_sea`): 1 freezes the
    // sea with the rivers (`kit_hooks=freeze`), 0 freezes the rivers alone (the winter season).
    freeze_sea: f32,
    // The rain falling now (hex_render::surface_weather `uniform` z): rain rings on the surface,
    // wc::rain_ring. 0 under a clear sky, which adds exactly nothing.
    rain: f32,
    // Boat hulls (water.rs `WaterParams::hulls`, hex_play::boats): two per boat, (centre xz,
    // heading xz) then (kind, pitch, origin y, roll), in radians; for the ship see ship_wash.
    hulls: array<vec4<f32>, 12>,
    boat_count: u32,
    // The snow that fell (hex_render::surface_weather `snow_accum`, not the season's): a white,
    // rough cover on the ice, read only by the WATER_FREEZE variant.
    snow: f32,
    _pad4: u32,
    _pad5: u32,
    // The ground receivers' cloud shadow (hex_render::weather `receiver_direct_scale`): cloud offset
    // xz (m), cover, the key light's global dimming. 0 under clear weather.
    weather: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> water: WaterParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var water_noise_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var water_noise_sampler: sampler;

struct WaterVarying {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    // Undisplaced world XZ: the fragment re-evaluates the waves here.
    @location(1) rest_xz: vec2<f32>,
    @location(2) flow: vec2<f32>,
    // (river, depth at rest, shore distance)
    @location(3) site: vec3<f32>,
    @location(4) @interpolate(flat) instance_index: u32,
    // 1 on the cut faces of the volume at exposed tile edges (water.rs `skirt_mesh`), 0 on the surface.
    @location(5) skirt: f32,
    // Cut faces: terrain height under this point of the edge (the face is clipped below it).
    // Surface: the river-mouth foam weight (water.rs `MEET_TAG`), 0 on every other tile.
    @location(6) ground: f32,
    // Surface: the river churn (water.rs `foam_tag`, the flow's advective acceleration in m/s²).
    @location(7) churn: f32,
    // The mesh's water over `sea_level` (water.rs `WaterField::water_lift`, UV_1.x): a raised
    // tile's level * LEVEL_STEP, 0 at level 0.
    @location(8) @interpolate(flat) lift: f32,
    // Waterfall sheet (water.rs `SHEET_TAG`, hex_play water::tiles `sheet_mesh`): (1 on a sheet
    // vertex else 0, lateral offset along the lip in m, metres below its tier's lip line: negative
    // where a tier below a ledge runs over that ledge's shelf and nose).
    @location(9) sheet: vec3<f32>,
    // The sheet's world normal (the mesh normal).
    @location(10) sheet_n: vec3<f32>,
    // Plunge pool proximity (water.rs `WaterField::plunge`, UV_1.y when positive): 1 at a waterfall
    // seam's midpoint on the lower tile, 0 from PLUNGE_R on and on every other tile. On a sheet: 1
    // on a tier that lands on a ledge, 0 on the last tier.
    @location(11) plunge: f32,
    // A harbour basin's calm (water.rs `WaterField::calm`, minus UV_1.y when negative): 1 in the
    // basin, 0 on the open sea and every tile edge. 2 all over tea water (water.rs `TEA_TAG`).
    @location(12) calm: f32,
}

// How much of the open sea's waves, swash and wave foam a harbour basin keeps at full calm
// (hex_play::harbor::CALM_KEEP, owner HQ3 O1: calmer, not still).
const CALM_KEEP: f32 = 0.25;

// Sea rain rings (water.rs `SEA_RING_SCALE`, `SEA_RING_PACE`, `SEA_RING_GAIN`, `SEA_RING_FOAM`):
// the river's rings scaled up in size, slowed and strengthened, with a foam crest.
const SEA_RING_SCALE: f32 = 10.0;
const SEA_RING_PACE: f32 = 0.4;
const SEA_RING_GAIN: f32 = 1.5;
// How white a sea ring's crest turns (a share of its normal tilt): at play distance the tilt
// alone barely shifts the flat sea's colour, so the crest also takes a little foam.
const SEA_RING_FOAM: f32 = 0.9;

// The wave and swash scale at `calm`.
fn calm_keep(calm: f32) -> f32 {
    return 1.0 - (1.0 - CALM_KEEP) * calm;
}

// water.rs `SKIRT_TAG`: a cut-face vertex carries SKIRT_TAG + terrain height in UV_0.y.
const SKIRT_TAG: f32 = 10.0;
// water.rs `MEET_TAG`: a surface vertex carries the mouth foam weight times MEET_TAG in UV_0.y.
const MEET_TAG: f32 = 0.4;
// water.rs `SHEET_TAG`: a waterfall sheet vertex carries SHEET_TAG + metres below its tier's lip.
const SHEET_TAG: f32 = 100.0;
// hex_play water::tiles `PLUNGE_R`: the plunge pool's radius (m) from the seam's midpoint.
const PLUNGE_R: f32 = 6.0;
// The sheet refracts within this far (m) below each tier's lip, at High and Ultra only (RQ5 O2).
const SHEET_CLEAR: f32 = 1.5;
// The water column (m) a ray crosses through the sheet, for its absorption.
const SHEET_THICK: f32 = 0.3;
// How fast (m/s) the sheet's streaks run down the fall at a lip; they speed up as the water
// falls, to three times this at the foot of a tier.
const SHEET_FALL: f32 = 3.5;
// hex_core LEVEL_STEP: each tier of a fall drops one level (m).
const FALL_LEVEL: f32 = 4.0;
// The foot of each tier (m above where it lands) churns white where the water hits the ledge below
// or the plunge pool.
const SHEET_SPLASH: f32 = 1.1;
// The last tier's foot breaks up over this far (m) above the pool, in ragged strands that run down
// with the water, so it never ends in a straight cut. A tier landing on a ledge ends under the next
// tier's shelf water instead.
const FOOT_RAG: f32 = 0.55;
// A tier below a ledge comes off the shelf and over the nose as solid churn, which gives way to
// streaks around this far (m) below the lip line, the depth wandering 0.35x to 1.65x across the sheet.
const LEDGE_CHURN: f32 = 1.0;

@vertex
fn vertex(v: Vertex) -> WaterVarying {
    var out_ground = 0.0;
    let u = decompress_vertex(v, v.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    let rest = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(u.position, 1.0)).xyz;
    let river = u.color.z;
    let depth = u.color.w;
    let shore = u.uv.x;
    let t = water.water_time;
    // Surface vertices and skirt tops (at rest on the sea level) move with the waves, by the same
    // function at the same world XZ as the rim they share, so the cut face never parts from the surface.
    // A waterfall sheet hangs still under the lip: no waves, no swash, not a cut face.
    let sheet = u.uv.y >= SHEET_TAG - 1.0;
    let skirt = u.uv.y > 0.5 && !sheet;
    out_ground = select(select(max(u.uv.y, 0.0) / MEET_TAG, u.uv.y - SKIRT_TAG, skirt), 0.0, sheet);
    var lift = 0.0;
    var plunge = 0.0;
    var calm = 0.0;
    @if(VERTEX_UVS_B) {
        lift = u.uv_b.x;
        plunge = max(u.uv_b.y, 0.0);
        calm = max(-u.uv_b.y, 0.0);
    }
    let keep = calm_keep(select(calm, 0.0, calm > 1.5));
    var sheet_n = vec3(0.0, 1.0, 0.0);
    @if(VERTEX_NORMALS) {
        sheet_n = mesh_functions::mesh_normal_local_to_world(u.normal, v.instance_index);
    }
    let moves = !sheet && (!skirt || rest.y > water.sea_level + lift - 1e-4);
    let g = wc::gerstner(rest.xz, t, water.wave_count);
    var p = rest;
    if (moves) {
        p += g.disp * wc::wave_atten(depth, river) * keep;
        p.y += water.wash_amp * wc::swash(shore, t) * wc::swash_weight(depth, river) * keep;
    }
    // Freeze: ice holds the surface at rest (no waves, no swash). Compiled only into the frozen
    // variant (WATER_FREEZE), so open water runs the approved shader unchanged.
    @if(WATER_FREEZE) {
        p = mix(p, rest, water.freeze * mix(water.freeze_sea, 1.0, river));
        // A swamp pool's ice stands proud of its water, over the strip of bare bank at the waterline.
        p.y += select(0.0, TEA_ICE_RISE * water.freeze, calm > 1.5);
    }
    var out: WaterVarying;
    out.skirt = select(0.0, 1.0, skirt);
    out.ground = out_ground;
    out.churn = select(max(-u.uv.y, 0.0), 0.0, skirt);
    out.position = vt::position_world_to_clip(p);
    out.world_position = vec4(p, 1.0);
    out.rest_xz = rest.xz;
    out.flow = u.color.xy;
    out.site = vec3(river, depth, shore);
    out.instance_index = v.instance_index;
    out.lift = lift;
    out.sheet = vec3(select(0.0, 1.0, sheet), u.uv.x, select(0.0, u.uv.y - SHEET_TAG, sheet));
    out.sheet_n = sheet_n;
    out.plunge = plunge;
    out.calm = calm;
    return out;
}

// Ripple slope (dh/dx, dh/dz) from the noise texture's normal channels; `scale_m` metres per tile.
fn ripple(p: vec2<f32>, scale_m: f32) -> vec2<f32> {
    let n = textureSample(water_noise_texture, water_noise_sampler, p / scale_m).xy * 2.0 - 1.0;
    return n;
}

fn noise_b(p: vec2<f32>, scale_m: f32) -> f32 {
    return textureSample(water_noise_texture, water_noise_sampler, p / scale_m).b;
}

// The slow swell on tea water: the same noise at a soft explicit level, so it may run in a per-pixel branch, which
// WebGPU refuses `textureSample`.
fn tea_noise(p: vec2<f32>, scale_m: f32) -> f32 {
    return textureSampleLevel(water_noise_texture, water_noise_sampler, p / scale_m, 3.0).b;
}

// Streak noise on a waterfall sheet at sheet point `q` (lateral m, m down the fall): stretched
// down the fall so it reads as falling strands. An explicit level, so it may run in the sheet's
// non-uniform branch.
fn sheet_noise(q: vec2<f32>) -> f32 {
    return textureSampleLevel(water_noise_texture, water_noise_sampler, vec2(q.x * 2.0, q.y * 0.4) / 3.0, 0.0).b;
}

// World position of the opaque surface behind screen point `frag` (prepass depth); `far` is true
// on sky pixels (reverse-Z depth 0).
struct Behind {
    pos: vec3<f32>,
    far: bool,
}

fn behind(frag: vec2<f32>) -> Behind {
    let d = prepass_utils::prepass_depth(vec4(frag, 0.0, 1.0), 0u);
    var b: Behind;
    b.far = d <= 1e-7;
    b.pos = vt::position_ndc_to_world(vt::frag_coord_to_ndc(vec4(frag, max(d, 1e-7), 1.0)));
    return b;
}

fn view_z(p: vec3<f32>) -> f32 {
    return vt::position_world_to_view(p).z;
}

const F0_WATER: f32 = 0.02;
// F0 = 0.16 reflectance^2.
const REFLECTANCE_WATER: f32 = 0.354;
// Beer-Lambert absorption (1/m): clear sea against a tea-green river.
const SIGMA_SEA: vec3<f32> = vec3(0.42, 0.075, 0.052);
const SIGMA_RIVER: vec3<f32> = vec3(0.38, 0.12, 0.16);
// In-scattering albedo of a fully absorbing column, lit as a diffuse layer.
const SCATTER_SEA: vec3<f32> = vec3(0.012, 0.085, 0.105);
const SCATTER_RIVER: vec3<f32> = vec3(0.045, 0.11, 0.075);
// The swamp's tea water: brown, and dark within a few decimetres. It stands still, so it carries a quarter of the
// river's ripples and no foam, and shows no caustics.
const SIGMA_TEA: vec3<f32> = vec3(3.2, 5.6, 9.5);
const SCATTER_TEA: vec3<f32> = vec3(0.036, 0.015, 0.005);
// Real water mirrors 2% of the sky head-on, and the clear sky away from the sun is dimmer than sunlit ground, so a
// small pool seen from above would read as a hole. Tea water therefore mirrors F0_TEA of a soft sky (`soft_sky`).
// Toward grazing angles its share and real water's meet, so at eye level it is ordinary water.
const F0_TEA: f32 = 0.70;
// The slope of the slow swell that bends that sky, which keeps a still surface from reading as a flat colour.
const TEA_SWELL: f32 = 0.24;
// The soft sky's tint, and its share by the shore, where the mirrored bank hides it and the brown water shows.
const TEA_SKY_TINT: vec3<f32> = vec3(0.92, 1.06, 1.24);
const TEA_SHORE: vec3<f32> = vec3(0.86, 0.60, 0.36);
// The brightest sky it mirrors, in the map's units: the map holds the sun, which would break into hard white flecks.
const TEA_SKY_MAX: f32 = 1.3;
// Rougher than open water's 0.07, so the sun leaves a soft sheen on it and no hard white flecks.
const TEA_ROUGH: f32 = 0.3;
// The bed under tea water is hidden as if this much deeper (m), so its grain never breaks the waterline.
const TEA_VEIL: f32 = 0.16;
const TEA_RIPPLE: f32 = 0.25;
// Freeze: the ice sheet's albedo, roughness and how much of the water below it hides.
const ICE_ALBEDO: vec3<f32> = vec3(0.40, 0.55, 0.66);
const ICE_ROUGHNESS: f32 = 0.3;
const ICE_COVER: f32 = 0.7;
// How far (m) a swamp pool's ice stands over its water: enough to meet the bank where the kit's masks give it its
// full snow (`_swamp_base.py` `dry`), and under the lowest ground round the pools.
const TEA_ICE_RISE: f32 = 0.045;
// Snow lies on that ice from the bank in to about here (m from the shore, `TileField::water`'s shore distance on tea
// water), its edge wandering by the noise, so the pool's outline is the snow's and not the bank mesh's straight cut.
const TEA_SNOW_IN: vec2<f32> = vec2(0.14, 0.38);
const TEA_SNOW_WANDER: f32 = 0.55;
// The share of it the snow covers: winter's snow on the kit (season.rs `season_snow`).
const TEA_SNOW: f32 = 0.85;
// The slope of its grain, about the snowed bank's, so the ground runs on over the line where the two meet.
const TEA_SNOW_GRAIN: f32 = 0.30;

// The sky a tea pool mirrors along `r`: mostly the environment map's own, blurred to soft clouds, and some of its
// mean overhead. Both maps are bound for the lighting below, so this adds no texture, and they carry the hour.
@if(ENVIRONMENT_MAP)
fn soft_sky(r: vec3<f32>) -> vec3<f32> {
    let i = vb::light_probes.view_cubemap_index;
    if (i < 0) {
        return vec3(0.0);
    }
    var d = quat_rotate(vb::light_probes.view_rotation, r);
    d.z = -d.z;
    let lod = 0.35 * f32(vb::light_probes.smallest_specular_mip_level_for_view);
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY) {
        let along = textureSampleLevel(vb::specular_environment_maps[i], vb::environment_map_sampler, d, lod).rgb;
        let over = textureSampleLevel(vb::diffuse_environment_maps[i], vb::environment_map_sampler, vec3(0.0, 1.0, 0.0), 0.0).rgb;
        return (0.65 * min(along, vec3(TEA_SKY_MAX)) + 0.35 * over) * vb::light_probes.intensity_for_view;
    }
    @if(!MULTIPLE_LIGHT_PROBES_IN_ARRAY) {
        let along = textureSampleLevel(vb::specular_environment_map, vb::environment_map_sampler, d, lod).rgb;
        let over = textureSampleLevel(vb::diffuse_environment_map, vb::environment_map_sampler, vec3(0.0, 1.0, 0.0), 0.0).rgb;
        return (0.65 * min(along, vec3(TEA_SKY_MAX)) + 0.35 * over) * vb::light_probes.intensity_for_view;
    }
}
@else
fn soft_sky(r: vec3<f32>) -> vec3<f32> {
    return vec3(0.0);
}

// The hulls' half breadths (m) at HULL_HEIGHTS over a boat's origin, by station from stern to bow, the
// rowing boat's then the sailing boat's (boats.rs, the same names and numbers).
const HULL_STATIONS: u32 = 17u;
const HULL_HEIGHTS = vec4(-0.1, 0.0, 0.15, 0.4);
const HULL_TOP: f32 = 0.6;

// A constant, not a local array: with the table a `var` in `in_hull`, Metal drew the pixels the clip discards.
const HULL_SECTIONS = array<vec4<f32>, 34>(
    vec4(0.018, 0.193, 0.323, 0.388),
    vec4(0.018, 0.246, 0.398, 0.464),
    vec4(0.018, 0.296, 0.460, 0.529),
    vec4(0.018, 0.350, 0.512, 0.586),
    vec4(0.018, 0.385, 0.549, 0.626),
    vec4(0.018, 0.418, 0.580, 0.659),
    vec4(0.018, 0.439, 0.598, 0.677),
    vec4(0.018, 0.447, 0.603, 0.682),
    vec4(0.018, 0.443, 0.596, 0.674),
    vec4(0.018, 0.417, 0.564, 0.639),
    vec4(0.018, 0.372, 0.516, 0.587),
    vec4(0.018, 0.317, 0.458, 0.524),
    vec4(0.018, 0.254, 0.385, 0.449),
    vec4(0.018, 0.179, 0.298, 0.370),
    vec4(0.018, 0.109, 0.216, 0.288),
    vec4(0.000, 0.050, 0.123, 0.196),
    vec4(0.000, 0.018, 0.026, 0.088),
    vec4(0.205, 0.343, 0.458, 0.552),
    vec4(0.258, 0.421, 0.539, 0.642),
    vec4(0.314, 0.493, 0.616, 0.725),
    vec4(0.360, 0.545, 0.684, 0.795),
    vec4(0.401, 0.587, 0.735, 0.848),
    vec4(0.440, 0.623, 0.779, 0.890),
    vec4(0.457, 0.639, 0.797, 0.907),
    vec4(0.466, 0.644, 0.800, 0.909),
    vec4(0.460, 0.633, 0.783, 0.889),
    vec4(0.425, 0.591, 0.735, 0.836),
    vec4(0.382, 0.537, 0.675, 0.769),
    vec4(0.332, 0.477, 0.594, 0.684),
    vec4(0.258, 0.397, 0.494, 0.583),
    vec4(0.186, 0.304, 0.401, 0.479),
    vec4(0.082, 0.212, 0.294, 0.372),
    vec4(0.028, 0.112, 0.183, 0.257),
    vec4(0.028, 0.030, 0.073, 0.133),
);

// Whether point `p` of a boat's own frame (bow +x, starboard +z) lies in the hull of kind `kind`.
fn in_hull(kind: u32, p: vec3<f32>) -> bool {
    let span = select(vec2(-1.6, 1.6), vec2(-2.32, 2.16), kind == 1u);
    let u = (p.x - span.x) / (span.y - span.x) * f32(HULL_STATIONS - 1u);
    if (u < 0.0 || u >= f32(HULL_STATIONS - 1u) || p.y >= HULL_TOP) {
        return false;
    }
    let k = kind * HULL_STATIONS + u32(u);
    let s = mix(HULL_SECTIONS[k], HULL_SECTIONS[k + 1u], fract(u));
    let h = HULL_HEIGHTS;
    let part = clamp((vec4(p.y) - vec4(2.0 * h.x - h.y, h.xyz)) / vec4(h.y - h.x, h.yzw - h.xyz), vec4(0.0), vec4(1.0));
    return abs(p.z) < dot(vec4(s.x, s.yzw - s.xyz), part);
}

// Whether world point `wp` lies inside a boat's hull, in its frame as drawn: heading, pitch, roll.
fn inside_hull(wp: vec3<f32>) -> bool {
    for (var i = 0u; i < min(water.boat_count, 6u); i++) {
        let a = water.hulls[2u * i];
        let b = water.hulls[2u * i + 1u];
        let d = vec3(wp.x - a.x, wp.y - b.z, wp.z - a.y);
        // The ship (kind 2) leaves the water whole: her deck is closed.
        if (b.x > 1.5 || dot(d, d) > 9.0) {
            continue;
        }
        let along = dot(d.xz, a.zw);
        let side = dot(d.xz, vec2(-a.w, a.z));
        let x = along * cos(b.y) + d.y * sin(b.y);
        let up = d.y * cos(b.y) - along * sin(b.y);
        let p = vec3(x, up * cos(b.w) + side * sin(b.w), side * cos(b.w) - up * sin(b.w));
        if (in_hull(u32(b.x), p)) {
            return true;
        }
    }
    return false;
}

// The steered ship's wash at world XZ `p` (0 to about 1). x: white along her sides from the stem and the wake
// of her screw, bent along her track. y: the two arms spreading from the stem, a thin veil that takes no part
// in the foam's threshold, which would break it into rows of dashes. She is always the first hull,
// and in her place are kind 2, her speed (share of full, below 0 astern), and her track's curve (1/m).
// Lengths in m: stem at +8.1, screw at -6.5, half beam 2.17 (docs/checkpoints/ship_drifter/handback/hull.json).
fn ship_wash(p: vec2<f32>) -> vec2<f32> {
    let a = water.hulls[0];
    let b = water.hulls[1];
    let d = p - a.xy;
    if (water.boat_count == 0u || b.x < 1.5 || dot(d, d) > 3600.0) {
        return vec2(0.0);
    }
    let x = dot(d, a.zw);
    let run = max(-x, 0.0);
    // Where she has been: to the side she is turning to.
    let z = dot(d, vec2(-a.w, a.z)) - 0.5 * b.w * min(run, 45.0) * min(run, 45.0);
    let v = abs(b.y);
    let ahead = clamp(b.y * 4.0, 0.0, 1.0);
    // Beside the hull: white at the stem, thinning aft.
    let half = 2.17 * sqrt(clamp(1.0 - pow(abs((x + 0.4) / 8.4), 3.0), 0.0, 1.0));
    let off = abs(z) - half;
    let side = (1.0 - smoothstep(0.1, 0.35 + 0.05 * (8.0 - x), off)) * smoothstep(-0.4, 0.0, off);
    let beside = side * smoothstep(-8.0, 5.0, x) * (1.0 - smoothstep(8.0, 8.8, x));
    // The arms of the bow wave.
    let aft = max(7.6 - x, 0.0);
    let arm = abs(abs(z) - (0.35 + 0.42 * aft));
    let arms = (1.0 - smoothstep(0.0, 0.35 + 0.07 * aft, arm)) * exp(-aft / 9.0) * smoothstep(0.0, 1.5, aft);
    // The screw's wake, wider and thinner with distance; astern it boils under her counter.
    let s = max(-6.0 - x, 0.0);
    let wide = 0.8 + 0.07 * s;
    let wake = (1.0 - smoothstep(0.45 * wide, 1.35 * wide, abs(z))) * exp(-s / (6.0 + 20.0 * v)) * step(x, -5.6);
    let boil = (1.0 - smoothstep(0.8, 3.4, length(vec2(x + 6.6, z)))) * (1.0 - ahead);
    return vec2(max(beside * ahead, max(wake * ahead, boil)), arms * ahead) * smoothstep(0.02, 0.7, v);
}

@fragment
fn fragment(in: WaterVarying) -> @location(0) vec4<f32> {
    let t = water.water_time;
    let river = in.site.x;
    let depth = in.site.y;
    let p = in.rest_xz;
    let wp = in.world_position.xyz;

    // Normal: the analytic Gerstner normal, plus ripples. Sea ripples drift in two incommensurate
    // directions; river ripples are advected by the flow in two phases half a period apart, each
    // fading out as it resets (two-phase flow mapping).
    let tea = in.calm > 1.5;
    let calm = select(in.calm, 0.0, tea);
    let keep = calm_keep(calm);
    let atten = wc::wave_atten(depth, river) * keep;
    // Every use of the wave sum is scaled by `atten`: rivers and pools have none.
    var g: wc::Gerstner;
    if (atten > 0.0) {
        g = wc::gerstner(p, t, water.wave_count);
    }
    let n_wave = wc::gerstner_normal(g, atten);
    let sea = (ripple(p + t * vec2(0.21, -0.07), 4.3) + 0.6 * ripple(vec2(p.y, -p.x) + t * vec2(-0.13, 0.19), 1.9)) * mix(1.0, 0.6, calm);
    let speed = length(in.flow);
    let period = 1.6;
    let ph0 = fract(t / period + noise_b(p, 11.0));
    let ph1 = fract(ph0 + 0.5);
    let w1 = abs(1.0 - 2.0 * ph0);
    let r0 = ripple(p - in.flow * ph0 * period, 2.3);
    let r1 = ripple(p - in.flow * ph1 * period + vec2(0.37, 0.61), 2.3);
    let riv = mix(r0, r1, w1) * (0.35 + 0.6 * speed) * select(1.0, TEA_RIPPLE, tea);
    // Rain rings (wc::rain_ring) on the water clock: one layer, two at High and Ultra (WATER_HQ).
    // The sea's are SEA_RING_SCALE times larger, slower and SEA_RING_GAIN stronger, with a foam
    // crest (ring_foam), so they read over its ripples at play distance (owner PQ-F O1); rivers keep the original rings. Neither
    // is scaled by a harbour's calm.
    var ring_layers = 1u;
    @if(WATER_HQ) {
        ring_layers = 2u;
    }
    var sea_ring = vec2(0.0);
    var river_ring = vec2(0.0);
    // No rain falls under a shelter box (hex_render::shelter: a bridge deck), so no rings form there;
    // the cover is evaluated only while it rains.
    var rain = water.rain;
    if (rain > 0.0) {
        rain *= 1.0 - shelter::cover(wp);
    }
    if (river < 1.0) {
        sea_ring = wc::rain_ring(p / SEA_RING_SCALE, t * SEA_RING_PACE, rain, ring_layers) * SEA_RING_GAIN;
    }
    if (river > 0.0) {
        river_ring = wc::rain_ring(p, t, rain, ring_layers);
    }
    let detail = mix(sea * 0.22, riv, river) + mix(sea_ring, river_ring, river);
    let skirt = in.skirt > 0.5;
    let sheet = in.sheet.x > 0.5;
    // Waterfall sheet: streaks advected down the fall in the flow map's two phases, in sheet
    // coordinates (along the lip, metres below the upper water), which stay continuous over the tiers.
    // Only sheet pixels sample it.
    var fall_streak = 0.5;
    var tier_drop = 0.0;
    // Churn on a tier below a ledge (see below_ledge) and its froth: foam clumps of two noise
    // fields drifting down at different rates.
    var ledge_churn = 0.0;
    var froth = vec2(0.5);
    if (sheet) {
        // Down the tier in a coordinate the streaks advect through at a steady rate: the water's
        // speed grows from SHEET_FALL at the lip to three times that at the foot, so the streaks
        // run faster and stretch lower down.
        let z = in.sheet.z;
        let tier_top = water.sea_level + in.lift - in.world_position.y - z;
        let fall_q = vec2(in.sheet.y, tier_top + 0.5 * FALL_LEVEL * log(1.0 + 2.0 * z / FALL_LEVEL));
        let fs0 = sheet_noise(fall_q - vec2(0.0, SHEET_FALL * ph0 * period));
        let fs1 = sheet_noise(fall_q - vec2(-0.37, SHEET_FALL * ph1 * period));
        fall_streak = mix(fs0, fs1, w1);
        tier_drop = tier_top;
        // A tier below a ledge (every tier but the top) is the tier above's water, broken white
        // where it landed on the shelf: it comes off the shelf and over the nose as frothing churn
        // that gives way to streaks at a depth wandering across the sheet and drifting down with
        // the water, so neither its top nor the hand-over is a straight line (owner WF-Q8 F1,
        // 2026-12-03).
        // The foot of a tier landing on a ledge froths the same way, so the churn runs on across
        // where the next tier's crest passes in front of it.
        let foot_churn = select(0.0, smoothstep(FALL_LEVEL - SHEET_SPLASH, FALL_LEVEL, z), in.plunge > 0.5);
        if (tier_drop > 0.5 || foot_churn > 0.0) {
            let churn_n = textureSampleLevel(water_noise_texture, water_noise_sampler, vec2(in.sheet.y / 3.1, (z - t * 2.6) / 2.3), 0.0).b;
            ledge_churn = select(0.0, 1.0 - smoothstep(0.0, LEDGE_CHURN * (0.35 + 1.3 * churn_n), z), tier_drop > 0.5);
            ledge_churn = max(ledge_churn, foot_churn);
            froth = vec2(
                textureSampleLevel(water_noise_texture, water_noise_sampler, vec2(in.sheet.y * 0.9, z - t * 2.2) / 1.3, 0.0).b,
                textureSampleLevel(water_noise_texture, water_noise_sampler, vec2(in.sheet.y * 1.1 + 0.37, z * 0.8 - t * 3.1) / 0.9, 0.0).b,
            );
        }
        // The last tier's foot breaks into strands that fall into the pool's churn.
        if (in.plunge < 0.5) {
            let rag = textureSampleLevel(water_noise_texture, water_noise_sampler, vec2(in.sheet.y * 0.8, z * 0.5 - t * 1.9) / 2.1, 0.0).b;
            if (FALL_LEVEL - z < FOOT_RAG * (0.15 + 0.85 * rag)) {
                discard;
            }
        }
    }
    // A cut face exists only where water stands above the terrain: inside a bank it is clipped away.
    if (skirt && in.world_position.y < in.ground) {
        discard;
    }
    // Inside a boat's hull the surface would show through the floor on swell: none is drawn there.
    if (!skirt && inside_hull(wp)) {
        discard;
    }
    // On a cut face the view looks straight into the volume: no surface slope to refract along.
    // A sheet takes its own normal, broken up by its streaks.
    let n_sheet = normalize(normalize(in.sheet_n) + vec3(fall_streak - 0.5, 0.0, 0.5 - fall_streak) * 0.25 + vec3(froth.x - 0.5, 0.0, froth.y - 0.5) * 0.9 * ledge_churn);
    let n = select(select(normalize(n_wave + vec3(detail.x, 0.0, detail.y)), vec3(0.0, 1.0, 0.0), skirt), n_sheet, sheet);

    // What lies behind the surface: the bed (or bank, or sky) from the depth prepass.
    let frag = in.position.xy;
    let b0 = behind(frag);
    var bed = b0.pos;
    var far = b0.far;
    var col_uv = vt::frag_coord_to_uv(frag);
    let wz = view_z(wp);

@if(WATER_REFRACTION) {
    // Refract: offset the lookup along the surface slope, more for thicker water; reject samples
    // that land on something in front of the water (a bank), which would smear it into the water.
    let thick0 = select(min(distance(b0.pos, wp), 2.0), 2.0, b0.far);
    let shifted = wp + vec3(n.x, 0.0, n.z) * (-0.35 * thick0);
    let clip = vb::view.clip_from_world * vec4(shifted, 1.0);
    let uv1 = vt::ndc_to_uv(clip.xy / clip.w);
    let frag1 = uv1 * vb::view.viewport.zw + vb::view.viewport.xy;
    if (all(uv1 > vec2(0.001)) && all(uv1 < vec2(0.999))) {
        let b1 = behind(frag1);
        // A shifted sample may land on sky past the patch's rim; only accept sky if it was behind.
        if ((b1.far && b0.far) || (!b1.far && view_z(b1.pos) < wz - 0.02)) {
            bed = b1.pos;
            far = b1.far;
            col_uv = uv1;
        }
    }
}

    // A ray crosses the sheet's thin water, never a column down to the face behind it.
    let path = select(select(max(distance(bed, wp), 0.0), 60.0, far), SHEET_THICK, sheet);
    // Vertical water column under the surface point (for foam and caustics).
    let column = select(select(max(wp.y - bed.y, 0.0), 60.0, far), 60.0, sheet);
    let sigma = select(mix(SIGMA_SEA, SIGMA_RIVER, river), SIGMA_TEA, tea);
    let trans = exp(-sigma * (path + select(0.0, TEA_VEIL, tea)));

    // Foam: shoreline contact, wash lines rolling up the beach, wave crests near pinching, and
    // fast river flow; broken up by the noise so it reads as bubbles, not a band.
    let nb = noise_b(p + t * vec2(0.05, -0.03), 3.1);
    let contact = select((1.0 - smoothstep(0.0, 0.1, column)) * (1.0 - 0.75 * river), 0.0, tea);
    let lines = smoothstep(0.6, 0.95, sin(column * 7.0 - t * 2.1 + nb * 4.0)) * (1.0 - smoothstep(0.05, 1.2, column)) * (1.0 - river) * keep;
    let crest = smoothstep(0.45, 0.75, g.pinch * atten);
    let rapids = river * smoothstep(0.8, 1.3, speed) * 0.45;
    // River mouth: a band where the outflow meets the surf, surging as the swash runs in.
    let meet = select(in.ground, 0.0, skirt) * (0.5 + 0.5 * clamp(wc::swash(in.site.z, t), 0.0, 1.0));
    // River churn: white water where the flow turns or slows (the bends, the fork's meeting water),
    // none on straights. Medium and up break it up with the ripples' flow-advected two-phase noise,
    // so the streaks travel with the current; Low keeps the drifting breakup.
    var streak = nb;
    @if(WATER_REFRACTION) {
        let s0 = noise_b(p - in.flow * ph0 * period, 2.9);
        let s1 = noise_b(p - in.flow * ph1 * period + vec2(0.37, 0.61), 2.9);
        streak = mix(s0, s1, w1);
    }
    let churn = river * smoothstep(0.05, 0.22, in.churn) * (0.1 + 0.3 * streak) * (1.0 + water.churn_delta);
    // Plunge pool: foam rings running out from the seam, and a soft mist over the water nearest
    // the fall (both 0 off a pool).
    let pool_r = (1.0 - in.plunge) * PLUNGE_R;
    let rings = in.plunge * smoothstep(0.55, 0.95, sin(pool_r * 2.4 - t * 3.0)) * 0.5;
    // The water nearest the fall boils: two noise fields drifting apart churn the white, a solid
    // white core round the sheet's foot breaking up toward the pool's rim.
    let boil = noise_b(p + t * vec2(0.55, -0.35), 1.9) * noise_b(p - t * vec2(0.3, 0.6), 2.7);
    let core = smoothstep(0.3, 0.8, in.plunge) * (0.6 + 0.4 * smoothstep(0.05, 0.3, boil));
    let mist = max(in.plunge * in.plunge * (0.3 + 0.55 * smoothstep(0.08, 0.4, boil)), core);
    let wash = ship_wash(wp.xz);
    let raw = max(contact, lines * 0.75) + crest + rapids + meet + churn + rings + 1.15 * wash.x;
    let below_ledge = sheet && tier_drop > 0.5;
    // The sheet is aerated white water (RQ5 O1). At High and Ultra the top tier stays clear and
    // refracts within SHEET_CLEAR m below its lip, turning white below (RQ5 O2); a tier below a
    // ledge arrives white.
    var sheet_foam = 1.0;
    @if(WATER_HQ) {
        sheet_foam = select(mix(0.2 + 0.4 * fall_streak, 1.0, smoothstep(0.0, SHEET_CLEAR, in.sheet.z)), 1.0, below_ledge);
    }
    // A sea rain ring's crest whitens (0 off the sea and without rain).
    let ring_foam = min(length(sea_ring) * SEA_RING_FOAM, 0.6) * (1.0 - river);
    let foam = select(max(select(clamp((raw - (1.0 - nb) * 0.85) * 2.4, 0.0, 1.0), 0.0, skirt), max(max(mist, ring_foam), wash.y * (0.3 + 0.45 * nb))), sheet_foam, sheet);

    // Surface lighting from Bevy's PBR: IBL reflection and the sun's specular (glints) with its
    // shadows, plus the in-scattered body as a diffuse layer and foam as a rough white one.
    var pbr = pbr_types::pbr_input_new();
    pbr.flags = mesh[in.instance_index].flags;
    pbr.is_orthographic = vb::view.clip_from_view[3].w == 1.0;
    pbr.V = pbr_functions::calculate_view(in.world_position, pbr.is_orthographic);
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.world_normal = select(n_wave, n, sheet);
    pbr.N = n;
    let body = select(mix(SCATTER_SEA, SCATTER_RIVER, river), SCATTER_TEA, tea) * (vec3(1.0) - trans);
    pbr.material.base_color = vec4(mix(body, vec3(0.82, 0.85, 0.86), foam), 1.0);
    // The sheet's white water carries its streaks as strands, and churns brighter at each
    // tier's foot, where it lands.
    if (sheet) {
        let strand = smoothstep(0.3, 0.75, fall_streak);
        let splash_n = textureSampleLevel(water_noise_texture, water_noise_sampler, vec2(in.sheet.y, in.sheet.z) / 1.4 + t * vec2(0.4, -1.6), 0.0).b;
        let splash = max(smoothstep(FALL_LEVEL - SHEET_SPLASH, FALL_LEVEL, in.sheet.z), ledge_churn) * (0.55 + 0.45 * splash_n);
        // The churn below a ledge is clumps of foam, greyer where they part.
        let clumps = mix(1.0, 0.74 + 0.3 * smoothstep(0.12, 0.42, froth.x * froth.y * 1.6), ledge_churn);
        let white = mix(vec3(0.82, 0.85, 0.86) * (0.66 + 0.34 * strand), vec3(0.93, 0.95, 0.96), splash) * clumps;
        pbr.material.base_color = vec4(mix(body, white, foam), 1.0);
    }
    pbr.material.perceptual_roughness = mix(select(0.07, TEA_ROUGH, tea), 0.6, foam);
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3(mix(REFLECTANCE_WATER, 0.5, foam));
    // Cut face: the in-scattering volume lit from above (sun with its shadows, sky), no surface
    // reflection of its own.
    if (skirt) {
        pbr.material.base_color = vec4(mix(SCATTER_SEA, SCATTER_RIVER, river) * (vec3(1.0) - trans), 1.0);
        pbr.material.perceptual_roughness = 1.0;
        pbr.material.reflectance = vec3(0.0);
    }
    // How much of the surface is open tea water: none of it under ice.
    var tea_open = select(0.0, 1.0, tea);
    // The snow banked on a frozen swamp pool's rim, 0 everywhere else.
    @if(WATER_FREEZE)
    var banked = 0.0;
    // Freeze: a flat, pale, rough sheet with a trace of the ripple detail (WATER_FREEZE only).
    // Waterfall sheets stay liquid: the ice's upward normal would light a vertical fall as a floor.
    @if(WATER_FREEZE) {
        let ice = water.freeze * mix(water.freeze_sea, 1.0, river) * (1.0 - in.skirt) * (1.0 - in.sheet.x);
        tea_open *= 1.0 - ice;
        pbr.N = normalize(mix(n, normalize(vec3(detail.x * 0.15, 1.0, detail.y * 0.15)), ice));
        pbr.material.base_color = vec4(mix(pbr.material.base_color.rgb, ICE_ALBEDO, ice), 1.0);
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, ICE_ROUGHNESS, ice);
        pbr.material.reflectance = mix(pbr.material.reflectance, vec3(0.5), ice);
        // Snow that fell on the ice (hex_render::surface_weather `snow_accum`): white and rough.
        var snowed = ice * clamp(water.snow, 0.0, 1.0);
        if (snowed > 0.0) {
            snowed *= 1.0 - shelter::cover(wp);
        }
        pbr.material.base_color = vec4(mix(pbr.material.base_color.rgb, vec3(0.90, 0.92, 0.95), snowed), 1.0);
        pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.55, snowed);
        if (tea) {
            let wander = TEA_SNOW_WANDER * clamp(tea_noise(p, 5.3) - 0.5, -0.2, 0.2);
            banked = ice * (1.0 - smoothstep(TEA_SNOW_IN.x, TEA_SNOW_IN.y, in.site.z + wander));
            pbr.material.base_color = vec4(mix(pbr.material.base_color.rgb, vec3(0.90, 0.92, 0.95), TEA_SNOW * banked), 1.0);
            // At a mip picked by distance, because WebGPU refuses `textureSample` in a per-pixel branch.
            let mip = clamp(log2(0.18 * distance(wp, vb::view.world_position)), 0.0, 8.0);
            let grain = TEA_SNOW_GRAIN * (textureSampleLevel(water_noise_texture, water_noise_sampler, p / 1.3, mip).xy * 2.0 - 1.0);
            pbr.N = normalize(mix(pbr.N, normalize(vec3(grain.x, 1.0, grain.y)), banked));
            pbr.material.perceptual_roughness = mix(pbr.material.perceptual_roughness, 0.55, banked);
        }
    }

    let n_dot_v = max(dot(n, pbr.V), 1e-4);
    let grazing = pow(1.0 - n_dot_v, 5.0);
    let clear_fresnel = select(F0_WATER + (1.0 - F0_WATER) * grazing, 0.0, skirt);
    let fresnel = mix(clear_fresnel, F0_TEA + (1.0 - F0_TEA) * grazing, tea_open);
    var hit = 0.0;
    var hit_uv = vec2(0.0);

@if(WATER_HQ) {
    // Screen-space reflection of nearby geometry (banks, beach): march the reflected ray against the
    // prepass depth; where it hits, the hit colour replaces the IBL's specular term.
    let r = reflect(-pbr.V, n);
    var s = 0.3;
    for (var i = 0; i < 20; i++) {
        let q = wp + r * s;
        let qc = vb::view.clip_from_world * vec4(q, 1.0);
        if (qc.w <= 0.0) {
            break;
        }
        let quv = vt::ndc_to_uv(qc.xy / qc.w);
        if (any(quv < vec2(0.0)) || any(quv > vec2(1.0))) {
            break;
        }
        let qb = behind(quv * vb::view.viewport.zw + vb::view.viewport.xy);
        let dz = view_z(qb.pos) - view_z(q);
        if (!qb.far && dz > 0.0 && dz < 0.6 + s * 0.08) {
            let edge = min(min(quv.x, 1.0 - quv.x), min(quv.y, 1.0 - quv.y));
            hit = smoothstep(0.0, 0.08, edge) * (1.0 - smoothstep(12.0, 24.0, s));
            hit_uv = quv;
            break;
        }
        s *= 1.22;
    }
    pbr.specular_occlusion = 1.0 - hit;
}

    // Cloud shadow (hex_render::weather): the key light's direct term only (the sun's glints and
    // the body's diffuse), so the composited reflection and the refracted scene behind the water,
    // which are already shaded, are not darkened again. 1 under clear weather.
    pbr.directional_shadow_factor *= receiver_direct_scale(
        in.world_position.xyz,
        vb::lights.directional_lights[0].direction_to_light,
        water.weather,
    );
    var color = pbr_functions::apply_pbr_lighting(pbr).rgb;
    if (skirt) {
        // Light fades with depth below the (animated) surface; just under it, the underside of the
        // surface shows as a bright band (total internal reflection outside Snell's window).
        let surf = water.sea_level + in.lift + g.disp.y * atten + water.wash_amp * wc::swash(in.site.z, t) * wc::swash_weight(depth, river) * keep;
        let below = max(surf - wp.y, 0.0);
        color *= exp(-below * 0.35) * 1.4;
        color += color * 5.0 * exp(-below * 7.0) + vec3(0.6, 0.75, 0.75) * dot(color, vec3(0.33)) * 6.0 * exp(-below * 40.0);
    }

    // The sky a tea pool mirrors over real water's share, where nothing nearer is mirrored there.
    if (tea_open > 0.0) {
        let swell = vec2(tea_noise(p + t * vec2(0.03, 0.02), 6.5), tea_noise(p.yx - t * vec2(0.02, 0.03), 7.7)) - 0.25;
        color += soft_sky(reflect(-pbr.V, normalize(n + TEA_SWELL * vec3(swell.x, 0.0, swell.y) * 4.0))) * (fresnel - clear_fresnel) * (1.0 - hit) * vb::view.exposure
            * mix(TEA_SHORE, TEA_SKY_TINT, smoothstep(0.02, 0.28, column))
            * mix(0.4, 1.0, saturate(vb::light_probes.intensity_for_view / 1500.0));
    }

@if(WATER_HQ) {
    if (hit > 0.0 && !skirt) {
        let refl = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, hit_uv, 0.0).rgb;
        color += refl * fresnel * hit * (1.0 - foam);
    }
}

@if(WATER_REFRACTION) {
    var under = textureSampleLevel(vb::view_transmission_texture, vb::view_transmission_sampler, col_uv, 0.0).rgb;
    // Caustics on the bed: strongest in the first metre or so, gone at the waterline and in depth.
    let fade = select(smoothstep(0.03, 0.4, column) * exp(-column * 0.45) * (1.0 - 0.6 * river), 0.0, tea);
    @if(WATER_HQ)
    let hq = true;
    @else
    let hq = false;
    if (fade > 0.0) {
        under *= 1.0 + 2.4 * wc::caustics(bed.xz * 0.55, t, hq) * fade;
    }
    @if(WATER_FREEZE) {
        under *= (1.0 - ICE_COVER * water.freeze * mix(water.freeze_sea, 1.0, river) * (1.0 - in.skirt) * (1.0 - in.sheet.x)) * (1.0 - banked);
    }
    color += under * trans * (1.0 - fresnel) * (1.0 - foam);
    return pbr_functions::main_pass_post_lighting_processing(pbr, vec4(color, 1.0));
}
@else {
    // Low tier: no transmission texture; blend over the opaque scene with the same transmittance.
    @if(WATER_FREEZE)
    let tr = dot(trans, vec3(0.3333)) * (1.0 - fresnel) * (1.0 - foam) * (1.0 - ICE_COVER * water.freeze * mix(water.freeze_sea, 1.0, river) * (1.0 - in.skirt) * (1.0 - in.sheet.x)) * (1.0 - banked);
    @else
    let tr = dot(trans, vec3(0.3333)) * (1.0 - fresnel) * (1.0 - foam);
    let alpha = clamp(1.0 - tr, 0.02, 1.0);
    return pbr_functions::main_pass_post_lighting_processing(pbr, vec4(color / alpha, alpha));
}
}
