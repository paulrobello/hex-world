use std::collections::BTreeSet;

use bevy::prelude::*;
use hex_core::{Axial, SaveData, TileCatalog, World};

use super::{
    HULL_HEIGHTS, HULL_SECTIONS, HULL_TOP, WAVE_HEADING, WAVE_PHASE, hull_clip, hull_holds,
    hull_span, oar_angles, plan::*, ride, sail_angles, same_body, surface_y,
};
use crate::{
    play::PlayTile,
    walk::tests as walk_tests,
    water::tiles::{WaterKind, layout},
};

pub(crate) fn catalog() -> TileCatalog {
    TileCatalog::builtin().unwrap()
}

fn tile(q: i32, r: i32, id: &str, rotation: u8) -> PlayTile {
    PlayTile {
        cell: Axial::new(q, r),
        tile: id.to_owned(),
        rotation,
        level: 0,
    }
}

/// A river along r = 1 (edges 0 and 3, rotation 0) with a road bridge at q = 2.
fn river_world() -> Vec<PlayTile> {
    let mut t = vec![tile(0, 0, "meadow", 0)];
    for q in -1..=5 {
        let id = if q == 2 {
            "river_road_bridge"
        } else {
            "river_straight"
        };
        t.push(tile(q, 1, id, 0));
    }
    t
}

/// A sea of `ring` hex rings of ocean round (0, 0).
pub(crate) fn sea_world(ring: i32) -> Vec<PlayTile> {
    let mut t = vec![];
    for q in -ring..=ring {
        for r in -ring..=ring {
            if (q + r).abs() <= ring {
                t.push(tile(q, r, "ocean", 0));
            }
        }
    }
    t
}

#[test]
fn runs_end_at_the_bridge_and_boats_turn_back_short_of_it() {
    let c = catalog();
    let plan = BoatPlan::new(&river_world(), &c, 7);
    assert_eq!(
        plan.runs.len(),
        2,
        "{:?}",
        plan.runs.iter().map(|r| &r.cells).collect::<Vec<_>>()
    );
    let bridge = Vec2::from(Axial::new(2, 1).to_world(hex_core::HEX_RADIUS));
    for run in &plan.runs {
        assert!(run.ends.contains(&RunEnd::Bridge), "{:?}", run.ends);
        assert!(!run.cells.contains(&Axial::new(2, 1)));
    }
    let mut plan = plan;
    let rowers: Vec<u64> = plan
        .boats
        .iter()
        .filter(|b| matches!(b.motion, Motion::Rowing(_)))
        .map(|b| b.id)
        .collect();
    assert!(!rowers.is_empty());
    let mut turns = 0;
    let mut last_dir = std::collections::HashMap::new();
    for _ in 0..20 * 600 {
        plan.tick();
        for b in &plan.boats {
            if let Motion::Rowing(r) = &b.motion {
                let (p, _) = plan.pose(b);
                // The arch is at the bridge tile's centre: no boat comes within 14 m of it, nor
                // onto the bridge tile.
                assert!(p.distance(bridge) > 13.0, "boat {} at {p}", b.id);
                assert_ne!(cell_at_world(p), Axial::new(2, 1));
                let prev = last_dir.insert(b.id, r.dir);
                if prev.is_some_and(|d| d != r.dir) {
                    turns += 1;
                }
            }
        }
    }
    assert!(turns >= 2, "{turns} turns in ten minutes");
}

fn cell_at_world(p: Vec2) -> Axial {
    crate::boids::plan::cell_at(p)
}

#[test]
fn counts_scale_with_the_water_and_stop_at_three_of_each() {
    let c = catalog();
    // One river tile: one rowing boat, no sailing boat.
    let one = BoatPlan::new(&[tile(0, 0, "river_straight", 0)], &c, 1);
    let count = |p: &BoatPlan, k: BoatKind| p.boats.iter().filter(|b| b.kind == k).count();
    assert_eq!(count(&one, BoatKind::Rowing), 1);
    assert_eq!(count(&one, BoatKind::Sailing), 0);
    // A long river: three rowing boats at most (one per run, the second moored).
    let mut long = vec![];
    for q in -6..=6 {
        let id = if q % 4 == 0 {
            "river_road_bridge"
        } else {
            "river_straight"
        };
        long.push(tile(q, 0, id, 0));
    }
    let p = BoatPlan::new(&long, &c, 3);
    assert_eq!(count(&p, BoatKind::Rowing), MAX_ROWING);
    assert_eq!(
        p.boats
            .iter()
            .filter(|b| matches!(b.motion, Motion::Moored { .. }))
            .count(),
        1
    );
    assert_eq!(p.stages.len(), 1);
    // A big sea: three sailing boats, one at anchor; a small one fewer.
    let big = BoatPlan::new(&sea_world(3), &c, 5);
    assert_eq!(count(&big, BoatKind::Sailing), MAX_SAILING);
    assert_eq!(count(&big, BoatKind::Rowing), 0);
    assert_eq!(
        big.boats
            .iter()
            .filter(|b| matches!(b.motion, Motion::Anchored { .. }))
            .count(),
        1
    );
    let small = BoatPlan::new(&sea_world(1), &c, 5);
    assert!(count(&small, BoatKind::Sailing) <= 3);
    assert!(count(&small, BoatKind::Sailing) >= 1);
    // No water, no boats.
    assert!(
        BoatPlan::new(&[tile(0, 0, "meadow", 0)], &c, 1)
            .boats
            .is_empty()
    );
}

#[test]
fn shares_go_to_the_largest_region_first() {
    let a = Axial::new(0, 0);
    let b = Axial::new(5, 5);
    let s = share(&[(2, a, 1), (9, b, 3)], 3);
    assert_eq!(s, vec![(1, 3), (0, 0)]);
    let s = share(&[(4, b, 2), (4, a, 2)], 3);
    assert_eq!(s, vec![(1, 2), (0, 1)]);
}

/// Every route point and every tick's pose keeps its whole disc on sailing water: ocean, or coast
/// and mouth water at least 3.6 m seaward.
#[test]
fn sailing_boats_never_leave_deep_sea_water() {
    let c = catalog();
    // A coast: beaches with ocean beyond, and open sea.
    let mut world = sea_world(2);
    world.retain(|t| t.cell.r > -2);
    for q in -2..=2 {
        world.push(tile(q, -2, "beach", 1));
    }
    let mut sailed = 0;
    for seed in 0..12u64 {
        let mut plan = BoatPlan::new(&world, &c, seed);
        let sea: BTreeSet<Axial> = plan
            .cells
            .iter()
            .filter(|(_, w)| matches!(w.kind, WaterKind::Ocean | WaterKind::Coast(_)))
            .map(|(c, _)| *c)
            .collect();
        let anchors: Vec<Vec2> = plan
            .boats
            .iter()
            .filter_map(|b| match b.motion {
                Motion::Anchored { pos, .. } => Some(pos),
                _ => None,
            })
            .collect();
        for r in &plan.routes {
            for p in r.samples(0.5) {
                assert!(
                    sailable(&plan.cells, &sea, p),
                    "seed {seed}: route point {p}"
                );
                for a in &anchors {
                    assert!(
                        a.distance(p) >= ANCHOR_CLEAR - 0.5,
                        "seed {seed}: {p} by anchor {a}"
                    );
                }
            }
        }
        for _ in 0..20 * 120 {
            plan.tick();
            for b in &plan.boats {
                if b.kind == BoatKind::Sailing {
                    let (p, _) = plan.pose(b);
                    assert!(
                        sea_water(&plan.cells, &sea, p),
                        "seed {seed}: boat {} at {p}",
                        b.id
                    );
                    if matches!(b.motion, Motion::Sailing(_)) {
                        assert!(sailable(&plan.cells, &sea, p), "seed {seed}: {p}");
                        sailed += 1;
                    }
                }
            }
        }
    }
    assert!(sailed > 0);
}

#[test]
fn the_same_world_runs_the_same_boats() {
    let c = catalog();
    let mut world = river_world();
    world.extend(sea_world(2).into_iter().map(|t| PlayTile {
        cell: Axial::new(t.cell.q + 10, t.cell.r - 6),
        ..t
    }));
    let mut a = BoatPlan::new(&world, &c, 42);
    let mut b = BoatPlan::new(&world, &c, 42);
    assert_eq!(a, b);
    let (mut ca, mut cb) = (vec![], vec![]);
    for _ in 0..12000 {
        ca.extend(a.tick());
        cb.extend(b.tick());
    }
    assert_eq!(a, b);
    assert_eq!(ca, cb);
    assert!(ca.iter().any(|c| matches!(c, BoatCue::Stroke { .. })));
    assert!(
        ca.iter().any(|c| matches!(c, BoatCue::SailFlap { .. })),
        "no sail flap in ten minutes"
    );
    // Another seed places them differently.
    let other = BoatPlan::new(&world, &c, 43);
    assert_ne!(other.poses(), BoatPlan::new(&world, &c, 42).poses());
}

/// Boats are not saved: the save's bytes do not change however long they run, and a loaded world
/// derives the same boats.
#[test]
fn boats_are_never_saved() {
    let c = catalog();
    let mut w = World::new(9);
    for q in [0, 1, 2, 3, 4] {
        let id = if q == 2 {
            "river_road_bridge"
        } else {
            "river_straight"
        };
        w.place(&c, Axial::new(q, 1), id, hex_core::Orientation::new(0, 0))
            .unwrap();
    }
    let save = SaveData {
        world: w.clone(),
        unlocks: BTreeSet::new(),
        camera: hex_core::CameraState {
            focus: [0.0, 0.0, 0.0],
            yaw: 0.5,
            pitch: 0.9,
            distance: 120.0,
        },
        settings: hex_core::GameSettings {
            quality: hex_core::QualitySetting::High,
            tilt_shift: false,
            tilt_shift_chosen: false,
            tilt_shift_strength: 0.5,
            volumes: hex_core::AudioVolumes {
                master: 1.0,
                music: 0.5,
                sfx: 0.5,
                ambience: 0.5,
                ui: 0.5,
            },
            time_of_day_hour: 12.0,
            time_of_day_auto: false,
            time_of_day_speed: hex_core::DaySpeed::Off,
        },
    };
    let tiles = |w: &World| -> Vec<PlayTile> {
        w.tiles()
            .iter()
            .map(|(cell, t)| PlayTile {
                cell: *cell,
                tile: t.def.clone(),
                rotation: t.rotation,
                level: t.level,
            })
            .collect()
    };
    let bytes = save.encode();
    let mut plan = BoatPlan::new(&tiles(&w), &c, w.seed());
    assert!(!plan.boats.is_empty());
    let fresh = plan.clone();
    for _ in 0..2000 {
        plan.tick();
    }
    assert_eq!(save.encode(), bytes);
    let loaded = SaveData::decode(&bytes, &c).unwrap();
    assert_eq!(
        BoatPlan::new(&tiles(&loaded.world), &c, loaded.world.seed()),
        fresh
    );
}

#[test]
fn a_moored_boat_lies_at_its_stage_and_passing_boats_trail_their_oars() {
    let c = catalog();
    let mut long = vec![];
    for q in -3..=3 {
        long.push(tile(q, 0, "river_straight", 0));
    }
    // Rowing boats 0 (moving) and 1 (moored) on one run.
    let mut plan = BoatPlan::new(
        &[long.clone(), vec![tile(4, 0, "river_road_bridge", 0)]].concat(),
        &c,
        2,
    );
    let moored = plan
        .boats
        .iter()
        .find(|b| matches!(b.motion, Motion::Moored { .. }))
        .cloned();
    let Some(moored) = moored else {
        panic!("no moored boat: {:?}", plan.boats);
    };
    let Motion::Moored { stage } = moored.motion else {
        unreachable!()
    };
    let s = plan.stages[stage];
    let (p, h) = plan.pose(&moored);
    assert!((p.distance(s.origin) - MOORING_X).abs() < 1e-4);
    assert!(h.dot(s.x).abs() < 1e-4, "moored along the flow");
    // The mooring is 1.465 m from the centre line, on the stage's side.
    let (c0, t) = plan.runs[s.run].line.at(s.u);
    let right = Vec2::new(-t.y, t.x);
    assert!(((p - c0).dot(right) - s.side * (STAGE_D - MOORING_X)).abs() < 0.05);
    let mut passed = false;
    for _ in 0..20 * 400 {
        plan.tick();
        for b in &plan.boats {
            if let Motion::Rowing(r) = &b.motion
                && r.run == s.run
                && (r.u - s.u).abs() < 1.0
                && r.turn == 0.0
            {
                let (q, _) = plan.pose(b);
                // Past the mooring: oars trailed, the hull clear of the moored boat's side.
                let off = (q - c0).dot(right) * s.side;
                if r.dir == s.side {
                    assert!(r.trail > 0.99, "trail {}", r.trail);
                    assert!(off < 0.0, "offset {off}");
                    passed = true;
                }
            }
        }
    }
    assert!(passed, "no boat passed the mooring on its side");
}

/// A raised river's surface stands at its tile's water level, and so does a boat on it.
#[test]
fn a_raised_river_carries_its_boat_at_its_level() {
    let c = catalog();
    let raised = PlayTile {
        level: 1,
        ..tile(0, 0, "river_straight", 0)
    };
    let plan = BoatPlan::new(&[raised], &c, 1);
    let want = crate::water::tiles::WATER_Y + hex_core::LEVEL_STEP;
    for t in [0.0, 1.0, 3.0] {
        let y = surface_y(&plan.cells, Vec2::ZERO, t, 8);
        assert!((y - want).abs() < 1e-4, "{y}");
    }
    let tr = ride(BoatKind::Rowing, Vec2::ZERO, Vec2::X, 0.0, |q| {
        surface_y(&plan.cells, q, 1.0, 8)
    });
    assert!(
        (tr.translation.y - want).abs() < 0.05,
        "{}",
        tr.translation.y
    );
}

/// A landing stage on a raised river: its deck is walker ground 0.45 m over that river's water.
#[test]
fn a_raised_stage_deck_is_ground_at_its_level() {
    let c = catalog();
    let mut g = walk_tests::world_at(&c, &[(0, 0, "river_straight", 0, 1)]);
    let s = Stage {
        cell: Axial::new(0, 0),
        origin: Vec2::new(0.0, 4.0),
        x: Vec2::new(0.0, -1.0),
        run: 0,
        u: 0.0,
        side: 1.0,
    };
    let y = crate::water::tiles::water_y(1);
    let stage_t = Transform::from_xyz(s.origin.x, y, s.origin.y)
        .with_rotation(Quat::from_rotation_y(-s.yaw()));
    g.pose_boats(&[], &[stage_t]);
    let deck = s.origin + s.x * 0.3;
    assert!(g.on_deck(deck));
    assert!((g.ground(deck).unwrap() - (y + 0.45)).abs() < 1e-4);
}

#[test]
fn the_stage_deck_is_ground_and_the_boats_block_the_walker() {
    let tiles = [(0, 0, "river_straight", 0u8)];
    let mut g = walk_tests::world(&tiles);
    let c = catalog();
    let plan = BoatPlan::new(&[tile(0, 0, "river_straight", 0)], &c, 1);
    let s = Stage {
        cell: Axial::new(0, 0),
        origin: Vec2::new(0.0, 4.0),
        x: Vec2::new(0.0, -1.0),
        run: 0,
        u: 0.0,
        side: 1.0,
    };
    let stage_t = Transform::from_xyz(s.origin.x, -1.4, s.origin.y)
        .with_rotation(Quat::from_rotation_y(-s.yaw()));
    let (bp, bh) = s.mooring();
    let boat_t = Transform::from_xyz(bp.x, -1.4, bp.y)
        .with_rotation(Quat::from_rotation_y(-bh.y.atan2(bh.x)));
    g.pose_boats(&[("boat_rowing", boat_t)], &[stage_t]);
    let deck = s.origin + s.x * 0.3;
    assert!(s.on_deck(deck) && g.on_deck(deck));
    assert!((g.ground(deck).unwrap() - (-0.95)).abs() < 1e-4);
    let o = g.obstacle(bp).expect("the moored boat blocks");
    assert_eq!(
        crate::walk::prop_kind(&o.piece),
        crate::walk::PropLabel::Boat
    );
    assert_eq!(
        crate::walk::prop_kind("landing_stage"),
        crate::walk::PropLabel::Stage
    );
    let _ = plan;
}

/// At the oars' furthest aft sweep both blades trail behind their rowlocks (bow +x), and the
/// trailed pose lies them alongside the hull.
#[test]
fn oars_sweep_aft_on_both_sides() {
    let loom_port = Vec3::new(0.0, -0.235, -0.972);
    let loom_stbd = Vec3::new(0.0, -0.235, 0.972);
    for (phase, trail) in [(0.5, 0.0), (0.0, 1.0)] {
        let (sweep, dip) = oar_angles(phase, trail);
        let port =
            Quat::from_rotation_y(sweep.to_radians()) * Quat::from_rotation_x(dip.to_radians());
        let stbd =
            Quat::from_rotation_y(-sweep.to_radians()) * Quat::from_rotation_x(-dip.to_radians());
        let (p, s) = (port * loom_port, stbd * loom_stbd);
        assert!(
            p.x < -0.4 && s.x < -0.4,
            "phase {phase} trail {trail}: {p} {s}"
        );
        assert!(
            (p.x - s.x).abs() < 1e-5 && (p.z + s.z).abs() < 1e-5,
            "mirrored"
        );
    }
    // On the drive the blade is buried (dip down), on the recovery lifted.
    assert!(oar_angles(0.25, 0.0).1 < -4.0);
    assert!(oar_angles(0.75, 0.0).1 > 5.0);
}

#[test]
fn sails_swing_to_leeward() {
    // Wind from -WIND_TO. Heading across it with the wind on the starboard side: boom to port.
    let from = -WIND_TO;
    let h = Vec2::new(from.y, -from.x);
    let right = Vec2::new(-h.y, h.x);
    assert!(right.dot(from) > 0.9);
    assert_eq!(leeward(h, 1.0), -1.0);
    let (main, jib) = sail_angles(h, -1.0);
    assert!(main < 0.0 && jib < 0.0);
    assert!((main.abs() - 45f32.to_radians()).abs() < 0.01);
    // Running before the wind the main is fully out, capped at 70 degrees.
    assert!((sail_angles(WIND_TO, 1.0).0 - 70f32.to_radians()).abs() < 1e-4);
}

#[test]
fn boats_ride_the_surface() {
    let c = catalog();
    let plan = BoatPlan::new(&sea_world(1), &c, 1);
    // Rivers are flat; the open sea moves with the Gerstner sum.
    let river = BoatPlan::new(&[tile(0, 0, "river_straight", 0)], &c, 1);
    let y = surface_y(&river.cells, Vec2::ZERO, 3.0, 8);
    assert!((y - (-1.4)).abs() < 1e-4, "{y}");
    let ys: Vec<f32> = (0..20)
        .map(|i| surface_y(&plan.cells, Vec2::new(3.0, 2.0), i as f32 * 0.3, 8))
        .collect();
    let spread =
        ys.iter().cloned().fold(f32::MIN, f32::max) - ys.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread > 0.05, "{ys:?}");
    let t = ride(BoatKind::Sailing, Vec2::new(3.0, 2.0), Vec2::X, 0.0, |q| {
        surface_y(&plan.cells, q, 1.0, 8)
    });
    let mid = surface_y(&plan.cells, Vec2::new(3.0, 2.0), 1.0, 8);
    assert!((t.translation.y - mid).abs() < 0.2);
}

/// The hull's half breadth at `x` along the bow and `y` over the origin.
fn breadth(tris: &[([[f32; 3]; 3], String)], x: f32, y: f32) -> f32 {
    let mut out = 0.0f32;
    for (t, _) in tris.iter() {
        let v = t.map(Vec3::from);
        let cut: Vec<Vec3> = (0..3)
            .map(|k| (v[k], v[(k + 1) % 3]))
            .filter(|(a, b)| (a.x - x) * (b.x - x) < 0.0)
            .map(|(a, b)| a.lerp(b, (x - a.x) / (b.x - a.x)))
            .collect();
        if let [a, b] = cut[..]
            && (a.y - y) * (b.y - y) < 0.0
        {
            out = out.max(a.lerp(b, (y - a.y) / (b.y - a.y)).z.abs());
        }
    }
    out
}

/// The sections the water leaves out lie inside each hull, so no gap shows beside it, and within a
/// few centimetres of its planking, so no swell shows on its floor.
#[test]
fn the_hull_sections_follow_the_planking() {
    for kind in [BoatKind::Rowing, BoatKind::Sailing] {
        let tris = walk_tests::mesh_tris(kind.piece(), "lod0").expect("lod0");
        let (stern, bow) = hull_span(kind);
        for y in [-0.09, -0.03, 0.03, 0.1, 0.2, 0.3, 0.39] {
            for i in 1..60 {
                let x = stern + (bow - stern) * i as f32 / 60.0 + 0.0003;
                let hull = breadth(&tris, x, y + 0.0003);
                let clip = (0..1000)
                    .map(|k| k as f32 * 0.001)
                    .take_while(|z| hull_holds(kind, Vec3::new(x, y, *z)))
                    .last()
                    .unwrap_or(0.0);
                // Below the origin a chord may cut the turn of the bilge, under the flare that hides it.
                let slack = if y < 0.0 { 0.03 } else { 0.001 };
                assert!(
                    clip <= hull + slack,
                    "{kind:?} x {x} y {y}: clip {clip} > hull {hull}"
                );
                if y > 0.0 {
                    assert!(
                        hull - clip < 0.045,
                        "{kind:?} x {x} y {y}: {clip} of {hull}"
                    );
                }
            }
        }
    }
}

/// What the water shader has as its own copy is this module's.
#[test]
fn the_shader_has_the_same_hulls_and_waves() {
    let shader = include_str!("../../../../assets/shaders/water.wesl");
    let common = include_str!("../../../hex-render/src/water_common.wesl");
    let list = |v: &[f32]| {
        v.iter()
            .map(|x| format!("{x:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    for row in HULL_SECTIONS {
        let row = row.map(|v| format!("{v:.3}")).join(", ");
        assert!(shader.contains(&format!("    vec4({row}),\n")), "{row}");
    }
    assert!(shader.contains(&format!(
        "const HULL_HEIGHTS = vec4({});",
        list(&HULL_HEIGHTS)
    )));
    assert!(shader.contains(&format!("const HULL_TOP: f32 = {HULL_TOP:?};")));
    let ((a, b), (c, d)) = (hull_span(BoatKind::Rowing), hull_span(BoatKind::Sailing));
    assert!(shader.contains(&format!(
        "select(vec2({a}, {b}), vec2({c}, {d}), kind == 1u)"
    )));
    for (name, v) in [("WAVE_HEADING", WAVE_HEADING), ("WAVE_PHASE", WAVE_PHASE)] {
        let (_, row) = common
            .split_once(&format!("const {name} = array<f32, 8>("))
            .unwrap();
        let row: Vec<f32> = row
            .split_once(')')
            .unwrap()
            .0
            .split(", ")
            .map(|n| n.parse().unwrap())
            .collect();
        assert_eq!(row, v, "{name}");
    }
}

/// A hull's packed heading, pitch and roll give the frame it is drawn in, as `inside_hull` undoes it.
#[test]
fn the_packed_hull_is_the_drawn_one() {
    let tr = Transform::from_xyz(3.0, -1.3, 7.0).with_rotation(
        Quat::from_rotation_y(-2.3) * Quat::from_rotation_z(0.2) * Quat::from_rotation_x(-0.3),
    );
    let [a, b] = hull_clip(BoatKind::Sailing, &tr);
    let local = Vec3::new(1.1, 0.2, -0.6);
    let w = tr.transform_point(local);
    let d = Vec3::new(w.x - a.x, w.y - b.z, w.z - a.y);
    let (along, side) = (d.xz().dot(a.zw()), d.xz().dot(Vec2::new(-a.w, a.z)));
    let up = d.y * b.y.cos() - along * b.y.sin();
    let p = Vec3::new(
        along * b.y.cos() + d.y * b.y.sin(),
        up * b.w.cos() + side * b.w.sin(),
        side * b.w.cos() - up * b.w.sin(),
    );
    assert!(p.distance(local) < 1e-4, "{p}");
}

/// No sea shows over a boat's floor. The sea is the drawn one: its meshes, moved as the shader moves
/// them. First the frame that showed a band of it on the starboard bilge (the owner's review still
/// `boat-no-shore`, its pose as logged), then headings and places over the sea, heeled to leeward as
/// a boat with full way on.
#[test]
fn no_sea_shows_on_the_floor() {
    let w = checkpoint_world();
    let tiles: Vec<PlayTile> = w
        .tiles()
        .iter()
        .map(|(c, t)| PlayTile {
            cell: *c,
            tile: t.def.clone(),
            rotation: t.rotation,
            level: t.level,
        })
        .collect();
    let plan = BoatPlan::new(&tiles, &catalog(), 1);
    for kind in [BoatKind::Rowing, BoatKind::Sailing, BoatKind::Ship] {
        let hull: Vec<[Vec3; 3]> = walk_tests::mesh_tris(kind.piece(), "lod0")
            .unwrap()
            .iter()
            .map(|(t, _)| t.map(Vec3::from))
            .collect();
        let mut floor = vec![];
        // The boats' floors; the ship's deck inside her rail, from the ship's side up.
        let step = if kind == BoatKind::Ship { 3.3 } else { 1.0 };
        for i in -23..=23 {
            for j in -18..=18 {
                let (x, z) = (i as f32 * 0.1 * step, j as f32 * 0.05 * step.min(2.6));
                floor.extend(top_at(&hull, x, z).map(|y| Vec3::new(x, y, z)));
            }
        }
        let shows = |tr: &Transform, sea: &[[Vec3; 3]]| {
            let back = tr.compute_affine().inverse();
            floor
                .iter()
                .filter_map(|p| {
                    let w = tr.transform_point(*p);
                    let y = top_at(sea, w.x, w.z)?;
                    let q = back.transform_point3(Vec3::new(w.x, y, w.z));
                    (y > w.y && !hull_holds(kind, q)).then_some((y - w.y, *p))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0))
        };
        if kind == BoatKind::Sailing {
            let tr = Transform::from_xyz(175.75195, -1.3728957, 40.356586).with_rotation(
                Quat::from_xyzw(0.124_814_056, -0.3587202, 0.037_680_835, 0.924_295_07),
            );
            let sea = DrawnSea::round(&plan, tr.translation.xz(), 4.0).at(50.999565);
            assert_eq!(shows(&tr, &sea), None, "the reported frame");
        }
        let (mut wet, mut worst) = (0, (0.0, Vec3::ZERO));
        for (n, at) in [(175.75, 40.36), (200.0, 30.0), (165.0, 45.0), (172.0, 28.0)]
            .map(Vec2::from)
            .into_iter()
            .enumerate()
        {
            let reach = if kind == BoatKind::Ship { 9.5 } else { 4.0 };
            let sea = DrawnSea::round(&plan, at, reach);
            for k in 0..160 {
                let t = 11.0 + k as f32 * 0.61 + n as f32 * 7.0;
                let h = Vec2::from_angle(k as f32 * 0.7);
                let heel = match kind {
                    BoatKind::Sailing => 0.1 * leeward(h, 1.0),
                    BoatKind::Rowing => 0.0,
                    BoatKind::Ship => 0.05 * leeward(h, 1.0),
                };
                let tr = ride(kind, at, h, heel, |q| surface_y(&plan.cells, q, t, 8));
                if let Some(s) = shows(&tr, &sea.at(t)) {
                    wet += 1;
                    if s.0 > worst.0 {
                        worst = s;
                    }
                }
            }
        }
        assert_eq!(wet, 0, "{kind:?}: worst {worst:?}");
    }
}

/// `BoatPlan::tick` with nobody steering a boat moves the boats as it did before the player could:
/// poses on every 200th tick of three worlds, recorded from that version (`HULL_GOLDEN=1` prints).
#[test]
fn the_other_boats_move_as_they_did() {
    let world = checkpoint_world();
    let tiles: Vec<PlayTile> = world
        .tiles()
        .iter()
        .map(|(c, t)| PlayTile {
            cell: *c,
            tile: t.def.clone(),
            rotation: t.rotation,
            level: t.level,
        })
        .collect();
    let mut out = vec![];
    for (name, tiles) in [
        ("checkpoint", tiles),
        ("river", river_world()),
        ("sea", sea_world(3)),
    ] {
        for seed in [1u64, 7] {
            let mut plan = BoatPlan::new(&tiles, &catalog(), seed);
            let mut cues = 0;
            for n in 1..=3000 {
                cues += plan.tick().len();
                if n % 200 == 0 {
                    for (id, kind, p, h) in plan.poses() {
                        out.push((
                            format!("{name} {seed} {n} {id} {} {cues}", kind.name()),
                            [p.x, p.y, h.x, h.y],
                        ));
                    }
                }
            }
        }
    }
    if std::env::var("HULL_GOLDEN").is_ok() {
        for (k, v) in &out {
            println!("GOLD {k} {:.3} {:.3} {:.3} {:.3}", v[0], v[1], v[2], v[3]);
        }
        return;
    }
    let want: Vec<&str> = include_str!("motion_golden.txt").lines().collect();
    assert_eq!(want.len(), out.len());
    for (w, (k, v)) in want.iter().zip(&out) {
        let rest = w
            .strip_prefix(k.as_str())
            .unwrap_or_else(|| panic!("{w} vs {k}"));
        let near = rest
            .split_whitespace()
            .zip(v)
            .all(|(a, b)| (a.parse::<f32>().unwrap() - b).abs() < 0.02);
        assert!(near, "{w} vs {v:?}");
    }
}

/// The ship's checkpoint world (`docs/checkpoints/ship-steer/bay.hexworld`), placed by the rules: the
/// start meadow's beach, a harbour at its end, and the sea.
pub(crate) fn bay_world() -> World {
    let c = catalog();
    let mut w = World::new(1);
    let mut put = |q: i32, r: i32, id: &str| {
        w.place(&c, Axial::new(q, r), id, hex_core::Orientation::new(0, 0))
            .unwrap_or_else(|e| panic!("{id} at ({q}, {r}): {e:?}"));
    };
    // Outward from the start meadow, each touching the last.
    for (q, r) in [(1, 0), (0, 1), (-1, 2), (2, -1)] {
        put(q, r, "beach");
    }
    put(-2, 3, "harbor");
    for row in 2..=7 {
        for r in [0, 1, 2, 3, 4, -1, -2] {
            put(row - r, r, "ocean");
        }
    }
    w
}

/// The committed bay is [`bay_world`]. `BAY_WRITE=1` writes it.
#[test]
fn the_bay_checkpoint_is_current() {
    let at = |f: &str| format!("{}/../../docs/checkpoints/{f}", env!("CARGO_MANIFEST_DIR"));
    let read = |f: &str| SaveData::decode(&std::fs::read(at(f)).unwrap(), &catalog()).unwrap();
    let want = bay_world();
    if std::env::var("BAY_WRITE").is_ok() {
        // The boats' own checkpoint lends its camera and settings.
        let mut save = read("boats-play/boats.hexworld");
        save.world = want.clone();
        std::fs::write(at("ship-steer/bay.hexworld"), save.encode()).unwrap();
    }
    let got = read("ship-steer/bay.hexworld").world;
    assert_eq!(got.tiles(), want.tiles());
}

/// The boats checkpoint world (`docs/checkpoints/boats-play/`), placed by the rules: a river along
/// r = 1 from (-1, 1) through a road bridge at (2, 1) to a river mouth at (5, 1), and the sea
/// beyond it.
pub(crate) fn checkpoint_world() -> World {
    let c = catalog();
    let mut w = World::new(1);
    let mut put = |q: i32, r: i32, id: &str, rot: u8| {
        w.place(&c, Axial::new(q, r), id, hex_core::Orientation::new(rot, 0))
            .unwrap_or_else(|e| panic!("{id} at ({q}, {r}) r{rot}: {e:?}"));
    };
    put(0, 1, "river_straight", 0);
    put(1, 1, "river_straight", 0);
    put(-1, 1, "river_straight", 0);
    put(2, 1, "river_road_bridge", 0);
    put(3, 1, "river_straight", 0);
    put(4, 1, "river_straight", 0);
    put(5, 1, "river_mouth", 0);
    for (q, r) in [
        (6, 1),
        (5, 2),
        (6, 2),
        (7, 0),
        (7, 1),
        (4, 3),
        (5, 3),
        (6, 3),
        (7, 2),
        (8, 0),
        (8, 1),
    ] {
        put(q, r, "ocean", 0);
    }
    w
}

/// The checkpoint world holds three of each kind: two rowing boats on the two runs either side
/// of the bridge and one at a landing stage, two sailing boats on routes and one at anchor.
/// `BOATS_SAVE=<path>` also writes it as a `.hexworld` for the evidence script.
#[test]
fn the_checkpoint_world_holds_three_of_each() {
    let w = checkpoint_world();
    let tiles: Vec<PlayTile> = w
        .tiles()
        .iter()
        .map(|(cell, t)| PlayTile {
            cell: *cell,
            tile: t.def.clone(),
            rotation: t.rotation,
            level: t.level,
        })
        .collect();
    let plan = BoatPlan::new(&tiles, &catalog(), w.seed());
    let n = |f: &dyn Fn(&Motion) -> bool| plan.boats.iter().filter(|b| f(&b.motion)).count();
    assert_eq!(
        n(&|m| matches!(m, Motion::Rowing(_))),
        2,
        "{:?}",
        plan.boats
    );
    assert_eq!(n(&|m| matches!(m, Motion::Moored { .. })), 1);
    assert_eq!(
        n(&|m| matches!(m, Motion::Sailing(_))),
        2,
        "{:?}",
        plan.boats
    );
    assert_eq!(n(&|m| matches!(m, Motion::Anchored { .. })), 1);
    // At anchor off the beach: on the mouth tile's sea side, not out in open ocean.
    for b in &plan.boats {
        if let Motion::Anchored { pos, .. } = b.motion {
            let c = crate::boids::plan::cell_at(pos);
            assert!(
                matches!(
                    plan.cells.get(&c).map(|w| &w.kind),
                    Some(WaterKind::Coast(_) | WaterKind::RiverMouth(_))
                ),
                "anchored at {pos} in {c:?}"
            );
        }
    }
    if let Ok(path) = std::env::var("BOATS_SAVE") {
        let save = SaveData {
            world: w,
            unlocks: BTreeSet::new(),
            camera: hex_core::CameraState {
                focus: [60.0, 0.0, 30.0],
                yaw: 0.5,
                pitch: 0.9,
                distance: 140.0,
            },
            settings: hex_core::GameSettings {
                quality: hex_core::QualitySetting::High,
                tilt_shift: false,
                tilt_shift_chosen: true,
                tilt_shift_strength: 0.5,
                volumes: hex_core::AudioVolumes {
                    master: 1.0,
                    music: 0.5,
                    sfx: 0.5,
                    ambience: 0.5,
                    ui: 0.5,
                },
                time_of_day_hour: 12.0,
                time_of_day_auto: false,
                time_of_day_speed: hex_core::DaySpeed::Off,
            },
        };
        std::fs::write(path, save.encode()).unwrap();
    }
}

fn play_tiles(w: &World) -> Vec<PlayTile> {
    w.tiles()
        .iter()
        .map(|(cell, t)| PlayTile {
            cell: *cell,
            tile: t.def.clone(),
            rotation: t.rotation,
            level: t.level,
        })
        .collect()
}

/// The fork cell of [`fork_world`]: beside the start tile, a grass edge toward it.
fn fork_cell() -> Axial {
    Axial::ORIGIN.neighbor(2)
}

/// A river fork (arms on world edges 0, 2 and 4) with two straights up each arm, placed by the
/// rules beside the start tile.
fn fork_world() -> Vec<PlayTile> {
    let c = catalog();
    let mut w = World::new(5);
    w.place(
        &c,
        fork_cell(),
        "river_fork",
        hex_core::Orientation::new(0, 0),
    )
    .unwrap();
    // A straight at rotation r carries world edges r and r + 3.
    for (e, rot) in [(0u8, 0u8), (2, 2), (4, 1)] {
        let mut cell = fork_cell();
        for _ in 0..2 {
            cell = cell.neighbor(e);
            w.place(
                &c,
                cell,
                "river_straight",
                hex_core::Orientation::new(rot, 0),
            )
            .unwrap_or_else(|err| panic!("arm {e} at {cell:?}: {err:?}"));
        }
    }
    play_tiles(&w)
}

/// Whether `p` lies on river water at least 5 cm deep: in a river cell of the plan, below the
/// surface of its bed.
fn on_river(plan: &BoatPlan, p: Vec2) -> bool {
    use crate::water::{WaterField, tiles::WATER_Y};
    plan.cells
        .get(&cell_at_world(p))
        .is_some_and(|w| w.kind == WaterKind::River && w.field().height(p.x, p.y) < WATER_Y - 0.05)
}

/// Ticks `plan` for `ticks`, checking every rowing boat's hull (centre, bow, stern and both sides)
/// stays on river water and that no pose jumps between ticks. Returns each rower's (run, tick)
/// whenever it enters another run, and how many times rowers turned back.
fn row_and_check(plan: &mut BoatPlan, ticks: usize, what: &str) -> (Vec<(u64, usize)>, usize) {
    let mut entered = vec![];
    let mut turns = 0;
    let mut last: std::collections::HashMap<u64, (Vec2, usize, f32)> = Default::default();
    for t in 0..ticks {
        plan.tick();
        for b in &plan.boats {
            let Motion::Rowing(r) = &b.motion else {
                continue;
            };
            let (p, h) = plan.pose(b);
            let side = Vec2::new(-h.y, h.x);
            for q in [p, p + h * 2.3, p - h * 2.3, p + side * 0.6, p - side * 0.6] {
                assert!(
                    on_river(plan, q),
                    "{what}, tick {t}: boat {} at {p} heading {h}: {q} off the water ({r:?})",
                    b.id
                );
            }
            if let Some((p0, run0, dir0)) = last.insert(b.id, (p, r.run, r.dir)) {
                // A step at the rowing speed, plus a lane change, plus a chord's corner.
                assert!(
                    p.distance(p0) < 0.3,
                    "{what}, tick {t}: boat {} jumped {p0} -> {p}",
                    b.id
                );
                if run0 != r.run {
                    entered.push((b.id, r.run));
                } else if dir0 != r.dir {
                    turns += 1;
                }
            }
        }
    }
    (entered, turns)
}

#[test]
fn a_fork_and_the_tight_bend_are_rowable_river() {
    let c = catalog();
    for id in ["river_fork", "river_bend_60"] {
        let plan = BoatPlan::new(&[tile(0, 0, id, 0)], &c, 1);
        let def = c.get(id).unwrap();
        assert!(rowable(def, &plan.cells[&Axial::ORIGIN]), "{id}");
        let rowing: Vec<_> = plan
            .boats
            .iter()
            .filter(|b| b.kind == BoatKind::Rowing)
            .collect();
        assert_eq!(rowing.len(), 1, "{id}: {:?}", plan.boats);
        assert!(matches!(rowing[0].motion, Motion::Rowing(_)), "{id}");
    }
    // Stages stay on plain straights and 120 degree bends.
    let plan = BoatPlan::new(&fork_world(), &c, 3);
    assert!(!plan.stages.is_empty());
    for s in &plan.stages {
        let id = &plan.cells[&s.cell].tile.tile;
        assert_eq!(id, "river_straight", "stage on {id}");
    }
}

/// Each fork arm is its own run ending at the node, each pair of arms is joined by a link, and
/// rowers take more than one arm out of the fork across seeds, on the water and without a jump,
/// never back up the arm they came down.
#[test]
fn rowing_boats_take_the_arms_of_a_fork_and_stay_on_the_water() {
    let c = catalog();
    let world = fork_world();
    let plan = BoatPlan::new(&world, &c, 0);
    let arms: Vec<usize> = (0..plan.runs.len())
        .filter(|&i| plan.runs[i].joins.is_none())
        .collect();
    assert_eq!(arms.len(), 3, "{:?}", plan.runs);
    for &i in &arms {
        let run = &plan.runs[i];
        assert_eq!(run.cells.len(), 3, "{:?}", run.cells);
        let at_node = (0..2).filter(|&e| run.ends[e] == RunEnd::Junction).count();
        assert_eq!(at_node, 1, "{:?}", run.ends);
        assert!(run.cells.contains(&fork_cell()));
    }
    let links: Vec<[(usize, usize); 2]> = plan.runs.iter().filter_map(|r| r.joins).collect();
    assert_eq!(links.len(), 3);
    for [a, b] in &links {
        assert_ne!(a.0, b.0, "a link joins two arms");
        // The link meets each arm where the rower leaves it.
        let link = plan
            .runs
            .iter()
            .find(|r| r.joins == Some([*a, *b]))
            .unwrap();
        for (k, (arm, end)) in [(0usize, *a), (1, *b)] {
            let line = &plan.runs[arm].line;
            let u = if end == 0 {
                JUNCTION_D
            } else {
                line.length() - JUNCTION_D
            };
            let at = if k == 0 { 0.0 } else { link.line.length() };
            assert!(line.at(u).0.distance(link.line.at(at).0) < 1e-3);
            assert!(line.at(u).1.dot(link.line.at(at).1).abs() > 0.99, "tangent");
        }
    }
    let mut out_arms = BTreeSet::new();
    let mut hops = 0;
    for seed in 0..6u64 {
        let mut plan = BoatPlan::new(&world, &c, seed);
        let system = systems(&plan.runs);
        let moving = plan
            .boats
            .iter()
            .filter(|b| matches!(b.motion, Motion::Rowing(_)))
            .count();
        assert_eq!(moving, 1, "seed {seed}: one moving rower per river system");
        assert!(system.iter().all(|s| *s == system[0]), "one system");
        let (entered, _) = row_and_check(&mut plan, 20 * 600, &format!("seed {seed}"));
        // A link leads only to the arms it joins.
        for w in entered.windows(2) {
            let (from, to) = (w[0].1, w[1].1);
            if let Some([a, b]) = plan.runs[from].joins {
                assert!(to == a.0 || to == b.0, "seed {seed}: link {from} to {to}");
            }
        }
        // Arm, link, arm: never back up the arm it came down.
        let path: Vec<usize> = entered.iter().map(|e| e.1).collect();
        for w in path.windows(3) {
            if plan.runs[w[1]].joins.is_some() {
                assert_ne!(w[0], w[2], "seed {seed}: back up its own arm");
                out_arms.insert(w[2]);
                hops += 1;
            }
        }
    }
    assert!(hops >= 6, "{hops} junction crossings");
    // A lone fork in every rotation: 4.66 m between an arm's turn-back and its link.
    for rot in 0..6u8 {
        let mut plan = BoatPlan::new(&[tile(0, 0, "river_fork", rot)], &c, rot as u64);
        let (entered, turns) = row_and_check(&mut plan, 20 * 300, &format!("lone fork r{rot}"));
        assert!(
            entered.len() >= 4 && turns >= 2,
            "r{rot}: {entered:?}, {turns} turns"
        );
    }
    assert!(
        out_arms.len() >= 2,
        "arms taken out of the fork: {out_arms:?}"
    );
}

/// A rowing boat on the tight bend, alone (its turn-backs on the arc) and between straights, keeps
/// its hull on the water at its lane in every rotation.
#[test]
fn rowing_boats_keep_to_the_channel_round_the_tight_bend() {
    let c = catalog();
    for rot in 0..6u8 {
        let mut plan = BoatPlan::new(&[tile(0, 0, "river_bend_60", rot)], &c, rot as u64);
        assert_eq!(plan.runs.len(), 1);
        let (_, turns) = row_and_check(&mut plan, 20 * 300, &format!("lone r{rot}"));
        assert!(turns >= 4, "r{rot}: {turns} turns");
    }
    // Beside the start tile, a grass edge toward it.
    let bend = Axial::ORIGIN.neighbor(5);
    let mut w = World::new(2);
    w.place(&c, bend, "river_bend_60", hex_core::Orientation::new(0, 0))
        .unwrap();
    w.place(
        &c,
        bend.neighbor(0),
        "river_straight",
        hex_core::Orientation::new(0, 0),
    )
    .unwrap();
    w.place(
        &c,
        bend.neighbor(1),
        "river_straight",
        hex_core::Orientation::new(1, 0),
    )
    .unwrap();
    let tiles = play_tiles(&w);
    for seed in 0..4u64 {
        let mut plan = BoatPlan::new(&tiles, &c, seed);
        assert_eq!(plan.runs.len(), 1, "{:?}", plan.runs);
        assert_eq!(plan.runs[0].cells.len(), 3);
        row_and_check(
            &mut plan,
            20 * 300,
            &format!("bend between straights, seed {seed}"),
        );
    }
}

#[test]
fn the_same_fork_world_runs_the_same_boats() {
    let c = catalog();
    let world = fork_world();
    let mut a = BoatPlan::new(&world, &c, 42);
    let mut b = BoatPlan::new(&world, &c, 42);
    assert_eq!(a, b);
    let (mut ca, mut cb) = (vec![], vec![]);
    for _ in 0..12000 {
        ca.extend(a.tick());
        cb.extend(b.tick());
        assert_eq!(a.poses(), b.poses());
    }
    assert_eq!(a, b);
    assert_eq!(ca, cb);
    let other = BoatPlan::new(&world, &c, 43);
    assert_ne!(other.poses(), BoatPlan::new(&world, &c, 42).poses());
}

fn river(id: &str, (q, r): (i32, i32), rotation: u8, level: u8) -> PlayTile {
    PlayTile {
        level,
        ..tile(q, r, id, rotation)
    }
}

fn cat() -> TileCatalog {
    catalog()
}

#[test]
fn a_rowing_run_ends_at_a_waterfall() {
    let tiles = [
        river("river_straight", (0, 0), 0, 1),
        river("river_straight", (1, 0), 0, 1),
        river("river_straight", (2, 0), 0, 0),
        river("river_straight", (3, 0), 0, 0),
    ];
    let runs = runs(&tiles, &cat(), &layout(&tiles, &cat(), |_| true));
    assert_eq!(runs.len(), 2);
    assert!(runs.iter().any(|r| r.ends.contains(&RunEnd::Fall)));
    assert_ne!(systems(&runs)[0], systems(&runs)[1]);
}

/// Above a fall a rower turns at the line-end margin short of the lip, below it [`fall_clear`]
/// short of the seam, and never crosses it.
#[test]
fn rowers_turn_back_short_of_a_waterfall_on_both_sides() {
    let tiles = [
        river("river_straight", (0, 0), 0, 1),
        river("river_straight", (1, 0), 0, 1),
        river("river_straight", (2, 0), 0, 0),
        river("river_straight", (3, 0), 0, 0),
    ];
    let seam_x = Vec2::from(Axial::new(1, 0).to_world(hex_core::HEX_RADIUS))
        .midpoint(Vec2::from(Axial::new(2, 0).to_world(hex_core::HEX_RADIUS)));
    for seed in 0..8 {
        let mut plan = BoatPlan::new(&tiles, &cat(), seed);
        let below = plan
            .runs
            .iter()
            .position(|r| r.ends == [RunEnd::Fall, RunEnd::Open])
            .expect("a run below the fall");
        let above = plan
            .runs
            .iter()
            .position(|r| r.ends == [RunEnd::Open, RunEnd::Fall])
            .expect("a run above the fall");
        let start: Vec<(u64, usize)> = plan
            .boats
            .iter()
            .filter_map(|b| match &b.motion {
                Motion::Rowing(r) => Some((b.id, r.run)),
                _ => None,
            })
            .collect();
        assert!(!start.is_empty());
        for _ in 0..20 * 120 {
            plan.tick();
            for b in &plan.boats {
                let Motion::Rowing(r) = &b.motion else {
                    continue;
                };
                let run = &plan.runs[r.run];
                assert_eq!(Some(&(b.id, r.run)), start.iter().find(|s| s.0 == b.id));
                if r.run == below {
                    assert!(r.u >= fall_clear(1) - 1e-3, "seed {seed}: u {} below", r.u);
                } else if r.run == above {
                    let hi = run.line.length() - ROW_END_MARGIN;
                    assert!(r.u <= hi + 1e-3, "seed {seed}: u {} above", r.u);
                }
                let (p, _) = plan.pose(b);
                let side = p.x < seam_x.x;
                assert_eq!(
                    side,
                    r.run == above,
                    "seed {seed}: boat {} crossed at {p}",
                    b.id
                );
            }
        }
    }
}

/// A fall's lower tile holds the plunge pool: no landing stage goes there.
#[test]
fn no_boat_moors_in_a_plunge_pool() {
    let tiles = [
        river("river_straight", (0, 0), 0, 1),
        river("river_straight", (1, 0), 0, 0),
    ];
    let lay = layout(&tiles, &cat(), |_| true);
    let pools: BTreeSet<Axial> = lay
        .iter()
        .filter(|(_, w)| w.falls.iter().any(|f| !f.upper))
        .map(|(c, _)| *c)
        .collect();
    assert_eq!(pools, BTreeSet::from([Axial::new(1, 0)]));
    for seed in 0..16 {
        let plan = BoatPlan::new(&tiles, &cat(), seed);
        for s in &plan.stages {
            assert!(!pools.contains(&s.cell), "seed {seed}: a stage in the pool");
        }
    }
}

/// The rowing hull's outline points at pose (p, h): centre, bow, stern, both sides and the four
/// corners (2.3 m half length, 0.6 m half beam).
fn hull_points(p: Vec2, h: Vec2) -> [Vec2; 9] {
    let s = Vec2::new(-h.y, h.x);
    let (l, w) = (h * 2.3, s * 0.6);
    [
        p,
        p + l,
        p - l,
        p + w,
        p - w,
        p + l + w,
        p + l - w,
        p - l + w,
        p - l - w,
    ]
}

/// No rowing hull ever enters a plunge pool's foam disc: every hull point on a fall's lower tile
/// keeps [`PLUNGE_R`] from the pool's centre (`pool_centre`, where the sheet lands), across seeds
/// and ticks.
#[test]
fn no_hull_enters_a_plunge_pool() {
    use crate::water::tiles::{PLUNGE_R, pool_centre};
    let worlds = [
        vec![
            river("river_straight", (0, 0), 0, 1),
            river("river_straight", (1, 0), 0, 1),
            river("river_straight", (2, 0), 0, 0),
            river("river_straight", (3, 0), 0, 0),
        ],
        vec![
            river("river_straight", (0, 0), 0, 3),
            river("river_straight", (1, 0), 0, 0),
            river("river_straight", (2, 0), 0, 0),
        ],
    ];
    let mut checked = 0usize;
    for (wi, tiles) in worlds.iter().enumerate() {
        let lay = layout(tiles, &cat(), |_| true);
        // (lower cell, pool centre) of every fall.
        let pools: Vec<(Axial, Vec2)> = lay
            .iter()
            .flat_map(|(c, w)| {
                w.falls.iter().filter(|f| !f.upper).map(move |f| {
                    let a = Vec2::from(c.to_world(hex_core::HEX_RADIUS));
                    let b = Vec2::from(c.neighbor(f.edge).to_world(hex_core::HEX_RADIUS));
                    (*c, pool_centre(a.midpoint(b), (a - b).normalize(), f.drop))
                })
            })
            .collect();
        assert!(!pools.is_empty());
        for seed in 0..16 {
            let mut plan = BoatPlan::new(tiles, &cat(), seed);
            for t in 0..20 * 180 {
                plan.tick();
                for b in &plan.boats {
                    if b.kind != BoatKind::Rowing {
                        continue;
                    }
                    let (p, h) = plan.pose(b);
                    for q in hull_points(p, h) {
                        for (cell, mid) in &pools {
                            if cell_at_world(q) == *cell {
                                checked += 1;
                                let d = q.distance(*mid);
                                assert!(
                                    d >= PLUNGE_R - 1e-3,
                                    "world {wi} seed {seed} tick {t}: boat {} hull point {q} \
                                     {d:.2} m from the pool's centre (pose {p}, {:?})",
                                    b.id,
                                    b.motion
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 0, "no hull point on a pool tile was checked");
}

/// A fork whose inflowing arm drops into it over a fall: that arm's rowable span is empty, and no
/// rower panics, enters it, or turns back on consecutive moves (jitter).
#[test]
fn a_fork_below_a_fall_neither_panics_nor_jitters() {
    let n = |e: u8| {
        let a = Axial::ORIGIN.neighbor(e);
        (a.q, a.r)
    };
    let tiles = [
        river("river_fork", (0, 0), 0, 0),
        river("river_straight", n(0), 0, 1),
        river("river_straight", n(2), 2, 0),
        river("river_straight", n(4), 1, 0),
    ];
    let probe = BoatPlan::new(&tiles, &cat(), 0);
    let dead: Vec<usize> = probe
        .runs
        .iter()
        .enumerate()
        .filter(|(_, r)| r.ends.contains(&RunEnd::Fall) && r.ends.contains(&RunEnd::Junction))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        dead.len(),
        1,
        "{:?}",
        probe.runs.iter().map(|r| r.ends).collect::<Vec<_>>()
    );
    let mut rowed = 0;
    for seed in 0..12 {
        let mut plan = BoatPlan::new(&tiles, &cat(), seed);
        let mut last: std::collections::HashMap<u64, (f32, usize, Vec2)> = Default::default();
        for t in 0..20 * 300 {
            plan.tick();
            for b in &plan.boats {
                let Motion::Rowing(r) = &b.motion else {
                    continue;
                };
                rowed += 1;
                assert!(
                    !dead.contains(&r.run),
                    "seed {seed} tick {t}: on the dead arm"
                );
                let (p, _) = plan.pose(b);
                if let Some((dir0, since, p0)) = last.get(&b.id).copied() {
                    assert!(
                        p.distance(p0) < 0.3,
                        "seed {seed} tick {t}: jumped {p0} -> {p}"
                    );
                    if dir0 != r.dir {
                        assert!(
                            t - since > 40,
                            "seed {seed} tick {t}: turned twice in {} ticks",
                            t - since
                        );
                        last.insert(b.id, (r.dir, t, p));
                        continue;
                    }
                    last.insert(b.id, (dir0, since, p));
                } else {
                    last.insert(b.id, (r.dir, t, p));
                }
            }
        }
    }
    assert!(rowed > 0, "no rower in the fork world");
}

/// A harbour on a coast: the harbour at (1, 0) between beaches, ocean beyond (the checkpoint's
/// layout, rotation 0, its sea toward edges 0 and 1).
fn harbour_world(rotation: u8) -> Vec<PlayTile> {
    let mut t = vec![];
    for q in -3i32..=5 {
        for r in -3i32..=4 {
            if (q + r).abs() <= 6 {
                t.push(tile(q, r, "ocean", 0));
            }
        }
    }
    t.retain(|x| x.cell != Axial::new(1, 0));
    t.push(tile(1, 0, crate::harbor::PIECE, rotation));
    t
}

/// Owner HQ4 O1: no sailing route crosses the harbour's works or enters its basin, at any
/// rotation; the region's anchored boat lies at the basin berth, and a rowing boat at the jetty.
#[test]
fn boats_keep_out_of_the_harbour_and_berth_in_it() {
    use crate::harbor::{BERTHS, HarborWorks, tile_coast};
    let c = catalog();
    for rotation in 0..6u8 {
        let world = harbour_world(rotation);
        let centre = Vec2::from(Axial::new(1, 0).to_world(hex_core::HEX_RADIUS));
        for seed in 0..6u64 {
            let mut plan = BoatPlan::new(&world, &c, seed);
            let berthed: Vec<&Boat> = plan
                .boats
                .iter()
                .filter(|b| matches!(b.motion, Motion::Berthed { .. }))
                .collect();
            assert_eq!(berthed.len(), 2, "rot {rotation} seed {seed}");
            assert!(
                !plan
                    .boats
                    .iter()
                    .any(|b| matches!(b.motion, Motion::Anchored { .. })),
                "the berth takes the anchorage's place"
            );
            assert!(plan.boats.len() <= MAX_ROWING + MAX_SAILING);
            for b in &berthed {
                let (p, h) = plan.pose(b);
                let want = BERTHS
                    .iter()
                    .find(|x| x.sailing == (b.kind == BoatKind::Sailing))
                    .unwrap();
                let (s, a) = tile_coast(rotation, p - centre);
                assert!(
                    (s - want.at.0).abs() < 1e-3 && (a - want.at.1).abs() < 1e-3,
                    "rot {rotation}: {:?} at ({s}, {a})",
                    b.kind
                );
                assert!((h.length() - 1.0).abs() < 1e-4);
            }
            let clear = |p: Vec2| {
                if cell_at_world(p) != Axial::new(1, 0) {
                    return true;
                }
                let (s, a) = tile_coast(rotation, p - centre);
                !HarborWorks::keeps_out(s, a)
            };
            for r in &plan.routes {
                for p in r.samples(0.5) {
                    assert!(clear(p), "rot {rotation} seed {seed}: route at {p}");
                }
            }
            for _ in 0..20 * 60 {
                plan.tick();
                for b in &plan.boats {
                    if matches!(b.motion, Motion::Sailing(_)) {
                        let (p, h) = plan.pose(b);
                        // The hull's ends and sides as well as its origin.
                        let side = Vec2::new(-h.y, h.x);
                        for o in [Vec2::ZERO, h * 3.35, -h * 2.77, side * 0.95, -side * 0.95] {
                            assert!(clear(p + o), "rot {rotation} seed {seed}: {p}");
                        }
                    }
                }
            }
        }
    }
}

/// A replan that hands a drawn boat's id to a boat of the other kind redraws it: the harbour's
/// sailing berth once drew a rowing hull under id 1, kept from the plan before the harbour.
#[test]
fn a_boat_of_another_kind_is_redrawn() {
    use BoatKind::{Rowing, Sailing};
    assert!(same_body(Some(Sailing), Sailing, true));
    assert!(same_body(Some(Rowing), Rowing, true));
    assert!(!same_body(Some(Rowing), Sailing, true));
    assert!(!same_body(Some(Sailing), Rowing, true));
    assert!(!same_body(None, Rowing, true), "a stage entity is no boat");
    assert!(same_body(None, Rowing, false), "a stage stays a stage");
    assert!(
        !same_body(Some(Rowing), Rowing, false),
        "a boat entity is no stage"
    );
}

/// The sea as `water.wesl` draws it: the cells' own meshes, each vertex moved sideways and up by the
/// Gerstner sum and the swash.
struct DrawnSea {
    /// Rest world XZ, depth, river, shore and calm of each vertex, by triangle.
    tris: Vec<[(Vec2, crate::water::WaterSample, f32); 3]>,
    level: f32,
}

impl DrawnSea {
    fn round(plan: &BoatPlan, at: Vec2, reach: f32) -> Self {
        use crate::water::WaterField;
        use bevy::mesh::VertexAttributeValues::Float32x3;
        let (mut tris, mut level) = (vec![], 0.0);
        for (c, w) in &plan.cells {
            let centre = Vec2::from(c.to_world(hex_core::HEX_RADIUS));
            if centre.distance(at) > hex_core::HEX_RADIUS + reach {
                continue;
            }
            let field = w.field();
            level = field.level();
            let m = hex_render::water::surface_mesh(&field, *c, 0);
            let Some(Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!("positions")
            };
            let t = hex_render::water::cell_transform(*c, 0);
            let idx: Vec<usize> = m.indices().unwrap().iter().collect();
            for tri in idx.chunks(3) {
                let v = [0, 1, 2].map(|k| {
                    let p = t.transform_point(Vec3::from(pos[tri[k]])).xz();
                    (p, field.water(p.x, p.y), field.calm(p.x, p.y))
                });
                if v.iter().any(|v| v.0.distance(at) < reach) {
                    tris.push(v);
                }
            }
        }
        Self { tris, level }
    }

    /// The displaced triangles at water time `t`.
    fn at(&self, t: f32) -> Vec<[Vec3; 3]> {
        self.tris
            .iter()
            .map(|tri| {
                tri.map(|(p, s, calm)| {
                    let (a, wash) = super::damping(&s, calm);
                    let g = super::gerstner(p, t, 8) * a;
                    Vec3::new(
                        p.x + g.x,
                        self.level + g.y + super::WASH_AMP * super::swash(s.shore, t) * wash,
                        p.y + g.z,
                    )
                })
            })
            .collect()
    }
}

/// The topmost height of `tris` over world XZ (`x`, `z`).
fn top_at(tris: &[[Vec3; 3]], x: f32, z: f32) -> Option<f32> {
    let mut top: Option<f32> = None;
    for [a, b, c] in tris {
        let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
        if d.abs() < 1e-9 {
            continue;
        }
        let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
        let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
        let w = 1.0 - u - v;
        if u >= 0.0 && v >= 0.0 && w >= 0.0 {
            let y = u * a.y + v * b.y + w * c.y;
            top = Some(top.map_or(y, |t| t.max(y)));
        }
    }
    top
}
