// `hex_render::kit_arrays`: a shared scatter group's texture arrays (crates/hex-render/src/kit_arrays.rs,
// docs/perf/shared-scatter/). Each channel's member maps are layers of one texture_2d_array, and
// `layers[member]` gives a member's layer per channel (albedo, ORM, normal, masks). The member is
// the high 16 bits of the flat `instance_index` varying (kit_instances::kit_flat_tag). Every sample
// is the 2D sample StandardMaterial makes, on the member's layer, so the texels and filtering match.

struct KitLayerTable {
    layers: array<vec4<u32>, 16>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(110) var albedo_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var albedo_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(112) var orm_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var orm_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(114) var normal_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(115) var normal_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(116) var masks_array: texture_2d_array<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(117) var masks_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(118) var<uniform> table: KitLayerTable;

/// The member of a fragment, from its flat `instance_index` varying.
fn member(instance_index: u32) -> u32 {
    return instance_index >> 16u;
}

fn albedo(uv: vec2<f32>, m: u32, bias: f32) -> vec4<f32> {
    return textureSampleBias(albedo_array, albedo_sampler, uv, table.layers[m].x, bias);
}

fn orm(uv: vec2<f32>, m: u32, bias: f32) -> vec4<f32> {
    return textureSampleBias(orm_array, orm_sampler, uv, table.layers[m].y, bias);
}

fn normal(uv: vec2<f32>, m: u32, bias: f32) -> vec4<f32> {
    return textureSampleBias(normal_array, normal_sampler, uv, table.layers[m].z, bias);
}

fn masks(uv: vec2<f32>, m: u32) -> vec4<f32> {
    return textureSample(masks_array, masks_sampler, uv, table.layers[m].w);
}
