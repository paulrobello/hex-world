//! The environment keyframe blend (P5 day/night): a compute pass that mixes two baked keyframe
//! cubemap pairs into one target pair, which the camera's `EnvironmentMapLight` binds in place of
//! a single keyframe (`sky::blend_env_keyframes` decides the pair and the weights). It mixes a
//! third map the same way: the walker's sky, each keyframe's specular mip 0 with its baked sun
//! taken out (`sky::sky_map`), which only a walking camera's `Skybox` binds.
//!
//! Bevy 0.20.1 blends reflection probes only where binding arrays exist
//! (`MULTIPLE_LIGHT_PROBES_IN_ARRAY`, off on WebGPU), so the mix is done here. It adds no binding
//! to any draw pipeline: the camera still binds one diffuse and one specular map. The pass itself
//! uses 2 sampled textures and 1 storage texture in the compute stage. It runs only when the job
//! changes (the hour moved, or a keyframe pair finished loading).
use std::{
    num::NonZeroU64,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use bevy::{
    asset::{embedded_asset, load_embedded_asset},
    core_pipeline::schedule::camera_driver,
    image::Image,
    prelude::*,
    render::{
        Extract, ExtractSchedule, RenderApp, RenderStartup,
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            BufferInitDescriptor, BufferUsages, CachedComputePipelineId, ComputePassDescriptor,
            ComputePipelineDescriptor, Extent3d, PipelineCache, ShaderStages, StorageTextureAccess,
            Texture, TextureFormat, TextureSampleType, TextureUsages, TextureView,
            TextureViewDescriptor, TextureViewDimension,
            binding_types::{texture_2d_array, texture_storage_2d_array, uniform_buffer_sized},
        },
        renderer::{RenderContext, RenderGraph},
        texture::GpuImage,
    },
};

/// The blend target's format: the keyframes' (RGBA16F), which WebGPU can also write as storage.
pub const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
const WORKGROUP: u32 = 8;

/// The maps a blend mixes: diffuse, specular and the walker's sun-stripped sky.
pub const MAPS: usize = 3;

/// One blend: the `[diffuse, specular, sky]` maps of the two keyframes and of the target, and the
/// weights of `from` and `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvBlendJob {
    pub from: [AssetId<Image>; MAPS],
    pub to: [AssetId<Image>; MAPS],
    pub target: [AssetId<Image>; MAPS],
    pub weights: [f32; 2],
}

/// The job the main world wants, and whether the render world has written the target yet: the
/// camera moves onto the target only after the first write, so it never samples an unwritten map.
#[derive(Resource, Clone, Default)]
pub struct EnvBlend {
    pub job: Option<EnvBlendJob>,
    written: Arc<AtomicBool>,
}

impl EnvBlend {
    pub fn written(&self) -> bool {
        self.written.load(Ordering::Acquire)
    }
}

/// A blend target shaped like the keyframe map `src` (size, mips, cube view and sampler), with no
/// data: the pass writes every texel of every mip.
pub fn target_like(src: &Image) -> Image {
    let mut img = Image::new_uninit(
        src.texture_descriptor.size,
        src.texture_descriptor.dimension,
        FORMAT,
        default(),
    );
    img.texture_descriptor.mip_level_count = src.texture_descriptor.mip_level_count;
    img.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING;
    img.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    img.sampler = src.sampler.clone();
    img
}

/// The workgroups that cover mip `mip` of a `size` cubemap, all six faces.
pub fn workgroups(size: Extent3d, mip: u32) -> [u32; 3] {
    let w = (size.width >> mip).max(1);
    let h = (size.height >> mip).max(1);
    [w.div_ceil(WORKGROUP), h.div_ceil(WORKGROUP), 6]
}

pub struct EnvBlendPlugin;

impl Plugin for EnvBlendPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnvBlend>();
        if app.get_sub_app(RenderApp).is_none() {
            return;
        }
        embedded_asset!(app, "env_blend.wgsl");
        app.sub_app_mut(RenderApp)
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(ExtractSchedule, extract_env_blend)
            .add_systems(RenderGraph, dispatch_env_blend.before(camera_driver));
    }
}

#[derive(Resource)]
struct EnvBlendPipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedComputePipelineId,
}

fn init_pipeline(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    pipeline_cache: Res<PipelineCache>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "env_blend",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_storage_2d_array(FORMAT, StorageTextureAccess::WriteOnly),
                uniform_buffer_sized(false, NonZeroU64::new(16)),
            ),
        ),
    );
    let shader = load_embedded_asset!(asset_server.as_ref(), "env_blend.wgsl");
    let id = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("env_blend".into()),
        layout: vec![layout.clone()],
        shader,
        entry_point: Some("blend".into()),
        ..default()
    });
    commands.insert_resource(EnvBlendPipeline { layout, id });
}

fn extract_env_blend(mut commands: Commands, main: Extract<Res<EnvBlend>>) {
    commands.insert_resource((*main).clone());
}

fn mip_view(t: &Texture, mip: u32) -> TextureView {
    t.create_view(&TextureViewDescriptor {
        label: Some("env_blend_mip"),
        dimension: Some(TextureViewDimension::D2Array),
        base_mip_level: mip,
        mip_level_count: Some(1),
        ..default()
    })
}

/// Writes the target for a job it has not written yet. A job whose images or pipeline are not
/// ready is retried next frame.
fn dispatch_env_blend(
    mut ctx: RenderContext,
    blend: Option<Res<EnvBlend>>,
    pipeline: Option<Res<EnvBlendPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    images: Res<RenderAssets<GpuImage>>,
    mut done: Local<Option<EnvBlendJob>>,
) {
    let (Some(blend), Some(pipeline)) = (blend, pipeline) else {
        return;
    };
    let Some(job) = blend.job else {
        return;
    };
    if *done == Some(job) {
        return;
    }
    let Some(compute) = pipeline_cache.get_compute_pipeline(pipeline.id) else {
        return;
    };
    let mut maps = vec![];
    for i in 0..MAPS {
        let (Some(from), Some(to), Some(out)) = (
            images.get(job.from[i]),
            images.get(job.to[i]),
            images.get(job.target[i]),
        ) else {
            return;
        };
        let (f, t, o) = (
            &from.texture_descriptor,
            &to.texture_descriptor,
            &out.texture_descriptor,
        );
        if f.size != o.size
            || t.size != o.size
            || f.mip_level_count < o.mip_level_count
            || t.mip_level_count < o.mip_level_count
        {
            return;
        }
        maps.push((from, to, out));
    }
    let device = ctx.render_device().clone();
    let weights = device.create_buffer_with_data(&BufferInitDescriptor {
        label: Some("env_blend_weights"),
        contents: bytemuck::cast_slice(&[job.weights[0], job.weights[1], 0.0, 0.0]),
        usage: BufferUsages::UNIFORM,
    });
    let layout = pipeline_cache.get_bind_group_layout(&pipeline.layout);
    let mut groups = vec![];
    for (from, to, out) in maps {
        for mip in 0..out.texture_descriptor.mip_level_count {
            let group = device.create_bind_group(
                "env_blend",
                &layout,
                &BindGroupEntries::sequential((
                    &mip_view(&from.texture, mip),
                    &mip_view(&to.texture, mip),
                    &mip_view(&out.texture, mip),
                    weights.as_entire_binding(),
                )),
            );
            groups.push((group, workgroups(out.texture_descriptor.size, mip)));
        }
    }
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("env_blend"),
            ..default()
        });
    pass.set_pipeline(compute);
    for (group, [x, y, z]) in &groups {
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(*x, *y, *z);
    }
    drop(pass);
    *done = Some(job);
    blend.written.store(true, Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workgroups_cover_every_mip_down_to_one_texel() {
        let size = Extent3d {
            width: 256,
            height: 256,
            depth_or_array_layers: 6,
        };
        assert_eq!(workgroups(size, 0), [32, 32, 6]);
        assert_eq!(workgroups(size, 5), [1, 1, 6]);
        assert_eq!(workgroups(size, 8), [1, 1, 6]);
    }

    #[test]
    fn a_target_copies_the_keyframe_shape_with_no_data() {
        let mut src = Image::new_uninit(
            Extent3d {
                width: 256,
                height: 256,
                depth_or_array_layers: 6,
            },
            bevy::render::render_resource::TextureDimension::D2,
            FORMAT,
            default(),
        );
        src.texture_descriptor.mip_level_count = 9;
        let t = target_like(&src);
        assert!(t.data.is_none());
        assert_eq!(t.texture_descriptor.size, src.texture_descriptor.size);
        assert_eq!(t.texture_descriptor.mip_level_count, 9);
        assert!(
            t.texture_descriptor
                .usage
                .contains(TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING)
        );
        assert_eq!(
            t.texture_view_descriptor.and_then(|d| d.dimension),
            Some(TextureViewDimension::Cube)
        );
    }

    #[test]
    fn the_shader_parses_and_validates() {
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(include_str!("env_blend.wgsl")).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        assert!(module.entry_points.iter().any(|e| e.name == "blend"));
    }
}
