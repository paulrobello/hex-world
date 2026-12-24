// A volcano's smoke, ash and embers (crates/hex-play/src/volcano/plume.rs): one quad per particle,
// one draw per volcano. POSITION is the particle's throw, NORMAL (birth, life, size), UV_0 the
// corner (±1, ±1), COLOR (kind, seed, strength). The vertex stage places each one as a pure function
// of the eruption's seconds `plume.t` (the wisp's, of the clock) and turns it to the camera; the
// fragment stage draws ash as lit, lumpy billows and embers as streaks of light. The blend is
// premultiplied: ash covers what is behind it, light only adds. No texture and no derivative.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, view},
    view_transformations as vt,
    pbr_types,
    pbr_functions,
};
import hex_render::wind;

struct PlumeParams {
    t: f32,
    clock: f32,
    smoke: f32,
    billow_octaves: u32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> plume: PlumeParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var<storage, read> plume_wind: wind::WindParams;

// plume.rs `Kind`.
const ASH: u32 = 0u;
const WISP: u32 = 1u;
const EMBER: u32 = 2u;
const GOUT: u32 = 3u;

// hex_render::volcano LIP_HEIGHT and CRATER_FLOOR; plume.rs GRAVITY.
const LIP_HEIGHT: f32 = 28.0;
const CRATER_FLOOR: f32 = 21.0;
const GRAVITY: f32 = 9.8;

// The ash column: how far it climbs from the crater floor, how far the wind carries its head in the
// calm summer wind, and its radius at the vent and at the head (m).
const ASH_CLIMB: f32 = 57.0;
const ASH_LEAN: f32 = 20.0;
const ASH_VENT: f32 = 1.6;
const ASH_HEAD: f32 = 7.5;
// The same for the resting wisp.
const WISP_CLIMB: f32 = 27.0;
const WISP_LEAN: f32 = 13.0;
// An ember streaks over this many seconds of its flight, and glows on this long where it lands.
const SHUTTER: f32 = 0.11;
const EMBER_COOL: f32 = 1.5;
// An ember is never drawn thinner than this share of its distance (about a pixel).
const MIN_WIDTH: f32 = 0.0009;

struct PlumeOut {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
    @location(1) corner: vec2<f32>,
    // Kind, seed, opacity, and the share of its life gone.
    @location(2) @interpolate(flat) a: vec4<f32>,
    // Heat (an ember's own, or the crater's light on ash), and the turn of a puff's pattern (cos, sin).
    @location(3) @interpolate(flat) b: vec4<f32>,
}

fn degenerate() -> PlumeOut {
    var out: PlumeOut;
    out.position = vec4(0.0, 0.0, -2.0, 1.0);
    out.world_position = vec4(0.0);
    out.corner = vec2(0.0);
    out.a = vec4(0.0);
    out.b = vec4(0.0);
    return out;
}

@vertex
fn vertex(v: Vertex) -> PlumeOut {
    let u = decompress_vertex(v, v.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(v.instance_index);
    let vent = world_from_local[3].xyz;
    let throw_v = (world_from_local * vec4(u.position, 0.0)).xyz;
    let birth = u.normal.x;
    let life = u.normal.y;
    let size = u.normal.z;
    let kind = u32(u.color.x + 0.5);
    let seed = u.color.y;
    let strength = u.color.z;
    let c = u.uv;
    let right = normalize(view.world_from_view[0].xyz);
    let up = normalize(view.world_from_view[1].xyz);
    let lean = plume_wind.a.xy * plume_wind.b.z;

    var out: PlumeOut;
    var world: vec3<f32>;
    var opacity = 1.0;
    var heat = 0.0;
    var gone = 0.0;
    var turn = 6.2831853 * seed;
    if (kind == ASH || kind == WISP) {
        var centre: vec3<f32>;
        var radius: f32;
        if (kind == ASH) {
            let age = plume.t - birth;
            if (plume.t < 0.0 || age <= 0.0 || age >= life || strength < 0.02) {
                return degenerate();
            }
            gone = age / life;
            // Thrown up hard, then slowing as it spreads.
            let climb = 1.0 - (1.0 - gone) * (1.0 - gone);
            let power = 0.55 + 0.45 * strength;
            let y = ASH_CLIMB * power * climb * (0.88 + 0.2 * u.position.y);
            let spread = mix(ASH_VENT, ASH_HEAD, pow(climb, 0.8)) * power;
            // The column rolls and sways as a whole, so its edge is never a smooth cone.
            let roll = 0.9 * gone + 0.5 * sin(birth * 1.3);
            let q = vec2(
                throw_v.x * cos(roll) - throw_v.z * sin(roll),
                throw_v.x * sin(roll) + throw_v.z * cos(roll));
            let sway = vec2(sin(birth * 1.9 + 1.0), cos(birth * 1.5)) * 2.4 * climb;
            centre = vec3(0.0, CRATER_FLOOR + 1.5 + y, 0.0);
            let plan = q * spread + sway + lean * ASH_LEAN * climb * climb;
            centre = vent + vec3(plan.x, centre.y, plan.y);
            radius = size * mix(2.3, 7.2, pow(climb, 0.85)) * power;
            opacity = smoothstep(0.0, 0.04, gone) * (1.0 - smoothstep(0.62, 1.0, gone)) * smoothstep(0.0, 0.35, strength);
            // The fountain lights the ash standing over it.
            let fire = smoothstep(4.0, 5.0, plume.t) * (1.0 - smoothstep(11.0, 20.0, plume.t));
            heat = fire * exp(-y / 7.5);
        } else {
            if (plume.smoke <= 0.0) {
                return degenerate();
            }
            let clock = select(plume.clock, globals.time, plume.clock < 0.0);
            gone = fract(clock / life + birth);
            let climb = 1.0 - pow(1.0 - gone, 1.5);
            let y = WISP_CLIMB * climb;
            let phase = 6.2831853 * birth;
            let sway = vec2(sin(phase + 3.0 * gone), cos(1.7 * phase + 2.4 * gone)) * 1.5 * climb;
            let plan = throw_v.xz * mix(1.2, 2.0, gone) + sway + lean * WISP_LEAN * climb * climb;
            centre = vent + vec3(plan.x, CRATER_FLOOR + 1.0 + y, plan.y);
            radius = size * mix(1.2, 4.2, climb);
            opacity = smoothstep(0.0, 0.18, gone) * (1.0 - smoothstep(0.35, 1.0, gone)) * plume.smoke;
            // The ash column takes the wisp's place while it stands.
            opacity *= 1.0 - smoothstep(3.6, 5.0, plume.t) * (1.0 - smoothstep(24.0, 34.0, plume.t));
            // The resting crater's glow on the foot of the smoke: seen at night, lost in daylight.
            heat = 0.30 * exp(-y / 5.0);
        }
        turn += (seed - 0.5) * 1.6 * gone;
        world = centre + (right * c.x + up * c.y) * radius;
    } else {
        let age = plume.t - birth;
        let cool = select(0.0, EMBER_COOL, kind == EMBER);
        if (plume.t < 0.0 || age <= 0.0 || age >= life + cool) {
            return degenerate();
        }
        let fly = min(age, life);
        gone = fly / life;
        let centre = vent + vec3(0.0, CRATER_FLOOR, 0.0) + throw_v * fly - vec3(0.0, 0.5 * GRAVITY * fly * fly, 0.0);
        if (kind == EMBER) {
            let vel = (throw_v - vec3(0.0, GRAVITY * fly, 0.0)) * step(age, life);
            let to_eye = normalize(view.world_position - centre);
            // The streak lies along its path as the eye sees it.
            let seen = vel - to_eye * dot(vel, to_eye);
            let speed = length(seen);
            let along = select(up, seen / max(speed, 1e-3), speed > 0.05);
            let side = normalize(cross(along, to_eye));
            let thin = max(size, MIN_WIDTH * distance(view.world_position, centre));
            world = centre + side * c.x * thin + along * c.y * (thin + 0.5 * SHUTTER * speed);
            // A streak widened to a pixel gives off no more light than it did.
            opacity = clamp(size / thin, 0.35, 1.0);
            heat = (1.0 - 0.45 * gone) * (1.0 - smoothstep(0.0, cool, age - life));
        } else {
            let radius = size * (0.7 + 0.9 * gone);
            world = centre + (right * c.x + up * c.y * 1.25) * radius;
            opacity = strength * smoothstep(0.0, 0.08, gone) * (1.0 - smoothstep(0.55, 1.0, gone));
            heat = 1.0 - 0.5 * gone;
        }
    }
    out.position = vt::position_world_to_clip(world);
    out.world_position = vec4(world, 1.0);
    out.corner = c;
    out.a = vec4(f32(kind), seed, opacity, gone);
    out.b = vec4(heat, cos(turn), sin(turn), 0.0);
    return out;
}

// Value noise and its gradient.
fn noise_grad(p: vec2<f32>, seed: u32) -> vec3<f32> {
    let f = fract(p);
    let i = vec2<i32>(floor(p));
    let w = f * f * (3.0 - 2.0 * f);
    let dw = 6.0 * f * (1.0 - f);
    let a = wind::lattice(i, seed);
    let b = wind::lattice(i + vec2(1, 0), seed);
    let c = wind::lattice(i + vec2(0, 1), seed);
    let d = wind::lattice(i + vec2(1, 1), seed);
    let k = a - b - c + d;
    return vec3(
        a + (b - a) * w.x + (c - a) * w.y + k * w.x * w.y,
        dw * (vec2(b - a, c - a) + k * w.yx));
}

// Lumps with creases between them (x, 0 in a crease) and their slope (yz).
fn billow(p: vec2<f32>, seed: u32) -> vec3<f32> {
    var sum = vec3(0.0);
    var amp = 0.58;
    var freq = 1.0;
    for (var o = 0u; o < plume.billow_octaves; o++) {
        let n = noise_grad(p * freq, seed + o * 977u);
        let m = 2.0 * n.x - 1.0;
        let lump = sqrt(m * m + 0.01);
        sum += amp * vec3(lump, (m / lump) * 2.0 * n.yz * freq);
        amp *= 0.40;
        freq *= 2.1;
    }
    return sum;
}

@fragment
fn fragment(in: PlumeOut) -> @location(0) vec4<f32> {
    let kind = u32(in.a.x + 0.5);
    let seed = in.a.y;
    let opacity = in.a.z;
    let gone = in.a.w;
    let r2 = dot(in.corner, in.corner);
    if (r2 >= 1.0) {
        discard;
    }
    if (kind == EMBER) {
        // Bright at the head, tapering to a tail.
        let y = 0.5 + 0.5 * in.corner.y;
        let x = in.corner.x / mix(0.35, 1.0, y);
        let shape = max(1.0 - x * x, 0.0) * y * y * smoothstep(1.0, 0.8, y);
        let h = in.b.x;
        let glow = vec3(1.0, 0.08 + 0.34 * h * h, 0.05 * h * h) * 9.0 * h;
        return vec4(glow * shape * opacity, 0.0);
    }
    let ids = u32(seed * 65535.0);
    let turned = vec2(
        in.corner.x * in.b.y - in.corner.y * in.b.z,
        in.corner.x * in.b.z + in.corner.y * in.b.y);
    // The pattern swells with the puff and churns outward through it.
    let bump = billow(turned * (1.75 - 0.35 * gone) + seed * 37.0 + vec2(0.0, 1.6 * gone), ids);
    let r = sqrt(r2);
    if (kind == GOUT) {
        let body = 1.0 - smoothstep(0.25, 0.85, r + 0.8 * (0.42 - bump.x));
        let h = in.b.x * clamp(1.25 * bump.x + 0.35 * (1.0 - r), 0.0, 1.1);
        let glow = vec3(1.0, 0.05 + 0.42 * h * h, 0.06 * h * h * h) * (0.25 + 1.5 * h);
        let k = body * opacity;
        return vec4(glow * k, 0.6 * k);
    }
    let ash = kind == ASH;
    // Lumps push the rim out and creases cut into it, so no puff shows its disc.
    let rim = r + 0.62 * (0.42 - bump.x);
    var alpha: f32;
    if (ash) {
        alpha = (1.0 - smoothstep(0.42, 0.90, rim)) * opacity;
    } else {
        alpha = (1.0 - smoothstep(0.05, 0.95, rim)) * opacity * 0.21;
    }
    if (alpha < 0.004) {
        discard;
    }
    // A ball's normal, broken up by the lumps' slope, in the camera's frame.
    let slope = vec2(
        bump.y * in.b.y + bump.z * in.b.z,
        -bump.y * in.b.z + bump.z * in.b.y);
    let nv = normalize(vec3(in.corner - 0.20 * slope, sqrt(1.0 - r2) + 0.25));
    let n = normalize((view.world_from_view * vec4(nv, 0.0)).xyz);
    var pbr = pbr_types::pbr_input_new();
    pbr.is_orthographic = view.clip_from_view[3].w == 1.0;
    pbr.V = pbr_functions::calculate_view(in.world_position, pbr.is_orthographic);
    pbr.frag_coord = in.position;
    pbr.world_position = in.world_position;
    pbr.world_normal = n;
    pbr.N = n;
    // Dark at the vent and in the creases, paler as it climbs and thins.
    let shade = mix(0.45, 1.0, smoothstep(0.05, 0.6, bump.x));
    let grey = mix(vec3(0.075, 0.069, 0.066), vec3(0.20, 0.194, 0.19), smoothstep(0.05, 0.8, gone)) * shade;
    pbr.material.base_color = vec4(select(vec3(0.62, 0.585, 0.56), grey, ash), 1.0);
    pbr.material.perceptual_roughness = 1.0;
    pbr.material.metallic = 0.0;
    pbr.material.reflectance = vec3(0.0);
    // Firelight from below, strongest in the lumps that face the crater.
    let under = in.b.x * (0.35 + 0.65 * clamp(0.4 - n.y, 0.0, 1.0));
    pbr.material.emissive = vec4(vec3(1.0, 0.24, 0.03) * 1.3 * under * shade, 0.0);
    pbr.material.flags |= pbr_types::STANDARD_MATERIAL_FLAGS_FOG_ENABLED_BIT;
    let color = pbr_functions::apply_pbr_lighting(pbr).rgb;
    let lit = pbr_functions::main_pass_post_lighting_processing(pbr, vec4(color, 1.0)).rgb;
    return vec4(lit * alpha, alpha);
}
