// Rain streaks and snow flakes (crates/hex-play/src/precip.rs): one quad per particle, rain first
// then snow. POSITION carries the particle's index in x (exact as f32 below 2^24), not a place;
// UV_0 is the corner (±1, ±1) and COLOR the particle's lattice seed (xyz in 0..1) and phase (w). Each particle has a world-anchored lattice position
// that falls and drifts with the shared wind (hex_render::wind, `globals.time`, so `--clock fixed`
// replays it), wrapped into a box around an anchor on the drawing view (precip.rs
// `particle_position` is the CPU twin), so it never swims with the camera. Indices past
// `count × intensity` and particles inside a shelter (a tunnel bore, a bridge deck, a viaduct's arches,
// the station shelter's roof) collapse to a degenerate quad. Lit like
// the scene (sun, IBL, exposure), then its fog. No texture.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_bindings::mesh,
    mesh_view_bindings::{globals, view},
    view_transformations as vt,
    pbr_types,
    pbr_functions,
};
import hex_render::wind;

struct PrecipParams {
    rain: f32,
    snow: f32,
    half: f32,
    speed_scale: f32,
    rain_count: u32,
    snow_count: u32,
    shelters: u32,
    rain_alpha: f32,
    snow_alpha: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> precip: PrecipParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage, read> precip_wind: wind::WindParams;
// The shared shelter buffer (hex_render::shelter `SHELTERS`, the one the surfaces' shelter.wesl
// reads): a count header word, then per shelter (a tunnel bore, a bridge deck, a viaduct's arches, the
// station shelter's roof) three words: (a.xy, b.xy) the axis, (half width, floor, ceiling on the axis,
// pitch: how far the ceiling falls per metre off the axis, 0 but under a gabled roof) and its padded
// plan bounds, unused here, as is the surfaces' plan grid after the 32 box slots. `precip.shelters`
// mirrors the count.
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var<storage, read> precip_shelters: array<vec4<f32>>;

// precip.rs RAIN_SPEED and SNOW_SPEED (m/s).
const RAIN_SPEED: f32 = 9.0;
const SNOW_SPEED: f32 = 1.1;
// How far down the view ray a high camera's box sits, at most (m), and how the box and the
// particles grow with it, so the screen density holds from the walker's eye to the overview.
const ANCHOR_MAX: f32 = 60.0;
const GROW_PER_M: f32 = 0.02;
// How much of the wind a particle takes: rain is heavy, snow is carried.
const RAIN_WIND: f32 = 0.6;
const SNOW_WIND: f32 = 1.6;

struct PrecipOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) @interpolate(flat) snow: f32,
    @location(3) @interpolate(flat) fade: f32,
    @location(4) @interpolate(flat) instance_index: u32,
}

// precip.rs `sheltered`: inside a shelter box, above its floor and under its (pitched) ceiling.
fn sheltered(p: vec3<f32>) -> bool {
    for (var i = 0u; i < precip.shelters; i++) {
        let ab = precip_shelters[1u + 3u * i];
        let lo = precip_shelters[2u + 3u * i];
        if (p.y < lo.y || p.y > lo.z) {
            continue;
        }
        let axis = ab.zw - ab.xy;
        let len = max(length(axis), 1e-4);
        let d = axis / len;
        let rel = p.xz - ab.xy;
        let along = dot(rel, d);
        let off = abs(rel.x * d.y - rel.y * d.x);
        if (along >= 0.0 && along <= len && off <= lo.x && p.y <= lo.z - lo.w * off) {
            return true;
        }
    }
    return false;
}

fn degenerate() -> PrecipOut {
    var out: PrecipOut;
    out.position = vec4(0.0, 0.0, -2.0, 1.0);
    out.world_position = vec4(0.0);
    out.corner = vec2(0.0);
    out.snow = 0.0;
    out.fade = 0.0;
    out.instance_index = 0u;
    return out;
}

@vertex
fn vertex(v: Vertex) -> PrecipOut {
    let u = decompress_vertex(v, v.instance_index);
    let id = u32(u.position.x + 0.5);
    let is_snow = id >= precip.rain_count;
    let k = select(id, id - precip.rain_count, is_snow);
    let count = select(precip.rain_count, precip.snow_count, is_snow);
    let intensity = select(precip.rain, precip.snow, is_snow);
    if (f32(k) >= f32(count) * intensity) {
        return degenerate();
    }
    // The anchor: the eye for a walker, further down the view ray for a high orbit.
    let eye = view.world_position;
    let fwd = -normalize(view.world_from_view[2].xyz);
    let reach = min(max(eye.y, 0.0) * 0.5, ANCHOR_MAX);
    let anchor = eye + fwd * reach;
    // The lattice period stays the tier's box: a camera height change never shifts the particles.
    // Only the sprites grow with the anchor's distance.
    let grow = 1.0 + GROW_PER_M * reach;
    let half = precip.half;
    let size = 2.0 * half;
    let t = globals.time;
    let speed = select(RAIN_SPEED, SNOW_SPEED, is_snow) * precip.speed_scale;
    // The wind field's own integrated drift (hex_render::wind: continuous, re-anchored when its
    // pace changes, the same for every view), never a sampled gust times the absolute time, which
    // would scatter every particle at each gust or camera move.
    let carried = (precip_wind.a.zw + precip_wind.b.xy * t) * select(RAIN_WIND, SNOW_WIND, is_snow) * precip.speed_scale;
    let seed = u.color;
    let p0 = seed.xyz * size + vec3(carried.x, -speed * t, carried.y);
    let rel = (p0 - anchor) / size + vec3(0.5);
    var centre = anchor + (fract(rel) - vec3(0.5)) * size;
    if (is_snow) {
        // A slow sway, each flake on its own phase.
        let ph = 6.2831853 * seed.w;
        centre += vec3(sin(t * 1.3 + ph), 0.0, cos(t * 1.1 + ph * 1.7)) * 0.35;
    }
    if (sheltered(centre)) {
        return degenerate();
    }
    let right = normalize(view.world_from_view[0].xyz);
    let up = normalize(view.world_from_view[1].xyz);
    let c = u.uv;
    var world: vec3<f32>;
    if (is_snow) {
        let r = 0.035 * grow * (0.7 + 0.6 * seed.w);
        world = centre + (right * c.x + up * c.y) * r;
    } else {
        // A streak along its velocity, a few centimetres wide, turned to face the eye.
        let vel = vec3(precip_wind.b.x * RAIN_WIND * precip.speed_scale, -speed, precip_wind.b.y * RAIN_WIND * precip.speed_scale);
        let along = normalize(vel);
        let to_eye = normalize(eye - centre);
        var side = cross(along, to_eye);
        if (dot(side, side) < 1e-6) {
            side = right;
        }
        side = normalize(side);
        let len = 0.45 * grow * (0.8 + 0.4 * seed.w);
        world = centre + along * (c.y * len) + side * (c.x * 0.012 * grow);
    }
    var out: PrecipOut;
    out.position = vt::position_world_to_clip(world);
    out.world_position = vec4(world, 1.0);
    out.corner = c;
    out.snow = select(0.0, 1.0, is_snow);
    // Fade out toward the box's faces so the wrap never pops.
    let edge = max(max(abs(centre.x - anchor.x), abs(centre.y - anchor.y)), abs(centre.z - anchor.z)) / half;
    out.fade = 1.0 - smoothstep(0.75, 1.0, edge);
    out.instance_index = v.instance_index;
    return out;
}

@fragment
fn fragment(in: PrecipOut) -> @location(0) vec4<f32> {
    let snow = in.snow > 0.5;
    var shape: f32;
    if (snow) {
        let r2 = dot(in.corner, in.corner);
        if (r2 >= 1.0) {
            discard;
        }
        shape = 1.0 - r2;
    } else {
        // Thin across, soft at both ends.
        shape = (1.0 - abs(in.corner.x)) * (1.0 - in.corner.y * in.corner.y);
    }
    let alpha = clamp(shape * in.fade * select(precip.rain_alpha, precip.snow_alpha, snow), 0.0, 1.0);
    if (alpha < 0.003) {
        discard;
    }
    var pbr = pbr_types::pbr_input_new();
    pbr.flags = mesh[in.instance_index].flags;
    pbr.is_orthographic = view.clip_from_view[3].w == 1.0;
    pbr.V = pbr_functions::calculate_view(in.world_position, pbr.is_orthographic);
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    let n = normalize(pbr.V + vec3(0.0, 0.8, 0.0));
    pbr.world_normal = n;
    pbr.N = n;
    pbr.material.base_color = select(vec4(0.72, 0.76, 0.82, 1.0), vec4(0.95, 0.96, 0.98, 1.0), snow);
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3(0.0);
    let color = pbr_functions::apply_pbr_lighting(pbr).rgb;
    return pbr_functions::main_pass_post_lighting_processing(pbr, vec4(color, alpha));
}
