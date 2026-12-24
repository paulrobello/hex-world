//! A volcano's smoke, ash and embers: one mesh of quads per quality tier, shared by every volcano,
//! and one [`PlumeMaterial`] each, so a volcano's air is one draw and no particle is an entity.
//! Every particle carries when it is born and how it is thrown, and `assets/shaders/plume.wesl`
//! places it as a pure function of the eruption's seconds (the wisp's, of the shader clock).
//!
//! The mesh's attributes are data: POSITION the throw, NORMAL (birth s, life s, size m), UV_0 the
//! corner (±1, ±1), COLOR (kind, seed, strength, unused).
use bevy::{
    asset::RenderAssetUsages,
    camera::primitives::Aabb,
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
use hex_core::Axial;
use hex_render::{
    post::QualityTier,
    volcano::{CRATER_FLOOR, LIP_HEIGHT, LIP_RADIUS},
};

use super::timeline::{BURST, weights};
use crate::play::rise::hash01;

pub const PLUME_SHADER: &str = "shaders/plume.wesl";

/// Embers fall at this rate (m/s²); the shader's `GRAVITY`.
pub(super) const GRAVITY: f32 = 9.8;
/// The cone's foot (m from the vent), and its slope between the lip and there: the concave share and
/// its power, the rest falling evenly (`PROFILE` in `scripts/blender/kit/_volcano.py`).
const FOOT_RADIUS: f32 = 27.2;
const PROFILE: (f32, f32) = (0.76, 1.65);
/// How far from the vent the embers land (m); the tile's rim comes in to 32 m.
const LAND: (f32, f32) = (9.0, 28.0);
/// Seconds an ash puff lives. The shader's column height is reached over it.
const ASH_LIFE: (f32, f32) = (8.0, 11.0);
/// The last ash leaves the vent (s).
const ASH_UNTIL: f32 = 24.0;
/// One wisp puff's cycle (s): a whole number of them fits the shader clock's one-hour wrap.
const WISP_LIFE: f32 = 12.0;

/// What a quad is; the shader reads the discriminant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The ash column's billows.
    Ash = 0,
    /// The thin smoke of a resting volcano.
    Wisp = 1,
    /// Thrown sparks, which arc out and die on the slopes.
    Ember = 2,
    /// The lava fountain in the crater: large, short-lived gouts.
    Gout = 3,
}

/// One quad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    pub kind: Kind,
    /// An ember's or gout's velocity (m/s); a puff's place in the column, as a point of the unit
    /// disc (x, z) and its turn (y).
    pub throw: Vec3,
    /// Seconds into the eruption; a wisp's place in its cycle (0 to 1).
    pub birth: f32,
    /// Seconds it lives; an ember flies this long, then cools where it lies.
    pub life: f32,
    pub size: f32,
    pub seed: f32,
    pub strength: f32,
}

/// (ash puffs, wisp puffs, embers, gouts) on `tier`.
pub fn counts(tier: QualityTier) -> [u32; 4] {
    match tier {
        QualityTier::Low => [54, 12, 60, 24],
        QualityTier::Medium => [84, 16, 110, 36],
        QualityTier::High => [130, 22, 180, 48],
        QualityTier::Ultra => [180, 26, 260, 64],
    }
}

/// How large `tier` draws its ash puffs, so fewer still close the column.
fn ash_size(tier: QualityTier) -> f32 {
    match tier {
        QualityTier::Low => 1.3,
        QualityTier::Medium => 1.13,
        QualityTier::High | QualityTier::Ultra => 1.0,
    }
}

/// The cone's height (m above the tile) at `r` from the vent, outside its lip.
pub fn slope_height(r: f32) -> f32 {
    let u = ((r - LIP_RADIUS) / (FOOT_RADIUS - LIP_RADIUS)).clamp(0.0, 1.0);
    LIP_HEIGHT * (PROFILE.0 * (1.0 - u).powf(PROFILE.1) + (1.0 - PROFILE.0) * (1.0 - u))
}

/// Where an ember thrown at `v` is after `a` seconds, from the vent's own height (the crater floor).
pub fn flight(v: Vec3, a: f32) -> Vec3 {
    Vec3::new(
        v.x * a,
        CRATER_FLOOR + v.y * a - 0.5 * GRAVITY * a * a,
        v.z * a,
    )
}

/// An ember thrown up at `up` m/s toward bearing `a` to land `r` m from the vent on the cone's
/// slope: its velocity, and the seconds it flies.
fn throw_to(r: f32, a: f32, up: f32) -> (Vec3, f32) {
    let drop = CRATER_FLOOR - slope_height(r);
    let secs = (up + (up * up + 2.0 * GRAVITY * drop).sqrt()) / GRAVITY;
    let out = r / secs;
    (Vec3::new(a.cos() * out, up, a.sin() * out), secs)
}

/// Every particle of a volcano's air on `tier`.
pub fn particles(tier: QualityTier) -> Vec<Particle> {
    use std::f32::consts::TAU;
    let h = |i: u32, salt: u32| hash01(Axial::new(0, 0), i, salt);
    let [ash, wisp, embers, gouts] = counts(tier);
    let mut out = vec![];
    // Oldest last: seen from above, the head of the column is nearest the eye.
    for i in (0..ash).rev() {
        let u = (i as f32 + h(i, 1)) / ash as f32;
        // More of the ash comes early, while the vent throws hardest.
        let birth = BURST - 0.3 + (ASH_UNTIL - BURST) * u.powf(1.25);
        let a = TAU * (i as f32 * 0.618_034 + 0.12 * h(i, 2));
        let r = h(i, 3).sqrt();
        out.push(Particle {
            kind: Kind::Ash,
            throw: Vec3::new(a.cos() * r, h(i, 4), a.sin() * r),
            birth,
            life: ASH_LIFE.0 + (ASH_LIFE.1 - ASH_LIFE.0) * h(i, 5),
            size: ash_size(tier) * (0.8 + 0.45 * h(i, 6)),
            seed: h(i, 7),
            strength: weights(birth.max(BURST + 0.2), false).plume,
        });
    }
    for i in 0..wisp {
        let a = TAU * h(i, 11);
        out.push(Particle {
            kind: Kind::Wisp,
            throw: Vec3::new(a.cos() * h(i, 12), h(i, 13), a.sin() * h(i, 12)),
            birth: (i as f32 + 0.5 * h(i, 14)) / wisp as f32,
            life: WISP_LIFE,
            size: 0.8 + 0.4 * h(i, 15),
            seed: h(i, 16),
            strength: 1.0,
        });
    }
    for i in 0..gouts {
        let a = TAU * h(i, 21);
        let out_v = 1.0 + 2.4 * h(i, 22);
        let birth = BURST - 0.1 + 7.0 * (i as f32 + h(i, 23)) / gouts as f32;
        let strength = weights(birth.max(BURST + 0.2), false).embers;
        out.push(Particle {
            kind: Kind::Gout,
            throw: Vec3::new(
                a.cos() * out_v,
                (10.0 + 6.5 * h(i, 24)) * (0.6 + 0.4 * strength),
                a.sin() * out_v,
            ),
            birth,
            life: 1.5 + 0.6 * h(i, 25),
            size: 1.0 + 1.1 * h(i, 26),
            seed: h(i, 27),
            strength,
        });
    }
    for i in 0..embers {
        let a = TAU * h(i, 31);
        // Bursts, not a drizzle: births crowd into four throws.
        let u = (i as f32 + h(i, 32)) / embers as f32 * 4.0;
        let birth = BURST - 0.1 + 1.7 * (u.floor() + u.fract().powi(2));
        // They land on the slopes, inside the tile, most of them near the crater.
        let r = LAND.0 + (LAND.1 - LAND.0) * h(i, 33).powf(1.3);
        let (throw, life) = throw_to(r, a, 16.5 + 9.0 * h(i, 34));
        out.push(Particle {
            kind: Kind::Ember,
            throw,
            birth,
            life,
            size: 0.06 + 0.11 * h(i, 35) * h(i, 36),
            seed: h(i, 37),
            strength: 1.0,
        });
    }
    out
}

pub fn mesh(particles: &[Particle]) -> Mesh {
    let (mut pos, mut nor, mut uv, mut col, mut idx) = (vec![], vec![], vec![], vec![], vec![]);
    for (i, p) in particles.iter().enumerate() {
        let base = (i * 4) as u32;
        for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
            pos.push(p.throw.to_array());
            nor.push([p.birth, p.life, p.size]);
            uv.push(corner);
            col.push([p.kind as u32 as f32, p.seed, p.strength, 0.0]);
        }
        idx.extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx))
}

/// What the column, its lean and the embers can reach, in the entity's frame.
pub fn bounds() -> Aabb {
    Aabb::from_min_max(Vec3::new(-70.0, 0.0, -70.0), Vec3::new(70.0, 110.0, 70.0))
}

/// Smoke uniforms: the eruption's seconds (negative at rest), the wisp's pinned clock (negative: it
/// follows the shader's), the wisp's strength, and the octaves of noise the tier spends on the billows.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType, Reflect)]
pub struct PlumeParams {
    pub t: f32,
    pub clock: f32,
    pub smoke: f32,
    pub billow_octaves: u32,
}

impl PlumeParams {
    pub fn new(t: Option<f32>, held: bool, smoke: f32, tier: QualityTier) -> Self {
        Self {
            t: t.unwrap_or(-1.0),
            clock: if held { t.unwrap_or(0.0) } else { -1.0 },
            smoke,
            billow_octaves: match tier {
                QualityTier::Low => 2,
                QualityTier::Medium | QualityTier::High => 3,
                QualityTier::Ultra => 4,
            },
        }
    }
}

/// Marks a volcano's smoke entity.
#[derive(Component)]
pub struct VolcanoPlume;

/// Ash lit like the scene and embers that glow by themselves, in one premultiplied blend: ash covers
/// what is behind it, embers only add. Out of the prepass and the shadow passes. No textures.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct PlumeMaterial {
    #[uniform(100)]
    pub params: PlumeParams,
    #[storage(101, read_only, visibility(vertex))]
    pub wind: Handle<ShaderBuffer>,
}

impl Material for PlumeMaterial {
    fn vertex_shader() -> ShaderRef {
        PLUME_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        PLUME_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    /// Sorts after the lava the smoke stands over, and the blended water and mist beside it.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::volcano::timeline::{COOL, END};
    use QualityTier::*;

    #[test]
    fn a_lower_tier_draws_less_and_every_tier_draws_every_kind() {
        let n = [Low, Medium, High, Ultra].map(|t| particles(t).len());
        assert!(n[0] < n[1] && n[1] < n[2] && n[2] < n[3], "{n:?}");
        for t in [Low, Medium, High, Ultra] {
            assert!(counts(t).iter().all(|&c| c > 0));
            assert_eq!(particles(t).len() as u32, counts(t).iter().sum::<u32>());
            assert_eq!(particles(t), particles(t), "seeded, so captures replay");
        }
    }

    /// Nothing an eruption throws is left in the air when it ends, and no ash or ember is born
    /// before the burst.
    #[test]
    fn every_particle_is_gone_before_the_eruption_ends() {
        for p in particles(Ultra).iter().filter(|p| p.kind != Kind::Wisp) {
            assert!(p.birth >= BURST - 0.4 && p.birth < ASH_UNTIL + 0.1, "{p:?}");
            // The shader lets an ember cool for up to 1.5 s where it lands.
            assert!(p.birth + p.life + 1.5 < END, "{p:?}");
            if p.kind != Kind::Ash {
                assert!(p.birth + p.life + 1.5 < COOL + 1.0, "{p:?}");
            }
        }
        for p in particles(Ultra).iter().filter(|p| p.kind == Kind::Wisp) {
            assert!((0.0..1.0).contains(&p.birth));
            assert_eq!(3600.0 % p.life, 0.0, "the wrap of the shader clock shows");
        }
    }

    /// Embers clear the crater's lip, arc up over it and come down on the slopes, inside the tile.
    #[test]
    fn embers_land_on_the_slopes() {
        for p in particles(Ultra).iter().filter(|p| p.kind == Kind::Ember) {
            let end = flight(p.throw, p.life);
            let r = end.xz().length();
            assert!(
                (LAND.0 - 0.1..LAND.1 + 0.1).contains(&r),
                "lands {r} m out: {p:?}"
            );
            assert!((end.y - slope_height(r)).abs() < 0.1, "{end:?}");
            let top = flight(p.throw, p.throw.y / GRAVITY).y;
            assert!(top > LIP_HEIGHT + 4.0, "{top}");
            let over_lip = flight(p.throw, LIP_RADIUS / p.throw.xz().length()).y;
            assert!(over_lip > LIP_HEIGHT, "passes the lip at {over_lip}: {p:?}");
        }
    }

    #[test]
    fn the_smoke_is_one_mesh_of_quads() {
        let ps = particles(Medium);
        let m = mesh(&ps);
        assert_eq!(m.count_vertices(), ps.len() * 4);
        assert_eq!(m.indices().map(|i| i.len()), Some(ps.len() * 6));
    }
}
