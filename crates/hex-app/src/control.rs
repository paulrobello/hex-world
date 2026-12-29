//! Agent command model: scripted camera moves, screenshots, scenario switches, state dumps.
use hex_play_state::locked;
use std::collections::VecDeque;
use std::sync::Mutex;

use bevy::prelude::*;
use hex_core::save::QualitySetting;
use hex_core::{Axial, LevelDir, RotateDir};
use hex_play::play::{
    packs::PlayPacks,
    rise::{PlayRises, ReducedMotion},
};
use hex_play::volcano::{EruptRequest, Volcanoes};
use hex_render::{
    ActiveScenario, Grade, Scenario, SceneEntity,
    hooks::{DaySpeed, TimeOfDay},
    precip::{BaseCover, Precipitation, precip_cover},
    setup_scene,
    tilt_shift::{TiltPinned, TiltShiftSettings},
    weather::WeatherFrame,
    wind::Season,
};
use serde::Deserialize;

use crate::actions::{Action, ActionQueue, Tool};
use crate::game::GameState;
use crate::persist::{PersistQueue, SavedSettings};
use crate::photo::{Dof, PhotoExports, PhotoFocus, PhotoPatch, PhotoSession, PhotoSettings};
use crate::ride::RideRequest;
use crate::sim::CarSim;
use crate::walk::{WalkRequest, WalkSession, WalkSpeed};
use crate::{FrameCount, RunFlags, bridge, capture};

/// `rotate` direction: `cw` is R (clockwise viewed from above), `ccw` is Shift+R.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spin {
    Cw,
    Ccw,
}

/// `level` direction: `up` is E, `down` is Q.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelStep {
    Up,
    Down,
}

/// `shape` direction: `next` is T, `prev` is Shift+T.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeStep {
    Next,
    Prev,
}

/// `toggle` target: the B, Tab and P bindings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Toggle {
    Bulldoze,
    Inventory,
    Photo,
}

/// The `debug` command's `force_lod` value: `auto` or the forced LOD level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ForceLod {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "0")]
    L0,
    #[serde(rename = "1")]
    L1,
    #[serde(rename = "2")]
    L2,
}

impl From<ForceLod> for Option<u8> {
    fn from(f: ForceLod) -> Self {
        match f {
            ForceLod::Auto => None,
            ForceLod::L0 => Some(0),
            ForceLod::L1 => Some(1),
            ForceLod::L2 => Some(2),
        }
    }
}

/// The `drive` command's exits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriveExit {
    Left,
    Straight,
    Right,
}

impl From<DriveExit> for hex_sim::Exit {
    fn from(e: DriveExit) -> Self {
        match e {
            DriveExit::Left => Self::Left,
            DriveExit::Straight => Self::Straight,
            DriveExit::Right => Self::Right,
        }
    }
}

/// The bridge command set: one `{"cmd": ...}` JSON object per variant, shared by `--script` files,
/// `hexWorld.cmd` and the `hex_world_*` wasm exports. A contract test checks it against
/// `web/ui/src/bridge-schema.json`, so a variant or field change needs `make ui-schema` and the
/// matching `web/ui/src/bridge.ts` update before `make checkall` passes again. The reference table is
/// `docs/agent-operability.md`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    Camera {
        pos: [f32; 3],
        look_at: [f32; 3],
    },
    Screenshot {
        name: String,
    },
    Wait {
        frames: u32,
    },
    Scenario {
        name: Scenario,
    },
    /// Runtime tilt-shift toggle and strength (the `T` key and the strength slider's script form).
    Tilt {
        on: Option<bool>,
        strength: Option<f32>,
    },
    DumpState {
        name: String,
    },
    /// Quality tier at runtime (`auto`, `low`, `medium`, `high`, `ultra`): rebuilds the scene at the
    /// new tier with the camera kept (`hex_play::tier`); `auto` returns to the detected tier. The
    /// choice is the save's quality from then on. The Settings sheet sends this.
    SetTier {
        tier: QualitySetting,
    },
    /// Look preset at runtime (`aces`, `tony`, `rich-1`, `rich-2`, `rich-3`; `hex_render::grade`):
    /// the cameras' tone mapper, exposure and grading and the backdrop switch with no rebuild. The
    /// Settings sheet sends this; the overlay keeps the choice per viewer, not in the world save.
    SetGrade {
        grade: Grade,
    },
    /// Grass density at runtime as a share of the Normal density (0 off, 1 Normal, 1.5 the most;
    /// clamped, rounded to whole percent; `hex_play::play::grass`): each tile's blade mesh swaps
    /// from its seeded set with no scene rebuild. The Settings sheet's slider sends this; the
    /// overlay keeps the choice per viewer, not in the world save.
    SetGrass {
        density: f32,
    },
    /// Grass draw distance at runtime as a multiplier on the Near tuning (1 Near, 1.5 Medium, 2 Far,
    /// 3 Very far; clamped to 1..=3, rounded to hundredths; `hex_play::play::grass::Distances`):
    /// the shader's thinning and fade move at once, tiles newly in reach build their groups under
    /// the per-frame build budget and tiles past the drop radius drop theirs. The Settings sheet's
    /// Grass distance slider sends this; the overlay keeps the choice per viewer.
    SetGrassDistance {
        scale: f32,
    },
    /// Reduced motion (`prefers-reduced-motion` or the Settings override, sent by the overlay):
    /// the staged rise and every affordance transition become instant cuts, with no breathing,
    /// dust or camera shake.
    SetReducedMotion {
        on: bool,
    },
    /// Test hook (scripts and e2e; the HUD never sends it): holds the world's car cap at `cap` in
    /// place of the quality tier's, so a run can drop the cap below the cars on the map and watch
    /// the newest fade out (PRD §7.2); `null` hands the cap back to the tier.
    SetCarCap {
        cap: Option<usize>,
    },
    /// Frame rate cap (owner A29; `crate::frame_cap`): `null` or 0 is Off, else 30, 60 or 120 fps;
    /// any other value is skipped. The Settings sheet sends this; the overlay keeps the choice per
    /// viewer, not in the world save.
    SetFrameCap {
        fps: Option<u32>,
    },
    /// The world clock (`hex_render::hooks::TimeOfDay`): any field may be omitted. `hour` wraps
    /// into 0..24 and a non-finite hour is refused; `auto` runs the clock at `speed` (`off`,
    /// `min1`, `min5` or `min20` real minutes per day). The photo panel sends this, and the world
    /// save keeps all three.
    SetTimeOfDay {
        hour: Option<f32>,
        auto: Option<bool>,
        speed: Option<DaySpeed>,
    },
    /// Test hook for repeatable captures (scripts and e2e; the HUD never sends it): the cloud
    /// field's `cover` (0 clear, 1 solid; clamped into 0..1), the `offset` it is carried by (world
    /// xz, m) and the `wind` that carries it (m/s). Every field is optional and a non-finite value
    /// is skipped with a warning. It is not saved. The weather state is updated after the cloud
    /// and clock advance and before the lighting systems read it (`app_plugins::in_commands_slot`).
    /// Small changes to key lux and receiver uniforms are subject to their update thresholds.
    ///
    /// Precipitation (P5; `hex_render::precip::Precipitation`): `rain`, `snow`, `fog` and `storm`
    /// are intensities clamped into 0..1, and `lightning` switches the storm's flashes (on by
    /// default; always off under reduced motion). `storm` also raises the cover to
    /// `hex_render::precip::storm_cover` in the same write, as rain and snow raise a minimum cover;
    /// once every intensity is 0 again the cover the weather raised the sky from comes back
    /// (`hex_render::precip::BaseCover`). A `cover` in the same command becomes that base.
    /// `wetness` and `snow_lying` set the accumulated surface directly (0..1:
    /// `SurfaceWeather::wetness` and the fallen snow on top of the season's), so evidence never
    /// depends on how long it rained. (`snow_lying`, not `snow_cover`: that name is the season's
    /// review dial, `set_season_look`.)
    SetWeather {
        cover: Option<f32>,
        offset: Option<[f32; 2]>,
        wind: Option<[f32; 2]>,
        rain: Option<f32>,
        snow: Option<f32>,
        fog: Option<f32>,
        storm: Option<f32>,
        wetness: Option<f32>,
        snow_lying: Option<f32>,
        lightning: Option<bool>,
    },
    /// The season the wind follows (`hex_render::wind::Season`: `spring`, `summer`, `autumn` or
    /// `winter`; a name outside these fails the script at parse time). The wind's strength, gust
    /// frequency and direction ease to the season's and the cloud cover's over a few seconds of game
    /// time. Every field is optional. `season` switches at once, or over
    /// `hex_render::season::TURN_SECS` with `turn` (the HUD's picks); `auto` lets the seasons change
    /// on their own, each lasting `length` (`min2`, `min5` or `min20` of play), always turning. A
    /// pick, and switching `auto` on, start the season's time again. Session state like the weather:
    /// not saved.
    SetSeason {
        season: Option<Season>,
        turn: Option<bool>,
        auto: Option<bool>,
        length: Option<hex_render::season::SeasonLength>,
    },
    /// The season's review dials (`hex_render::season::SeasonLook`; owner Q6): `snow_cover`, the
    /// snow winter lays (0..1, default 0.85), `grass_press`, the share of a blade full snow buries
    /// (0..1, default 0.8), and `tint`, the season tint's strength (0..2, default 1). Every field is
    /// optional; a value is clamped into its range and a non-finite one is skipped. Uniforms only,
    /// so no pipeline compiles. Separate from the season and not saved; the HUD does not send it.
    SetSeasonLook {
        snow_cover: Option<f32>,
        grass_press: Option<f32>,
        tint: Option<f32>,
    },
    /// Makes a volcano erupt now (`hex_play::volcano`): the one whose footprint covers `(q, r)`, or
    /// every volcano when the cell is omitted. `at` starts it that many seconds in (default 0; past
    /// the end it is at rest) without the cues before it, and `hold` stays at that second until the
    /// next `erupt`, so a capture replays. Its next own eruption is a full interval later. Refused
    /// with a warning where no volcano stands risen.
    Erupt {
        q: Option<i32>,
        r: Option<i32>,
        at: Option<f32>,
        hold: Option<bool>,
    },
    Exit,
    // Play-scenario commands: each enqueues the same `Action` its key or mouse binding does.
    SelectTile {
        id: String,
    },
    /// Hover a cell, as the pointer does (scripts have no mouse).
    Hover {
        q: i32,
        r: i32,
    },
    /// R and Shift+R: the next or previous legal orientation on the ghost's level.
    Rotate {
        dir: Spin,
    },
    /// E and Q: the ghost one level up or down, at the nearest level with a legal orientation,
    /// keeping its rotation where legal there. A no-op at the highest or lowest such level.
    Level {
        dir: LevelStep,
    },
    /// T and Shift+T: the next or previous picker-group member (shape) that fits on the ghost's
    /// level, keeping its rotation where legal. A no-op for a lone tile or when no other fits.
    Shape {
        dir: ShapeStep,
    },
    /// Place the selected tile at the current ghost rotation; a cell other than the hovered one
    /// is hovered first, which auto-rotates. `level` (P4) places it on that level, at the ghost's
    /// rotation where that is legal there, else the first legal rotation; omitted, the ghost's own
    /// orientation (the first legal one, cliff-free first). A level with no legal orientation is
    /// refused (`placementRefused`).
    Place {
        q: i32,
        r: i32,
        #[serde(default)]
        level: Option<u8>,
    },
    /// Pin a free slot (U4), as the first click on it does: the ghost, its rotation and the
    /// inventory stay there while the pointer moves. Refused for a cell that is not a free slot.
    Pin {
        q: i32,
        r: i32,
    },
    /// Clear the pinned slot, as Esc does.
    Unpin,
    /// Swap the placed tile at a cell for the selected tile in one undoable step, as Ctrl or
    /// Cmd+click does: the ghost's rotation where it fits, else the first rotation that fits.
    Replace {
        q: i32,
        r: i32,
    },
    Undo,
    Redo,
    Bulldoze {
        q: i32,
        r: i32,
    },
    SetTool {
        mode: Tool,
    },
    Toggle {
        what: Toggle,
    },
    /// Photo-mode panel values (PRD §4.6), each clamped to its slider; omitted fields keep theirs.
    /// `dof` is `off`, `tilt` (the tilt-shift kernel) or `manual`; `focus` is metres, `aperture`
    /// an f-number, `exposure` stops brighter, `fov` and `roll` degrees. The effect fields
    /// (`filter`, `filter_strength`, `vignette`, `vignette_softness`, `grain`, `aberration`) are
    /// `crate::photo_fx::PhotoFxPatch`. `focus_at` is a click on the
    /// scene, `[x, y]` across the viewport from its top left (0..1): Tilt and Manual focus on the
    /// surface under it (Tilt also moves its band to that row); with DOF off it does nothing, and a
    /// click on the sky keeps the focus. It resolves after the other fields of the same command.
    Photo {
        dof: Option<Dof>,
        focus: Option<f32>,
        aperture: Option<f32>,
        exposure: Option<f32>,
        fov: Option<f32>,
        roll: Option<f32>,
        pause_agents: Option<bool>,
        #[serde(flatten)]
        fx: crate::photo_fx::PhotoFxPatch,
        focus_at: Option<[f32; 2]>,
    },
    /// Renders the game camera offscreen at `scale` (1, 2 or 4) times the window's logical size and
    /// saves a PNG: `target/shots/<name>.png` natively, `hexWorld.takeShot(name)` on the web. Ends
    /// with a `photoExported` or `photoExportFailed` event.
    PhotoExport {
        scale: u32,
        name: String,
    },
    /// Encodes the world as `.hexworld` bytes after every command queued before it (PRD §12.2).
    /// `tag` is echoed in the `saved` event and keys `hexWorld.takeSave(tag)` on the web; natively
    /// `path` writes the file. `volumes` are the web audio layer's, which the engine does not own.
    Save {
        tag: Option<String>,
        path: Option<String>,
        volumes: Option<crate::persist::Volumes>,
    },
    /// Replaces the world with a save: natively the file at `path`; on the web the bytes passed to
    /// `hexWorld.load(bytes)`, which queues this command with no path.
    Load {
        path: Option<String>,
    },
    /// Resets to the start world with an empty history, keeping the settings.
    NewWorld,
    /// First-person walk mode (PRD P8): `on` enters or leaves it (omitted keeps it); the HUD sends
    /// `pointer_lock` when the page gains or loses the pointer lock, so mouse motion looks with no
    /// button held.
    Walk {
        on: Option<bool>,
        pointer_lock: Option<bool>,
    },
    /// Walk mode: stand on the ground at world `(x, z)` metres, facing `heading` (degrees clockwise
    /// from -Z viewed from above) and `pitch` (degrees, up positive) when given. Refused, with
    /// `walk.blocked` saying why, where nothing stands.
    WalkTo {
        x: f32,
        z: f32,
        heading: Option<f32>,
        pitch: Option<f32>,
    },
    /// Walk mode: walk as if the keys were held for `seconds` of game time, `forward` and `right`
    /// in -1..1 (`sprint` at twice the walk speed), through the same collision as the keys. `jog`
    /// is the field's old name, still accepted.
    WalkStep {
        forward: f32,
        right: f32,
        seconds: f32,
        #[serde(alias = "jog")]
        sprint: Option<bool>,
    },
    /// The walk speed setting in m/s, clamped to 2.8..=8.0 (sprint is always twice it). Applies at
    /// once, also mid-walk. The Settings sheet's World tab sends it and keeps it per viewer.
    SetWalkSpeed {
        speed: f32,
    },
    /// Walk mode: look toward `heading` and `pitch` (degrees); either may be omitted.
    WalkLook {
        heading: Option<f32>,
        pitch: Option<f32>,
    },
    /// Walk mode: `on: true` boards the train vehicle in reach, else takes the boat in reach, a car on
    /// the road beside the walker or a boat brought to the bank, `false` gets off, omitted does whichever applies (the E key). A refusal leaves the walker as it is and says why in
    /// `walk.ride_refused`.
    Ride {
        on: Option<bool>,
    },
    /// Riding: look `yaw` degrees clockwise from the vehicle's engine end (a car's nose) and `pitch` degrees up;
    /// either may be omitted. `walk_look` takes a compass heading instead.
    RideLook {
        yaw: Option<f32>,
        pitch: Option<f32>,
    },
    /// Driving: hold the pedals (0 to 1, an omitted one stays as it is) until the next `drive`, a
    /// pedal key, photo mode or getting out, and pick the exit at the next junction the car is not
    /// committed to.
    Drive {
        throttle: Option<f32>,
        brake: Option<f32>,
        exit: Option<DriveExit>,
    },
    /// Driving: turn round in the road (the R key), from rest.
    TurnRound,
    /// In a boat: hold the helm until the next `helm`, a helm key, photo mode or going ashore:
    /// `ahead` from -1 (astern) to 1, `turn` from -1 (to port) to 1 (an omitted one stays as it is).
    Helm {
        ahead: Option<f32>,
        turn: Option<f32>,
    },
    /// At the ship's wheel: sound her horn (the H key).
    Horn,
    /// The paint of the car the player drives (`hex_play::cars::PAINT_NAMES`), at once and for the
    /// cars taken later. An unknown one is logged and skipped.
    SetCarPaint {
        paint: String,
    },
    /// Developer overlays (`hex_play::debug`; the Settings Debug tab sends this): each switch
    /// given turns its overlay on or off, omitted ones keep theirs. `force_lod` is `auto`, `0`, `1`
    /// or `2`. Never saved; `state().debug` reports them.
    Debug {
        lod_tint: Option<bool>,
        force_lod: Option<ForceLod>,
        perf: Option<bool>,
        grid: Option<bool>,
        sockets: Option<bool>,
        colliders: Option<bool>,
        scatter: Option<bool>,
        networks: Option<bool>,
    },
}

impl Command {
    /// The input action a play command enqueues; `None` for the other commands.
    pub fn action(&self) -> Option<Action> {
        Some(match self {
            Command::SelectTile { id } => Action::SelectTile(id.clone()),
            Command::Hover { q, r } => Action::Hover(Some(Axial::new(*q, *r))),
            Command::Rotate { dir } => Action::Rotate(match dir {
                Spin::Cw => RotateDir::Forward,
                Spin::Ccw => RotateDir::Back,
            }),
            Command::Level { dir } => Action::Level(match dir {
                LevelStep::Up => LevelDir::Up,
                LevelStep::Down => LevelDir::Down,
            }),
            Command::Shape { dir } => Action::Shape(match dir {
                ShapeStep::Next => RotateDir::Forward,
                ShapeStep::Prev => RotateDir::Back,
            }),
            Command::Place { q, r, level: None } => Action::Place(Axial::new(*q, *r)),
            Command::Place {
                q,
                r,
                level: Some(level),
            } => Action::PlaceAtLevel(Axial::new(*q, *r), *level),
            Command::Pin { q, r } => Action::Pin(Axial::new(*q, *r)),
            Command::Unpin => Action::Unpin,
            Command::Replace { q, r } => Action::Replace(Axial::new(*q, *r)),
            Command::Undo => Action::Undo,
            Command::Redo => Action::Redo,
            Command::Bulldoze { q, r } => Action::Bulldoze(Axial::new(*q, *r)),
            Command::SetTool { mode } => Action::SetTool(*mode),
            Command::Walk { on: Some(on), .. } => Action::SetWalk(*on),
            Command::Toggle { what } => match what {
                Toggle::Bulldoze => Action::ToggleBulldoze,
                Toggle::Inventory => Action::ToggleInventory,
                Toggle::Photo => Action::TogglePhoto,
            },
            _ => return None,
        })
    }
}

/// Parses a JSON array of commands; errors name the offending index.
pub fn parse_script(json: &str) -> Result<Vec<Command>, String> {
    let items: Vec<serde_json::Value> = serde_json::from_str(json)
        .map_err(|e| format!("script must be a JSON array of commands: {e}"))?;
    items
        .into_iter()
        .enumerate()
        .map(|(i, v)| serde_json::from_value(v).map_err(|e| format!("command {i}: {e}")))
        .collect()
}

/// Commands pushed from outside the ECS (the wasm `hex_world_cmd` export), drained each frame.
pub static INBOX: Mutex<Vec<Command>> = Mutex::new(Vec::new());

#[derive(Resource, Default)]
pub struct CommandQueue {
    items: VecDeque<Command>,
    wait: u32,
    /// Loaded from `--script`: the run ignores live input until its commands have all run.
    scripted: bool,
    /// A `--thumbs` run: live input is ignored for the whole run.
    unattended: bool,
    /// A held screenshot (`capture::holding`) stopped the queue this frame.
    held: bool,
}

impl CommandQueue {
    /// A `--script` queue: [`Self::owns_input`] holds while it has commands left. The web feeds
    /// commands through `INBOX` instead.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn scripted(cmds: impl IntoIterator<Item = Command>) -> Self {
        Self {
            items: cmds.into_iter().collect(),
            wait: 0,
            scripted: true,
            unattended: false,
            held: false,
        }
    }

    /// Ignores live input for the whole run (`--thumbs`, whose captures are committed assets).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn hold_input(&mut self) {
        self.unattended = true;
    }

    /// True for a `--thumbs` run, and while a `--script` run still has commands to run (waits
    /// included). The window's keyboard, mouse and pointer are ignored then: a window that opens
    /// under the pointer, or takes keyboard focus while someone types elsewhere, must not change
    /// the game, the packs' first interaction or a capture behind the run's back.
    pub fn owns_input(&self) -> bool {
        self.unattended || (self.scripted && (!self.items.is_empty() || self.wait > 0 || self.held))
    }

    /// The command to run this frame: none while `held` (a screenshot is being captured, see
    /// `capture::request_held`) or a `wait` counts down.
    fn next(&mut self, held: bool) -> Option<Command> {
        self.held = held;
        if held {
            return None;
        }
        if self.wait > 0 {
            self.wait -= 1;
            return None;
        }
        self.items.pop_front()
    }

    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub fn push_front(&mut self, c: Command) {
        self.items.push_front(c);
    }
}

/// Set by any exit path; `exit_when_idle` sends `AppExit` once pending screenshots have landed.
#[derive(Resource, Default)]
pub struct ExitRequest(pub bool);

#[derive(bevy::ecs::system::SystemParam)]
pub struct CommandPhoto<'w> {
    photo: ResMut<'w, PhotoSettings>,
    exports: ResMut<'w, PhotoExports>,
    focus: ResMut<'w, PhotoFocus>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct CommandSettings<'w> {
    tilt: ResMut<'w, TiltShiftSettings>,
    pinned: ResMut<'w, TiltPinned>,
    reduced: ResMut<'w, ReducedMotion>,
    persist: ResMut<'w, PersistQueue>,
    saved: ResMut<'w, SavedSettings>,
    walk: ResMut<'w, WalkSession>,
    debug: ResMut<'w, hex_play::debug::DebugOverlays>,
    car_cap: Option<ResMut<'w, crate::sim::CarCapOverride>>,
    volcanoes: ResMut<'w, Volcanoes>,
    frame_cap: ResMut<'w, crate::frame_cap::FrameCap>,
    tod: ResMut<'w, TimeOfDay>,
    weather: ResMut<'w, WeatherFrame>,
    season: (
        ResMut<'w, Season>,
        ResMut<'w, hex_render::season::SeasonTurn>,
        ResMut<'w, hex_render::season::SeasonClock>,
    ),
    look: ResMut<'w, hex_render::season::SeasonLook>,
    precip: (
        ResMut<'w, Precipitation>,
        ResMut<'w, hex_render::surface_weather::SurfaceWeather>,
        ResMut<'w, hex_render::precip::BaseCover>,
    ),
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct CommandScene<'w, 's> {
    cameras: Query<'w, 's, &'static mut Transform, hex_render::post::GameCamera>,
    scene: Query<'w, 's, Entity, With<SceneEntity>>,
    time: Res<'w, Time<bevy::time::Virtual>>,
}

/// Runs one command per frame once the scene is ready. Bad commands are logged and skipped.
pub fn run_commands(
    mut commands: Commands,
    mut queue: ResMut<CommandQueue>,
    mut exit: ResMut<ExitRequest>,
    scene: CommandScene,
    mut actions: ResMut<ActionQueue>,
    capture: CommandPhoto,
    settings: CommandSettings,
) {
    let CommandScene {
        mut cameras,
        scene,
        time,
    } = scene;
    let CommandPhoto {
        mut photo,
        mut exports,
        focus: mut photo_focus,
    } = capture;
    let CommandSettings {
        mut tilt,
        mut pinned,
        mut reduced,
        mut persist,
        mut saved,
        mut walk,
        mut debug,
        mut car_cap,
        mut volcanoes,
        mut frame_cap,
        mut tod,
        mut weather,
        season: (mut season, mut season_turn, mut season_clock),
        mut look,
        precip: (mut precip, mut surface, mut base),
    } = settings;
    queue.items.extend(locked(&INBOX).drain(..));
    if !*locked(&bridge::READY) {
        return;
    }
    let Some(cmd) = queue.next(capture::holding(&time)) else {
        return;
    };
    info!("command: {cmd:?}");
    match cmd {
        Command::Camera { pos, look_at } => cmd_camera(&mut cameras, pos, look_at),
        Command::Screenshot { name } => capture::request_held(&mut commands, &name),
        Command::Wait { frames } => queue.wait = frames,
        Command::Scenario { name } => cmd_scenario(&mut commands, &scene, name),
        Command::Tilt { on, strength } => cmd_tilt(&mut tilt, &mut pinned, on, strength),
        Command::DumpState { name } => dump_state(&name),
        Command::SetTier { tier } => cmd_set_tier(&mut commands, &mut saved, tier),
        Command::SetGrade { grade } => cmd_set_grade(&mut commands, grade),
        Command::SetGrass { density } => cmd_set_grass(&mut commands, density),
        Command::SetGrassDistance { scale } => cmd_set_grass_distance(&mut commands, scale),
        Command::SetReducedMotion { on } => reduced.0 = on,
        Command::SetCarCap { cap } => cmd_set_car_cap(car_cap.as_deref_mut(), cap),
        Command::SetFrameCap { fps } => cmd_set_frame_cap(&mut frame_cap, fps),
        Command::SetTimeOfDay { hour, auto, speed } => {
            cmd_set_time_of_day(&mut tod, hour, auto, speed)
        }
        Command::SetWeather {
            cover,
            offset,
            wind,
            rain,
            snow,
            fog,
            storm,
            wetness,
            snow_lying,
            lightning,
        } => {
            cmd_set_weather(&mut weather, cover, offset, wind);
            let explicit = cover.filter(|c| c.is_finite()).map(|_| weather.cloud_cover);
            cmd_set_precip(
                &mut weather,
                &mut precip,
                &mut surface,
                &mut base,
                explicit,
                PrecipPatch {
                    rain,
                    snow,
                    fog,
                    storm,
                    wetness,
                    snow_lying,
                    lightning,
                },
            );
        }
        Command::SetSeason {
            season: s,
            turn,
            auto,
            length,
        } => {
            if let Some(s) = s {
                let mut next = *season_turn;
                if turn == Some(true) {
                    next.begin(*season, s);
                } else {
                    next = default();
                }
                season_turn.set_if_neq(next);
                season.set_if_neq(s);
            }
            let mut next = *season_clock;
            if s.is_some() || (auto == Some(true) && !next.auto) {
                next.elapsed = 0.0;
            }
            next.auto = auto.unwrap_or(next.auto);
            next.length = length.unwrap_or(next.length);
            season_clock.set_if_neq(next);
        }
        Command::SetSeasonLook {
            snow_cover,
            grass_press,
            tint,
        } => {
            for (k, v) in [
                ("snow_cover", snow_cover),
                ("grass_press", grass_press),
                ("tint", tint),
            ] {
                if v.is_some_and(|v| !v.is_finite()) {
                    warn!("set_season_look: {k} is not a finite number, skipped");
                }
            }
            let next = look.with(snow_cover, grass_press, tint);
            look.set_if_neq(next);
        }
        Command::Photo {
            dof,
            focus,
            aperture,
            exposure,
            fov,
            roll,
            pause_agents,
            focus_at,
            fx,
        } => apply_photo_command(
            &mut commands,
            &mut photo,
            &mut photo_focus,
            PhotoPatch {
                dof,
                focus,
                aperture,
                exposure,
                fov,
                roll,
                pause_agents,
            },
            fx,
            focus_at,
        ),
        Command::PhotoExport { scale, name } => exports.push(scale, name),
        Command::Erupt { q, r, at, hold } => cmd_erupt(&mut volcanoes, q.zip(r), at, hold),
        Command::Exit => exit.0 = true,
        c @ (Command::Save { .. } | Command::Load { .. } | Command::NewWorld) => {
            persist.0.push_back(c)
        }
        Command::Walk { on, pointer_lock } => cmd_walk(&mut walk, &mut actions, on, pointer_lock),
        Command::WalkTo {
            x,
            z,
            heading,
            pitch,
        } => walk.requests.push_back(WalkRequest::To {
            x,
            z,
            heading,
            pitch,
        }),
        Command::WalkStep {
            forward,
            right,
            seconds,
            sprint,
        } => walk.requests.push_back(WalkRequest::Step {
            forward,
            right,
            seconds,
            sprint: sprint.unwrap_or(false),
        }),
        Command::SetWalkSpeed { speed } => cmd_set_walk_speed(&mut walk, speed),
        Command::WalkLook { heading, pitch } => walk
            .requests
            .push_back(WalkRequest::Look { heading, pitch }),
        Command::Ride { on } => walk.requests.push_back(WalkRequest::Ride(match on {
            Some(true) => RideRequest::Board,
            Some(false) => RideRequest::Leave,
            None => RideRequest::Toggle,
        })),
        Command::RideLook { yaw, pitch } => walk
            .requests
            .push_back(WalkRequest::Ride(RideRequest::Look { yaw, pitch })),
        Command::Drive {
            throttle,
            brake,
            exit,
        } => walk
            .requests
            .push_back(WalkRequest::Ride(RideRequest::Drive {
                throttle,
                brake,
                exit: exit.map(Into::into),
            })),
        Command::TurnRound => walk
            .requests
            .push_back(WalkRequest::Ride(RideRequest::TurnRound)),
        Command::Helm { ahead, turn } => walk
            .requests
            .push_back(WalkRequest::Ride(RideRequest::Helm { ahead, turn })),
        Command::Horn => walk
            .requests
            .push_back(WalkRequest::Ride(RideRequest::Horn)),
        Command::SetCarPaint { paint } => match hex_play::cars::PlayerPaint::named(&paint) {
            Some(p) => walk.paint = p,
            None => warn!("set_car_paint command: no paint {paint:?}, skipped"),
        },
        Command::Debug {
            lod_tint,
            force_lod,
            perf,
            grid,
            sockets,
            colliders,
            scatter,
            networks,
        } => apply_debug(
            &mut debug,
            [
                ("lod", lod_tint),
                ("perf", perf),
                ("grid", grid),
                ("sockets", sockets),
                ("colliders", colliders),
                ("scatter", scatter),
                ("networks", networks),
            ],
            force_lod,
        ),
        c @ (Command::SelectTile { .. }
        | Command::Hover { .. }
        | Command::Rotate { .. }
        | Command::Level { .. }
        | Command::Shape { .. }
        | Command::Place { .. }
        | Command::Pin { .. }
        | Command::Unpin
        | Command::Replace { .. }
        | Command::Undo
        | Command::Redo
        | Command::Bulldoze { .. }
        | Command::SetTool { .. }
        | Command::Toggle { .. }) => {
            actions
                .0
                .push_back(c.action().expect("play command has an action"));
        }
    }
}

fn cmd_camera(
    cameras: &mut Query<'_, '_, &'static mut Transform, hex_render::post::GameCamera>,
    pos: [f32; 3],
    look_at: [f32; 3],
) {
    let t = Transform::from_translation(pos.into()).looking_at(look_at.into(), Vec3::Y);
    if cameras.is_empty() {
        warn!("camera command: no camera");
    }
    for mut c in cameras {
        *c = t;
    }
}

fn cmd_scenario(
    commands: &mut Commands,
    scene: &Query<'_, '_, Entity, With<SceneEntity>>,
    name: Scenario,
) {
    // Children also carry `SceneEntity` and go with their parent; skip the repeats.
    for e in scene {
        commands.entity(e).try_despawn();
    }
    commands.insert_resource(ActiveScenario(name));
    commands.run_system_cached(setup_scene);
}

fn cmd_tilt(
    tilt: &mut TiltShiftSettings,
    pinned: &mut TiltPinned,
    on: Option<bool>,
    strength: Option<f32>,
) {
    tilt.enabled = on.unwrap_or(tilt.enabled);
    if let Some(v) = strength.filter(|v| (0.0..=1.0).contains(v)) {
        tilt.strength = v;
    }
    if on.is_some() {
        pinned.0 = true;
    }
}

fn cmd_set_tier(commands: &mut Commands, saved: &mut SavedSettings, tier: QualitySetting) {
    saved.quality = tier;
    hex_play::tier::request(
        commands,
        crate::persist::quality_tier(tier),
        "set_tier command".into(),
        false,
    );
}

fn cmd_set_grade(commands: &mut Commands, grade: Grade) {
    // Photo mode re-applies its entry exposure every frame, so it shifts with the grade.
    commands.queue(move |w: &mut World| {
        let shift = hex_render::grade::apply(w, grade);
        if let Some(mut s) = w.get_resource_mut::<PhotoSession>()
            && let Some(e) = s.saved.as_mut().and_then(|snap| snap.ev100.as_mut())
        {
            *e += shift;
        }
    })
}

fn cmd_set_grass(commands: &mut Commands, density: f32) {
    match hex_play::play::grass::Density::from_share(density) {
        Some(d) => commands.queue(move |w: &mut World| {
            w.resource_mut::<hex_render::RenderConfig>().grass = d;
        }),
        None => warn!("set_grass command: density {density} is not a number, skipped"),
    }
}

fn cmd_set_grass_distance(commands: &mut Commands, scale: f32) {
    match hex_play::play::grass::GrassDistance::from_scale(scale) {
        Some(d) => commands.queue(move |w: &mut World| {
            w.resource_mut::<hex_render::RenderConfig>().grass_distance = d;
        }),
        None => {
            warn!("set_grass_distance command: scale {scale} is not a number, skipped")
        }
    }
}

fn cmd_set_car_cap(car_cap: Option<&mut crate::sim::CarCapOverride>, cap: Option<usize>) {
    match car_cap {
        Some(o) => o.0 = cap,
        None => warn!("set_car_cap command: no car simulation, skipped"),
    }
}

fn cmd_erupt(
    volcanoes: &mut Volcanoes,
    cell: Option<(i32, i32)>,
    at: Option<f32>,
    hold: Option<bool>,
) {
    let at = at.unwrap_or(0.0);
    if !at.is_finite() {
        warn!("erupt command: at {at} is not a number, skipped");
        return;
    }
    volcanoes.request(EruptRequest {
        cell: cell.map(|(q, r)| Axial::new(q, r)),
        at,
        hold: hold.unwrap_or(false),
    });
}

fn cmd_set_frame_cap(frame_cap: &mut ResMut<crate::frame_cap::FrameCap>, fps: Option<u32>) {
    match crate::frame_cap::FrameCap::from_fps(fps) {
        Some(c) => {
            frame_cap.set_if_neq(c);
        }
        None => warn!("set_frame_cap command: {fps:?} fps is not off, 30, 60 or 120, skipped"),
    }
}

fn cmd_set_time_of_day(
    tod: &mut TimeOfDay,
    hour: Option<f32>,
    auto: Option<bool>,
    speed: Option<DaySpeed>,
) {
    if let Some(h) = hour {
        if h.is_finite() {
            tod.set_hour(h);
        } else {
            warn!("set_time_of_day command: hour {h} is not a number, skipped");
        }
    }
    if let Some(a) = auto {
        tod.auto = a;
    }
    if let Some(s) = speed {
        tod.speed = s;
    }
}

/// `frame` with the finite fields of a `set_weather` command applied: `cover` clamped into 0..1,
/// `offset` and `wind` taken as given. A field that is not finite is logged and left as it was.
pub fn weather_patched(
    mut frame: WeatherFrame,
    cover: Option<f32>,
    offset: Option<[f32; 2]>,
    wind: Option<[f32; 2]>,
) -> WeatherFrame {
    if let Some(c) = cover {
        if c.is_finite() {
            frame.cloud_cover = c.clamp(0.0, 1.0);
        } else {
            warn!("set_weather command: cover {c} is not a number, skipped");
        }
    }
    for (name, field, value) in [
        ("offset", &mut frame.cloud_offset_xz, offset),
        ("wind", &mut frame.wind_xz_mps, wind),
    ] {
        if let Some(v) = value {
            let v = Vec2::from_array(v);
            if v.is_finite() {
                *field = v;
            } else {
                warn!("set_weather command: {name} {v} is not a pair of numbers, skipped");
            }
        }
    }
    frame
}

/// Writes the patched frame only when it differs, so an unchanged command does not mark the
/// resource changed for the receivers' and sky's change-driven scans.
pub fn cmd_set_weather(
    weather: &mut ResMut<WeatherFrame>,
    cover: Option<f32>,
    offset: Option<[f32; 2]>,
    wind: Option<[f32; 2]>,
) {
    let next = weather_patched(**weather, cover, offset, wind);
    weather.set_if_neq(next);
}

/// The precipitation half of a `set_weather` command ([`Command::SetWeather`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PrecipPatch {
    pub rain: Option<f32>,
    pub snow: Option<f32>,
    pub fog: Option<f32>,
    pub storm: Option<f32>,
    pub wetness: Option<f32>,
    pub snow_lying: Option<f32>,
    pub lightning: Option<bool>,
}

impl PrecipPatch {
    pub fn is_empty(&self) -> bool {
        *self == PrecipPatch::default()
    }
}

/// `p` and `surface` with the finite fields of `patch` applied, each clamped into 0..1; a field
/// that is not finite is logged and left as it was. `snow_lying` sets the fallen snow
/// (`snow_accum`), leaving the season's own snow alone.
pub fn precip_patched(
    mut p: Precipitation,
    mut surface: hex_render::surface_weather::SurfaceWeather,
    patch: PrecipPatch,
) -> (Precipitation, hex_render::surface_weather::SurfaceWeather) {
    for (name, field, value) in [
        ("rain", &mut p.rain, patch.rain),
        ("snow", &mut p.snow, patch.snow),
        ("fog", &mut p.fog, patch.fog),
        ("storm", &mut p.storm, patch.storm),
        ("wetness", &mut surface.wetness, patch.wetness),
        ("snow_lying", &mut surface.snow_accum, patch.snow_lying),
    ] {
        if let Some(v) = value {
            if v.is_finite() {
                *field = v.clamp(0.0, 1.0);
            } else {
                warn!("set_weather command: {name} {v} is not a number, skipped");
            }
        }
    }
    if let Some(on) = patch.lightning {
        p.lightning = on;
    }
    (p, surface)
}

/// Applies a `set_weather` command's precipitation, writing each resource only when it differs.
/// Falling rain, snow or a storm raise the cloud cover to `hex_render::precip::storm_cover` in the
/// same write, from the cover remembered before the weather raised it ([`BaseCover`]).
/// `explicit` is the cover the same command set (after [`cmd_set_weather`] clamped it), which
/// becomes the remembered base; the cover follows [`precip_cover`].
pub fn cmd_set_precip(
    weather: &mut ResMut<WeatherFrame>,
    precip: &mut ResMut<Precipitation>,
    surface: &mut ResMut<hex_render::surface_weather::SurfaceWeather>,
    base: &mut ResMut<BaseCover>,
    explicit: Option<f32>,
    patch: PrecipPatch,
) {
    if patch.is_empty() {
        if explicit.is_some() && base.0.is_some() {
            let (cover, b) = precip_cover(weather.cloud_cover, base.0, explicit, precip);
            base.set_if_neq(BaseCover(b));
            if cover != weather.cloud_cover {
                weather.cloud_cover = cover;
            }
        }
        return;
    }
    let (p, s) = precip_patched(**precip, **surface, patch);
    precip.set_if_neq(p);
    surface.set_if_neq(s);
    let (cover, b) = precip_cover(weather.cloud_cover, base.0, explicit, &p);
    base.set_if_neq(BaseCover(b));
    if cover != weather.cloud_cover {
        weather.cloud_cover = cover;
    }
}

/// Adds `weather` to the `play` state: the cloud cover, the precipitation's intensities, whether
/// lightning may flash, and the accumulated surface (`wetness`, and `snow_lying`, the fallen snow
/// on top of the season's). All 0 and lightning on under the default clear sky.
pub fn extend_play_weather(play: &mut serde_json::Value, weather: serde_json::Value) {
    if let serde_json::Value::Object(map) = play {
        map.insert("weather".into(), weather);
    }
}

/// `play.weather` ([`extend_play_weather`]).
pub fn weather_json(
    p: Option<&Precipitation>,
    surface: Option<&hex_render::surface_weather::SurfaceWeather>,
    frame: Option<&WeatherFrame>,
) -> serde_json::Value {
    let p = p.copied().unwrap_or_default();
    let s = surface.copied().unwrap_or_default();
    serde_json::json!({
        "cover": frame.map_or(0.0, |f| f.cloud_cover),
        "rain": p.rain,
        "snow": p.snow,
        "fog": p.fog,
        "storm": p.storm,
        "lightning": p.lightning,
        "wetness": s.wetness,
        "snow_lying": s.snow_accum,
    })
}

fn cmd_walk(
    walk: &mut WalkSession,
    actions: &mut ActionQueue,
    on: Option<bool>,
    pointer_lock: Option<bool>,
) {
    if let Some(lock) = pointer_lock {
        walk.pointer_lock = lock;
        match &mut walk.mount {
            Some(crate::ride::Mount::Car(r)) if !lock => r.held = Vec2::ZERO,
            Some(crate::ride::Mount::Boat(r)) if !lock => r.held = Vec2::ZERO,
            _ => {}
        }
    }
    if let Some(on) = on {
        actions.0.push_back(Action::SetWalk(on));
    }
}

fn cmd_set_walk_speed(walk: &mut WalkSession, speed: f32) {
    match WalkSpeed::new(speed) {
        Some(s) => walk.speed = s,
        None => warn!("set_walk_speed command: speed {speed} is not a number, skipped"),
    }
}

fn apply_photo_command(
    commands: &mut Commands,
    photo: &mut PhotoSettings,
    photo_focus: &mut PhotoFocus,
    patch: PhotoPatch,
    fx: crate::photo_fx::PhotoFxPatch,
    focus_at: Option<[f32; 2]>,
) {
    commands.queue(move |w: &mut World| {
        w.resource_mut::<crate::photo_fx::PhotoFxSettings>()
            .apply(&fx)
    });
    photo.apply(&patch);
    match focus_at.map(Vec2::from) {
        Some(uv) if uv.is_finite() && uv.cmpge(Vec2::ZERO).all() && uv.cmple(Vec2::ONE).all() => {
            photo_focus.request = Some(uv);
        }
        Some(uv) => warn!("photo command: focus_at {uv} is outside 0..1, skipped"),
        None => {}
    }
}

/// The `debug` command: switches given are set, the rest keep theirs. The resource changes only when
/// a switch differs, so the overlays' change-driven systems do not rerun for a no-op.
fn apply_debug(
    debug: &mut ResMut<hex_play::debug::DebugOverlays>,
    switches: [(&str, Option<bool>); 7],
    force_lod: Option<ForceLod>,
) {
    let mut next = **debug;
    for (name, on) in switches {
        if let Some(on) = on {
            next.set(name, on);
        }
    }
    if let Some(f) = force_lod {
        next.force_lod = f.into();
    }
    if next != **debug {
        **debug = next;
    }
}

fn dump_state(name: &str) {
    let json = locked(&bridge::STATE_JSON).snapshot();
    info!("dump_state {name}: {json}");
    #[cfg(not(target_arch = "wasm32"))]
    {
        let path = format!("{}/{name}.json", capture::SHOT_DIR);
        crate::exit_guard::expect(&path);
        match std::fs::create_dir_all(capture::SHOT_DIR).and_then(|_| std::fs::write(&path, json)) {
            Ok(()) => info!("wrote {path}"),
            Err(e) => warn!("cannot write {path}: {e}"),
        }
    }
}

/// Adds the staged rise to the `play` state: `rising` (tiles mid-rise, by cell) and `reduced_motion`.
pub fn extend_play_rise(
    play: &mut serde_json::Value,
    rising: Vec<(Axial, String, &'static str, f32)>,
    reduced_motion: bool,
) {
    let serde_json::Value::Object(map) = play else {
        return;
    };
    let rising: Vec<serde_json::Value> = rising
        .into_iter()
        .map(|(c, tile, stage, t)| {
            serde_json::json!({ "q": c.q, "r": c.r, "tile": tile, "stage": stage,
                                "t": (f64::from(t) * 1e3).round() / 1e3 })
        })
        .collect();
    map.insert("rising".into(), serde_json::json!(rising));
    map.insert("reduced_motion".into(), serde_json::json!(reduced_motion));
}

/// Adds the audio layer's view to the `play` state: `focus`, where the view centre meets y = 0
/// (`camera::focus`; over raised tiles the rig orbits `camera::focus_over` instead), and `zoom`,
/// the camera's distance from it in metres. Both are `null` without a camera.
pub fn extend_play_view(play: &mut serde_json::Value, camera: Option<&Transform>) {
    let serde_json::Value::Object(map) = play else {
        return;
    };
    let round = |v: f32| (f64::from(v) * 1e3).round() / 1e3;
    let (focus, zoom) = match camera {
        Some(t) => {
            let f = crate::camera::focus(t);
            (
                serde_json::json!([round(f.x), round(f.y), round(f.z)]),
                serde_json::json!(round(t.translation.distance(f))),
            )
        }
        None => (serde_json::Value::Null, serde_json::Value::Null),
    };
    map.insert("focus".into(), focus);
    map.insert("zoom".into(), zoom);
}

/// Adds `time_of_day` to the `play` state: the world clock as `{hour, auto, speed}`, `speed` one of
/// `off`, `min1`, `min5` and `min20`.
/// `state().season`: the season, the snow lying on the world (`SurfaceWeather::snow`, and the
/// season's share of it) and the season warm-up (`hex_play::tier::warm::season_warm`).
pub fn season_json(
    season: Option<&Season>,
    surface: Option<&hex_render::surface_weather::SurfaceWeather>,
    warm: Option<&hex_play::tier::SeasonWarmReport>,
    look: Option<&hex_render::season::SeasonLook>,
    (clock, turn): (
        Option<&hex_render::season::SeasonClock>,
        Option<&hex_render::season::SeasonTurn>,
    ),
    wind: Option<&hex_render::wind::WindState>,
) -> serde_json::Value {
    let clock = clock.copied().unwrap_or_default();
    let surface = surface.copied().unwrap_or_default();
    let look = look.copied().unwrap_or_default();
    serde_json::json!({
        "name": season.copied().unwrap_or_default().name(),
        "auto": clock.auto,
        "length": clock.length,
        "turning": turn.map_or(0.0, hex_render::season::SeasonTurn::left),
        "wind": wind.map_or(1.0, |w| w.now.peak()),
        "snow": surface.snow(),
        "season_snow": surface.season_snow,
        "look": {
            "snow_cover": look.snow_cover,
            "grass_press": look.grass_press,
            "tint": look.tint,
        },
        "warm": warm.map(hex_play::tier::SeasonWarmReport::json),
    })
}

pub fn extend_play_time_of_day(play: &mut serde_json::Value, tod: &TimeOfDay) {
    let serde_json::Value::Object(map) = play else {
        return;
    };
    map.insert(
        "time_of_day".into(),
        serde_json::json!({ "hour": tod.hour, "auto": tod.auto, "speed": tod.speed }),
    );
}

/// Adds `orbit` to the `play` state: the orbit camera's pose as a save stores it (`focus` in metres,
/// `yaw` and `pitch` in radians, `distance` in metres), unrounded, so the overlay can put the camera
/// back exactly with `camera`. While walking or in photo mode it is the orbit camera that leaving
/// returns to. `null` without a camera.
pub fn extend_play_orbit(play: &mut serde_json::Value, orbit: Option<&Transform>) {
    let serde_json::Value::Object(map) = play else {
        return;
    };
    let pose = orbit.map(|t| {
        let c = crate::persist::camera_state(t);
        serde_json::json!({ "focus": c.focus, "yaw": c.yaw, "pitch": c.pitch, "distance": c.distance })
    });
    map.insert("orbit".into(), pose.unwrap_or(serde_json::Value::Null));
}

/// `state().grade`: the active look preset, the default one, and every preset with its one-line
/// description.
pub fn grade_json(active: hex_render::Grade) -> serde_json::Value {
    let presets: Vec<serde_json::Value> = hex_render::Grade::ALL
        .iter()
        .map(|g| serde_json::json!({ "name": g.name(), "detail": g.detail() }))
        .collect();
    serde_json::json!({
        "name": active.name(),
        "default": hex_render::Grade::default().name(),
        "presets": presets,
    })
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct GameSnapshot<'w> {
    flags: Res<'w, RunFlags>,
    frames: Res<'w, FrameCount>,
    active: Res<'w, ActiveScenario>,
    queue: Res<'w, CommandQueue>,
    game: Res<'w, GameState>,
    frame_cap: Res<'w, crate::frame_cap::FrameCap>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct AgentSnapshot<'w> {
    sim: Res<'w, CarSim>,
    boids: Option<Res<'w, hex_play::boids::BoidReport>>,
    trains: Option<Res<'w, hex_play::trains::TrainReport>>,
    paused: Res<'w, hex_render::AgentsPaused>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct PresentationSnapshot<'w> {
    config: Option<Res<'w, hex_render::RenderConfig>>,
    workload: Option<Res<'w, hex_render::GateWorkload>>,
    gpu: Option<Res<'w, hex_render::GpuLimits>>,
    tilt: Res<'w, TiltShiftSettings>,
    tilt_chosen: Res<'w, TiltPinned>,
    rises: Res<'w, PlayRises>,
    reduced: Res<'w, ReducedMotion>,
    packs: Option<Res<'w, PlayPacks>>,
    ghost_drawn: Option<Res<'w, hex_play::play::ghost::GhostDrawn>>,
    scatter: Option<Res<'w, hex_play::play::scatter::ScatterReport>>,
    tier: Res<'w, hex_play::tier::TierChoice>,
    ghost_report: Option<Res<'w, hex_play::play::ghost::GhostReport>>,
    grass: Option<Res<'w, hex_play::play::grass::GrassReport>>,
    kit_failures: Option<Res<'w, hex_render::AssetLoadFailures>>,
    walk: Res<'w, WalkSession>,
    walk_ground: Res<'w, hex_play::walk::WalkGround>,
    debug: Res<'w, hex_play::debug::DebugOverlays>,
    debug_report: Res<'w, hex_play::debug::DebugReport>,
    farm: Option<Res<'w, hex_play::farm::FarmHerds>>,
    folk: Option<Res<'w, hex_play::folk::Folk>>,
    boats: Option<Res<'w, hex_play::boats::Boats>>,
    volcanoes: Res<'w, Volcanoes>,
    tod: Res<'w, TimeOfDay>,
    season: SeasonSnapshot<'w>,
    weather: (
        Option<Res<'w, Precipitation>>,
        Option<Res<'w, WeatherFrame>>,
    ),
}

/// `state().season`'s sources ([`season_json`]).
type SeasonSnapshot<'w> = (
    Option<Res<'w, Season>>,
    Option<Res<'w, hex_render::surface_weather::SurfaceWeather>>,
    Option<Res<'w, hex_play::tier::SeasonWarmReport>>,
    Option<Res<'w, hex_render::season::SeasonLook>>,
    Option<Res<'w, hex_render::season::SeasonClock>>,
    Option<Res<'w, hex_render::season::SeasonTurn>>,
    Option<Res<'w, hex_render::wind::WindState>>,
);

#[derive(bevy::ecs::system::SystemParam)]
pub struct CaptureSnapshot<'w> {
    photo: Res<'w, PhotoSettings>,
    session: Res<'w, PhotoSession>,
    exports: Res<'w, PhotoExports>,
    photo_focus: Res<'w, PhotoFocus>,
    fx: Res<'w, crate::photo_fx::PhotoFxSettings>,
}

#[derive(bevy::ecs::system::SystemParam)]
pub struct SnapshotCameras<'w, 's> {
    cameras: Query<'w, 's, &'static Transform, hex_render::post::GameCamera>,
    views: Query<'w, 's, (&'static Camera, &'static GlobalTransform), hex_render::post::GameCamera>,
    fx_cams: Query<
        'w,
        's,
        (),
        (
            With<hex_render::photo_fx::PhotoFx>,
            hex_render::post::GameCamera,
        ),
    >,
}

/// Publishes the state read by `hexWorld.state()`/`dumpState()` and `--dump-state`.
pub fn publish_state(
    game_snapshot: GameSnapshot,
    agents: AgentSnapshot,
    presentation: PresentationSnapshot,
    capture: CaptureSnapshot,
    camera_snapshot: SnapshotCameras,
    mut published: Local<Option<(u64, u64, bool)>>,
) {
    let SnapshotCameras {
        cameras,
        views,
        fx_cams,
    } = camera_snapshot;
    let GameSnapshot {
        flags,
        frames,
        active,
        queue,
        game,
        frame_cap,
    } = game_snapshot;
    let AgentSnapshot {
        sim,
        boids,
        trains,
        paused,
    } = agents;
    let PresentationSnapshot {
        config,
        workload,
        gpu,
        tilt,
        tilt_chosen,
        rises,
        reduced,
        packs,
        ghost_drawn,
        scatter,
        tier,
        ghost_report,
        grass,
        kit_failures,
        walk,
        walk_ground,
        debug,
        debug_report,
        farm,
        folk,
        boats,
        volcanoes,
        tod,
        season,
        weather: (precip, frame),
    } = presentation;
    let CaptureSnapshot {
        photo,
        session,
        exports,
        photo_focus,
        fx,
    } = capture;
    *locked(&bridge::VIEW) = views.iter().find(|(c, _)| c.is_active).and_then(|(c, gt)| {
        Some(bridge::View {
            clip_from_world: c.clip_from_view() * gt.to_matrix().inverse(),
            origin: c.logical_viewport_rect()?.min,
            size: c.logical_viewport_size()?,
        })
    });
    let camera = cameras.iter().next().map(|t| {
        serde_json::json!({ "pos": t.translation.to_array(), "forward": t.forward().to_array() })
    });
    let kit_src = workload.as_ref().map(|c| c.kit_src).unwrap_or_default();
    let grade = grade_json(config.map(|c| c.grade).unwrap_or_default());
    let gpu_limits = gpu.as_deref().copied();
    // `null` until the render device exists (the web renderer starts asynchronously).
    let gpu = gpu.map(|g| {
        serde_json::json!({ "maxSampledTexturesPerShaderStage": g.max_sampled_textures_per_shader_stage,
                            "maxTextureDimension2D": g.max_texture_dimension_2d })
    });
    let play = active.0 == Scenario::Play;
    let mut publication = locked(&bridge::STATE_JSON);
    publication.set("play", if play { "{}" } else { "null" }.into());
    if play
        && published.is_none_or(|(_, revision, was_play)| !was_play || revision != game.world_rev)
    {
        for (key, value) in game.world_state_json().as_object().unwrap() {
            publication.set_play(key, value.to_string());
        }
    }
    if play
        && published.is_none_or(|(revision, _, was_play)| !was_play || revision != game.revision)
    {
        for (key, value) in game.state_fields_json().as_object().unwrap() {
            publication.set_play(key, value.to_string());
        }
    }
    *published = Some((game.revision, game.world_rev, play));
    let play_state = play.then(|| {
        let mut p = serde_json::json!({});
        sim.extend_state(&mut p);
        extend_play_rise(&mut p, rises.report(), reduced.0);
        extend_play_view(&mut p, cameras.iter().next());
        extend_play_time_of_day(&mut p, &tod);
        extend_play_weather(
            &mut p,
            weather_json(precip.as_deref(), season.1.as_deref(), frame.as_deref()),
        );
        crate::walk::extend_play_view(&mut p, &walk);
        if let Some(farm) = &farm {
            p["farm"] = farm.state_json();
        }
        if let Some(folk) = &folk {
            p["folk"] = folk.state_json();
        }
        if let Some(boats) = &boats {
            p["boats"] = boats.state_json();
        }
        p["volcanoes"] = volcanoes.state_json();
        let orbit = walk
            .orbit()
            .or(session.saved.map(|s| s.transform))
            .or(cameras.iter().next().copied());
        extend_play_orbit(&mut p, orbit.as_ref());
        p
    });
    let mut photo_state = crate::photo::state_json(
        &photo,
        &session,
        &exports,
        &photo_focus,
        paused.0,
        sim.ticks(),
        gpu_limits.as_ref(),
    );
    crate::photo_fx::extend_state(&mut photo_state, &fx, !fx_cams.is_empty());
    let state = serde_json::json!({
        "scenario": format!("{:?}", active.0),
        "tiles": if play { game.world.tiles().len() } else { active.0.tile_count(kit_src) },
        "events_pending": locked(&bridge::EVENTS).len(),
        "gpu": gpu,
        "tilt": { "enabled": tilt.enabled, "strength": tilt.strength, "taps": tilt.taps, "chosen": tilt_chosen.0 },
        "tier": tier.json(),
        "season": season_json(
            season.0.as_deref(),
            season.1.as_deref(),
            season.2.as_deref(),
            season.3.as_deref(),
            (season.4.as_deref(), season.5.as_deref()),
            season.6.as_deref(),
        ),
        "grade": grade,
        "photo": photo_state,
        "walk": crate::walk::state_json(&walk, &walk_ground),
        "frames": frames.0,
        "frame_cap": frame_cap.json(),
        "seed": flags.0.seed,
        "no_anim": flags.0.no_anim,
        "camera": camera,
        "queued": queue.items.len(),
        "packs": packs.as_ref().filter(|_| play).map(|p| {
            p.status().map(|(k, s)| (k.to_owned(), serde_json::json!(s.as_str())))
                .collect::<serde_json::Map<_, _>>()
        }),
        "ghost_meshes": ghost_drawn.as_ref().filter(|_| play).map(|g| g.0),
        "pack_waiting": packs.as_ref().filter(|_| play).map(|p| {
            p.waiting().iter().map(|(c, tile, packs)| {
                serde_json::json!({ "q": c.q, "r": c.r, "tile": tile, "packs": packs })
            }).collect::<Vec<_>>()
        }),
        "assets": { "failed": kit_failures.map(|f| f.list()).unwrap_or_default() },
        "debug": debug.json(&debug_report),
    });
    for (key, value) in state.as_object().unwrap() {
        publication.set(key, value.to_string());
    }
    if let Some(play_state) = play_state {
        for (key, value) in play_state.as_object().unwrap() {
            publication.set_play(key, value.to_string());
        }
    }
    // Reports are already valid JSON from their producers. Forward them verbatim, rather than
    // parsing and serializing the same world-sized diagnostic arrays again.
    for (key, report) in [
        (
            "ghost",
            ghost_report.as_ref().filter(|_| play).map(|g| g.0.as_str()),
        ),
        ("boids", boids.as_ref().map(|b| b.0.as_str())),
        (
            "trains_draw",
            trains.as_ref().filter(|_| play).map(|t| t.0.as_str()),
        ),
        (
            "scatter",
            scatter.as_ref().filter(|_| play).map(|s| s.0.as_str()),
        ),
        ("grass", grass.as_ref().map(|g| g.0.as_str())),
        ("diag", Some(locked(&bridge::DIAG_JSON).as_str())),
    ] {
        publication.set_raw(key, report.filter(|s| !s.is_empty()).unwrap_or("null"));
    }
}

pub fn exit_when_idle(exit: Res<ExitRequest>, mut out: MessageWriter<AppExit>) {
    if exit.0 && capture::pending() == 0 {
        out.write(AppExit::Success);
    }
}

/// Writes `--dump-state` on every exit path, including closing the window (in
/// `OnAppExitSystems`, after the window-close `AppExit`).
pub fn dump_state_on_exit(flags: Res<RunFlags>, mut exits: MessageReader<AppExit>) {
    if exits.read().next().is_none() {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = &flags.0.dump_state {
        let json = locked(&bridge::STATE_JSON).snapshot();
        match std::fs::write(path, json) {
            Ok(()) => info!("wrote {path}"),
            Err(e) => warn!("cannot write {path}: {e}"),
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = &flags;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_command() {
        let s = r#"[{"cmd":"camera","pos":[0,90,90],"look_at":[0,0,0]},
                    {"cmd":"wait","frames":30},{"cmd":"screenshot","name":"a"},
                    {"cmd":"scenario","name":"gate2000"},{"cmd":"dump_state","name":"s"},{"cmd":"exit"},
                    {"cmd":"tilt","on":false,"strength":0.5},{"cmd":"set_tier","tier":"low"},
                    {"cmd":"photo","dof":"manual","focus":12.5,"focus_at":[0.25,0.75]},{"cmd":"photo_export","scale":4,"name":"p"}]"#;
        let c = parse_script(s).unwrap();
        assert_eq!(c.len(), 10);
        assert_eq!(
            c[7],
            Command::SetTier {
                tier: QualitySetting::Low
            }
        );
        assert_eq!(c[7].action(), None);
        assert_eq!(
            c[8],
            Command::Photo {
                dof: Some(Dof::Manual),
                focus: Some(12.5),
                aperture: None,
                exposure: None,
                fov: None,
                roll: None,
                pause_agents: None,
                fx: Default::default(),
                focus_at: Some([0.25, 0.75]),
            }
        );
        assert_eq!(
            c[9],
            Command::PhotoExport {
                scale: 4,
                name: "p".into()
            }
        );
        assert_eq!(
            c[6],
            Command::Tilt {
                on: Some(false),
                strength: Some(0.5)
            }
        );
        assert_eq!(c[1], Command::Wait { frames: 30 });
        assert_eq!(c[5], Command::Exit);
    }

    #[test]
    fn parses_set_time_of_day_with_any_field_omitted() {
        let c = parse_script(
            r#"[{"cmd":"set_time_of_day","hour":21.5,"auto":true,"speed":"min5"},
                {"cmd":"set_time_of_day","auto":false},{"cmd":"set_time_of_day"}]"#,
        )
        .unwrap();
        assert_eq!(
            c[0],
            Command::SetTimeOfDay {
                hour: Some(21.5),
                auto: Some(true),
                speed: Some(DaySpeed::Min5)
            }
        );
        assert_eq!(
            c[1],
            Command::SetTimeOfDay {
                hour: None,
                auto: Some(false),
                speed: None
            }
        );
        assert!(parse_script(r#"[{"cmd":"set_time_of_day","speed":"hourly"}]"#).is_err());
        assert_eq!(c[0].action(), None);
    }

    #[test]
    fn set_time_of_day_command_updates_the_resource() {
        let mut tod = TimeOfDay::default();
        cmd_set_time_of_day(&mut tod, Some(21.5), Some(true), Some(DaySpeed::Min5));
        assert_eq!(
            tod,
            TimeOfDay {
                hour: 21.5,
                auto: true,
                speed: DaySpeed::Min5
            }
        );
        cmd_set_time_of_day(&mut tod, Some(-1.0), None, None);
        assert_eq!(
            (tod.hour, tod.auto, tod.speed),
            (23.0, true, DaySpeed::Min5),
            "the hour wraps and the omitted fields stay"
        );
        cmd_set_time_of_day(&mut tod, None, Some(false), Some(DaySpeed::Off));
        assert_eq!(
            (tod.hour, tod.auto, tod.speed),
            (23.0, false, DaySpeed::Off)
        );
    }

    #[test]
    fn parses_set_weather_with_any_field_omitted() {
        let c = parse_script(
            r#"[{"cmd":"set_weather","cover":0.5,"offset":[120,-75],"wind":[0,0]},
                {"cmd":"set_weather","cover":0},{"cmd":"set_weather"}]"#,
        )
        .unwrap();
        assert_eq!(
            c[0],
            Command::SetWeather {
                cover: Some(0.5),
                offset: Some([120.0, -75.0]),
                wind: Some([0.0, 0.0]),
                rain: None,
                snow: None,
                fog: None,
                storm: None,
                wetness: None,
                snow_lying: None,
                lightning: None,
            }
        );
        assert_eq!(
            c[1],
            Command::SetWeather {
                cover: Some(0.0),
                offset: None,
                wind: None,
                rain: None,
                snow: None,
                fog: None,
                storm: None,
                wetness: None,
                snow_lying: None,
                lightning: None,
            }
        );
        assert_eq!(c[2].action(), None);
        assert!(parse_script(r#"[{"cmd":"set_weather","offset":[1]}]"#).is_err());
    }

    #[test]
    fn parses_set_weather_with_precipitation_fields() {
        let c = parse_script(
            r#"[{"cmd":"set_weather","rain":0.6,"snow":0.5,"fog":0.25,"storm":1,
                 "wetness":0.4,"snow_lying":0.75,"lightning":false}]"#,
        )
        .unwrap();
        let Command::SetWeather {
            cover,
            rain,
            snow,
            fog,
            storm,
            wetness,
            snow_lying,
            lightning,
            ..
        } = c[0]
        else {
            panic!("{:?}", c[0]);
        };
        assert_eq!(cover, None);
        assert_eq!(
            (rain, snow, fog, storm, wetness, snow_lying, lightning),
            (
                Some(0.6),
                Some(0.5),
                Some(0.25),
                Some(1.0),
                Some(0.4),
                Some(0.75),
                Some(false)
            )
        );
        assert!(parse_script(r#"[{"cmd":"set_weather","lightning":1}]"#).is_err());
        let patch = PrecipPatch {
            rain: Some(3.0),
            snow: Some(f32::NAN),
            storm: Some(-1.0),
            wetness: Some(0.5),
            snow_lying: Some(2.0),
            lightning: Some(false),
            ..default()
        };
        let base = hex_render::surface_weather::SurfaceWeather {
            season_snow: 0.3,
            ..default()
        };
        let (p, s) = precip_patched(Precipitation::default(), base, patch);
        assert_eq!(
            (p.rain, p.snow, p.storm, p.lightning),
            (1.0, 0.0, 0.0, false)
        );
        assert_eq!((s.wetness, s.snow_accum, s.season_snow), (0.5, 1.0, 0.3));
        assert!(PrecipPatch::default().is_empty());
    }

    #[test]
    fn set_weather_clamps_cover_and_refuses_non_finite_fields() {
        let base = WeatherFrame {
            cloud_cover: 0.3,
            cloud_offset_xz: Vec2::new(5.0, 6.0),
            wind_xz_mps: Vec2::new(1.0, 2.0),
        };
        let all = |c, o, w| weather_patched(base, c, o, w);
        assert_eq!(all(None, None, None), base, "no field changes nothing");
        assert_eq!(all(Some(7.0), None, None).cloud_cover, 1.0);
        assert_eq!(all(Some(-2.0), None, None).cloud_cover, 0.0);
        let set = all(Some(0.5), Some([9.0, -9.0]), Some([0.0, 0.0]));
        assert_eq!(
            set,
            WeatherFrame {
                cloud_cover: 0.5,
                cloud_offset_xz: Vec2::new(9.0, -9.0),
                wind_xz_mps: Vec2::ZERO,
            }
        );
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(all(Some(bad), None, None), base, "cover {bad}");
            assert_eq!(all(None, Some([bad, 1.0]), None), base, "offset {bad}");
            assert_eq!(all(None, Some([1.0, bad]), None), base, "offset {bad}");
            assert_eq!(all(None, None, Some([1.0, bad])), base, "wind {bad}");
        }
        let mixed = all(Some(f32::NAN), Some([3.0, 4.0]), None);
        assert_eq!(mixed.cloud_offset_xz, Vec2::new(3.0, 4.0));
        assert_eq!(mixed.cloud_cover, 0.3, "a bad field skips only itself");
    }

    #[test]
    fn an_unchanged_set_weather_does_not_mark_the_frame_changed() {
        #[derive(Resource, Default)]
        struct Next(Option<f32>);
        #[derive(Resource, Default)]
        struct Seen(Vec<bool>);
        let mut app = App::new();
        app.insert_resource(WeatherFrame::default())
            .init_resource::<Next>()
            .init_resource::<Seen>()
            .add_systems(
                Update,
                (
                    |mut next: ResMut<Next>, mut w: ResMut<WeatherFrame>| {
                        cmd_set_weather(&mut w, next.0.take(), None, None);
                    },
                    |w: Res<WeatherFrame>, mut seen: ResMut<Seen>| seen.0.push(w.is_changed()),
                )
                    .chain(),
            );
        app.update();
        for cover in [Some(0.4), Some(0.4), None, Some(0.5)] {
            app.world_mut().resource_mut::<Next>().0 = cover;
            app.update();
        }
        assert_eq!(
            app.world().resource::<Seen>().0[1..],
            [true, false, false, true],
            "only a command that changes a value marks the frame changed"
        );
    }

    #[test]
    fn set_time_of_day_rejects_nan_hour() {
        let mut tod = TimeOfDay {
            hour: 7.0,
            auto: false,
            speed: DaySpeed::Off,
        };
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            cmd_set_time_of_day(&mut tod, Some(bad), Some(true), None);
            assert_eq!(tod.hour, 7.0, "{bad} leaves the hour alone");
            assert!(tod.auto, "the other fields still apply");
        }
    }

    #[test]
    fn the_play_state_reports_the_world_clock() {
        let mut p = serde_json::json!({});
        extend_play_time_of_day(
            &mut p,
            &TimeOfDay {
                hour: 6.25,
                auto: true,
                speed: DaySpeed::Min20,
            },
        );
        assert_eq!(
            p["time_of_day"],
            serde_json::json!({ "hour": 6.25, "auto": true, "speed": "min20" })
        );
    }

    #[test]
    fn rejects_an_unknown_tier_at_parse_time_with_the_command_index() {
        let e = parse_script(
            r#"[{"cmd":"camera","pos":[0,90,90],"look_at":[0,0,0]},{"cmd":"set_tier","tier":"max"}]"#,
        )
        .unwrap_err();
        assert!(
            e.starts_with("command 1:"),
            "error should name command index 1, got: {e}"
        );
        assert!(
            e.contains("unknown variant"),
            "error should name the bad value: {e}"
        );
    }

    #[test]
    fn parses_set_frame_cap_and_maps_it_to_a_cap() {
        use crate::frame_cap::FrameCap;
        let c = parse_script(
            r#"[{"cmd":"set_frame_cap","fps":60},{"cmd":"set_frame_cap","fps":null},
                {"cmd":"set_frame_cap","fps":0},{"cmd":"set_frame_cap","fps":75}]"#,
        )
        .unwrap();
        assert_eq!(c[0], Command::SetFrameCap { fps: Some(60) });
        assert_eq!(c[0].action(), None);
        let caps: Vec<_> = c
            .iter()
            .map(|c| match c {
                Command::SetFrameCap { fps } => FrameCap::from_fps(*fps),
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            caps,
            [
                Some(FrameCap(Some(60))),
                Some(FrameCap(None)),
                Some(FrameCap(None)),
                None
            ]
        );
        assert!(parse_script(r#"[{"cmd":"set_frame_cap","fps":-1}]"#).is_err());
    }

    #[test]
    fn parses_walk_step_sprint_with_the_old_jog_name_and_the_walk_speed() {
        let c = parse_script(
            r#"[{"cmd":"walk_step","forward":1,"right":0,"seconds":2,"sprint":true},
                {"cmd":"walk_step","forward":1,"right":0,"seconds":2,"jog":true},
                {"cmd":"walk_step","forward":-1,"right":0,"seconds":1},
                {"cmd":"set_walk_speed","speed":4.5}]"#,
        )
        .unwrap();
        let step = |sprint| Command::WalkStep {
            forward: 1.0,
            right: 0.0,
            seconds: 2.0,
            sprint,
        };
        assert_eq!(c[0], step(Some(true)));
        assert_eq!(c[1], step(Some(true)), "the old field name still parses");
        assert!(matches!(c[2], Command::WalkStep { sprint: None, .. }));
        assert_eq!(c[3], Command::SetWalkSpeed { speed: 4.5 });
        assert_eq!(c[3].action(), None);
    }

    #[test]
    fn parses_play_commands_into_actions() {
        let s = r#"[{"cmd":"select_tile","id":"forest"},{"cmd":"hover","q":1,"r":-2},
                    {"cmd":"rotate","dir":"cw"},{"cmd":"rotate","dir":"ccw"},
                    {"cmd":"level","dir":"up"},{"cmd":"level","dir":"down"},
                    {"cmd":"shape","dir":"next"},{"cmd":"shape","dir":"prev"},
                    {"cmd":"place","q":1,"r":0},{"cmd":"replace","q":1,"r":0},
                    {"cmd":"undo"},{"cmd":"redo"},
                    {"cmd":"bulldoze","q":0,"r":1},{"cmd":"set_tool","mode":"bulldoze"},
                    {"cmd":"toggle","what":"inventory"},{"cmd":"toggle","what":"photo"},
                    {"cmd":"toggle","what":"bulldoze"}]"#;
        let actions: Vec<_> = parse_script(s)
            .unwrap()
            .iter()
            .map(|c| c.action().expect("play command"))
            .collect();
        assert_eq!(
            actions,
            [
                Action::SelectTile("forest".into()),
                Action::Hover(Some(Axial::new(1, -2))),
                Action::Rotate(RotateDir::Forward),
                Action::Rotate(RotateDir::Back),
                Action::Level(LevelDir::Up),
                Action::Level(LevelDir::Down),
                Action::Shape(RotateDir::Forward),
                Action::Shape(RotateDir::Back),
                Action::Place(Axial::new(1, 0)),
                Action::Replace(Axial::new(1, 0)),
                Action::Undo,
                Action::Redo,
                Action::Bulldoze(Axial::new(0, 1)),
                Action::SetTool(Tool::Bulldoze),
                Action::ToggleInventory,
                Action::TogglePhoto,
                Action::ToggleBulldoze,
            ]
        );
        assert_eq!(Command::Exit.action(), None);
        assert_eq!(Command::Wait { frames: 1 }.action(), None);
    }

    #[test]
    fn bad_play_commands_fail_at_parse_time() {
        for bad in [
            r#"[{"cmd":"rotate","dir":"left"}]"#,
            r#"[{"cmd":"level","dir":"sideways"}]"#,
            r#"[{"cmd":"shape","dir":"up"}]"#,
            r#"[{"cmd":"set_tool","mode":"shovel"}]"#,
            r#"[{"cmd":"place","q":1}]"#,
            r#"[{"cmd":"hover","q":"a","r":0}]"#,
            r#"[{"cmd":"toggle","what":"map"}]"#,
        ] {
            assert!(parse_script(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn unknown_command_reports_index() {
        let e = parse_script(r#"[{"cmd":"wait","frames":1},{"cmd":"explode"}]"#).unwrap_err();
        assert!(e.contains("1"), "{e}");
    }

    #[test]
    fn malformed_json_is_error_not_panic() {
        assert!(parse_script("not json").is_err());
        assert!(
            parse_script(r#"{"cmd":"exit"}"#).is_err(),
            "top level must be an array"
        );
    }

    #[test]
    fn play_view_reports_focus_and_zoom() {
        let t =
            Transform::from_xyz(30.0, 60.0, 80.0).looking_at(Vec3::new(30.0, 0.0, 0.0), Vec3::Y);
        let mut p = serde_json::json!({});
        extend_play_view(&mut p, Some(&t));
        assert_eq!(p["focus"], serde_json::json!([30.0, 0.0, 0.0]));
        assert_eq!(p["zoom"], serde_json::json!(100.0));
        extend_play_view(&mut p, None);
        assert!(p["focus"].is_null() && p["zoom"].is_null());
    }

    /// The overlay restores a viewer's camera by sending `camera` with `pos` on the orbit and
    /// `look_at` at its focus, computed from `play.orbit`: that must give back the same pose.
    #[test]
    fn play_orbit_round_trips_through_the_camera_command() {
        let t = crate::camera::place(Vec3::new(-40.0, 0.0, 25.0), -2.1, 0.6, 333.0);
        let mut p = serde_json::json!({});
        extend_play_orbit(&mut p, Some(&t));
        let o = &p["orbit"];
        let f = |v: &serde_json::Value| v.as_f64().unwrap();
        let (yaw, pitch, dist) = (f(&o["yaw"]), f(&o["pitch"]), f(&o["distance"]));
        let focus: Vec<f64> = o["focus"].as_array().unwrap().iter().map(f).collect();
        assert!(
            (yaw + 2.1).abs() < 1e-4 && (pitch - 0.6).abs() < 1e-4 && (dist - 333.0).abs() < 1e-2
        );
        let pos = [
            focus[0] + pitch.cos() * yaw.sin() * dist,
            focus[1] + pitch.sin() * dist,
            focus[2] + pitch.cos() * yaw.cos() * dist,
        ];
        let cmd = serde_json::json!([{ "cmd": "camera", "pos": pos, "look_at": focus }]);
        let Command::Camera { pos, look_at } = parse_script(&cmd.to_string()).unwrap()[0] else {
            panic!("not a camera command");
        };
        let back = Transform::from_translation(pos.into()).looking_at(look_at.into(), Vec3::Y);
        let (a, b) = (
            crate::persist::camera_state(&t),
            crate::persist::camera_state(&back),
        );
        assert!((Vec3::from_array(a.focus) - Vec3::from_array(b.focus)).length() < 1e-3);
        assert!((a.yaw - b.yaw).abs() < 1e-5 && (a.pitch - b.pitch).abs() < 1e-5);
        assert!((a.distance - b.distance).abs() < 1e-3);
        extend_play_orbit(&mut p, None);
        assert!(p["orbit"].is_null());
    }

    #[test]
    fn parses_the_debug_command_with_omitted_switches() {
        let c =
            parse_script(r#"[{"cmd":"debug","lod_tint":true,"force_lod":"2"},{"cmd":"debug"}]"#)
                .unwrap();
        assert_eq!(
            c[0],
            Command::Debug {
                lod_tint: Some(true),
                force_lod: Some(ForceLod::L2),
                perf: None,
                grid: None,
                sockets: None,
                colliders: None,
                scatter: None,
                networks: None,
            }
        );
        assert_eq!(c[0].action(), None);
        assert!(matches!(c[1], Command::Debug { lod_tint: None, .. }));
    }

    #[test]
    fn queue_runs_in_order() {
        let q = CommandQueue::scripted([Command::Wait { frames: 2 }, Command::Exit]);
        assert_eq!(q.items.len(), 2);
        assert_eq!(q.items.front(), Some(&Command::Wait { frames: 2 }));
    }

    /// Nothing after a screenshot runs, and live input stays ignored, until its capture is stored.
    #[test]
    fn queue_holds_behind_a_held_screenshot() {
        let shot = Command::Screenshot { name: "a".into() };
        let mut q = CommandQueue::scripted([shot.clone(), Command::Exit]);
        assert_eq!(q.next(false), Some(shot));
        for _ in 0..3 {
            assert_eq!(q.next(true), None);
        }
        assert_eq!(q.next(false), Some(Command::Exit));
        assert!(!q.owns_input());
        assert_eq!(q.next(true), None);
        assert!(q.owns_input(), "a held last screenshot still owns input");
        assert_eq!(q.next(false), None);
        assert!(!q.owns_input());
    }
}
