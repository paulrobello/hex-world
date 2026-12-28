//! The grass blades' GPU instancing (render world) for [`super::grass`].
//!
//! One shared blade mesh ([`grass::BLADE_CORNERS`], 10 vertices and 18 indices) owned here, and per
//! tile group one instance vertex buffer of 32-byte [`GpuBlade`] records: the tile's whole Lush set,
//! ordered by `keep`, uploaded once when the group appears. A density is a prefix of that buffer, so
//! a slider move changes only the drawn instance count ([`GrassGroup::drawn`]).
//!
//! As in `hex_render::instanced`, the draws are `NonMesh` items in the binned `Opaque3d` and
//! `Opaque3dPrepass` phases of every camera, culled per view against each group's Lush-set bounds
//! under its `GlobalTransform`. The main pass uses Bevy's `MeshPipeline` layout and
//! `apply_pbr_lighting` (blades receive shadows); the prepass writes depth, normals and motion
//! vectors from the same pose (`grass_common`). Blades cast no shadow, so there is no `Shadow`
//! draw. Group 2 holds the shared [`GrassParams`] and, at a dynamic offset per group, its transform
//! now and one frame ago (the motion vectors of a rising or sinking tile) and its season tag.
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use bevy::{
    asset::uuid::Uuid,
    camera::primitives::Frustum,
    core_pipeline::{
        core_3d::{CORE_3D_DEPTH_FORMAT, Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey},
        prepass::{
            DepthPrepass, MotionVectorPrepass, NormalPrepass, Opaque3dPrepass,
            OpaqueNoLightmap3dBatchSetKey, OpaqueNoLightmap3dBinKey, prepass_target_descriptors,
        },
    },
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    math::Affine3A,
    mesh::{
        MeshVertexBufferLayoutRef, MeshVertexBufferLayouts, PrimitiveTopology, VertexBufferLayout,
    },
    pbr::{
        MeshPipeline, MeshPipelineKey, PrepassPipeline, SetMeshViewBindGroup,
        SetMeshViewBindingArrayBindGroup, SetPrepassViewBindGroup, SetPrepassViewEmptyBindGroup,
        ViewKeyCache,
    },
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        camera::ExtractedCamera,
        mesh::allocator::MeshSlabs,
        render_asset::RenderAssets,
        render_phase::{
            AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem,
            RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass,
            ViewBinnedRenderPhases,
        },
        render_resource::{
            binding_types::{storage_buffer_read_only_sized, uniform_buffer},
            *,
        },
        renderer::{RenderDevice, RenderQueue},
        settings::WgpuFeatures,
        storage::GpuShaderBuffer,
        sync_world::{MainEntity, MainEntityHashMap, RenderEntity},
        view::ExtractedView,
    },
    shader::ShaderDefVal,
    shape::ViewFrustum,
};

use hex_render::{
    receivers::ReceiverWeather,
    season::{SeasonLook, SeasonTurn},
    surface_weather::SurfaceWeather,
    wind::{Season, WindUniform},
};

use super::grass::{self, GpuBlade, GrassClock, GrassGroup, GrassInstances, GrassParams};

/// Instance buffers created since start: one per group, never on a density change.
static UPLOADS: AtomicU32 = AtomicU32::new(0);

/// Instance buffers the render world has created since start (`state().grass.uploads`).
pub fn uploads() -> u32 {
    UPLOADS.load(Ordering::Relaxed)
}

/// The bin key of every grass draw: blades have no mesh asset.
const BIN: AssetId<Mesh> = AssetId::Uuid {
    uuid: Uuid::from_u128(0x6a55_b1ad_e5c0_4ffe_9a55_0000_0000_0001),
};

/// One group's transform now and one frame ago, and its season tag (`MeshTag`, 0 when none).
#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct GrassTile {
    world_from_local: Mat4,
    previous_world_from_local: Mat4,
    tag: u32,
}

pub struct GrassGpuPlugin;

impl Plugin for GrassGpuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GrassClock>();
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_resource::<ExtractedGrass>()
            .init_resource::<GrassGpu>()
            .init_resource::<SpecializedMeshPipelines<GrassMainPipeline>>()
            .init_resource::<SpecializedMeshPipelines<GrassPrepassPipeline>>()
            .add_render_command::<Opaque3d, DrawGrassMain>()
            .add_render_command::<Opaque3dPrepass, DrawGrassPrepass>()
            .add_systems(ExtractSchedule, extract_grass)
            .add_systems(
                Render,
                (
                    init_pipelines
                        .in_set(RenderSystems::PrepareViews)
                        .run_if(not(resource_exists::<GrassPipelines>)),
                    queue_grass.in_set(RenderSystems::Queue),
                    prepare_grass.in_set(RenderSystems::PrepareResources),
                    prepare_bind_group.in_set(RenderSystems::PrepareBindGroups),
                ),
            );
    }
}

struct ExtractedGroup {
    entity: Entity,
    main: MainEntity,
    instances: Arc<GrassInstances>,
    drawn: u32,
    visible: bool,
    world_from_local: Affine3A,
    tag: u32,
}

#[derive(Resource, Default)]
struct ExtractedGrass {
    params: GrassParams,
    groups: Vec<ExtractedGroup>,
}

fn extract_grass(
    mut out: ResMut<ExtractedGrass>,
    clock: Extract<Res<GrassClock>>,
    receivers: Extract<Option<Res<ReceiverWeather>>>,
    wind: Extract<Option<Res<WindUniform>>>,
    (season, surface, look, turn): (
        Extract<Option<Res<Season>>>,
        Extract<Option<Res<SurfaceWeather>>>,
        Extract<Option<Res<SeasonLook>>>,
        Extract<Option<Res<SeasonTurn>>>,
    ),
    groups: Extract<
        Query<(
            Entity,
            &RenderEntity,
            &GrassGroup,
            &GlobalTransform,
            &InheritedVisibility,
            Option<&bevy::mesh::MeshTag>,
        )>,
    >,
) {
    out.params = with_season(
        with_wind(with_weather(clock.0, receivers.as_deref()), wind.as_deref()),
        season.as_deref(),
        surface.as_deref(),
        look.as_deref(),
    );
    out.params = with_turn(out.params, season.as_deref(), turn.as_deref());
    out.groups.clear();
    out.groups
        .extend(groups.iter().map(|(e, re, g, t, v, tag)| ExtractedGroup {
            entity: re.id(),
            main: MainEntity::from(e),
            instances: g.instances.clone(),
            drawn: g.drawn,
            visible: v.get(),
            world_from_local: t.affine(),
            tag: tag.map_or(0, |t| t.value),
        }));
}

/// `params` carrying the receivers' cloud uniform (all zero, the clear value, when the render crate's
/// plugin is not installed).
fn with_weather(params: GrassParams, receivers: Option<&ReceiverWeather>) -> GrassParams {
    GrassParams {
        weather: receivers.map_or(Vec4::ZERO, |r| r.0),
        ..params
    }
}

/// `params` carrying the season's and weather's wind (the calm field, summer under a clear sky, when
/// the render crate's plugin is not installed).
fn with_wind(params: GrassParams, wind: Option<&WindUniform>) -> GrassParams {
    let w = wind.copied().unwrap_or_default();
    GrassParams {
        wind_a: w.a,
        wind_b: w.b,
        ..params
    }
}

/// `params` carrying the season's grass index, the snow lying on the world, the rain's wetness and
/// the season's review dials (summer, bare, dry and the defaults, the MVP values, when the render
/// crate's plugin is not installed).
fn with_season(
    params: GrassParams,
    season: Option<&Season>,
    surface: Option<&SurfaceWeather>,
    look: Option<&SeasonLook>,
) -> GrassParams {
    let look = look.copied().unwrap_or_default();
    GrassParams {
        season: season.map_or(0, |s| hex_render::season::grass_index(*s)),
        snow: surface.map_or(0.0, SurfaceWeather::snow),
        press: look.grass_press,
        tint: look.tint,
        wetness: surface.map_or(0.0, |s| s.wetness.clamp(0.0, 1.0)),
        ..params
    }
}

/// `params` carrying the season it is turning from, while one turns.
fn with_turn(
    params: GrassParams,
    season: Option<&Season>,
    turn: Option<&SeasonTurn>,
) -> GrassParams {
    match (season, turn) {
        (Some(season), Some(turn)) => GrassParams {
            season: turn.grass_tag(*season),
            turn: turn.left(),
            ..params
        },
        _ => params,
    }
}

const SHADER: &str = "shaders/grass.wesl";
const PREPASS_SHADER: &str = "shaders/grass_prepass.wesl";

/// Group 2: the shared uniforms (0), the group's tile (1) and the shelter boxes
/// (`hex_render::shelter::SHELTERS`, 105, read at the blade root in the vertex stage of both passes).
fn grass_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "grass",
        &BindGroupLayoutEntries::with_indices(
            ShaderStages::VERTEX_FRAGMENT,
            (
                (0, uniform_buffer::<GrassParams>(false)),
                (1, uniform_buffer::<GrassTile>(true)),
                (
                    SHELTER_BINDING,
                    storage_buffer_read_only_sized(false, None).visibility(ShaderStages::VERTEX),
                ),
            ),
        ),
    )
}

/// `shelter.wesl`'s binding in its group.
const SHELTER_BINDING: u32 = 105;
/// The grass shaders' group for `shelter.wesl` (`constants::MATERIAL_BIND_GROUP`).
const GRASS_GROUP: u32 = 2;

fn grass_group_def() -> ShaderDefVal {
    ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), GRASS_GROUP)
}

/// The instance buffer: [`GpuBlade`] at shader locations 1-4 (the blade mesh's corner is 0).
fn instance_layout() -> VertexBufferLayout {
    VertexBufferLayout::from_vertex_formats(
        VertexStepMode::Instance,
        [
            VertexFormat::Float32x3,
            VertexFormat::Float32,
            VertexFormat::Float32x2,
            VertexFormat::Unorm16x4,
        ],
    )
    .offset_locations_by(1)
}

#[derive(Resource, Clone)]
struct GrassMainPipeline {
    mesh: MeshPipeline,
    grass: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
}

impl SpecializedMeshPipeline for GrassMainPipeline {
    type Key = MeshPipelineKey;

    fn specialize(
        &self,
        key: Self::Key,
        layout: &MeshVertexBufferLayoutRef,
    ) -> Result<RenderPipelineDescriptor, SpecializedMeshPipelineError> {
        let mut d = self.mesh.specialize(key, layout)?;
        // Group 2 is Bevy's per-mesh uniform group; the blades read their own uniforms there.
        d.layout[2] = self.grass.clone();
        d.layout.truncate(3);
        d.label = Some("grass_main".into());
        d.vertex.shader = self.shader.clone();
        d.vertex.entry_point = Some("vertex".into());
        d.vertex.shader_defs.push(grass_group_def());
        d.vertex.buffers.push(instance_layout());
        let f = d.fragment.as_mut().expect("main pass has a fragment stage");
        f.shader = self.shader.clone();
        f.entry_point = Some("fragment".into());
        f.shader_defs.push(grass_group_def());
        // Blades are single quads seen from both sides.
        d.primitive.cull_mode = None;
        Ok(d)
    }
}

#[derive(Resource, Clone)]
struct GrassPrepassPipeline {
    view_motion_vectors: BindGroupLayoutDescriptor,
    view_no_motion_vectors: BindGroupLayoutDescriptor,
    empty: BindGroupLayoutDescriptor,
    grass: BindGroupLayoutDescriptor,
    shader: Handle<Shader>,
    depth_clip_control: bool,
}

impl SpecializedMeshPipeline for GrassPrepassPipeline {
    type Key = MeshPipelineKey;

    /// Mirrors `PrepassPipeline::specialize` for an opaque, non-skinned, non-deferred mesh.
    fn specialize(
        &self,
        key: Self::Key,
        layout: &MeshVertexBufferLayoutRef,
    ) -> Result<RenderPipelineDescriptor, SpecializedMeshPipelineError> {
        let normal = key.contains(MeshPipelineKey::NORMAL_PREPASS);
        let motion = key.contains(MeshPipelineKey::MOTION_VECTOR_PREPASS);
        let ortho_unclipped = key.contains(MeshPipelineKey::UNCLIPPED_DEPTH_ORTHO);
        let emulate = ortho_unclipped && !self.depth_clip_control;
        let mut defs: Vec<ShaderDefVal> = vec![grass_group_def()];
        if normal {
            defs.push("NORMAL_PREPASS".into());
        }
        if motion {
            defs.push("MOTION_VECTOR_PREPASS".into());
        }
        if emulate {
            defs.push("UNCLIPPED_DEPTH_ORTHO_EMULATION".into());
        }
        let mut targets = prepass_target_descriptors(normal, motion, false);
        if targets.iter().all(Option::is_none) {
            targets.clear();
        }
        if !targets.is_empty() || emulate {
            defs.push("PREPASS_FRAGMENT".into());
        }
        let fragment = (!targets.is_empty() || emulate).then(|| FragmentState {
            shader: self.shader.clone(),
            shader_defs: defs.clone(),
            entry_point: Some("fragment".into()),
            targets,
            ..default()
        });
        let corners = layout
            .0
            .get_layout(&[Mesh::ATTRIBUTE_POSITION.at_shader_location(0)])?;
        Ok(RenderPipelineDescriptor {
            label: Some("grass_prepass".into()),
            layout: vec![
                if motion {
                    self.view_motion_vectors.clone()
                } else {
                    self.view_no_motion_vectors.clone()
                },
                self.empty.clone(),
                self.grass.clone(),
            ],
            vertex: VertexState {
                shader: self.shader.clone(),
                shader_defs: defs,
                entry_point: Some("vertex".into()),
                buffers: vec![corners, instance_layout()],
                ..default()
            },
            fragment,
            primitive: PrimitiveState {
                topology: key.primitive_topology(),
                cull_mode: None,
                unclipped_depth: ortho_unclipped && self.depth_clip_control,
                ..default()
            },
            depth_stencil: Some(DepthStencilState {
                format: CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::GreaterEqual),
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: key.msaa_samples(),
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            ..default()
        })
    }
}

/// The pipelines and the shared blade mesh.
#[derive(Resource)]
struct GrassPipelines {
    main: GrassMainPipeline,
    prepass: GrassPrepassPipeline,
    layout: MeshVertexBufferLayoutRef,
    corners: Buffer,
    indices: Buffer,
}

fn init_pipelines(
    mut commands: Commands,
    mesh: Res<MeshPipeline>,
    prepass: Option<Res<PrepassPipeline>>,
    asset_server: Res<AssetServer>,
    device: Res<RenderDevice>,
    mut layouts: ResMut<MeshVertexBufferLayouts>,
) {
    let Some(prepass) = prepass else {
        return;
    };
    let blade = grass::blade_mesh();
    let grass = grass_layout();
    commands.insert_resource(GrassPipelines {
        main: GrassMainPipeline {
            mesh: mesh.clone(),
            grass: grass.clone(),
            shader: asset_server.load(SHADER),
        },
        prepass: GrassPrepassPipeline {
            view_motion_vectors: prepass.view_layout_motion_vectors.clone(),
            view_no_motion_vectors: prepass.view_layout_no_motion_vectors.clone(),
            empty: prepass.empty_layout.clone(),
            grass,
            shader: asset_server.load(PREPASS_SHADER),
            depth_clip_control: device.features().contains(WgpuFeatures::DEPTH_CLIP_CONTROL),
        },
        layout: blade.get_mesh_vertex_buffer_layout(&mut layouts),
        corners: device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("grass_blade_corners"),
            contents: &blade.create_packed_vertex_buffer_data(),
            usage: BufferUsages::VERTEX,
        }),
        indices: device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("grass_blade_indices"),
            contents: blade
                .get_index_buffer_bytes()
                .expect("the blade is indexed"),
            usage: BufferUsages::INDEX,
        }),
    });
}

/// Per group: its instance buffer (with the set it holds), this frame's uniform offset and drawn
/// count, and last frame's transform; the shared uniforms and their bind group; the groups queued
/// last frame.
#[derive(Resource, Default)]
struct GrassGpu {
    buffers: MainEntityHashMap<(Arc<GrassInstances>, Buffer)>,
    draws: MainEntityHashMap<(u32, u32)>,
    previous: MainEntityHashMap<Mat4>,
    params: UniformBuffer<GrassParams>,
    tiles: DynamicUniformBuffer<GrassTile>,
    bind_group: Option<BindGroup>,
    queued: Vec<MainEntity>,
}

/// Uploads a new group's set once, drops a gone group's buffer, and writes every group's
/// transforms (now and one frame ago) and the shared uniforms.
fn prepare_grass(
    extracted: Res<ExtractedGrass>,
    mut gpu: ResMut<GrassGpu>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let gpu = &mut *gpu;
    gpu.draws.clear();
    gpu.tiles.clear();
    let mut live = MainEntityHashMap::default();
    for g in &extracted.groups {
        live.insert(g.main, ());
        if gpu
            .buffers
            .get(&g.main)
            .is_none_or(|(held, _)| !Arc::ptr_eq(held, &g.instances))
        {
            let buffer = device.create_buffer_with_data(&BufferInitDescriptor {
                label: Some("grass_blades"),
                contents: bytemuck::cast_slice::<GpuBlade, u8>(&g.instances.blades),
                usage: BufferUsages::VERTEX,
            });
            gpu.buffers.insert(g.main, (g.instances.clone(), buffer));
            UPLOADS.fetch_add(1, Ordering::Relaxed);
        }
        let now = Mat4::from(g.world_from_local);
        let previous = gpu.previous.insert(g.main, now).unwrap_or(now);
        let offset = gpu.tiles.push(&GrassTile {
            world_from_local: now,
            previous_world_from_local: previous,
            tag: g.tag,
        });
        gpu.draws.insert(g.main, (offset, g.drawn));
    }
    gpu.buffers.retain(|k, _| live.contains_key(k));
    gpu.previous.retain(|k, _| live.contains_key(k));
    gpu.params.set(extracted.params);
    gpu.params.write_buffer(&device, &queue);
    gpu.tiles.write_buffer(&device, &queue);
}

fn prepare_bind_group(
    mut gpu: ResMut<GrassGpu>,
    pipelines: Option<Res<GrassPipelines>>,
    pipeline_cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
) {
    let gpu = &mut *gpu;
    gpu.bind_group = None;
    let (Some(pipelines), Some(params), Some(tiles), Some(shelters)) = (
        pipelines,
        gpu.params.binding(),
        gpu.tiles.binding(),
        buffers.get(hex_render::shelter::SHELTERS.id()),
    ) else {
        return;
    };
    gpu.bind_group = Some(device.create_bind_group(
        "grass",
        &pipeline_cache.get_bind_group_layout(&pipelines.main.grass),
        &BindGroupEntries::with_indices((
            (0, params),
            (1, tiles),
            (SHELTER_BINDING, shelters.buffer.as_entire_binding()),
        )),
    ));
}

/// Queues every drawing group whose Lush-set bounds meet a camera's frustum into its opaque and
/// prepass phases. Last frame's groups are removed first, so a group gone (bulldozed, dropped,
/// Start over) or out of view leaves no item behind.
#[allow(clippy::too_many_arguments)]
fn queue_grass(
    extracted: Res<ExtractedGrass>,
    pipelines: Option<Res<GrassPipelines>>,
    mut gpu: ResMut<GrassGpu>,
    mut main_pipelines: ResMut<SpecializedMeshPipelines<GrassMainPipeline>>,
    mut prepass_pipelines: ResMut<SpecializedMeshPipelines<GrassPrepassPipeline>>,
    pipeline_cache: Res<PipelineCache>,
    view_key_cache: Res<ViewKeyCache>,
    (opaque_draw, prepass_draw): (
        Res<DrawFunctions<Opaque3d>>,
        Res<DrawFunctions<Opaque3dPrepass>>,
    ),
    (mut opaque_phases, mut prepass_phases): (
        ResMut<ViewBinnedRenderPhases<Opaque3d>>,
        ResMut<ViewBinnedRenderPhases<Opaque3dPrepass>>,
    ),
    cameras: Query<
        (
            &ExtractedView,
            &Msaa,
            Has<NormalPrepass>,
            Has<MotionVectorPrepass>,
            Has<DepthPrepass>,
        ),
        With<ExtractedCamera>,
    >,
) {
    let stale = std::mem::take(&mut gpu.queued);
    for phase in opaque_phases.values_mut() {
        for &me in &stale {
            phase.remove(me);
        }
    }
    for phase in prepass_phases.values_mut() {
        for &me in &stale {
            phase.remove(me);
        }
    }
    let Some(pipelines) = pipelines else {
        return;
    };
    let draw_main = opaque_draw.read().id::<DrawGrassMain>();
    let draw_prepass = prepass_draw.read().id::<DrawGrassPrepass>();
    let topology = MeshPipelineKey::from_primitive_topology_and_strip_index(
        PrimitiveTopology::TriangleList,
        None,
    );
    let mut queued: Vec<MainEntity> = vec![];
    for (view, msaa, normal, motion, depth) in &cameras {
        let clip_from_world = view.clip_from_view * view.world_from_view.to_matrix().inverse();
        let frustum = Frustum(ViewFrustum::from_clip_from_world(&clip_from_world));
        let seen: Vec<&ExtractedGroup> = extracted
            .groups
            .iter()
            .filter(|g| g.visible && g.drawn > 0)
            .filter(|g| frustum.intersects_obb(&g.instances.aabb, &g.world_from_local, true, true))
            .collect();
        if seen.is_empty() {
            continue;
        }
        if let (Some(phase), Some(&view_key)) = (
            opaque_phases.get_mut(&view.retained_view_entity),
            view_key_cache.get(&view.retained_view_entity),
        ) && let Ok(pipeline) = main_pipelines.specialize(
            &pipeline_cache,
            &pipelines.main,
            view_key | topology,
            &pipelines.layout,
        ) {
            for g in &seen {
                phase.add(
                    Opaque3dBatchSetKey {
                        pipeline,
                        draw_function: draw_main,
                        material_bind_group_index: None,
                        slabs: MeshSlabs::default(),
                        lightmap_slab: None,
                    },
                    Opaque3dBinKey {
                        asset_id: BIN.untyped(),
                    },
                    (g.entity, g.main),
                    InputUniformIndex::default(),
                    BinnedRenderPhaseType::NonMesh,
                );
                queued.push(g.main);
            }
        }
        if let Some(phase) = prepass_phases.get_mut(&view.retained_view_entity) {
            let mut key = MeshPipelineKey::from_msaa_samples(msaa.samples());
            if normal {
                key |= MeshPipelineKey::NORMAL_PREPASS;
            }
            if motion {
                key |= MeshPipelineKey::MOTION_VECTOR_PREPASS;
            }
            if depth {
                key |= MeshPipelineKey::DEPTH_PREPASS;
            }
            let Ok(pipeline) = prepass_pipelines.specialize(
                &pipeline_cache,
                &pipelines.prepass,
                key | topology,
                &pipelines.layout,
            ) else {
                continue;
            };
            for g in &seen {
                phase.add(
                    OpaqueNoLightmap3dBatchSetKey {
                        pipeline,
                        draw_function: draw_prepass,
                        material_bind_group_index: None,
                        slabs: MeshSlabs::default(),
                    },
                    OpaqueNoLightmap3dBinKey {
                        asset_id: BIN.untyped(),
                    },
                    (g.entity, g.main),
                    InputUniformIndex::default(),
                    BinnedRenderPhaseType::NonMesh,
                );
                queued.push(g.main);
            }
        }
    }
    queued.sort_unstable();
    queued.dedup();
    gpu.queued = queued;
}

type DrawGrassMain = (
    SetItemPipeline,
    SetMeshViewBindGroup<0>,
    SetMeshViewBindingArrayBindGroup<1>,
    DrawGrass,
);

type DrawGrassPrepass = (
    SetItemPipeline,
    SetPrepassViewBindGroup<0>,
    SetPrepassViewEmptyBindGroup<1>,
    DrawGrass,
);

/// Binds group 2 at the group's offset, the blade mesh at slot 0 and the group's instances at
/// slot 1, and draws the density's prefix of them.
struct DrawGrass;

impl<P: PhaseItem> RenderCommand<P> for DrawGrass {
    type Param = (SRes<GrassGpu>, SRes<GrassPipelines>);
    type ViewQuery = ();
    type ItemQuery = ();

    fn render<'w>(
        item: &P,
        _view: (),
        _group: Option<()>,
        (gpu, pipelines): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let (gpu, pipelines) = (gpu.into_inner(), pipelines.into_inner());
        let main = item.main_entity();
        let (Some(bind_group), Some(&(offset, drawn)), Some((_, blades))) = (
            gpu.bind_group.as_ref(),
            gpu.draws.get(&main),
            gpu.buffers.get(&main),
        ) else {
            return RenderCommandResult::Skip;
        };
        if drawn == 0 {
            return RenderCommandResult::Skip;
        }
        pass.set_bind_group(2, bind_group, &[offset]);
        pass.set_vertex_buffer(0, pipelines.corners.slice(..));
        pass.set_vertex_buffer(1, blades.slice(..));
        pass.set_index_buffer(pipelines.indices.slice(..), IndexFormat::Uint16);
        pass.draw_indexed(0..grass::BLADE_INDICES.len() as u32, 0, 0..drawn);
        RenderCommandResult::Success
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cloud shadow is evaluated in the fragment stage, so the shared uniform must be visible
    /// there (the vertex stage keeps the wind clock).
    #[test]
    fn grass_params_are_visible_to_the_fragment_stage() {
        let layout = grass_layout();
        assert_eq!(layout.entries.len(), 3);
        let shelters = &layout.entries[2];
        assert_eq!(shelters.binding, SHELTER_BINDING);
        assert_eq!(
            shelters.visibility,
            ShaderStages::VERTEX,
            "read at the blade root"
        );
        let lib = include_str!("../../../hex-render/src/shelter.wesl");
        assert!(lib.contains(&format!("@binding({SHELTER_BINDING})")));
        for e in &layout.entries[..2] {
            assert!(
                e.visibility
                    .contains(ShaderStages::VERTEX | ShaderStages::FRAGMENT),
                "binding {}: {:?}",
                e.binding,
                e.visibility
            );
        }
    }

    #[test]
    fn extraction_carries_the_published_cloud_uniform_and_clear_without_it() {
        let clock = GrassParams {
            time: 3.0,
            ..default()
        };
        let none = with_weather(clock, None);
        assert_eq!((none.time, none.weather), (3.0, Vec4::ZERO));
        let w = ReceiverWeather(Vec4::new(1.0, 2.0, 0.5, 0.2));
        let got = with_weather(clock, Some(&w));
        assert_eq!((got.time, got.weather), (3.0, w.0));
    }

    #[test]
    fn extraction_carries_the_published_wind_and_the_calm_field_without_it() {
        let clock = GrassParams {
            time: 3.0,
            ..default()
        };
        let calm = WindUniform::default();
        let none = with_wind(clock, None);
        assert_eq!((none.time, none.wind_a, none.wind_b), (3.0, calm.a, calm.b));
        let w = WindUniform::of(
            hex_render::wind::wind_target(hex_render::wind::Season::Winter, 0.8),
            Vec2::new(4.0, -2.0),
        );
        let got = with_wind(clock, Some(&w));
        assert_eq!((got.time, got.wind_a, got.wind_b), (3.0, w.a, w.b));
    }

    #[test]
    fn extraction_carries_the_rains_wetness_and_dry_without_it() {
        use hex_render::surface_weather::SurfaceWeather;
        let clock = GrassParams {
            time: 3.0,
            ..default()
        };
        assert_eq!(with_season(clock, None, None, None).wetness, 0.0);
        let dry = with_season(clock, None, Some(&SurfaceWeather::default()), None);
        assert_eq!(dry.wetness, 0.0);
        let wet = SurfaceWeather {
            wetness: 0.6,
            ..default()
        };
        assert_eq!(with_season(clock, None, Some(&wet), None).wetness, 0.6);
        let over = SurfaceWeather {
            wetness: 3.0,
            ..default()
        };
        assert_eq!(with_season(clock, None, Some(&over), None).wetness, 1.0);
    }

    #[test]
    fn extraction_carries_the_season_and_the_lying_snow_and_summer_without_them() {
        use hex_render::{season::grass_index, surface_weather::SurfaceWeather, wind::Season};
        let clock = GrassParams {
            time: 3.0,
            ..default()
        };
        let none = with_season(clock, None, None, None);
        assert_eq!((none.time, none.season, none.snow), (3.0, 0, 0.0));
        let summer = with_season(
            clock,
            Some(&Season::Summer),
            Some(&SurfaceWeather::default()),
            None,
        );
        assert_eq!((summer.season, summer.snow), (0, 0.0));
        let lying = SurfaceWeather {
            season_snow: 0.5,
            snow_accum: 0.25,
            ..default()
        };
        let winter = with_season(clock, Some(&Season::Winter), Some(&lying), None);
        assert_eq!(
            (winter.time, winter.season, winter.snow),
            (3.0, grass_index(Season::Winter), 0.75)
        );
        let autumn = with_season(clock, Some(&Season::Autumn), None, None);
        assert_eq!(
            (none.press, none.tint),
            (hex_render::season::GRASS_PRESS, 1.0),
            "the review dials' defaults without the resource"
        );
        let look = SeasonLook::default().with(None, Some(0.3), Some(0.5));
        let dialed = with_season(clock, Some(&Season::Winter), Some(&lying), Some(&look));
        assert_eq!((dialed.press, dialed.tint, dialed.snow), (0.3, 0.5, 0.75));
        assert_eq!(
            (autumn.season, autumn.snow),
            (grass_index(Season::Autumn), 0.0)
        );
    }
}
