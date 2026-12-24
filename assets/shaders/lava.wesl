// The volcano's lava part (crates/hex-play/src/volcano/lava.rs): molten rock under a broken crust,
// over the baked cone. UV_0.y is the flow coordinate `s` (0 at the crater's centre, LIP_S at the
// lip, 1 at a channel's end) and UV_0.x runs across a channel, 0.5 on its centre line. Everything is
// a function of the eruption's uniforms, so a capture replays; only the resting crater's slow pulse
// reads the clock, and `held` pins that. Transparent wherever nothing glows. The glow ignores
// exposure, so it reads at noon and at night. No texture and no derivative.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_bindings::mesh,
    mesh_view_bindings::{globals, view},
    view_transformations as vt,
    pbr_types,
    pbr_functions,
};
import hex_render::wind;

struct LavaParams {
    crater: f32,
    front: f32,
    heat: f32,
    crust_ride: f32,
    clock: f32,
    held: f32,
    seed: f32,
    _pad0: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> lava: LavaParams;

// timeline.rs LIP_S.
const LIP_S: f32 = 0.2;
// Metres of run per unit of `s`, and a channel's width at the lip and over its tongue.
const RUN_M: f32 = 46.0;
const WIDTH_LIP: f32 = 1.9;
const WIDTH_TONGUE: f32 = 6.5;
// The lake's rim, in `s` (`S_DISC` in scripts/blender/kit/_volcano.py): beyond it the ribbons climb
// the crater wall to the notch.
const LAKE_S: f32 = 0.0626;
// The resting crater: how hot its cracks are, and how far they pulse.
const REST_HEAT: f32 = 0.42;
const REST_PULSE: f32 = 0.07;
// The brightest melt, as a multiple of white (before bloom and tone mapping).
const GLOW: f32 = 2.0;

struct LavaOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    // The vertex in the piece's own frame (m).
    @location(3) local: vec3<f32>,
    @location(4) @interpolate(flat) instance_index: u32,
    @if(VISIBILITY_RANGE_DITHER)
    @location(5) @interpolate(flat) visibility_range_dither: i32,
}

@vertex
fn vertex(v: Vertex) -> LavaOut {
    let u = decompress_vertex(v, v.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    var out: LavaOut;
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4(u.position, 1.0));
    out.position = vt::position_world_to_clip(out.world_position.xyz);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(u.normal, v.instance_index);
    out.uv = u.uv;
    out.local = u.position;
    out.instance_index = v.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        v.instance_index, world_from_local[3]);
    return out;
}

// Crust plates: a point per unit cell; x is the distance to the nearest plate edge (0 in a crack),
// y a random value per plate.
fn plates(p: vec2<f32>, seed: u32) -> vec2<f32> {
    let c = vec2<i32>(floor(p));
    let f = fract(p);
    var near = 9.0;
    var next = 9.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2(x, y);
            let h = wind::lattice(c + o, seed);
            let k = wind::lattice(c + o, seed ^ 0x5bd1u);
            let d = length(vec2<f32>(o) + vec2(h, k) * 0.8 + 0.1 - f);
            if (d < near) {
                next = near;
                near = d;
                id = h;
            } else if (d < next) {
                next = d;
            }
        }
    }
    return vec2(next - near, id);
}

// The colour of rock at `t`: 0 black, dull red, orange, then yellow at 1.
fn melt(t: f32) -> vec3<f32> {
    let r = smoothstep(0.08, 0.62, t);
    let g = smoothstep(0.34, 1.08, t);
    let b = smoothstep(0.9, 1.3, t);
    return vec3(r * r, 0.40 * g * g, 0.07 * b) * mix(0.35, 1.0, smoothstep(0.2, 0.9, t));
}

@fragment
fn fragment(in: LavaOut) -> @location(0) vec4<f32> {
    @if(VISIBILITY_RANGE_DITHER)
    pbr_functions::visibility_range_dither(in.position, in.visibility_range_dither);
    let s = in.uv.y;
    let across = 2.0 * in.uv.x - 1.0;
    let seed = u32(lava.seed * 65535.0);
    // 1 in the crater lake, 0 in the channels.
    let lake = 1.0 - smoothstep(LAKE_S, 1.12 * LAKE_S, s);
    // Nothing stands in the channels at rest.
    if (lake <= 0.0 && lava.heat <= 0.0) {
        discard;
    }
    let dir = in.local.xz / max(length(in.local.xz), 0.01);
    // Differs per channel and hardly changes across one.
    let channel = wind::value_noise(dir * 1.7 + 9.0, seed ^ 0x33u);

    // The rock's own frame, in metres: down the channel and across it, the crust riding along; in
    // the lake the plan.
    let width = mix(WIDTH_LIP, WIDTH_TONGUE, smoothstep(0.55, 0.95, s));
    let run = s * RUN_M;
    // The middle runs faster than the edges, so the plates shear into the arcs of real flows.
    let ride = lava.crust_ride * (1.0 - 0.05 * across * across);
    let flow_p = vec2(across * 0.5 * width, (run - ride) * 0.7) + channel * 40.0;
    let lake_p = in.local.xz + vec2(0.35 * lava.crust_ride, 0.2 * lava.crust_ride);
    let p = mix(flow_p, lake_p, step(0.5, lake));
    let warp = vec2(
        wind::value_noise(p * 0.9, seed ^ 0x91u),
        wind::value_noise(p * 0.9 + 17.0, seed ^ 0x92u)) - 0.5;
    let big = plates((p + 0.9 * warp) * mix(1.25 - 0.55 * smoothstep(0.5, 0.95, s), 0.5, lake), seed ^ 0x21u);
    let grain = wind::value_noise(p * 3.1, seed ^ 0x47u);
    let fine = wind::value_noise(p * 7.3, seed ^ 0x48u);

    // How far behind the flow's front this is, in `s`. The front is a lobed tongue: its middle
    // leads, it is ragged, and each channel keeps its own pace until the end.
    let lag = 0.10 * channel * (1.0 - lava.front);
    let lobes = wind::value_noise(vec2(in.uv.x * 3.0, run * 0.22) + channel * 30.0, seed ^ 0x61u) - 0.5;
    let behind = lava.front * 1.03 - lag - s - 0.05 * across * across + 0.055 * lobes;
    let run_cover = smoothstep(0.0, 0.012, behind);
    // The stream does not fill its bed: it narrows, widens and leaves dark levees.
    let bank = 0.80 + 0.30 * (wind::value_noise(vec2(run * 0.33, channel * 50.0), seed ^ 0x71u) - 0.5)
        + 0.22 * (grain - 0.5);
    let edge = 1.0 - smoothstep(bank - 0.16, bank + 0.1, abs(across));

    let clock = mix(globals.time, lava.clock, lava.held);
    let rest = REST_HEAT + REST_PULSE * sin(clock * 0.698132 + 6.2831853 * big.y);
    // Local heat: the lake's, or the channels', which cool from their banks and far ends first.
    let far = smoothstep(LIP_S, 1.0, s);
    let stream = lava.heat * (1.0 - 0.22 * far) * (1.0 - 0.30 * across * across);
    let h = mix(stream, lava.crater, lake);

    // Cracks between the plates: wide open melt while hot, closing to threads as it cools.
    let gap = mix(0.05, mix(0.42, 0.5, lake), h * h);
    let open = 1.0 - smoothstep(gap * 0.35, gap, big.x + 0.16 * (grain - 0.5));
    // A thread of open melt down the middle, which wanders and breaks where a raft of crust rides it.
    let thalweg = 0.9 * (wind::value_noise(vec2((run - ride) * 0.28, channel * 20.0), seed ^ 0x81u) - 0.5);
    let rafts = smoothstep(0.30, 0.55, wind::value_noise(vec2(across * 0.9, (run - ride) * 0.42) + channel * 13.0, seed ^ 0x82u));
    let core = (1.0 - lake) * rafts * (1.0 - smoothstep(0.02, 0.46, abs(across + thalweg) + 0.3 * (grain - 0.5)));
    // The fresh nose of the flow, before it has any crust.
    let nose = (1.0 - lake) * exp(-max(behind, 0.0) * 26.0) * lava.heat * (1.0 - smoothstep(0.85, 1.0, lava.front));
    let molten = clamp(max(open, core * smoothstep(0.35, 1.0, h)) + nose, 0.0, 1.0);
    let crust_heat = h * (0.34 + 0.20 * big.y) - 0.12 * fine;
    // Hottest at the middle of a crack and down the stream's middle.
    let depth = max(open * open, core);
    let bright = pow(h, 0.55) * (0.66 + 0.22 * grain + 0.24 * depth * (1.0 - 0.5 * abs(across) * (1.0 - lake)));
    var heat = mix(crust_heat, bright, molten);
    // At rest only thin cracks in the lake still glow, deepest in the middle.
    let thread = 1.0 - smoothstep(0.02, 0.10, big.x + 0.05 * (grain - 0.5));
    let calm = lake * thread * rest * (1.0 - 0.6 * smoothstep(0.0, LIP_S, s));
    heat = max(heat, calm);

    // The lake's shore is ragged, but for the mouths of the three channels, a third of a turn apart
    // from the piece's +x.
    let mouth = smoothstep(0.55, 0.8, dir.x * (4.0 * dir.x * dir.x - 3.0));
    let shore = 1.0 - smoothstep(0.80, 0.97, s / LAKE_S + 0.30 * (grain - 0.5));
    let pool = max(shore, mouth);
    // Lava covers the rock while it is hot, and thins to the baked flow under it as it dies.
    let standing = mix(run_cover * edge, pool, lake) * smoothstep(0.02, 0.24, h);
    let alpha = clamp(max(standing, calm * 2.0 * pool), 0.0, 1.0);
    if (alpha < 0.004) {
        discard;
    }

    var pbr = pbr_types::pbr_input_new();
    pbr.flags = mesh[in.instance_index].flags;
    pbr.is_orthographic = view.clip_from_view[3].w == 1.0;
    pbr.V = pbr_functions::calculate_view(in.world_position, pbr.is_orthographic);
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    // Plates stand proud of their cracks and tilt a little.
    let tilt = vec3(warp.x, 0.0, warp.y) * 0.9 + vec3(fine - 0.5, 0.0, grain - 0.5) * 0.5;
    let n = normalize(in.world_normal + tilt);
    pbr.world_normal = normalize(in.world_normal);
    pbr.N = n;
    pbr.material.base_color = vec4(mix(vec3(0.012), vec3(0.045, 0.04, 0.038), smoothstep(0.0, 0.25, big.x) * (0.6 + 0.6 * fine)), 1.0);
    pbr.material.perceptual_roughness = 0.82;
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3(0.35);
    pbr.material.emissive = vec4(melt(heat) * GLOW, 0.0);
    pbr.material.flags |= pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    let color = pbr_functions::apply_pbr_lighting(pbr).rgb;
    return pbr_functions::main_pass_post_lighting_processing(pbr, vec4(color, alpha));
}
