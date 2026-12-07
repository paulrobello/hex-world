//! The P6 lighthouse's runtime (PRD §15 P6, owner 2026-10-14): a lamp head that turns once every
//! [`BEAM_PERIOD_SECS`] and a beam that sweeps with it at dusk and night.
//!
//! - **Lamp.** A piece whose id starts with [`PIECE_PREFIX`] carries its lamp as the part node
//!   `<id>_lamp_lod<n>` (`hex_assets::part_mesh_name(id, LAMP_PART, lod)`), authored on its pivot.
//!   The kit spawns it under its LOD's body with a [`LighthouseLamp`], and [`spin_lamps`] turns it
//!   about its local +Y on the app clock, so `--clock fixed` shots are deterministic.
//! - **Beam.** A procedural mesh of crossed sheets along the lamp's local +X, faded by vertex alpha
//!   toward its far end and its edges, drawn unlit and additive by one shared `StandardMaterial`
//!   (no texture, no shader of its own, no shadow). Its strength is
//!   [`beam_intensity`] of the night factor. Nothing is spawned until that is first above 0, so
//!   the untouched noon default (every capture and thumbnail) draws exactly what it drew before.
use std::f32::consts::TAU;

use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
};

use crate::{
    config::RenderConfig,
    hooks::{TimeOfDay, atmosphere, smoothstep, surface_hooks},
    scene::SceneEntity,
};

/// Kit pieces whose id starts with this carry a lamp part.
pub const PIECE_PREFIX: &str = "lighthouse";
/// The lamp's part name: node and mesh `<id>_lamp_lod<n>`.
pub const LAMP_PART: &str = "lamp";
/// One full turn of the lamp, in seconds of the app clock.
pub const BEAM_PERIOD_SECS: f32 = 10.0;
/// Beam length (m) along the lamp's local +X.
pub const BEAM_LENGTH: f32 = 48.0;
/// Beam half-width (m) at the lamp and at the far end.
pub const BEAM_RADIUS_NEAR: f32 = 0.45;
pub const BEAM_RADIUS_FAR: f32 = 5.0;
/// Warm white, linear.
pub const BEAM_COLOR: Color = Color::linear_rgb(1.0, 0.86, 0.62);
/// The material alpha (the additive weight) at full night.
pub const BEAM_PEAK_ALPHA: f32 = 0.55;
/// Sheets about the beam axis, evenly spaced over a half turn.
const BEAM_SHEETS: usize = 3;
/// Vertex rows along the beam.
const BEAM_ROWS: usize = 6;

/// Whether kit piece `id` is a lighthouse (carries a lamp part).
pub fn is_lighthouse(id: &str) -> bool {
    id.starts_with(PIECE_PREFIX)
}

/// The lamp's yaw (radians, in [0, 2π)) at `t_secs` of the app clock: a constant angular speed of
/// one turn per [`BEAM_PERIOD_SECS`]. A non-finite time reads as 0. Callers holding a long-running
/// f64 clock reduce it modulo the period first, so precision does not decay over a session.
pub fn beam_yaw(t_secs: f32) -> f32 {
    if !t_secs.is_finite() {
        return 0.0;
    }
    let yaw = (t_secs / BEAM_PERIOD_SECS).rem_euclid(1.0) * TAU;
    if yaw >= TAU { 0.0 } else { yaw }
}

/// The beam's strength (0..1) for the night factor `night` (`Atmosphere::night`): exactly 0 by day
/// (at noon in particular), ramping smoothly to 1 by half night, so it already sweeps at dusk.
/// A non-finite value reads as 0.
pub fn beam_intensity(night: f32) -> f32 {
    if !night.is_finite() {
        return 0.0;
    }
    smoothstep(0.0, 0.5, night.clamp(0.0, 1.0))
}

/// A lighthouse's lamp: the node's rest transform in its parent's frame and its phase. It turns
/// about its local +Y. `beam` marks the one lamp entity per lighthouse (its LOD0, first primitive)
/// the beam hangs from, so a lamp drawn in several primitives or LODs still has one beam.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct LighthouseLamp {
    pub base: Transform,
    pub phase: f32,
    pub beam: bool,
}

/// The beam entity, a child of its lamp.
#[derive(Component, Clone, Copy, Debug)]
pub struct LighthouseBeam;

/// A beam lamp whose beam is spawned.
#[derive(Component, Clone, Copy, Debug)]
pub struct BeamAttached;

/// The shared beam mesh and material, made the first time a beam is needed, and the intensity the
/// material holds.
#[derive(Resource, Default)]
pub struct BeamState {
    assets: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    intensity: f32,
}

/// The lamp's local transform at `t_secs` (already reduced modulo the period).
pub fn lamp_transform(lamp: &LighthouseLamp, t_secs: f32) -> Transform {
    lamp.base * Transform::from_rotation(Quat::from_rotation_y(beam_yaw(t_secs) + lamp.phase))
}

pub fn spin_lamps(time: Res<Time>, mut lamps: Query<(&LighthouseLamp, &mut Transform)>) {
    let t = time
        .elapsed_secs_f64()
        .rem_euclid(f64::from(BEAM_PERIOD_SECS)) as f32;
    for (lamp, mut tf) in &mut lamps {
        *tf = lamp_transform(lamp, t);
    }
}

/// The material colour for intensity `i`: the warm white with the additive weight in alpha.
pub fn beam_color(i: f32) -> Color {
    BEAM_COLOR.with_alpha(BEAM_PEAK_ALPHA * i)
}

fn beam_material(i: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: beam_color(i),
        unlit: true,
        alpha_mode: AlphaMode::Add,
        double_sided: true,
        cull_mode: None,
        // Fog mixed into an additive output would add the fog colour as a smear.
        fog_enabled: false,
        ..default()
    }
}

/// The beam: `BEAM_SHEETS` sheets crossing on the +X axis, each a strip of `BEAM_ROWS` rows of
/// three vertices (edge, axis, edge). Vertex alpha is 0 on the edges and falls from 1 at the lamp
/// to 0 at [`BEAM_LENGTH`] on the axis, so the beam reads as a soft cone from any side.
pub fn beam_mesh() -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(BEAM_SHEETS * BEAM_ROWS * 3);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(BEAM_SHEETS * BEAM_ROWS * 3);
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(BEAM_SHEETS * BEAM_ROWS * 3);
    let mut indices: Vec<u16> = Vec::with_capacity(BEAM_SHEETS * (BEAM_ROWS - 1) * 12);
    for k in 0..BEAM_SHEETS {
        let a = std::f32::consts::PI * k as f32 / BEAM_SHEETS as f32;
        let side = Vec3::new(0.0, a.cos(), a.sin());
        let normal = Vec3::X.cross(side);
        let first = positions.len() as u16;
        for row in 0..BEAM_ROWS {
            let f = row as f32 / (BEAM_ROWS - 1) as f32;
            let r = BEAM_RADIUS_NEAR + (BEAM_RADIUS_FAR - BEAM_RADIUS_NEAR) * f;
            let axis = Vec3::X * (BEAM_LENGTH * f);
            let fade = (1.0 - f) * (1.0 - f);
            for (s, alpha) in [(-1.0, 0.0), (0.0, fade), (1.0, 0.0)] {
                positions.push((axis + side * (r * s)).to_array());
                normals.push(normal.to_array());
                colors.push([1.0, 1.0, 1.0, alpha]);
            }
        }
        for row in 0..(BEAM_ROWS - 1) as u16 {
            let r0 = first + row * 3;
            let r1 = r0 + 3;
            for c in 0..2u16 {
                let (a, b, c0, d) = (r0 + c, r0 + c + 1, r1 + c, r1 + c + 1);
                indices.extend_from_slice(&[a, c0, b, b, c0, d]);
            }
        }
    }
    Mesh::new(
        bevy::mesh::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(bevy::mesh::Indices::U16(indices))
}

/// The night factor the beam follows: the clock's, or the static `kit_hooks` night and dusk
/// verification values when those are stronger.
pub fn beam_night(tod: &TimeOfDay, config: &RenderConfig) -> f32 {
    atmosphere(tod.hour)
        .night
        .max(surface_hooks(config.kit_hooks)[2])
}

/// Keeps every beam on the night factor, and hangs a beam from each beam lamp once it is first
/// above 0. Does nothing while no beam is needed: no entity, mesh or material exists until then.
#[allow(clippy::too_many_arguments)]
pub fn sync_beams(
    mut commands: Commands,
    tod: Res<TimeOfDay>,
    config: Res<RenderConfig>,
    mut state: ResMut<BeamState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    lamps: Query<(Entity, &LighthouseLamp), Without<BeamAttached>>,
    mut beams: Query<&mut Visibility, With<LighthouseBeam>>,
) {
    let i = beam_intensity(beam_night(&tod, &config));
    if let Some((_, mat)) = state.assets.as_ref()
        && state.intensity != i
    {
        if let Some(mut m) = materials.get_mut(mat) {
            m.base_color = beam_color(i);
        }
        let want = if i > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        for mut v in &mut beams {
            if *v != want {
                *v = want;
            }
        }
        state.intensity = i;
    }
    if i <= 0.0 {
        return;
    }
    for (lamp, l) in &lamps {
        if !l.beam {
            continue;
        }
        let (mesh, mat) = state
            .assets
            .get_or_insert_with(|| (meshes.add(beam_mesh()), materials.add(beam_material(i))))
            .clone();
        state.intensity = i;
        commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(mat),
            Transform::IDENTITY,
            Visibility::Inherited,
            NotShadowCaster,
            NotShadowReceiver,
            LighthouseBeam,
            SceneEntity,
            ChildOf(lamp),
        ));
        commands.entity(lamp).insert(BeamAttached);
    }
}

pub struct LighthousePlugin;

impl Plugin for LighthousePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<BeamState>().add_systems(
            Update,
            (
                spin_lamps,
                sync_beams.after(crate::hooks::apply_night_emissive),
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::KitHooks,
        hooks::{DUSK, DaySpeed, NOON},
    };
    use bevy::time::{TimePlugin, TimeUpdateStrategy};
    use std::{f32::consts::FRAC_PI_2, time::Duration};

    #[test]
    fn beam_yaw_turns_once_per_period_at_a_constant_rate() {
        assert_eq!(beam_yaw(0.0), 0.0);
        assert!((beam_yaw(2.5) - FRAC_PI_2).abs() < 1e-5);
        assert!(beam_yaw(BEAM_PERIOD_SECS) < 1e-5);
        assert!((beam_yaw(BEAM_PERIOD_SECS + 2.5) - FRAC_PI_2).abs() < 1e-4);
        assert!((beam_yaw(-2.5) - 3.0 * FRAC_PI_2).abs() < 1e-5);
        // Constant angular speed: equal steps of time turn equal angles.
        let step = beam_yaw(0.1);
        for i in 0..99 {
            let t = i as f32 * 0.1;
            let d = (beam_yaw(t + 0.1) - beam_yaw(t)).rem_euclid(TAU);
            assert!((d - step).abs() < 1e-4, "t {t}: {d} vs {step}");
        }
        for t in [-1e-9, 1e6, 123.456, -77.0] {
            assert!((0.0..TAU).contains(&beam_yaw(t)), "{t}");
        }
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(beam_yaw(bad), 0.0);
        }
    }

    #[test]
    fn beam_intensity_is_zero_by_day_and_one_at_night() {
        assert_eq!(beam_intensity(0.0), 0.0);
        assert_eq!(beam_intensity(atmosphere(NOON).night), 0.0);
        assert_eq!(beam_intensity(1.0), 1.0);
        assert_eq!(beam_intensity(f32::NAN), 0.0);
        assert_eq!(beam_intensity(-1.0), 0.0);
        assert_eq!(beam_intensity(2.0), 1.0);
        let mut prev = 0.0;
        for i in 0..=100 {
            let v = beam_intensity(i as f32 / 100.0);
            assert!(v >= prev, "monotonic at {i}");
            prev = v;
        }
        let dusk = beam_intensity(atmosphere(DUSK).night);
        assert!(dusk > 0.3, "the beam already sweeps at dusk: {dusk}");
        assert_eq!(beam_intensity(atmosphere(0.0).night), 1.0);
    }

    /// Round the clock the beam fades in and out without a visible step.
    #[test]
    fn beam_intensity_ramps_smoothly_through_the_day() {
        let mut worst = 0.0_f32;
        for i in 0..2400 {
            let h = i as f32 * 0.01;
            let a = beam_intensity(atmosphere(h).night);
            let b = beam_intensity(atmosphere(h + 0.01).night);
            worst = worst.max((a - b).abs());
        }
        assert!(worst < 0.05, "largest step per 0.01 h: {worst}");
        assert_eq!(beam_intensity(atmosphere(10.0).night), 0.0);
        assert_eq!(beam_intensity(atmosphere(14.0).night), 0.0);
    }

    #[test]
    fn beam_mesh_fades_along_and_across_the_axis() {
        let m = beam_mesh();
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) =
            m.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("no vertex colour");
        };
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        assert_eq!(p.len(), BEAM_SHEETS * BEAM_ROWS * 3);
        for (pos, col) in p.iter().zip(c) {
            assert!((0.0..=BEAM_LENGTH + 1e-4).contains(&pos[0]));
            if pos[0] >= BEAM_LENGTH - 1e-4 {
                assert_eq!(col[3], 0.0, "faded out at the far end");
            }
            if pos[1].abs() + pos[2].abs() > 1e-4 {
                assert_eq!(col[3], 0.0, "faded out at the edges");
            }
        }
        assert!(c.iter().any(|col| col[3] == 1.0), "full at the lamp");
        let mat = beam_material(1.0);
        assert!(mat.unlit && mat.double_sided && !mat.fog_enabled);
        assert_eq!(mat.alpha_mode, AlphaMode::Add);
        assert!(mat.base_color_texture.is_none() && mat.emissive_texture.is_none());
    }

    fn app(tod: TimeOfDay) -> App {
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
                1.0 / 60.0,
            )))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(RenderConfig::default())
            .insert_resource(tod)
            .add_plugins(LighthousePlugin);
        app
    }

    fn midnight() -> TimeOfDay {
        TimeOfDay {
            hour: 0.0,
            ..TimeOfDay::default()
        }
    }

    fn lamp(app: &mut App, beam: bool) -> Entity {
        app.world_mut()
            .spawn((
                Transform::default(),
                LighthouseLamp {
                    base: Transform::from_xyz(0.0, 14.0, 0.0),
                    phase: 0.0,
                    beam,
                },
            ))
            .id()
    }

    fn census(app: &mut App) -> (usize, usize, usize) {
        let beams = app
            .world_mut()
            .query::<&LighthouseBeam>()
            .iter(app.world())
            .count();
        (
            beams,
            app.world().resource::<Assets<Mesh>>().len(),
            app.world().resource::<Assets<StandardMaterial>>().len(),
        )
    }

    /// No lighthouse in the world: nothing is spawned or allocated, even at night.
    #[test]
    fn no_lighthouse_spawns_nothing() {
        let mut app = app(midnight());
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(census(&mut app), (0, 0, 0));
    }

    /// A lighthouse at the untouched noon default draws exactly as before: no beam, no assets.
    #[test]
    fn noon_default_spawns_no_beam() {
        let mut app = app(TimeOfDay::default());
        lamp(&mut app, true);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(census(&mut app), (0, 0, 0));
    }

    /// At night one beam hangs from the beam lamp only (not from its other LODs' lamps), sharing
    /// one mesh and one material; back at day it hides and its material goes dark.
    #[test]
    fn night_hangs_one_beam_from_the_beam_lamp_and_day_hides_it() {
        let mut app = app(midnight());
        let lod0 = lamp(&mut app, true);
        let lod1 = lamp(&mut app, false);
        app.update();
        app.update();
        assert_eq!(census(&mut app), (1, 1, 1));
        let (parent, vis) = app
            .world_mut()
            .query_filtered::<(&ChildOf, &Visibility), With<LighthouseBeam>>()
            .single(app.world())
            .map(|(c, v)| (c.parent(), *v))
            .unwrap();
        assert_eq!(parent, lod0);
        assert_ne!(parent, lod1);
        assert_eq!(vis, Visibility::Inherited);
        let beam = app
            .world_mut()
            .query_filtered::<Entity, With<LighthouseBeam>>()
            .single(app.world())
            .unwrap();
        let e = app.world().entity(beam);
        assert!(e.contains::<NotShadowCaster>() && e.contains::<SceneEntity>());

        app.world_mut().resource_mut::<TimeOfDay>().hour = 10.0;
        app.update();
        assert_eq!(census(&mut app), (1, 1, 1), "no respawn, no new assets");
        assert_eq!(
            *app.world().entity(beam).get::<Visibility>().unwrap(),
            Visibility::Hidden
        );
        let mats = app.world().resource::<Assets<StandardMaterial>>();
        let (_, m) = mats.iter().next().unwrap();
        assert_eq!(m.base_color.alpha(), 0.0);

        app.world_mut().resource_mut::<TimeOfDay>().hour = 23.0;
        app.update();
        assert_eq!(
            *app.world().entity(beam).get::<Visibility>().unwrap(),
            Visibility::Inherited
        );
    }

    /// The `kit_hooks=night` verification variant lights the beam at the noon clock.
    #[test]
    fn night_hook_lights_the_beam() {
        let mut app = app(TimeOfDay::default());
        app.insert_resource(RenderConfig {
            kit_hooks: KitHooks::Night,
            ..RenderConfig::default()
        });
        lamp(&mut app, true);
        app.update();
        app.update();
        assert_eq!(census(&mut app).0, 1);
    }

    /// The lamp turns at one turn per period on the app clock: under a fixed 1/60 s step its yaw
    /// after N frames is `beam_yaw(elapsed)`, whatever the hour, and the base transform holds.
    #[test]
    fn lamp_spin_is_deterministic_on_a_fixed_clock() {
        let mut app = app(TimeOfDay {
            hour: NOON,
            auto: true,
            speed: DaySpeed::Min1,
        });
        let e = lamp(&mut app, false);
        for _ in 0..150 {
            app.update();
        }
        let elapsed = app.world().resource::<Time>().elapsed_secs_f64();
        assert!(elapsed > 2.0, "{elapsed}");
        let tf = *app.world().entity(e).get::<Transform>().unwrap();
        assert_eq!(tf.translation, Vec3::new(0.0, 14.0, 0.0));
        let fwd = tf.rotation * Vec3::X;
        let yaw = (-fwd.z).atan2(fwd.x).rem_euclid(TAU);
        let want = beam_yaw(elapsed as f32);
        let d = (yaw - want).abs();
        assert!(d.min(TAU - d) < 1e-4, "yaw {yaw} want {want}");
        assert!(fwd.y.abs() < 1e-6, "turns about +Y only");
    }
}
