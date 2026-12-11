// The sky layer (crates/hex-render/src/sky.rs): sun disc, moon disc and stars from the
// time-of-day atmosphere, added onto the background behind the world. No sampled texture (the
// view's bindings only: WebGPU's 16 per stage), the stars are hashed points on a cube grid.
//
// The mesh is a cube around the origin whose positions are read as view directions. Projected
// with w = 0 under Bevy's infinite reverse-Z perspective every fragment lands at depth 0 (infinitely
// far), so the pipeline's GreaterEqual test passes only where no geometry wrote depth.
// Outputs skip the view exposure (unlike Bevy's skybox), so the discs and stars keep one brightness
// as exposure follows the day, and alpha is 0, so the premultiplied blend adds them.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_view_bindings as vb,
};

struct Sky {
    // xyz unit direction toward the sun, w its visibility (0 below the horizon or while walking).
    sun: vec4<f32>,
    sun_color: vec4<f32>,
    moon: vec4<f32>,
    // rgb the moon's linear colour, a its visibility.
    moon_color: vec4<f32>,
    star: f32,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sky: Sky;

// Angular radii (cosines): stylised larger than the real 0.27 degrees so they read at game scale.
const SUN_COS: f32 = 0.99985; // ~1.0 degree
const MOON_COS: f32 = 0.99970; // ~1.4 degrees
const STAR_CELLS: f32 = 180.0;
// Share of cells holding a star: about 2,500 over the upper hemisphere.
const STAR_FILL: f32 = 0.03;

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) dir: vec3<f32>,
}

@vertex
fn vertex(v: Vertex) -> Out {
    let u = decompress_vertex(v, v.instance_index);
    var out: Out;
    out.dir = u.position;
    out.clip = vb::view.clip_from_world * vec4(u.position, 0.0);
    return out;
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

// One star per cube-face cell at most: the face coordinates of `d` pick a cell, its hash places a
// point in it, decides whether it is lit and how bright and warm. `px` is one pixel in cell units,
// so a star is a soft dot at any resolution.
fn stars(d: vec3<f32>, px: f32) -> vec3<f32> {
    let a = abs(d);
    var face: u32;
    var uv: vec2<f32>;
    if (a.x >= a.y && a.x >= a.z) {
        face = select(0u, 1u, d.x < 0.0);
        uv = d.yz / a.x;
    } else if (a.y >= a.z) {
        face = select(2u, 3u, d.y < 0.0);
        uv = d.xz / a.y;
    } else {
        face = select(4u, 5u, d.z < 0.0);
        uv = d.xy / a.z;
    }
    let g = (uv * 0.5 + 0.5) * STAR_CELLS;
    let cell = floor(g);
    let h = hash3(vec3<u32>(vec2<u32>(cell + 4096.0), face));
    if (h.x > STAR_FILL) {
        return vec3(0.0);
    }
    let centre = cell + 0.15 + 0.7 * h.yz;
    let r = length(g - centre) / max(px, 1e-5);
    // Most stars are faint and small, a few bright.
    let mag = pow(h.x / STAR_FILL, 3.0);
    let size = mix(0.7, 1.6, mag);
    let core = exp(-r * r / (size * size));
    let bright = mix(0.05, 0.9, mag);
    let warm = fract(h.y * 7.31);
    let tint = mix(vec3(0.72, 0.82, 1.0), vec3(1.0, 0.86, 0.7), warm * warm);
    return tint * core * bright;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    let d = normalize(in.dir);
    // Derivatives only in uniform control flow (WGSL): one pixel's angle in star-cell units.
    let px = length(fwidth(d)) * STAR_CELLS * 0.5;
    let horizon = smoothstep(-0.01, 0.03, d.y);
    var c = vec3(0.0);

    // The moon disc hides the stars behind it (sky.moon.w > 0 only while it is up).
    var moon_cover = 0.0;
    if (sky.moon.w > 0.0) {
        let rm = sqrt(max(1.0 - dot(d, normalize(sky.moon.xyz)), 0.0) / (1.0 - MOON_COS));
        moon_cover = 1.0 - smoothstep(0.88, 1.0, rm);
    }

    if (sky.star > 0.0) {
        c += stars(d, px) * sky.star * smoothstep(0.0, 0.2, d.y) * (1.0 - moon_cover);
    }

    if (sky.moon.w > 0.0) {
        let m = normalize(sky.moon.xyz);
        let cm = dot(d, m);
        let r = sqrt(max(1.0 - cm, 0.0) / (1.0 - MOON_COS));
        let disc = 1.0 - smoothstep(0.88, 1.0, r);
        let limb = mix(0.78, 1.0, sqrt(max(1.0 - r * r, 0.0)));
        // Maria: two soft darker patches in disc coordinates, from a frame on the moon direction.
        let t = normalize(cross(m, vec3(0.0, 1.0, 0.0)) + vec3(1e-4, 0.0, 0.0));
        let b = cross(t, m);
        let q = vec2(dot(d - m, t), dot(d - m, b)) / sqrt(2.0 * (1.0 - MOON_COS));
        let maria = 1.0 - 0.22 * exp(-dot(q - vec2(-0.25, 0.2), q - vec2(-0.25, 0.2)) * 9.0)
            - 0.16 * exp(-dot(q - vec2(0.3, -0.15), q - vec2(0.3, -0.15)) * 14.0);
        let glow = 0.06 * exp(-max(1.0 - cm, 0.0) / (1.0 - MOON_COS) * 0.05);
        c += sky.moon_color.rgb * (disc * limb * maria * 0.85 + glow) * sky.moon.w * sky.moon_color.a;
    }

    if (sky.sun.w > 0.0) {
        let cs = dot(d, normalize(sky.sun.xyz));
        let r = sqrt(max(1.0 - cs, 0.0) / (1.0 - SUN_COS));
        let disc = 1.0 - smoothstep(0.9, 1.0, r);
        let glow = 0.35 * exp(-r * 0.35) + 0.08 * exp(-r * 0.05);
        c += sky.sun_color.rgb * (disc * 12.0 + glow) * sky.sun.w;
    }

    return vec4(c * horizon, 0.0);
}
