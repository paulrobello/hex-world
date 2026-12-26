//! The sky's cloud lobes drawn at a quarter of the view's width and height into their own target
//! (`assets/shaders/sky_cloud_pass.wesl`), which the sky layer upsamples (`sky.wesl` `cloud_at`).
//! The lobes are the storm's frame cost (owner SBQ3 O1, 2026-12-22), and all but their edges are
//! smooth over a texel of that target.
//!
//! The pass runs only while the sky layer shows cloud cover: a clear sky draws nothing here and
//! keeps the target at one texel. An undrawn target reads 0, which the sky takes as "evaluate the
//! lobes yourself", so no frame is without its clouds while the pipeline compiles or the target is
//! new. On the frame a view changes size the sky may still hold the previous target, and shows the
//! clouds of the frame before.
use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::{
        FullscreenShader,
        core_3d::main_transparent_pass_3d,
        schedule::{Core3d, Core3dSystems},
    },
    image::ImageSampler,
    pbr::{EARLY_SHADOW_PASS, main_transmissive_pass_3d, per_view_shadow_pass, shared_shadow_pass},
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries,
            CachedRenderPipelineId, ColorTargetState, ColorWrites, Extent3d, FragmentState, LoadOp,
            Operations, PipelineCache, RenderPassColorAttachment, RenderPassDescriptor,
            RenderPipelineDescriptor, ShaderStages, StoreOp, TextureDimension, TextureFormat,
            TextureUsages, UniformBuffer, binding_types::uniform_buffer,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::GpuImage,
        view::{ExtractedView, ViewUniform, ViewUniformOffset, ViewUniforms},
    },
};

use crate::{
    post::GameCamera,
    sky::{SkyParams, sync_sky_layer},
};

pub const SHADER: &str = "shaders/sky_cloud_pass.wesl";
const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// The view's width and height over the target's.
const DIVISOR: u32 = 4;

/// The pass's target and what it draws this frame.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct SkyClouds {
    /// The target the sky material samples.
    pub target: Handle<Image>,
    /// The sky layer's uniform, and whether the layer shows clouds (`sync_sky_layer` writes both).
    pub params: SkyParams,
    pub shown: bool,
    /// Bumped with each new target size: the sky material rebinds the target on the next frame.
    pub generation: u32,
    /// The game camera the pass draws for, `None` while it has nothing to draw.
    view: Option<Entity>,
}

/// The pass's place in the `Core3d` schedule: the GPU timing marker before the transparent pass goes
/// ahead of it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SkyCloudPass;

pub struct SkyCloudPassPlugin;

impl Plugin for SkyCloudPassPlugin {
    fn build(&self, app: &mut App) {
        let target = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(target_image());
        // `size_target` follows the sky layer, so the layer rebinds a new target one frame after it is
        // sized. The material and the image are prepared in no fixed order within a frame: a rebind in
        // the same frame could keep the old texture for good.
        app.insert_resource(SkyClouds {
            target,
            ..default()
        })
        .add_plugins(ExtractResourcePlugin::<SkyClouds>::default())
        .add_systems(Update, size_target.after(sync_sky_layer));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, prepare_uniform.in_set(RenderSystems::Prepare))
            // Bevy 0.20.1 leaves its light clustering (`cluster_on_gpu`, private, in `Prepass`)
            // unordered against the early shadow passes, so adding any system to `Core3d` can move it.
            // Ahead of the shadows it cost about 1 ms a frame on an M6, clouds or not.
            .configure_sets(
                Core3d,
                Core3dSystems::Prepass
                    .after(shared_shadow_pass::<EARLY_SHADOW_PASS>)
                    .after(per_view_shadow_pass::<EARLY_SHADOW_PASS>),
            )
            .add_systems(
                Core3d,
                draw_clouds
                    .in_set(Core3dSystems::MainPass)
                    .in_set(SkyCloudPass)
                    .after(main_transmissive_pass_3d)
                    .before(main_transparent_pass_3d),
            );
    }
}

/// The one-texel target of a clear sky. It has no data: a new texture reads 0 until it is drawn.
fn target_image() -> Image {
    let mut img = Image::new_uninit(
        Extent3d::default(),
        TextureDimension::D2,
        FORMAT,
        RenderAssetUsages::default(),
    );
    img.texture_descriptor.usage =
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
    img.sampler = ImageSampler::linear();
    img.copy_on_resize = false;
    img
}

/// The target's size for a view of `view` pixels, `None` when there is nothing to draw: no clouds
/// shown, or a camera that does not know its size yet.
fn target_size(view: Option<UVec2>, shown: bool) -> Option<UVec2> {
    view.filter(|v| shown && v.min_element() > 0)
        .map(|v| UVec2::new(v.x.div_ceil(DIVISOR), v.y.div_ceil(DIVISOR)))
}

/// Sizes the target to the game camera's view while clouds show, and to one texel otherwise.
fn size_target(
    mut clouds: ResMut<SkyClouds>,
    mut images: ResMut<Assets<Image>>,
    cameras: Query<(Entity, &Camera), GameCamera>,
) {
    let game = cameras.iter().find(|(_, c)| c.is_active);
    let size = target_size(
        game.and_then(|(_, c)| c.physical_viewport_size()),
        clouds.shown,
    );
    let view = size.and(game).map(|(e, _)| e);
    if clouds.view != view {
        clouds.view = view;
    }
    let want = size.unwrap_or(UVec2::ONE);
    let Some(img) = images.get(&clouds.target) else {
        return;
    };
    if img.size() == want {
        return;
    }
    if let Some(mut img) = images.get_mut(&clouds.target) {
        img.resize(Extent3d {
            width: want.x,
            height: want.y,
            depth_or_array_layers: 1,
        });
    }
    clouds.generation = clouds.generation.wrapping_add(1);
}

#[derive(Resource)]
struct SkyCloudPipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedRenderPipelineId,
    sky: UniformBuffer<SkyParams>,
}

fn init_pipeline(
    mut commands: Commands,
    pipeline_cache: Res<PipelineCache>,
    asset_server: Res<AssetServer>,
    fullscreen_shader: Res<FullscreenShader>,
) {
    let layout = BindGroupLayoutDescriptor::new(
        "sky_cloud_pass",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                uniform_buffer::<ViewUniform>(true),
                uniform_buffer::<SkyParams>(false),
            ),
        ),
    );
    let id = pipeline_cache.queue_render_pipeline(RenderPipelineDescriptor {
        label: Some("sky_cloud_pass".into()),
        layout: vec![layout.clone()],
        vertex: fullscreen_shader.to_vertex_state(),
        fragment: Some(FragmentState {
            shader: asset_server.load(SHADER),
            targets: vec![Some(ColorTargetState {
                format: FORMAT,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            ..default()
        }),
        ..default()
    });
    commands.insert_resource(SkyCloudPipeline {
        layout,
        id,
        sky: UniformBuffer::default(),
    });
}

fn prepare_uniform(
    clouds: Res<SkyClouds>,
    mut pipeline: ResMut<SkyCloudPipeline>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    if clouds.view.is_some() {
        pipeline.sky.set(clouds.params);
        pipeline.sky.write_buffer(&device, &queue);
    }
}

fn draw_clouds(
    view: ViewQuery<(&ExtractedView, &ViewUniformOffset)>,
    clouds: Res<SkyClouds>,
    pipeline: Res<SkyCloudPipeline>,
    pipeline_cache: Res<PipelineCache>,
    view_uniforms: Res<ViewUniforms>,
    images: Res<RenderAssets<GpuImage>>,
    mut ctx: RenderContext,
) {
    let (extracted, offset) = view.into_inner();
    if clouds.view != Some(extracted.retained_view_entity.main_entity.id()) {
        return;
    }
    let (Some(render_pipeline), Some(target), Some(view_binding), Some(sky_binding)) = (
        pipeline_cache.get_render_pipeline(pipeline.id),
        images.get(&clouds.target),
        view_uniforms.uniforms.binding(),
        pipeline.sky.binding(),
    ) else {
        return;
    };
    let bind_group = ctx.render_device().create_bind_group(
        "sky_cloud_pass",
        &pipeline_cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((view_binding, sky_binding)),
    );
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("sky_cloud_pass"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: &target.texture_view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(Default::default()),
                store: StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_render_pipeline(render_pipeline);
    pass.set_bind_group(0, &bind_group, &[offset.offset]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::post::TierWarmCamera;
    use bevy::camera::Viewport;

    #[test]
    fn the_target_is_a_quarter_of_the_view_rounded_up() {
        let size = |w, h| target_size(Some(UVec2::new(w, h)), true);
        assert_eq!(size(2560, 1440), Some(UVec2::new(640, 360)));
        assert_eq!(size(1281, 803), Some(UVec2::new(321, 201)));
        assert_eq!(size(3, 1), Some(UVec2::ONE));
        assert_eq!(size(0, 900), None, "a minimised window has no view");
        assert_eq!(target_size(None, true), None, "no size known yet");
        assert_eq!(
            target_size(Some(UVec2::new(2560, 1440)), false),
            None,
            "a clear sky draws nothing"
        );
    }

    fn camera(w: u32, h: u32) -> Camera {
        Camera {
            viewport: Some(Viewport {
                physical_size: UVec2::new(w, h),
                ..default()
            }),
            ..default()
        }
    }

    /// The target follows the game camera's size while clouds show and drops to one texel when they
    /// clear, the pass draws for that camera only, and every new size bumps the generation once.
    #[test]
    fn the_pass_is_active_and_sized_only_under_clouds() {
        let mut app = App::new();
        let mut images = Assets::<Image>::default();
        let target = images.add(target_image());
        app.insert_resource(images)
            .insert_resource(SkyClouds {
                target: target.clone(),
                ..default()
            })
            .add_systems(Update, size_target);
        let cam = app
            .world_mut()
            .spawn((Camera3d::default(), camera(1280, 800)))
            .id();
        app.world_mut()
            .spawn((Camera3d::default(), camera(640, 400), TierWarmCamera));
        app.world_mut().spawn((
            Camera3d::default(),
            Camera {
                is_active: false,
                ..camera(100, 100)
            },
        ));
        let state = |app: &mut App| {
            app.update();
            let c = app.world().resource::<SkyClouds>();
            let size = app
                .world()
                .resource::<Assets<Image>>()
                .get(&target)
                .unwrap()
                .size();
            (c.view, size, c.generation)
        };
        assert_eq!(state(&mut app), (None, UVec2::ONE, 0), "clear");
        app.world_mut().resource_mut::<SkyClouds>().shown = true;
        assert_eq!(state(&mut app), (Some(cam), UVec2::new(320, 200), 1));
        assert_eq!(state(&mut app), (Some(cam), UVec2::new(320, 200), 1));
        *app.world_mut().get_mut::<Camera>(cam).unwrap() = camera(1920, 1080);
        assert_eq!(state(&mut app), (Some(cam), UVec2::new(480, 270), 2));
        app.world_mut().resource_mut::<SkyClouds>().shown = false;
        assert_eq!(state(&mut app), (None, UVec2::ONE, 3), "cleared again");
    }
}
