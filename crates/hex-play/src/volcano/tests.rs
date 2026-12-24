use super::*;
use crate::play::PlayTile;
use bevy::time::{TimePlugin, TimeUpdateStrategy};
use hex_core::{RiseTimeline, TileCatalog};
use std::time::Duration;

const A: Axial = Axial::new(0, 3);
const B: Axial = Axial::new(6, 0);
const STEP: f32 = 0.05;

fn tile(cell: Axial, id: &str) -> PlayTile {
    PlayTile {
        cell,
        tile: id.into(),
        rotation: 0,
        level: 0,
    }
}

#[derive(Resource, Default)]
struct Heard(Vec<EruptionCue>);

/// The scheduler with the real rises, on a clock stepping [`STEP`].
fn app(tiles: &[(Axial, &str)]) -> App {
    let mut app = App::new();
    app.add_plugins(TimePlugin)
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            STEP,
        )))
        .insert_resource(ActiveScenario(Scenario::Play))
        .insert_resource(PlayView {
            tiles: tiles.iter().map(|(c, id)| tile(*c, id)).collect(),
            world_seed: 1,
            ..default()
        })
        .init_resource::<PlayRises>()
        .init_resource::<Volcanoes>()
        .init_resource::<Heard>()
        .add_message::<RiseMessage>()
        .add_message::<EruptionCue>()
        .add_systems(
            Update,
            (
                crate::play::rise::advance,
                crate::play::rise::animate,
                run,
                |mut r: MessageReader<EruptionCue>, mut h: ResMut<Heard>| h.0.extend(r.read()),
            )
                .chain(),
        );
    app
}

fn stand(app: &mut App, cell: Axial) {
    app.world_mut().resource_mut::<PlayRises>().rest(cell);
}

fn rise(app: &mut App, cell: Axial, reduced: bool) {
    let mut out = vec![];
    app.world_mut().resource_mut::<PlayRises>().begin(
        cell,
        (PIECE, 0),
        &RiseTimeline::default(),
        reduced,
        &mut out,
    );
    for m in out {
        app.world_mut().write_message(m);
    }
}

fn steps(app: &mut App, secs: f32) {
    for _ in 0..(secs / STEP).round() as usize {
        app.update();
    }
}

fn of(app: &App, cell: Axial) -> Volcano {
    app.world().resource::<Volcanoes>().cells[&cell].clone()
}

fn heard(app: &App) -> Vec<(Axial, &'static str)> {
    let cues = &app.world().resource::<Heard>().0;
    cues.iter().map(|c| (c.cell, c.phase.name())).collect()
}

#[test]
fn intervals_are_seeded_and_within_five_to_ten_minutes() {
    let mut seen = vec![];
    for (seed, cell) in [(1, A), (1, B), (2, A), (u64::MAX, A)] {
        for n in 0..50 {
            let s = interval(seed, cell, n);
            assert!((INTERVAL.0..=INTERVAL.1).contains(&s), "{s}");
            assert_eq!(s, interval(seed, cell, n));
            seen.push(s.to_bits());
        }
    }
    seen.sort_unstable();
    seen.dedup();
    assert!(seen.len() > 190, "volcanoes and their eruptions differ");
    assert!(INTERVAL.0 > END, "one eruption ends before the next");
}

/// A placed volcano erupts when its rise settles, not before, and says each phase once.
#[test]
fn a_placed_volcano_erupts_once_its_tile_has_risen() {
    let mut app = app(&[(A, PIECE)]);
    rise(&mut app, A, false);
    steps(&mut app, 0.5);
    assert!(
        !of(&app, A).ready && of(&app, A).t.is_none(),
        "still rising"
    );
    steps(&mut app, 30.0);
    let v = of(&app, A);
    assert!(v.t.is_some_and(|t| t > 20.0) && v.phase() == Phase::Cool);
    assert_eq!(
        heard(&app),
        [(A, "rumble"), (A, "burst"), (A, "flow"), (A, "cool")]
    );
    steps(&mut app, END);
    assert_eq!(of(&app, A).t, None, "at rest again");
    assert_eq!(heard(&app).len(), 4);
}

/// Reduced motion settles a rise in one frame, by a skipped cue: it erupts too, and is heard.
#[test]
fn a_rise_cut_short_still_ends_in_an_eruption() {
    let mut app = app(&[(A, PIECE)]);
    app.update();
    rise(&mut app, A, true);
    steps(&mut app, 0.2);
    assert_eq!(heard(&app), [(A, "rumble")]);
}

/// A loaded world's volcanoes wait out their own intervals, each its own, then keep erupting.
#[test]
fn standing_volcanoes_wait_their_own_intervals() {
    let mut app = app(&[(A, PIECE), (B, PIECE), (Axial::ORIGIN, "meadow")]);
    for c in [A, B, Axial::ORIGIN] {
        stand(&mut app, c);
    }
    let (a, b) = (interval(1, A, 0), interval(1, B, 0));
    assert!((a - b).abs() > 1.0);
    steps(&mut app, a.min(b) - 1.0);
    assert_eq!(heard(&app), []);
    let first = if a < b { A } else { B };
    steps(&mut app, 2.0);
    assert_eq!(
        heard(&app),
        [(first, "rumble")],
        "independent of each other"
    );
    let other = if a < b { B } else { A };
    assert_eq!(of(&app, other).t, None);
    steps(&mut app, 2.0 * INTERVAL.1);
    let n = |c| heard(&app).iter().filter(|h| **h == (c, "rumble")).count();
    assert!(n(A) >= 2 && n(B) >= 2);
}

#[test]
fn a_removed_volcano_stops_and_a_new_world_starts_afresh() {
    let mut app = app(&[(A, PIECE), (B, PIECE)]);
    stand(&mut app, A);
    stand(&mut app, B);
    app.update();
    app.world_mut()
        .resource_mut::<Volcanoes>()
        .request(EruptRequest::default());
    steps(&mut app, 1.0);
    assert!(of(&app, A).t.is_some() && of(&app, B).t.is_some());
    app.world_mut().resource_mut::<PlayView>().tiles.remove(0);
    app.update();
    let cells: Vec<_> = app
        .world()
        .resource::<Volcanoes>()
        .cells
        .keys()
        .copied()
        .collect();
    assert_eq!(cells, [B], "the other one is untouched");
    assert!(of(&app, B).t.is_some());
    app.world_mut().resource_mut::<PlayView>().epoch += 1;
    app.update();
    assert_eq!(of(&app, B).t, None, "nothing about an eruption is saved");
}

/// `erupt` finds the volcano by any cell of its footprint, starts where it is told without the cues
/// before it, holds there, and leaves the others alone.
#[test]
fn the_erupt_command_seeks_and_holds() {
    let mut app = app(&[(A, PIECE), (B, PIECE)]);
    let ring = Axial::new(1, 3);
    app.world_mut()
        .resource_mut::<PlayView>()
        .members
        .insert(ring, A);
    stand(&mut app, A);
    stand(&mut app, B);
    app.update();
    app.world_mut()
        .resource_mut::<Volcanoes>()
        .request(EruptRequest {
            cell: Some(ring),
            at: 9.0,
            hold: true,
        });
    steps(&mut app, 3.0);
    assert_eq!(of(&app, A).t, Some(9.0));
    assert_eq!(of(&app, B).t, None);
    assert_eq!(heard(&app), []);
    let state = app.world().resource::<Volcanoes>().state_json();
    assert_eq!(state[0]["phase"], "flow");
    assert_eq!(state[0]["next_in"], serde_json::Value::Null);
    app.world_mut()
        .resource_mut::<Volcanoes>()
        .request(EruptRequest {
            cell: Some(A),
            at: END,
            hold: false,
        });
    app.update();
    assert_eq!(of(&app, A).t, None, "past the end is at rest");
}

#[test]
fn thumbnails_have_no_eruptions() {
    let mut app = app(&[(A, PIECE)]);
    app.insert_resource(NoEruptions);
    rise(&mut app, A, true);
    steps(&mut app, 1.0);
    assert!(app.world().resource::<Volcanoes>().cells.is_empty());
    assert_eq!(heard(&app), []);
}

/// The shake is only felt near an eruption.
#[test]
fn the_shake_fades_with_distance() {
    let v = Volcano {
        t: Some(5.0),
        ready: true,
        ..default()
    };
    let all = Volcanoes {
        cells: BTreeMap::from([(A, v)]),
        ..default()
    };
    let at = |d: f32| all.shake(Vec3::new(d, 0.0, 0.0)) / d;
    assert!(at(100.0) > 0.5);
    assert!(at(350.0) < at(100.0) && at(350.0) > 0.0);
    assert_eq!(at(600.0), 0.0);
}

/// Any volcano tile in the catalog stands on the piece the runtime dresses.
#[test]
fn the_volcano_tile_is_the_volcano_piece() {
    for t in TileCatalog::builtin().unwrap().tiles() {
        assert_eq!(is_volcano(&t.id), t.base.as_str() == PIECE, "{}", t.id);
    }
}

/// Every volcano is one draw of lava and one of smoke, on one shared mesh; a quality change redraws
/// all of them, reduced motion takes the smoke away and a removed tile takes its own.
#[test]
fn each_volcano_draws_one_smoke_from_the_tiers_mesh() {
    let mut app = app(&[(A, PIECE), (B, PIECE)]);
    app.add_plugins(bevy::asset::AssetPlugin::default())
        .init_asset::<Mesh>()
        .init_asset::<LavaMaterial>()
        .init_asset::<PlumeMaterial>()
        .init_resource::<PlaySpawned>()
        .init_resource::<ReducedMotion>()
        .insert_resource(RenderConfig::default())
        .add_systems(Update, draw.after(run));
    stand(&mut app, A);
    stand(&mut app, B);
    let smoke = |app: &mut App| -> Vec<usize> {
        app.update();
        app.update();
        let w = app.world_mut();
        let mut q = w.query_filtered::<&Mesh3d, With<plume::VolcanoPlume>>();
        let ids: Vec<_> = q.iter(w).map(|m| m.0.clone()).collect();
        let meshes = w.resource::<Assets<Mesh>>();
        ids.iter()
            .map(|h| meshes.get(h).unwrap().indices().unwrap().len())
            .collect()
    };
    let quads = |t| 6 * plume::counts(t).iter().sum::<u32>() as usize;
    assert_eq!(smoke(&mut app), [quads(QualityTier::High); 2]);
    app.world_mut().resource_mut::<RenderConfig>().tier = QualityTier::Low;
    assert_eq!(smoke(&mut app), [quads(QualityTier::Low); 2]);
    app.world_mut().resource_mut::<ReducedMotion>().0 = true;
    assert!(smoke(&mut app).is_empty());
    app.world_mut().resource_mut::<ReducedMotion>().0 = false;
    app.world_mut().resource_mut::<PlayView>().tiles.pop();
    assert_eq!(smoke(&mut app).len(), 1);
}

/// The shaders repeat these: a change on one side alone would part the lava from its rock, or the
/// embers from the arcs they are thrown on.
#[test]
fn the_shaders_repeat_the_rust_constants() {
    let read = |f: &str| {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/");
        std::fs::read_to_string(format!("{path}{f}")).unwrap()
    };
    let (lava, plume) = (read(lava::LAVA_SHADER), read(plume::PLUME_SHADER));
    for (src, name, want) in [
        (&lava, "LIP_S", timeline::LIP_S),
        (&plume, "LIP_HEIGHT", hex_render::volcano::LIP_HEIGHT),
        (&plume, "CRATER_FLOOR", hex_render::volcano::CRATER_FLOOR),
        (&plume, "GRAVITY", plume::GRAVITY),
    ] {
        let decl = format!("const {name}: f32 = ");
        let (_, rest) = src.split_once(&decl).expect(name);
        let got: f32 = rest.split(';').next().unwrap().parse().unwrap();
        assert_eq!(got, want, "{name}");
    }
}
