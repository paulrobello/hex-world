// The sky layer (crates/hex-render/src/sky.rs): sun disc, moon disc and stars from the
// time-of-day atmosphere, drawn onto the background behind the world. One sampled texture, the
// cloud pass's target, beside the view's (WebGPU allows 16 per stage). The stars are hashed points on
// a cube grid.
//
// The mesh is a cube around the origin whose positions are read as view directions. Projected
// with w = 0 under Bevy's infinite reverse-Z perspective every fragment lands at depth 0 (infinitely
// far), so the pipeline's GreaterEqual test passes only where no geometry wrote depth.
// Outputs skip the view exposure (unlike Bevy's skybox), so the discs and stars keep one brightness
// as exposure follows the day, and alpha is 0 (without clouds), so the premultiplied blend adds them.
//
// Clouds (sky.cloud.z > 0): the approved warped hybrid (owner 2026-12-12), bounded clumps of
// overlapping 3D ellipsoid lobes standing on the one shared cloud plane (`sky_cloud_lobes`). Each
// lobe's optical depth along the view ray is a closed-form integral whose support is warped by
// gradient and cellular noise in the cloud's own frame, so no depth is marched. The clump footprint
// is the sky's remap of the shared density (`sky_cloud_shape`), so the sky shows the field the key
// light and the ground receivers (crates/hex-render/src/weather.wesl) sample. Shading scales
// radiance only, so the opacity alone occludes the discs. It is composited over the background with
// the premultiplied blend (rgb = discs and stars attenuated by the cloud + the cloud's radiance,
// alpha = its opacity). Only rays that climb toward the plane sample it, from the eye's own
// position, with the same projection the key light and the receivers use. The cloud's radiance is
// in the sky's units, so unlike the discs it takes the view exposure as Bevy's skybox does. At
// cover 0 the output is the unclouded value exactly.
//
// The lobes are drawn by a pass at a quarter of the view's width and height
// (assets/shaders/sky_cloud_pass.wesl, crates/hex-render/src/sky_cloud_pass.rs), and `cloud_at` upsamples
// its target. Nothing in the scene guides that upsample (the clouds are behind all depth), so it is
// guided by the target itself: where the opacity varies within the filter's footprint, an edge the
// texels cannot place, the pixel evaluates its own lobes, blended in over a range so no pixel
// switches between frames.
//
// With sky.cloud.w > 0 a cloud-free procedural gradient replaces that share of the skybox on
// background pixels, so the baked clouds do not show behind the lobes. The share is the noon map's,
// so dusk and night keep their baked skies. The discs and stars stay, drawn over the replaced
// background.
import bevy_pbr::render::{
    forward_io::{Vertex, decompress_vertex},
    mesh_view_bindings as vb,
};
import hex_render::sky_cloud::{
    Sky, hash3, sky_cloud_decode, sky_cloud_light, sky_cloud_lobes, sky_cloud_resolve, sky_cloud_spread,
    sky_cloud_veil, sky_cloud_visible,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sky: Sky;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var cloud_target: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var cloud_sampler: sampler;

// The opacity spread (standard deviation over the footprint) at which a pixel starts to evaluate its
// own lobes, and at which it shows nothing else.
const CLOUD_EDGE_LO: f32 = 0.08;
const CLOUD_EDGE_HI: f32 = 0.16;

// Angular radii (cosines): stylised larger than the real 0.27 degrees so they read at game scale.
const SUN_COS: f32 = 0.99985; // ~1.0 degree
const MOON_COS: f32 = 0.99970; // ~1.4 degrees
const STAR_CELLS: f32 = 180.0;
// Share of cells holding a star: about 2,500 over the upper hemisphere.
const STAR_FILL: f32 = 0.03;

// The cloud-free background along `d`: horizon to zenith gradient, in the sky's units before the
// exposure.
fn sky_background(d: vec3<f32>) -> vec3<f32> {
    let t = pow(clamp(d.y, 0.0, 1.0), 0.45);
    return mix(sky.bg_horizon.rgb, sky.bg_zenith.rgb, t);
}

// The cloud along the unit ray `d` from the eye as (opacity, shade), from the cloud pass's target. The
// target is drawn without the view's temporal jitter, so the ray finds its texel through the unjittered
// projection. A target the pass has not drawn yet (its pipeline still compiling, the first frame of a
// new size) leaves every pixel to its own lobes.
fn cloud_at(d: vec3<f32>) -> vec2<f32> {
    let eye = vb::view.world_position;
    let visible = sky_cloud_visible(eye.y, d.y, sky.cloud.z);
    if !(visible > 0.0) {
        return vec2(0.0, 1.0);
    }
    let veil = sky_cloud_veil(sky.cloud.z);
    let clip = vb::view.unjittered_clip_from_world * vec4(d, 0.0);
    let uv = vec2(0.5, -0.5) * clip.xy / clip.w + vec2(0.5);
    let h = 0.5 / vec2<f32>(textureDimensions(cloud_target));
    // Four bilinear fetches half a texel out: a footprint two texels wide, smooth as it slides.
    let around = 0.25 * (textureSampleLevel(cloud_target, cloud_sampler, uv + h, 0.0)
        + textureSampleLevel(cloud_target, cloud_sampler, uv - h, 0.0)
        + textureSampleLevel(cloud_target, cloud_sampler, uv + vec2(h.x, -h.y), 0.0)
        + textureSampleLevel(cloud_target, cloud_sampler, uv + vec2(-h.x, h.y), 0.0));
    var cloud = vec2(0.0, 1.0);
    var own = 1.0;
    if around.w > 0.5 {
        let t = textureSampleLevel(cloud_target, cloud_sampler, uv, 0.0);
        cloud = sky_cloud_resolve(sky_cloud_decode(t), veil, visible);
        own = smoothstep(CLOUD_EDGE_LO, CLOUD_EDGE_HI, sky_cloud_spread(around) * visible * exp(-veil));
    }
    if own > 0.0 {
        let light = sky_cloud_light(sky.sun, sky.moon);
        let e = sky_cloud_resolve(sky_cloud_lobes(eye, d, sky.cloud.xy, sky.cloud.z, light), veil, visible);
        let o = mix(cloud.x, e.x, own);
        cloud = vec2(o, mix(cloud.x * cloud.y, e.x * e.y, own) / max(o, 1.0e-5));
    }
    return cloud;
}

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

    if !(sky.cloud.z > 0.0) {
        return vec4(c * horizon, 0.0);
    }
    let view = cloud_at(d);
    let cloud = view.x;
    let lit = sky.cloud_color.rgb * vb::view.exposure * view.y;
    let k = cloud * horizon;
    var rgb = (c * (1.0 - cloud) + lit * cloud) * horizon;
    var alpha = k;
    if sky.cloud.w > 0.0 {
        let ba = sky.cloud.w * horizon;
        rgb += (1.0 - k) * ba * sky_background(d) * vb::view.exposure;
        alpha = 1.0 - (1.0 - k) * (1.0 - ba);
    }
    return vec4(rgb, alpha);
}
