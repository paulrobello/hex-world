//! The player's car and trains (P8). A player can stop anywhere and trains do not look for cars, so
//! these drive over level crossings in every way a player might and check, at five instants of
//! every tick, that no train vehicle's body ever touches the car's (`common/player.rs`), against
//! the drawn bodies and not the crossing's own idea of when it is closed. The last tests check the
//! same of ordinary traffic with nobody driving.

mod common;
#[path = "common/player.rs"]
mod driver;

use common::*;
use driver::*;
use hex_core::{Axial, HEX_RADIUS};
use hex_sim::{DriveInput, Limit, PlayerLost, SimConfig, Simulation, TurnRefusal, geom};

/// What lies past the crossing, on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Beyond {
    /// Three straights.
    Road,
    /// To the south the road ends with the crossing's own tile; to the north, three straights.
    End,
    /// The road ends one tile on.
    ShortEnd,
    /// A tight bend straight off the deck, then road.
    Bend,
    /// A junction with two house clusters: cars turn out in front of it and queue there.
    Houses,
    /// [`Beyond::Houses`] with a second crossing on the next tile, whose own shuttle's queue
    /// stands back to this deck.
    Twin,
    /// A house cluster on the next tile to the south, straights to the north.
    Cluster,
    /// The bakery on the next tile, both ways, then road and a house cluster.
    Bakery,
}

const BEYOND: [Beyond; 8] = [
    Beyond::Road,
    Beyond::End,
    Beyond::ShortEnd,
    Beyond::Bend,
    Beyond::Houses,
    Beyond::Twin,
    Beyond::Cluster,
    Beyond::Bakery,
];

/// The road over the crossing at the origin runs along r; a shuttle runs on `2 · rails + 1` tiles
/// of track along q.
fn layout(seed: u64, beyond: Beyond, rails: i32, spawn_hz: f32) -> Simulation {
    let c = catalog();
    let mut sim = Simulation::new(
        seed,
        SimConfig {
            spawn_per_destination_hz: spawn_hz,
            ..SimConfig::default()
        },
    );
    let mut put = |q: i32, r: i32, id: &str, rot: u8| {
        sim.apply_place(Axial::new(q, r), c.get(id).expect("builtin"), rot)
    };
    put(0, 0, "rail_road_crossing", 0);
    for q in (-rails..=rails).filter(|q| *q != 0) {
        put(q, 0, "rail_straight", 0);
    }
    match beyond {
        Beyond::Road => {
            for r in 1..=3 {
                put(0, r, "road_straight", 1);
                put(0, -r, "road_straight", 1);
            }
        }
        Beyond::End => {
            for r in 1..=3 {
                put(0, -r, "road_straight", 1);
            }
        }
        Beyond::ShortEnd => {
            put(0, 1, "road_straight", 1);
            put(0, -1, "road_straight", 1);
        }
        Beyond::Bend => {
            // road_bend_60 joins edges 0 and 1; turned so one of them faces the crossing.
            put(0, 1, "road_bend_60", 4);
            put(0, -1, "road_bend_60", 1);
        }
        Beyond::Cluster => {
            put(0, 1, "house_cluster", 4);
            for r in 1..=3 {
                put(0, -r, "road_straight", 1);
            }
        }
        Beyond::Bakery => {
            for (side, home) in [(1, 4), (-1, 1)] {
                put(0, side, "bakery", if side > 0 { 1 } else { 4 });
                put(0, 2 * side, "road_straight", 1);
                put(0, 3 * side, "house_cluster", home);
            }
        }
        Beyond::Houses | Beyond::Twin => {
            let twin = beyond == Beyond::Twin;
            if twin {
                for q in (-2..=2).filter(|q| *q != 0) {
                    put(q, 1, "rail_straight", 0);
                }
                put(0, 1, "rail_road_crossing", 0);
            } else {
                put(0, 1, "road_straight", 1);
            }
            put(0, 2, "road_junction", 0);
            put(1, 2, "house_cluster", 3);
            put(-1, 3, "house_cluster", 5);
            put(0, -1, "road_junction", 1);
            put(-1, -1, "house_cluster", 0);
            put(1, -2, "house_cluster", 2);
        }
    }
    sim
}

/// The road's direction over the crossing, southward (from edge 4 to edge 1).
fn south() -> [f32; 2] {
    let d = Axial::new(0, 1).to_world(HEX_RADIUS);
    geom::scale(d, 1.0 / geom::len(d))
}

/// Where the player's centre is along the road, from the crossing point, and whether its body
/// stands on the track.
fn along(sim: &Simulation) -> f32 {
    geom::dot(sim.player().unwrap().pose_at(1.0).pos, south())
}

#[derive(Default, Debug)]
struct Tally {
    drives: u32,
    ticks: u64,
    /// Ticks the car's body stood within the track's width, and those it stood still there.
    on_deck: u64,
    stood_on_deck: u64,
    /// Times it was driven off.
    cleared: u32,
    held: u64,
    crossed: u32,
    turned: u32,
}

/// Seeded driving over one layout: long and short presses, stops aimed at the deck, turning round
/// at the ends and by the crossing.
fn drive(seed: u64, beyond: Beyond, rails: i32, spawn_hz: f32, ticks: u64, tally: &mut Tally) {
    let mut sim = layout(seed, beyond, rails, spawn_hz);
    let mut rng = TestRng(seed * 7919 + rails as u64 * 31 + beyond as u64);
    for _ in 0..rng.below(1200) {
        sim.tick();
    }
    let mut w = Watch::default();
    let mut input = GO;
    let mut left = 0;
    let mut clearing = false;
    // A stop aimed at one point of the deck: held until the crossing drives the car off.
    let mut aim: Option<f32> = None;
    for _ in 0..ticks {
        if sim.player().is_none() {
            let d = rng.below(4) as f32 * 4.0 + 11.0;
            let sign = if rng.below(2) == 0 { 1.0 } else { -1.0 };
            let heading = geom::scale(south(), if rng.below(2) == 0 { 1.0 } else { -1.0 });
            let at = geom::scale(south(), d * sign);
            if sim.spawn_player(at, 8.0, Some(heading)).is_err() {
                sim.tick();
                continue;
            }
            tally.drives += 1;
            w = Watch::default();
        }
        if left == 0 {
            left = 5 + rng.below(70);
            input = match rng.below(6) {
                0 => STOP,
                1 => COAST,
                2 => DriveInput {
                    throttle: 0.3,
                    ..GO
                },
                _ => GO,
            };
            if rng.below(3) == 0 {
                aim = Some(rng.below(120) as f32 * 0.1 - 6.0);
                left = 100 + rng.below(500);
            } else {
                aim = None;
            }
        }
        left -= 1;
        let p = sim.player().unwrap();
        let was = along(&sim);
        if p.speed() == 0.0 && rng.below(120) == 0 || p.limit() == Limit::RoadEnd {
            tally.turned += u32::from(sim.turn_round().is_ok());
        }
        let p = sim.player().unwrap();
        // Brake so as to come to rest at the aim, whichever way the car is heading.
        let press = match aim {
            Some(a) => {
                let ahead = (a - was) * geom::dot(p.pose_at(1.0).dir, south()).signum();
                let v = p.speed();
                if (-6.0..=v * v / 14.0 + v * 0.05).contains(&ahead) {
                    STOP
                } else {
                    GO
                }
            }
            None => input,
        };
        let lost = tick(&mut sim, press, &mut w);
        assert_eq!(lost, None, "{beyond:?} seed {seed} rails {rails}");
        let p = sim.player().unwrap();
        let now = along(&sim);
        tally.ticks += 1;
        if now.abs() < 5.0 {
            tally.on_deck += 1;
            tally.stood_on_deck += u64::from(p.speed() == 0.0);
        }
        tally.crossed += u32::from(was * now < 0.0);
        let driven = p.limit() == Limit::LeavingCrossing;
        tally.cleared += u32::from(driven && !clearing);
        clearing = driven;
        tally.held += u64::from(p.limit() == Limit::Crossing);
    }
}

#[test]
fn no_train_ever_reaches_a_player_however_they_drive() {
    drive_everywhere(0..9, 5000);
}

/// The same over many more seeds: about 13 million ticks (`-- --ignored`).
#[test]
#[ignore]
fn no_train_ever_reaches_a_player_over_many_seeds() {
    drive_everywhere(100..165, 6000);
}

fn drive_everywhere(seeds: std::ops::Range<u64>, ticks: u64) {
    let mut all = vec![];
    for beyond in BEYOND {
        let mut tally = Tally::default();
        for seed in seeds.clone() {
            for rails in [1, 2, 3, 7] {
                let hz = [0.0, 0.3, 1.0][seed as usize % 3];
                drive(seed, beyond, rails, hz, ticks, &mut tally);
            }
        }
        println!("{beyond:?}: {tally:?}");
        all.push((beyond, tally));
    }
    for (beyond, t) in all {
        assert!(t.held > 1000, "{beyond:?} was never held: {t:?}");
        assert!(
            t.crossed > 50 && t.stood_on_deck > 2000 && t.cleared > 30,
            "{beyond:?} proves little: {t:?}"
        );
    }
}

#[test]
fn a_player_parked_on_the_deck_is_driven_off_it_before_the_train() {
    let mut sim = layout(3, Beyond::Road, 3, 0.0);
    while sim.rails().closed_crossings().is_empty() {
        sim.tick();
    }
    while !sim.rails().closed_crossings().is_empty() {
        sim.tick();
    }
    sim.spawn_player(geom::scale(south(), -20.0), 8.0, Some(south()))
        .unwrap();
    let mut w = Watch::default();
    assert!(until(&mut sim, &mut w, GO, 1000, |s| along(s) > -2.0));
    let mut stood = 0;
    let mut off = false;
    for _ in 0..3000 {
        assert_eq!(tick(&mut sim, STOP, &mut w), None);
        let p = sim.player().unwrap();
        if p.limit() == Limit::LeavingCrossing {
            off = true;
        } else if !off && p.speed() == 0.0 {
            stood += 1;
            assert_eq!(p.beside(), None, "nobody steps out onto the track");
        }
    }
    assert!(stood > 20 && off, "stood {stood}, driven off: {off}");
    let at = along(&sim);
    assert!((6.9..11.0).contains(&at), "it stands clear beyond: {at}");
}

/// The road ends 13.9 m past the crossing point: just enough to stand clear of the track.
#[test]
fn it_crosses_to_a_road_end_and_stands_clear_there() {
    let mut sim = layout(3, Beyond::End, 3, 0.0);
    sim.spawn_player(geom::scale(south(), -30.0), 8.0, Some(south()))
        .unwrap();
    let mut w = Watch::default();
    assert!(until(&mut sim, &mut w, GO, 2000, |s| {
        s.player().unwrap().limit() == Limit::RoadEnd && s.player().unwrap().speed() == 0.0
    }));
    assert!((7.0..7.4).contains(&along(&sim)), "{}", along(&sim));
}

/// With cars standing where it would have to stop beyond the deck, it waits at the line although
/// the crossing is open.
#[test]
fn it_waits_at_an_open_crossing_for_a_queue_beyond_it() {
    let mut waited = 0;
    for seed in 0..12 {
        let mut sim = layout(seed, Beyond::Twin, 1, 1.0);
        let mut w = Watch::default();
        for t in 0..12_000 {
            if sim.player().is_none() {
                let _ = sim.spawn_player(geom::scale(south(), -12.0), 4.0, Some(south()));
                sim.tick();
                w = Watch::default();
                continue;
            }
            if tick(&mut sim, GO, &mut w).is_some() {
                continue;
            }
            let open = sim
                .rails()
                .crossings()
                .iter()
                .any(|c| c.cell() == Axial::ORIGIN && !c.closed());
            let queue = sim.cars().iter().any(|c| {
                let p = c.pose_at(1.0);
                let d = geom::dot(p.pos, south());
                (0.0..13.9).contains(&d) && geom::dot(p.dir, south()) > 0.9
            });
            let at = along(&sim);
            let held = sim.player().unwrap().limit() == Limit::Crossing;
            // Past this deck the other crossing may hold it.
            if open && queue && held && at < 5.0 {
                assert!(at < -3.5, "seed {seed} tick {t}: it stands at {at}");
                waited += 1;
            }
            if at > 30.0 {
                sim.leave(0);
            }
        }
    }
    assert!(waited > 20, "no queue ever stood in its way: {waited}");
}

/// Trains are not placed with an eye to cars. One that appears while the car is on the deck drives
/// it off, or, where it appears on top of it, the car is taken away with that reason and never left
/// under it.
#[test]
fn a_train_that_appears_at_the_deck_takes_the_car_or_drives_it_off() {
    let c = catalog();
    let (mut off, mut taken) = (0, 0);
    // Tiles of track added beside the crossing's own, which alone is too short for a train: one to
    // the west puts the train on the deck itself, the others beside it.
    for (tiles, over) in [
        (&[-1][..], true),
        (&[1], false),
        (&[1, 2], false),
        (&[-1, -2], false),
    ] {
        let mut hit = 0;
        for d in 0..24 {
            let mut sim = layout(3, Beyond::Road, 0, 0.0);
            sim.spawn_player(geom::scale(south(), -20.0), 8.0, Some(south()))
                .unwrap();
            let mut w = Watch::default();
            let aim = -6.0 + 0.5 * d as f32;
            until(&mut sim, &mut w, GO, 300, |s| along(s) > aim);
            for q in tiles {
                sim.apply_place(Axial::new(*q, 0), c.get("rail_straight").unwrap(), 0);
            }
            let mut lost = None;
            for _ in 0..600 {
                lost = lost.or(tick(&mut sim, STOP, &mut w));
            }
            assert_eq!(sim.rails().trains().len(), 1);
            match lost {
                None => off += 1,
                Some(why) => {
                    assert_eq!(why, PlayerLost::Train);
                    hit += 1;
                }
            }
        }
        println!("track {tiles:?}: taken {hit} of 24");
        assert_eq!(hit > 0, over, "track {tiles:?}: taken {hit}");
        taken += hit;
    }
    println!("driven off or clear {off}, taken {taken}");
    assert!(off > 0 && taken > 0);
}

/// Cars queued across its way out keep it off the deck, and a queue it causes itself never stands
/// on the deck either.
#[test]
fn queues_on_the_far_side_never_strand_anyone_on_the_deck() {
    let mut shut_on = 0;
    let (mut behind, mut crossed) = (0, 0);
    for seed in 0..6 {
        let mut sim = layout(seed, Beyond::Houses, 3, 1.0);
        for _ in 0..200 {
            sim.tick();
        }
        // Parked just past the deck, the player holds up everyone going south.
        let mut placed = false;
        for _ in 0..4000 {
            if sim
                .spawn_player(geom::scale(south(), 16.5), 4.0, Some(south()))
                .is_ok()
            {
                placed = true;
                break;
            }
            sim.tick();
        }
        assert!(placed);
        let mut w = Watch::default();
        for t in 0..6000u32 {
            let input = if t % 3000 > 2500 { GO } else { STOP };
            if tick(&mut sim, input, &mut w).is_some() {
                break;
            }
            let trains = train_boxes(&sim, 1.0);
            let me = along(&sim);
            for car in sim.cars() {
                let p = car.pose_at(1.0);
                let d = geom::dot(p.pos, south());
                let on_road = geom::len(geom::sub(p.pos, geom::scale(south(), d))) < 2.0;
                let going = geom::dot(p.dir, south()) > 0.9;
                if on_road && going && d < me && d.abs() < 5.0 {
                    crossed += 1;
                }
                if on_road && going && (-30.0..me).contains(&d) && car.pose_at(0.0) == p {
                    behind += 1;
                }
                if trains.iter().any(|b| boxes(car_box(p), *b)) {
                    shut_on += 1;
                }
            }
        }
    }
    println!("behind {behind} crossed {crossed}");
    assert!(behind > 1000, "nobody queued behind it: {behind}");
    assert_eq!(
        shut_on, 0,
        "a train ran through a car held up by the player"
    );
}

#[test]
fn a_turn_by_the_crossing_never_swings_over_the_track() {
    let mut why = vec![];
    for d in 0..40 {
        let mut sim = layout(3, Beyond::Road, 2, 0.0);
        let from = geom::scale(south(), -28.0);
        sim.spawn_player(from, 8.0, Some(south())).unwrap();
        let mut w = Watch::default();
        let stop = -21.0 + 0.5 * d as f32;
        until(&mut sim, &mut w, GO, 200, |s| along(s) > stop);
        until(&mut sim, &mut w, STOP, 60, |s| {
            s.player().unwrap().speed() == 0.0
        });
        why.push(sim.turn_round());
        for _ in 0..900 {
            assert_eq!(tick(&mut sim, STOP, &mut w), None, "from {stop}");
        }
    }
    assert!(why.contains(&Ok(())), "{why:?}");
    assert!(why.contains(&Err(TurnRefusal::Crossing)), "{why:?}");
}

/// Runs `beyond` with nobody driving and checks that no train ever touches a car. Returns the ticks
/// a car stood waiting at the open crossing, for the queue beyond it.
fn traffic_alone(seed: u64, beyond: Beyond, rails: i32, spawn_hz: f32, ticks: u64) -> u64 {
    let mut sim = layout(seed, beyond, rails, spawn_hz);
    let mut waited = 0;
    for _ in 0..ticks {
        let before: Vec<_> = sim.cars().iter().map(|c| (c.id(), c.distance())).collect();
        sim.tick();
        let trains = train_boxes(&sim, 1.0);
        let shut = sim.rails().closed_crossings();
        for c in sim.cars() {
            let p = c.pose_at(1.0);
            assert!(
                !trains.iter().any(|t| boxes(car_box(p), *t)),
                "{beyond:?} seed {seed} rails {rails} rate {spawn_hz}: a train runs through car {} \
                 at tick {}, {:.1} m along its trip",
                c.id().0,
                sim.ticks(),
                c.distance()
            );
            let held = c
                .crossings()
                .iter()
                .any(|(cell, stop)| !shut.contains(cell) && (c.distance() - stop).abs() < 0.01);
            waited += u64::from(held && before.contains(&(c.id(), c.distance())));
        }
    }
    waited
}

/// Cars queueing at a junction just past a crossing used to stand on its deck, and trains, which do
/// not look for cars, ran through them. The seeds and rates are ones where that happened.
#[test]
fn no_train_runs_through_traffic_nobody_drives_in() {
    let mut waited = 0;
    for (seed, beyond, rails, hz) in [
        (0, Beyond::Twin, 4, 0.05),
        (1030, Beyond::Twin, 4, 0.05),
        (2, Beyond::Houses, 4, 0.2),
        (7, Beyond::Houses, 2, 0.2),
        (9, Beyond::Twin, 4, 0.2),
        (18, Beyond::Twin, 2, 0.2),
    ] {
        waited += traffic_alone(seed, beyond, rails, hz, 8000);
    }
    assert!(waited > 0, "a car waits for room beyond an open crossing");
}

/// The same over 100 seeds of each busy layout (`-- --ignored`).
#[test]
#[ignore]
fn no_train_runs_through_traffic_over_many_seeds() {
    for beyond in [Beyond::Houses, Beyond::Twin, Beyond::Bakery] {
        for rails in [2, 4] {
            for hz in [0.05, 0.2] {
                for seed in 1000..1100 {
                    traffic_alone(seed, beyond, rails, hz, 8000);
                }
            }
        }
    }
}
