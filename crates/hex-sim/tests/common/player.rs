//! A driver for the player's car that checks, every tick, what must hold whatever happens.

#![allow(dead_code)]

use hex_core::NetworkKind;
use hex_sim::rail::{CAR_LENGTH, CONSIST};
use hex_sim::traffic::LOOK_AHEAD;
use hex_sim::{DriveInput, Exit, PlayerLost, Pose, Simulation, TICK_SECONDS, VehicleKind, geom};

pub const CAR_WIDTH: f32 = 2.0;

pub const GO: DriveInput = DriveInput {
    throttle: 1.0,
    brake: 0.0,
    exit: None,
};
pub const COAST: DriveInput = DriveInput {
    throttle: 0.0,
    brake: 0.0,
    exit: None,
};
pub const STOP: DriveInput = DriveInput {
    throttle: 0.0,
    brake: 1.0,
    exit: None,
};

pub fn go(exit: Exit) -> DriveInput {
    DriveInput {
        exit: Some(exit),
        ..GO
    }
}

/// Whether two boxes (pose, half length, half width) overlap: the separating axis test, written
/// again here so the tests do not trust the crate's own.
pub fn boxes(a: (Pose, f32, f32), b: (Pose, f32, f32)) -> bool {
    let corners = |(p, l, w): (Pose, f32, f32)| {
        let side = [-p.dir[1], p.dir[0]];
        [(l, w), (l, -w), (-l, w), (-l, -w)].map(|(x, y)| {
            [
                p.pos[0] + p.dir[0] * x + side[0] * y,
                p.pos[1] + p.dir[1] * x + side[1] * y,
            ]
        })
    };
    let (ca, cb) = (corners(a), corners(b));
    let axes = [
        a.0.dir,
        [-a.0.dir[1], a.0.dir[0]],
        b.0.dir,
        [-b.0.dir[1], b.0.dir[0]],
    ];
    !axes.iter().any(|ax| {
        let span = |c: &[[f32; 2]; 4]| {
            c.iter()
                .map(|p| geom::dot(*p, *ax))
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(v), hi.max(v))
                })
        };
        let ((a0, a1), (b0, b1)) = (span(&ca), span(&cb));
        a1 <= b0 || b1 <= a0
    })
}

pub fn car_box(p: Pose) -> (Pose, f32, f32) {
    (p, 0.5 * CAR_LENGTH, 0.5 * CAR_WIDTH)
}

/// Every train vehicle's body at `alpha`: 8.94 or 7.14 m over buffers, 2.7 m wide.
pub fn train_boxes(sim: &Simulation, alpha: f32) -> Vec<(Pose, f32, f32)> {
    assert_eq!(CONSIST.len(), 3);
    sim.rails()
        .trains()
        .iter()
        .flat_map(|t| t.vehicles(alpha))
        .map(|v| {
            let half = if v.kind == VehicleKind::Engine {
                4.47
            } else {
                3.57
            };
            (v.pose, half, 1.35)
        })
        .collect()
}

/// What a checked drive has seen.
#[derive(Default)]
pub struct Watch {
    pub ticks: u64,
    /// The hardest braking seen (m/s²).
    pub hardest: f32,
    pub fastest: f32,
    /// Ticks the car stood still.
    pub stood: u64,
    last: Option<(Pose, f32)>,
}

/// One tick under `input`, checked. `Some` when the car was lost on it.
pub fn tick(sim: &mut Simulation, input: DriveInput, watch: &mut Watch) -> Option<PlayerLost> {
    sim.drive(input);
    sim.tick();
    watch.ticks += 1;
    let t = watch.ticks;
    let Some(p) = sim.player() else {
        let (why, _) = sim.player_lost().expect("a car that went has a reason");
        watch.last = None;
        return Some(why);
    };
    let (from, to) = (p.pose_at(0.0), p.pose_at(1.0));
    let v = p.speed();
    if let Some((last, was)) = watch.last {
        let jump = geom::dist(last.pos, from.pos);
        assert!(
            jump < 0.03,
            "tick {t}: the car jumped {jump} m between ticks"
        );
        let turn = geom::dot(last.dir, to.dir).clamp(-1.0, 1.0).acos();
        assert!(turn.to_degrees() < 20.0, "tick {t}: turned {turn} rad");
        watch.hardest = watch.hardest.max((was - v) / TICK_SECONDS);
    }
    let moved = geom::dist(from.pos, to.pos);
    assert!(
        moved <= v * TICK_SECONDS + 1e-2,
        "tick {t}: {moved} m at {v}"
    );
    assert!((0.0..=hex_sim::player::TOP_SPEED + 1e-3).contains(&v));
    watch.fastest = watch.fastest.max(v);
    watch.stood += u64::from(v == 0.0);
    watch.last = Some((to, v));
    let me = car_box(to);
    for c in sim.cars() {
        let o = car_box(c.pose_at(1.0));
        assert!(
            !boxes(me, o),
            "tick {t}: overlaps car {:?} at {:?}, player {to:?} {:?}, car waiting, phase {:?}",
            c.id(),
            c.pose_at(1.0),
            p.limit(),
            c.phase()
        );
    }
    for c in sim.parked() {
        assert!(!boxes(me, car_box(c.pose())), "tick {t}: on a parked car");
    }
    for alpha in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let me = car_box(p.pose_at(alpha));
        for v in train_boxes(sim, alpha) {
            assert!(!boxes(me, v), "tick {t}: a train hit the car at {to:?}");
        }
    }
    let net = sim.network(NetworkKind::Road);
    let off = net
        .links()
        .map(|(_, l)| geom::distance_to_polyline(to.pos, l.points()))
        .fold(f32::INFINITY, f32::min);
    assert!(off <= 3.0, "tick {t}: {off} m off the road");
    if !p.turning() {
        let ahead = p.path().length() - p.distance();
        assert!(
            p.road_end().is_some() || ahead >= LOOK_AHEAD + v * v / 14.0,
            "tick {t}: only {ahead} m of path at {v} m/s"
        );
        for l in p.links() {
            assert!(net.link(l).is_some(), "tick {t}: its path uses a dead link");
        }
    }
    None
}

/// Ticks under `input` until `done`, at most `max` ticks. Returns whether it came about.
pub fn until(
    sim: &mut Simulation,
    watch: &mut Watch,
    input: DriveInput,
    max: usize,
    mut done: impl FnMut(&Simulation) -> bool,
) -> bool {
    for _ in 0..max {
        if done(sim) {
            return true;
        }
        if tick(sim, input, watch).is_some() {
            return false;
        }
    }
    done(sim)
}
