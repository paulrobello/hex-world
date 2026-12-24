//! Vehicle headlights (P4 open tunnels, owner 2026-11-14: "they will need them for the day night
//! cycle"). Each car and each engine carries a lamp rig built at runtime, so the approved vehicle
//! pieces stay as they are: small unlit lenses at the front and a soft additive beam on the road
//! ahead. No scene lights: the rig is two or three tiny meshes per vehicle.
//!
//! The rig shows when the vehicle's `lamps` level (published by the sim: 1 inside a tunnel,
//! ramping over `hex_sim::LAMP_RAMP` metres at each arch) or by night is above zero, and its beam
//! grows with the level. The level read here is `max(tunnel level, night factor)`: the sim keeps
//! publishing the tunnel level only, so it stays independent of the render clock.
//!
//! On a flat, clear road a beam is a flat sheet. Over a ramp or a level crossing's raised deck it is
//! laid on the ground, and where another vehicle stands in it, it ends there ([`Laid`]).

use std::collections::HashMap;
use std::sync::LazyLock;

use bevy::{
    asset::{AssetEventSystems, RenderAssetUsages},
    camera::visibility::VisibilitySystems,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use hex_render::hooks::{TimeOfDay, atmosphere};

use crate::cars::{CarKind, CarPose, CarsView, PlayCar, ROAD_SURFACE_Y};
use crate::drive::PLAYER_ID;
use crate::trains::{PlayStock, RAIL_TOP_Y, StockKind, StockPose, TrainsView};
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
/// The engine's single lamp, on the centreline, half sunk in the smokebox door (its face is at
/// x = 3.55, `scripts/blender/kit/train_engine.py`), well behind the buffers where the beam starts.
const ENGINE: Rig = Rig {
    lenses: &[Vec3::new(3.60, 2.55, 0.0)],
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

/// Where along a traffic beam its light is strongest, as a share of its length.
const PEAK: f32 = 0.25;
/// How far (m) a beam's sheet lies above what it lights.
const LIFT: f32 = 0.03;
/// The colour of the light at strength `a`.
fn warm(a: f32) -> [f32; 4] {
    [1.0, 0.86, 0.55, a]
}

/// A trapezoid on the ground from x = 0 (the rig puts it at the vehicle's front), `(near, far,
/// length)` wide and long, warm white rising from nothing at the front to `near_alpha` a quarter of the way out, then fading to nothing
/// at the far edge (vertex colours; the material is additive).
pub fn beam_mesh((near, far, length): (f32, f32, f32), near_alpha: f32) -> Mesh {
    let y = LIFT;
    let mid = near + (far - near) * PEAK;
    let positions = vec![
        [0.0, y, -near / 2.0],
        [0.0, y, near / 2.0],
        [length * PEAK, y, -mid / 2.0],
        [length * PEAK, y, mid / 2.0],
        [length, y, -far / 2.0],
        [length, y, far / 2.0],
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
/// How far (m) the ground may stand off the road's height and still be lit, and the highest step a
/// beam climbs: the face of a cliff to the next level ends it.
const BEAM_LIFT: f32 = 0.5;

/// How far (m) ahead of the bumper the ground carries the beam of a car standing at `body`: past a
/// road's end or the map edge it would hang in the air.
fn beam_reach(ground: &WalkGround, body: &Transform, front: f32) -> f32 {
    const STEP: f32 = 0.5;
    let lit = |x: f32| {
        [-BEAM_SIDE, 0.0, BEAM_SIDE].iter().all(|&z| {
            let p = body.transform_point(Vec3::new(front + x, 0.0, z));
            let road = ground.ride_car(p.xz(), ROAD_SURFACE_Y, body.translation.xz());
            ground
                .ground(p.xz())
                .is_ok_and(|y| (y - road).abs() <= BEAM_LIFT)
        })
    };
    let steps = (DRIVER_BEAM / STEP) as usize;
    let n = (1..=steps).take_while(|&i| lit(i as f32 * STEP)).count();
    n as f32 * STEP
}

/// How much light (0 to about 1) a car's two lamps, `lamp` metres either side of the centre line,
/// throw on the road `x` metres ahead of the bumper and `z` to the side, in a beam `length` metres
/// long: one pool a lamp, apart at the bumper and running together farther out.
fn twin_light(lamp: f32, length: f32, x: f32, z: f32) -> f32 {
    let (centre, spread) = (lamp + 0.035 * x, 0.2 + 0.05 * x);
    let pool = |c: f32| (-0.5 * ((z - c) / spread).powi(2)).exp();
    let along = ease(x / 0.8) * (1.0 - ease((x - 2.0) / (length - 2.0))).powf(1.3);
    let rim = 1.0 - ease((z.abs() / twin_half_width(lamp, x) - 0.7) / 0.3);
    (pool(-centre) + pool(centre)) * along * rim
}

/// 0 up to 0, 1 from 1 on, smooth between.
fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Half the width (m) of a car's beam `x` metres ahead of the bumper.
fn twin_half_width(lamp: f32, x: f32) -> f32 {
    lamp + 0.65 + 0.09 * x
}

/// The outline of a beam from x = 0, and its strength.
struct Pool {
    /// Half its width (m) at the bumper and at the far end.
    half: (f32, f32),
    length: f32,
    alpha: f32,
    across: usize,
    /// A car's: how far (m) each lamp is from the centre line. The engine has one lamp, on it.
    lamp: Option<f32>,
    /// The rows of its mesh on flat road, and laid on the ground.
    flat: Rows,
    close: Rows,
}

/// The rows of a beam's mesh (m ahead of the bumper), and the light at each of their vertices, worked
/// out once: in moving traffic most beams are made again every frame.
#[derive(Default)]
struct Rows {
    at: Vec<f32>,
    light: Vec<f32>,
}

/// The beams of the sedan, van and pickup in traffic, of the same three driven by the player, and of
/// the engine.
static POOLS: LazyLock<[Pool; 7]> = LazyLock::new(|| {
    [
        Pool::of(&SEDAN, false),
        Pool::of(&VAN, false),
        Pool::of(&PICKUP, false),
        Pool::of(&SEDAN, true),
        Pool::of(&VAN, true),
        Pool::of(&PICKUP, true),
        Pool::of(&ENGINE, false),
    ]
});

/// The beam of a car body, the player's or one in traffic.
fn car_pool(kind: CarKind, driver: bool) -> &'static Pool {
    let i = match kind {
        CarKind::Sedan => 0,
        CarKind::Van => 1,
        CarKind::Pickup => 2,
    };
    &POOLS[if driver { i + 3 } else { i }]
}

impl Pool {
    /// The beam of `rig`: a pool for each lamp of a car, longer and finer for the one the player drives,
    /// which is seen from right behind it, and [`beam_mesh`] for the engine.
    fn of(rig: &Rig, driver: bool) -> Self {
        let (near, far, length) = rig.beam;
        let engine = Self {
            half: (near / 2.0, far / 2.0),
            length,
            alpha: rig.near_alpha,
            across: 16,
            lamp: None,
            flat: Rows::default(),
            close: Rows::default(),
        };
        if rig.lenses.len() < 2 {
            return engine.with_rows(vec![0.0, length * PEAK, length]);
        }
        let lamp = rig.lenses[0].z.abs();
        let (length, along, across) = if driver {
            (DRIVER_BEAM, 28, 36)
        } else {
            (length, 12, 20)
        };
        // Closer rows near the bumper, where the light changes fastest.
        let rows = (0..=along).map(|i| length * (i as f32 / along as f32).powf(1.6));
        Self {
            half: (twin_half_width(lamp, 0.0), twin_half_width(lamp, length)),
            length,
            across,
            lamp: Some(lamp),
            ..engine
        }
        .with_rows(rows.collect())
    }

    /// Lit over `rows`, and over the same with more between them, so that none are farther apart than
    /// `ROW`: laid on the ground, a longer step would cut under the edge of a crossing's deck.
    fn with_rows(mut self, rows: Vec<f32>) -> Self {
        const ROW: f32 = 0.2;
        let mut close = vec![rows[0]];
        for w in rows.windows(2) {
            let n = ((w[1] - w[0]) / ROW).ceil().max(1.0) as usize;
            close.extend((1..=n).map(|k| w[0] + (w[1] - w[0]) * k as f32 / n as f32));
        }
        let lit = |at: Vec<f32>| {
            let vertices = at
                .iter()
                .flat_map(|&x| (0..=self.across).map(move |j| (x, j)));
            let light = vertices
                .map(|(x, j)| self.light(x, self.side(j, x)))
                .collect();
            Rows { at, light }
        };
        (self.flat, self.close) = (lit(rows), lit(close));
        self
    }

    /// The beam on clear, flat road, out by `reach` metres. A car's has no straight edge: from the
    /// driver's seat one reads as a lit panel lying on the road, and a pool on the centre line as a
    /// single lamp.
    fn sheet(&self, rig: &Rig, reach: f32) -> Mesh {
        if self.lamp.is_none() {
            return beam_mesh(rig.beam, rig.near_alpha);
        }
        self.mesh(
            &self.flat,
            &vec![self.length; self.across + 1],
            reach,
            |_, _, x, z| Vec3::new(x, LIFT, z),
        )
    }

    /// Where column `j` runs `x` metres ahead: every column is a straight ray from the bumper.
    fn side(&self, j: usize, x: f32) -> f32 {
        let half = self.half.0 + (self.half.1 - self.half.0) * x / self.length;
        half * (2.0 * j as f32 / self.across as f32 - 1.0)
    }

    /// The light at `(x, z)`, as a share of `alpha` before it is capped at all of it.
    fn light(&self, x: f32, z: f32) -> f32 {
        match self.lamp {
            Some(lamp) => twin_light(lamp, self.length, x, z),
            None if x <= self.length * PEAK => x / (self.length * PEAK),
            None => (self.length - x) / (self.length * (1.0 - PEAK)),
        }
    }

    /// The beam's mesh over `rows`, each column no longer than its entry in `cuts`, its light out by
    /// `reach` metres: `place(row, column, x, z)` puts each vertex.
    fn mesh(
        &self,
        rows: &Rows,
        cuts: &[f32],
        reach: f32,
        place: impl Fn(usize, usize, f32, f32) -> Vec3,
    ) -> Mesh {
        let count = rows.light.len();
        let (mut positions, mut colours) = (Vec::with_capacity(count), Vec::with_capacity(count));
        let mut indices = Vec::with_capacity(count * 6);
        // The light where each column is cut: every row past the cut is there.
        let ends: Vec<f32> = (cuts.iter().enumerate())
            .map(|(j, &cut)| self.light(cut, self.side(j, cut)))
            .collect();
        for (i, &at) in rows.at.iter().enumerate() {
            for (j, &cut) in cuts.iter().enumerate() {
                let (x, light) = if at <= cut {
                    (at, rows.light[i * cuts.len() + j])
                } else {
                    (cut, ends[j])
                };
                positions.push(place(i, j, x, self.side(j, x)).to_array());
                let light = (light * ease((reach - x) / 2.0)).min(1.0);
                colours.push(warm(self.alpha * light));
            }
        }
        let row = self.across as u32 + 1;
        for i in 0..rows.at.len() as u32 - 1 {
            for j in 0..row - 1 {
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
}

/// A vehicle standing in the light of others: its outline on the ground.
struct Body {
    car: bool,
    id: u64,
    pos: Vec2,
    dir: Vec2,
    /// Half its length and width (m).
    half: Vec2,
}

impl Body {
    fn car(p: &CarPose) -> Self {
        let wide = match p.kind {
            CarKind::Sedan => 0.90,
            CarKind::Van => 1.08,
            CarKind::Pickup => 0.97,
        };
        Self {
            car: true,
            id: p.id,
            pos: p.pos.into(),
            dir: Vec2::from_angle(p.yaw),
            half: Vec2::new(car_rig(p.kind).front, wide),
        }
    }

    fn stock(p: &StockPose) -> Self {
        // Half the half-metre gap between two vehicles of a train, and a little over, is part of
        // each, so that no sliver of light slips through between them.
        const GAP: f32 = 0.3;
        let (long, wide) = match p.kind {
            StockKind::Engine => (ENGINE.front, 1.42),
            StockKind::Carriage | StockKind::BrakeCarriage => (3.57, 1.48),
        };
        Self {
            car: false,
            id: p.id,
            pos: p.pos.into(),
            dir: Vec2::from_angle(p.yaw),
            half: Vec2::new(long + GAP, wide),
        }
    }

    /// The height its wheels stand at.
    fn y(&self, ground: Option<&WalkGround>) -> f32 {
        match (self.car, ground) {
            (true, Some(g)) => g.ride_car(self.pos, ROAD_SURFACE_Y, self.pos),
            (true, None) => ROAD_SURFACE_Y,
            (false, g) => RAIL_TOP_Y + g.map_or(0.0, |g| g.level_y(self.pos)),
        }
    }

    /// The share of the way from `a` to `b` at which the line first meets the body.
    fn meets(&self, a: Vec2, b: Vec2) -> Option<f32> {
        let local = |p: Vec2| {
            let d = p - self.pos;
            Vec2::new(d.dot(self.dir), d.dot(self.dir.perp()))
        };
        let (from, way) = (local(a), local(b) - local(a));
        let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
        for i in 0..2 {
            if way[i].abs() < 1e-6 {
                if from[i].abs() > self.half[i] {
                    return None;
                }
                continue;
            }
            let (s, e) = (
                (-self.half[i] - from[i]) / way[i],
                (self.half[i] - from[i]) / way[i],
            );
            enter = enter.max(s.min(e));
            leave = leave.min(s.max(e));
        }
        (enter <= leave).then_some(enter)
    }
}

/// How a beam that is not a flat sheet lies now: its mesh is made again when this changes.
#[derive(Component, Default)]
struct Laid(Option<Lay>);

struct Lay {
    body: Transform,
    level: f32,
    /// How far (m) each column of the beam gets before a vehicle or a cliff ends it.
    cuts: Vec<f32>,
    /// The height of the ground under every vertex ([`Throw::heights`]); empty where the road is flat.
    heights: Vec<f32>,
}

impl Laid {
    /// Whether the beam lies the same, to a couple of centimetres of its reach. On flat road it does
    /// not depend on where the vehicle is.
    fn same(&self, other: &Self) -> bool {
        const NEAR: f32 = 0.02;
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => {
                a.level == b.level
                    && (a.heights.is_empty() || a.body == b.body)
                    && a.heights.len() == b.heights.len()
                    && (a.heights.iter().zip(&b.heights)).all(|(a, b)| a.to_bits() == b.to_bits())
                    && (a.cuts.iter().zip(&b.cuts)).all(|(a, b)| (a - b).abs() < NEAR)
            }
            (a, b) => a.is_none() && b.is_none(),
        }
    }
}

/// A beam where it is thrown: the vehicle's place, its front, and how far the lamps are up.
struct Throw<'a> {
    pool: &'a Pool,
    body: Transform,
    front: f32,
    level: f32,
}

impl Throw<'_> {
    /// The beam grows with the lamps: ahead, and the engine's to the sides. A car's two pools only
    /// lengthen: narrowed, they would close up into one.
    fn scale(&self) -> (f32, f32) {
        let wide = if self.pool.lamp.is_some() {
            1.0
        } else {
            self.level
        };
        (self.level, wide)
    }

    /// The point of the vehicle's plane under `(x, z)` of the full beam.
    fn at(&self, x: f32, z: f32) -> Vec3 {
        let (long, wide) = self.scale();
        self.body
            .transform_point(Vec3::new(self.front + x * long, 0.0, z * wide))
    }

    /// Whether the road is flat all under the beam and the vehicle.
    fn on_flat(&self, ground: &WalkGround) -> bool {
        let centre = self.body.translation.xz();
        let flat = |p: Vec2| ground.rides_flat(p, ROAD_SURFACE_Y, centre);
        flat(centre)
            && [0.0, 0.5, 1.0].iter().all(|f| {
                let x = f * self.pool.length;
                [0, self.pool.across]
                    .iter()
                    .all(|&j| flat(self.at(x, self.pool.side(j, x)).xz()))
            })
    }

    /// The ground under every vertex, by row: the road, and beside it the road's height carried on
    /// over the kerb and the verge, as the flat sheet does on flat road, unless the ground there is
    /// higher than a kerb. A column ends (`NAN` from there on) at a step higher or deeper than
    /// [`BEAM_LIFT`], the face of a cliff.
    fn heights(&self, ground: &WalkGround) -> Vec<f32> {
        /// A kerb's top is 0.12 m over the road.
        const KERB: f32 = 0.15;
        let centre = self.body.translation.xz();
        let middle = self.pool.across / 2;
        let mut last = vec![ground.ride_car(centre, ROAD_SURFACE_Y, centre); self.pool.across + 1];
        let mut all: Vec<f32> = vec![];
        for &x in &self.pool.close.at {
            // From the middle of the beam out to either side, each column beside the one before.
            for j in (0..=middle).rev().chain(middle + 1..=self.pool.across) {
                let inner = match j.cmp(&middle) {
                    std::cmp::Ordering::Less => last[j + 1],
                    std::cmp::Ordering::Equal => last[j],
                    std::cmp::Ordering::Greater => last[j - 1],
                };
                let beside = if inner.is_nan() { last[j] } else { inner };
                let p = self.at(x, self.pool.side(j, x)).xz();
                let road = ground.ride_car(p, ROAD_SURFACE_Y, centre);
                let y = match ground.ground(p) {
                    Ok(y) if y > road + crate::walk::RIDE_FLAT => {
                        if y > beside + KERB {
                            y
                        } else {
                            beside
                        }
                    }
                    _ => road,
                };
                last[j] = if (y - last[j]).abs() <= BEAM_LIFT {
                    y
                } else {
                    f32::NAN
                };
            }
            all.extend(&last);
        }
        // Each vertex as high as the next ones along its column: between two rows the sheet is
        // straight, and would cut under a deck's edge.
        let row = self.pool.across + 1;
        (0..all.len())
            .map(|k| {
                let near = [k.checked_sub(row), Some(k + row)];
                near.iter()
                    .flatten()
                    .filter_map(|&n| all.get(n))
                    .fold(all[k], |y, n| if y.is_nan() { y } else { y.max(*n) })
            })
            .collect()
    }

    /// How the beam lies among `bodies`, or `None` for a flat sheet: a clear beam on flat road.
    /// `ground` is the road under a car; a train's beam lies on its level track.
    fn lay(
        &self,
        ground: Option<&WalkGround>,
        road: bool,
        bodies: &[Body],
        me: (bool, u64),
        was: Option<&Lay>,
    ) -> Laid {
        /// Vehicles this far (m) above or below are on another level.
        const SAME_LEVEL: f32 = 2.5;
        let pool = self.pool;
        let (centre, y) = (self.body.translation.xz(), self.body.translation.y);
        let mut cuts = vec![pool.length; pool.across + 1];
        let range = self.front + pool.length * self.level + pool.half.1;
        for b in bodies {
            if (b.car, b.id) == me
                || b.pos.distance_squared(centre) > (range + b.half.length()).powi(2)
                || (b.y(ground) - y).abs() > SAME_LEVEL
            {
                continue;
            }
            for (j, cut) in cuts.iter_mut().enumerate() {
                let (from, to) = (
                    self.at(0.0, pool.side(j, 0.0)),
                    self.at(pool.length, pool.side(j, pool.length)),
                );
                if let Some(share) = b.meets(from.xz(), to.xz()) {
                    *cut = cut.min(share * pool.length);
                }
            }
        }
        let mut heights = vec![];
        if let Some(g) = ground.filter(|g| road && !self.on_flat(g)) {
            if let Some(lay) = was.filter(|l| l.body == self.body && l.level == self.level) {
                heights.clone_from(&lay.heights);
            } else {
                heights = self.heights(g);
            }
            let rows = &pool.close.at;
            for (i, row) in heights.chunks(pool.across + 1).enumerate() {
                for (cut, y) in cuts.iter_mut().zip(row) {
                    if y.is_nan() {
                        *cut = cut.min(rows[i.saturating_sub(1)]);
                    }
                }
            }
        }
        let clear = heights.is_empty() && cuts.iter().all(|&c| c >= pool.length);
        Laid((!clear).then_some(Lay {
            body: self.body,
            level: self.level,
            cuts,
            heights,
        }))
    }

    /// The mesh of a beam that lies as `lay`, at its full size: its entity is not scaled. Each column
    /// stops where it is cut.
    fn mesh(&self, lay: &Lay, reach: f32) -> Mesh {
        let pool = self.pool;
        let (long, wide) = self.scale();
        let into = self.body.compute_affine().inverse();
        let flat = lay.heights.is_empty();
        let rows = if flat { &pool.flat } else { &pool.close };
        // The last row each column reaches, whose height covers the way to the next.
        let ends: Vec<usize> = (lay.cuts.iter())
            .map(|&cut| rows.at.iter().rposition(|&x| x <= cut).unwrap_or(0))
            .collect();
        pool.mesh(rows, &lay.cuts, reach, |i, j, x, z| {
            if flat {
                return Vec3::new(x * long, LIFT, z * wide);
            }
            let y = lay.heights[i.min(ends[j]) * (pool.across + 1) + j];
            let y = if y.is_nan() {
                self.body.translation.y
            } else {
                y
            };
            let on = self.at(x, z).with_y(y + LIFT);
            into.transform_point3(on) - Vec3::X * self.front
        })
    }
}

pub struct HeadlightsPlugin;

impl Plugin for HeadlightsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeadlightAssets>()
            .add_systems(Update, attach)
            // On the poses of this frame, and before the engine reads what it changes.
            .add_systems(
                PostUpdate,
                update
                    .after(crate::cars::sync)
                    .after(crate::trains::sync)
                    .before(TransformSystems::Propagate)
                    .before(VisibilitySystems::VisibilityPropagate)
                    .before(AssetEventSystems),
            );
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
                    Laid::default(),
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
            let beam = car_pool(p.kind, p.id == PLAYER_ID).sheet(rig, f32::INFINITY);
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
                let beam = beam_mesh(rig.beam, rig.near_alpha);
                spawn_rig(&mut commands, &mut meshes, &assets, e, rig, beam, false);
            }
        }
    }
}

/// Shows each rig at its vehicle's lamps level and grows the beam with it, laid on the ground ahead
/// and no farther than the next vehicle, and the player's no farther than the ground.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn update(
    tod: Option<Res<TimeOfDay>>,
    car_view: Res<CarsView>,
    train_view: Res<TrainsView>,
    ground: Option<Res<WalkGround>>,
    cars: Query<(&PlayCar, Option<&Transform>), Without<HeadlightBeam>>,
    stock: Query<(&PlayStock, Option<&Transform>), Without<HeadlightBeam>>,
    mut rigs: Query<(&mut Visibility, &ChildOf, &Children), With<HeadlightRig>>,
    mut beams: Query<
        (&mut Transform, &Mesh3d, &mut Laid, Option<&mut DriverReach>),
        With<HeadlightBeam>,
    >,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    if rigs.is_empty() {
        return;
    }
    let hour = tod.map_or_else(|| TimeOfDay::default().hour, |t| t.hour);
    let moved = ground.as_ref().is_some_and(|g| g.is_changed());
    let ground = ground.as_deref();
    let mut lamps: HashMap<(bool, u64), (f32, &'static Rig, &'static Pool)> = car_view
        .cars
        .iter()
        .map(|c| {
            let pool = car_pool(c.kind, c.id == PLAYER_ID);
            ((true, c.id), (c.lamps, car_rig(c.kind), pool))
        })
        .collect();
    lamps.extend(
        train_view
            .vehicles
            .iter()
            .filter_map(|v| Some(((false, v.id), (v.lamps, stock_rig(v.kind)?, &POOLS[6])))),
    );
    let seen = car_view.cars.iter().filter(|c| c.opacity > 0.0);
    let bodies: Vec<Body> = seen
        .map(Body::car)
        .chain(train_view.vehicles.iter().map(Body::stock))
        .collect();
    for (mut visibility, parent, children) in &mut rigs {
        let (me, body) = if let Ok((c, body)) = cars.get(parent.parent()) {
            ((true, c.0), body)
        } else if let Ok((s, body)) = stock.get(parent.parent()) {
            ((false, s.0), body)
        } else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let known = lamps.get(&me).copied();
        let level = lamps_level(known.map_or(0.0, |k| k.0), hour);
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
            let Ok((mut t, mesh, mut laid, mut reach)) = beams.get_mut(child) else {
                continue;
            };
            let mut stale = false;
            if let Some((_, rig, pool)) = known
                && let Some(&body) = body
            {
                if let (Some(reach), Some(g)) = (&mut reach, ground) {
                    let now = beam_reach(g, &body, rig.front);
                    stale = reach.0 != now;
                    if stale {
                        reach.0 = now;
                    }
                }
                // Only the player's fades out where the ground ends.
                let far = reach.as_ref().map_or(f32::INFINITY, |r| r.0);
                let throw = Throw {
                    pool,
                    body,
                    front: rig.front,
                    level,
                };
                let was = laid.0.as_ref().filter(|_| !moved);
                let now = throw.lay(ground, me.0, &bodies, me, was);
                if (stale || !laid.same(&now))
                    && let Some(mut m) = meshes.get_mut(&mesh.0)
                {
                    *m = match &now.0 {
                        Some(lay) => throw.mesh(lay, far),
                        None => pool.sheet(rig, far),
                    };
                    *laid = now;
                }
            }
            t.scale = if laid.0.is_some() {
                Vec3::ONE
            } else if me.0 {
                // As in `Throw::scale`.
                Vec3::new(level, 1.0, 1.0)
            } else {
                Vec3::splat(level)
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drive::PLAYER_KIND;

    /// Every lens sits inside its vehicle's bake-report extent (forward x, lateral half width,
    /// height) and against the body behind it, and the beam starts at the front.
    #[test]
    fn lenses_sit_on_the_vehicles_front() {
        // The last column is the body's face at the lens: the engine's is its smokebox door.
        let cases: [(&Rig, f32, f32, f32, f32); 4] = [
            (&SEDAN, 2.142, 0.90, 1.42, 2.142),
            (&VAN, 2.49, 1.08, 1.95, 2.49),
            (&PICKUP, 2.405, 0.97, 1.78, 2.405),
            (&ENGINE, 4.47, 1.42, 4.2, 3.55),
        ];
        for (rig, front, half, high, face) in cases {
            assert!((rig.front - front).abs() < 0.01, "{front}");
            for l in rig.lenses {
                assert!((l.x - face).abs() < rig.lens_radius, "{l}");
                assert!(l.z.abs() <= half && l.y > 0.0 && l.y < high, "{l}");
            }
        }
        assert!(stock_rig(StockKind::Carriage).is_none());
        assert!(stock_rig(StockKind::Engine).is_some());
    }

    #[test]
    fn the_beam_fades_to_nothing_ahead_of_the_front() {
        let m = beam_mesh((1.7, 5.2, 11.0), 0.3);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions")
        };
        assert_eq!(p[0][0], 0.0);
        assert_eq!(p[4][0], 11.0);
        let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) =
            m.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("colours")
        };
        assert_eq!((c[0][3], c[2][3], c[4][3]), (0.0, 0.3, 0.0));
    }

    /// The beam of every car, the player's and the traffic's, with each car's lamp offset.
    fn car_pools() -> [(Pool, &'static Rig); 4] {
        [
            (Pool::of(&SEDAN, true), &SEDAN),
            (Pool::of(&SEDAN, false), &SEDAN),
            (Pool::of(&VAN, false), &VAN),
            (Pool::of(&PICKUP, false), &PICKUP),
        ]
    }

    #[test]
    fn no_cars_beam_has_a_lit_edge() {
        for (pool, rig) in car_pools() {
            let m = pool.sheet(rig, f32::INFINITY);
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
                let half = twin_half_width(rig.lenses[0].z, p[0]);
                let rim = p[0] < 0.01 || p[0] > pool.length - 0.01 || p[2].abs() > half - 0.01;
                assert!(!rim || c[3] < 1e-4, "{p:?} {c:?}");
            }
            let peak = c.iter().map(|c| c[3]).fold(0.0, f32::max);
            assert!((0.25..=0.3).contains(&peak), "{peak}");
        }
    }

    /// The road ahead of a car (the driver sees it over the bonnet from about 1.7 m) shows a pool in
    /// front of each lamp with a darker strip between. The player's two have run together by 16 m.
    #[test]
    fn a_cars_beam_is_a_pool_for_each_lamp() {
        for (pool, rig) in car_pools() {
            for x in [1.7, 3.0, 5.0] {
                let z = rig.lenses[0].z + 0.035 * x;
                let lamp = pool.light(x, z);
                let between = pool.light(x, 0.0);
                assert!(between < 0.6 * lamp, "{x} m: {between} between, {lamp}");
                assert_eq!(lamp, pool.light(x, -z));
            }
        }
        let pool = Pool::of(&SEDAN, true);
        let (mid, lamp) = (pool.light(16.0, 0.0), pool.light(16.0, 1.18));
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
        // By row: how far ahead, and the light there.
        let lit = |reach: f32| -> Vec<(f32, f32)> {
            let m = car_pool(PLAYER_KIND, true).sheet(car_rig(PLAYER_KIND), reach);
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
            p.iter().zip(c).map(|(p, c)| (p[0], c[3])).collect()
        };
        for (cut, whole) in lit(8.0).into_iter().zip(lit(DRIVER_BEAM)) {
            assert!(cut.0 < 8.0 || cut.1 == 0.0, "{cut:?}");
            assert!(cut.0 > 6.0 || cut == whole, "{cut:?} {whole:?}");
        }
    }

    /// The light on the road starts at the front of every car kind, the player's car and the engine,
    /// at every lamps level.
    #[test]
    fn every_beam_starts_at_the_vehicles_front() {
        let car = |id, kind, lamps| CarPose {
            id,
            kind,
            pos: [0.0, 0.0],
            yaw: 0.0,
            opacity: 1.0,
            lamps,
        };
        for lamps in [0.4, 1.0] {
            let mut app = App::new();
            app.init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<StandardMaterial>>()
                .init_resource::<HeadlightAssets>()
                .insert_resource(CarsView {
                    cars: vec![
                        car(1, CarKind::Sedan, lamps),
                        car(2, CarKind::Van, lamps),
                        car(3, CarKind::Pickup, lamps),
                        car(PLAYER_ID, PLAYER_KIND, lamps),
                    ],
                })
                .insert_resource(TrainsView {
                    vehicles: vec![StockPose {
                        id: 9,
                        train: 0,
                        kind: StockKind::Engine,
                        pos: [0.0, 0.0],
                        yaw: 0.0,
                        lamps,
                    }],
                })
                .add_systems(Update, (attach, update).chain());
            let mut want = HashMap::new();
            for (id, kind) in [
                (1, CarKind::Sedan),
                (2, CarKind::Van),
                (3, CarKind::Pickup),
                (PLAYER_ID, PLAYER_KIND),
            ] {
                let e = app.world_mut().spawn(PlayCar(id)).id();
                want.insert(e, car_rig(kind).front);
            }
            let engine = app.world_mut().spawn(PlayStock(9)).id();
            want.insert(engine, ENGINE.front);
            app.update();
            app.update();
            let world = app.world_mut();
            let mut beams =
                world.query_filtered::<(&Transform, &Mesh3d, &ChildOf), With<HeadlightBeam>>();
            let mut seen = 0;
            for (t, mesh, rig) in beams.iter(world) {
                let vehicle = world.get::<ChildOf>(rig.parent()).unwrap().parent();
                let mesh = world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
                let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("positions")
                };
                let start = p
                    .iter()
                    .map(|&p| t.transform_point(p.into()).x)
                    .fold(f32::INFINITY, f32::min);
                assert!((start - want[&vehicle]).abs() < 1e-4, "{start}");
                seen += 1;
            }
            assert_eq!(seen, 5);
        }
    }

    /// The world positions and strengths of the vertices of car `id`'s beam at lamps `level`, by row,
    /// among `cars` and `stock` on `ground`.
    fn thrown(
        ground: &mut WalkGround,
        cars: &[CarPose],
        stock: &[StockPose],
        id: u64,
        level: f32,
    ) -> Vec<Vec<(Vec3, f32)>> {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<HeadlightAssets>()
            .insert_resource(CarsView {
                cars: cars
                    .iter()
                    .map(|c| CarPose { lamps: level, ..*c })
                    .collect(),
            })
            .insert_resource(TrainsView {
                vehicles: stock.to_vec(),
            })
            .add_systems(Update, (attach, update).chain());
        let me = cars.iter().find(|c| c.id == id).unwrap();
        let body = crate::cars::placed(Some(ground), me);
        app.world_mut().spawn((PlayCar(id), body));
        app.insert_resource(std::mem::take(ground));
        app.update();
        app.update();
        let world = app.world_mut();
        *ground = world.remove_resource().unwrap();
        let (t, mesh) = world
            .query_filtered::<(&Transform, &Mesh3d), With<HeadlightBeam>>()
            .single(world)
            .unwrap();
        let mesh = world.resource::<Assets<Mesh>>().get(&mesh.0).unwrap();
        let (
            Some(bevy::mesh::VertexAttributeValues::Float32x3(p)),
            Some(bevy::mesh::VertexAttributeValues::Float32x4(c)),
        ) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION),
            mesh.attribute(Mesh::ATTRIBUTE_COLOR),
        )
        else {
            panic!("positions and colours")
        };
        let all: Vec<_> = p
            .iter()
            .zip(c)
            .map(|(&p, c)| (body.transform_point(t.transform_point(p.into())), c[3]))
            .collect();
        let across = Pool::of(car_rig(me.kind), id == PLAYER_ID).across;
        all.chunks(across + 1).map(<[_]>::to_vec).collect()
    }

    fn car_at(id: u64, kind: CarKind, pos: Vec2, dir: Vec2) -> CarPose {
        CarPose {
            id,
            kind,
            pos: pos.into(),
            yaw: dir.to_angle(),
            opacity: 1.0,
            lamps: 1.0,
        }
    }

    /// No lit part of the sheet, between its rows too, is under the road.
    fn lies_on_the_road(rows: &[Vec<(Vec3, f32)>], ground: &WalkGround, centre: Vec2) {
        for two in rows.windows(2) {
            for (a, b) in two[0].iter().zip(&two[1]) {
                for f in [0.0, 0.5, 1.0] {
                    let p = a.0.lerp(b.0, f);
                    let road = ground.ride_car(p.xz(), ROAD_SURFACE_Y, centre);
                    let lit = a.1.max(b.1) > 0.0;
                    assert!(!lit || p.y > road, "{p} under the road at {road}");
                }
            }
        }
    }

    /// The level crossing the owner reported (2026-12-23): a car waiting 7 m short of the track. Its
    /// light lies on the raised deck, and stops at the train instead of coming out behind it.
    #[test]
    fn a_beam_at_a_crossing_lies_on_the_deck_and_stops_at_the_train() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let mut g = crate::walk::tests::world_in(&c, &[(0, 0, "rail_road_crossing", 0)]);
        let dir = Vec2::new(0.5, 0.75_f32.sqrt());
        let at = -7.0 * dir + 1.5 * dir.perp();
        for id in [1, PLAYER_ID] {
            let me = car_at(id, CarKind::Sedan, at, dir);
            for level in [0.5, 1.0] {
                let open = thrown(&mut g, &[me], &[], id, level);
                lies_on_the_road(&open, &g, at);
                let lit = |rows: &[Vec<(Vec3, f32)>], over: f32| {
                    let seen = |v: &&(Vec3, f32)| v.1 > 0.0 && v.0.z > over;
                    rows.iter().flatten().filter(seen).count()
                };
                assert!(lit(&open, -1.42) > 20, "lit past the near rail");
                let high = open.iter().flatten().filter(|v| v.1 > 0.0 && v.0.y > 0.4);
                assert!(high.count() > 10, "lit on the deck");

                let engine = StockPose {
                    id: 9,
                    train: 0,
                    kind: StockKind::Engine,
                    pos: [0.0, 0.0],
                    yaw: std::f32::consts::PI,
                    lamps: 1.0,
                };
                let shut = thrown(&mut g, &[me], &[engine], id, level);
                lies_on_the_road(&shut, &g, at);
                assert_eq!(lit(&shut, -1.4), 0, "lit past the train's near side");
                assert!(lit(&shut, -20.0) > 20, "lit up to the train");
            }
        }
    }

    /// A car coming the other way takes only the light that falls on it: ahead in the lane, the beam
    /// stays as it was.
    #[test]
    fn a_car_in_the_other_lane_leaves_the_lane_ahead_lit() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let mut g = crate::walk::tests::world_in(
            &c,
            &[(0, 0, "road_straight", 0), (1, 0, "road_straight", 0)],
        );
        let me = car_at(1, CarKind::Sedan, Vec2::new(0.0, 1.5), Vec2::X);
        let other = car_at(2, CarKind::Van, Vec2::new(10.0, -1.5), Vec2::NEG_X);
        let ahead = car_at(3, CarKind::Van, Vec2::new(9.0, 1.5), Vec2::X);
        let lane = |v: &&(Vec3, f32)| (v.0.z - 1.5).abs() < 1.0;
        let rig = car_rig(CarKind::Sedan);
        let pool = Pool::of(rig, false);
        let rows = thrown(&mut g, &[me, other], &[], 1, 1.0);
        let ends: Vec<f32> = rows.last().unwrap().iter().map(|v| v.0.x).collect();
        for (v, end) in rows.last().unwrap().iter().zip(&ends) {
            let whole = (end - rig.front - pool.length).abs() < 1e-3;
            assert!(whole || v.0.z < -0.4, "the lane ahead is cut at {v:?}");
        }
        let van = 10.0 - 2.49..=10.0 + 2.49;
        assert!(
            ends.iter().any(|x| van.contains(x)),
            "the van stops none of it"
        );
        // One ahead in the same lane ends it at its bumper.
        let rows = thrown(&mut g, &[me, ahead], &[], 1, 1.0);
        let far = rows.iter().flatten().filter(lane).filter(|v| v.1 > 0.0);
        let far = far.map(|v| v.0.x).fold(0.0, f32::max);
        assert!((far - (9.0 - 2.49)).abs() < 0.03, "{far}");
    }

    /// What laying a moving car's beam on a ramp costs, for `--ignored --nocapture` in release.
    #[test]
    #[ignore = "a timing, not a check"]
    fn time_a_laid_beam() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        for tile in ["road_ramp", "rail_road_crossing"] {
            let g = crate::walk::tests::world_in(&c, &[(0, 0, tile, 0)]);
            for (name, pool) in [
                ("traffic", Pool::of(&SEDAN, false)),
                ("player", Pool::of(&SEDAN, true)),
            ] {
                let start = std::time::Instant::now();
                for i in 0..200 {
                    let at = Vec2::new(-8.0 + i as f32 * 0.02, 1.5);
                    let me = car_at(1, CarKind::Sedan, at, Vec2::X);
                    let throw = Throw {
                        pool: &pool,
                        body: crate::cars::placed(Some(&g), &me),
                        front: SEDAN.front,
                        level: 1.0,
                    };
                    let laid = throw.lay(Some(&g), true, &[], (true, 1), None);
                    std::hint::black_box(throw.mesh(&laid.0.unwrap(), 20.0));
                }
                println!("{tile} {name}: {:?} a frame", start.elapsed() / 200);
            }
        }
    }

    /// What the lamps of a full world of cars cost at night, in queues of ten on flat road, for
    /// `--ignored --nocapture`.
    #[test]
    #[ignore = "a timing, not a check"]
    fn time_three_hundred_cars() {
        let car = |i: u64, x: f32| {
            let pos = Vec2::new((i % 10) as f32 * 7.0 + x, (i / 10) as f32 * 12.0);
            car_at(i, CarKind::from_seed(i), pos, Vec2::X)
        };
        for (name, step) in [("standing", 0.0), ("driving", 0.05)] {
            let mut app = App::new();
            app.init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<StandardMaterial>>()
                .init_resource::<HeadlightAssets>()
                .init_resource::<TrainsView>()
                .insert_resource(CarsView {
                    cars: (0..300).map(|i| car(i, 0.0)).collect(),
                })
                .add_systems(Update, (attach, update).chain());
            for i in 0..300 {
                let body = crate::cars::placed(None, &car(i, 0.0));
                app.world_mut().spawn((PlayCar(i), body));
            }
            app.update();
            app.update();
            let mut spent = std::time::Duration::ZERO;
            for n in 1..=100 {
                let world = app.world_mut();
                // Every other car moves, so the gaps change.
                for c in world.resource_mut::<CarsView>().cars.iter_mut() {
                    *c = car(c.id, (c.id % 2) as f32 * step * n as f32);
                }
                let poses = world.resource::<CarsView>().cars.clone();
                for (c, mut t) in world.query::<(&PlayCar, &mut Transform)>().iter_mut(world) {
                    *t = crate::cars::placed(None, &poses[c.0 as usize]);
                }
                let start = std::time::Instant::now();
                app.update();
                spent += start.elapsed();
            }
            println!("300 cars {name}: {:?} a frame", spent / 100);
        }
    }

    /// Up the road ramp the light climbs with the road.
    #[test]
    fn a_beam_climbs_the_road_ramp() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let mut g = crate::walk::tests::world_in(&c, &[(0, 0, "road_ramp", 0)]);
        let (mut climbed, mut kerbs) = (0.0_f32, 0);
        for dir in [Vec2::X, Vec2::NEG_X] {
            for x in [-12.0, -6.0, 0.0] {
                let at = x * dir + 1.5 * dir.perp();
                let me = car_at(1, CarKind::Van, at, dir);
                let rows = thrown(&mut g, &[me], &[], 1, 1.0);
                lies_on_the_road(&rows, &g, at);
                let own = g.ride_car(at, ROAD_SURFACE_Y, at);
                let lit = rows.iter().flatten().filter(|v| v.1 > 0.0);
                climbed = climbed.max(lit.map(|v| v.0.y - own).fold(0.0, f32::max));
                // The kerbs, 3.0 to 3.3 m from the middle of the road, stand out of it as on flat road.
                for v in rows.iter().flatten() {
                    let side = v.0.xz().perp_dot(dir).abs();
                    if v.1 > 0.0 && (3.05..3.25).contains(&side) {
                        let Ok(kerb) = g.ground(v.0.xz()) else {
                            continue;
                        };
                        assert!(v.0.y < kerb, "{} lies on the kerb at {kerb}", v.0);
                        kerbs += 1;
                    }
                }
            }
        }
        assert!(climbed > 0.5, "{climbed}");
        assert!(kerbs > 10, "{kerbs}");
    }

    /// On a clear flat road every beam is the flat sheet it has always been.
    #[test]
    fn a_clear_flat_road_keeps_the_flat_beam() {
        let c = hex_core::TileCatalog::builtin().unwrap();
        let mut g = crate::walk::tests::world_in(
            &c,
            &[(0, 0, "road_straight", 0), (1, 0, "road_straight", 0)],
        );
        let at = Vec2::new(0.0, 1.5);
        let me = car_at(1, CarKind::Sedan, at, Vec2::X);
        let behind = car_at(2, CarKind::Van, Vec2::new(-7.0, 1.5), Vec2::X);
        assert_eq!(thrown(&mut g, &[me, behind], &[], 1, 1.0).len(), 13);
        let driver = car_at(PLAYER_ID, CarKind::Sedan, at, Vec2::X);
        assert_eq!(thrown(&mut g, &[driver], &[], PLAYER_ID, 1.0).len(), 29);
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
