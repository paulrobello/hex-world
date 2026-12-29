//! The ship's funnel smoke: puffs left behind where the funnel was, so the trail bends with her
//! track. At anchor her banked fire shows a thin thread; under way the puffs come thicker and
//! darker with the engine. The fixed tick gives them off ([`FunnelSmoke`]) and
//! `assets/shaders/funnel_smoke.wesl` raises, spreads and thins each by its age: one mesh of quads,
//! one draw, no textures. None under reduced motion.
use std::collections::VecDeque;

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoAutoAabb,
    light::NotShadowCaster,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        render_resource::{
            AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        },
        storage::ShaderBuffer,
    },
    shader::ShaderRef,
};
use hex_render::{ActiveScenario, AgentsPaused, Scenario, SceneEntity};

use super::{Boats, plan::BoatKind, plan::TICK_SECONDS, player::SHIP};
use crate::{
    boids::plan::cell_at,
    play::rise::{PlayRises, ReducedMotion, hash01},
    water::{WaterField, tiles::WATER_Y},
};

pub const SMOKE_SHADER: &str = "shaders/funnel_smoke.wesl";
/// The funnel's mouth (`anchor-prop-1`).
const FUNNEL: Vec3 = Vec3::new(-2.75, 6.0, 0.0);
/// Puffs in the air at once; the shader's array.
pub const PUFFS: usize = 40;
/// Seconds a puff lives; the shader's `LIFE`.
pub const LIFE: f32 = 7.0;
/// Seconds between puffs at anchor and at full speed.
const EVERY: (f32, f32) = (0.55, 0.2);
/// A puff's strength at anchor.
const BANKED: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Puff {
    at: Vec3,
    born: f32,
    strength: f32,
    /// The ship's way (m/s, world XZ) when it left her: it carries on a moment.
    way: Vec2,
}

/// The puffs in the air, on the tick clock.
#[derive(Resource, Default)]
pub struct FunnelSmoke {
    puffs: VecDeque<Puff>,
    now: f32,
    next: f32,
    drawn: Option<(Entity, Handle<SmokeMaterial>)>,
}

impl FunnelSmoke {
    /// One tick with the ship at `ship` (position, heading, speed, engine from -1 to 1).
    fn step(&mut self, ship: Option<(Vec3, Vec2, f32, f32)>) {
        self.now += TICK_SECONDS;
        while self
            .puffs
            .front()
            .is_some_and(|p| self.now - p.born >= LIFE)
        {
            self.puffs.pop_front();
        }
        let Some((at, h, speed, engine)) = ship else {
            return;
        };
        if self.now < self.next {
            return;
        }
        let work = engine.abs();
        self.next = self.now + EVERY.0 + (EVERY.1 - EVERY.0) * work;
        if self.puffs.len() == PUFFS {
            self.puffs.pop_front();
        }
        self.puffs.push_back(Puff {
            at: at + Vec3::new(h.x * FUNNEL.x, FUNNEL.y, h.y * FUNNEL.x),
            born: self.now,
            strength: BANKED + (1.0 - BANKED) * work,
            way: h * speed,
        });
        // Clear of the first tick's rounding, and exact for hours.
        if self.now > 3600.0 {
            let by = self.now;
            self.now = 0.0;
            self.next -= by;
            for p in &mut self.puffs {
                p.born -= by;
            }
        }
    }
}

/// Gives off this tick's smoke from the ship under way, else from the one at anchor.
pub fn tick(
    active: Res<ActiveScenario>,
    paused: Res<AgentsPaused>,
    reduced: Option<Res<ReducedMotion>>,
    rises: Option<Res<PlayRises>>,
    boats: Res<Boats>,
    mut smoke: ResMut<FunnelSmoke>,
) {
    if active.0 != Scenario::Play || reduced.is_some_and(|r| r.0) {
        smoke.puffs.clear();
        return;
    }
    if paused.0 {
        return;
    }
    let mine = boats.player().filter(|b| b.kind == BoatKind::Ship);
    let taken = boats.player().and_then(|b| b.taken) == Some(SHIP);
    let ship = match (mine, boats.plan.ship) {
        (Some(b), _) => Some((b.pos, b.heading, b.speed, b.engine)),
        (None, Some((p, h))) if !taken && rises.is_none_or(|r| r.settled_cell(cell_at(p))) => {
            Some((p, h, 0.0, 0.0))
        }
        _ => None,
    };
    let ship = ship.map(|(p, h, v, e)| {
        let y = boats
            .plan
            .cells
            .get(&cell_at(p))
            .map_or(WATER_Y, |c| c.field().level());
        (Vec3::new(p.x, y, p.y), h, v, e)
    });
    smoke.step(ship);
}

#[derive(Clone, Copy, Debug, PartialEq, ShaderType, Reflect)]
pub struct SmokeParams {
    /// Where each puff was given off, and its age (s): [`LIFE`] and over draws nothing.
    pub at: [Vec4; PUFFS],
    /// The ship's way then (m/s, xz), its strength and its seed.
    pub how: [Vec4; PUFFS],
}

/// Smoke lit like the scene, blended over it. Out of the prepass and the shadow passes.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct SmokeMaterial {
    #[uniform(100)]
    pub params: SmokeParams,
    #[storage(101, read_only, visibility(vertex, fragment))]
    pub wind: Handle<ShaderBuffer>,
}

impl Material for SmokeMaterial {
    fn vertex_shader() -> ShaderRef {
        SMOKE_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SMOKE_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Sorts after the water, which is drawn blended.
    fn depth_bias(&self) -> f32 {
        2_000.0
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
        // The quads face the camera in the vertex shader, so either winding may face it.
        descriptor.primitive.cull_mode = None;
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// [`PUFFS`] quads: POSITION the puff's index, UV_0 its corner.
fn mesh() -> Mesh {
    let (mut pos, mut uv, mut idx) = (vec![], vec![], vec![]);
    for i in 0..PUFFS as u32 {
        for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0f32]] {
            pos.push([i as f32, 0.0, 0.0]);
            uv.push(corner);
        }
        let b = i * 4;
        idx.extend([b, b + 1, b + 2, b + 2, b + 1, b + 3]);
    }
    let n = pos.len();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0f32]; n])
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx))
}

/// Draws the puffs, farthest first.
pub fn draw(
    mut commands: Commands,
    active: Res<ActiveScenario>,
    fixed: Res<Time<Fixed>>,
    paused: Res<AgentsPaused>,
    cams: Query<&GlobalTransform, hex_render::post::GameCamera>,
    alive: Query<(), With<MeshMaterial3d<SmokeMaterial>>>,
    mut smoke: ResMut<FunnelSmoke>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SmokeMaterial>>,
) {
    if active.0 != Scenario::Play || smoke.puffs.is_empty() {
        if let Some((e, _)) = smoke.drawn.take() {
            commands.entity(e).try_despawn();
        }
        return;
    }
    let ahead = if paused.0 {
        0.0
    } else {
        fixed.overstep_fraction() * TICK_SECONDS
    };
    let eye = cams.iter().next().map_or(Vec3::ZERO, |t| t.translation());
    let mut puffs: Vec<Puff> = smoke.puffs.iter().copied().collect();
    puffs.sort_by(|a, b| {
        b.at.distance_squared(eye)
            .total_cmp(&a.at.distance_squared(eye))
    });
    let mut params = SmokeParams {
        at: [Vec4::new(0.0, 0.0, 0.0, LIFE); PUFFS],
        how: [Vec4::ZERO; PUFFS],
    };
    for (i, p) in puffs.iter().enumerate() {
        let seed = hash01(hex_core::Axial::new(0, 0), (p.born * 20.0) as i32 as u32, 3);
        params.at[i] = p.at.extend((smoke.now + ahead - p.born).max(0.0));
        params.how[i] = Vec4::new(p.way.x, p.way.y, p.strength, seed);
    }
    if let Some((e, h)) = &smoke.drawn
        && alive.contains(*e)
    {
        if let Some(mut m) = materials.get_mut(h) {
            m.params = params;
        }
        return;
    }
    let material = materials.add(SmokeMaterial {
        params,
        wind: hex_render::wind::KIT_WIND,
    });
    let e = commands
        .spawn((
            Mesh3d(meshes.add(mesh())),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            // The vertex shader puts the puffs where they are in the world.
            bevy::camera::visibility::NoFrustumCulling,
            NoAutoAabb,
            NotShadowCaster,
            SceneEntity,
        ))
        .id();
    smoke.drawn = Some((e, material));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puffs_stay_where_the_funnel_was_and_thicken_with_the_engine() {
        let run = |engine: f32| {
            let mut s = FunnelSmoke::default();
            for n in 0..400 {
                let x = n as f32 * 0.25;
                s.step(Some((Vec3::new(x, -1.4, 0.0), Vec2::X, 5.0, engine)));
            }
            s
        };
        let (slow, full) = (run(0.0), run(1.0));
        assert!(slow.puffs.len() * 2 < full.puffs.len());
        assert!(full.puffs.len() <= PUFFS && LIFE / EVERY.1 <= PUFFS as f32);
        assert!(slow.puffs[0].strength < full.puffs[0].strength);
        assert!(full.puffs.iter().all(|p| p.at.y == 4.6));
        assert!(full.puffs.back().unwrap().at.x - full.puffs[0].at.x > 30.0);
        // Gone when the ship is, once the last has thinned out.
        let mut s = full;
        for _ in 0..(LIFE / TICK_SECONDS) as usize + 1 {
            s.step(None);
        }
        assert!(s.puffs.is_empty());
    }

    #[test]
    fn the_shader_has_the_same_puffs() {
        let shader = include_str!("../../../../assets/shaders/funnel_smoke.wesl");
        assert!(shader.contains(&format!("array<vec4<f32>, {PUFFS}>")));
        assert!(shader.contains(&format!("const LIFE: f32 = {LIFE:?};")));
    }
}
