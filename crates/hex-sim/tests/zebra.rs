//! Zebra crossings (P6): cars stop for people on the town's crossings, people wait for cars, and
//! neither waits for good. A crowd here is only numbers: `hex_play::folk` walks the real one.

mod common;
#[path = "common/player.rs"]
mod driver;

use std::collections::BTreeMap;

use common::*;
use driver::*;
use hex_core::{Axial, HEX_RADIUS};
use hex_sim::zebra::{BARS_HALF, CAR_ZEBRA_STOP, OPEN_TICKS, WALK_TICKS};
use hex_sim::{AtZebra, Limit, Pose, SimConfig, Simulation, TurnRefusal};

/// Ticks a slow person takes over the road: 7.1 m at 0.84 m/s.
const OVER: u32 = 170;

fn lay(spawn_hz: f32, tiles: &[(i32, i32, &str, u8)]) -> Simulation {
    let c = catalog();
    let mut sim = Simulation::new(
        3,
        SimConfig {
            spawn_per_destination_hz: spawn_hz,
            ..SimConfig::default()
        },
    );
    for (q, r, id, rot) in tiles {
        sim.apply_place(Axial::new(*q, *r), c.get(id).expect("builtin"), *rot);
    }
    sim
}

/// House clusters round a junction at each end of a street of `n` tiles from the origin (`crossing_queue.rs`'s
/// layout).
fn around(n: i32) -> [(i32, i32, &'static str, u8); 6] {
    [
        (0, n, "road_junction", 0),
        (1, n, "house_cluster", 3),
        (-1, n + 1, "house_cluster", 5),
        (0, -1, "road_junction", 1),
        (-1, -1, "house_cluster", 0),
        (1, -2, "house_cluster", 2),
    ]
}

/// `zebras` crossings side by side on such a street.
fn town(zebras: i32) -> Simulation {
    let street = (0..zebras).map(|r| (0, r, "town_crossing", 1));
    let tiles: Vec<_> = street.chain(around(zebras)).collect();
    lay(1.0, &tiles)
}

/// People who come to a crossing `every` ticks and take [`OVER`] ticks over the road.
#[derive(Default)]
struct Crowd {
    waiting: u32,
    /// Ticks left on the road.
    over: Vec<u32>,
    crossed: u32,
    /// Ticks the first in the queue has waited.
    waited: u32,
    longest: u32,
}

impl Crowd {
    fn step(&mut self, t: u32, every: u32, walk: bool) {
        self.over.iter_mut().for_each(|o| *o -= 1);
        self.crossed += self.over.iter().filter(|o| **o == 0).count() as u32;
        self.over.retain(|o| *o > 0);
        self.waiting += u32::from(every > 0 && t.is_multiple_of(every));
        if self.waiting > 0 && walk {
            self.waiting -= 1;
            self.over.push(OVER);
            self.waited = 0;
        }
        self.waited = if self.waiting > 0 { self.waited + 1 } else { 0 };
        self.longest = self.longest.max(self.waited);
    }

    fn here(&self) -> AtZebra {
        AtZebra {
            waiting: self.waiting,
            on_road: self.over.len() as u32,
        }
    }
}

/// The bars and the lanes people walk on them.
fn bars(at: Pose) -> (Pose, f32, f32) {
    (at, BARS_HALF, 3.0)
}

struct Seen {
    crowds: BTreeMap<Axial, Crowd>,
    /// Cars that passed over some bars.
    passed: usize,
    /// The longest a car stood still on the road, in ticks.
    stood: u32,
    trace: Vec<(u64, u32)>,
}

fn run(sim: &mut Simulation, ticks: u32, every: u32, input: Option<Drive>) -> Seen {
    let mut crowds: BTreeMap<Axial, Crowd> = sim
        .zebras()
        .iter()
        .map(|x| (x.0, Crowd::default()))
        .collect();
    let (mut passed, mut stood, mut trace) = (0, 0, vec![]);
    let mut still: BTreeMap<u64, u32> = BTreeMap::new();
    let mut watch = Watch::default();
    for t in 0..ticks {
        // As the app does: the people of the last tick, the cars, then the people.
        let people = crowds.iter().map(|(c, p)| (*c, p.here())).collect();
        sim.zebras_mut().report(&people);
        match input {
            Some(input) => assert_eq!(tick(sim, input(t), &mut watch), None),
            None => sim.tick(),
        }
        for (cell, z) in sim.zebras().iter() {
            let on: Vec<u64> = sim
                .cars()
                .iter()
                .filter(|c| boxes(car_box(c.pose_at(1.0)), bars(z.at())))
                .map(|c| c.id().0)
                .collect();
            let player = sim
                .player()
                .is_some_and(|p| boxes(car_box(p.pose_at(1.0)), bars(z.at())));
            let crowd = crowds.get_mut(&cell).unwrap();
            assert!(
                crowd.over.is_empty() || on.is_empty() && !player,
                "tick {t}: {on:?} {player} on the bars at {cell:?} with people"
            );
            // Nor may anyone be let out in front of one.
            assert!(
                !z.walk() || on.is_empty() && !player,
                "tick {t}: walk with a car on the bars"
            );
            passed += on.len();
            crowd.step(t, every, z.walk());
        }
        for c in sim.cars() {
            trace.push((c.id().0, c.distance().to_bits()));
            let n = still.entry(c.id().0).or_default();
            *n = if c.distance() > 0.0 && c.pose_at(0.0) == c.pose_at(1.0) {
                *n + 1
            } else {
                0
            };
            stood = stood.max(*n);
        }
    }
    Seen {
        crowds,
        passed,
        stood,
        trace,
    }
}

type Drive = fn(u32) -> hex_sim::DriveInput;

#[test]
fn cars_stop_for_people_and_both_get_their_turn() {
    for zebras in [1, 2] {
        // Now and then, a steady stream, and one every tick, which never lets the kerb empty.
        for every in [700, 60, 1] {
            let mut sim = town(zebras);
            let seen = run(&mut sim, 24_000, every, None);
            for c in seen.crowds.values() {
                assert!(c.crossed > 20, "{zebras} {every}: {} crossed", c.crossed);
                if every > 1 {
                    assert!(c.longest < 1500, "{zebras} {every}: waited {}", c.longest);
                }
            }
            assert!(seen.passed > 500, "{zebras} {every}: {}", seen.passed);
            assert!(
                sim.departures() > 40,
                "{zebras} {every}: {}",
                sim.departures()
            );
            assert!(seen.stood < 3600, "{zebras} {every}: stood {}", seen.stood);
        }
    }
}

#[test]
fn a_run_replays_the_same_way() {
    let go = || run(&mut town(2), 4000, 60, None).trace;
    assert_eq!(go(), go());
}

/// With nobody about, the crossing is a street: the same cars at the same places every tick.
#[test]
fn an_empty_crossing_changes_nothing_but_queues() {
    let mut sim = town(1);
    let seen = run(&mut sim, 6000, 0, None);
    assert!(sim.zebras().iter().all(|z| !z.1.held()));
    assert!(seen.passed > 100);
}

/// Someone standing on the road holds the cars for as long as they stand, and no longer; taking the
/// tile away lets everyone go.
#[test]
fn a_person_on_the_road_holds_cars_until_they_leave() {
    let mut sim = town(1);
    let cell = Axial::ORIGIN;
    let here = |n| {
        BTreeMap::from([(
            cell,
            AtZebra {
                waiting: 0,
                on_road: n,
            },
        )])
    };
    for _ in 0..400 {
        sim.zebras_mut().report(&here(1));
        sim.tick();
    }
    for _ in 0..2000 {
        sim.zebras_mut().report(&here(1));
        sim.tick();
        let z = sim.zebras().get(cell).unwrap();
        assert!(z.held());
        assert!(!sim.cars().iter().any(|c| z.fouls(c.pose_at(1.0))));
    }
    sim.zebras_mut().report(&here(0));
    sim.tick();
    sim.tick();
    assert!(!sim.zebras().get(cell).unwrap().held());
    sim.zebras_mut().report(&here(1));
    sim.tick();
    sim.apply_bulldoze(cell);
    assert_eq!(sim.zebras().iter().count(), 0);
}

/// The walk ends in time under any stream, and cars then have their turn.
#[test]
fn the_turns_are_bounded() {
    let mut sim = town(1);
    let (mut walk, mut open, mut opened) = (0, OPEN_TICKS, false);
    for _ in 0..3000 {
        sim.zebras_mut().report(&BTreeMap::from([(
            Axial::ORIGIN,
            AtZebra {
                waiting: 5,
                on_road: 0,
            },
        )]));
        sim.tick();
        let z = sim.zebras().get(Axial::ORIGIN).unwrap();
        walk = if z.walk() { walk + 1 } else { 0 };
        assert!(walk <= WALK_TICKS + 1, "{walk}");
        if z.held() {
            assert!(open >= OPEN_TICKS, "{open}");
            opened |= open < u32::MAX;
            open = u32::MAX;
        } else {
            open = if open == u32::MAX { 1 } else { open + 1 };
        }
    }
    assert!(opened);
}

// --- The player's car -------------------------------------------------------------------------

/// A road along r = 0 with a crossing at q = 2.
fn drive() -> Simulation {
    let mut tiles: Vec<_> = (0..7).map(|q| (q, 0, "town_street", 0)).collect();
    tiles[2].2 = "town_crossing";
    let mut sim = lay(0.0, &tiles);
    let at = Axial::new(0, 0).to_world(HEX_RADIUS);
    sim.spawn_player(at, 6.0, Some([1.0, 0.0])).unwrap();
    sim
}

/// People step out at every moment of the approach, at full throttle: it stops at the line or it was let through.
#[test]
fn the_players_car_is_held_at_the_bars() {
    let cell = Axial::new(2, 0);
    let bars_x = cell.to_world(HEX_RADIUS)[0];
    let (mut held, mut through) = (0, 0);
    for wait in (0..220).step_by(3) {
        let mut sim = drive();
        let mut w = Watch::default();
        let mut out = 0;
        for t in 0..600 {
            let z = sim.zebras().get(cell).unwrap();
            if t >= wait && z.walk() && out == 0 {
                out = OVER;
            }
            let people = AtZebra {
                waiting: u32::from(t >= wait && out == 0),
                on_road: u32::from(out > 0),
            };
            let was = out > 0;
            sim.zebras_mut().report(&BTreeMap::from([(cell, people)]));
            assert_eq!(tick(&mut sim, GO, &mut w), None);
            let p = sim.player().unwrap();
            let on = boxes(
                car_box(p.pose_at(1.0)),
                bars(sim.zebras().get(cell).unwrap().at()),
            );
            assert!(!(was && on), "wait {wait} tick {t}");
            if was && p.speed() == 0.0 && p.limit() == Limit::Zebra {
                let x = p.pose_at(1.0).pos[0];
                assert!((x - (bars_x - CAR_ZEBRA_STOP)).abs() < 0.3, "stands at {x}");
                held += 1;
                break;
            }
            if p.pose_at(1.0).pos[0] > bars_x + 8.0 {
                through += 1;
                break;
            }
            out = out.saturating_sub(1);
        }
    }
    assert!(held > 10 && through > 2, "held {held} through {through}");
}

/// A car the player leaves standing on the bars keeps people off the road, and the cars go again.
#[test]
fn a_car_parked_on_the_bars_keeps_people_on_the_kerb() {
    let cell = Axial::new(2, 0);
    let mut sim = drive();
    let mut w = Watch::default();
    let x = cell.to_world(HEX_RADIUS)[0];
    for _ in 0..900 {
        let near = sim.player().unwrap().pose_at(1.0).pos[0] > x - 4.0;
        tick(&mut sim, if near { STOP } else { GO }, &mut w);
    }
    assert!((sim.player().unwrap().pose_at(1.0).pos[0] - x).abs() < 4.0);
    assert_eq!(sim.turn_round(), Err(TurnRefusal::Crossing));
    let mut held = 0;
    for _ in 0..2000 {
        let people = AtZebra {
            waiting: 1,
            on_road: 0,
        };
        sim.zebras_mut().report(&BTreeMap::from([(cell, people)]));
        tick(&mut sim, STOP, &mut w);
        let z = sim.zebras().get(cell).unwrap();
        assert!(!z.walk());
        held += u32::from(z.held());
    }
    assert!((500..1500).contains(&held), "{held}");
}

/// No car stands for good on a small busy town, with or without a crossing: cars round its full junctions and yards
/// used to wait for each other in a circle for the rest of the run.
#[test]
fn a_jam_clears() {
    let c = catalog();
    for middle in ["road_straight", "town_crossing"] {
        for seed in 0..12 {
            let config = SimConfig {
                spawn_per_destination_hz: 0.2,
                ..SimConfig::default()
            };
            let mut sim = Simulation::new(seed, config);
            for (q, r, id, rot) in around(1).into_iter().chain([(0, 0, middle, 1)]) {
                sim.apply_place(Axial::new(q, r), c.get(id).expect("builtin"), rot);
            }
            let every = if middle == "town_crossing" { 60 } else { 0 };
            let owned = sim.car_count();
            let seen = run(&mut sim, 16_000, every, None);
            assert!(seen.stood < 3600, "{middle} {seed}: stood {}", seen.stood);
            assert_eq!(sim.car_count(), owned, "{middle} {seed}");
        }
    }
}
