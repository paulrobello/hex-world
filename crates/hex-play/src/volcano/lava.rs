//! The lava part's material (`assets/shaders/lava.wesl`): molten rock and its crust, drawn over the
//! baked piece by the flow coordinate in UV_0 (0 at the crater's centre, 0.2 at the lip, 1 at a
//! channel's end). It is transparent wherever no lava stands, so the baked rock shows.
use bevy::{
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use super::timeline::{COOL, FLOW, Weights};

pub const LAVA_SHADER: &str = "shaders/lava.wesl";

/// How fast the crust plates ride down a channel (m/s) while the lava runs, and the time constant
/// (s) they come to rest with once it cools.
const RIDE: f32 = 1.6;
const RIDE_STOP: f32 = 9.0;

/// Lava uniforms. `held` pins the shader's own clock (the resting crater's slow pulse) at `clock`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType, Reflect)]
pub struct LavaParams {
    pub crater: f32,
    pub front: f32,
    pub heat: f32,
    /// Metres the crust has ridden downstream.
    pub crust_ride: f32,
    pub clock: f32,
    pub held: f32,
    pub seed: f32,
    pub _pad0: f32,
}

impl LavaParams {
    pub fn new(w: &Weights, t: Option<f32>, held: bool, seed: f32) -> Self {
        Self {
            crater: w.crater,
            front: w.front,
            heat: w.heat,
            crust_ride: t.map_or(0.0, ride),
            clock: if held { t.unwrap_or(0.0) } else { 0.0 },
            held: f32::from(held),
            seed,
            _pad0: 0.0,
        }
    }
}

fn ride(t: f32) -> f32 {
    let flowing = (t.min(COOL) - FLOW).max(0.0);
    let stopping = RIDE_STOP * (1.0 - (-(t - COOL).max(0.0) / RIDE_STOP).exp());
    RIDE * (flowing + stopping)
}

/// Lit like the scene, with a glow that ignores exposure so it reads at noon and at night. Blended,
/// out of the prepass (the baked rock under it writes the depth) and the shadow passes. No textures.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct LavaMaterial {
    #[uniform(100)]
    pub params: LavaParams,
}

impl Material for LavaMaterial {
    fn vertex_shader() -> ShaderRef {
        LAVA_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        LAVA_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::volcano::timeline::{END, weights};

    /// The crust rides on without a jump, never backwards, and stops as the lava cools.
    #[test]
    fn the_crust_rides_downstream_and_comes_to_rest() {
        assert_eq!(ride(FLOW), 0.0);
        let mut prev = 0.0;
        for i in 0..=8500 {
            let r = ride(END * i as f32 / 8500.0);
            assert!(r >= prev && r - prev < 0.05, "{prev} to {r}");
            prev = r;
        }
        assert!(ride(END) - ride(END - 1.0) < 0.01);
    }

    #[test]
    fn a_volcano_at_rest_always_has_the_same_uniform() {
        let rest = LavaParams::new(&Weights::REST, None, false, 0.3);
        assert_eq!(
            LavaParams::new(&weights(END, false), None, false, 0.3),
            rest
        );
        assert_eq!(
            (rest.crater, rest.front, rest.heat, rest.crust_ride),
            (0.0, 0.0, 0.0, 0.0)
        );
    }
}
