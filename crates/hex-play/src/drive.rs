//! Driving a car from walk mode (PRD P8): where the driver's eye is on the car and where the driver
//! can stand after getting out. `hex-app`'s `drive` owns the mount, the pedals and the camera, and
//! `hex_sim::player` the car's motion.
//!
//! The cars are closed shells, so the seat is a point outside the body, in the car's frame: x toward
//! the nose, y over the road, z to the right. The eye is [`placed`] (the transform the car is drawn
//! with) times that point.
use bevy::prelude::*;

use crate::{
    cars::{CarKind, CarPose, placed},
    ride,
    trains::StockPose,
    walk::{BODY_RADIUS, RailBed, WalkGround},
};

/// The id the player's car has in `CarsView`: `hex_sim::PLAYER_CAR`, which this crate cannot name.
pub const PLAYER_ID: u64 = u64::MAX;

/// The player's car is always a sedan: one seat to keep clear of the body, and the lowest roof and
/// shortest bonnet of the three.
pub const PLAYER_KIND: CarKind = CarKind::Sedan;

/// How far (m) the walker may be from a lane's centre line to take a car on it: from a metre off the
/// kerb both lanes are in reach, so the way the walker faces picks the direction.
pub const REACH: f32 = 5.5;
/// Highest and lowest (m) the walker's feet may be from the road to take a car there or stand after
/// getting out: the verge is within half a metre, the next level 4 m away.
pub const SAME_LEVEL: f32 = 1.3;
/// How far (m) from the verge beside the car the driver may be put down.
pub const STEP_OUT_REACH: f32 = 2.5;
/// How far (m) from the car's centre the verges are: at its right (`hex_sim::player`'s
/// `STAND_ASIDE`), and at its left across the other lane.
const VERGES: [f32; 2] = [2.0, -5.0];
/// Half the length and width (m) of the body people keep clear of: the largest of the three kinds.
const HALF_BODY: Vec2 = Vec2::new(2.5, 1.05);
/// Room (m) between a driver put down and any car's body, over the walker's own radius.
const STEP_OUT_GAP: f32 = 0.15;

/// The driver's eye in the car's frame: left of centre at the foot of the windscreen, low over the
/// bonnet (owner 2026-12-23). Looking back shows the windscreen's dark glass.
pub const SEAT: Vec3 = Vec3::new(0.70, 1.42, -0.32);

/// [`SEAT`], or the spot `HEXW_DRIVE_SEAT` ("x,y,z") names, which the seat comparison stills use.
pub fn seat() -> Vec3 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        static SET: std::sync::OnceLock<Option<Vec3>> = std::sync::OnceLock::new();
        let read = || {
            let v = std::env::var("HEXW_DRIVE_SEAT").ok()?;
            let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            <[f32; 3]>::try_from(n).ok().map(Vec3::from)
        };
        if let Some(s) = *SET.get_or_init(read) {
            return s;
        }
    }
    SEAT
}

/// How far (m) `p` is from the car's footprint; 0 inside it.
pub fn distance(c: &CarPose, p: Vec2) -> f32 {
    let d = p - Vec2::from(c.pos);
    let along = Vec2::from_angle(c.yaw);
    let local = Vec2::new(d.dot(along), d.dot(along.perp()));
    (local.abs() - HALF_BODY).max(Vec2::ZERO).length()
}

/// Whether feet at height `y` are on the level of the road `car` stands on.
pub fn same_level(ground: &WalkGround, car: &CarPose, y: f32) -> bool {
    (y - placed(Some(ground), car).translation.y).abs() <= SAME_LEVEL
}

/// Why the driver cannot get out here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoStepOut {
    Bridge,
    /// Houses, trees, water, parked cars or the map edge leave no room on either verge.
    NoRoom,
}

fn clear(cars: &[CarPose], trains: &[StockPose], p: Vec2) -> bool {
    let gap = BODY_RADIUS + STEP_OUT_GAP;
    cars.iter().all(|c| distance(c, p) >= gap) && trains.iter().all(|v| ride::distance(v, p) >= gap)
}

/// Where the driver of `car` stands after getting out: dry standable ground on the road's own level
/// within [`STEP_OUT_REACH`] of the right verge, else of the left one, clear of every car and train
/// and not on a road (`on_road`).
pub fn step_out(
    cars: &[CarPose],
    trains: &[StockPose],
    ground: &WalkGround,
    car: &CarPose,
    on_road: impl Fn(Vec2) -> bool,
) -> Result<Vec3, NoStepOut> {
    let centre = Vec2::from(car.pos);
    let right = Vec2::from_angle(car.yaw).perp();
    let ok = |feet: Vec3| {
        let p = feet.xz();
        same_level(ground, car, feet.y)
            && ground.water_depth(p) <= 0.0
            && ground.rail_bed(p) == RailBed::Open
            && clear(cars, trains, p)
            && !on_road(p)
    };
    VERGES
        .iter()
        .find_map(|side| ground.nearest_stand_where(centre + right * *side, STEP_OUT_REACH, ok))
        .ok_or(if ground.rail_bed(centre) == RailBed::Bridge {
            NoStepOut::Bridge
        } else {
            NoStepOut::NoRoom
        })
}

/// Where the driver of a car that is gone is put down: the nearest standable ground to `at` clear of
/// every car and train on the level (`y`) of the road it was on, else the nearest of any level.
pub fn put_off(
    cars: &[CarPose],
    trains: &[StockPose],
    ground: &WalkGround,
    at: Vec2,
    y: f32,
) -> Vec3 {
    ride::nearest_clear(ground, at, y, |p| clear(cars, trains, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::ray_triangle;
    use crate::walk::tests::{mesh_tris, world_at};
    use hex_core::TileCatalog;

    fn catalog() -> TileCatalog {
        TileCatalog::builtin().unwrap()
    }

    fn car(x: f32, z: f32, yaw: f32) -> CarPose {
        CarPose {
            id: 1,
            kind: PLAYER_KIND,
            pos: [x, z],
            yaw,
            opacity: 1.0,
            lamps: 0.0,
        }
    }

    /// A road along the x axis at `level`: the lane going +x is at z 1.5.
    fn road(level: u8) -> WalkGround {
        let t = |q| (q, 0, "road_straight", 0, level);
        world_at(&catalog(), &[t(-1), t(0), t(1)])
    }

    fn on_road(p: Vec2) -> bool {
        p.y.abs() < 3.3
    }

    /// The near plane's corners are 0.16 m from the eye at the walking lens. Nothing of the body is
    /// nearer than 0.3 m or overhead, and looking ahead it covers less than an eighth of the view.
    #[test]
    fn the_seat_is_clear_of_the_shell_and_sees_the_road() {
        let tris: Vec<[Vec3; 3]> = mesh_tris(PLAYER_KIND.piece(), "lod0")
            .expect("the car's LOD0")
            .iter()
            .map(|(t, _)| t.map(Vec3::from))
            .collect();
        let hits = |d: Vec3| {
            let ray = Ray3d::new(SEAT, Dir3::new(d).unwrap());
            tris.iter()
                .any(|t| ray_triangle(ray, &t.map(|p| p.to_array())).is_some())
        };
        let nearest = tris
            .iter()
            .map(|[a, b, c]| ride::tests::triangle_distance(SEAT, *a, *b, *c))
            .fold(f32::MAX, f32::min);
        assert!(nearest >= 0.3, "{nearest} m from the eye");
        assert!(!hits(Vec3::Y));
        let half = 30f32.to_radians().tan();
        let (w, h) = (48, 27);
        let covered = (0..w * h)
            .filter(|k| {
                let y = 1.0 - 2.0 * ((k / w) as f32 + 0.5) / h as f32;
                let z = 2.0 * ((k % w) as f32 + 0.5) / w as f32 - 1.0;
                hits(Vec3::new(1.0, y * half, z * half * 16.0 / 9.0))
            })
            .count();
        assert!(covered > 0, "some of the bonnet shows which way it points");
        assert!(covered * 8 < w * h, "{covered} of {}", w * h);
        assert!(
            SEAT.z.abs() < HALF_BODY.y && SEAT.y < 2.0,
            "inside its width"
        );
    }

    #[test]
    fn stepping_out_takes_the_right_verge_then_the_left() {
        for level in [0u8, 1] {
            let g = road(level);
            let c = car(0.0, 1.5, 0.0);
            let y = f32::from(level) * hex_core::LEVEL_STEP;
            let feet = step_out(&[c], &[], &g, &c, on_road).unwrap();
            assert!(feet.z > 3.3 && (feet.y - y).abs() < 0.6, "{feet}");
            assert!(distance(&c, feet.xz()) > BODY_RADIUS);
            // Cars parked all along the right verge.
            let mut cars = vec![c];
            cars.extend((-2..=2).map(|k| car(k as f32 * 5.0, 4.6, 0.0)));
            let feet = step_out(&cars, &[], &g, &c, on_road).unwrap();
            assert!(feet.z < -3.3, "{feet}");
            cars.extend((-2..=2).map(|k| car(k as f32 * 5.0, -4.6, 0.0)));
            assert_eq!(
                step_out(&cars, &[], &g, &c, on_road),
                Err(NoStepOut::NoRoom)
            );
        }
    }

    #[test]
    fn nobody_steps_out_into_a_river_or_under_a_raised_road() {
        let c = catalog();
        let g = world_at(&c, &[(0, 0, "river_road_bridge", 0, 0)]);
        let def = c.get("river_road_bridge").unwrap();
        let road = def
            .networks
            .iter()
            .find(|n| n.kind == hex_core::NetworkKind::Road)
            .expect("the bridge carries a road");
        let hex_core::Endpoint::Edge(e) = road.from else {
            panic!("the bridge's road runs edge to edge")
        };
        let to = hex_core::Axial::new(0, 0).neighbor(e).to_world(1.0);
        let yaw = to[1].atan2(to[0]);
        let on = car(0.0, 0.0, yaw);
        if let Ok(feet) = step_out(&[on], &[], &g, &on, |_| false) {
            assert_eq!(g.water_depth(feet.xz()), 0.0, "{feet}");
        }
        assert_eq!(
            step_out(&[on], &[], &g, &on, |_| true),
            Err(NoStepOut::Bridge)
        );
        assert!(!same_level(&road_at_one(), &car(0.0, 1.5, 0.0), 0.0));
        assert!(same_level(&road_at_one(), &car(0.0, 1.5, 0.0), 4.0));
    }

    fn road_at_one() -> WalkGround {
        road(1)
    }

    #[test]
    fn a_vanished_car_puts_its_driver_on_the_level_of_its_road() {
        let g = world_at(
            &catalog(),
            &[(0, 0, "meadow", 0, 1), (1, 0, "meadow", 0, 0)],
        );
        // Over the low tile, a metre from the hill's edge.
        let at = Vec2::new(13.0, 0.0);
        let up = put_off(&[], &[], &g, at, hex_core::LEVEL_STEP);
        assert!((up.y - hex_core::LEVEL_STEP).abs() < 0.6, "{up}");
        let down = put_off(&[], &[], &g, at, 0.0);
        assert!(down.y.abs() < 0.6, "{down}");
        let other = car(13.0, 0.0, 0.0);
        let off = put_off(&[other], &[], &g, at, 0.0);
        assert!(distance(&other, off.xz()) >= BODY_RADIUS, "{off}");
    }
}
