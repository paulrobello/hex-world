//! Every committed `.hexworld` fixture still loads (PRD §12.2, docs/save-format.md). Fixtures are
//! frozen: a format change bumps the version and adds a new fixture, it never rewrites one.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use hex_core::{
    AudioVolumes, Axial, CameraState, DaySpeed, GameSettings, MAX_SAVE_TILES, Orientation,
    QualitySetting, RiverEnd, SAVE_FORMAT_VERSION, SaveData, SaveError, SocketKind, TileCatalog,
    World, WorldIssue, cell_seed,
};

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/save")
}

fn catalog() -> TileCatalog {
    TileCatalog::builtin().unwrap_or_else(|e| panic!("{e}"))
}

/// `v<N>-<name>.hexworld` files by path, with `N` parsed from the name.
fn fixtures() -> BTreeMap<PathBuf, u16> {
    std::fs::read_dir(fixture_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "hexworld"))
        .map(|p| {
            let version = name_version(&p);
            (p, version)
        })
        .collect()
}

fn name_version(path: &Path) -> u16 {
    let name = path.file_name().unwrap().to_string_lossy();
    name.strip_prefix('v')
        .and_then(|rest| rest.split_once('-'))
        .and_then(|(v, _)| v.parse().ok())
        .unwrap_or_else(|| panic!("{name} is not named v<N>-<name>.hexworld"))
}

const EAST: Axial = Axial { q: 1, r: 0 };
const WEST: Axial = Axial { q: -1, r: 0 };
const SOUTH: Axial = Axial { q: 0, r: 1 };
const NORTH: Axial = Axial { q: 0, r: -1 };

/// The save in `v1-small-world.hexworld`: four placements, a bulldoze and two undos, so both
/// history stacks are non-empty.
fn small_world_v1(c: &TileCatalog) -> SaveData {
    let mut w = World::new(2026);
    w.place(c, EAST, "road_straight", Orientation::new(1, 0))
        .unwrap();
    w.place(c, WEST, "forest", Orientation::new(3, 0)).unwrap();
    w.place(c, SOUTH, "meadow", Orientation::new(0, 0)).unwrap();
    w.place(c, NORTH, "beach", Orientation::new(4, 0)).unwrap();
    w.bulldoze(c, WEST).unwrap();
    assert!(w.undo(c) && w.undo(c));
    SaveData {
        world: w,
        unlocks: BTreeSet::new(),
        camera: CameraState {
            focus: [12.5, 0.0, -3.25],
            yaw: 0.75,
            pitch: 0.9,
            distance: 180.0,
        },
        settings: GameSettings {
            quality: QualitySetting::High,
            tilt_shift: true,
            // v1 has no such field: a v1 file loads with tilt-shift driven by the tier.
            tilt_shift_chosen: false,
            tilt_shift_strength: 0.6,
            volumes: AudioVolumes {
                master: 0.8,
                music: 0.5,
                sfx: 1.0,
                ambience: 0.7,
                ui: 0.9,
            },
            // Format v4 added the clock: an older file loads at noon with Auto off.
            time_of_day_hour: 12.0,
            time_of_day_auto: false,
            time_of_day_speed: DaySpeed::Off,
        },
    }
}

#[test]
fn every_fixture_loads_and_every_version_has_one() {
    let c = catalog();
    let all = fixtures();
    assert!(
        !all.is_empty(),
        "no fixtures in {}",
        fixture_dir().display()
    );
    for (path, version) in &all {
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(
            bytes.get(8..10),
            Some(&version.to_le_bytes()[..]),
            "{} header version differs from its name",
            path.display()
        );
        let save = SaveData::decode(&bytes, &c)
            .unwrap_or_else(|e| panic!("{} does not load: {e}", path.display()));
        if *version == SAVE_FORMAT_VERSION {
            assert_eq!(
                save.encode(),
                bytes,
                "{} no longer re-encodes byte for byte: the current wire format drifted",
                path.display()
            );
        }
    }
    let versions: BTreeSet<u16> = all.values().copied().collect();
    for v in 1..=SAVE_FORMAT_VERSION {
        assert!(versions.contains(&v), "no fixture for format version {v}");
    }
}

/// Fixtures that place tiles above level 0 on purpose.
const LEVELLED: [&str; 1] = ["v3-waterfall.hexworld"];

/// P4 reads the v1 `level` byte that every earlier save wrote as 0: each fixture written before
/// levels (all but [`LEVELLED`]) loads with all tiles (and every history record) on level 0. A current-version fixture re-encodes byte for
/// byte. An older one is upgraded on load, so it re-encodes to the current version and decodes
/// back equal instead.
#[test]
fn fixtures_load_at_level_zero() {
    let c = catalog();
    for (path, version) in &fixtures() {
        if LEVELLED.iter().any(|name| path.ends_with(name)) {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        let save = SaveData::decode(&bytes, &c).unwrap();
        let w = &save.world;
        assert!(
            w.tiles().values().all(|t| t.level == 0),
            "{}",
            path.display()
        );
        for step in [World::undo, World::redo] {
            let mut probe = w.clone();
            while step(&mut probe, &c) {
                assert!(probe.tiles().values().all(|t| t.level == 0));
            }
        }
        let again = save.encode();
        if *version == SAVE_FORMAT_VERSION {
            assert_eq!(again, bytes, "{}", path.display());
        } else {
            assert_eq!(
                SaveData::decode(&again, &c).unwrap(),
                save,
                "{}",
                path.display()
            );
        }
    }
}

#[test]
fn v1_small_world_restores_tiles_history_camera_and_settings() {
    let c = catalog();
    let bytes = std::fs::read(fixture_dir().join("v1-small-world.hexworld")).unwrap();
    let save = SaveData::decode(&bytes, &c).unwrap();

    let mut w = save.world.clone();
    assert_eq!(w.seed(), 2026);
    let cells: Vec<Axial> = w.tiles().keys().copied().collect();
    assert_eq!(cells, [WEST, Axial::ORIGIN, SOUTH, EAST]);
    let road = w.tile(EAST).unwrap();
    assert_eq!(
        (road.def.as_str(), road.rotation, road.seed),
        ("road_straight", 1, cell_seed(2026, EAST))
    );
    assert_eq!(w.tile(WEST).unwrap().rotation, 3);
    // Saved before the pine and oak split (U3): its forest loads as the pine forest, no oak.
    assert_eq!(w.tile(WEST).unwrap().def, "forest");
    let pine = c.get("forest").unwrap();
    assert!(pine.props.hero.is_empty() && pine.agents.is_empty());
    assert!(save.unlocks.is_empty());
    assert_eq!(save.camera.distance, 180.0);
    assert_eq!(save.settings.quality, QualitySetting::High);
    assert_eq!(save.settings.volumes.ui, 0.9);
    assert!(save.settings.tilt_shift, "the v1 toggle value is kept");
    assert!(
        !save.settings.tilt_shift_chosen,
        "a v1 file cannot say the player chose tilt-shift, so the tier drives it"
    );

    // Redo replays the beach, then the bulldoze; undo walks back to the start meadow.
    assert!(w.can_undo() && w.can_redo());
    assert!(w.redo(&c));
    assert_eq!(w.tile(NORTH).unwrap().def, "beach");
    assert!(w.redo(&c));
    assert!(w.tile(WEST).is_none());
    assert!(!w.redo(&c));
    while w.undo(&c) {}
    assert_eq!(w.tiles(), World::new(2026).tiles());

    // While v1 is the current version, the fixture equals the world built by play.
    if SAVE_FORMAT_VERSION == 1 {
        assert_eq!(save, small_world_v1(&c));
    }
}

/// The save in `v2-tilt-chosen.hexworld`: the v1 small world with the player's own tilt-shift
/// toggle (off) recorded.
fn tilt_chosen_v2(c: &TileCatalog) -> SaveData {
    let mut save = small_world_v1(c);
    save.settings.tilt_shift = false;
    save.settings.tilt_shift_chosen = true;
    save
}

#[test]
fn v2_tilt_chosen_keeps_the_players_toggle() {
    let c = catalog();
    let bytes = std::fs::read(fixture_dir().join("v2-tilt-chosen.hexworld")).unwrap();
    let save = SaveData::decode(&bytes, &c).unwrap();
    assert!(save.settings.tilt_shift_chosen);
    assert!(!save.settings.tilt_shift);
    if SAVE_FORMAT_VERSION == 2 {
        assert_eq!(save, tilt_chosen_v2(&c));
    }
}

/// The save in `v3-replaced.hexworld`: the v2 world with the road at EAST replaced by a pine forest
/// (the newest undo record), then the meadow at SOUTH replaced by an oak and that replace undone
/// (the next redo).
fn replaced_v3(c: &TileCatalog) -> SaveData {
    let mut save = tilt_chosen_v2(c);
    let w = &mut save.world;
    w.replace(c, EAST, "forest", Orientation::new(0, 0))
        .unwrap();
    w.replace(c, SOUTH, "oak", Orientation::new(2, 0)).unwrap();
    assert!(w.undo(c));
    save
}

#[test]
fn v3_replaced_keeps_replace_records_on_both_stacks() {
    let c = catalog();
    let bytes = std::fs::read(fixture_dir().join("v3-replaced.hexworld")).unwrap();
    let save = SaveData::decode(&bytes, &c).unwrap();
    assert!(
        save.settings.tilt_shift_chosen && !save.settings.tilt_shift,
        "v3 keeps v2's tilt_shift_chosen"
    );
    let mut w = save.world.clone();
    assert_eq!(w.tile(EAST).unwrap().def, "forest");
    assert_eq!(w.tile(SOUTH).unwrap().def, "meadow");
    assert!(w.redo(&c), "redo swaps the oak in");
    assert_eq!(w.tile(SOUTH).unwrap().def, "oak");
    assert!(
        w.undo(&c) && w.undo(&c),
        "undo swaps the oak and then the forest out"
    );
    let road = w.tile(EAST).unwrap();
    assert_eq!((road.def.as_str(), road.rotation), ("road_straight", 1));
    if SAVE_FORMAT_VERSION == 3 {
        assert_eq!(save, replaced_v3(&c));
    }
}

/// The massif centre in `v3-massif.hexworld`, two steps east of the start meadow.
const MASSIF: Axial = Axial { q: 2, r: 0 };

/// The save in `v3-massif.hexworld`: the v2 settings over a level-0 massif east of the start
/// meadow, placed, bulldozed whole and placed again, then two meadows and a forest touching its
/// footprint, and a meadow placed beside the massif then bulldozed. The history holds the massif's
/// Place, its Bulldoze and its re-place.
fn massif_v3(c: &TileCatalog) -> SaveData {
    let mut w = World::new(2026);
    let massif = Orientation::new(0, 0);
    w.place(c, MASSIF, "massif_granite", massif).unwrap();
    w.bulldoze(c, MASSIF.neighbor(3)).unwrap();
    w.place(c, MASSIF, "massif_granite", massif).unwrap();
    let place = |w: &mut World, cell: Axial, id: &str| {
        let o = w.legal_orientations(c, cell, c.get(id).unwrap())[0];
        w.place(c, cell, id, o).unwrap();
    };
    place(&mut w, MASSIF.neighbor(0).neighbor(0), "meadow");
    place(&mut w, MASSIF.neighbor(1).neighbor(1), "meadow");
    place(&mut w, MASSIF.neighbor(5).neighbor(5), "forest");
    let extra = MASSIF.neighbor(2).neighbor(2);
    place(&mut w, extra, "meadow");
    w.bulldoze(c, extra).unwrap();
    let mut save = tilt_chosen_v2(c);
    save.world = w;
    save
}

#[test]
fn v3_massif_expands_on_load() {
    let c = catalog();
    let bytes = std::fs::read(fixture_dir().join("v3-massif.hexworld")).unwrap();
    let save = SaveData::decode(&bytes, &c).unwrap();
    assert_eq!(
        SaveData::decode(&save.encode(), &c).unwrap(),
        save,
        "the footprint survives a re-encode at the current version"
    );
    let footprint = hex_core::footprint::members(MASSIF);
    let whole = |w: &World| {
        w.members().len() == 6
            && footprint.iter().all(|&m| {
                w.anchor_of(m) == Some(MASSIF) && w.tile(m).unwrap().def == "massif_granite"
            })
    };
    let gone = |w: &World| w.members().is_empty() && footprint.iter().all(|&m| !w.occupied(m));
    let mut w = save.world.clone();
    assert!(whole(&w));
    assert_eq!(
        w.tiles().len(),
        5,
        "start meadow, massif, two meadows, forest"
    );
    // Undo the bulldoze, the four placements beside the massif, then the re-place.
    for _ in 0..5 {
        assert!(w.undo(&c));
        assert!(whole(&w));
    }
    assert!(w.undo(&c), "undo the re-place");
    assert!(gone(&w));
    assert!(w.undo(&c), "undo the massif's bulldoze");
    assert!(whole(&w), "all seven cells come back");
    assert!(w.undo(&c), "undo the first place");
    assert!(gone(&w));
    assert!(!w.undo(&c));
    assert!(w.redo(&c));
    assert!(whole(&w));
    assert!(w.redo(&c), "redo the massif's bulldoze");
    assert!(gone(&w), "all seven cells go");
    assert!(w.redo(&c), "redo the re-place");
    assert!(whole(&w));
    while w.redo(&c) {
        assert!(whole(&w));
    }
    assert_eq!(w.tiles(), save.world.tiles());
    if SAVE_FORMAT_VERSION == 3 {
        assert_eq!(save, massif_v3(&c));
    }
}

/// The fork in `v3-waterfall.hexworld`, east of the start meadow.
const FORK: Axial = Axial { q: 1, r: 0 };

/// The save in `v3-waterfall.hexworld`: a level-2 river fork east of the start meadow, fed by a
/// level-2 spring, falling one level into a level-1 straight and two levels into a level-0 mouth,
/// then a meadow placed west of the start and undone, so both history stacks are non-empty.
fn waterfall_v3(c: &TileCatalog) -> SaveData {
    let mut w = World::new(2027);
    let lay = |w: &mut World, cell: Axial, id: &str, rivers: &[u8], level: u8| {
        let d = c.get(id).unwrap();
        let want: BTreeSet<u8> = rivers.iter().copied().collect();
        let o = (0..6)
            .map(|k| Orientation::new(k, level))
            .find(|o| {
                (0..6)
                    .filter(|&e| d.edge(e, o.rotation).kind == SocketKind::River)
                    .collect::<BTreeSet<u8>>()
                    == want
                    && w.fits(c, cell, d, *o)
            })
            .unwrap_or_else(|| panic!("{id} at {cell:?} level {level} with rivers on {want:?}"));
        w.place(c, cell, id, o).unwrap();
    };
    lay(&mut w, FORK, "river_fork", &[0, 2, 4], 2);
    lay(&mut w, FORK.neighbor(2), "river_spring", &[5], 2);
    lay(&mut w, FORK.neighbor(0), "river_straight", &[0, 3], 1);
    lay(&mut w, FORK.neighbor(4), "river_mouth", &[1], 0);
    lay(&mut w, WEST, "meadow", &[], 0);
    assert!(w.undo(c));
    let mut save = tilt_chosen_v2(c);
    save.world = w;
    save
}

#[test]
fn v3_waterfall_fixture_derives_its_falls_and_flow() {
    let c = catalog();
    let bytes = std::fs::read(fixture_dir().join("v3-waterfall.hexworld")).unwrap();
    let save = SaveData::decode(&bytes, &c).unwrap();
    assert_eq!(SaveData::decode(&save.encode(), &c).unwrap(), save);
    let r = save.world.rivers(&c);
    assert_eq!(
        r.falls.iter().map(|f| f.drop).collect::<Vec<_>>(),
        vec![1, 2]
    );
    assert!(r.falls.iter().all(|f| f.upper == FORK));
    let seg = |cell: Axial| {
        let mut segs = r.segs.range((cell, 0)..=(cell, usize::MAX)).map(|(_, s)| s);
        let s = segs
            .next()
            .unwrap_or_else(|| panic!("no segment at {cell:?}"));
        assert!(segs.next().is_none(), "{cell:?} holds one segment");
        s.clone()
    };
    assert_eq!(
        seg(FORK.neighbor(2)).up,
        RiverEnd::Spring,
        "the level-2 spring is the source"
    );
    assert_eq!(
        seg(FORK.neighbor(0)).up,
        RiverEnd::Edge(3),
        "the straight flows away from the fall"
    );
    assert_eq!(
        seg(FORK.neighbor(4)).down,
        RiverEnd::Mouth,
        "the river ends at the mouth"
    );
    let fork: Vec<_> = r
        .segs
        .range((FORK, 0)..=(FORK, usize::MAX))
        .map(|(_, s)| (s.up, s.down))
        .collect();
    assert!(
        fork.contains(&(RiverEnd::Edge(2), RiverEnd::Junction)),
        "{fork:?}"
    );
    if SAVE_FORMAT_VERSION == 3 {
        assert_eq!(save, waterfall_v3(&c));
    }
}

/// The tile cap (owner decision, 2026-11-15): a file holding more than [`MAX_SAVE_TILES`] tiles
/// refuses outright, before any rule runs over them. The cap is about ten times the largest
/// measured world and bounds the history replay's worst case (PRD §12.2, docs/save-format.md).
#[test]
fn a_world_over_the_tile_cap_is_refused() {
    let c = catalog();
    let settings = GameSettings {
        quality: QualitySetting::High,
        tilt_shift: true,
        tilt_shift_chosen: false,
        tilt_shift_strength: 0.6,
        volumes: AudioVolumes {
            master: 0.8,
            music: 0.5,
            sfx: 1.0,
            ambience: 0.7,
            ui: 0.9,
        },
        time_of_day_hour: 12.0,
        time_of_day_auto: false,
        time_of_day_speed: DaySpeed::Off,
    };
    let camera = CameraState {
        focus: [12.5, 0.0, -3.25],
        yaw: 0.75,
        pitch: 0.9,
        distance: 180.0,
    };
    let row_world = |tiles: usize| -> World {
        let mut w = World::new(3);
        for i in 1..=tiles as i32 {
            w.place(&c, Axial::new(i, 0), "meadow", Orientation::new(0, 0))
                .expect("a straight row of meadows always fits");
        }
        w
    };
    // One tile over the cap refuses with the count. The start meadow is a tile too.
    let w = row_world(MAX_SAVE_TILES);
    assert_eq!(w.tiles().len(), MAX_SAVE_TILES + 1);
    let bytes = SaveData {
        world: w,
        unlocks: BTreeSet::new(),
        camera,
        settings,
    }
    .encode();
    assert_eq!(
        SaveData::decode(&bytes, &c),
        Err(SaveError::InvalidWorld(WorldIssue::TooManyTiles(
            MAX_SAVE_TILES + 1
        ))),
    );
    // At the cap the file is a large but ordinary world: it loads.
    let mut w = row_world(MAX_SAVE_TILES - 1);
    w.bulldoze(&c, Axial::new(MAX_SAVE_TILES as i32 - 1, 0))
        .expect("the last meadow bulldozes");
    let bytes = SaveData {
        world: w,
        unlocks: BTreeSet::new(),
        camera,
        settings,
    }
    .encode();
    SaveData::decode(&bytes, &c).expect("a world at the cap loads");
}

/// The save in `v4-night.hexworld`: the v3 replaced world with the clock at midnight, Auto on and
/// the 5 minute day.
fn night_v4(c: &TileCatalog) -> SaveData {
    let mut save = replaced_v3(c);
    save.settings.time_of_day_hour = 0.0;
    save.settings.time_of_day_auto = true;
    save.settings.time_of_day_speed = DaySpeed::Min5;
    save
}

#[test]
fn v4_save_round_trips_time_of_day() {
    let c = catalog();
    let bytes = std::fs::read(fixture_dir().join("v4-night.hexworld")).unwrap();
    let save = SaveData::decode(&bytes, &c).unwrap();
    let s = save.settings;
    assert_eq!(s.time_of_day_hour, 0.0);
    assert!(s.time_of_day_auto);
    assert_eq!(s.time_of_day_speed, DaySpeed::Min5);
    assert_eq!(save.encode(), bytes, "v4 re-encodes byte for byte");
    if SAVE_FORMAT_VERSION == 4 {
        assert_eq!(save, night_v4(&c));
    }
}

#[test]
fn v3_save_loads_at_noon_with_auto_off() {
    let c = catalog();
    let mut seen = 0;
    for (path, version) in &fixtures() {
        if *version >= 4 {
            continue;
        }
        let bytes = std::fs::read(path).unwrap();
        let s = SaveData::decode(&bytes, &c).unwrap().settings;
        assert_eq!(s.time_of_day_hour, 12.0, "{}", path.display());
        assert!(!s.time_of_day_auto, "{}", path.display());
        assert_eq!(s.time_of_day_speed, DaySpeed::Off, "{}", path.display());
        seen += 1;
    }
    assert!(seen >= 5, "every pre-v4 fixture was checked, saw {seen}");
}

#[test]
#[ignore = "writes the v4 night fixture once; fixtures are frozen"]
fn write_v4_night_fixture() {
    let path = fixture_dir().join("v4-night.hexworld");
    assert!(
        !path.exists(),
        "{} exists and is frozen; add a new version instead",
        path.display()
    );
    assert_eq!(SAVE_FORMAT_VERSION, 4, "this writer only produces v4");
    std::fs::write(&path, night_v4(&catalog()).encode()).unwrap();
}

#[test]
#[ignore = "writes the v3 waterfall fixture once; fixtures are frozen"]
fn write_v3_waterfall_fixture() {
    let path = fixture_dir().join("v3-waterfall.hexworld");
    assert!(
        !path.exists(),
        "{} exists and is frozen; add a new version instead",
        path.display()
    );
    assert_eq!(SAVE_FORMAT_VERSION, 3, "this writer only produces v3");
    std::fs::write(&path, waterfall_v3(&catalog()).encode()).unwrap();
}

#[test]
#[ignore = "writes the v3 massif fixture once; fixtures are frozen"]
fn write_v3_massif_fixture() {
    let path = fixture_dir().join("v3-massif.hexworld");
    assert!(
        !path.exists(),
        "{} exists and is frozen; add a new version instead",
        path.display()
    );
    assert_eq!(SAVE_FORMAT_VERSION, 3, "this writer only produces v3");
    std::fs::write(&path, massif_v3(&catalog()).encode()).unwrap();
}

#[test]
#[ignore = "writes the v3 fixture once; fixtures are frozen"]
fn write_v3_fixture() {
    let path = fixture_dir().join("v3-replaced.hexworld");
    assert!(
        !path.exists(),
        "{} exists and is frozen; add a new version instead",
        path.display()
    );
    assert_eq!(SAVE_FORMAT_VERSION, 3, "this writer only produces v3");
    std::fs::write(&path, replaced_v3(&catalog()).encode()).unwrap();
}

#[test]
#[ignore = "writes the v2 fixture once; fixtures are frozen"]
fn write_v2_fixture() {
    let path = fixture_dir().join("v2-tilt-chosen.hexworld");
    assert!(
        !path.exists(),
        "{} exists and is frozen; add a new version instead",
        path.display()
    );
    assert_eq!(SAVE_FORMAT_VERSION, 2, "this writer only produces v2");
    std::fs::write(&path, tilt_chosen_v2(&catalog()).encode()).unwrap();
}

#[test]
#[ignore = "writes the v1 fixture once; fixtures are frozen"]
fn write_v1_fixture() {
    let path = fixture_dir().join("v1-small-world.hexworld");
    assert!(
        !path.exists(),
        "{} exists and is frozen; add a new version instead",
        path.display()
    );
    assert_eq!(SAVE_FORMAT_VERSION, 1, "this writer only produces v1");
    std::fs::create_dir_all(fixture_dir()).unwrap();
    std::fs::write(&path, small_world_v1(&catalog()).encode()).unwrap();
}
