// Mixes two environment keyframe cubemaps into the camera's blend target, one mip level per
// dispatch (`env_blend.rs`). Each map is bound as a 6-layer 2D array view of that one mip.

@group(0) @binding(0) var from_map: texture_2d_array<f32>;
@group(0) @binding(1) var to_map: texture_2d_array<f32>;
@group(0) @binding(2) var target_map: texture_storage_2d_array<rgba16float, write>;
// x: weight of `from_map`, y: weight of `to_map`.
@group(0) @binding(3) var<uniform> weights: vec4<f32>;

@compute @workgroup_size(8, 8, 1)
fn blend(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(target_map);
    if (id.x >= size.x || id.y >= size.y || id.z >= 6u) {
        return;
    }
    let p = vec2<i32>(id.xy);
    let layer = i32(id.z);
    let a = textureLoad(from_map, p, layer, 0);
    let b = textureLoad(to_map, p, layer, 0);
    textureStore(target_map, p, layer, a * weights.x + b * weights.y);
}
