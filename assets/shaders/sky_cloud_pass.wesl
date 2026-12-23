// The sky's cloud lobes at a quarter of the view's width and height, into the target the sky layer
// upsamples (crates/hex-render/src/sky_cloud_pass.rs, assets/shaders/sky.wesl `cloud_at`).
//
// The view's projection carries the temporal jitter in its third column only, so a ray built from the
// diagonal is the unjittered one and the target holds still while the jitter moves.
import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput;
import bevy_render::view::View;
import hex_render::sky_cloud::{Sky, sky_cloud_encode, sky_cloud_light, sky_cloud_lobes};

@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var<uniform> sky: Sky;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let ndc = vec2(in.uv.x * 2.0 - 1.0, 1.0 - in.uv.y * 2.0);
    let ray = vec3(ndc.x / view.clip_from_view[0][0], ndc.y / view.clip_from_view[1][1], -1.0);
    let d = normalize((view.world_from_view * vec4(ray, 0.0)).xyz);
    let light = sky_cloud_light(sky.sun, sky.moon);
    return sky_cloud_encode(sky_cloud_lobes(view.world_position, d, sky.cloud.xy, sky.cloud.z, light));
}
