//! Precipitation particles (P5): rain streaks and snow flakes, one mesh of camera-facing quads drawn
//! with one [`PrecipMaterial`] while it rains or snows, and no entity otherwise (clear weather is a
//! no-op: no entity, no mesh, no buffer). The vertex shader (`assets/shaders/precip.wesl`) places
//! each particle as a pure function of `globals.time` and the drawing view, so captures replay and
//! every view (orbit, walk, photo) gets its own box with no CPU work. The CPU builds the mesh only
//! on a (tier, reduced motion) change; intensity moves only a uniform (indices past `count ×
//! intensity` collapse). Particles inside a shelter die in the vertex stage: a complete tunnel bore
//! between its floor and crown, and the ceilings `data/pieces.ron` gives the bridges, viaducts and
//! station shelter (owner PQ4), the [`MAX_SHELTERS`] nearest the box anchor. Those boxes go into
//! the one shared shelter buffer (`hex_render::shelter::SHELTERS`), which the kit's lying snow and
//! wetness, the grass and the water's rain rings also read (owner PSQ1 O1), so [`sync`] keeps it
//! current whenever the world has shelters, falling weather or not (winter snow lies under a clear
//! sky). The material binds no texture.
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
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
use hex_render::{
    ActiveScenario, Scenario, SceneEntity, config::RenderConfig, post::QualityTier,
    precip::Precipitation,
};

use crate::play::rise::{ReducedMotion, hash01};
use crate::walk::{BoreBox, WalkGround};

pub const PRECIP_SHADER: &str = "shaders/precip.wesl";

/// Rain falls this fast (m/s), snow this fast; reduced motion halves both (owner PQ8 O1).
pub const RAIN_SPEED: f32 = 9.0;
pub const SNOW_SPEED: f32 = 1.1;
/// The share of the particles reduced motion keeps (owner PQ8 O1).
pub const REDUCED_SHARE: f32 = 0.25;
/// The most shelter boxes the shader tests (the buffer always holds this many; unused ones are empty).
pub use hex_render::shelter::MAX_SHELTERS;
/// Peak opacity of a streak and of a flake (first values, tuned at review).
const RAIN_ALPHA: f32 = 0.32;
const SNOW_ALPHA: f32 = 0.85;

/// (rain streaks, snow flakes) on `tier` (spec table, first values).
pub fn particle_cap(tier: QualityTier) -> (u32, u32) {
    match tier {
        QualityTier::Low => (2_000, 1_500),
        QualityTier::Medium => (4_000, 3_000),
        QualityTier::High => (8_000, 6_000),
        QualityTier::Ultra => (12_000, 9_000),
    }
}

/// The box's half size at the eye (m) on `tier`.
pub fn box_half(tier: QualityTier) -> f32 {
    match tier {
        QualityTier::Low => 20.0,
        QualityTier::Medium => 25.0,
        QualityTier::High | QualityTier::Ultra => 30.0,
    }
}

/// The (rain, snow) the mesh carries: the tier's cap, a quarter of it under reduced motion.
pub fn particle_counts(tier: QualityTier, reduced: bool) -> (u32, u32) {
    let (r, s) = particle_cap(tier);
    if reduced {
        let keep = |n: u32| (n as f32 * REDUCED_SHARE) as u32;
        (keep(r), keep(s))
    } else {
        (r, s)
    }
}

/// Particle uniforms: the intensities, the drawn counts, the box, the fall speeds and the shelters
/// in use. `rain_count` particles come first in the mesh, then `snow_count`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType, Reflect)]
pub struct PrecipParams {
    pub rain: f32,
    pub snow: f32,
    pub half: f32,
    pub speed_scale: f32,
    pub rain_count: u32,
    pub snow_count: u32,
    pub shelters: u32,
    pub rain_alpha: f32,
    pub snow_alpha: f32,
    pub _pad0: f32,
    pub _pad1: f32,
    pub _pad2: f32,
}

/// Rain and snow: lit like the scene (sun, IBL, exposure, fog), blended, out of the prepass and the
/// shadow passes, depth write off. Reads the shared wind (`hex_render::wind::KIT_WIND`) and the
/// bore boxes in the vertex stage; no textures.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct PrecipMaterial {
    #[uniform(100)]
    pub params: PrecipParams,
    #[storage(101, read_only, visibility(vertex))]
    pub wind: Handle<ShaderBuffer>,
    #[storage(102, read_only, visibility(vertex))]
    pub shelters: Handle<ShaderBuffer>,
}

impl Material for PrecipMaterial {
    fn vertex_shader() -> ShaderRef {
        PRECIP_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        PRECIP_SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    /// Sorts after the blended water (Low and Medium) it falls over, as the fall mist does.
    fn depth_bias(&self) -> f32 {
        1_000.0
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

/// One quad per particle: POSITION.x the particle's index (the shader places it; Bevy's vertex
/// input has no vertex index outside morph targets), UV_0 the corner (±1, ±1), COLOR the particle's
/// lattice seed (three uniform numbers in 0..1 and its phase). Rain first, then snow; seeded, so the same counts give the same mesh.
pub fn precip_mesh(rain: u32, snow: u32) -> Mesh {
    let n = (rain + snow) as usize;
    let (mut pos, mut uv, mut col, mut idx) = (
        Vec::with_capacity(4 * n),
        Vec::with_capacity(4 * n),
        Vec::with_capacity(4 * n),
        Vec::with_capacity(6 * n),
    );
    let cell = hex_core::Axial::new(0, 0);
    for i in 0..n as u32 {
        let h = |k: u32| hash01(cell, i, 0x7a1_000 + k);
        let seed = [h(1), h(2), h(3), h(4)];
        let base = i * 4;
        for corner in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]] {
            pos.push([i as f32, 0.0, 0.0]);
            uv.push(corner);
            col.push(seed);
        }
        idx.extend([base, base + 1, base + 2, base + 2, base + 1, base + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
    .with_inserted_indices(Indices::U32(idx))
}

/// `precip.wesl`'s particle placement, CPU twin: the particle at lattice `seed` (0..1 each) under
/// time `t`, wrapped into the box of half size `half` around `anchor`. It falls at `speed` and has
/// been carried `carried` (m, xz) by the wind: the wind field's own integrated drift
/// (`WindUniform` `a.zw + b.xy * t`), continuous in time, never a sampled gust times `t`. The
/// world-anchored lattice is what makes a particle's world position independent of the anchor
/// while it stays inside the box.
pub fn particle_position(
    seed: Vec3,
    t: f32,
    anchor: Vec3,
    half: f32,
    speed: f32,
    carried: Vec2,
) -> Vec3 {
    let size = 2.0 * half;
    let p = seed * size + Vec3::new(carried.x, -speed * t, carried.y);
    let rel = (p - anchor) / size + Vec3::splat(0.5);
    anchor + (rel - rel.floor() - Vec3::splat(0.5)) * size
}

/// Whether a particle at `p` is inside a shelter box (above its floor and under its ceiling, which
/// falls by `pitch` per metre off the axis, within its half width of the axis, between its ends):
/// `precip.wesl` `sheltered`.
pub fn sheltered(p: Vec3, shelters: &[BoreBox]) -> bool {
    shelters.iter().any(|b| {
        if p.y < b.floor || p.y > b.ceiling {
            return false;
        }
        let axis = b.b - b.a;
        let len = axis.length().max(1e-4);
        let d = axis / len;
        let rel = p.xz() - b.a;
        let along = rel.dot(d);
        let off = (rel.x * d.y - rel.y * d.x).abs();
        (0.0..=len).contains(&along) && off <= b.half && p.y <= b.ceiling - b.pitch * off
    })
}

/// The shelter boxes as the shared buffer holds them (`hex_render::shelter::words`): a count
/// header, then per box `(a.x, a.y, b.x, b.y)`, `(half, floor, ceiling, pitch)` and its plan bounds,
/// padded to [`MAX_SHELTERS`], then the surfaces' plan grid (`hex_render::shelter::GRID`).
pub fn shelter_data(shelters: &[BoreBox]) -> Vec<[f32; 4]> {
    let boxes: Vec<_> = shelters
        .iter()
        .map(|b| hex_render::shelter::ShelterBox {
            a: b.a,
            b: b.b,
            half: b.half,
            floor: b.floor,
            ceiling: b.ceiling,
            pitch: b.pitch,
        })
        .collect();
    hex_render::shelter::words(&boxes)
}

/// `precip.wesl`'s box anchor for a view at `eye` looking along `forward`: the eye for a walker,
/// up to [`ANCHOR_MAX`] m further down the view ray for a high camera.
pub fn box_anchor(eye: Vec3, forward: Vec3) -> Vec3 {
    eye + forward.normalize_or_zero() * (eye.y.max(0.0) * 0.5).min(ANCHOR_MAX)
}

/// How far down the view ray a high camera's box sits, at most (m): `precip.wesl` `ANCHOR_MAX`.
pub const ANCHOR_MAX: f32 = 60.0;

/// The [`MAX_SHELTERS`] shelters the shader tests: all of them when they fit, else those whose
/// axis passes nearest `anchor` in plan (the particle box around it is at most a few tens of metres,
/// so a far shelter holds no particle anyway). Stable: ties keep world order.
pub fn nearest_shelters(all: &[BoreBox], anchor: Vec3) -> Vec<BoreBox> {
    if all.len() <= MAX_SHELTERS {
        return all.to_vec();
    }
    let dist = |b: &BoreBox| {
        let p = anchor.xz();
        let axis = b.b - b.a;
        let t = ((p - b.a).dot(axis) / axis.length_squared().max(1e-8)).clamp(0.0, 1.0);
        (p - (b.a + axis * t)).length() - b.half
    };
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|&i, &j| dist(&all[i]).total_cmp(&dist(&all[j])));
    order.truncate(MAX_SHELTERS);
    order.sort_unstable();
    order.into_iter().map(|i| all[i]).collect()
}

/// Marks the particle entity.
#[derive(Component)]
pub struct PrecipParticles;

/// The particle entity, what its mesh was built for, its material and the boxes last written to the
/// shared shelter buffer (none at start: the buffer starts empty).
#[derive(Resource, Default)]
pub struct PlayPrecip {
    entity: Option<Entity>,
    built: Option<(QualityTier, bool)>,
    material: Option<Handle<PrecipMaterial>>,
    shelters: Vec<BoreBox>,
}

impl PlayPrecip {
    /// Whether the particle entity stands.
    pub fn drawn(&self) -> bool {
        self.entity.is_some()
    }
}

/// Look-dev scenarios draw weather; the gate scenes do not.
fn weathered(s: Scenario) -> bool {
    matches!(s, Scenario::Play | Scenario::Kit | Scenario::Water)
}

/// Keeps the shared shelter buffer on the boxes nearest the camera (rewritten only when they
/// change, in any weather), and exactly one particle entity while it rains or snows in a look-dev
/// scenario, none otherwise; rebuilds its mesh only on a (tier, reduced motion) change, and its
/// uniforms only when they change.
#[allow(clippy::too_many_arguments)]
pub fn sync(
    mut commands: Commands,
    active: Res<ActiveScenario>,
    precip: Option<Res<Precipitation>>,
    config: Res<RenderConfig>,
    reduced: Res<ReducedMotion>,
    ground: Option<Res<WalkGround>>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut state: ResMut<PlayPrecip>,
    alive: Query<(), With<PrecipParticles>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<PrecipMaterial>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    if state.entity.is_some_and(|e| !alive.contains(e)) {
        state.entity = None;
        state.built = None;
    }
    let all: Vec<BoreBox> = ground.as_deref().map_or(vec![], |g| g.shelters().collect());
    let anchor = cameras
        .iter()
        .find(|(c, _)| c.is_active)
        .map_or(Vec3::ZERO, |(_, t)| {
            box_anchor(t.translation(), t.forward().into())
        });
    let bores = nearest_shelters(&all, anchor);
    if bores != state.shelters {
        let data = shelter_data(&bores);
        let id = hex_render::shelter::SHELTERS.id();
        let written = buffers.get_mut(id).is_some_and(|mut buf| {
            buf.cast_slice_mut::<[f32; 4]>()
                .filter(|slot| slot.len() == data.len())
                .map(|slot| slot.copy_from_slice(&data))
                .is_some()
        });
        if !written {
            buffers
                .insert(id, ShaderBuffer::new(data, RenderAssetUsages::default()))
                .expect("fixed UUID");
        }
        state.shelters = bores.clone();
    }
    let p = precip.as_deref().copied().unwrap_or_default().clamped();
    let falling = p.rain_now() > 0.0 || p.snow > 0.0;
    if !falling || !weathered(active.0) {
        if let Some(e) = state.entity.take() {
            commands.entity(e).try_despawn();
        }
        state.built = None;
        return;
    }
    let key = (config.tier, reduced.0);
    let (rain_count, snow_count) = particle_counts(config.tier, reduced.0);
    let shelter_handle = hex_render::shelter::SHELTERS;
    let params = PrecipParams {
        rain: p.rain_now(),
        snow: p.snow,
        half: box_half(config.tier),
        speed_scale: if reduced.0 { 0.5 } else { 1.0 },
        rain_count,
        snow_count,
        shelters: bores.len().min(MAX_SHELTERS) as u32,
        rain_alpha: RAIN_ALPHA,
        snow_alpha: SNOW_ALPHA,
        ..default()
    };
    let material = state
        .material
        .get_or_insert_with(|| {
            materials.add(PrecipMaterial {
                params,
                wind: hex_render::wind::KIT_WIND,
                shelters: shelter_handle.clone(),
            })
        })
        .clone();
    if let Some(m) = materials.get(&material)
        && (m.params != params || m.shelters != shelter_handle)
        && let Some(mut m) = materials.get_mut(&material)
    {
        m.params = params;
        m.shelters = shelter_handle;
    }
    if state.built != Some(key) {
        if let Some(e) = state.entity.take() {
            commands.entity(e).try_despawn();
        }
        let e = commands
            .spawn((
                PrecipParticles,
                Mesh3d(meshes.add(precip_mesh(rain_count, snow_count))),
                MeshMaterial3d(material),
                Transform::IDENTITY,
                // The vertex shader places every particle off the mesh's resting bounds.
                NoFrustumCulling,
                NotShadowCaster,
                SceneEntity,
            ))
            .id();
        state.entity = Some(e);
        state.built = Some(key);
    }
}

pub struct PrecipPlugin;

impl Plugin for PrecipPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PlayPrecip>()
            .add_plugins(MaterialPlugin::<PrecipMaterial>::default())
            .add_systems(Update, sync);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(precip: Precipitation) -> App {
        let mut app = App::new();
        app.insert_resource(ActiveScenario(Scenario::Play))
            .insert_resource(RenderConfig::default())
            .init_resource::<ReducedMotion>()
            .init_resource::<PlayPrecip>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<PrecipMaterial>>()
            .init_resource::<Assets<ShaderBuffer>>()
            .insert_resource(precip)
            .add_systems(Update, sync);
        app
    }

    fn count(app: &mut App) -> usize {
        app.world_mut()
            .query_filtered::<(), With<PrecipParticles>>()
            .iter(app.world())
            .count()
    }

    #[test]
    fn no_entity_and_no_mesh_when_clear() {
        let mut a = app(Precipitation::default());
        for _ in 0..5 {
            a.update();
        }
        assert_eq!(count(&mut a), 0);
        assert!(a.world().resource::<Assets<Mesh>>().is_empty());
        assert!(a.world().resource::<Assets<PrecipMaterial>>().is_empty());
        assert!(a.world().resource::<Assets<ShaderBuffer>>().is_empty());
        // A storm alone rains; then clearing removes the entity again.
        a.insert_resource(Precipitation {
            storm: 0.5,
            ..default()
        });
        a.update();
        a.update();
        assert_eq!(count(&mut a), 1, "one entity while it rains");
        let meshes = a.world().resource::<Assets<Mesh>>().len();
        a.insert_resource(Precipitation {
            storm: 0.9,
            ..default()
        });
        a.update();
        assert_eq!(
            a.world().resource::<Assets<Mesh>>().len(),
            meshes,
            "an intensity change rebuilds nothing"
        );
        a.insert_resource(Precipitation::default());
        a.update();
        a.update();
        assert_eq!(count(&mut a), 0);
        // Fog alone draws no particles.
        a.insert_resource(Precipitation {
            fog: 1.0,
            ..default()
        });
        a.update();
        assert_eq!(count(&mut a), 0);
    }

    /// The shared shelter buffer the surfaces read follows the world's shelters in any weather:
    /// winter snow lies under a clear sky, and the platform under the roof must stay bare.
    #[test]
    fn the_shared_shelters_are_written_under_a_clear_sky() {
        use hex_core::{Axial, NetworkKind, Tunnel};
        let mut a = app(Precipitation::default());
        a.world_mut()
            .resource_mut::<Assets<ShaderBuffer>>()
            .insert(
                hex_render::shelter::SHELTERS.id(),
                hex_render::shelter::buffer(&[]),
            )
            .unwrap();
        let mut g = WalkGround::default();
        g.set_tunnels(&[Tunnel {
            a: Axial::new(0, 0),
            b: Axial::new(3, 0),
            dir: 0,
            cover: vec![Axial::new(1, 0), Axial::new(2, 0)],
            level: 1,
            kind: NetworkKind::Road,
        }]);
        let bore = g.bores().next().unwrap();
        a.insert_resource(g);
        a.update();
        assert_eq!(count(&mut a), 0, "no particles under a clear sky");
        let words = a
            .world()
            .resource::<Assets<ShaderBuffer>>()
            .get(&hex_render::shelter::SHELTERS)
            .unwrap()
            .cast_slice::<[f32; 4]>()
            .unwrap()
            .to_vec();
        assert_eq!(words, shelter_data(&[bore]));
        let mid = (bore.a + bore.b) * 0.5;
        let inside = Vec3::new(mid.x, bore.floor + 0.5, mid.y);
        assert!(sheltered(inside, &[bore]));
        assert_eq!(hex_render::shelter::cover(inside, &words), 1.0);
        let open = inside + Vec3::new(0.0, 0.0, bore.half + hex_render::shelter::FALL + 0.1);
        assert_eq!(hex_render::shelter::cover(open, &words), 0.0);
        // The world empties: the buffer goes back to open sky.
        a.insert_resource(WalkGround::default());
        a.update();
        let words = a
            .world()
            .resource::<Assets<ShaderBuffer>>()
            .get(&hex_render::shelter::SHELTERS)
            .unwrap()
            .cast_slice::<[f32; 4]>()
            .unwrap()
            .to_vec();
        assert_eq!(words[0][0].to_bits(), 0);
    }

    #[test]
    fn counts_scale_by_tier_and_low_is_cheapest() {
        use QualityTier::*;
        let caps = [Low, Medium, High, Ultra].map(particle_cap);
        for w in caps.windows(2) {
            assert!(w[0].0 < w[1].0 && w[0].1 < w[1].1, "{caps:?}");
        }
        for t in [Low, Medium, High, Ultra] {
            let (r, s) = particle_counts(t, true);
            assert_eq!(
                (r * 4, s * 4),
                particle_cap(t),
                "reduced motion keeps a quarter"
            );
        }
        assert!(
            [Low, Medium, High, Ultra]
                .map(box_half)
                .windows(2)
                .all(|w| w[0] <= w[1])
        );
    }

    #[test]
    fn the_particle_mesh_is_one_draw_of_quads() {
        let (r, s) = particle_cap(QualityTier::Medium);
        let m = precip_mesh(r, s);
        assert_eq!(m.count_vertices(), 4 * (r + s) as usize);
        assert_eq!(m.indices().map(|i| i.len()), Some(6 * (r + s) as usize));
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(col)) =
            m.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("colour");
        };
        assert!(col.iter().flatten().all(|v| (0.0..1.0).contains(v)));
        let again = precip_mesh(r, s);
        assert_eq!(
            again.attribute(Mesh::ATTRIBUTE_COLOR),
            m.attribute(Mesh::ATTRIBUTE_COLOR),
            "seeded"
        );
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("position");
        };
        assert_eq!(
            pos[4 * 17 + 3],
            [17.0, 0.0, 0.0],
            "x carries the particle index"
        );
    }

    #[test]
    fn particle_positions_are_a_pure_function_of_time_and_view() {
        let half = 25.0;
        let seeds: Vec<Vec3> = (0..500)
            .map(|i| {
                let h = |k| hash01(hex_core::Axial::new(0, 0), i, k);
                Vec3::new(h(1), h(2), h(3))
            })
            .collect();
        let drift = Vec2::new(1.5, -0.7);
        for t in [0.0, 1.3, 47.25, 600.0] {
            for anchor in [Vec3::ZERO, Vec3::new(12.0, 30.0, -4.0)] {
                for &s in &seeds {
                    let p = particle_position(s, t, anchor, half, RAIN_SPEED, drift * t);
                    assert_eq!(
                        p,
                        particle_position(s, t, anchor, half, RAIN_SPEED, drift * t)
                    );
                    let d = (p - anchor).abs();
                    assert!(
                        d.max_element() <= half + 1e-3,
                        "{p} out of the box at {anchor}"
                    );
                }
            }
            // A small camera move leaves every particle that stays inside both boxes where it was.
            let a0 = Vec3::new(3.0, 10.0, 3.0);
            let a1 = a0 + Vec3::new(0.4, -0.2, 0.3);
            for &s in &seeds {
                let p0 = particle_position(s, t, a0, half, SNOW_SPEED, drift * t);
                let p1 = particle_position(s, t, a1, half, SNOW_SPEED, drift * t);
                let inner = |p: Vec3, a: Vec3| (p - a).abs().max_element() < half - 1.0;
                if inner(p0, a0) && inner(p0, a1) {
                    assert!(p0.distance(p1) < 1e-3, "{p0} swam to {p1}");
                }
            }
        }
    }

    /// A changing wind (a gust, a season change) never jumps a particle: the carried distance is
    /// the wind field's integrated, re-anchored drift, so from one 60 Hz frame to the next each
    /// particle moves by at most its fall plus the wind's own step, away from a wrap.
    #[test]
    fn a_changing_wind_moves_each_particle_a_frame_step_at_most() {
        let half = 30.0;
        let anchor = Vec3::new(4.0, 12.0, -7.0);
        let seeds: Vec<Vec3> = (0..300)
            .map(|i| {
                let h = |k| hash01(hex_core::Axial::new(1, 0), i, k);
                Vec3::new(h(1), h(2), h(3))
            })
            .collect();
        // The wind's drift as hex_render::wind integrates it: the velocity changes every 2 s and
        // the base is re-anchored so the carried distance stays continuous.
        let velocity = |t: f32| {
            let k = (t / 2.0).floor();
            Vec2::new((k * 1.7).sin() * 6.0, (k * 0.9).cos() * 4.0)
        };
        let carried = |t: f32| {
            let (mut base, mut at) = (Vec2::ZERO, 0.0f32);
            while at + 2.0 <= t {
                base += velocity(at) * 2.0;
                at += 2.0;
            }
            base + velocity(at) * (t - at)
        };
        let dt = 1.0 / 60.0;
        for frame in 0..1200 {
            let t = frame as f32 * dt;
            let step = carried(t + dt) - carried(t);
            for &s in &seeds {
                let a = particle_position(s, t, anchor, half, RAIN_SPEED, carried(t));
                let b = particle_position(s, t + dt, anchor, half, RAIN_SPEED, carried(t + dt));
                let d = b - a;
                if d.abs().max_element() > half {
                    continue; // wrapped across the box
                }
                assert!(
                    d.length() <= RAIN_SPEED * dt + step.length() + 1e-3,
                    "t {t}: a particle jumped {d}"
                );
            }
        }
        let wgsl = include_str!("../../../assets/shaders/precip.wesl");
        assert!(
            wgsl.contains("precip_wind.a.zw + precip_wind.b.xy * t"),
            "the shader carries by the integrated drift"
        );
        assert!(
            !wgsl.contains("wind::sample("),
            "never a sampled gust times the time"
        );
    }

    fn bore() -> BoreBox {
        BoreBox {
            a: Vec2::new(0.0, 0.0),
            b: Vec2::new(30.0, 0.0),
            half: 3.4,
            floor: 0.0,
            ceiling: crate::walk::bore_crown(hex_core::NetworkKind::Road),
            pitch: 0.0,
        }
    }

    #[test]
    fn bores_match_the_walkers_tunnel_floors() {
        use hex_core::{Axial, NetworkKind, Tunnel};
        for (kind, crown) in [(NetworkKind::Road, 3.15), (NetworkKind::Rail, 5.0)] {
            let mut g = WalkGround::default();
            g.set_tunnels(&[Tunnel {
                a: Axial::new(0, 0),
                b: Axial::new(3, 0),
                dir: 0,
                cover: vec![Axial::new(1, 0), Axial::new(2, 0)],
                level: 1,
                kind,
            }]);
            let bores: Vec<_> = g.bores().collect();
            assert_eq!(bores.len(), 1);
            let b = bores[0];
            assert_eq!(b.floor, hex_core::LEVEL_STEP);
            assert!(
                (b.ceiling - b.floor - crown).abs() < 1e-5,
                "{kind:?}: {b:?}"
            );
            // Its corridor runs between the portal faces, inside the two portal cells' centres.
            assert!(b.a.x > 0.0 && b.b.x > b.a.x && b.half > 0.0, "{b:?}");
        }
    }

    #[test]
    fn particles_die_inside_a_bore_and_not_over_its_cover() {
        let bores = [bore()];
        assert!(sheltered(Vec3::new(10.0, 1.0, 0.5), &bores), "inside");
        assert!(
            sheltered(Vec3::new(10.0, 3.1, -3.0), &bores),
            "under the crown"
        );
        assert!(
            !sheltered(Vec3::new(10.0, 3.3, 0.0), &bores),
            "above the ceiling"
        );
        assert!(
            !sheltered(Vec3::new(10.0, 8.0, 0.0), &bores),
            "over the cover"
        );
        assert!(
            !sheltered(Vec3::new(10.0, 1.0, 4.0), &bores),
            "beside the bore"
        );
        assert!(
            !sheltered(Vec3::new(-1.0, 1.0, 0.0), &bores),
            "outside the face"
        );
        assert!(!sheltered(Vec3::new(10.0, 1.0, 0.0), &[]), "no bore");
        let data = shelter_data(&bores);
        assert_eq!(data.len(), hex_render::shelter::WORDS);
        assert_eq!(data[0][0].to_bits(), 1, "the count header");
        assert_eq!(data[2], [3.4, 0.0, 3.15, 0.0]);
        let wgsl = include_str!("../../../assets/shaders/precip.wesl");
        for needle in [
            "fn sheltered(",
            "p.y < lo.y || p.y > lo.z",
            "precip.shelters",
            "precip_shelters[1u + 3u * i]",
            "precip_shelters[2u + 3u * i]",
        ] {
            assert!(wgsl.contains(needle), "precip.wesl: {needle}");
        }
    }

    /// A gabled roof: the ceiling falls by `pitch` per metre off the axis, so a particle that is
    /// dry at the ridge is wet at the same height over the eaves (`precip.wesl` `sheltered`).
    #[test]
    fn a_pitched_ceiling_lowers_off_the_axis() {
        let roof = BoreBox {
            a: Vec2::new(-4.0, 0.0),
            b: Vec2::new(4.0, 0.0),
            half: 1.8,
            floor: 0.0,
            ceiling: 3.75,
            pitch: 0.9,
        };
        let roofs = [roof];
        assert!(
            sheltered(Vec3::new(0.0, 3.7, 0.0), &roofs),
            "under the ridge"
        );
        assert!(
            !sheltered(Vec3::new(0.0, 3.8, 0.0), &roofs),
            "over the ridge"
        );
        assert!(
            sheltered(Vec3::new(0.0, 2.3, 1.5), &roofs),
            "under the eaves' fall"
        );
        assert!(
            !sheltered(Vec3::new(0.0, 2.5, 1.5), &roofs),
            "the roof is lower there: 3.75 - 0.9 * 1.5 = 2.4"
        );
        assert!(
            !sheltered(Vec3::new(0.0, 1.0, 2.0), &roofs),
            "beside the roof"
        );
        assert!(
            !sheltered(Vec3::new(-4.5, 1.0, 0.0), &roofs),
            "past the end"
        );
        let data = shelter_data(&roofs);
        assert_eq!(data[2], [1.8, 0.0, 3.75, 0.9], "the shader reads the pitch");
        let wgsl = include_str!("../../../assets/shaders/precip.wesl");
        assert!(
            wgsl.contains("p.y <= lo.z - lo.w * off"),
            "the shader tests the same sloped ceiling"
        );
    }

    /// Over the particles a box holds, the CPU test and an independent point-in-roof test agree:
    /// none of the thousands of particles that fall through a pitched roof's box is dry above its
    /// underside, and every one under it is.
    #[test]
    fn particles_never_fall_under_a_ceiling() {
        let roof = BoreBox {
            a: Vec2::new(10.0, 4.0),
            b: Vec2::new(18.0, 4.0),
            half: 1.85,
            floor: 0.0,
            ceiling: 3.75,
            pitch: 0.9,
        };
        let roofs = [roof];
        let anchor = Vec3::new(14.0, 3.0, 4.0);
        let (mut under, mut above) = (0, 0);
        for i in 0..40_000 {
            let h = |k| hash01(hex_core::Axial::new(2, 1), i, k);
            let seed = Vec3::new(h(1), h(2), h(3));
            for t in [0.0, 0.7, 5.3] {
                let p = particle_position(seed, t, anchor, 20.0, RAIN_SPEED, Vec2::ZERO);
                let off = (p.z - 4.0).abs();
                let inside = (10.0..=18.0).contains(&p.x) && off <= 1.85 && p.y >= 0.0;
                let roof_y = 3.75 - 0.9 * off;
                let dry = sheltered(p, &roofs);
                assert_eq!(dry, inside && p.y <= roof_y, "{p}");
                if inside && p.y <= roof_y {
                    under += 1;
                } else if inside {
                    above += 1;
                }
            }
        }
        assert!(
            under > 100 && above > 100,
            "the sample covers both: {under} {above}"
        );
    }

    /// The shader reads at most [`MAX_SHELTERS`] boxes, the ones nearest the camera's box anchor,
    /// and the choice is stable and keeps every box when they fit.
    #[test]
    fn the_nearest_shelters_fill_the_cap() {
        let at = |x: f32| BoreBox {
            a: Vec2::new(x, 0.0),
            b: Vec2::new(x + 2.0, 0.0),
            half: 1.0,
            floor: 0.0,
            ceiling: 3.0,
            pitch: 0.0,
        };
        let few: Vec<BoreBox> = (0..MAX_SHELTERS).map(|i| at(i as f32 * 5.0)).collect();
        assert_eq!(nearest_shelters(&few, Vec3::new(500.0, 0.0, 0.0)), few);
        let many: Vec<BoreBox> = (0..MAX_SHELTERS + 20).map(|i| at(i as f32 * 5.0)).collect();
        let anchor = Vec3::new(many[40].a.x, 1.0, 0.0);
        let kept = nearest_shelters(&many, anchor);
        assert_eq!(kept.len(), MAX_SHELTERS);
        assert!(kept.contains(&many[40]), "the box under the anchor is kept");
        assert!(!kept.contains(&many[0]), "a far box is dropped");
        assert!(
            kept.windows(2).all(|w| w[0].a.x < w[1].a.x),
            "world order is kept"
        );
        assert_eq!(kept, nearest_shelters(&many, anchor), "stable");
        let eye = Vec3::new(3.0, 30.0, 4.0);
        let a = box_anchor(eye, Vec3::NEG_Y);
        assert_eq!(a, Vec3::new(3.0, 30.0 - ANCHOR_MAX.min(15.0), 4.0));
    }
}
