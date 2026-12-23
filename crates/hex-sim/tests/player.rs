//! The car a player drives (P8): placing it, how it moves, choosing exits, turning round, leaving,
//! world edits under it, and what it may not change in the rest of the simulation.

mod common;
#[path = "common/player.rs"]
mod driver;

use common::*;
use driver::*;
use hex_core::{Axial, HEX_RADIUS};
use hex_sim::{
    CAR_FADE_TICKS, Car, DriveInput, Exit, Limit, PLAYER_CAR, PlayerLost, SimConfig, Simulation,
    SpawnRefusal, TICK_SECONDS, TurnRefusal, geom,
};

fn quiet() -> SimConfig {
    SimConfig {
        spawn_per_destination_hz: 0.0,
        ..Default::default()
    }
}

fn busy() -> SimConfig {
    SimConfig {
        spawn_per_destination_hz: 0.5,
        ..Default::default()
    }
}

fn at(q: i32, r: i32) -> [f32; 2] {
    Axial::new(q, r).to_world(HEX_RADIUS)
}

/// Tiles put straight into a simulation, without the world's placement rules.
fn lay(config: SimConfig, tiles: &[(i32, i32, &str, u8)]) -> Simulation {
    let c = catalog();
    let mut sim = Simulation::new(1, config);
    for (q, r, id, rot) in tiles {
        sim.apply_place(Axial::new(*q, *r), c.get(id).expect("builtin"), *rot);
    }
    sim
}

/// A straight road along r = 0 from q = 0 to `n - 1`.
fn straight(n: i32) -> Simulation {
    let tiles: Vec<_> = (0..n).map(|q| (q, 0, "road_straight", 0)).collect();
    lay(quiet(), &tiles)
}

const EAST: Option<[f32; 2]> = Some([1.0, 0.0]);
const WEST: Option<[f32; 2]> = Some([-1.0, 0.0]);

// --- Spawning -------------------------------------------------------------------------------

#[test]
fn it_spawns_at_rest_on_the_lane_that_goes_the_way_asked() {
    for (heading, side) in [(EAST, 1.0), (WEST, -1.0)] {
        let mut sim = straight(4);
        let mid = at(1, 0);
        // Nearer the lane going west: the heading decides, not the distance.
        sim.spawn_player([mid[0], mid[1] - 2.0], 6.0, heading)
            .unwrap();
        let p = sim.player().unwrap();
        let pose = p.pose_at(1.0);
        assert!((pose.dir[0] - side).abs() < 1e-3, "{pose:?}");
        assert!(
            (pose.pos[1] - (mid[1] + 1.5 * side)).abs() < 1e-2,
            "{pose:?}"
        );
        assert!((pose.pos[0] - mid[0]).abs() < 1e-2);
        assert_eq!(p.speed(), 0.0);
        assert_eq!(p.pose_at(0.0), p.pose_at(1.0));
        let beside = p.beside().expect("the verge is free");
        assert!((geom::dist(beside.pos, pose.pos) - 2.0).abs() < 1e-3);
        assert!((beside.pos[1] - mid[1]).abs() > 3.0, "off the road");
    }
    // Without a heading the nearest lane wins.
    let mut sim = straight(4);
    let mid = at(1, 0);
    sim.spawn_player([mid[0], mid[1] - 2.0], 6.0, None).unwrap();
    assert!(sim.player().unwrap().pose_at(1.0).dir[0] < 0.0);
}

#[test]
fn spawning_is_refused_with_a_reason() {
    let mut sim = straight(4);
    let mid = at(1, 0);
    assert_eq!(
        sim.spawn_player([mid[0], mid[1] + 40.0], 6.0, None),
        Err(SpawnRefusal::NoRoad)
    );
    sim.spawn_player(mid, 6.0, EAST).unwrap();
    assert_eq!(
        sim.spawn_player(mid, 6.0, EAST),
        Err(SpawnRefusal::AlreadyDriving)
    );
    // On a crossing's deck and at its stop line, either way; past it, clear.
    let c = Axial::new(0, 0);
    let sim = lay(
        quiet(),
        &[
            (0, 0, "rail_road_crossing", 0),
            (0, 1, "road_straight", 1),
            (0, -1, "road_straight", 1),
        ],
    );
    let dir = geom::sub(at(0, 1), at(0, 0));
    let dir = geom::scale(dir, 1.0 / geom::len(dir));
    for d in [-9.0, -7.0, -3.0, 0.0, 3.0, 7.0, 12.0] {
        let p = geom::add(c.to_world(HEX_RADIUS), geom::scale(dir, d));
        assert_eq!(
            sim.player_place(p, 5.0, Some(dir)),
            Err(SpawnRefusal::Crossing),
            "{d} m along"
        );
    }
    for d in [-11.0, 17.0] {
        let p = geom::add(c.to_world(HEX_RADIUS), geom::scale(dir, d));
        assert!(sim.player_place(p, 5.0, Some(dir)).is_ok(), "{d} m along");
    }
    // In front of the bakery's forecourt.
    let sim = lay(
        quiet(),
        &[
            (0, 0, "bakery", 0),
            (1, 0, "road_straight", 0),
            (-1, 0, "road_straight", 0),
        ],
    );
    let mouth = geom::add(at(0, 0), [2.0, 0.0]);
    for heading in [EAST, WEST] {
        assert_eq!(
            sim.player_place(mouth, 5.0, heading),
            Err(SpawnRefusal::Forecourt)
        );
        assert!(sim.player_place(at(1, 0), 5.0, heading).is_ok());
    }
}

#[test]
fn it_never_spawns_on_or_in_front_of_another_car() {
    let mut scene = Scene::with(5, busy(), &ring_and_pair());
    let (mut taken, mut free) = (0, 0);
    for _ in 0..600 {
        scene.sim.tick();
        for car in scene.sim.cars() {
            let pose = car.pose_at(1.0);
            let place = scene.sim.player_place(pose.pos, 3.0, Some(pose.dir));
            // A car on a house's drive may stand within reach of clear road.
            if let Ok(p) = place {
                assert!(
                    !boxes(car_box(p), car_box(pose)),
                    "on top of {:?}",
                    car.id()
                );
            } else {
                taken += 1;
            }
        }
        if let Ok(p) = scene.sim.player_place(at(0, 1), 20.0, None) {
            free += 1;
            for car in scene.sim.cars() {
                assert!(!boxes(car_box(p), car_box(car.pose_at(1.0))));
            }
        }
    }
    assert!(taken > 100 && free > 100, "{taken} {free}");
}

// --- Motion ---------------------------------------------------------------------------------

#[test]
fn it_accelerates_coasts_and_brakes_at_real_rates() {
    use hex_sim::player::{ACCEL, BRAKE, COAST as ROLL, TOP_SPEED};
    let mut sim = straight(12);
    sim.spawn_player(at(0, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    let mut n = 0;
    while sim.player().unwrap().speed() < TOP_SPEED - 1e-3 {
        let was = sim.player().unwrap().speed();
        tick(&mut sim, GO, &mut w);
        let gain = sim.player().unwrap().speed() - was;
        assert!(gain <= ACCEL * TICK_SECONDS + 1e-3, "{gain}");
        n += 1;
        assert!(n < 80, "never reached top speed");
    }
    assert!((n as f32 * TICK_SECONDS - TOP_SPEED / ACCEL).abs() < 0.2);
    let was = sim.player().unwrap().speed();
    tick(&mut sim, COAST, &mut w);
    let lost = was - sim.player().unwrap().speed();
    assert!((lost - ROLL * TICK_SECONDS).abs() < 1e-2, "{lost}");
    // Half throttle holds no lower top speed: it only gains more slowly.
    let was = sim.player().unwrap().speed();
    let half = DriveInput {
        throttle: 0.5,
        ..GO
    };
    tick(&mut sim, half, &mut w);
    assert!(sim.player().unwrap().speed() > was);
    let start = sim.player().unwrap().pose_at(1.0).pos;
    assert!(until(&mut sim, &mut w, STOP, 60, |s| s
        .player()
        .unwrap()
        .speed()
        == 0.0));
    let run = geom::dist(start, sim.player().unwrap().pose_at(1.0).pos);
    let want = TOP_SPEED * TOP_SPEED / (2.0 * BRAKE);
    assert!((run - want).abs() < 1.0, "stopped in {run} m, not {want}");
    assert!(w.hardest <= BRAKE + 0.05, "{}", w.hardest);
    // Interpolation runs between the two ticks.
    tick(&mut sim, GO, &mut w);
    tick(&mut sim, GO, &mut w);
    let p = sim.player().unwrap();
    let (a, b, m) = (p.pose_at(0.0), p.pose_at(1.0), p.pose_at(0.5));
    assert!((geom::dist(a.pos, m.pos) - 0.5 * geom::dist(a.pos, b.pos)).abs() < 1e-3);
}

#[test]
fn it_slows_for_a_tight_bend_and_stays_on_its_lane() {
    let mut speeds = vec![];
    for (id, rot) in [("road_bend_60", 3u8), ("road_bend_120", 3)] {
        let c = catalog();
        let mut sim = Simulation::new(1, quiet());
        for q in -3..0 {
            sim.apply_place(Axial::new(q, 0), c.get("road_straight").unwrap(), 0);
        }
        sim.apply_place(Axial::new(0, 0), c.get(id).unwrap(), rot);
        // Its other edge's road: on along whichever edge the bend leaves by.
        let out = if id == "road_bend_60" { 4u8 } else { 5 };
        let mut cell = Axial::new(0, 0);
        for _ in 0..3 {
            cell = cell.neighbor(out);
            sim.apply_place(cell, c.get("road_straight").unwrap(), out % 3);
        }
        sim.spawn_player(at(-3, 0), 5.0, EAST).unwrap();
        let mut w = Watch::default();
        let mut slowest = f32::INFINITY;
        let mut bent = false;
        for _ in 0..400 {
            tick(&mut sim, GO, &mut w);
            let p = sim.player().unwrap();
            if geom::dist(p.pose_at(1.0).pos, at(0, 0)) < 12.0 {
                slowest = slowest.min(p.speed());
                bent |= p.limit() == Limit::Bend;
            }
        }
        assert!(bent, "{id}: the bend never held it");
        assert!(w.fastest > 9.0 && w.hardest <= 7.1, "{id} {}", w.hardest);
        let p = sim.player().unwrap().pose_at(1.0);
        assert!(geom::dist(p.pos, at(0, 0)) > 14.0, "{id}: it got round");
        speeds.push(slowest);
    }
    assert!(
        speeds[0] < speeds[1] && speeds[0] > 2.5,
        "the tighter bend is slower: {speeds:?}"
    );
}

#[test]
fn a_ramp_and_the_raised_road_beyond_are_road_like_any_other() {
    let mut scene = Scene::with(
        1,
        quiet(),
        &[
            Edit::Place(Axial::new(1, 0), "house_cluster", 0),
            Edit::Place(Axial::new(2, 0), "road_straight", 0),
            Edit::Place(Axial::new(3, 0), "road_ramp", 0),
            Edit::PlaceAt(Axial::new(4, 0), "road_straight", 0, 1),
            Edit::PlaceAt(Axial::new(5, 0), "road_straight", 0, 1),
        ],
    );
    scene.sim.spawn_player(at(2, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    assert!(until(&mut scene.sim, &mut w, GO, 400, |s| {
        s.player().unwrap().pose_at(1.0).pos[0] > at(5, 0)[0]
    }));
    // And down again.
    assert!(until(&mut scene.sim, &mut w, GO, 200, |s| {
        s.player().unwrap().speed() == 0.0
    }));
    scene.sim.turn_round().unwrap();
    assert!(until(&mut scene.sim, &mut w, GO, 800, |s| {
        s.player().unwrap().pose_at(1.0).pos[0] < at(2, 0)[0]
    }));
}

#[test]
fn a_tunnel_lights_its_lamps_and_nobody_steps_out_in_it() {
    let mut scene = Scene::with(1, quiet(), &tunnel_layout());
    scene.sim.spawn_player(at(2, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    assert_eq!(scene.sim.player().unwrap().lamps_at(1.0), 0.0);
    let (mut inside, mut last) = (0, 0.0);
    let mut out = false;
    for _ in 0..400 {
        tick(&mut scene.sim, GO, &mut w);
        let p = scene.sim.player().unwrap();
        let lamp = p.lamps_at(1.0);
        assert!((lamp - last).abs() < 0.06, "lamps ramp: {last} to {lamp}");
        last = lamp;
        if p.in_tunnel() {
            inside += 1;
            assert_eq!(lamp, 1.0);
            assert_eq!(p.beside(), None);
        } else if inside > 0 && lamp == 0.0 {
            out = true;
        }
    }
    assert!(inside > 50 && out, "{inside}");
    // Leaving hidden road is no place to spawn either.
    scene.sim.leave(0);
    let mid = geom::lerp(at(4, 0), at(5, 0), 0.5);
    assert_eq!(
        scene.sim.player_place(mid, 5.0, EAST),
        Err(SpawnRefusal::NoRoad)
    );
}

// --- Junctions ------------------------------------------------------------------------------

/// A Y junction at the origin entered from the west, with two straights on each arm.
fn fork() -> Simulation {
    // road_junction joins edges 0, 2 and 4; turned by one: 1, 3 and 5.
    lay(
        quiet(),
        &[
            (-3, 0, "road_straight", 0),
            (-2, 0, "road_straight", 0),
            (-1, 0, "road_straight", 0),
            (0, 0, "road_junction", 1),
            (0, 1, "road_straight", 1),
            (0, 2, "road_straight", 1),
            (1, -1, "road_straight", 2),
            (2, -2, "road_straight", 2),
        ],
    )
}

#[test]
fn the_exit_chosen_is_the_one_taken_and_a_late_choice_waits_for_the_next_junction() {
    for (press, end) in [
        (None, at(0, 2)),
        (Some(Exit::Right), at(0, 2)),
        (Some(Exit::Left), at(2, -2)),
        // A Y has no way straight on, so asking for it changes nothing.
        (Some(Exit::Straight), at(0, 2)),
    ] {
        let mut sim = fork();
        sim.spawn_player(at(-3, 0), 5.0, EAST).unwrap();
        let mut w = Watch::default();
        let j = sim.player().unwrap().junctions().to_vec();
        // The junction is farther than the path laid at first; drive until it is seen.
        assert!(j.len() <= 1);
        assert!(until(&mut sim, &mut w, GO, 200, |s| {
            !s.player().unwrap().junctions().is_empty()
        }));
        let j = sim.player().unwrap().junctions()[0].clone();
        assert_eq!(j.exits, vec![Exit::Left, Exit::Right]);
        assert_eq!(j.chosen, Exit::Right, "a tie goes right");
        assert!(!j.locked && j.distance > 26.0, "{j:?}");
        tick(&mut sim, DriveInput { exit: press, ..GO }, &mut w);
        let want = if press == Some(Exit::Left) {
            Exit::Left
        } else {
            Exit::Right
        };
        assert_eq!(sim.player().unwrap().junctions()[0].chosen, want);
        // Once locked, a press changes nothing here.
        assert!(until(&mut sim, &mut w, GO, 200, |s| {
            s.player().unwrap().junctions()[0].locked
        }));
        let other = if want == Exit::Left {
            Exit::Right
        } else {
            Exit::Left
        };
        for _ in 0..5 {
            tick(&mut sim, go(other), &mut w);
            assert_eq!(sim.player().unwrap().junctions()[0].chosen, want);
        }
        assert!(until(&mut sim, &mut w, GO, 400, |s| {
            let p = s.player().unwrap();
            p.speed() == 0.0 && p.road_end().is_some()
        }));
        let p = sim.player().unwrap().pose_at(1.0).pos;
        assert!(geom::dist(p, end) < 14.0, "{press:?} ended at {p:?}");
        assert!(w.hardest <= 7.1, "{}", w.hardest);
    }
}

#[test]
fn a_changed_choice_leaves_the_claimed_road_alone() {
    let mut sim = fork();
    sim.spawn_player(at(-2, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    for k in 0..200 {
        let exit = if k % 2 == 0 { Exit::Left } else { Exit::Right };
        let p = sim.player().unwrap();
        // What the traffic rules saw last tick must still be there: up to what the car claims.
        let v = p.speed();
        // The stopping distance, a queue spacing and a merge's hold line.
        let reach = if v > 0.0 {
            (v * v / 14.0 + v * TICK_SECONDS + 10.85).min(18.0)
        } else {
            2.7
        };
        let seen: Vec<_> = (0..)
            .map(|i| i as f32 * 0.5)
            .take_while(|d| *d <= reach)
            .map(|d| p.path().pose_at_distance(p.distance() + d).pos)
            .collect();
        let open = p.junctions().iter().any(|j| !j.locked);
        tick(&mut sim, go(exit), &mut w);
        let p = sim.player().unwrap();
        if open {
            assert_eq!(
                p.junctions()[0].chosen,
                exit,
                "tick {k}: an open junction obeys"
            );
        }
        for q in seen {
            let off = geom::distance_to_polyline(q, p.path().points());
            assert!(off < 0.05, "tick {k}: the claimed lane moved {off} m");
        }
    }
}

#[test]
fn a_standing_car_can_still_choose_at_the_junction_it_waits_before() {
    let mut sim = fork();
    sim.spawn_player([at(0, 0)[0] - 14.0, 0.0], 5.0, EAST)
        .unwrap();
    let mut w = Watch::default();
    tick(&mut sim, STOP, &mut w);
    assert!(!sim.player().unwrap().junctions()[0].locked);
    tick(
        &mut sim,
        DriveInput {
            exit: Some(Exit::Left),
            ..STOP
        },
        &mut w,
    );
    assert_eq!(sim.player().unwrap().junctions()[0].chosen, Exit::Left);
}

// --- Road ends and turning round ------------------------------------------------------------

#[test]
fn it_stops_at_a_road_end_and_turns_round_there() {
    let mut sim = straight(3);
    sim.spawn_player(at(0, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    assert_eq!(sim.turn_round(), Ok(()), "anywhere on a straight");
    sim.leave(0);
    sim.spawn_player(at(0, 0), 5.0, EAST).unwrap();
    assert!(until(&mut sim, &mut w, GO, 400, |s| {
        let p = s.player().unwrap();
        p.speed() == 0.0 && p.limit() == Limit::RoadEnd
    }));
    assert!(w.hardest <= 7.1, "{}", w.hardest);
    let p = sim.player().unwrap();
    assert!(p.road_end().unwrap() < 0.05);
    let end = at(2, 0)[0] + APOTHEM;
    assert!((end - p.pose_at(1.0).pos[0] - hex_sim::player::END_STOP).abs() < 0.05);
    sim.turn_round().unwrap();
    assert_eq!(sim.turn_round(), Err(TurnRefusal::Moving));
    let mut backed = false;
    let mut n = 0;
    while sim.player().unwrap().turning() {
        tick(&mut sim, COAST, &mut w);
        backed |= sim.player().unwrap().reversing();
        n += 1;
        assert!(n < 200, "the turn never ended");
    }
    assert!(backed && n < 160, "{n} ticks");
    let p = sim.player().unwrap().pose_at(1.0);
    assert!(p.dir[0] < -0.999, "{p:?}");
    assert!(
        (p.pos[1] + 1.5).abs() < 0.05,
        "on the lane going back: {p:?}"
    );
    assert!(until(&mut sim, &mut w, GO, 400, |s| {
        s.player().unwrap().pose_at(1.0).pos[0] < at(0, 0)[0]
    }));
}

#[test]
fn turning_round_is_refused_with_a_reason() {
    let mut sim = straight(3);
    assert_eq!(sim.turn_round(), Err(TurnRefusal::NoCar));
    sim.spawn_player(at(0, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    for _ in 0..10 {
        tick(&mut sim, GO, &mut w);
    }
    assert_eq!(sim.turn_round(), Err(TurnRefusal::Moving));
    // Beside a railway.
    let mut sim = lay(
        quiet(),
        &[
            (0, 0, "rail_road_crossing", 0),
            (0, 1, "road_straight", 1),
            (0, -1, "road_straight", 1),
        ],
    );
    let dir = geom::sub(at(0, 1), at(0, 0));
    let dir = geom::scale(dir, 1.0 / geom::len(dir));
    sim.spawn_player(geom::scale(dir, -11.0), 5.0, Some(dir))
        .unwrap();
    let mut w = Watch::default();
    // Up to the stop line of the open crossing, held there by hand.
    assert!(until(&mut sim, &mut w, GO, 40, |s| {
        geom::dot(s.player().unwrap().pose_at(1.0).pos, dir) > -9.0
    }));
    assert!(until(&mut sim, &mut w, STOP, 40, |s| {
        s.player().unwrap().speed() == 0.0
    }));
    // Turning forward would reach the track, so it backs first or says why not; it never fouls it.
    let _ = sim.turn_round();
    for _ in 0..200 {
        tick(&mut sim, COAST, &mut w);
    }
}

// --- Leaving --------------------------------------------------------------------------------

#[test]
fn leaving_fades_it_out_and_frees_the_road() {
    let mut sim = straight(4);
    sim.spawn_player(at(1, 0), 5.0, EAST).unwrap();
    sim.leave(CAR_FADE_TICKS);
    assert_eq!(sim.turn_round(), Err(TurnRefusal::NoCar));
    let mut w = Watch::default();
    let mut fades = vec![sim.fade(PLAYER_CAR, 1.0)];
    for _ in 0..CAR_FADE_TICKS {
        assert_eq!(tick(&mut sim, GO, &mut w), None);
        assert_eq!(sim.player().unwrap().speed(), 0.0, "its pedals are dead");
        fades.extend([0.0, 0.5, 1.0].map(|a| sim.fade(PLAYER_CAR, a)));
    }
    assert!(fades.windows(2).all(|w| w[1] >= w[0]), "{fades:?}");
    assert_eq!((fades[0], *fades.last().unwrap()), (0.0, 1.0));
    assert_eq!(tick(&mut sim, GO, &mut w), Some(PlayerLost::Left));
    assert!(sim.player().is_none());
    sim.spawn_player(at(1, 0), 5.0, EAST).unwrap();
    assert_eq!(sim.player_lost(), None);
    sim.leave(0);
    assert!(sim.player().is_none(), "at once under reduced motion");
}

// --- World edits ----------------------------------------------------------------------------

#[test]
fn a_bulldozed_tile_under_it_takes_it_away_and_one_ahead_ends_its_road() {
    let mut sim = straight(6);
    sim.spawn_player(at(2, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    for _ in 0..30 {
        tick(&mut sim, GO, &mut w);
    }
    sim.apply_bulldoze(Axial::new(5, 0));
    assert!(until(&mut sim, &mut w, GO, 300, |s| {
        let p = s.player().unwrap();
        p.speed() == 0.0 && p.limit() == Limit::RoadEnd
    }));
    let x = sim.player().unwrap().pose_at(1.0).pos[0];
    assert!(x < at(4, 0)[0] + APOTHEM && x > at(4, 0)[0], "{x}");
    // Its road grows again, and it drives on.
    let c = catalog();
    sim.apply_place(Axial::new(5, 0), c.get("road_straight").unwrap(), 0);
    assert!(until(&mut sim, &mut w, GO, 300, |s| {
        s.player().unwrap().pose_at(1.0).pos[0] > at(5, 0)[0]
    }));
    sim.apply_bulldoze(Axial::new(5, 0));
    assert_eq!(tick(&mut sim, GO, &mut w), Some(PlayerLost::RoadGone));
}

#[test]
fn a_road_cut_just_ahead_still_leaves_it_somewhere_to_turn() {
    // Every place on the tile, at every speed: it stays or is taken away for its road, and one
    // that stays can turn round once it stands.
    let mut turned = 0;
    for from in 0..10 {
        for go in [0, 10, 30, 60] {
            let mut sim = straight(8);
            let x = at(1, 0)[0] + 2.7 * from as f32;
            sim.spawn_player([x, 0.0], 5.0, EAST).unwrap();
            let mut w = Watch::default();
            for _ in 0..go {
                tick(&mut sim, GO, &mut w);
            }
            let here = sim.player().unwrap().pose_at(1.0).pos;
            let ahead = Axial::new(((here[0] / (2.0 * APOTHEM)).round()) as i32 + 1, 0);
            sim.apply_bulldoze(ahead);
            let mut lost = None;
            for _ in 0..200 {
                lost = lost.or(tick(&mut sim, GO, &mut w));
            }
            if lost.is_some() {
                assert_eq!(lost, Some(PlayerLost::RoadGone));
                continue;
            }
            assert_eq!(sim.player().unwrap().speed(), 0.0);
            sim.turn_round()
                .unwrap_or_else(|e| panic!("from {from} go {go}: {e:?}"));
            assert!(until(&mut sim, &mut w, GO, 400, |s| {
                s.player().unwrap().pose_at(1.0).pos[0] < here[0] - 5.0
            }));
            turned += 1;
        }
    }
    assert!(turned > 20, "{turned}");
}

#[test]
fn a_tunnel_added_or_removed_changes_its_road() {
    // Removed with the car inside: it goes, with the reason.
    let mut scene = Scene::with(1, quiet(), &tunnel_layout());
    scene.sim.spawn_player(at(2, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    assert!(until(&mut scene.sim, &mut w, GO, 400, |s| {
        s.player().unwrap().in_tunnel()
    }));
    for _ in 0..20 {
        tick(&mut scene.sim, GO, &mut w);
    }
    assert!(scene.sim.player().unwrap().in_tunnel());
    scene.undo();
    assert_eq!(
        tick(&mut scene.sim, GO, &mut w),
        Some(PlayerLost::TunnelGone)
    );
    // Before it: the arch is a dead end, and with the cover back the road runs on.
    scene.redo();
    scene.sim.spawn_player(at(2, 0), 5.0, EAST).unwrap();
    let mut w = Watch::default();
    tick(&mut scene.sim, GO, &mut w);
    scene.undo();
    assert!(until(&mut scene.sim, &mut w, GO, 300, |s| {
        let p = s.player().unwrap();
        p.speed() == 0.0 && p.limit() == Limit::RoadEnd
    }));
    scene.redo();
    assert!(until(&mut scene.sim, &mut w, GO, 400, |s| {
        s.player().unwrap().in_tunnel()
    }));
}

/// Random edits all round a car driven at random: it stays on a valid path or goes for a reason.
#[test]
fn random_edits_never_break_it() {
    let (mut kept, mut lost, mut turns) = (0u64, 0, 0);
    for seed in 0..12u64 {
        let mut scene = Scene::new(seed, busy());
        let mut rng = TestRng(seed * 77 + 5);
        for _ in 0..120 {
            if let Some(e) = random_edit(&scene.world, &scene.catalog, &mut rng) {
                scene.apply(&e);
            }
        }
        let mut w = Watch::default();
        let mut input = GO;
        let mut undone = false;
        for t in 0..2500 {
            // Now and then the very tile it is on or the next one goes, if the world allows.
            if t % 150 == 149
                && let Some(p) = scene.sim.player()
            {
                let links = p.links();
                let cell = links[rng.below(links.len())].cell;
                if scene.world.can_bulldoze(&scene.catalog, cell).is_ok() {
                    scene.apply(&Edit::Bulldoze(cell));
                    undone = false;
                }
            }
            if t % 12 == 7 {
                match rng.below(8) {
                    0 if !undone => {
                        scene.undo();
                        undone = true;
                    }
                    1 if undone => {
                        scene.redo();
                        undone = false;
                    }
                    _ => {
                        if let Some(e) = random_edit(&scene.world, &scene.catalog, &mut rng) {
                            scene.apply(&e);
                            undone = false;
                        }
                    }
                }
            }
            if t % 25 == 0 {
                let exit = [Exit::Left, Exit::Straight, Exit::Right][rng.below(3)];
                input = [go(exit), GO, GO, COAST, STOP][rng.below(5)];
            }
            if scene.sim.player().is_none() {
                let cells: Vec<Axial> = scene.world.tiles().keys().copied().collect();
                let p = cells[rng.below(cells.len())].to_world(HEX_RADIUS);
                if scene.sim.spawn_player(p, 12.0, None).is_err() {
                    scene.sim.tick();
                    continue;
                }
                w = Watch::default();
            }
            if t % 40 == 0 && scene.sim.turn_round().is_ok() {
                turns += 1;
            }
            match tick(&mut scene.sim, input, &mut w) {
                None => kept += 1,
                Some(why) => {
                    assert!(
                        matches!(why, PlayerLost::RoadGone | PlayerLost::TunnelGone),
                        "seed {seed} tick {t}: {why:?}"
                    );
                    lost += 1;
                }
            }
        }
    }
    println!("kept {kept} lost {lost} turns {turns}");
    assert!(
        kept > 5000 && lost > 5 && turns > 10,
        "{kept} {lost} {turns}"
    );
}

/// The tile under it, or the next one, swapped for every road tile at every turn, at any speed.
#[test]
fn a_tile_replaced_under_or_ahead_of_it_leaves_it_on_a_road_or_takes_it_away() {
    let c = catalog();
    let (mut kept, mut lost) = (0, 0);
    let ids = [
        "road_straight",
        "road_bend_60",
        "road_bend_120",
        "road_junction",
        "road_ramp",
        "road_tunnel_portal",
        "rail_road_crossing",
        "river_road_bridge",
        "bakery",
        "factory",
        "house_cluster",
        "meadow",
    ];
    for id in ids {
        for rot in 0..6u8 {
            for (go, ahead) in [(0, 0), (12, 0), (45, 0), (30, 1), (50, 1)] {
                let mut sim = straight(8);
                sim.spawn_player(at(1, 0), 5.0, EAST).unwrap();
                let mut w = Watch::default();
                for _ in 0..go {
                    tick(&mut sim, GO, &mut w);
                }
                let x = sim.player().unwrap().pose_at(1.0).pos[0];
                let q = (x / (2.0 * APOTHEM)).round() as i32 + ahead;
                sim.apply_place(Axial::new(q, 0), c.get(id).unwrap(), rot);
                let mut gone = None;
                for t in 0..250 {
                    let input = if t % 60 == 59 { STOP } else { GO };
                    gone = gone.or(tick(&mut sim, input, &mut w));
                }
                match gone {
                    None => kept += 1,
                    Some(why) => {
                        assert_eq!(why, PlayerLost::RoadGone, "{id} {rot} {go} {ahead}");
                        assert!(ahead == 0, "{id} turned {rot} ahead of it took it away");
                        lost += 1;
                    }
                }
            }
        }
    }
    println!("kept {kept} lost {lost}");
    assert!(kept > 150 && lost > 50, "{kept} {lost}");
}

// --- The rest of the simulation -------------------------------------------------------------

type Shot = Vec<(u64, [u32; 6])>;

fn shot(sim: &Simulation) -> Shot {
    let bits = |id: u64, p: geom::Pose, x: f32, y: f32| {
        (
            id,
            [p.pos[0], p.pos[1], p.dir[0], p.dir[1], x, y].map(f32::to_bits),
        )
    };
    sim.cars()
        .iter()
        .map(|c: &Car| bits(c.id().0, c.pose_at(1.0), c.distance(), c.lamps_at(1.0)))
        .chain(
            sim.parked()
                .iter()
                .map(|c| bits(c.id().0, c.pose(), c.since() as f32, 0.0)),
        )
        .collect()
}

/// [`ring_and_pair`]'s traffic and, unconnected to it, a road of its own.
fn ring_with_own_road(seed: u64) -> Simulation {
    let mut sim = Scene::with(seed, busy(), &ring_and_pair()).sim;
    let c = catalog();
    for q in 20..26 {
        sim.apply_place(Axial::new(q, 0), c.get("road_straight").unwrap(), 0);
    }
    sim
}

/// A player's car draws nothing from the generator and takes no id: driven where it meets no other
/// car, it leaves every other car, spot and train bit for bit as without it, during the drive and
/// after it.
#[test]
fn a_player_on_a_road_of_its_own_changes_nothing_else() {
    for seed in [3, 8] {
        let (mut with, mut without) = (ring_with_own_road(seed), ring_with_own_road(seed));
        let mut w = Watch::default();
        for t in 0..6000 {
            match t {
                500 | 3000 => with.spawn_player(at(20, 0), 5.0, EAST).unwrap(),
                2000 => with.leave(CAR_FADE_TICKS),
                4000 => with.leave(0),
                _ => {}
            }
            if t % 100 == 0 {
                let _ = with.turn_round();
            }
            if with.player().is_some() {
                tick(&mut with, GO, &mut w);
            } else {
                with.tick();
            }
            without.tick();
            assert_eq!(shot(&with), shot(&without), "seed {seed} tick {t}");
            assert_eq!(
                (with.spawned(), with.departures(), with.refused()),
                (without.spawned(), without.departures(), without.refused())
            );
        }
        assert!(w.fastest > 9.0 && with.departures() > 100);
    }
}

/// Driven through the traffic, the car changes when others go, but not who they are: no id is
/// skipped or used twice, the cap and every spot's books hold, and trips go on after it has left
/// at the rate they did before.
#[test]
fn a_player_in_traffic_leaves_ids_spots_and_departures_sound() {
    for seed in [3, 8, 21] {
        let mut with = Scene::with(seed, busy(), &ring_and_pair()).sim;
        let mut without = Scene::with(seed, busy(), &ring_and_pair()).sim;
        let ids = |s: &Simulation| {
            let mut v: Vec<u64> = shot(s).iter().map(|c| c.0).collect();
            v.sort();
            v
        };
        let first = ids(&without);
        for _ in 0..500 {
            with.tick();
            without.tick();
        }
        assert_eq!(shot(&with), shot(&without), "the same until it comes");
        let mut w = Watch::default();
        while with.spawn_player(at(0, 1), 20.0, None).is_err() {
            with.tick();
            without.tick();
        }
        for t in 0..3000 {
            let input = if t % 400 < 300 { GO } else { STOP };
            tick(&mut with, input, &mut w);
            without.tick();
            assert_eq!(ids(&with), first, "tick {t}");
        }
        with.leave(CAR_FADE_TICKS);
        let (a, b) = (with.departures(), without.departures());
        for _ in 0..6000 {
            with.tick();
            without.tick();
            assert_eq!(ids(&with), first);
        }
        assert!(with.player().is_none());
        assert_eq!(with.spawned(), without.spawned());
        for cell in [ring_house(0), ring_house(2), ring_house(4)] {
            for (spot, holder) in with.spots(cell) {
                if let Some(id) = holder {
                    let parked = with
                        .parked()
                        .iter()
                        .any(|c| c.id() == id && c.spot() == spot);
                    let bound = with
                        .cars()
                        .iter()
                        .any(|c| c.id() == id && c.to_spot() == spot);
                    assert!(parked || bound, "{spot:?} held by a car that is elsewhere");
                }
            }
        }
        let (a, b) = (with.departures() - a, without.departures() - b);
        assert!(a * 10 > b * 8 && b * 10 > a * 8, "trips after: {a} and {b}");
    }
}

/// The player's car is no other car's: not counted, not capped, not faded with them.
#[test]
fn it_is_outside_the_car_count_and_the_cap() {
    let mut scene = Scene::with(5, busy(), &ring_and_pair());
    while scene.sim.spawn_player(at(0, 1), 20.0, None).is_err() {
        scene.sim.tick();
    }
    let count = scene.sim.car_count();
    scene.sim.set_max_cars(0, 0);
    assert_eq!(scene.sim.car_count(), 0);
    let mut w = Watch::default();
    for _ in 0..100 {
        tick(&mut scene.sim, GO, &mut w);
    }
    assert!(scene.sim.player().is_some());
    scene.sim.set_max_cars(300, 0);
    assert_eq!(scene.sim.car_count(), count);
    assert!(scene.sim.cars().iter().all(|c| c.id() != PLAYER_CAR));
}

/// What the player's car costs a tick in a world at the car cap: with none, with one driving on a
/// road of its own, and with one in the middle of the traffic. A timing measurement, run in turns
/// so that load on the host falls on all three alike (`cargo test -p hex-sim --release --test
/// player -- --ignored --nocapture`).
#[test]
#[ignore]
fn bench_tick_with_and_without_a_player() {
    let c = catalog();
    let world = || {
        let mut sim = Simulation::new(
            99,
            SimConfig {
                spawn_per_destination_hz: 0.2,
                ..Default::default()
            },
        );
        let (junction, house) = (
            c.get("road_junction").unwrap(),
            c.get("house_cluster").unwrap(),
        );
        for i in 0..500i32 {
            let even = Axial::new(2 * i, -i);
            sim.apply_place(even, junction, 0);
            sim.apply_place(even.neighbor(4), house, 1);
            let odd = Axial::new(2 * i + 1, -i);
            sim.apply_place(odd, junction, 1);
            sim.apply_place(odd.neighbor(1), house, 4);
        }
        for q in -30..-10 {
            sim.apply_place(Axial::new(q, 0), c.get("road_straight").unwrap(), 0);
        }
        for _ in 0..400 {
            sim.tick();
        }
        sim
    };
    let mut sims = [world(), world(), world()];
    sims[1].spawn_player(at(-30, 0), 5.0, EAST).unwrap();
    // Where most cars are driving now.
    let busiest = sims[2]
        .cars()
        .iter()
        .map(|c| c.pose_at(1.0).pos)
        .max_by_key(|p| {
            let near = |c: &&Car| geom::dist(c.pose_at(1.0).pos, *p) < 60.0;
            sims[2].cars().iter().filter(near).count()
        })
        .unwrap();
    while sims[2].spawn_player(busiest, 40.0, None).is_err() {
        sims[2].tick();
    }
    let mut times: [Vec<f64>; 3] = Default::default();
    for t in 0..1500 {
        for (sim, times) in sims.iter_mut().zip(&mut times) {
            sim.drive(if t % 300 < 200 { GO } else { STOP });
            let start = std::time::Instant::now();
            sim.tick();
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for (name, times) in ["none", "alone", "in traffic"].iter().zip(&mut times) {
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        println!(
            "player {name}: mean {mean:.4} ms, p50 {:.4}, p95 {:.4}",
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
    }
}
