// The ship's funnel smoke (crates/hex-play/src/boats/smoke.rs): one quad per puff, one draw. POSITION.x
// is the puff's index, UV_0 its corner (+-1, +-1). A puff leaves the funnel with the ship's way, loses
// it, rises and goes with the wind, spreading and thinning. No texture and no derivative.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_view_bindings::view,
    view_transformations as vt,
    pbr_types,
    pbr_functions,
};
import hex_render::wind;

struct SmokeParams {
    at: array<vec4<f32>, 40>,
    how: array<vec4<f32>, 40>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> smoke: SmokeParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage, read> smoke_wind: wind::WindParams;

// smoke.rs `LIFE`.
const LIFE: f32 = 7.0;
// How far the calm summer wind carries a puff in a second, and how high it climbs (m).
const DRIFT: f32 = 1.3;
const CLIMB: f32 = 4.2;

struct SmokeOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) corner: vec2<f32>,
    // Opacity, the share of its life gone, seed, strength.
    @location(2) @interpolate(flat) a: vec4<f32>,
}

@vertex
fn vertex(v: Vertex) -> SmokeOut {
    let u = decompress_vertex(v, v.instance_index);
    let i = u32(u.position.x + 0.5);
    let at = smoke.at[i];
    let how = smoke.how[i];
    var out: SmokeOut;
    out.corner = u.uv;
    let age = at.w;
    if (age >= LIFE) {
        out.position = vec4(0.0, 0.0, -2.0, 1.0);
        out.world_position = vec4(0.0);
        out.a = vec4(0.0);
        return out;
    }
    let gone = age / LIFE;
    let climb = 1.0 - (1.0 - gone) * (1.0 - gone);
    let sway = vec2(sin(6.28 * how.w + 1.3 * age), cos(17.0 * how.w + 1.1 * age)) * 0.35 * climb;
    // The way it had dies out in about half a second.
    let carried = how.xy * 0.45 * (1.0 - exp(-age / 0.45));
    let plan = carried + sway + smoke_wind.a.xy * smoke_wind.b.z * DRIFT * age * climb;
    let centre = at.xyz + vec3(plan.x, CLIMB * climb * (0.7 + 0.3 * how.z), plan.y);
    let radius = (0.24 + 1.35 * pow(gone, 0.75)) * (0.75 + 0.25 * how.z) * (0.85 + 0.3 * how.w);
    let right = normalize(view.world_from_view[0].xyz);
    let up = normalize(view.world_from_view[1].xyz);
    let world = centre + (right * u.uv.x + up * u.uv.y) * radius;
    out.position = vt::position_world_to_clip(world);
    out.world_position = vec4(world, 1.0);
    // From the wheelhouse a puff may pass the eye: none is drawn within arm's length of it.
    let near = smoothstep(1.0, 3.0, distance(centre, view.world_position) - radius);
    out.a = vec4(smoothstep(0.0, 0.05, gone) * pow(1.0 - gone, 1.4) * near, gone, how.w, how.z);
    return out;
}

fn noise(p: vec2<f32>, seed: u32) -> f32 {
    let f = fract(p);
    let i = vec2<i32>(floor(p));
    let w = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(wind::lattice(i, seed), wind::lattice(i + vec2(1, 0), seed), w.x),
        mix(wind::lattice(i + vec2(0, 1), seed), wind::lattice(i + vec2(1, 1), seed), w.x),
        w.y);
}

@fragment
fn fragment(in: SmokeOut) -> @location(0) vec4<f32> {
    let r2 = dot(in.corner, in.corner);
    if (r2 >= 1.0) {
        discard;
    }
    let gone = in.a.y;
    let ids = u32(in.a.z * 65535.0);
    let q = in.corner * 1.7 + in.a.z * 37.0 + vec2(0.0, 1.4 * gone);
    let lump = 0.65 * noise(q, ids) + 0.35 * noise(q * 2.3, ids + 977u);
    // Lumps push the rim out and hollows cut into it, so no puff shows its disc.
    let rim = sqrt(r2) + 0.75 * (0.5 - lump);
    let alpha = (1.0 - smoothstep(0.2, 0.92, rim)) * in.a.x * mix(0.4, 0.72, in.a.w);
    if (alpha < 0.004) {
        discard;
    }
    let nv = normalize(vec3(in.corner, sqrt(1.0 - r2) + 0.35));
    let n = normalize((view.world_from_view * vec4(nv, 0.0)).xyz);
    var pbr = pbr_types::pbr_input_new();
    pbr.is_orthographic = view.clip_from_view[3].w == 1.0;
    pbr.V = pbr_functions::calculate_view(in.world_position, pbr.is_orthographic);
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.world_normal = n;
    pbr.N = n;
    // Sooty as it leaves the funnel at full work, paler as it thins.
    let soot = mix(vec3(0.42, 0.41, 0.40), vec3(0.12, 0.115, 0.11), in.a.w);
    let grey = mix(soot, vec3(0.5, 0.49, 0.48), smoothstep(0.0, 0.8, gone)) * mix(0.7, 1.0, lump);
    pbr.material.base_color = vec4(grey, 1.0);
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3(0.0);
    pbr.material.flags |= pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    let color = pbr_functions::apply_pbr_lighting(pbr).rgb;
    let lit = pbr_functions::main_pass_post_lighting_processing(pbr, vec4(color, 1.0)).rgb;
    return vec4(lit * alpha, alpha);
}
