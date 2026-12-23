//! Riding a train from walk mode (PRD P8): which vehicle the walker can board, where its rider's
//! eye is, and where the rider can step off. `hex-app`'s `ride` owns the mount and the camera.
//!
//! The rolling stock has no interiors, so a seat is a point outside every shell, in the vehicle's
//! frame: x toward the engine end, y over the rail top, z to the right of the engine end. The eye is
//! [`placed`] (the transform the vehicle is drawn with) times that point.
use bevy::prelude::*;

use crate::{
    trains::{StockKind, StockPose, placed},
    walk::{BODY_RADIUS, RailBed, WalkGround},
};

/// How far (m) from the walker's feet the side of a vehicle may be to board it.
pub const BOARD_REACH: f32 = 3.0;
/// Highest and lowest (m) the walker's feet may be from the rail top to board or to step off: a
/// platform is 0.92 m over it and the meadow 0.46 m under it, and the next level is 4 m away.
pub const SAME_LEVEL: (f32, f32) = (-1.1, 1.3);
/// How far (m) from the point beside the vehicle the rider may be put down.
pub const STEP_OFF_REACH: f32 = 2.5;
/// Room (m) between a rider put down and the vehicle's side, over the walker's own radius.
const STEP_OFF_GAP: f32 = 0.15;

/// A place to ride: the eye in the vehicle's frame and the way it faces on boarding, in radians
/// turned left from the engine end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub eye: Vec3,
    pub look: f32,
}

/// On the engine's right side tank, beside the dome: the boiler and chimney frame the track ahead,
/// and nothing is ever coupled in front of it. The tank top is 2.72 m over the rail top, the cab
/// front 1.8 m behind and the dome 0.7 m beside (`scripts/blender/kit/train_engine.py`).
pub const ENGINE_SEAT: Seat = Seat {
    eye: Vec3::new(0.92, 3.45, 1.10),
    look: 0.0,
};

/// On the brake third's open veranda, standing 1.7 m over its floor (1.20 m) and facing out over the
/// end rail (`scripts/blender/kit/train_carriage_b.py`: end rail at x -3.3, guard's wall at -2.7,
/// ceiling at 3.2).
pub const VERANDA_SEAT: Seat = Seat {
    eye: Vec3::new(-3.0, 2.9, 0.0),
    look: std::f32::consts::PI,
};

/// The seat on `v`, if it has one: the engine's, or the veranda of a brake third at the end of its
/// train. A brake third marshalled second faces the next carriage's end 1.3 m away.
pub fn seat(vehicles: &[StockPose], v: &StockPose) -> Option<Seat> {
    match v.kind {
        StockKind::Engine => Some(ENGINE_SEAT),
        StockKind::BrakeCarriage => vehicles
            .iter()
            .all(|o| o.train != v.train || o.id <= v.id)
            .then_some(VERANDA_SEAT),
        StockKind::Carriage => None,
    }
}

/// Half the length over buffers and half the width of a vehicle (the bake reports' extents).
pub fn half_extents(kind: StockKind) -> Vec2 {
    match kind {
        StockKind::Engine => Vec2::new(4.47, 1.42),
        StockKind::Carriage | StockKind::BrakeCarriage => Vec2::new(3.57, 1.48),
    }
}

/// How far (m) `p` is from the vehicle's footprint; 0 inside it.
pub fn distance(v: &StockPose, p: Vec2) -> f32 {
    let d = p - Vec2::from(v.pos);
    let along = Vec2::from_angle(v.yaw);
    let local = Vec2::new(d.dot(along), d.dot(along.perp()));
    (local.abs() - half_extents(v.kind))
        .max(Vec2::ZERO)
        .length()
}

fn same_level(feet_y: f32, rail_top: f32) -> bool {
    (SAME_LEVEL.0..=SAME_LEVEL.1).contains(&(feet_y - rail_top))
}

/// The vehicle nearest `feet` within [`BOARD_REACH`] on the walker's level, among those `drawn`.
pub fn in_reach<'a>(
    vehicles: &'a [StockPose],
    ground: &WalkGround,
    feet: Vec3,
    drawn: impl Fn(StockKind) -> bool,
) -> Option<&'a StockPose> {
    vehicles
        .iter()
        .filter(|v| drawn(v.kind) && same_level(feet.y, placed(Some(ground), v).translation.y))
        .map(|v| (distance(v, feet.xz()), v))
        .filter(|(d, _)| *d <= BOARD_REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, v)| v)
}

/// What boarding from `feet` leads to: any vehicle in reach boards its train, at the train's seat
/// nearest the walker.
pub fn boarding<'a>(
    vehicles: &'a [StockPose],
    ground: &WalkGround,
    feet: Vec3,
    drawn: impl Fn(StockKind) -> bool,
) -> Option<(&'a StockPose, Seat)> {
    let near = in_reach(vehicles, ground, feet, drawn)?;
    vehicles
        .iter()
        .filter(|v| v.train == near.train)
        .filter_map(|v| Some((v, seat(vehicles, v)?)))
        .min_by(|a, b| distance(a.0, feet.xz()).total_cmp(&distance(b.0, feet.xz())))
}

/// Why the rider cannot step off here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoStepOff {
    Tunnel,
    Viaduct,
    Bridge,
    /// Open ground, but trees, walls, water or the map edge leave no room beside the vehicle.
    NoRoom,
}

/// Where a rider whose eye is over `at` steps off vehicle `v`: standable ground within
/// [`STEP_OFF_REACH`] of a point beside the vehicle, on the rail's own level, clear of every
/// vehicle and never on a viaduct, a bridge or a tunnel floor. Of the two sides the higher ground
/// wins (a station's platform), then the side `at` is on.
pub fn step_off(
    vehicles: &[StockPose],
    ground: &WalkGround,
    v: &StockPose,
    at: Vec2,
) -> Result<Vec3, NoStepOff> {
    let rail_top = placed(Some(ground), v).translation.y;
    let centre = Vec2::from(v.pos);
    let along = Vec2::from_angle(v.yaw);
    let half = half_extents(v.kind);
    let clear = BODY_RADIUS + STEP_OFF_GAP;
    let x = (at - centre).dot(along).clamp(-half.x, half.x);
    let own = if (at - centre).dot(along.perp()) < 0.0 {
        -1.0
    } else {
        1.0
    };
    let ok = |feet: Vec3| {
        same_level(feet.y, rail_top)
            && ground.rail_bed(feet.xz()) == RailBed::Open
            && ground.water_depth(feet.xz()) <= 0.0
            && vehicles
                .iter()
                .all(|o| distance(o, feet.xz()) >= clear - 1e-3)
    };
    let beside = |side: f32| {
        let p = centre + along * x + along.perp() * side * (half.y + clear);
        ground.nearest_stand_where(p, STEP_OFF_REACH, ok)
    };
    match (beside(own), beside(-own)) {
        (Some(a), Some(b)) => Ok(if b.y > a.y + 0.5 { b } else { a }),
        (Some(a), None) | (None, Some(a)) => Ok(a),
        (None, None) => Err(
            match [at, centre]
                .map(|p| ground.rail_bed(p))
                .into_iter()
                .find(|b| *b != RailBed::Open)
            {
                Some(RailBed::Tunnel) => NoStepOff::Tunnel,
                Some(RailBed::Viaduct) => NoStepOff::Viaduct,
                Some(RailBed::Bridge) => NoStepOff::Bridge,
                _ => NoStepOff::NoRoom,
            },
        ),
    }
}

/// Where a rider whose vehicle is gone is put down, from its feet aboard: the nearest standable
/// ground clear of every vehicle on the level it rode at, else the nearest of any level.
pub fn put_off(vehicles: &[StockPose], ground: &WalkGround, feet: Vec3) -> Vec3 {
    // A rider's feet are 1.7 to 2.2 m over the ground the rail lies on.
    nearest_clear(ground, feet.xz(), feet.y - 1.9, |p| {
        vehicles
            .iter()
            .all(|o| distance(o, p) >= BODY_RADIUS + STEP_OFF_GAP)
    })
}

/// The standable ground nearest `at` that is `clear`, on the level at height `y` where there is one
/// within 24 m, else on any.
pub(crate) fn nearest_clear(
    ground: &WalkGround,
    at: Vec2,
    y: f32,
    clear: impl Fn(Vec2) -> bool,
) -> Vec3 {
    ground
        .nearest_stand_where(at, 24.0, |p| {
            clear(p.xz()) && (p.y - y).abs() < hex_core::LEVEL_STEP / 2.0
        })
        .or_else(|| ground.nearest_stand_where(at, 48.0, |p| clear(p.xz())))
        .or_else(|| ground.nearest_stand(at))
        .unwrap_or(Vec3::new(at.x, 0.0, at.y))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::walk::tests::{mesh_tris, world_at};
    use hex_core::{Axial, HEX_RADIUS, LEVEL_STEP, TileCatalog, Tunnel};

    fn catalog() -> TileCatalog {
        TileCatalog::builtin().unwrap()
    }

    fn pose(id: u64, kind: StockKind, x: f32) -> StockPose {
        StockPose {
            id,
            train: id / 4,
            kind,
            pos: [x, 0.0],
            yaw: 0.0,
            lamps: 0.0,
        }
    }

    /// A train on the x axis with its engine end toward +x and the engine's centre at `x`.
    fn train(x: f32, brake_last: bool) -> Vec<StockPose> {
        let (b, c) = if brake_last {
            (StockKind::Carriage, StockKind::BrakeCarriage)
        } else {
            (StockKind::BrakeCarriage, StockKind::Carriage)
        };
        vec![
            pose(0, StockKind::Engine, x),
            pose(1, b, x - 8.54),
            pose(2, c, x - 16.18),
        ]
    }

    fn straight(id: &str, level: u8) -> WalkGround {
        world_at(
            &catalog(),
            &[
                (-1, 0, id, 0, level),
                (0, 0, id, 0, level),
                (1, 0, id, 0, level),
            ],
        )
    }

    const ANY: fn(StockKind) -> bool = |_| true;

    #[test]
    fn boarding_reaches_the_side_of_a_vehicle_not_its_centre() {
        let g = straight("rail_straight", 0);
        let t = train(4.0, true);
        let feet = |x: f32, z: f32| Vec3::new(x, 0.0, z);
        let id = |x, z| in_reach(&t, &g, feet(x, z), ANY).map(|v| v.id);
        assert_eq!(id(8.0, 1.42 + 2.9), Some(0), "at the engine's far end");
        assert_eq!(id(8.0, 1.42 + 3.1), None);
        assert_eq!(id(-4.5, -(1.48 + 2.9)), Some(1), "either side");
        assert_eq!(id(-12.2, 2.0), Some(2));
        assert_eq!(
            in_reach(&t, &g, feet(0.0, 2.0), |_| false),
            None,
            "nothing is boarded before it is drawn"
        );
    }

    /// Under a viaduct or on the hill beside raised rail the train is metres away vertically.
    #[test]
    fn a_train_on_another_level_is_out_of_reach() {
        let t = train(0.0, true);
        for deck in 1..=3 {
            let g = straight(&format!("rail_viaduct_l{deck}"), 0);
            assert_eq!(in_reach(&t, &g, Vec3::new(0.0, 0.0, 2.0), ANY), None);
        }
        let g = straight("rail_straight", 1);
        assert_eq!(in_reach(&t, &g, Vec3::new(0.0, 0.0, 2.0), ANY), None);
        assert!(in_reach(&t, &g, Vec3::new(0.0, LEVEL_STEP, 2.0), ANY).is_some());
        let g = straight("rail_station", 0);
        assert!(
            in_reach(&t, &g, Vec3::new(0.0, 1.38, -2.2), ANY).is_some(),
            "from the platform"
        );
    }

    #[test]
    fn boarding_takes_the_trains_seat_nearest_the_walker() {
        let g = straight("rail_straight", 0);
        let from = |t: &[StockPose], x: f32| {
            boarding(t, &g, Vec3::new(x, 0.0, 2.5), ANY).map(|(v, s)| (v.id, s))
        };
        let last = train(4.0, true);
        assert_eq!(from(&last, 4.0), Some((0, ENGINE_SEAT)));
        assert_eq!(from(&last, -12.0), Some((2, VERANDA_SEAT)));
        assert_eq!(
            from(&last, -2.5),
            Some((0, ENGINE_SEAT)),
            "the front of the carriage between them"
        );
        assert_eq!(from(&last, -7.0), Some((2, VERANDA_SEAT)));
        let second = train(4.0, false);
        for x in [4.0, -4.5, -12.0] {
            assert_eq!(
                from(&second, x),
                Some((0, ENGINE_SEAT)),
                "a coupled veranda is no seat"
            );
        }
    }

    /// The near plane's corners are 0.16 m from the eye at the walking lens; no triangle of the
    /// vehicle comes nearer than 0.2 m, and the eye is inside no shell: nothing of the vehicle is
    /// straight above the engine seat, and only the ceiling is above the veranda's.
    #[test]
    fn the_seats_are_clear_of_the_vehicles_shells() {
        for (kind, seat) in [
            (StockKind::Engine, ENGINE_SEAT),
            (StockKind::BrakeCarriage, VERANDA_SEAT),
        ] {
            let tris = mesh_tris(kind.piece(), "lod0").expect("the vehicle's LOD0");
            let mut nearest = f32::MAX;
            let mut above = vec![];
            for (t, _) in &tris {
                let [a, b, c] = t.map(Vec3::from);
                nearest = nearest.min(triangle_distance(seat.eye, a, b, c));
                if let Some(h) = crate::walk::ray_triangle(
                    Ray3d::new(seat.eye, Dir3::Y),
                    &[a, b, c].map(|p| p.to_array()),
                ) {
                    above.push(h);
                }
            }
            assert!(nearest >= 0.2, "{kind:?}: {nearest} m from the eye");
            if kind == StockKind::Engine {
                assert!(above.is_empty(), "{above:?}");
            } else {
                assert!(above.iter().any(|h| (h - 0.3).abs() < 0.01), "{above:?}");
            }
            // The swept envelope: inside the vehicle's own width and under the engine's chimney,
            // which every tunnel, platform and parapet clears.
            assert!(seat.eye.z.abs() < half_extents(kind).y && seat.eye.y < 4.2);
        }
    }

    pub(crate) fn triangle_distance(p: Vec3, a: Vec3, b: Vec3, c: Vec3) -> f32 {
        let n = (b - a).cross(c - a);
        let edge = |a: Vec3, b: Vec3| {
            let d = b - a;
            let t = ((p - a).dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0);
            p.distance(a + d * t)
        };
        let rim = edge(a, b).min(edge(b, c)).min(edge(c, a));
        if n.length_squared() < 1e-12 {
            return rim;
        }
        let q = p - n * ((p - a).dot(n) / n.length_squared());
        let inside = [(a, b), (b, c), (c, a)]
            .iter()
            .all(|(a, b)| (*b - *a).cross(q - *a).dot(n) >= 0.0);
        if inside { p.distance(q) } else { rim }
    }

    #[test]
    fn stepping_off_at_a_station_takes_the_platform_from_either_seat() {
        for rotation in [0u8, 3] {
            let g = world_at(
                &catalog(),
                &[
                    (-1, 0, "rail_straight", 0, 0),
                    (0, 0, "rail_station", rotation, 0),
                    (1, 0, "rail_straight", 0, 0),
                ],
            );
            let platform = if rotation == 0 { -1.0 } else { 1.0 };
            let t = train(5.0, true);
            for (v, seat) in [(&t[0], ENGINE_SEAT), (&t[2], VERANDA_SEAT)] {
                let at = placed(Some(&g), v).transform_point(seat.eye).xz();
                let feet = step_off(&t, &g, v, at).unwrap();
                if v.id == 0 {
                    assert!((feet.y - 1.38).abs() < 0.05, "r{rotation}: {feet}");
                    assert!(feet.z * platform > 1.42, "r{rotation}: {feet}");
                }
                assert!(feet.xz().distance(at) < 4.0, "{feet} from {at}");
                assert!(t.iter().all(|o| distance(o, feet.xz()) >= BODY_RADIUS));
            }
        }
    }

    #[test]
    fn stepping_off_on_open_track_stands_beside_the_vehicle_on_its_own_level() {
        for level in [0u8, 1, 2] {
            let g = straight("rail_straight", level);
            let t = train(5.0, true);
            for v in [&t[0], &t[2]] {
                let feet = step_off(&t, &g, v, Vec2::from(v.pos)).unwrap();
                assert!(
                    (feet.y - f32::from(level) * LEVEL_STEP).abs() < 0.6,
                    "{feet}"
                );
                assert!(t.iter().all(|o| distance(o, feet.xz()) >= BODY_RADIUS));
            }
        }
    }

    /// The rail is gone but the hill is not: the rider stays up on it rather than falling to the
    /// meadow below its edge; over a viaduct there is only the valley.
    #[test]
    fn a_vanished_vehicle_puts_its_rider_down_on_its_own_level_where_there_is_one() {
        let c = catalog();
        let feet = |rail: f32| Vec3::new(13.0, rail + 1.2, 0.0);
        let g = world_at(&c, &[(0, 0, "meadow", 0, 1), (1, 0, "meadow", 0, 0)]);
        let rail = LEVEL_STEP + crate::trains::RAIL_TOP_Y;
        let on = put_off(&[], &g, feet(rail) + Vec3::X * 2.0);
        assert!((on.y - LEVEL_STEP).abs() < 0.5, "{on}");
        let g = straight("rail_viaduct_l2", 0);
        let on = put_off(&[], &g, feet(2.0 * LEVEL_STEP + crate::trains::RAIL_TOP_Y));
        assert!(on.y.abs() < 0.5, "{on}");
        let other = pose(4, StockKind::Engine, 0.0);
        let g = straight("rail_straight", 0);
        let on = put_off(&[other], &g, Vec3::new(0.0, 1.7, 0.0));
        assert!(distance(&other, on.xz()) >= BODY_RADIUS, "{on}");
        assert_eq!(
            put_off(&[], &WalkGround::default(), Vec3::ONE),
            Vec3::new(1.0, 0.0, 1.0)
        );
    }

    #[test]
    fn stepping_off_is_refused_on_viaducts_bridges_and_in_tunnels() {
        let c = catalog();
        let t = train(4.0, true);
        for deck in 1..=3 {
            let g = straight(&format!("rail_viaduct_l{deck}"), 0);
            for v in [&t[0], &t[2]] {
                assert_eq!(
                    step_off(&t, &g, v, Vec2::from(v.pos)),
                    Err(NoStepOff::Viaduct),
                    "deck {deck}"
                );
            }
        }
        let g = world_at(&c, &[(0, 0, "river_rail_bridge", 0, 0)]);
        let e = pose(0, StockKind::Engine, 0.0);
        assert_eq!(step_off(&[e], &g, &e, Vec2::ZERO), Err(NoStepOff::Bridge));
        let mut g = world_at(
            &c,
            &[
                (0, 0, "rail_tunnel_portal", 3, 0),
                (1, 0, "meadow", 0, 1),
                (2, 0, "meadow", 0, 1),
                (3, 0, "rail_tunnel_portal", 0, 0),
            ],
        );
        g.set_tunnels(&[Tunnel {
            a: Axial::new(0, 0),
            b: Axial::new(3, 0),
            dir: 0,
            cover: vec![Axial::new(1, 0), Axial::new(2, 0)],
            level: 0,
            kind: hex_core::NetworkKind::Rail,
        }]);
        let [x, _] = Axial::new(1, 0).to_world(HEX_RADIUS);
        let inside = pose(0, StockKind::Engine, x);
        assert_eq!(
            step_off(&[inside], &g, &inside, Vec2::new(x, 1.1)),
            Err(NoStepOff::Tunnel)
        );
    }
}
