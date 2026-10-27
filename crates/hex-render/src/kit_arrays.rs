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
use bevy::{
    pbr::{Material, StandardMaterialUniform},
    prelude::*,
    render::{
        render_asset::RenderAssets,
        render_resource::{AsBindGroup, AsBindGroupShaderType, ShaderType},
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
