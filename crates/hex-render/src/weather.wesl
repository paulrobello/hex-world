// `hex_render::weather`: the shared cloud field (crates/hex-render/src/weather.rs holds the CPU
// twin: same constants, same expressions, pinned by `weather::tests`). Embedded like wind.wesl.
// Declares no bindings and samples no texture: one stationary horizontal cloud plane at
// CLOUD_PLANE_Y, and a hash-lattice value-noise density advected by an explicit `offset_xz` (m).
//
// `cloud_opacity(world_xz, offset_xz, cover)` is the density at plane position `world_xz`:
// 0 is open sky, 1 is solid. `cover` 0 is exactly clear and 1 is solid everywhere.
// `cloud_plane_xz(origin, dir)` is where a ray from `origin` along `dir` crosses the plane. The
// sky ray (origin at the eye, assets/shaders/sky.wesl) and a receiver's ray toward the light (origin
// at the surface) both use it, so a cloud over a receiver is the cloud the light passes through.
// `receiver_shadow` is that sample times a fade that reaches 0 as the light drops to the horizon (a
// grazing ray is thousands of metres long, so its sample says nothing about the receiver).
// `light_dir` points toward the light. A result of 0 is no occlusion. The sky's own cloud shapes
// (the lobes) live in sky.wesl: this library holds only what the sky and the receivers share.
//
// `receiver_direct_scale` is what a ground receiver multiplies Bevy's `directional_shadow_factor`
// (the directional light's direct term only) by. `weather` is (offset x, offset z, cover, the key
// light's global dimming). The light itself already carries the global dimming, so the factor is
// the residual that leaves the surface at clear * (1 - max(local, global)): the stronger of the two
// and never their product (hooks.rs `receiver_residual_scale`, whose CPU twin is
// receivers.rs `direct_scale`). 1 for cover 0 or a global dimming of 1 or more.

const CLOUD_PLANE_Y: f32 = 400.0;
const CLOUD_SCALE: f32 = 220.0;
const CLOUD_DETAIL_SCALE: f32 = 90.0;
const CLOUD_DETAIL_WEIGHT: f32 = 0.35;
const CLOUD_SOFT: f32 = 0.2;
const MIN_RAY_Y: f32 = 0.05;
const FADE_LO: f32 = 0.05;
const FADE_HI: f32 = 0.25;
const RECEIVER_MAX_DIM: f32 = 0.6;

fn weather_hash(x: u32) -> u32 {
    var h = x * 747796405u + 2891336453u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    return (h >> 22u) ^ h;
}

fn weather_lattice(i: vec2<i32>, seed: u32) -> f32 {
    let h = weather_hash((bitcast<u32>(i.x) * 0x8da6b343u) ^ (bitcast<u32>(i.y) * 0xd8163841u) ^ seed);
    return f32(h & 0xffffffu) / 16777216.0;
}

fn weather_noise(p: vec2<f32>, seed: u32) -> f32 {
    let c = floor(p);
    let f = p - c;
    let u = f * f * (3.0 - 2.0 * f);
    let i = vec2<i32>(c);
    let a = weather_lattice(i, seed);
    let b = weather_lattice(i + vec2(1, 0), seed);
    let d = weather_lattice(i + vec2(0, 1), seed);
    let e = weather_lattice(i + vec2(1, 1), seed);
    return mix(mix(a, b, u.x), mix(d, e, u.x), u.y);
}

fn cloud_density(world_xz: vec2<f32>, offset_xz: vec2<f32>) -> f32 {
    let p = world_xz - offset_xz;
    return (weather_noise(p / CLOUD_SCALE, 0x2f6bu) + CLOUD_DETAIL_WEIGHT * weather_noise(p / CLOUD_DETAIL_SCALE, 0x4d1fu))
        / (1.0 + CLOUD_DETAIL_WEIGHT);
}

fn cloud_opacity(world_xz: vec2<f32>, offset_xz: vec2<f32>, cover: f32) -> f32 {
    let c = clamp(cover, 0.0, 1.0);
    if c <= 0.0 {
        return 0.0;
    }
    let n = cloud_density(world_xz, offset_xz);
    let t = mix(1.0 + CLOUD_SOFT, -CLOUD_SOFT, c);
    return smoothstep(t - CLOUD_SOFT, t + CLOUD_SOFT, n);
}

// Plane position of the ray, with its elevation floored at MIN_RAY_Y so the position stays within
// (CLOUD_PLANE_Y - origin.y) / MIN_RAY_Y metres. A zero or non-finite direction returns `origin`.
fn cloud_plane_xz(origin: vec3<f32>, dir: vec3<f32>) -> vec2<f32> {
    let len = length(dir);
    if !(len > 1.0e-6) {
        return origin.xz;
    }
    let d = dir / len;
    let rise = max(CLOUD_PLANE_Y - origin.y, 0.0);
    return origin.xz + d.xz * (rise / max(d.y, MIN_RAY_Y));
}

fn receiver_shadow(world_pos: vec3<f32>, light_dir: vec3<f32>, offset_xz: vec2<f32>, cover: f32) -> f32 {
    let len = length(light_dir);
    if !(len > 1.0e-6) {
        return 0.0;
    }
    let fade = smoothstep(FADE_LO, FADE_HI, light_dir.y / len);
    if fade <= 0.0 {
        return 0.0;
    }
    return fade * cloud_opacity(cloud_plane_xz(world_pos, light_dir), offset_xz, cover);
}

fn receiver_direct_scale(world_pos: vec3<f32>, light_dir: vec3<f32>, weather: vec4<f32>) -> f32 {
    if !(weather.z > 0.0) {
        return 1.0;
    }
    let g = clamp(weather.w, 0.0, 1.0);
    if g >= 1.0 {
        return 1.0;
    }
    let local = min(receiver_shadow(world_pos, light_dir, weather.xy, weather.z), RECEIVER_MAX_DIM);
    return (1.0 - max(local, g)) / (1.0 - g);
}
