// `hex_render::sky_cloud`: the sky's cloud term (the approved warped hybrid lobes, owner 2026-12-12),
// shared by the quarter-resolution cloud pass (assets/shaders/sky_cloud_pass.wesl) and the sky
// layer's fragment (assets/shaders/sky.wesl), which upsamples the pass's target and evaluates the
// lobes itself where the target cannot resolve an edge. Embedded like weather.wesl. Declares no
// bindings and samples no texture. Sky only: the receivers never read it.
//
// `sky_cloud_lobes` gives (optical depth, shade) along a ray and `sky_cloud_resolve` turns that into
// the (opacity, shade) the fragment composites. The overcast veil, the fade at the horizon and the
// fade of an eye rising through the plane are in the second step, so they stay per pixel.
//
// `sky_cloud_encode` is one texel of the pass's target: (o, o * shade, tau^0.4, 1 + o^2), where
// o = 1 - exp(-tau). tau leaves a lobe's edge like (distance)^2.5 (`sky_lobe_tau`), so its 0.4 power
// is close to linear across an edge and a bilinear fetch of it keeps the edge where the fetch of an
// opacity would smear it over the texel. `o` and `1 + o^2` give the opacity's variance over a filter
// footprint, and the 1 marks a written texel (an undrawn target reads 0).
import hex_render::weather::{
    CLOUD_PLANE_Y, MIN_RAY_Y, cloud_density, cloud_plane_xz, weather_hash, weather_lattice,
};

struct Sky {
    // xyz unit direction toward the sun, w its visibility (0 below the horizon or while walking).
    sun: vec4<f32>,
    sun_color: vec4<f32>,
    moon: vec4<f32>,
    // rgb the moon's linear colour, a its visibility.
    moon_color: vec4<f32>,
    // xy the cloud field's offset (m), z its cover (0 is clear), w the share of the visible skybox
    // the cloud-free procedural background replaces (0 keeps the skybox).
    cloud: vec4<f32>,
    // rgb the cloud's linear radiance before the view's exposure.
    cloud_color: vec4<f32>,
    // rgb the cloud-free background's radiance at the horizon and at the zenith, before the exposure.
    bg_horizon: vec4<f32>,
    bg_zenith: vec4<f32>,
    star: f32,
}

// Sky-only constants of the approved look. SKY_SLAB_H is the lobe layer's height above the cloud
// plane and SKY_SLAB_TAU the overcast veil's optical depth.
const SKY_COVER_POWER: f32 = 2.2;
const SKY_CLOUD_SOFT: f32 = 0.08;
const SKY_SLAB_H: f32 = 90.0;
const SKY_SLAB_TAU: f32 = 4.8159;
const SKY_LOBE_CELL_M: f32 = 326.0;
const SKY_LOBE_JITTER: f32 = 0.43;
const SKY_LOBE_KAPPA: f32 = 0.11;
const SKY_LOBE_SATELLITES: u32 = 4u;
const SKY_LOBE_REACH: f32 = 310.0;
const SKY_LOBE_MAX_AXIS: u32 = 9u;
const SKY_LOBE_MAX_TAU: f32 = 16.0;
const SKY_LOBE_OVERCAST_LO: f32 = 0.9;
const SKY_LOBE_SEED: u32 = 0x51e3u;
const SKY_FADE_HI: f32 = 0.2;

fn weather_lattice3(i: vec3<i32>, seed: u32) -> f32 {
    let h = weather_hash((bitcast<u32>(i.x) * 0x8da6b343u) ^ (bitcast<u32>(i.y) * 0xd8163841u) ^ (bitcast<u32>(i.z) * 0xcb1ab31fu) ^ seed);
    return f32(h & 0xffffffu) / 16777216.0;
}

fn weather_noise3(p: vec3<f32>, seed: u32) -> f32 {
    let c = floor(p);
    let f = p - c;
    let u = f * f * (3.0 - 2.0 * f);
    let i = vec3<i32>(c);
    let x00 = mix(weather_lattice3(i, seed), weather_lattice3(i + vec3(1, 0, 0), seed), u.x);
    let x10 = mix(weather_lattice3(i + vec3(0, 1, 0), seed), weather_lattice3(i + vec3(1, 1, 0), seed), u.x);
    let x01 = mix(weather_lattice3(i + vec3(0, 0, 1), seed), weather_lattice3(i + vec3(1, 0, 1), seed), u.x);
    let x11 = mix(weather_lattice3(i + vec3(0, 1, 1), seed), weather_lattice3(i + vec3(1, 1, 1), seed), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

// The cloud the sky draws: the same density as cloud_opacity thresholded at cover^SKY_COVER_POWER
// with a tighter SKY_CLOUD_SOFT edge, so mid cover leaves open sky between cloud forms. 0 at cover
// 0, 1 everywhere at cover 1. Sky only: receivers, the key light and the IBL use cloud_opacity.
fn sky_cloud_shape(world_xz: vec2<f32>, offset_xz: vec2<f32>, cover: f32) -> f32 {
    let c = clamp(cover, 0.0, 1.0);
    if c <= 0.0 {
        return 0.0;
    }
    let n = cloud_density(world_xz, offset_xz);
    let t = mix(1.0 + SKY_CLOUD_SOFT, -SKY_CLOUD_SOFT, pow(c, SKY_COVER_POWER));
    return smoothstep(t - SKY_CLOUD_SOFT, t + SKY_CLOUD_SOFT, n);
}

// The sky's visible-cloud factor along a view ray of elevation `dir_y`: 0 at and below MIN_RAY_Y
// (where cloud_plane_xz clamps and would streak), easing to 1 at SKY_FADE_HI. Sky only.
fn sky_cloud_fade(dir_y: f32) -> f32 {
    return smoothstep(MIN_RAY_Y, SKY_FADE_HI, dir_y);
}

// 3D gradient noise and jittered cellular distance share the eight corners.
fn bank_noise(p: vec3<f32>) -> vec2<f32> {
    let cell = vec3<i32>(floor(p));
    let f = fract(p);
    let t = f*f*f*(f*(f*6.0-vec3(15.0))+vec3(10.0));
    var g = 0.0;
    var mass = 0.0;
    for (var k = 0u; k < 8u; k++) {
        let corner = vec3(k & 1u, (k >> 1u) & 1u, k >> 2u);
        let delta = f - vec3<f32>(corner);
        let rnd = hash3(bitcast<vec3<u32>>(cell + vec3<i32>(corner))) - vec3(0.5);
        let weight = mix(vec3(1.0)-t, t, vec3<f32>(corner));
        g += weight.x*weight.y*weight.z*dot(delta, rnd * inverseSqrt(max(dot(rnd,rnd), 1.0e-6)));
        // The 0.62 radius plus 0.38 jitter keeps omitted corners outside support.
        let offset = delta - 0.76*rnd.zxy;
        let kernel = max(0.0, 1.0 - dot(offset,offset) / (0.62*0.62));
        mass += kernel * kernel;
    }
    return vec2(g, 0.72 * (mass - 0.228));
}

// Optical depth along a ray of one lobe and its first moment in distance: (tau, tau * t_mean) for
// t in 0..t_hi of origin + dir * t (dir unit) through the ellipsoid `center`, `radii` whose extinction
// is SKY_LOBE_KAPPA * (1 - r^2)^2. Closed form (1 - r^2 = w - a (t - t_m)^2 along the ray), so no
// depth is sampled and the value reaches 0 like w^2.5 as the ray goes tangent. (0, 0) for a miss.
// The support w is warped by gradient and cellular noise (bank_noise) at the ray's closest point,
// taken in the cloud's frame through `anchor`, so the warp rides the clump and not the eye.
fn sky_lobe_tau(origin: vec3<f32>, dir: vec3<f32>, center: vec3<f32>, radii: vec3<f32>, t_hi: f32, anchor: vec2<f32>) -> vec2<f32> {
    let inv = dir / radii;
    let rel = (origin - center) / radii;
    let a = dot(inv, inv);
    if !(a > 0.0) {
        return vec2(0.0);
    }
    let tm = -dot(inv, rel) / a;
    let closest = rel + inv * tm;
    let support = 1.0 - dot(closest, closest);
    if support < -0.44 || tm < -180.0 || tm > t_hi + 180.0 {
        return vec2(0.0);
    }
    let pos = vec3(anchor.x, 0.0, anchor.y) + dir * tm;
    let top = smoothstep(5.0, 42.0, pos.y);
    // Independently rotate the two domains. The warp moves with the bank, not the eye.
    let u = pos / vec3(48.0, 29.0, 48.0);
    let bend = vec3(weather_noise3(u * 0.74, 143u), weather_noise3(u.yzx * 0.74, 701u), weather_noise3(u.zxy * 0.74, 379u)) - vec3(0.5);
    let v = u + 0.94 * bend;
    let broad = bank_noise(vec3(dot(v,vec3(2.0,-2.0,1.0)), dot(v,vec3(1.0,2.0,2.0)), dot(v,vec3(-2.0,-1.0,2.0))) / 3.0);
    let f = (pos + 17.0 * bend.zxy + 9.0 * vec3(broad, broad.x-broad.y)) / 15.0;
    let fine = bank_noise(vec3(dot(f,vec3(2.0,1.0,-2.0)), dot(f,vec3(-2.0,2.0,-1.0)), dot(f,vec3(1.0,2.0,2.0))) / 3.0);
    let billow = dot(broad, vec2(0.85, 0.66)) + dot(fine, vec2(0.35, 0.23));
    let w = support + mix(0.28, 1.0, top) * clamp(billow, -0.46, 0.44);
    if !(w > 0.0) {
        return vec2(0.0);
    }
    let h = sqrt(w / a);
    let u0 = max(-h, -tm);
    let u1 = min(h, t_hi - tm);
    if !(u1 > u0) {
        return vec2(0.0);
    }
    let w2 = w * w;
    let aw = a * w;
    let a2 = a * a;
    let z1 = u1 * (w2 - u1 * u1 * (2.0 / 3.0 * aw - a2 / 5.0 * u1 * u1));
    let z0 = u0 * (w2 - u0 * u0 * (2.0 / 3.0 * aw - a2 / 5.0 * u0 * u0));
    let f1 = u1 * u1 * (0.5 * w2 - u1 * u1 * (0.5 * aw - a2 / 6.0 * u1 * u1));
    let f0 = u0 * u0 * (0.5 * w2 - u0 * u0 * (0.5 * aw - a2 / 6.0 * u0 * u0));
    let tau = max(z1 - z0, 0.0);
    let moment = tm * tau + (f1 - f0);
    return vec2(tau, moment) * SKY_LOBE_KAPPA;
}

// Lobe k of the clump a cell hosts in the cloud field's frame (0 the main body resting on the plane,
// 1..=SKY_LOBE_SATELLITES the smaller ones inside it): (centre, radii). sky.rs `tests::lobe` is its
// CPU twin for the bounds tests.
fn sky_lobe(cell: vec2<i32>, k: u32) -> array<vec3<f32>, 2> {
    let angle = 6.283185307 * weather_lattice(cell, SKY_LOBE_SEED ^ 17u);
    let axis = vec2(cos(angle), sin(angle));
    let cross_axis = vec2(-axis.y, axis.x);
    let scale = mix(0.68, 1.11, weather_lattice(cell, SKY_LOBE_SEED ^ 2u));
    let ry = mix(20.0, 41.0, weather_lattice(cell, SKY_LOBE_SEED ^ 3u));
    let origin = (vec2<f32>(cell) + vec2(0.5) + SKY_LOBE_JITTER * (2.0 * vec2(
        weather_lattice(cell, SKY_LOBE_SEED), weather_lattice(cell, SKY_LOBE_SEED ^ 1u)) - vec2(1.0))) * SKY_LOBE_CELL_M;
    let sx = scale * mix(83.0, 135.0, abs(axis.x));
    let sz = scale * mix(83.0, 135.0, abs(axis.y));
    if k == 0u {
        return array<vec3<f32>, 2>(vec3(origin.x, ry + 7.0, origin.y), vec3(sx, ry, sz));
    }
    let n = 8u * k + 48u;
    let along = select(-1.0, 1.0, k == 1u || k == 4u) * mix(25.0, 125.0, f32(k) / 4.0);
    let across = mix(-52.0, 52.0, weather_lattice(cell, SKY_LOBE_SEED ^ n));
    let p = origin + scale * (along * axis + across * cross_axis);
    let lobe_size = mix(0.48, 0.82, weather_lattice(cell, SKY_LOBE_SEED ^ (n + 3u))) * select(1.0, 0.75, k == 4u);
    let h = ry * mix(0.42, 0.76, weather_lattice(cell, SKY_LOBE_SEED ^ (n + 1u)));
    let y = mix(h + 4.0, min(86.0 - h, ry + 32.0), weather_lattice(cell, SKY_LOBE_SEED ^ (n + 2u)));
    return array<vec3<f32>, 2>(vec3(p.x, y, p.y), vec3(sx * lobe_size, h, sz * lobe_size));
}

// First cell and count along one axis for clumps within one reach of the span lo..hi.
fn sky_lobe_axis(lo: f32, hi: f32) -> vec2<i32> {
    let first = i32(ceil((lo - SKY_LOBE_REACH) / SKY_LOBE_CELL_M - 0.5 - SKY_LOBE_JITTER));
    let last = i32(floor((hi + SKY_LOBE_REACH) / SKY_LOBE_CELL_M - 0.5 + SKY_LOBE_JITTER));
    return vec2(first, max(last - first + 1, 1));
}

// The visible cloud along view ray `dir` from `eye` as bounded overlapping 3D lobes: (optical depth,
// shade), none = (0, 1) for clear cover, a ray that does not climb, an eye at or above the plane, a
// ray at or below the projection clamp and degenerate input. One lobe clump (main body +
// SKY_LOBE_SATELLITES smaller lobes) per SKY_LOBE_CELL_M cell, scaled by sky_cloud_shape at the main
// centre and thinned by a per-cell formation draw; at most SKY_LOBE_MAX_AXIS cells per axis; optical
// depths add (capped at SKY_LOBE_MAX_TAU), each lobe shaded by its own light path.
fn sky_cloud_lobes(eye: vec3<f32>, dir: vec3<f32>, offset_xz: vec2<f32>, cover: f32, light_dir: vec3<f32>) -> vec2<f32> {
    let none = vec2(0.0, 1.0);
    let len = length(dir);
    if !(cover > 0.0) || !(len > 1.0e-6) || !(eye.y < CLOUD_PLANE_Y) {
        return none;
    }
    let d = dir / len;
    if !(d.y > 0.0) {
        return none;
    }
    if sky_cloud_fade(d.y) <= 0.0 {
        return none;
    }
    let c = min(cover, 1.0);
    let base = cloud_plane_xz(eye, d);
    let t_len = SKY_SLAB_H / d.y;
    let start = base - offset_xz;
    let end = start + d.xz * t_len;
    let ax = sky_lobe_axis(min(start.x, end.x), max(start.x, end.x));
    let az = sky_lobe_axis(min(start.y, end.y), max(start.y, end.y));
    let nx = min(ax.y, i32(SKY_LOBE_MAX_AXIS));
    let nz = min(az.y, i32(SKY_LOBE_MAX_AXIS));
    let seg_lo = min(start, end);
    let seg_hi = max(start, end);
    var tau = 0.0;
    var radiance = 0.0;
    for (var iz = 0; iz < nz; iz++) {
        for (var ix = 0; ix < nx; ix++) {
            let cell = vec2(ax.x + ix, az.x + iz);
            let formation = weather_lattice(cell, SKY_LOBE_SEED ^ 127u);
            if formation > mix(0.77, 1.0, smoothstep(0.65, 0.9, c)) { continue; }
            let main = sky_lobe(cell, 0u);
            let centre_xz = main[0].xz;
            let delta = end - start;
            let nearest = start + delta * clamp(dot(centre_xz - start, delta) / max(dot(delta,delta), 1.0e-8), 0.0, 1.0);
            let gap = centre_xz - nearest;
            if dot(gap,gap) > SKY_LOBE_REACH * SKY_LOBE_REACH { continue; }
            let amp = sky_cloud_shape(centre_xz + offset_xz, offset_xz, c);
            if amp <= 0.0 { continue; }
            for (var k = 0u; k <= SKY_LOBE_SATELLITES; k++) {
                let lobe_k = sky_lobe(cell, k);
                let centre = lobe_k[0];
                let radii = lobe_k[1];
                let bound = radii * 1.2;
                if centre.x + bound.x < seg_lo.x || centre.x - bound.x > seg_hi.x
                    || centre.z + bound.z < seg_lo.y || centre.z - bound.z > seg_hi.y {
                    continue;
                }
                let rel = vec3(centre.x - start.x, centre.y, centre.z - start.y);
                let lobe = amp * sky_lobe_tau(vec3(0.0), d, rel, radii, t_len, start);
                if lobe.x <= 1.0e-5 {
                    continue;
                }
                let sample_point = d * (lobe.y / lobe.x);
                let q = (sample_point - rel) / radii;
                let light = light_dir / max(length(light_dir), 0.001);
                let u = light / radii;
                let a_light = max(dot(u,u), 1.0e-8);
                let b_light = dot(q,u);
                let path = max(0.0, sqrt(max(0.0, b_light*b_light + a_light*(1.0-dot(q,q)))) - b_light) / a_light;
                let transmit = exp(-0.039 * path * amp);
                let mu = clamp(dot(d,light), -1.0, 1.0);
                let forward = 0.64 / pow(1.36 - 1.2 * mu, 1.5);
                let ambient = mix(0.66, 0.91, smoothstep(2.0, 74.0, sample_point.y));
                let shade = ambient + transmit * (0.36 + 0.085 * forward) + 0.12 * sqrt(transmit);
                let optical = lobe.x;
                tau += optical;
                radiance += optical * shade;
            }
        }
    }
    if !(tau > 0.0) {
        return none;
    }
    return vec2(min(tau, SKY_LOBE_MAX_TAU), radiance / tau);
}

fn hash3(p: vec3<u32>) -> vec3<f32> {
    var v = p * vec3(1664525u, 1013904223u, 2654435761u) + vec3(1013904223u, 1664525u, 374761393u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v ^= v >> vec3(16u);
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v & vec3(0xffffffu)) / f32(0xffffff);
}

// Where the eye stops seeing the plane from below: the cloud fades out over this many metres under
// it, so a camera rising through the plane does not pop.
const CLOUD_EYE_FADE: f32 = 60.0;

// The overcast veil's optical depth: it fades in from SKY_LOBE_OVERCAST_LO cover.
fn sky_cloud_veil(cover: f32) -> f32 {
    return SKY_SLAB_TAU * smoothstep(SKY_LOBE_OVERCAST_LO, 1.0, min(cover, 1.0));
}

// The share of the cloud seen along a unit ray of elevation `dir_y` from an eye at `eye_y`: the fade at
// the horizon times the fade over the CLOUD_EYE_FADE metres under the plane. 0 for clear cover and for
// an eye at or above the plane.
fn sky_cloud_visible(eye_y: f32, dir_y: f32, cover: f32) -> f32 {
    if !(cover > 0.0) || !(eye_y < CLOUD_PLANE_Y) {
        return 0.0;
    }
    return (1.0 - smoothstep(CLOUD_PLANE_Y - CLOUD_EYE_FADE, CLOUD_PLANE_Y, eye_y)) * sky_cloud_fade(dir_y);
}

// (opacity, shade) of the lobes' (optical depth, shade) with the veil over them, `visible` of it seen.
fn sky_cloud_resolve(lobes: vec2<f32>, veil: f32, visible: f32) -> vec2<f32> {
    let total = lobes.x + veil;
    if !(total > 0.0) {
        return vec2(0.0, 1.0);
    }
    return vec2((1.0 - exp(-total)) * visible, (lobes.x * lobes.y + 0.87 * veil) / total);
}

fn sky_cloud_encode(lobes: vec2<f32>) -> vec4<f32> {
    let o = 1.0 - exp(-lobes.x);
    return vec4(o, o * lobes.y, pow(lobes.x, 0.4), 1.0 + o * o);
}

// The lobes' (optical depth, shade) back from a filtered texel.
fn sky_cloud_decode(t: vec4<f32>) -> vec2<f32> {
    return vec2(t.z * t.z * sqrt(t.z), t.y / max(t.x, 1.0e-5));
}

// The standard deviation of the lobes' opacity over the footprint `t` was filtered from.
fn sky_cloud_spread(t: vec4<f32>) -> f32 {
    return sqrt(max(t.w - 1.0 - t.x * t.x, 0.0));
}

// The direction toward the light that shades the clouds: the sun while it is up, the moon after, a
// blend through the sun's horizon ramp (sun.w). Zero when neither is up, which leaves the clouds
// unshaded.
fn sky_cloud_light(sun: vec4<f32>, moon: vec4<f32>) -> vec3<f32> {
    var l = vec3(0.0);
    if sun.w > 0.0 {
        l += normalize(sun.xyz) * sun.w;
    }
    if moon.w > 0.0 {
        l += normalize(moon.xyz) * (1.0 - sun.w);
    }
    return l;
}
