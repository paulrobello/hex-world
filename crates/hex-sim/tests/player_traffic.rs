//! The player's car among the others (P8): following and being followed, giving way and being given
//! way to, forecourts, parking anywhere, and traffic that recovers from all of it. Every tick
//! checks that no body overlaps the player's (`common/player.rs`), and here that none of the others
//! overlap each other for it.

mod common;
#[path = "common/player.rs"]
mod driver;

use common::*;
use driver::*;
use hex_core::{Axial, HEX_RADIUS};
use hex_sim::rail::{CAR_LENGTH, CAR_QUEUE_SPACING};
use hex_sim::{CarPhase, DriveInput, Exit, SimConfig, Simulation, geom};

fn config(hz: f32) -> SimConfig {
    SimConfig {
        spawn_per_destination_hz: hz,
        ..Default::default()
    }
}

fn at(q: i32, r: i32) -> [f32; 2] {
    Axial::new(q, r).to_world(HEX_RADIUS)
}

/// Pairs of the other cars whose bodies, 5 cm smaller all round, overlap.
fn clashes(sim: &Simulation) -> usize {
    let small = |c: &hex_sim::Car| (c.pose_at(1.0), 0.5 * CAR_LENGTH - 0.05, 0.95);
    let cars = sim.cars();
    (0..cars.len())
        .flat_map(|i| (i + 1..cars.len()).map(move |j| (i, j)))
        .filter(|&(i, j)| {
            let (a, b) = (small(&cars[i]), small(&cars[j]));
            geom::dist(a.0.pos, b.0.pos) < 6.0 && boxes(a, b)
        })
        .count()
}

/// A ring of six cells with a house outside each of three junctions. Not six junctions: there the
/// traffic overlaps and gridlocks by itself, with no player, so it could show nothing about one.
fn village(seed: u64, hz: f32) -> Simulation {
    let mut sim = Scene::with(seed, config(hz), &ring(&[0, 2, 4])).sim;
    for _ in 0..400 {
        sim.tick();
    }
    sim
}

/// House, bakery, factory, house along r = 0: a through road past two forecourts.
fn high_street(seed: u64, hz: f32) -> Simulation {
    let c = catalog();
    let mut sim = Simulation::new(seed, config(hz));
    for (q, id, rot) in [
        (0, "house_cluster", 0),
        (1, "road_straight", 0),
        (2, "bakery", 0),
        (3, "road_straight", 0),
        (4, "bakery", 3),
        (5, "road_straight", 0),
        (6, "house_cluster", 3),
    ] {
        sim.apply_place(Axial::new(q, 0), c.get(id).unwrap(), rot);
    }
    for _ in 0..400 {
        sim.tick();
    }
    sim
}

/// Spawns the player somewhere on the road, ticking until there is a gap.
fn enter(sim: &mut Simulation, near: [f32; 2]) {
    for _ in 0..4000 {
        if sim.spawn_player(near, 14.0, None).is_ok() {
            return;
        }
        sim.tick();
    }
    panic!("no gap at {near:?}");
}

/// Trips that have moved on `ticks` ticks later: each car still driving that has not stood still
/// throughout.
fn all_moving(sim: &mut Simulation, ticks: usize) -> Vec<u64> {
    let mut stuck: Vec<(u64, f32)> = sim
        .cars()
        .iter()
        .map(|c| (c.id().0, c.distance()))
        .collect();
    for _ in 0..ticks {
        sim.tick();
        assert_eq!(clashes(sim), 0);
        stuck.retain(|(id, d)| {
            sim.cars()
                .iter()
                .any(|c| c.id().0 == *id && c.distance() == *d)
        });
    }
    stuck.into_iter().map(|c| c.0).collect()
}

/// Every road car that stands still for 20 s behind a parked player has a body across its way, and
/// following those bodies back always ends at the player: no car waits for one that could move, or
/// round in a circle. A car held at the end of its lanes for one still on its drive counts that one
/// (the yard rule).
fn assert_only_blocked_by_bodies(sim: &mut Simulation, what: &str) {
    let was: Vec<(u64, f32)> = sim
        .cars()
        .iter()
        .map(|c| (c.id().0, c.distance()))
        .collect();
    for _ in 0..400 {
        sim.tick();
    }
    let stuck: Vec<&hex_sim::Car> = sim
        .cars()
        .iter()
        .filter(|c| c.distance() > 0.0 && was.contains(&(c.id().0, c.distance())))
        .collect();
    let me = sim.player().unwrap().pose_at(1.0);
    let hits = |c: &hex_sim::Car, body: geom::Pose| {
        (0..=36).any(|k| {
            let p = c.pose_at_distance(c.distance() + 0.5 * k as f32);
            boxes((p, 0.5 * CAR_LENGTH, 1.1), car_box(body))
        })
    };
    let mut held: Vec<u64> = vec![];
    loop {
        let more: Vec<u64> = stuck
            .iter()
            .filter(|c| !held.contains(&c.id().0))
            .filter(|c| {
                hits(c, me)
                    || stuck
                        .iter()
                        .filter(|o| held.contains(&o.id().0))
                        .any(|o| hits(c, o.pose_at(1.0)) || o.from_spot().cell == c.to_spot().cell)
            })
            .map(|c| c.id().0)
            .collect();
        if more.is_empty() {
            break;
        }
        held.extend(more);
    }
    let free: Vec<_> = stuck
        .iter()
        .filter(|c| !held.contains(&c.id().0))
        .map(|c| (c.id().0, c.pose_at(1.0), c.phase()))
        .collect();
    assert!(
        free.is_empty(),
        "{what}: nothing holds {free:?}, player {me:?}, held {held:?}"
    );
}

#[test]
fn driving_anyhow_through_traffic_overlaps_nobody_and_strands_nobody() {
    let (mut held, mut ticks) = (0, 0);
    for (name, make) in [
        ("village", village as fn(u64, f32) -> Simulation),
        ("high street", high_street),
    ] {
        for seed in 0..14 {
            let mut sim = make(seed, [0.3, 0.6, 1.2][seed as usize % 3]);
            let start = if name == "village" {
                at(0, 1)
            } else {
                at(3, 0)
            };
            enter(&mut sim, start);
            let mut rng = TestRng(seed + 900);
            let mut w = Watch::default();
            let mut input = GO;
            for t in 0..5000 {
                if t % 20 == 0 {
                    let exit = [Exit::Left, Exit::Straight, Exit::Right][rng.below(3)];
                    input = [go(exit), GO, GO, go(exit), COAST, STOP][rng.below(6)];
                }
                if t % 200 == 0 {
                    let _ = sim.turn_round();
                }
                assert_eq!(tick(&mut sim, input, &mut w), None, "{name} seed {seed}");
                assert_eq!(clashes(&sim), 0, "{name} seed {seed} tick {t}");
                held += u64::from(sim.player().unwrap().limit() == hex_sim::Limit::Traffic);
                ticks += 1;
            }
            sim.leave(0);
            let stuck = all_moving(&mut sim, 1500);
            assert!(stuck.is_empty(), "{name} seed {seed}: stuck {stuck:?}");
        }
    }
    println!("{ticks} ticks, held by traffic on {held}");
    assert!(held > 300);
}

#[test]
fn it_follows_the_car_ahead_and_others_queue_behind_it() {
    let (mut following, mut queued) = (0, 0);
    let mut closest = f32::INFINITY;
    for seed in 0..10 {
        let mut sim = high_street(seed, 1.0);
        enter(&mut sim, at(1, 0));
        let mut w = Watch::default();
        for t in 0..4000 {
            let input = if t % 1000 < 700 { GO } else { STOP };
            if sim.player().unwrap().limit() == hex_sim::Limit::RoadEnd {
                let _ = sim.turn_round();
            }
            tick(&mut sim, input, &mut w);
            let p = sim.player().unwrap();
            let me = p.pose_at(1.0);
            for c in sim.cars().iter().filter(|c| c.phase() == CarPhase::Road) {
                let o = c.pose_at(1.0);
                let rel = geom::sub(o.pos, me.pos);
                let (along, off) = (geom::dot(rel, me.dir), geom::cross(rel, me.dir).abs());
                if off > 0.5 || geom::dot(o.dir, me.dir) < 0.95 || along.abs() > 18.0 {
                    continue;
                }
                if along > 0.0 {
                    closest = closest.min(along);
                    following += u32::from(p.limit() == hex_sim::Limit::Traffic);
                } else if c.pose_at(0.0) == o && p.speed() == 0.0 {
                    assert!(-along >= CAR_QUEUE_SPACING - 0.02, "{along} behind it");
                    queued += 1;
                }
            }
        }
        // It brakes for the cars ahead, never slams.
        assert!(w.hardest < 7.6, "braked at {}", w.hardest);
    }
    println!("following {following} queued {queued} closest {closest}");
    assert!(following > 200 && queued > 500, "{following} {queued}");
    assert!(closest > CAR_LENGTH + 0.09, "{closest}");
}

/// Left standing for two minutes anywhere on the ring, its junctions and the road past the
/// forecourts, it holds up only what a broken-down car there would; nothing drives through it, and
/// when it goes everyone moves again.
#[test]
fn parked_anywhere_it_blocks_only_its_own_way_and_traffic_recovers() {
    let mut rows = vec![];
    for (name, make) in [
        ("village", village as fn(u64, f32) -> Simulation),
        ("high street", high_street),
    ] {
        let mut rng = TestRng(5);
        for k in 0..36u64 {
            let mut sim = make(k % 5, 0.8);
            let start = if name == "village" {
                at(
                    [1, 0, -1, -1, 0, 1][k as usize % 6],
                    [0, 1, 1, 0, -1, -1][k as usize % 6],
                )
            } else {
                at([1, 3, 5][k as usize % 3], 0)
            };
            enter(&mut sim, start);
            let mut w = Watch::default();
            for _ in 0..rng.below(120) {
                tick(&mut sim, GO, &mut w);
            }
            until(&mut sim, &mut w, STOP, 60, |s| {
                s.player().unwrap().speed() == 0.0
            });
            let before = sim.departures();
            for t in 0..2400 {
                assert_eq!(tick(&mut sim, STOP, &mut w), None);
                assert_eq!(clashes(&sim), 0, "{name} {k} tick {t}");
            }
            let during = sim.departures() - before;
            assert_only_blocked_by_bodies(&mut sim, &format!("{name} {k}"));
            sim.leave(0);
            let stuck = all_moving(&mut sim, 1500);
            assert!(stuck.is_empty(), "{name} {k}: stuck {stuck:?}");
            let before = sim.departures();
            for _ in 0..2400 {
                sim.tick();
            }
            rows.push((name, during, sim.departures() - before));
        }
    }
    for name in ["village", "high street"] {
        let of = rows.iter().filter(|r| r.0 == name);
        let (n, d, a) = of.fold((0, 0, 0), |(n, d, a), r| (n + 1, d + r.1, a + r.2));
        println!("{name}: {n} places, trips started while parked {d}, after it left {a}");
        assert!(d > 0 && a > n * 20, "{name}: {d} {a}");
    }
}

/// Standing with its nose across the merge, half way through each turn of a Y: the cars it blocks
/// wait, the ones whose way its body leaves free go on, and nobody goes through it.
#[test]
fn parked_in_a_junction_it_is_driven_round_or_waited_for_never_through() {
    let mut passed = 0;
    let mut waited = 0;
    for d in 0..30 {
        for exit in [Exit::Left, Exit::Right] {
            let mut sim = village(d % 4, 1.0);
            sim.set_max_cars(300, 0);
            enter(&mut sim, at(0, 1));
            let mut w = Watch::default();
            // Up to `d` half meters from 7 m before the node of the next junction.
            let far = 7.0 - 0.5 * d as f32;
            let mut last = f32::INFINITY;
            for _ in 0..2000 {
                let j = sim.player().unwrap().junctions().first().cloned();
                let here = j.map_or(f32::INFINITY, |j| j.distance);
                // Its nearest junction is behind it once the distance jumps up.
                if here <= far.max(0.3) || (last < 1.0 && here > 5.0) {
                    break;
                }
                last = here;
                tick(&mut sim, go(exit), &mut w);
            }
            until(&mut sim, &mut w, STOP, 60, |s| {
                s.player().unwrap().speed() == 0.0
            });
            let me = sim.player().unwrap().pose_at(1.0);
            for _ in 0..1200 {
                let was: Vec<_> = sim.cars().iter().map(|c| (c.id(), c.distance())).collect();
                assert_eq!(tick(&mut sim, STOP, &mut w), None);
                assert_eq!(clashes(&sim), 0);
                for c in sim.cars() {
                    let near = geom::dist(c.pose_at(1.0).pos, me.pos) < 9.0;
                    let still = was.contains(&(c.id(), c.distance()));
                    if near && c.phase() == CarPhase::Road {
                        waited += u32::from(still);
                        passed += u32::from(!still);
                    }
                }
            }
            assert_only_blocked_by_bodies(&mut sim, &format!("{d} {exit:?}"));
            sim.leave(0);
            let stuck = all_moving(&mut sim, 1500);
            assert!(stuck.is_empty(), "{d} {exit:?}: stuck {stuck:?}");
        }
    }
    println!("car-ticks near it: passing {passed} waiting {waited}");
    assert!(passed > 100 && waited > 1000, "{passed} {waited}");
}

/// A player waiting to go on is not kept there for good: its throttle counts it among the waiting.
/// Waits at a road's end are only printed, not bounded: there it goes on by turning round, which a
/// car beside it can block while that car waits for the queue behind the player (74 s at worst in
/// these runs). Leaving the car always works.
#[test]
fn it_gets_its_turn_in_busy_traffic() {
    let (mut longest, mut at_end) = (0, 0);
    // From light to heavy traffic: these are the runs that once jammed for good.
    for k in 0..60 {
        let (seed, hz) = (k % 20, [0.3, 0.8, 3.0][k as usize / 20]);
        let mut sim = village(seed, hz);
        enter(&mut sim, at(0, 1));
        let mut w = Watch::default();
        let mut still = 0;
        for t in 0..6000 {
            let exit = if t % 60 < 30 { Exit::Left } else { Exit::Right };
            if sim.player().unwrap().limit() == hex_sim::Limit::RoadEnd {
                let _ = sim.turn_round();
            }
            tick(&mut sim, go(exit), &mut w);
            let p = sim.player().unwrap();
            still = if p.speed() == 0.0 { still + 1 } else { 0 };
            if p.limit() == hex_sim::Limit::RoadEnd {
                at_end = at_end.max(still);
            } else {
                longest = longest.max(still);
            }
        }
    }
    println!("longest wait {longest} ticks, at a road end {at_end}");
    assert!(longest < 1200, "stood {longest} ticks");
}

/// Past the bakery's forecourt: pull-outs wait for it or it for them, whether it drives by, crawls
/// or stands anywhere along it.
#[test]
fn forecourts_and_the_player_keep_clear_of_each_other() {
    let mut visits = 0;
    for k in 0..40u64 {
        let mut sim = high_street(k, 2.0);
        enter(&mut sim, at(1, 0));
        let mut w = Watch::default();
        let aim = at(2, 0)[0] - 14.0 + 0.7 * k as f32;
        let crawl = DriveInput {
            throttle: 0.2,
            ..GO
        };
        for t in 0..3000 {
            let p = sim.player().unwrap();
            let x = p.pose_at(1.0).pos[0];
            if p.limit() == hex_sim::Limit::RoadEnd {
                let _ = sim.turn_round();
            }
            let input = if (x - aim).abs() < 2.0 && t % 1500 < 900 {
                STOP
            } else if k % 2 == 0 {
                crawl
            } else {
                GO
            };
            assert_eq!(tick(&mut sim, input, &mut w), None);
            assert_eq!(clashes(&sim), 0, "{k} tick {t}");
        }
        visits += sim
            .parked()
            .iter()
            .filter(|c| c.home().cell != c.spot().cell)
            .count();
        sim.leave(0);
        let stuck = all_moving(&mut sim, 1500);
        assert!(stuck.is_empty(), "{k}: stuck {stuck:?}");
    }
    assert!(visits > 0);
}

/// Six junctions in a ring, where the traffic jams and clips itself even with no player: whatever
/// it does there, no other car's body touches the player's (checked every tick), and it is never
/// taken away.
#[test]
fn nobody_touches_it_even_where_the_traffic_itself_jams() {
    let mut ticks = 0;
    for seed in 0..12 {
        let hz = [0.3, 1.2, 3.0][seed as usize % 3];
        let edits = ring(&[0, 1, 2, 3, 4, 5]);
        let mut sim = Scene::with(seed, config(hz), &edits).sim;
        // Before the jam leaves no gap to spawn in.
        enter(&mut sim, at(0, 1));
        let mut rng = TestRng(seed + 40);
        let mut w = Watch::default();
        let mut input = GO;
        for t in 0..4000 {
            if t % 20 == 0 {
                let exit = [Exit::Left, Exit::Straight, Exit::Right][rng.below(3)];
                input = [go(exit), GO, go(exit), COAST, STOP][rng.below(5)];
            }
            if t % 200 == 0 {
                let _ = sim.turn_round();
            }
            assert_eq!(tick(&mut sim, input, &mut w), None, "seed {seed}");
            ticks += 1;
        }
    }
    assert_eq!(ticks, 48_000);
}
