//! `--thumbs`: renders the per-rotation tile thumbnails the Legend inventory shows (PRD §5.3).
//!
//! Each tile is drawn alone at the origin through the play scenario's own path: this module only
//! writes [`PlayView`], and `hex_play::play` spawns the tile's kit pieces or placeholders, so the
//! thumbnails follow the game as kit pieces land. Rotations whose world-edge sockets equal an
//! earlier rotation's reuse that image. The run writes raw frames against a key colour plus
//! `plan.json` to [`RAW_DIR`]; `scripts/thumbs/build.py` keys, downsamples and encodes them.
use bevy::app::RunFixedMainLoopSystems;
use bevy::prelude::*;
use bevy::render::view::DebandDither;
use hex_core::{Axial, TileCatalog, TileDef};
use hex_play::debug::DebugOverlays;
use hex_play::play::{
    PlayKit, PlayTile, PlayView,
    packs::{PackRequests, PlayPacks},
    rise::ReducedMotion,
};
use hex_render::{
    AgentsPaused, PostMode, Scenario, TiltMode,
    water::{FIXED_STEP, WaterClock},
};

use crate::{args::Flags, capture, control::ExitRequest, game};

/// `target/shots/thumbs`: `capture` writes `target/shots/<name>.png`.
pub const RAW_DIR: &str = "target/shots/thumbs";
const SHOT_PREFIX: &str = "thumbs";

/// Window size: 4x the 96 px thumbnail (48 CSS px Legend row glyph at 2x), box-filtered down by
/// `build.py`. Post is off (no MSAA or TAA), so the supersample is the anti-aliasing.
pub const RENDER_SIZE: (u32, u32) = (384, 384);

/// Background, keyed to alpha by `build.py`. No terrain or kit material is magenta.
const KEY: Color = Color::srgb(1.0, 0.0, 1.0);

/// Camera: on the play start camera's side (+Z, edge 0 on the right), pitched near top-down, with
/// a narrow field of view so the far and near edges keep nearly the same scale. One pose for every
/// single tile, so their thumbnails share one scale (a footprint tile takes [`camera_for`]'s own
/// framing). The hex fills about 75% of the width, leaving room for scattered spruces near the
/// border, whose crowns rise and overhang the edge by up to 1 m.
const PITCH_DEG: f32 = 58.0;
const FOV_DEG: f32 = 20.0;
const DISTANCE: f32 = 108.0;
const LOOK_AT: Vec3 = Vec3::new(0.0, 5.5, 1.5);
/// A footprint tile's pose: the same pitch and field of view, backed off until the seven cells
/// (87 m across) fill the width as one hex does, and centred on the cells and the peak.
const FOOTPRINT_DISTANCE: f32 = 320.0;
const FOOTPRINT_LOOK_AT: Vec3 = Vec3::new(0.0, 12.0, 10.0);
/// Single tiles whose hero rises past the shared pose's frame (the factory's 25 m stack), with
/// the pose that holds it: the same pitch and field of view, raised and backed off inside LOD0's
/// 150 m band, so the hex draws at about 86% of the shared pose's scale.
const TALL_TILES: &[&str] = &["factory"];
const TALL_DISTANCE: f32 = 125.0;
const TALL_LOOK_AT: Vec3 = Vec3::new(0.0, 7.0, 0.0);

/// Frames before the first stage.
const START_FRAME: u32 = 240;
/// Each tile is shown once before any capture, so pipelines compile and textures load first.
const WARM_FRAMES: u32 = 30;
/// Frames a captured tile is shown before its screenshot is requested.
const SETTLE_FRAMES: u32 = 20;
/// Frames held after the request, so the capture never sees the next tile.
const HOLD_FRAMES: u32 = 3;
/// A tile whose frame came back all black is captured again for [`capture::BLANK_WAIT`] (from its
/// first black frame) before the run stops with exit 1, so `make thumbs` fails before the build
/// step. Stopping at the first expired shot bounds a run on a GPU that never draws to one wait.
const BLANK_WAIT: std::time::Duration = capture::BLANK_WAIT;
/// `Time` elapsed and water time held for every frame of the run, so wind, grass, rotors and
/// water draw the same phase in every capture whatever frame it lands on: the frame a capture
/// lands on depends on pack loading and screenshot readback, which take wall time.
const PINNED_TIME: std::time::Duration = std::time::Duration::from_secs(10);
const PINNED_WATER_T: f32 = 10.0;
/// Test hook: seconds the main thread sleeps after sending `AppExit`, before the exit writes and
/// the fast exit, standing in for a slow or hung exit so the `exit_guard` watchdog can be
/// exercised through `make thumbs`.
const TEARDOWN_DELAY_ENV: &str = "HEXW_THUMBS_TEARDOWN_DELAY_SECS";

/// The thumbnail mode's fixed render settings: the play scenario with no post stack, tilt-shift
/// or FPS counter, the fixed clock, and the supersampled window.
pub fn force_flags(f: &mut Flags) {
    f.scenario = Scenario::Play;
    f.render.post = PostMode::None;
    f.render.tilt = TiltMode::Off;
    f.fps_on = false;
    f.clock_fixed = true;
    f.size = Some(RENDER_SIZE);
    f.shot = None;
    f.script = None;
    f.exit_after_frames = None;
    f.exit_after_secs = None;
    f.screenshot_after_secs = None;
    // Thumbnails are committed assets: the tier stays High unless a `--tier` key names one.
    f.tier_explicit = true;
}

/// For each rotation 0..6, the lowest rotation of the same orientation (equal world-edge sockets,
/// a whole number of look periods apart, `TileDef::same_orientation`): the image it uses.
pub fn canonical_rotations(def: &TileDef) -> [u8; 6] {
    std::array::from_fn(|k| {
        let k = k as u8;
        (0..k).find(|&j| def.same_orientation(j, k)).unwrap_or(k)
    })
}

/// File stem of the image for `tile` at canonical rotation `k`.
pub fn stem(tile: &str, k: u8) -> String {
    format!("{tile}-r{k}")
}

/// `plan.json`: the catalog's tiles in order, each with its six canonical rotations, and a
/// footprint or tall tile with the `camera` look-at and distance that override the shared pose.
pub fn plan_json(catalog: &TileCatalog) -> serde_json::Value {
    let tiles: Vec<serde_json::Value> = catalog
        .tiles()
        .iter()
        .map(|t| {
            let mut entry = serde_json::json!({ "id": t.id, "rotations": canonical_rotations(t) });
            let (look_at, distance) = camera_for(t);
            if (look_at, distance) != (LOOK_AT, DISTANCE) {
                entry["camera"] = serde_json::json!({
                    "distance_m": distance,
                    "look_at": [look_at.x, look_at.y, look_at.z],
                });
            }
            entry
        })
        .collect();
    serde_json::json!({
        "render_size": [RENDER_SIZE.0, RENDER_SIZE.1],
        "camera": {
            "pitch_deg": PITCH_DEG,
            "fov_deg": FOV_DEG,
            "distance_m": DISTANCE,
            "look_at": [LOOK_AT.x, LOOK_AT.y, LOOK_AT.z],
        },
        "tiles": tiles,
    })
}

/// The thumbnail camera's (look-at point, distance) for `def`: the shared single-tile pose, the
/// footprint pose for a mega tile, or the tall pose for a [`TALL_TILES`] tile.
pub fn camera_for(def: &TileDef) -> (Vec3, f32) {
    if def.is_mega() {
        (FOOTPRINT_LOOK_AT, FOOTPRINT_DISTANCE)
    } else if TALL_TILES.contains(&def.id.as_str()) {
        (TALL_LOOK_AT, TALL_DISTANCE)
    } else {
        (LOOK_AT, DISTANCE)
    }
}

/// The LOD a stage of `def` pins every LOD-tagged part to (`DebugOverlays::force_lod`): LOD0 for a
/// footprint tile, whose backed-off pose falls in the LOD1 distance band while single tiles draw
/// LOD0 at theirs; `None` (the distance bands) for every single tile.
pub fn force_lod_for(def: &TileDef) -> Option<u8> {
    def.is_mega().then_some(0)
}

pub fn camera_transform(look_at: Vec3, distance: f32) -> Transform {
    let pitch = PITCH_DEG.to_radians();
    let eye = look_at + Vec3::new(0.0, pitch.sin(), pitch.cos()) * distance;
    Transform::from_translation(eye).looking_at(look_at, Vec3::Y)
}

struct Stage {
    tile: String,
    rotation: u8,
    /// [`camera_for`] the tile.
    camera: (Vec3, f32),
    /// [`force_lod_for`] the tile.
    force_lod: Option<u8>,
    /// Capture name, or `None` for a warm-up stage.
    shot: Option<String>,
}

#[derive(Resource)]
struct ThumbRun {
    stages: Vec<Stage>,
    frame: u32,
    stage: usize,
    stage_frame: u32,
    blank: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// When the current shot first came back black, and how many black frames since.
    blank_since: Option<std::time::Instant>,
    blanks: u32,
    /// The pending capture stores a black frame: [`BLANK_WAIT`] ran out.
    keep_black: bool,
}

/// A capture keeps a black frame only once the shot has been black for [`BLANK_WAIT`].
fn keep_black(blank_since: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    blank_since.is_some_and(|t| now.duration_since(t) >= BLANK_WAIT)
}

impl ThumbRun {
    fn new(catalog: &TileCatalog) -> Self {
        let warm = catalog.tiles().iter().map(|t| Stage {
            tile: t.id.clone(),
            rotation: 0,
            camera: camera_for(t),
            force_lod: force_lod_for(t),
            shot: None,
        });
        let shots = catalog.tiles().iter().flat_map(|t| {
            let canon = canonical_rotations(t);
            (0..6u8)
                .filter(move |&k| canon[k as usize] == k)
                .map(move |k| Stage {
                    tile: t.id.clone(),
                    rotation: k,
                    camera: camera_for(t),
                    force_lod: force_lod_for(t),
                    shot: Some(format!("{SHOT_PREFIX}/{}", stem(&t.id, k))),
                })
        });
        Self {
            stages: warm.chain(shots).collect(),
            frame: 0,
            stage: 0,
            stage_frame: 0,
            blank: Default::default(),
            blank_since: None,
            blanks: 0,
            keep_black: false,
        }
    }

    /// The current stage's camera pose and forced LOD; past the last stage, the single-tile pose
    /// and the distance bands.
    fn current(&self) -> ((Vec3, f32), Option<u8>) {
        self.stages
            .get(self.stage)
            .map_or(((LOOK_AT, DISTANCE), None), |s| (s.camera, s.force_lod))
    }
}

pub struct ThumbsPlugin;

impl Plugin for ThumbsPlugin {
    fn build(&self, app: &mut App) {
        let catalog =
            TileCatalog::builtin().expect("the embedded catalog is validated by hex-core");
        let plan = serde_json::to_string_pretty(&plan_json(&catalog)).expect("plan serializes");
        let prepared = std::fs::remove_dir_all(RAW_DIR)
            .or_else(|e| match e.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(e),
            })
            .and_then(|_| std::fs::create_dir_all(RAW_DIR))
            .and_then(|_| std::fs::write(format!("{RAW_DIR}/plan.json"), plan + "\n"));
        if let Err(e) = prepared {
            eprintln!("hex-world: cannot prepare {RAW_DIR}: {e}");
            std::process::exit(2);
        }
        // Thumbnails show tiles at rest: under reduced motion a rise is an instant cut, so no
        // capture lands mid-rise (dust, a column still climbing past the frame edge).
        app.insert_resource(ClearColor(KEY))
            .insert_resource(ReducedMotion(true))
            // The farm herd walks on the fixed tick, which runs every frame; a paused herd stands
            // at its slots, so a farm thumbnail does not depend on which frame captured it.
            .insert_resource(AgentsPaused(true))
            .insert_resource(hex_play::play::NoBufferStops)
            .insert_resource(hex_play::play::NoBoundaries)
            .insert_resource(hex_play::play::NoFalls)
            .insert_resource(hex_play::volcano::NoEruptions)
            .insert_resource(hex_play::boats::NoBoats)
            .insert_resource(hex_play::tier::NoSeasonWarm)
            .insert_resource(ThumbRun::new(&catalog))
            .insert_resource(PackRequests {
                all: true,
                ..default()
            })
            .add_systems(
                RunFixedMainLoop,
                pin_clocks.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
            )
            .add_systems(
                Update,
                (
                    stage_scene,
                    drive.after(game::sync_view).before(hex_play::play::sync),
                ),
            );
    }
}

/// `Time` held at [`PINNED_TIME`] with this frame's delta, after the fixed loop (which writes
/// `Time` from `Time<Virtual>`), so `Update`, the render world's `globals.time` and everything
/// after see it. `WaterClock` is set one step short of [`PINNED_WATER_T`], so `water::tick`
/// lands on it this frame.
fn pin_clocks(mut time: ResMut<Time>, clock: Option<ResMut<WaterClock>>) {
    let step = time.delta();
    let mut pinned = Time::<()>::default();
    pinned.advance_by(PINNED_TIME.saturating_sub(step));
    pinned.advance_by(step);
    *time = pinned;
    if let Some(mut clock) = clock {
        let step = if clock.fixed {
            FIXED_STEP
        } else {
            step.as_secs_f32()
        };
        clock.t = PINNED_WATER_T - step;
    }
}

/// Holds the current stage's thumbnail camera and forced LOD and the key clear colour, and hides
/// the GPU flock, every frame.
fn stage_scene(
    mut commands: Commands,
    run: Res<ThumbRun>,
    mut debug: ResMut<DebugOverlays>,
    mut clear: ResMut<ClearColor>,
    mut cameras: Query<
        (
            Entity,
            &mut Transform,
            &mut Projection,
            Option<&mut DebandDither>,
        ),
        With<Camera3d>,
    >,
    mut named: Query<(&Name, &mut Visibility)>,
) {
    let ((look_at, distance), force_lod) = run.current();
    // Written only on a change: `debug`'s systems re-range every LOD part when it changes.
    if debug.force_lod != force_lod {
        debug.force_lod = force_lod;
    }
    for (e, mut t, mut p, dither) in &mut cameras {
        *t = camera_transform(look_at, distance);
        if let Projection::Perspective(persp) = p.as_mut() {
            persp.fov = FOV_DEG.to_radians();
        }
        // Dither noise would leak into the keyed background.
        match dither {
            Some(mut d) if *d != DebandDither::Disabled => *d = DebandDither::Disabled,
            Some(_) => {}
            None => {
                commands.entity(e).insert(DebandDither::Disabled);
            }
        }
    }
    // Every scene build sets the grade's backdrop as the clear colour.
    if clear.0 != KEY {
        clear.0 = KEY;
    }
    for (name, mut vis) in &mut named {
        if name.as_str() == "boids" && *vis != Visibility::Hidden {
            *vis = Visibility::Hidden;
        }
    }
}

/// Steps through the stages: one tile alone at the origin, then its screenshot.
fn drive(
    mut commands: Commands,
    mut run: ResMut<ThumbRun>,
    (kit, packs): (Option<Res<PlayKit>>, Option<Res<PlayPacks>>),
    mut view: ResMut<PlayView>,
    (mut exit, mut app_exit): (ResMut<ExitRequest>, MessageWriter<AppExit>),
) {
    run.frame += 1;
    // Every pack, not just core: the thumbnails show each tile's kit look. No packs resource with a
    // ready kit means the manifest failed to parse and every tile is a placeholder anyway.
    let ready =
        matches!(kit.as_deref(), Some(PlayKit::Ready(_))) && packs.is_none_or(|p| p.all_ready());
    if run.frame < START_FRAME || !ready || exit.0 {
        return;
    }
    let ThumbRun {
        stages,
        stage,
        stage_frame,
        blank,
        blank_since,
        blanks,
        keep_black: keep,
        ..
    } = &mut *run;
    let Some(s) = stages.get(*stage) else {
        info!(
            "thumbs: {} images in {RAW_DIR}",
            stages.iter().filter(|s| s.shot.is_some()).count()
        );
        // The last capture is encoded (a shot stage waits for it), so exit this frame rather than
        // through `exit_when_idle`, which is unordered against this system.
        // Every capture recorded its image with `exit_guard`, whose watchdog checks them all.
        // Armed here, not by `exit_guard`'s systems, so the test delay below runs under it.
        exit.0 = true;
        app_exit.write(AppExit::Success);
        crate::exit_guard::arm();
        if let Some(secs) = std::env::var(TEARDOWN_DELAY_ENV)
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            warn!("thumbs: {TEARDOWN_DELAY_ENV}={secs}: holding teardown for {secs} s");
            std::thread::sleep(std::time::Duration::from_secs(secs));
        }
        return;
    };
    let want = PlayView {
        tiles: vec![PlayTile {
            cell: Axial::ORIGIN,
            tile: s.tile.clone(),
            rotation: s.rotation,
            level: 0,
        }],
        ..default()
    };
    if *view != want {
        *view = want;
    }
    *stage_frame += 1;
    let last = match &s.shot {
        None => WARM_FRAMES,
        Some(name) => {
            if *stage_frame == SETTLE_FRAMES {
                blank.store(false, std::sync::atomic::Ordering::SeqCst);
                *keep = keep_black(*blank_since, std::time::Instant::now());
                capture::request_unless_blank(&mut commands, name, blank.clone(), *keep);
            }
            SETTLE_FRAMES + HOLD_FRAMES
        }
    };
    // A shot stage moves on only once its capture is encoded, so a blank frame can be retaken.
    if *stage_frame >= last && (s.shot.is_none() || capture::pending() == 0) {
        if s.shot.is_some() && blank.swap(false, std::sync::atomic::Ordering::SeqCst) && !*keep {
            blank_since.get_or_insert_with(std::time::Instant::now);
            *blanks += 1;
            *stage_frame = 0;
            return;
        }
        if let (Some(t), Some(name)) = (blank_since.take(), &s.shot) {
            let waited = t.elapsed().as_secs_f32();
            if *keep {
                error!("thumbs: {name} still black after {waited:.1} s ({blanks} blank frames)");
                std::process::exit(1);
            } else {
                info!(
                    "thumbs: {name} rendered after {waited:.1} s waiting through {blanks} blank frame(s)"
                );
            }
        }
        *blanks = 0;
        *keep = false;
        *stage += 1;
        *stage_frame = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> TileCatalog {
        TileCatalog::builtin().unwrap()
    }

    /// Every frame sees the same elapsed time and water time, with the frame's own delta, so a
    /// capture's animation phase does not depend on which frame it lands on.
    #[test]
    fn clocks_hold_one_phase_every_frame() {
        let step = std::time::Duration::from_nanos(16_666_667);
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(step))
            .insert_resource(WaterClock::default())
            .add_systems(
                RunFixedMainLoop,
                pin_clocks.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
            );
        for _ in 0..5 {
            app.update();
            let time = app.world().resource::<Time>();
            assert_eq!(time.elapsed(), PINNED_TIME);
            assert!(time.delta() <= step);
            let water = app.world().resource::<WaterClock>().t + time.delta_secs();
            assert!((water - PINNED_WATER_T).abs() < 1e-5, "{water}");
        }
    }

    #[test]
    fn a_black_frame_is_kept_only_after_the_wait() {
        let now = std::time::Instant::now();
        assert!(
            !keep_black(None, now),
            "the first capture never keeps black"
        );
        assert!(!keep_black(Some(now), now));
        assert!(!keep_black(Some(now), now + BLANK_WAIT / 2));
        assert!(keep_black(Some(now), now + BLANK_WAIT));
    }

    #[test]
    fn only_a_fully_black_frame_counts_as_blank() {
        assert!(capture::all_black(&[0, 0, 0, 255, 0, 0, 0, 255]));
        assert!(!capture::all_black(&[0, 0, 0, 255, 0, 1, 0, 255]));
        assert!(!capture::all_black(&[]));
    }

    #[test]
    fn distinct_rotations_follow_the_orientation() {
        let c = catalog();
        let distinct = |id: &str| {
            let canon = canonical_rotations(c.get(id).unwrap());
            (0..6u8).filter(|&k| canon[k as usize] == k).count()
        };
        let want = [
            ("meadow", 1),
            ("forest", 1),
            ("oak", 6),
            ("windmill", 6),
            ("farm", 6),
            ("wheat_field", 3),
            ("house_cluster", 6),
            ("bakery", 6),
            ("road_straight", 3),
            ("road_bend_120", 6),
            ("road_bend_60", 6),
            ("road_junction", 2),
            ("factory", 6),
            ("town_street", 6),
            ("town_crossing", 6),
            ("town_junction", 6),
            ("town_bend_120", 6),
            ("town_bend_60", 6),
            ("hillside_000001", 6),
            ("hillside_000011", 6),
            ("hillside_000101", 6),
            ("hillside_000111", 6),
            ("hillside_001001", 3),
            ("hillside_001011", 6),
            ("hillside_001101", 6),
            ("hillside_001111", 6),
            ("hillside_010101", 2),
            ("hillside_010111", 6),
            ("hillside_011011", 3),
            ("hillside_011111", 6),
            ("massif_granite", 6),
            ("hill_meadow", 6),
            ("peak_granite", 6),
            ("crater", 6),
            ("mountain", 6),
            ("volcano", 6),
            ("crater_pool", 6),
            ("desert", 6),
            ("tundra", 6),
            ("swamp", 6),
            ("swamp_pool", 6),
            ("road_ramp", 6),
            ("road_tunnel_portal", 6),
            ("rail_tunnel_portal", 6),
            ("rail_viaduct_l1", 3),
            ("rail_viaduct_l2", 3),
            ("rail_viaduct_l3", 3),
            ("rail_straight", 3),
            ("rail_bend_60", 6),
            ("rail_bend_120", 6),
            ("rail_junction", 6),
            ("rail_road_crossing", 3),
            ("rail_station", 6),
            ("river_straight", 3),
            ("river_bend", 6),
            ("river_bend_60", 6),
            ("river_road_bridge", 3),
            ("river_rail_bridge", 3),
            ("river_spring", 6),
            ("river_fork", 2),
            ("beach", 6),
            ("beach_outer", 6),
            ("beach_inner", 6),
            ("lighthouse", 6),
            ("harbor", 6),
            ("river_mouth", 6),
            ("river_mouth_l", 6),
            ("ocean", 1),
        ];
        for (id, n) in want {
            assert_eq!(distinct(id), n, "{id}");
        }
        assert_eq!(ThumbRun::new(&c).stages.len(), 68 + 345);
    }

    #[test]
    fn a_shared_image_means_one_orientation() {
        for t in catalog().tiles() {
            let canon = canonical_rotations(t);
            for k in 0..6u8 {
                let c = canon[k as usize];
                assert!(c <= k);
                assert!(t.same_orientation(c, k), "{} r{k}", t.id);
                assert!(
                    (0..6u8).all(|w| t.edge(w, c) == t.edge(w, k)),
                    "{} r{k}: equal world-edge sockets",
                    t.id
                );
            }
        }
        let c = catalog();
        let straight = canonical_rotations(c.get("road_straight").unwrap());
        assert_eq!(straight, [0, 1, 2, 0, 1, 2]);
        let wheat = canonical_rotations(c.get("wheat_field").unwrap());
        assert_eq!(
            wheat,
            [0, 1, 2, 0, 1, 2],
            "rows at 0, 60 and 120 degrees (owner D5)"
        );
    }

    /// Normalised device coordinates of `p` seen by the thumbnail camera at (`look_at`, `distance`)
    /// in the square render: inside the frame where both lie in -1..1.
    fn ndc(look_at: Vec3, distance: f32, p: Vec3) -> Vec2 {
        use bevy::camera::CameraProjection;
        let view = camera_transform(look_at, distance).to_matrix().inverse();
        let clip = PerspectiveProjection {
            fov: FOV_DEG.to_radians(),
            aspect_ratio: RENDER_SIZE.0 as f32 / RENDER_SIZE.1 as f32,
            ..default()
        }
        .get_clip_from_view()
            * view
            * p.extend(1.0);
        clip.truncate().truncate() / clip.w
    }

    /// The top corners of every member of a footprint at the origin, and its peak (`peak` m) over
    /// its centre.
    fn footprint_frame_points(peak: f32) -> Vec<Vec3> {
        let mut pts: Vec<Vec3> = hex_core::footprint::members(Axial::ORIGIN)
            .iter()
            .flat_map(|c| {
                let [x, z] = c.to_world(hex_core::HEX_RADIUS);
                (0..6).map(move |i| {
                    let a = (30.0 + 60.0 * i as f32).to_radians();
                    Vec3::new(x, 0.0, z) + Vec3::new(a.cos(), 0.0, a.sin()) * hex_core::HEX_RADIUS
                })
            })
            .collect();
        pts.push(Vec3::Y * peak);
        pts
    }

    /// Every single tile keeps the one shared pose, so its thumbnail and plan entry stay
    /// byte-identical; the massif's pose holds all seven members and the peak inside the render,
    /// filling about as much of it as one hex fills its own.
    #[test]
    fn single_tile_camera_is_unchanged() {
        let c = catalog();
        assert_eq!(camera_for(c.get("meadow").unwrap()), (LOOK_AT, DISTANCE));
        for t in c
            .tiles()
            .iter()
            .filter(|t| !t.is_mega() && !TALL_TILES.contains(&t.id.as_str()))
        {
            assert_eq!(camera_for(t), (LOOK_AT, DISTANCE), "{}", t.id);
        }
        for (id, peak) in hex_play::play::MEGA_PEAKS {
            let mega = c.get(id).unwrap();
            assert!(mega.is_mega());
            let (look_at, distance) = camera_for(mega);
            let pts = footprint_frame_points(*peak);
            assert_eq!(pts.len(), 7 * 6 + 1);
            let mut widest = 0.0f32;
            for p in pts {
                let n = ndc(look_at, distance, p);
                assert!(
                    n.x.abs() <= 0.9 && n.y.abs() <= 0.9,
                    "{id}: {p} lands at {n}"
                );
                widest = widest.max(n.x.abs());
            }
            assert!(
                widest >= 0.6,
                "{id}: the footprint fills {widest} of the half-width"
            );
        }
    }

    /// A [`TALL_TILES`] tile's hero parts (the walker's convex blocks, tops included) land inside
    /// the render at each rotation under the tall pose, which keeps the hex at about 86% of the
    /// shared pose's width and stays inside LOD0's band. `make thumbs` keeps the pixel check
    /// (`scripts/thumbs/build.py` fails a tile that touches the frame edge).
    #[test]
    fn tall_tile_heroes_fit_the_tall_pose() {
        let c = catalog();
        let pieces = hex_core::piece::PieceTable::builtin();
        let hex_width = |look_at: Vec3, distance: f32| {
            (0..6)
                .map(|i| {
                    let a = (30.0 + 60.0 * i as f32).to_radians();
                    let p = Vec3::new(a.cos(), 0.0, a.sin()) * hex_core::HEX_RADIUS;
                    ndc(look_at, distance, p).x.abs()
                })
                .fold(0.0f32, f32::max)
        };
        for id in TALL_TILES {
            let t = c.get(id).unwrap();
            assert_eq!(camera_for(t), (TALL_LOOK_AT, TALL_DISTANCE));
            let mut checked = 0;
            for hero in &t.props.hero {
                let Some(parts) = pieces
                    .get(hero.piece.as_str())
                    .and_then(|p| p.declared_parts.as_ref())
                else {
                    continue;
                };
                let (s, co) = hero.yaw_deg.to_radians().sin_cos();
                for [x0, x1, z0, z1, top] in parts {
                    for (px, pz) in [(*x0, *z0), (*x0, *z1), (*x1, *z0), (*x1, *z1)] {
                        let x = hero.at[0] + px * co - pz * s;
                        let z = hero.at[1] + px * s + pz * co;
                        for k in 0..6 {
                            let (rs, rc) = (60.0 * k as f32).to_radians().sin_cos();
                            let p = Vec3::new(x * rc - z * rs, hero.y + top, x * rs + z * rc);
                            let n = ndc(TALL_LOOK_AT, TALL_DISTANCE, p);
                            assert!(
                                n.x.abs() <= 0.95 && n.y.abs() <= 0.95,
                                "{id} r{k}: {} at {p} lands at {n}",
                                hero.piece.as_str()
                            );
                            checked += 1;
                        }
                    }
                }
            }
            assert!(checked > 0, "{id} has no declared parts to frame");
        }
        let shared = hex_width(LOOK_AT, DISTANCE);
        let tall = hex_width(TALL_LOOK_AT, TALL_DISTANCE);
        const { assert!(TALL_DISTANCE < 145.0, "inside LOD0's band") };
        // The stack needs the frame's height, so the hex draws at about 86% of the shared scale.
        assert!(tall >= 0.85 * shared, "tall pose fills {tall} of {shared}");
    }

    /// Spec 2026-11-13 D14: the single-tile landforms keep the shared pose, and each summit
    /// (anywhere within 2 m of the centre, so any rotation) lands inside the render, below the far
    /// corner's height in the frame.
    #[test]
    fn landform_summits_fit_the_shared_pose() {
        let far = (0..6)
            .map(|i| {
                let a = (30.0 + 60.0 * i as f32).to_radians();
                ndc(
                    LOOK_AT,
                    DISTANCE,
                    Vec3::new(a.cos(), 0.0, a.sin()) * hex_core::HEX_RADIUS,
                )
                .y
            })
            .fold(f32::MIN, f32::max);
        for (id, h) in hex_play::play::LANDFORM_TOPS {
            for i in 0..12 {
                let a = (30.0 * i as f32).to_radians();
                let p = Vec3::new(2.0 * a.cos(), *h, 2.0 * a.sin());
                let n = ndc(LOOK_AT, DISTANCE, p);
                assert!(
                    n.x.abs() <= 0.9 && n.y.abs() <= 0.9,
                    "{id}: {p} lands at {n}"
                );
                assert!(
                    n.y < far,
                    "{id}: summit at {} over the far corner's {far}",
                    n.y
                );
            }
        }
    }

    /// Every stage of a footprint tile, warm-up included, pins LOD0; every single tile's stage
    /// keeps the distance bands, and so does the run once its stages are done.
    #[test]
    fn only_footprint_stages_force_lod0() {
        let c = catalog();
        let mut run = ThumbRun::new(&c);
        let mut forced = 0;
        for i in 0..run.stages.len() {
            run.stage = i;
            let def = c.get(&run.stages[i].tile).unwrap();
            let (camera, force_lod) = run.current();
            assert_eq!(
                force_lod,
                def.is_mega().then_some(0),
                "{} stage {i}",
                def.id
            );
            assert_eq!(camera, camera_for(def));
            forced += usize::from(force_lod.is_some());
        }
        assert_eq!(
            forced,
            3 * (1 + 6),
            "each footprint tile's warm-up and its six rotations"
        );
        run.stage = run.stages.len();
        assert_eq!(run.current(), ((LOOK_AT, DISTANCE), None));
    }

    /// Only a footprint or tall tile's plan entry names its own camera; every other entry is the
    /// id and the rotations alone.
    #[test]
    fn plan_names_a_camera_only_for_footprint_and_tall_tiles() {
        let c = catalog();
        let plan = plan_json(&c);
        for (t, entry) in c.tiles().iter().zip(plan["tiles"].as_array().unwrap()) {
            if t.is_mega() || TALL_TILES.contains(&t.id.as_str()) {
                let (look_at, distance) = camera_for(t);
                assert_eq!(
                    entry["camera"],
                    serde_json::json!({
                        "distance_m": distance,
                        "look_at": [look_at.x, look_at.y, look_at.z],
                    }),
                    "{}",
                    t.id
                );
            } else {
                let want = serde_json::json!({ "id": t.id, "rotations": canonical_rotations(t) });
                assert_eq!(entry, &want, "{}", t.id);
            }
        }
        assert!(c.tiles().iter().any(|t| t.is_mega()));
    }

    #[test]
    fn camera_looks_down_from_the_play_side() {
        let t = camera_transform(LOOK_AT, DISTANCE);
        let fwd = t.forward();
        assert!(fwd.z < 0.0 && fwd.y < 0.0, "{fwd}");
        assert!(((t.translation - LOOK_AT).length() - DISTANCE).abs() < 1e-3);
    }
}
