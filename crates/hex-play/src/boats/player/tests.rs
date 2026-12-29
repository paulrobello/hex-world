use super::*;
use crate::{
    boats::tests::{bay_world, catalog, checkpoint_world, sea_world},
    boids::plan::Rng,
    play::PlayTile,
    walk::tests::world_at,
};
use hex_core::{Axial, World};

fn scene(tiles: &[(i32, i32, &str, u8, u8)]) -> (BoatPlan, WalkGround) {
    let play: Vec<PlayTile> = tiles
        .iter()
        .map(|&(q, r, tile, rotation, level)| PlayTile {
            cell: Axial::new(q, r),
            tile: tile.into(),
            rotation,
            level,
        })
        .collect();
    let c = catalog();
    (BoatPlan::new(&play, &c, 1), world_at(&c, tiles))
}

fn checkpoint() -> (BoatPlan, WalkGround) {
    placed(checkpoint_world())
}

fn placed(w: World) -> (BoatPlan, WalkGround) {
    let tiles: Vec<(i32, i32, String, u8, u8)> = w
        .tiles()
        .iter()
        .map(|(c, t)| (c.q, c.r, t.def.clone(), t.rotation, t.level))
        .collect();
    let tiles: Vec<_> = tiles
        .iter()
        .map(|(q, r, t, k, l)| (*q, *r, t.as_str(), *k, *l))
        .collect();
    scene(&tiles)
}

fn boat(kind: BoatKind, p: Vec2, h: Vec2) -> PlayerBoat {
    PlayerBoat::at(kind, p, h, None)
}

fn run(b: &mut PlayerBoat, s: &(BoatPlan, WalkGround), helm: Vec2, ticks: usize) {
    for _ in 0..ticks {
        b.tick(&s.0, Some(&s.1), helm);
    }
}

fn afloat(b: &PlayerBoat, s: &(BoatPlan, WalkGround)) -> (f32, Option<Stop>) {
    let w = Waters {
        plan: &s.0,
        ground: Some(&s.1),
        taken: b.taken,
    };
    w.trouble(b.kind, b.pos, b.heading)
}

const AHEAD: Vec2 = Vec2::Y;
const STARBOARD: Vec2 = Vec2::X;

#[test]
fn w_runs_along_the_bow_and_d_turns_to_starboard() {
    let mut s = (
        BoatPlan::new(&sea_world(4), &catalog(), 1),
        WalkGround::default(),
    );
    s.0.boats.clear();
    for kind in [BoatKind::Rowing, BoatKind::Sailing] {
        let hd = handling(kind);
        let mut b = boat(kind, Vec2::ZERO, Vec2::X);
        for _ in 0..200 {
            b.tick(&s.0, None, AHEAD);
        }
        assert!(b.pos.x > 7.0 * hd.ahead && b.pos.y.abs() < 1e-3, "{b:?}");
        assert!((b.speed - hd.ahead).abs() < 1e-3);
        for _ in 0..200 {
            b.tick(&s.0, None, Vec2::ZERO);
        }
        assert_eq!(b.speed, 0.0, "it comes to rest");
        // Heading +x, starboard is +z, also at rest.
        let was = b.pos;
        for _ in 0..20 {
            b.tick(&s.0, None, STARBOARD);
        }
        assert!(b.heading.y > 0.3, "{:?}", b.heading);
        assert!(b.pos.distance(was) < 1e-3);
        for _ in 0..60 {
            b.tick(&s.0, None, -AHEAD);
        }
        assert!(b.speed < 0.0 && (b.pos - was).dot(b.heading) < -1.0);
    }
}

/// Whatever the helm does, the boat stays afloat, and from everywhere it gets to some helm held
/// down takes it well away again.
#[test]
fn the_boat_never_wedges_or_leaves_the_water() {
    let river = [
        (0, 0, "meadow", 0, 0),
        (-1, 1, "river_straight", 0, 0),
        (0, 1, "river_straight", 0, 0),
        (1, 1, "river_road_bridge", 0, 0),
    ];
    let mut scenes = vec![("checkpoint", checkpoint()), ("bridge", scene(&river))];
    for rot in 0..6 {
        let fork = [
            (0, 0, "river_fork", rot, 0),
            (1, 0, "river_straight", 0, 0),
            (-1, 0, "river_straight", 0, 0),
            (0, 1, "river_straight", 1, 0),
            (0, -1, "river_straight", 1, 0),
            (1, -1, "river_straight", 2, 0),
            (-1, 1, "river_straight", 2, 0),
        ];
        scenes.push(("fork", scene(&fork)));
        let bend = [
            (0, 0, "river_bend_60", rot, 0),
            (1, 0, "river_bend", rot, 0),
        ];
        scenes.push(("bend", scene(&bend)));
    }
    scenes.push((
        "fall",
        scene(&[
            (0, 0, "river_straight", 0, 1),
            (-1, 0, "river_straight", 0, 1),
            (1, 0, "river_straight", 0, 0),
            (2, 0, "river_straight", 0, 0),
        ]),
    ));
    let mut port = vec![(0, 0, "harbor", 0u8, 0u8)];
    for (q, r) in [(1, 0), (1, -1), (0, 1), (2, -1), (2, 0), (1, 1)] {
        port.push((q, r, "ocean", 0, 0));
    }
    scenes.push(("harbour", scene(&port)));
    let mut rng = Rng(7);
    let mut starts = 0;
    for (name, s) in &scenes {
        let cells: Vec<Axial> = s.0.cells.keys().copied().collect();
        for kind in [BoatKind::Rowing, BoatKind::Sailing] {
            let mut done = 0;
            for _ in 0..400 {
                if done == 3 {
                    break;
                }
                let c = cells[(rng.next_u64() % cells.len() as u64) as usize];
                let p = Vec2::from(c.to_world(HEX_RADIUS))
                    + Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * 16.0;
                let h = Vec2::from_angle(rng.unit() * std::f32::consts::TAU);
                let mut b = boat(kind, p, h);
                if afloat(&b, s).0 > 0.0 {
                    continue;
                }
                done += 1;
                starts += 1;
                for _ in 0..20 {
                    let pick = |v: u64| [-1.0f32, 0.0, 1.0, 1.0][(v % 4) as usize];
                    let helm = Vec2::new(pick(rng.next_u64()), pick(rng.next_u64()));
                    for _ in 0..(20 + rng.next_u64() % 60) {
                        b.tick(&s.0, Some(&s.1), helm);
                    }
                    let (t, why) = afloat(&b, s);
                    assert!(t <= 0.0, "{name} {kind:?} {t} {why:?} at {b:?}");
                    let out = [
                        (0.0, 1.0),
                        (0.0, -1.0),
                        (1.0, 1.0),
                        (-1.0, 1.0),
                        (1.0, -1.0),
                        (-1.0, -1.0),
                    ]
                    .iter()
                    .any(|&(x, y)| {
                        let mut c = b.clone();
                        (0..500).any(|_| {
                            c.tick(&s.0, Some(&s.1), Vec2::new(x, y));
                            c.pos.distance(b.pos) > 2.5
                        })
                    });
                    assert!(out, "{name} {kind:?} stuck at {b:?}");
                }
            }
            assert!(done > 0 || kind == BoatKind::Sailing, "{name}: no room");
        }
    }
    assert!(starts > 40, "{starts}");
}

#[test]
fn bridges_falls_and_the_map_edge_stop_it() {
    let s = scene(&[
        (0, 0, "river_straight", 0, 0),
        (1, 0, "river_road_bridge", 0, 0),
        (2, 0, "river_straight", 0, 0),
    ]);
    let mut b = boat(BoatKind::Rowing, Vec2::ZERO, Vec2::X);
    run(&mut b, &s, AHEAD, 400);
    assert_eq!(b.stop, Some(Stop::Bridge), "{b:?}");
    // Well into the bridge's tile (its edge is at 13.9 m), still pointing at the arch.
    assert!(b.pos.x > 18.0 && b.heading.x > 0.99, "{b:?}");
    let mut b = boat(BoatKind::Rowing, Vec2::ZERO, -Vec2::X);
    run(&mut b, &s, AHEAD, 400);
    assert_eq!(b.stop, Some(Stop::Edge), "{b:?}");
    let s = scene(&[
        (0, 0, "river_straight", 0, 1),
        (1, 0, "river_straight", 0, 0),
        (2, 0, "river_straight", 0, 0),
    ]);
    for (x, h) in [(-2.0, Vec2::X), (35.0, -Vec2::X)] {
        let mut b = boat(BoatKind::Rowing, Vec2::new(x, 0.0), h);
        assert_eq!(afloat(&b, &s), (0.0, None));
        run(&mut b, &s, AHEAD, 600);
        assert_eq!(b.stop, Some(Stop::Waterfall), "{b:?}");
        assert!((b.pos.x - x).abs() > 1.0, "{b:?}");
    }
}

/// Boats come right up to a bridge from both sides, whichever way its tile is turned and whatever it
/// carries: no part of the boat, its mast or its rowers' heads enters the stone, and the stem is
/// within a metre of it. From there the way ashore is open.
#[test]
fn boats_stop_at_the_arch() {
    for (tile, r) in [("river_road_bridge", 4.6f32), ("river_rail_bridge", 2.9)] {
        for rot in 0..6u8 {
            let river = edge_dir(rot);
            let next = Axial::new(0, 0).neighbor(rot);
            let back = Axial::new(0, 0).neighbor(rot + 3);
            let tiles = [
                (0, 0, tile, rot, 0),
                (next.q, next.r, "river_straight", rot, 0),
                (back.q, back.r, "river_straight", rot, 0),
            ];
            let s = scene(&tiles);
            let arch = s.0.bridges[&Axial::new(0, 0)];
            // The tile's own stone, turned as its piece is drawn.
            let turn = hex_render::kit_runtime::piece_rotation(rot);
            let id = format!("{tile}_center");
            let stone: Vec<Vec3> = crate::walk::tests::mesh_tris(&id, "lod0")
                .unwrap()
                .iter()
                .flat_map(|(t, _)| t.map(|p| turn * Vec3::from(p)))
                .collect();
            let n = arch.along.perp();
            let reach = stone
                .iter()
                // Over the water: the road's own skirt lies wider on the banks.
                .filter(|p| p.y > -0.5 && p.xz().dot(river.perp()).abs() < 4.6)
                .map(|p| p.xz().dot(n).abs())
                .fold(0.0, f32::max);
            assert!(
                (reach - r).abs() < 0.02 && arch.half == r,
                "{tile} {rot} {reach}"
            );
            for kind in [BoatKind::Rowing, BoatKind::Sailing] {
                let hull: Vec<Vec3> = crate::walk::tests::mesh_tris(kind.piece(), "lod0")
                    .unwrap()
                    .iter()
                    .flat_map(|(t, _)| t.map(Vec3::from))
                    .chain([seat(kind, 1.0), seat(kind, -1.0)])
                    .collect();
                for side in [1.0f32, -1.0] {
                    let mut b = boat(kind, river * side * 22.0, -river * side);
                    assert_eq!(afloat(&b, &s), (0.0, None));
                    run(&mut b, &s, AHEAD, 600);
                    assert_eq!(b.stop, Some(Stop::Bridge), "{tile} {rot} {b:?}");
                    let gap = hull
                        .iter()
                        .map(|p| {
                            let w = b.pos + b.heading * p.x + b.heading.perp() * p.z;
                            w.dot(n).abs() - r
                        })
                        .fold(f32::MAX, f32::min);
                    assert!((0.02..1.0).contains(&gap), "{tile} {rot} {kind:?} {gap}");
                    assert!(b.ashore(&s.0, &s.1).is_some(), "{tile} {rot} {b:?}");
                }
            }
        }
    }
}

/// Headed at the bank a third of a right angle off the river, it slides on down it.
#[test]
fn it_slides_along_a_bank() {
    let s = scene(&[
        (0, 0, "river_straight", 0, 0),
        (1, 0, "river_straight", 0, 0),
        (2, 0, "river_straight", 0, 0),
    ]);
    let mut b = boat(BoatKind::Rowing, Vec2::ZERO, Vec2::from_angle(0.5));
    run(&mut b, &s, AHEAD, 300);
    assert!(b.pos.x > 18.0, "{b:?}");
    assert!(b.heading.x > 0.95, "its bow comes round: {b:?}");
}

/// A walker on either bank is brought a rowing boat, one on the beach a sailing boat; none where
/// there is no water, and from where it is brought the way back ashore is open.
#[test]
fn boats_come_to_banks_and_beaches() {
    let s = checkpoint();
    let w = Waters {
        plan: &s.0,
        ground: Some(&s.1),
        taken: None,
    };
    let mut kinds = std::collections::BTreeMap::new();
    let (mut asked, mut home) = (0, 0);
    for q in -40..260 {
        for r in 0..40 {
            let p = Vec2::new(q as f32, r as f32 * 2.0);
            let Ok(y) = s.1.stand(p) else { continue };
            let feet = Vec3::new(p.x, y, p.y);
            if let Some(b) = PlayerBoat::bring(&w, feet, Vec2::Y) {
                assert_eq!(afloat(&b, &s), (0.0, None));
                *kinds.entry(b.kind.name()).or_insert(0) += 1;
                asked += 1;
                home += usize::from(b.ashore(&s.0, &s.1).is_some());
            }
        }
    }
    assert!(
        kinds.len() == 2 && kinds.values().all(|n| *n > 20),
        "{kinds:?}"
    );
    assert!(
        home * 100 >= asked * 95,
        "{home} of {asked} can step back ashore"
    );
    let dry = scene(&[(0, 0, "meadow", 0, 0)]);
    let w = Waters {
        plan: &dry.0,
        ground: Some(&dry.1),
        taken: None,
    };
    assert_eq!(w.bring(Vec3::ZERO, Vec2::Y), None);
}

/// Every boat that lies still can be taken from where it lies, and is then the player's alone.
#[test]
fn a_lying_boat_is_taken_and_left() {
    let s = checkpoint();
    let mut taken = 0;
    for b in s.0.boats.iter().filter(|b| !b.moving()) {
        let (p, h) = s.0.pose(b);
        let mine = PlayerBoat::take(&s.0, Some(&s.1), b.id).expect("room where it lies");
        assert!(
            mine.pos.distance(p) < 0.6 && mine.heading.dot(h) > 0.9,
            "{mine:?} was {p}"
        );
        assert_eq!((mine.kind, mine.taken), (b.kind, Some(b.id)));
        if b.kind == BoatKind::Rowing {
            let feet = mine.ashore(&s.0, &s.1).expect("the stage is beside it");
            let w = Waters {
                plan: &s.0,
                ground: Some(&s.1),
                taken: None,
            };
            assert_eq!(w.in_reach(None, feet, Vec2::X), Some((Some(b.id), b.kind)));
            let own = Waters {
                taken: Some(b.id),
                ..w
            };
            assert_eq!(
                own.in_reach(Some(&mine), feet, Vec2::X),
                Some((None, b.kind))
            );
        }
        taken += 1;
    }
    assert!(taken >= 2);
}

/// A rower and a sailor whose way the player's boat bars wait, silent, and go on when it is gone;
/// nobody else's motion changes.
#[test]
fn the_others_hold_for_the_players_hull() {
    let s = checkpoint();
    for id in s.0.boats.iter().filter(|b| b.moving()).map(|b| b.id) {
        let mut plan = s.0.clone();
        let mut alone = s.0.clone();
        let at =
            |plan: &BoatPlan, id: u64| plan.pose(plan.boats.iter().find(|b| b.id == id).unwrap());
        // Lie across its way, where it will be in ten seconds.
        let mut ahead = s.0.clone();
        for _ in 0..200 {
            ahead.tick();
        }
        let (p, h) = at(&ahead, id);
        let me = PlayerBoat::at(BoatKind::Sailing, p, h.perp(), None).hull();
        for _ in 0..600 {
            plan.tick_around(Some(&me), None);
            alone.tick();
            let b = plan.boats.iter().find(|b| b.id == id).unwrap();
            let (q, k) = plan.pose(b);
            assert_eq!(
                overlap(&hull(b.kind, q, k, 0.0), &me.poly),
                0.0,
                "boat {id}"
            );
        }
        let (held, _) = at(&plan, id);
        assert!(plan.tick_around(Some(&me), None).iter().all(|c| match c {
            BoatCue::Stroke { id: i, .. }
            | BoatCue::Engine { id: i, .. }
            | BoatCue::Horn { id: i, .. }
            | BoatCue::SailFlap { id: i, .. } => *i != id,
        }));
        assert_eq!(at(&plan, id).0, held);
        for _ in 0..100 {
            plan.tick();
        }
        assert!(at(&plan, id).0.distance(held) > 1.0, "boat {id} goes on");
    }
    // The ship too, across the way with her middle, her bow or her stern: she is longer than any boat.
    for id in s.0.boats.iter().filter(|b| b.moving()).map(|b| b.id) {
        for off in [-7.0, 0.0, 7.0] {
            let mut plan = s.0.clone();
            let at = |plan: &BoatPlan| plan.pose(plan.boats.iter().find(|b| b.id == id).unwrap());
            let mut ahead = s.0.clone();
            for _ in 0..300 {
                ahead.tick();
            }
            let (p, h) = at(&ahead);
            let me = PlayerBoat::at(BoatKind::Ship, p + h.perp() * off, h.perp(), None).hull();
            let mut before = f32::MAX;
            for _ in 0..900 {
                let was = at(&plan).0;
                plan.tick_around(Some(&me), None);
                let b = plan.boats.iter().find(|b| b.id == id).unwrap();
                let (q, k) = plan.pose(b);
                let deep = overlap(&hull(b.kind, q, k, 0.0), &me.poly);
                assert_eq!(deep, 0.0, "boat {id} in the ship, {off} m off her middle");
                before = q.distance(was);
            }
            assert_eq!(before, 0.0, "boat {id} waits");
        }
    }
    // The boat the player took lies still.
    let mut plan = s.0.clone();
    let id = plan.boats.iter().find(|b| b.moving()).unwrap().id;
    let far = PlayerHull {
        at: Vec2::splat(900.0),
        poly: hull(BoatKind::Rowing, Vec2::splat(900.0), Vec2::X, 0.0),
        taken: Some(id),
    };
    let was = plan.boats.clone();
    let mut alone = plan.clone();
    for _ in 0..200 {
        plan.tick_around(Some(&far), None);
        alone.tick();
    }
    for (i, b) in plan.boats.iter().enumerate() {
        let want = if b.id == id { &was[i] } else { &alone.boats[i] };
        assert_eq!(b, want);
    }
}

/// A bay: a sea of `ring` hexes with beaches along its north side where the rules put them.
fn bay(ring: i32) -> Vec<(i32, i32, &'static str, u8, u8)> {
    let mut t = vec![];
    for q in -ring..=ring {
        for r in 0..=ring {
            if (q + r).abs() <= ring {
                t.push((q, r, "ocean", 0u8, 0u8));
            }
        }
    }
    t
}

/// Where the ship lies she floats, a walker on dry sand reaches her and steps back ashore from her,
/// and she turns end for end beside her berth. No other boat's way is barred by her.
#[test]
fn the_ship_lies_off_a_beach_in_reach() {
    // Across the only beach there, a river comes out.
    assert_eq!(checkpoint().0.ship, None);
    let s = placed(bay_world());
    let (p, h) = s.0.ship.expect("the bay holds her");
    let w = Waters {
        plan: &s.0,
        ground: Some(&s.1),
        taken: None,
    };
    let mut b = PlayerBoat::take(&s.0, Some(&s.1), SHIP).unwrap();
    assert_eq!((b.kind, b.taken), (BoatKind::Ship, Some(SHIP)));
    assert!(b.pos.distance(p) < 0.3 && afloat(&b, &s).0 <= 0.0, "{b:?}");
    let feet = b.ashore(&s.0, &s.1).expect("a beach beside her");
    assert_eq!(s.1.water_depth(feet.xz()), 0.0, "dry sand");
    let to = (p - feet.xz()).normalize();
    assert_eq!(
        w.in_reach(None, feet, to),
        Some((Some(SHIP), BoatKind::Ship))
    );
    // Up the sand too, facing her; turned away, the beach has a sailing boat.
    let out = to;
    let up = s.1.nearest_stand(feet.xz() - out * 3.0).unwrap();
    assert_eq!(s.1.water_depth(up.xz()), 0.0);
    assert_eq!(
        w.in_reach(None, up, out),
        Some((Some(SHIP), BoatKind::Ship))
    );
    assert_eq!(w.in_reach(None, up, -out), None);
    // Not from across the bay, and never brought.
    assert_ne!(
        w.in_reach(None, feet + Vec3::X * 40.0, -Vec2::X),
        Some((Some(SHIP), BoatKind::Ship))
    );
    // Away from the shore, on her port side: she can turn round there.
    let mut turned = false;
    for n in 0..1600 {
        b.tick(
            &s.0,
            Some(&s.1),
            Vec2::new(if n < 60 { 0.0 } else { -1.0 }, 0.5),
        );
        assert!(afloat(&b, &s).0 <= 0.0, "{b:?}");
        turned |= b.heading.dot(h) < -0.95;
    }
    assert!(turned, "{b:?}");
}

/// Left elsewhere, she goes back to her berth when another boat is taken: none is brought onto it.
#[test]
fn no_boat_is_brought_onto_her_berth() {
    let s = placed(bay_world());
    let (p, h) = s.0.ship.unwrap();
    let w = Waters {
        plan: &s.0,
        ground: Some(&s.1),
        taken: Some(SHIP),
    };
    let hers = hull(BoatKind::Ship, p, h, 0.0);
    let mut brought = 0;
    for i in -12..=12 {
        for j in -12..=0 {
            let q = p + h * i as f32 - h.perp() * j as f32;
            let Some(feet) = s.1.nearest_stand(q) else {
                continue;
            };
            for a in 0..6 {
                let ahead = Vec2::from_angle(a as f32 * std::f32::consts::FRAC_PI_3);
                if let Some((kind, at, to)) = w.bring(feet, ahead) {
                    brought += 1;
                    assert_eq!(overlap(&hull(kind, at, to, 0.0), &hers), 0.0, "{at}");
                }
            }
        }
    }
    assert!(brought > 50, "{brought}");
}

/// What finding her berth costs, on coasts with and without one:
/// `cargo test --release -p hex-play --lib berth_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement"]
fn berth_cost() {
    // A long straight beach, and the same with no sea beyond it: no room for her.
    for rows in [0, 6] {
        let mut t = vec![];
        for q in -60..=60 {
            t.push(((1 - q), q, "beach", 0u8, 0u8));
            for r in 0..rows {
                t.push(((2 - q + r), q, "ocean", 0, 0));
            }
        }
        let s = scene(&t);
        let n = 20;
        let clock = std::time::Instant::now();
        for _ in 0..n {
            std::hint::black_box(ship_berth(&s.0));
        }
        println!(
            "{rows} rows, {} tiles: berth {:?}, {:.2} ms",
            t.len(),
            s.0.ship,
            clock.elapsed().as_secs_f64() * 1000.0 / n as f64
        );
    }
}

/// She answers slowly: far heavier than the sailing boat, and she hardly turns at rest.
#[test]
fn the_ship_is_heavy() {
    let mut s = (
        BoatPlan::new(&sea_world(5), &catalog(), 1),
        WalkGround::default(),
    );
    (s.0.boats, s.0.ship) = (vec![], None);
    let turn_in = |kind: BoatKind, ahead: f32, secs: usize| {
        let mut b = boat(kind, Vec2::ZERO, Vec2::X);
        if ahead > 0.0 {
            for _ in 0..300 {
                b.tick(&s.0, None, AHEAD);
                b.pos = Vec2::ZERO;
            }
        }
        let h = b.heading;
        for _ in 0..secs * 20 {
            b.tick(&s.0, None, Vec2::new(1.0, ahead));
            b.pos = Vec2::ZERO;
        }
        h.angle_to(b.heading)
    };
    assert!(turn_in(BoatKind::Ship, 0.0, 5) < 0.4);
    assert!(turn_in(BoatKind::Ship, 1.0, 5) > 1.0);
    let to = |kind: BoatKind, share: f32| {
        let mut b = boat(kind, Vec2::ZERO, Vec2::X);
        (0..).find(|_| {
            b.tick(&s.0, None, AHEAD);
            b.speed >= share * handling(kind).ahead
        })
    };
    assert!(to(BoatKind::Ship, 0.95) > to(BoatKind::Sailing, 0.95).map(|t| 2 * t));
    // The engine beats while it turns, and not at rest.
    let mut b = boat(BoatKind::Ship, Vec2::ZERO, Vec2::X);
    let beats = |b: &mut PlayerBoat, helm: Vec2| {
        (0..200)
            .flat_map(|_| b.tick(&s.0, None, helm))
            .filter(|c| matches!(c, BoatCue::Engine { .. }))
            .count()
    };
    assert!((7..=12).contains(&beats(&mut b, AHEAD)));
    beats(&mut b, Vec2::ZERO);
    assert_eq!(beats(&mut b, Vec2::ZERO), 0);
}

/// Wherever she is steered she stays afloat and can always get away again, by one helm or another.
#[test]
fn the_ship_never_wedges() {
    let mut port = bay(4);
    port.retain(|t| (t.0, t.1) != (0, 1));
    port.push((0, 1, "harbor", 0, 0));
    let scenes = [
        ("checkpoint", checkpoint()),
        ("bay world", placed(bay_world())),
        ("harbour", scene(&port)),
        ("bay", scene(&bay(3))),
    ];
    let mut rng = Rng(11);
    for (name, s) in &scenes {
        let cells: Vec<Axial> = s.0.cells.keys().copied().collect();
        let mut done = 0;
        for _ in 0..2000 {
            if done == 5 {
                break;
            }
            let c = cells[(rng.next_u64() % cells.len() as u64) as usize];
            let p = Vec2::from(c.to_world(HEX_RADIUS))
                + Vec2::new(rng.unit() - 0.5, rng.unit() - 0.5) * 20.0;
            let mut b = boat(
                BoatKind::Ship,
                p,
                Vec2::from_angle(rng.unit() * std::f32::consts::TAU),
            );
            if afloat(&b, s).0 > 0.0 {
                continue;
            }
            done += 1;
            for _ in 0..12 {
                let pick = |v: u64| [-1.0f32, 0.0, 1.0, 1.0][(v % 4) as usize];
                let helm = Vec2::new(pick(rng.next_u64()), pick(rng.next_u64()));
                for _ in 0..(60 + rng.next_u64() % 160) {
                    b.tick(&s.0, Some(&s.1), helm);
                }
                let (t, why) = afloat(&b, s);
                assert!(t <= 0.0, "{name} {t} {why:?} at {b:?}");
                let helms = [
                    (0.0, 1.0),
                    (0.0, -1.0),
                    (1.0, 1.0),
                    (-1.0, 1.0),
                    (1.0, -1.0),
                    (-1.0, -1.0),
                ];
                let out = helms.iter().any(|&(x, y)| {
                    let mut c = b.clone();
                    (0..900).any(|_| {
                        c.tick(&s.0, Some(&s.1), Vec2::new(x, y));
                        c.pos.distance(b.pos) > 3.0
                    })
                });
                assert!(out, "{name} stuck at {b:?}");
            }
        }
        assert!(done > 0, "{name}: no room");
    }
}

/// The outline she steers by is her mesh's: nothing of the hull or its rigging near the water or at
/// the rail reaches past it.
#[test]
fn the_ships_outline_holds_her_hull() {
    let tris = crate::walk::tests::mesh_tris("ship_drifter", "lod0").unwrap();
    let poly = hull(BoatKind::Ship, Vec2::ZERO, Vec2::X, 0.03);
    for p in tris.iter().flat_map(|(t, _)| t.map(Vec3::from)) {
        if p.y > -0.2 && p.y < 2.0 {
            assert_eq!(distance(&poly, p.xz()), 0.0, "{p} past the rail");
        }
    }
}

#[test]
fn outlines_overlap_by_the_least_push_apart() {
    let a = hull(BoatKind::Rowing, Vec2::ZERO, Vec2::X, 0.0);
    let at = |x, z| hull(BoatKind::Rowing, Vec2::new(x, z), Vec2::X, 0.0);
    assert_eq!(overlap(&a, &at(0.0, 1.5)), 0.0);
    assert!((overlap(&a, &at(0.0, 1.0)) - 0.4).abs() < 1e-4);
    assert_eq!(distance(&a, Vec2::new(0.0, 0.2)), 0.0);
    assert!((distance(&a, Vec2::new(0.0, 1.7)) - 1.0).abs() < 1e-4);
}

/// The eye and the drawn boat move as one: the seat is the same place aboard at every fraction of
/// a tick, and the horizon stays level.
#[test]
fn the_eye_rides_on_the_drawn_boat() {
    let mut boats = super::super::Boats {
        plan: BoatPlan::new(&sea_world(4), &catalog(), 1),
        ..Default::default()
    };
    for kind in [BoatKind::Rowing, BoatKind::Sailing] {
        boats.board(boat(kind, Vec2::ZERO, Vec2::X));
        for n in 0..100 {
            let plan = boats.plan.clone();
            boats.player_prev = boats.player.clone();
            if let Some(b) = &mut boats.player {
                b.tick(&plan, None, Vec2::new(0.3, 1.0));
            }
            boats.frac = (n % 4) as f32 / 4.0;
            (boats.water_t, boats.waves) = (n as f32 * 0.05, 8);
            let tr = boats.player_transform().unwrap();
            let (eye, h, tip) = boats.player_eye().unwrap();
            assert!(tip.abs() < 0.05);
            let side = boats.player().unwrap().seat_side;
            let off = eye - tr.translation - Vec3::Y * seat(kind, side).y;
            assert!((off.xz().dot(h) - seat(kind, side).x).abs() < 1e-3);
            assert!((off.xz().dot(h.perp()) - seat(kind, side).z).abs() < 0.1);
            assert!(off.y.abs() < 1e-4);
        }
    }
}

#[test]
fn the_players_hull_always_has_a_place_in_the_waters_clip() {
    use crate::water::MAX_HULLS;
    use bevy::prelude::Transform;
    let at = |x: f32| (BoatKind::Rowing, Transform::from_xyz(x, 0.0, 0.0));
    for others in 0..=MAX_HULLS {
        let mut hulls: Vec<_> = (0..others).map(|i| at(10.0 * (i + 1) as f32)).collect();
        super::super::clip_first(&mut hulls, at(0.0));
        assert_eq!(hulls.len(), (others + 1).min(MAX_HULLS));
        assert_eq!(hulls[0], at(0.0));
        let kept: Vec<f32> = hulls.iter().map(|h| h.1.translation.x).collect();
        assert!(kept.is_sorted(), "the farthest went: {kept:?}");
    }
}

/// Building over the water: a boat beside the new land moves clear of it, one under it is gone, and
/// a boat taken from the plan is forgotten when the new plan has none of its kind by that id.
#[test]
fn an_edit_moves_the_boat_clear_or_takes_it() {
    let c = catalog();
    let before = sea_world(2);
    let mut b = boat(BoatKind::Rowing, Vec2::new(13.5, 0.0), Vec2::Y);
    b.taken = Some(77);
    let mut after = before.clone();
    after.retain(|t| t.cell != Axial::new(1, 0));
    let plan = BoatPlan::new(&after, &c, 1);
    let was = b.pos;
    assert!(b.refloat(&plan, None));
    assert!(b.pos != was && b.pos.distance(was) <= 1.6, "{b:?}");
    assert_eq!(b.taken, None);
    let w = Waters {
        plan: &plan,
        ground: None,
        taken: None,
    };
    assert_eq!(w.trouble(b.kind, b.pos, b.heading), (0.0, None));
    let mut under = boat(BoatKind::Rowing, Vec2::new(27.7, 0.0), Vec2::X);
    assert!(!under.refloat(&plan, None));
}

/// Rowed for five minutes on every kind of river tile, no blade meets a stone on the bank, and the
/// oars still do most of the work.
#[test]
fn rowers_trail_their_oars_past_the_stones_on_the_bank() {
    use crate::boats::{oar_angles, plan::Motion};
    // The rowlock (aft of the middle, out from it), the oar's length outboard and half a blade.
    let (aft, pin, length, blade) = (0.18, 0.685, 1.70, 0.07);
    let rows: [(&str, u8); 4] = [
        ("river_straight", 0),
        ("river_bend", 0),
        ("river_bend_60", 0),
        ("river_fork", 0),
    ];
    let (mut ticks, mut trailed, mut fouled) = (0, 0, 0);
    let mut score = |plan: &BoatPlan, ground: &WalkGround, what: &str| -> usize {
        let mut met = 0;
        for b in &plan.boats {
            let Motion::Rowing(r) = &b.motion else {
                continue;
            };
            let (p, h) = plan.pose(b);
            ticks += 1;
            trailed += usize::from(r.trail > 0.0);
            for side in [1.0f32, -1.0] {
                let out = h.perp() * side;
                let blade_at = |trail: f32| {
                    let a = oar_angles(r.stroke, trail).0.to_radians();
                    let from = p - h * aft + out * pin;
                    let along = out * a.cos() - h * a.sin();
                    let (to, w) = (from + along * length, along.perp() * blade);
                    [from + w, to + w, to - w, from - w]
                };
                for o in ground.fixed_obstacles(p) {
                    fouled += usize::from(overlap(&blade_at(0.0), &o.poly) > 0.0);
                    let d = overlap(&blade_at(r.trail), &o.poly);
                    if d > 0.0 {
                        met += 1;
                        if met < 2 {
                            println!("{what}: {} by {d} m, {r:?}", o.piece);
                        }
                    }
                }
            }
        }
        met
    };
    let mut met = 0;
    let mut worlds: Vec<(String, Vec<(i32, i32, &str, u8, u8)>)> = vec![(
        "a long river".into(),
        (0..12).map(|q| (q, 0, "river_straight", 0, 0)).collect(),
    )];
    for (id, rot) in rows {
        for at in 0..16 {
            let mut t = vec![(at * 3, 0, id, rot, 0)];
            if id == "river_straight" {
                t.push((at * 3 + 1, 0, id, rot, 0));
            }
            worlds.push((format!("{id} at {at}"), t));
        }
    }
    for (what, tiles) in &worlds {
        let (mut plan, ground) = scene(tiles);
        let secs = if tiles.len() > 2 { 300 } else { 60 };
        for t in 0..20 * secs {
            plan.tick_around(None, Some(&ground));
            // One set down beside a stone needs a second to bring them in.
            if t > 25 {
                met += score(&plan, &ground, what);
            }
        }
    }
    assert!(fouled > 100, "the stones stand in the oars' way: {fouled}");
    assert_eq!(met, 0);
    assert!(trailed * 2 < ticks, "trailed {trailed} of {ticks} ticks");
}
