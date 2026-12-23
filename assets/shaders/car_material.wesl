// Car kit pieces (crates/hex-render/src/car_material.rs). StandardMaterial + CarExt (bindings 100-102).
// Runtime recolour (PRD §6): COLOR_0.a marks the paintable surfaces (1 on paint, 0 on glass, tyres,
// lights and trim) and COLOR_0.rgb is each surface's own colour, which StandardMaterial has already
// multiplied into the base colour. Where the mask is set the instance's paint colour is multiplied
// in: it arrives as the per-entity MeshTag (sRGB8 packed 0xBBGGRR), which lives in the mesh uniform,
// so every car of one type and LOD stays in one instanced batch whatever its colour. `masks` (raw
// UV0) carries the §9.4 hooks as in kit_material.wesl: R snow, G wetness, B night emissive (head and
// tail lights), A baked AO; a slot without masks takes hex_render::hooks' uniform default. The
// extension adds one sampled texture, the same as the kit material. A car fading out over a lowered
// cap (PRD §7.2) carries its transparency in the tag's top byte and draws with a blended copy of
// its slot material.
import bevy_pbr::render::{
    mesh_functions,
    pbr_bindings,
    pbr_types,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
};
import hex_render::hooks;
@if(ENVIRONMENT_MAP)
import bevy_pbr::light_probe::environment_map::radiance_sample_direction;
@if(ENVIRONMENT_MAP)
import bevy_pbr::render::mesh_view_bindings as view_bindings;
@if(ENVIRONMENT_MAP)
import bevy_pbr::render::pbr_lighting::perceptualRoughnessToRoughness;
@if(ENVIRONMENT_MAP)
import bevy_render::maths::quat_rotate;

@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct CarParams {
    snow: f32,
    wetness: f32,
    night: f32,
    car_flags: u32,
}

const CAR_FLAG_MASKS: u32 = 1u;

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> car: CarParams;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var car_masks_texture: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var car_masks_sampler: sampler;

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3(2.4));
    return select(hi, lo, c <= vec3(0.04045));
}

// The reflection maps carry a baked sun up to a thousand times the sky, blurred into a few bright
// texels, which on glossy paint show as white squares. The directional light already draws the sun's
// highlight, so where a reflection is brighter than the sky (map units: the noon sky is about 0.3 and
// its sun 300 at the paint's level) it is held to the darkest of the sky round it. An evenly bright
// sky, such as the night map's 1.4, stays as it is.
const REFLECTION_SKY: f32 = 0.5;
const REFLECTION_TAPS: i32 = 8;
// How far round (tangent of the angle) to look: past the sun's blur at the paint's level.
const REFLECTION_REACH: f32 = 0.36;

@if(ENVIRONMENT_MAP)
fn reflection_luminance(dir: vec3<f32>, level: f32) -> f32 {
    @if(MULTIPLE_LIGHT_PROBES_IN_ARRAY)
    let c = textureSampleLevel(
        view_bindings::specular_environment_maps[max(view_bindings::light_probes.view_cubemap_index, 0)],
        view_bindings::environment_map_sampler, dir, level).rgb;
    @else
    let c = textureSampleLevel(view_bindings::specular_environment_map,
        view_bindings::environment_map_sampler, dir, level).rgb;
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

/// The share of the environment's reflection kept at this fragment: 1 but at and round the sun.
@if(ENVIRONMENT_MAP)
fn sunless_share(N: vec3<f32>, V: vec3<f32>, perceptual_roughness: f32) -> f32 {
    let top = f32(view_bindings::light_probes.smallest_specular_mip_level_for_view);
    let level = perceptual_roughness * top;
    let roughness = perceptualRoughnessToRoughness(perceptual_roughness);
    var dir = radiance_sample_direction(N, reflect(-V, N), roughness);
    dir = quat_rotate(view_bindings::light_probes.view_rotation, dir);
    dir.z = -dir.z;
    dir = normalize(dir);
    let here = reflection_luminance(dir, level);
    let side = normalize(cross(dir, select(vec3(0.0, 1.0, 0.0), vec3(1.0, 0.0, 0.0), abs(dir.y) > 0.9)));
    let up = cross(side, dir);
    var sky = here;
    for (var i = 0; i < REFLECTION_TAPS; i++) {
        let a = 6.2831853 * (f32(i) + 0.5) / f32(REFLECTION_TAPS);
        let r = REFLECTION_REACH * select(1.0, 0.5, (i & 1) == 1);
        let tap = dir + r * (cos(a) * side + sin(a) * up);
        sky = min(sky, reflection_luminance(tap, level));
    }
    let bright = smoothstep(REFLECTION_SKY, 2.0 * REFLECTION_SKY, here);
    let share = mix(1.0, sky / max(here, 1e-4), bright);
    return select(1.0, share, view_bindings::light_probes.view_cubemap_index >= 0);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    // The tag's top byte is a fading car's transparency (crates/hex-play/src/cars.rs fade_tag): its
    // blended material draws at that alpha; the opaque material ignores alpha.
    let tag = unpack4x8unorm(mesh_functions::get_tag(in.instance_index));
    @if(VERTEX_COLORS) {
        let paint = srgb_to_linear(tag.rgb);
        let base = pbr_input.material.base_color.rgb;
        pbr_input.material.base_color = vec4(mix(base, base * paint, in.color.a), 1.0);
    }
    pbr_input.material.base_color.a = 1.0 - tag.a;

    @if(VERTEX_UVS_A) {
    if ((car.car_flags & CAR_FLAG_MASKS) != 0u) {
        let m = textureSample(car_masks_texture, car_masks_sampler, in.uv);
        pbr_input.diffuse_occlusion *= m.a;
        let cover = m.r * car.snow * smoothstep(0.55, 0.85, pbr_input.N.y);
        let c0 = mix(pbr_input.material.base_color.rgb, vec3(0.90, 0.92, 0.95), cover);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.55, cover);
        let wet = m.g * car.wetness * (1.0 - cover);
        pbr_input.material.base_color = vec4(c0 * mix(1.0, 0.55, wet), pbr_input.material.base_color.a);
        pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, 0.12, wet);
        pbr_input.material.emissive = vec4(pbr_input.material.emissive.rgb + c0 * m.b * car.night * 4.0, pbr_input.material.emissive.a);
    }
    }
    if ((car.car_flags & CAR_FLAG_MASKS) == 0u && hooks::any_on(car.snow, car.wetness, car.night)) {
        pbr_input = hooks::surface(pbr_input, hooks::NO_MASKS, car.snow, car.wetness, car.night);
    }

    pbr_input.material.base_color = alpha_discard(pbr_input.material.flags, pbr_input.material.alpha_cutoff, pbr_input.material.base_color);
    var out: FragmentOutput;
@if(PREPASS_PIPELINE) {
    out = deferred_output(in, pbr_input);
} @else {
    @if(ENVIRONMENT_MAP) {
        pbr_input.specular_occlusion *=
            sunless_share(pbr_input.N, pbr_input.V, pbr_input.material.perceptual_roughness);
    }
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
}
    return out;
}
