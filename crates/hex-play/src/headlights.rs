//! Vehicle headlights (P4 open tunnels, owner 2026-11-14: "they will need them for the day night
//! cycle"). Each car and each engine carries a lamp rig built at runtime, so the approved vehicle
//! pieces stay as they are: small unlit lenses at the front and a soft additive beam on the road
//! ahead. No scene lights: the rig is two or three tiny meshes per vehicle.
//!
//! The rig shows when the vehicle's `lamps` level (published by the sim: 1 inside a tunnel,
//! ramping over `hex_sim::LAMP_RAMP` metres at each arch) or by night is above zero, and its beam
//! grows with the level. The level read here is `max(tunnel level, night factor)`: the sim keeps
//! publishing the tunnel level only, so it stays independent of the render clock.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use hex_render::hooks::{TimeOfDay, atmosphere};

use crate::cars::{CarKind, CarsView, PlayCar};
use crate::drive::{PLAYER_ID, PLAYER_KIND};
use crate::trains::{PlayStock, StockKind, TrainsView};
use crate::walk::WalkGround;

/// A lamp rig is shown above this level.
const SHOW_ABOVE: f32 = 0.02;

/// What a vehicle's rig is made of: where its lenses sit (forward x, up y, lateral z, metres from
/// the vehicle's origin on the road or rail top), and the beam's near and far width and length.
pub struct Rig {
    pub lenses: &'static [Vec3],
    pub lens_radius: f32,
    /// x of the vehicle's front, where the beam starts.
    pub front: f32,
    pub beam: (f32, f32, f32),
    pub near_alpha: f32,
}

const SEDAN: Rig = Rig {
    lenses: &[Vec3::new(2.10, 0.62, 0.62), Vec3::new(2.10, 0.62, -0.62)],
    lens_radius: 0.09,
    front: 2.14,
    beam: (1.7, 5.2, 11.0),
    near_alpha: 0.3,
};
const VAN: Rig = Rig {
    lenses: &[Vec3::new(2.45, 0.78, 0.74), Vec3::new(2.45, 0.78, -0.74)],
    lens_radius: 0.10,
    front: 2.49,
    beam: (1.9, 5.6, 12.0),
    near_alpha: 0.3,
};
const PICKUP: Rig = Rig {
    lenses: &[Vec3::new(2.36, 0.74, 0.70), Vec3::new(2.36, 0.74, -0.70)],
    lens_radius: 0.10,
    front: 2.40,
    beam: (1.8, 5.4, 11.5),
    near_alpha: 0.3,
};
/// The engine's single smokebox lamp, on the centreline.
const ENGINE: Rig = Rig {
    lenses: &[Vec3::new(4.40, 2.55, 0.0)],
    lens_radius: 0.17,
    front: 4.47,
    beam: (2.2, 7.0, 24.0),
    near_alpha: 0.28,
};

/// A vehicle's lamps level: its published tunnel level, raised to the night factor at `hour`.
/// At noon the night factor is exactly 0, so the tunnel level passes through unchanged.
pub fn lamps_level(tunnel: f32, hour: f32) -> f32 {
    tunnel.max(atmosphere(hour).night)
}

/// The rig of a car body.
pub fn car_rig(kind: CarKind) -> &'static Rig {
    match kind {
        CarKind::Sedan => &SEDAN,
        CarKind::Van => &VAN,
        CarKind::Pickup => &PICKUP,
    }
}

/// The rig of a train vehicle: only the engine carries one.
pub fn stock_rig(kind: StockKind) -> Option<&'static Rig> {
    (kind == StockKind::Engine).then_some(&ENGINE)
}

/// A vehicle that has been given its lamp rig (possibly none), so it is not visited again.
#[derive(Component)]
pub struct Headlights;

/// The parent of a vehicle's lenses and beam: hidden while the lamps are off.
#[derive(Component)]
pub struct HeadlightRig;

/// A rig's beam: scaled along its length by the lamps level.
#[derive(Component)]
pub struct HeadlightBeam;

/// How far (m) the player's beam mesh reaches now: it is made again when the ground ahead changes.
#[derive(Component)]
struct DriverReach(f32);

/// The shared lamp meshes and materials.
#[derive(Resource)]
pub struct HeadlightAssets {
    lens: Handle<StandardMaterial>,
    beam_mat: Handle<StandardMaterial>,
}

impl FromWorld for HeadlightAssets {
    fn from_world(world: &mut World) -> Self {
        let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
        Self {
            lens: mats.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.94, 0.74),
                unlit: true,
                ..default()
            }),
            beam_mat: mats.add(StandardMaterial {
                base_color: Color::WHITE,
                unlit: true,
                alpha_mode: AlphaMode::Add,
                double_sided: true,
                cull_mode: None,
                ..default()
            }),
        }
    }
}

/// A trapezoid on the ground in front of x = 0, `(near, far, length)` wide and long, warm white
/// rising from nothing at the front to `near_alpha` a quarter of the way out, then fading to nothing
/// at the far edge (vertex colours; the material is additive).
pub fn beam_mesh(front: f32, (near, far, length): (f32, f32, f32), near_alpha: f32) -> Mesh {
    const PEAK: f32 = 0.25;
    let warm = |a: f32| [1.0, 0.86, 0.55, a];
    let y = 0.03;
    let mid = near + (far - near) * PEAK;
    let positions = vec![
        [front, y, -near / 2.0],
        [front, y, near / 2.0],
        [front + length * PEAK, y, -mid / 2.0],
        [front + length * PEAK, y, mid / 2.0],
        [front + length, y, -far / 2.0],
        [front + length, y, far / 2.0],
    ];
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; 6]);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_COLOR,
        vec![
            warm(0.0),
            warm(0.0),
            warm(near_alpha),
            warm(near_alpha),
            warm(0.0),
            warm(0.0),
        ],
    );
    mesh.insert_indices(Indices::U32(vec![0, 2, 1, 1, 2, 3, 2, 4, 3, 3, 4, 5]));
    mesh
}

/// The length (m) of the beam in front of the car the player drives, seen from right behind it.
const DRIVER_BEAM: f32 = 20.0;

/// How far (m) either side of the centre line the ground must carry the player's beam.
const BEAM_SIDE: f32 = 1.2;
/// How far (m) the ground may stand off the beam's plane and still be lit by it.
const BEAM_LIFT: f32 = 0.5;

/// How far (m) ahead of the bumper the ground carries the beam of a car standing at `body`: the beam
/// is a flat sheet, which past a road's end or the map edge would hang in the air.
fn beam_reach(ground: &WalkGround, body: &Transform, front: f32) -> f32 {
    const STEP: f32 = 0.5;
    let lit = |x: f32| {
        [-BEAM_SIDE, 0.0, BEAM_SIDE].iter().all(|&z| {
            let p = body.transform_point(Vec3::new(front + x, 0.0, z));
            ground
                .ground(p.xz())
                .is_ok_and(|y| (y - p.y).abs() <= BEAM_LIFT)
        })
    };
    let steps = (DRIVER_BEAM / STEP) as usize;
    let n = (1..=steps).take_while(|&i| lit(i as f32 * STEP)).count();
    n as f32 * STEP
}

/// How much light (0 to about 1) the player's lamps, `lamp` metres either side of the centre line,
/// throw on the road `x` metres ahead of the bumper and `z` to the side, where the ground runs on for
/// `reach` metres: one pool a lamp, apart at the bumper and running together farther out.
fn driver_light(lamp: f32, x: f32, z: f32, reach: f32) -> f32 {
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let (centre, spread) = (lamp + 0.035 * x, 0.2 + 0.05 * x);
    let pool = |c: f32| (-0.5 * ((z - c) / spread).powi(2)).exp();
    let along = ease(x / 0.8) * (1.0 - ease((x - 2.0) / (DRIVER_BEAM - 2.0))).powf(1.3);
    let rim = 1.0 - ease((z.abs() / driver_half_width(lamp, x) - 0.7) / 0.3);
    (pool(-centre) + pool(centre)) * along * rim * ease((reach - x) / 2.0)
}

/// Half the width (m) of the player's beam `x` metres ahead of the bumper.
fn driver_half_width(lamp: f32, x: f32) -> f32 {
    lamp + 0.65 + 0.09 * x
}

/// The beams of the car the player drives, from x = 0: from its seat the straight edges of
/// [`beam_mesh`] read as a lit panel lying on the road, and one pool on the centre line as a single
/// lamp, so this is a pool for each lamp, fading to nothing on every side and by `reach` metres.
pub fn driver_beam_mesh(rig: &Rig, reach: f32) -> Mesh {
    const ALONG: u32 = 28;
    const ACROSS: u32 = 36;
    let lamp = rig.lenses[0].z.abs();
    let (mut positions, mut colours, mut indices) = (vec![], vec![], vec![]);
    for i in 0..=ALONG {
        // Closer rows near the bumper, where the light changes fastest and is seen from nearest.
        let x = DRIVER_BEAM * (i as f32 / ALONG as f32).powf(1.6);
        let half = driver_half_width(lamp, x);
        for j in 0..=ACROSS {
            let z = half * (2.0 * j as f32 / ACROSS as f32 - 1.0);
            positions.push([x, 0.03, z]);
            let light = driver_light(lamp, x, z, reach).min(1.0);
            colours.push([1.0, 0.86, 0.55, rig.near_alpha * light]);
        }
    }
    let row = ACROSS + 1;
    for i in 0..ALONG {
        for j in 0..ACROSS {
            let a = i * row + j;
            indices.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
        }
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(indices))
}

pub struct HeadlightsPlugin;

impl Plugin for HeadlightsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeadlightAssets>()
            .add_systems(Update, (attach, update).chain());
    }
}

fn spawn_rig(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    assets: &HeadlightAssets,
    vehicle: Entity,
    rig: &Rig,
    beam: Mesh,
    driver: bool,
) {
    let lens_mesh = meshes.add(Sphere::new(rig.lens_radius).mesh().ico(1).unwrap());
    let beam = meshes.add(beam);
    commands.entity(vehicle).with_children(|p| {
        p.spawn((HeadlightRig, Transform::IDENTITY, Visibility::Hidden))
            .with_children(|r| {
                for at in rig.lenses {
                    r.spawn((
                        Mesh3d(lens_mesh.clone()),
                        MeshMaterial3d(assets.lens.clone()),
                        Transform::from_translation(*at),
                        NotShadowCaster,
                    ));
                }
                let mut lit = r.spawn((
                    HeadlightBeam,
                    Mesh3d(beam),
                    MeshMaterial3d(assets.beam_mat.clone()),
                    // The beam starts at the vehicle's front: scale about it.
                    Transform::from_translation(Vec3::new(rig.front, 0.0, 0.0))
                        .with_scale(Vec3::splat(0.0)),
                    NotShadowCaster,
                ));
                if driver {
                    lit.insert(DriverReach(DRIVER_BEAM));
                }
            });
    });
}

/// Gives every new car and train vehicle its rig, hidden.
#[allow(clippy::too_many_arguments)]
fn attach(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    assets: Res<HeadlightAssets>,
    cars: Query<(Entity, &PlayCar), Without<Headlights>>,
    stock: Query<(Entity, &PlayStock), Without<Headlights>>,
    car_view: Res<CarsView>,
    train_view: Res<TrainsView>,
) {
    for (e, car) in &cars {
        // A placeholder car or one gone from the view is not given a rig.
        if let Some(p) = car_view.cars.iter().find(|p| p.id == car.0) {
            commands.entity(e).insert(Headlights);
            let rig = car_rig(p.kind);
            let beam = if p.id == PLAYER_ID {
                driver_beam_mesh(rig, DRIVER_BEAM)
            } else {
                beam_mesh(rig.front, rig.beam, rig.near_alpha)
            };
            spawn_rig(
                &mut commands,
                &mut meshes,
                &assets,
                e,
                rig,
                beam,
                p.id == PLAYER_ID,
            );
        }
    }
    for (e, s) in &stock {
        if let Some(p) = train_view.vehicles.iter().find(|p| p.id == s.0) {
            commands.entity(e).insert(Headlights);
            if let Some(rig) = stock_rig(p.kind) {
                let beam = beam_mesh(rig.front, rig.beam, rig.near_alpha);
                spawn_rig(&mut commands, &mut meshes, &assets, e, rig, beam, false);
            }
        }
    }
}

/// Shows each rig at its vehicle's lamps level and grows the beam with it, the player's no farther
/// than the ground ahead.
#[allow(clippy::too_many_arguments)]
fn update(
    tod: Option<Res<TimeOfDay>>,
    car_view: Res<CarsView>,
    train_view: Res<TrainsView>,
    ground: Option<Res<WalkGround>>,
    cars: Query<(&PlayCar, Option<&Transform>), Without<HeadlightBeam>>,
    stock: Query<&PlayStock>,
    mut rigs: Query<(&mut Visibility, &ChildOf, &Children), With<HeadlightRig>>,
    mut beams: Query<(&mut Transform, &Mesh3d, Option<&mut DriverReach>), With<HeadlightBeam>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if rigs.is_empty() {
        return;
    }
    let hour = tod.map_or_else(|| TimeOfDay::default().hour, |t| t.hour);
    let lamps: HashMap<(bool, u64), f32> = car_view
        .cars
        .iter()
        .map(|c| ((true, c.id), c.lamps))
        .chain(train_view.vehicles.iter().map(|v| ((false, v.id), v.lamps)))
        .collect();
    for (mut visibility, parent, children) in &mut rigs {
        let mut driven = None;
        let level = if let Ok((c, body)) = cars.get(parent.parent()) {
            driven = body.filter(|_| c.0 == PLAYER_ID);
            lamps.get(&(true, c.0))
        } else if let Ok(s) = stock.get(parent.parent()) {
            lamps.get(&(false, s.0))
        } else {
            None
        }
        .copied()
        .unwrap_or(0.0);
        let level = lamps_level(level, hour);
        let want = if level > SHOW_ABOVE {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        visibility.set_if_neq(want);
        if want == Visibility::Hidden {
            continue;
        }
        let level = level.clamp(0.0, 1.0);
        for child in children.iter() {
            let Ok((mut t, mesh, reach)) = beams.get_mut(child) else {
                continue;
            };
            let Some(mut reach) = reach else {
                t.scale = Vec3::splat(level);
                continue;
            };
            // The player's two pools only lengthen: narrowed, they would close up into one.
            t.scale = Vec3::new(level, 1.0, 1.0);
            let rig = car_rig(PLAYER_KIND);
            if let (Some(g), Some(body)) = (&ground, driven) {
                let now = beam_reach(g, body, rig.front);
                if reach.0 != now
                    && let Some(mut m) = meshes.get_mut(&mesh.0)
                {
                    reach.0 = now;
                    *m = driver_beam_mesh(rig, now);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cars::CarPose;
    use crate::trains::StockPose;

    /// Every lens sits inside its vehicle's bake-report extent (forward x, lateral half width,
    /// height), and the beam starts at the front.
    #[test]
    fn lenses_sit_on_the_vehicles_front() {
        let cases: [(&Rig, f32, f32, f32); 4] = [
            (&SEDAN, 2.142, 0.90, 1.42),
            (&VAN, 2.49, 1.08, 1.95),
            (&PICKUP, 2.405, 0.97, 1.78),
            (&ENGINE, 4.47, 1.42, 4.2),
        ];
        for (rig, front, half, high) in cases {
            assert!((rig.front - front).abs() < 0.01, "{front}");
            for l in rig.lenses {
                assert!(l.x <= rig.front && l.x > rig.front - 0.2, "{l}");
                assert!(l.z.abs() <= half && l.y > 0.0 && l.y < high, "{l}");
            }
        }
        assert!(stock_rig(StockKind::Carriage).is_none());
        assert!(stock_rig(StockKind::Engine).is_some());
    }

    #[test]
    fn the_beam_fades_to_nothing_ahead_of_the_front() {
        let m = beam_mesh(2.0, (1.7, 5.2, 11.0), 0.3);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions")
        };
        assert_eq!(p[0][0], 2.0);
        assert_eq!(p[4][0], 13.0);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) =
            m.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("colours")
        };
        assert_eq!((c[0][3], c[2][3], c[4][3]), (0.0, 0.3, 0.0));
    }

    #[test]
    fn the_drivers_beam_has_no_lit_edge() {
        let m = driver_beam_mesh(&SEDAN, DRIVER_BEAM);
        let (
            Some(bevy::mesh::VertexAttributeValues::Float32x3(p)),
            Some(bevy::mesh::VertexAttributeValues::Float32x4(c)),
        ) = (
            m.attribute(Mesh::ATTRIBUTE_POSITION),
            m.attribute(Mesh::ATTRIBUTE_COLOR),
        )
        else {
            panic!("positions and colours")
        };
        for (p, c) in p.iter().zip(c) {
            let half = driver_half_width(0.62, p[0]);
            let rim = p[0] < 0.01 || p[0] > DRIVER_BEAM - 0.01 || p[2].abs() > half - 0.01;
            assert!(!rim || c[3] < 1e-4, "{p:?} {c:?}");
        }
        let peak = c.iter().map(|c| c[3]).fold(0.0, f32::max);
        assert!((0.25..=0.3).contains(&peak), "{peak}");
    }

    /// The road the driver sees over the bonnet (from about 1.7 m ahead of the bumper) shows a pool
    /// in front of each lamp with a darker strip between, and the two have run together by 16 m.
    #[test]
    fn the_drivers_beam_is_a_pool_for_each_lamp() {
        for x in [1.7, 3.0, 5.0] {
            let lamp = driver_light(0.62, x, 0.62 + 0.035 * x, DRIVER_BEAM);
            let between = driver_light(0.62, x, 0.0, DRIVER_BEAM);
            assert!(between < 0.6 * lamp, "{x} m: {between} between, {lamp}");
            assert_eq!(lamp, driver_light(0.62, x, -0.62 - 0.035 * x, DRIVER_BEAM));
        }
        let (mid, lamp) = (
            driver_light(0.62, 16.0, 0.0, DRIVER_BEAM),
            driver_light(0.62, 16.0, 1.18, DRIVER_BEAM),
        );
        assert!(mid > 0.0 && mid >= 0.9 * lamp, "{mid} {lamp}");
    }

    #[test]
    fn the_drivers_beam_stops_where_the_ground_does() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let g = crate::walk::tests::world_at(
            &c,
            &[
                (0, 0, "road_straight", 0, 0),
                (1, 0, "road_straight", 0, 0),
                (0, 4, "road_straight", 0, 1),
            ],
        );
        let at = |x: f32, z: f32, y: f32, yaw: f32| {
            Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(-yaw))
        };
        let road = crate::cars::ROAD_SURFACE_Y;
        let apothem = hex_core::HEX_RADIUS * 0.75f32.sqrt();
        assert_eq!(beam_reach(&g, &at(0.0, 1.5, road, 0.0), 2.0), DRIVER_BEAM);
        // Two metres of road ahead of the bumper, then the map edge.
        let end = 3.0 * apothem;
        let near = beam_reach(&g, &at(end - 4.0, 0.0, road, 0.0), 2.0);
        assert!((1.5..=2.0).contains(&near), "{near} m");
        // Nose over the edge, as in a three-point turn there.
        let over = beam_reach(&g, &at(end - 1.0, 0.0, road, 0.0), 2.0);
        assert_eq!(over, 0.0);
    }

    /// Where the ground ends the beam stops short of it, and the pools before it stay as they were.
    #[test]
    fn the_drivers_beam_is_cut_short_not_squeezed() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let mut app = lamp_app(0.0, 0.0);
        let world = app.world_mut();
        world.insert_resource(crate::walk::tests::world_at(
            &c,
            &[(0, 0, "road_straight", 0, 0)],
        ));
        world.resource_mut::<CarsView>().cars[0].id = PLAYER_ID;
        let old: Vec<Entity> = world
            .query_filtered::<Entity, With<PlayCar>>()
            .iter(world)
            .collect();
        for e in old {
            world.despawn(e);
        }
        world.spawn((
            PlayCar(PLAYER_ID),
            Transform::from_xyz(0.0, crate::cars::ROAD_SURFACE_Y, 0.0),
        ));
        app.update();
        app.update();
        let world = app.world_mut();
        let (t, reach) = world
            .query::<(&Transform, &DriverReach)>()
            .single(world)
            .unwrap();
        assert_eq!(t.scale, Vec3::ONE);
        assert!(reach.0 > 5.0 && reach.0 < 12.0, "{}", reach.0);
        assert_eq!(driver_light(0.62, 8.0, 0.9, 8.0), 0.0);
        let (cut, whole) = (
            driver_light(0.62, 3.0, 0.7, 8.0),
            driver_light(0.62, 3.0, 0.7, DRIVER_BEAM),
        );
        assert_eq!(cut, whole);
    }

    fn lamp_app(tunnel: f32, hour: f32) -> App {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<HeadlightAssets>()
            .insert_resource(TimeOfDay {
                hour,
                ..TimeOfDay::default()
            })
            .insert_resource(CarsView {
                cars: vec![CarPose {
                    id: 7,
                    kind: CarKind::Sedan,
                    pos: [0.0, 0.0],
                    yaw: 0.0,
                    opacity: 1.0,
                    lamps: tunnel,
                }],
            })
            .insert_resource(TrainsView::default())
            .add_systems(Update, (attach, update).chain());
        app.world_mut().spawn(PlayCar(7));
        app.update();
        app.update();
        app
    }

    fn rig_state(app: &mut App) -> (Visibility, f32) {
        let vis = app
            .world_mut()
            .query_filtered::<&Visibility, With<HeadlightRig>>()
            .single(app.world())
            .copied()
            .unwrap();
        let scale = app
            .world_mut()
            .query_filtered::<&Transform, With<HeadlightBeam>>()
            .single(app.world())
            .unwrap()
            .scale
            .x;
        (vis, scale)
    }

    #[test]
    fn lamps_level_rises_with_night_outside_a_tunnel() {
        assert_eq!(lamps_level(0.0, 0.0), 1.0);
        let mut app = lamp_app(0.0, 0.0);
        assert_eq!(rig_state(&mut app), (Visibility::Inherited, 1.0));
        let evening: Vec<f32> = (0..=40)
            .map(|i| lamps_level(0.0, 16.0 + i as f32 * 0.1))
            .collect();
        assert!(
            evening.iter().any(|&l| l > 0.0 && l < 1.0),
            "the level ramps through dusk: {evening:?}"
        );
        assert!(evening.windows(2).all(|w| w[1] >= w[0]), "and never falls");
        assert!(
            lamps_level(0.3, 0.0) == 1.0,
            "night raises a lower tunnel level"
        );
    }

    #[test]
    fn lamps_level_is_one_inside_a_tunnel_at_noon() {
        assert_eq!(lamps_level(1.0, hex_render::hooks::NOON), 1.0);
        let mut app = lamp_app(1.0, hex_render::hooks::NOON);
        assert_eq!(rig_state(&mut app), (Visibility::Inherited, 1.0));
    }

    /// At noon the night factor is 0, so every tunnel level passes through bit for bit.
    #[test]
    fn noon_leaves_the_tunnel_level_unchanged() {
        for tunnel in [0.0_f32, 0.02, 0.37, 0.5, 1.0] {
            assert_eq!(
                lamps_level(tunnel, hex_render::hooks::NOON).to_bits(),
                tunnel.to_bits()
            );
        }
        let mut app = lamp_app(0.0, hex_render::hooks::NOON);
        assert_eq!(rig_state(&mut app).0, Visibility::Hidden);
    }

    #[test]
    fn headlight_meshes_cast_no_shadow() {
        let mut app = lamp_app(0.0, 0.0);
        let world = app.world_mut();
        let meshes: Vec<bool> = world
            .query_filtered::<Has<NotShadowCaster>, (With<Mesh3d>, With<ChildOf>)>()
            .iter(world)
            .collect();
        assert_eq!(meshes.len(), 3, "two lenses and a beam");
        assert!(meshes.iter().all(|&no_shadow| no_shadow));
    }

    /// A car with the lamps up shows its rig and its beam grows with the level; at zero the rig
    /// hides again. A carriage gets no rig at all.
    #[test]
    fn the_rig_follows_the_lamps_level() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<HeadlightAssets>()
            .insert_resource(CarsView {
                cars: vec![CarPose {
                    id: 7,
                    kind: CarKind::Sedan,
                    pos: [0.0, 0.0],
                    yaw: 0.0,
                    opacity: 1.0,
                    lamps: 1.0,
                }],
            })
            .insert_resource(TrainsView {
                vehicles: vec![StockPose {
                    id: 3,
                    train: 0,
                    kind: StockKind::Carriage,
                    pos: [0.0, 0.0],
                    yaw: 0.0,
                    lamps: 1.0,
                }],
            })
            .add_systems(Update, (attach, update).chain());
        app.world_mut().spawn(PlayCar(7));
        app.world_mut().spawn(PlayStock(3));
        app.update();
        app.update();
        let rig = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query_filtered::<(&Visibility, &Children), With<HeadlightRig>>();
            let rows: Vec<_> = q.iter(app.world()).map(|(v, c)| (*v, c.len())).collect();
            assert_eq!(rows.len(), 1, "one car rig, no carriage rig");
            rows[0]
        };
        let beam = |app: &mut App| {
            let mut q = app
                .world_mut()
                .query_filtered::<&Transform, With<HeadlightBeam>>();
            q.single(app.world()).unwrap().scale.x
        };
        assert_eq!(
            rig(&mut app),
            (Visibility::Inherited, 3),
            "two lenses and a beam"
        );
        assert_eq!(beam(&mut app), 1.0);
        app.world_mut().resource_mut::<CarsView>().cars[0].lamps = 0.5;
        app.update();
        assert_eq!(beam(&mut app), 0.5);
        app.world_mut().resource_mut::<CarsView>().cars[0].lamps = 0.0;
        app.update();
        assert_eq!(rig(&mut app).0, Visibility::Hidden);
    }
}
