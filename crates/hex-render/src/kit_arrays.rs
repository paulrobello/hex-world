//! Shared scatter materials with texture arrays (owner A34 Q3, `docs/perf/shared-scatter/`).
//!
//! A shared group whose members carry their own maps (hex-play `play::shared`) draws with one
//! `KitArrayMaterial`: each channel's member maps are layers of one `texture_2d_array`, and the
//! fragment picks its member's layer from [`KitLayerTable`] by the member index the vertex stage
//! passes in the flat `instance_index` varying (`kit_instances::kit_flat_tag`).
//!
//! Binding budget: StandardMaterial's uniform at 0 (so `pbr_bindings::material` and every
//! function reading it stay valid), `KitParams` at 100 and four arrays with samplers at 110-117,
//! plus the layer table at 118. Four sampled textures against `KitMaterial`'s six, so the forward
//! pipeline stays within WebGPU's 16 per stage. The arrays sit at their own binding numbers, so
//! `pbr_bindings`' 2D declarations, which the composed shader still holds, are never statically
//! used by a `KIT_ARRAYS` entry point.
use std::collections::HashSet;

use bevy::{
    pbr::{Material, StandardMaterialUniform},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            AsBindGroup, AsBindGroupShaderType, CommandEncoderDescriptor, Extent3d, Origin3d,
            ShaderType, TexelCopyTextureInfo, TextureAspect,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
};

use crate::kit_material::{KitParams, SHADER};

/// Members a shared group may hold: the layer table's length.
pub const MAX_MEMBERS: usize = 16;

/// Per member, the layer of each array: albedo, ORM, normal, masks.
#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct KitLayerTable {
    pub layers: [UVec4; MAX_MEMBERS],
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[uniform(0, StandardMaterialUniform)]
#[reflect(from_reflect = false)]
pub struct KitArrayMaterial {
    /// The group's StandardMaterial: its uniform (colour, roughness, flags, uv transform) is the
    /// members' (they differ only in maps and in what COLOR_0 carries). Its 2D maps are a member's
    /// and only set the texture flags; they are never bound.
    #[reflect(ignore)]
    pub base: StandardMaterial,
    #[uniform(100)]
    pub params: KitParams,
    #[texture(110, dimension = "2d_array")]
    #[sampler(111)]
    pub albedo: Option<Handle<Image>>,
    #[texture(112, dimension = "2d_array")]
    #[sampler(113)]
    pub orm: Option<Handle<Image>>,
    #[texture(114, dimension = "2d_array")]
    #[sampler(115)]
    pub normal: Option<Handle<Image>>,
    #[texture(116, dimension = "2d_array")]
    #[sampler(117)]
    pub masks: Option<Handle<Image>>,
    #[uniform(118)]
    pub layers: KitLayerTable,
}

impl AsBindGroupShaderType<StandardMaterialUniform> for KitArrayMaterial {
    fn as_bind_group_shader_type(
        &self,
        images: &RenderAssets<GpuImage>,
    ) -> StandardMaterialUniform {
        self.base.as_bind_group_shader_type(images)
    }
}

impl Material for KitArrayMaterial {
    /// Only the kit's instanced pipelines draw it (`kit_instances`, with `KIT_ARRAYS`); this is
    /// never specialised for a mesh entity.
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.base.alpha_mode
    }
}

/// One texture array to fill on the GPU: `layers[i]`'s whole mip chain becomes layer `i`. The array
/// image is created without data (hex-play `play::shared`), so its layers are never assembled in the
/// main world (wasm) heap: the copy runs on the GPU from the members' uploaded maps.
#[derive(Clone, Debug)]
pub struct KitArrayCopy {
    pub array: AssetId<Image>,
    pub layers: Vec<AssetId<Image>>,
}

/// Every texture array the shared groups need filled, extracted each frame.
#[derive(Resource, Clone, Default, ExtractResource)]
#[extract_app(RenderApp)]
pub struct KitArrayCopies(pub Vec<KitArrayCopy>);

/// Fills the shared groups' texture arrays on the GPU.
pub struct KitArraysPlugin;

impl Plugin for KitArraysPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<KitArrayCopies>()
            .add_plugins(ExtractResourcePlugin::<KitArrayCopies>::default());
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app.add_systems(Render, copy_arrays.in_set(RenderSystems::PrepareResources));
    }
}

/// Copies each member map into its array layer, every mip level, once the array and all its
/// members are on the GPU; each array is filled once (the array GpuImage is created before any
/// material binding it is prepared, so no frame samples it before its copy is submitted).
fn copy_arrays(
    copies: Option<Res<KitArrayCopies>>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut done: Local<HashSet<(AssetId<Image>, usize)>>,
) {
    let Some(copies) = copies else {
        return;
    };
    let mut encoder: Option<bevy::render::render_resource::CommandEncoder> = None;
    for c in &copies.0 {
        let key = (c.array, c.layers.len());
        if done.contains(&key) {
            continue;
        }
        let Some(array) = images.get(c.array) else {
            continue;
        };
        let Some(sources) = c
            .layers
            .iter()
            .map(|id| images.get(*id))
            .collect::<Option<Vec<&GpuImage>>>()
        else {
            continue;
        };
        let enc = encoder.get_or_insert_with(|| {
            device.create_command_encoder(&CommandEncoderDescriptor {
                label: Some("kit_array_copies"),
            })
        });
        let format = array.texture_descriptor.format;
        for (layer, src) in sources.iter().enumerate() {
            for mip in 0..array.texture_descriptor.mip_level_count {
                let size = src
                    .texture_descriptor
                    .size
                    .mip_level_size(mip, src.texture_descriptor.dimension)
                    .physical_size(format);
                enc.copy_texture_to_texture(
                    TexelCopyTextureInfo {
                        texture: &src.texture,
                        mip_level: mip,
                        origin: Origin3d::ZERO,
                        aspect: TextureAspect::All,
                    },
                    TexelCopyTextureInfo {
                        texture: &array.texture,
                        mip_level: mip,
                        origin: Origin3d {
                            x: 0,
                            y: 0,
                            z: layer as u32,
                        },
                        aspect: TextureAspect::All,
                    },
                    Extent3d {
                        depth_or_array_layers: 1,
                        ..size
                    },
                );
            }
        }
        done.insert(key);
    }
    if let Some(enc) = encoder {
        queue.submit([enc.finish()]);
    }
}
