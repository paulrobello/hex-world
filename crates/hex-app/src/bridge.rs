//! wasm-bindgen exports behind window.hexWorld. Shared state is written by Bevy systems.
use std::collections::VecDeque;
use std::sync::Mutex;

use bevy::math::{Mat4, Vec2, Vec3};
use hex_core::{Axial, HEX_RADIUS};

pub static READY: Mutex<bool> = Mutex::new(false);
/// Game events as JSON objects, oldest first, drained by `hex_world_events` (`hexWorld.events()`).
pub static EVENTS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
pub static STATE_JSON: Mutex<StatePublication> = Mutex::new(StatePublication::new());
pub static DIAG_JSON: Mutex<String> = Mutex::new(String::new());
/// Serialized fields are retained once. The private wasm transport drains only changed fields,
/// while native dumps assemble the complete public snapshot on demand.
pub struct StatePublication {
    state: std::collections::BTreeMap<String, String>,
    play: std::collections::BTreeMap<String, String>,
    dirty: std::collections::BTreeMap<String, String>,
    dirty_play: std::collections::BTreeMap<String, String>,
}

impl StatePublication {
    pub const fn new() -> Self {
        Self {
            state: std::collections::BTreeMap::new(),
            play: std::collections::BTreeMap::new(),
            dirty: std::collections::BTreeMap::new(),
            dirty_play: std::collections::BTreeMap::new(),
        }
    }

    pub fn set_raw(&mut self, key: &str, json: &str) {
        if self.state.get(key).map(String::as_str) != Some(json) {
            self.set(key, json.into());
        }
    }

    pub fn set(&mut self, key: &str, json: String) {
        if self.state.get(key) == Some(&json) {
            return;
        }
        if key == "play" {
            self.play.clear();
            self.dirty_play.clear();
        }
        self.state.insert(key.into(), json.clone());
        self.dirty.insert(key.into(), json);
    }

    pub fn set_play(&mut self, key: &str, json: String) {
        if self.play.get(key) == Some(&json) {
            return;
        }
        self.play.insert(key.into(), json.clone());
        self.dirty_play.insert(key.into(), json);
    }

    fn object(fields: &std::collections::BTreeMap<String, String>) -> String {
        let mut json = String::from("{");
        for (i, (key, value)) in fields.iter().enumerate() {
            if i > 0 {
                json.push(',');
            }
            json.push_str(&serde_json::to_string(key).unwrap());
            json.push(':');
            json.push_str(value);
        }
        json.push('}');
        json
    }

    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn take_patch(&mut self) -> String {
        if self.dirty.is_empty() && self.dirty_play.is_empty() {
            return String::new();
        }
        let dirty = std::mem::take(&mut self.dirty);
        let dirty_play = std::mem::take(&mut self.dirty_play);
        format!(
            "{{\"state\":{},\"play\":{}}}",
            Self::object(&dirty),
            Self::object(&dirty_play)
        )
    }

    pub fn snapshot(&self) -> String {
        let mut fields = self
            .state
            .iter()
            .map(|(k, v)| {
                let value = if k == "play" && v == "{}" {
                    Self::object(&self.play)
                } else {
                    v.clone()
                };
                format!("{}:{value}", serde_json::to_string(k).unwrap())
            })
            .collect::<Vec<_>>();
        fields.sort();
        format!("{{{}}}", fields.join(","))
    }
}

#[cfg(test)]
mod publication_tests {
    use super::StatePublication;
    use serde_json::{Value, json};

    #[test]
    fn publication_coalesces_changes_and_keeps_a_full_native_snapshot() {
        let mut state = StatePublication::new();
        assert_eq!(state.take_patch(), "");
        state.set("frames", "1".into());
        state.set("play", "{}".into());
        state.set_play("tiles", "[{\"q\":0}]".into());
        state.set_play("focus", "[0,0,0]".into());
        let first: Value = serde_json::from_str(&state.take_patch()).unwrap();
        assert_eq!(first["play"]["tiles"], json!([{ "q": 0 }]));
        assert_eq!(state.take_patch(), "");
        state.set_play("tiles", "[{\"q\":0}]".into());
        state.set_play("focus", "[1,0,0]".into());
        state.set("frames", "2".into());
        state.set("frames", "3".into());
        let patch: Value = serde_json::from_str(&state.take_patch()).unwrap();
        assert!(patch["play"].get("tiles").is_none());
        assert_eq!(patch["play"]["focus"], json!([1, 0, 0]));
        assert_eq!(patch["state"]["frames"], 3);
        let full: Value = serde_json::from_str(&state.snapshot()).unwrap();
        assert_eq!(full["play"]["tiles"], json!([{ "q": 0 }]));
        assert_eq!(full["play"]["focus"], json!([1, 0, 0]));
        assert_eq!(full["frames"], 3);
    }

    #[test]
    fn scenario_changes_replace_play_instead_of_reviving_stale_fields() {
        let mut state = StatePublication::new();
        state.set("play", "{}".into());
        state.set_play("tiles", "[]".into());
        state.take_patch();
        state.set("play", "null".into());
        let full: Value = serde_json::from_str(&state.snapshot()).unwrap();
        assert!(full["play"].is_null());
        state.set("play", "{}".into());
        state.set_play("tiles", "[]".into());
        let patch: Value = serde_json::from_str(&state.take_patch()).unwrap();
        assert_eq!(patch["play"]["tiles"], json!([]));
    }
}

/// The game camera as of the last frame, for `hexWorld.cellRect` (the UI overlay's anchors).
pub static VIEW: Mutex<Option<View>> = Mutex::new(None);

/// What projecting a world point to CSS pixels needs: the camera's clip-from-world matrix and its
/// viewport in logical pixels (the canvas fills the page, so logical pixels are CSS pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub clip_from_world: Mat4,
    pub origin: Vec2,
    pub size: Vec2,
}

/// Height of the upper corners projected for a cell on level 0: about a placed tile's cap.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const CELL_TOP: f32 = 2.0;

/// The screen rectangle `[left, top, right, bottom]` (CSS px) around `cell`'s hex on `level`, from
/// the ground up to cap height, both lifted by `level * LEVEL_STEP`, the top by a further
/// `rise * LEVEL_STEP` for a tile whose highest corner stands `rise` levels above its own level
/// (a hillside's tag then sits at its high side); `None` when any corner is behind the camera.
/// Natively only the tests call it.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn cell_rect(view: &View, cell: Axial, level: u8, rise: u8) -> Option<[f32; 4]> {
    let [cx, cz] = cell.to_world(HEX_RADIUS);
    let lift = f32::from(level) * hex_core::LEVEL_STEP;
    let top = CELL_TOP + f32::from(level + rise) * hex_core::LEVEL_STEP;
    let mut rect = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for i in 0..6 {
        let a = (30.0 + 60.0 * i as f32).to_radians();
        for h in [lift, top] {
            let p = Vec3::new(cx + HEX_RADIUS * a.cos(), h, cz + HEX_RADIUS * a.sin());
            let clip = view.clip_from_world * p.extend(1.0);
            if clip.w <= 1e-4 {
                return None;
            }
            let ndc = clip.truncate() / clip.w;
            let sx = view.origin.x + (ndc.x + 1.0) * 0.5 * view.size.x;
            let sy = view.origin.y + (1.0 - ndc.y) * 0.5 * view.size.y;
            rect = [
                rect[0].min(sx),
                rect[1].min(sy),
                rect[2].max(sx),
                rect[3].max(sy),
            ];
        }
    }
    Some(rect)
}

#[cfg(target_arch = "wasm32")]
mod exports {
    use hex_play_state::locked;
    use wasm_bindgen::prelude::*;

    use crate::{capture, control};

    #[wasm_bindgen]
    pub fn hex_world_ready() -> bool {
        *locked(&super::READY)
    }

    #[wasm_bindgen]
    pub fn hex_world_state_json() -> String {
        locked(&super::STATE_JSON).take_patch()
    }

    #[wasm_bindgen]
    pub fn hex_world_diag_json() -> String {
        let s = locked(&super::DIAG_JSON);
        if s.is_empty() { "{}".into() } else { s.clone() }
    }

    /// Drains the game event queue as a JSON array (`[]` when empty).
    #[wasm_bindgen]
    pub fn hex_world_events() -> String {
        let drained: Vec<String> = locked(&super::EVENTS).drain(..).collect();
        format!("[{}]", drained.join(","))
    }

    /// `[left, top, right, bottom]` in CSS pixels around cell `(q, r)` standing on `level`, or
    /// `null` before the camera exists or when the cell is behind it.
    #[wasm_bindgen]
    pub fn hex_world_cell_rect(q: i32, r: i32, level: u8, rise: u8) -> String {
        let view = *locked(&super::VIEW);
        match view.and_then(|v| super::cell_rect(&v, hex_core::Axial::new(q, r), level, rise)) {
            Some(r) => format!("[{},{},{},{}]", r[0], r[1], r[2], r[3]),
            None => "null".into(),
        }
    }

    /// Enqueues one command object or an array of them. Returns false and logs on a parse error.
    #[wasm_bindgen]
    pub fn hex_world_cmd(json: &str) -> bool {
        let parsed = if json.trim_start().starts_with('{') {
            control::parse_script(&format!("[{json}]"))
        } else {
            control::parse_script(json)
        };
        match parsed {
            Ok(cmds) => {
                locked(&control::INBOX).extend(cmds);
                true
            }
            Err(e) => {
                web_sys::console::error_1(&format!("hexWorld.cmd: {e}").into());
                false
            }
        }
    }

    /// Commands `hex_world_cmd` took that no frame has drained into the command queue yet.
    #[wasm_bindgen]
    pub fn hex_world_inbox_len() -> usize {
        locked(&control::INBOX).len()
    }

    /// Queues a screenshot behind any pending commands; poll `hex_world_take_shot` for the result.
    #[wasm_bindgen]
    pub fn hex_world_screenshot(name: String) {
        locked(&capture::SHOTS).retain(|(n, _)| *n != name);
        locked(&control::INBOX).push(control::Command::Screenshot { name });
    }

    /// Removes and returns the PNG data URL for `name` once the capture has landed.
    #[wasm_bindgen]
    pub fn hex_world_take_shot(name: String) -> Option<String> {
        let mut shots = locked(&capture::SHOTS);
        let i = shots.iter().position(|(n, _)| *n == name)?;
        Some(shots.remove(i).1)
    }

    /// The `.hexworld` bytes of the `save` command tagged `tag` (a `Uint8Array`), once its `saved`
    /// event has fired; `undefined` before that or after they were taken. Bytes travel as typed
    /// arrays beside the JSON command bridge, never as base64.
    #[wasm_bindgen]
    pub fn hex_world_take_save(tag: String) -> Option<Vec<u8>> {
        crate::persist::take_save(&tag)
    }

    /// The `.hexworld` bytes of the world as of the last frame (a `Uint8Array`), at once, for a
    /// page hide that cannot wait a frame for a `save` command. `volumes` is an optional
    /// `Float32Array` of master, music, sfx, ambience and ui; `undefined` before the first frame.
    #[wasm_bindgen]
    pub fn hex_world_save_now(volumes: Option<Vec<f32>>) -> Option<Vec<u8>> {
        let volumes = volumes.and_then(|v| match v[..] {
            [master, music, sfx, ambience, ui] => Some(crate::persist::Volumes {
                master,
                music,
                sfx,
                ambience,
                ui,
            }),
            _ => None,
        });
        crate::persist::save_now(volumes)
    }

    /// Validates `.hexworld` bytes (a `Uint8Array`) and queues their load behind every command
    /// already sent. Returns JSON: `{"ok":true,"tiles":n,"version":v}`, or
    /// `{"ok":false,"code":..,"reason":..,"version":..}` with a `loadRefused` event and no change.
    #[wasm_bindgen]
    pub fn hex_world_load(bytes: &[u8]) -> String {
        crate::persist::load_result_json(&crate::persist::request_load(bytes))
    }

    /// Decodes `.hexworld` bytes (a `Uint8Array`) without loading them, for the import preview:
    /// the file's version, the newest version this build reads, and its tiles, or the refusal.
    #[wasm_bindgen]
    pub fn hex_world_inspect(bytes: &[u8]) -> String {
        crate::persist::inspect_json(bytes)
    }
}

/// The bridge contract the web UI overlay is typed against (`web/ui/src/bridge-schema.json`):
/// command and event names with their fields, enum spellings, the `hex_world_*` wasm export names
/// the shim drives, the `play` state keys, and the tile catalog with its socket table.
/// `make ui-schema` rewrites the file;
/// `web/ui/test/bridge-sync.test.ts` checks the TypeScript side against it.
#[cfg(test)]
mod schema {
    use std::collections::BTreeMap;

    use bevy::camera::CameraProjection;
    use bevy::prelude::{GlobalTransform, PerspectiveProjection, Transform, Vec2, Vec3};
    use hex_core::{Axial, EdgeStatus, HEX_RADIUS, Refusal, SocketKind, TileCatalog};
    use serde_json::{Value, json};

    use super::{View, cell_rect};
    use crate::actions::{Action, Tool};
    use crate::control::{Command, LevelStep, ShapeStep, Spin, Toggle, parse_script};
    use crate::game::{GameEvent, GameState};

    const SCHEMA_PATH: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/ui/src/bridge-schema.json"
    );
    const COMMITTED: &str = include_str!("../../../web/ui/src/bridge-schema.json");

    /// The variant names serde accepts for an enum, read from its "unknown variant" error.
    fn serde_variants<T: serde::de::DeserializeOwned + std::fmt::Debug>(
        probe: &str,
    ) -> Vec<String> {
        let e = serde_json::from_str::<T>(probe).unwrap_err().to_string();
        let list = e
            .split("expected")
            .nth(1)
            .unwrap_or_else(|| panic!("no variant list in {e}"));
        let mut v: Vec<String> = list
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect();
        v.sort();
        v
    }

    /// One sample of every command (the tags must match serde's own variant list).
    const COMMAND_SAMPLES: &[&str] = &[
        r#"{"cmd":"camera","pos":[0,90,90],"look_at":[0,0,0]}"#,
        r#"{"cmd":"screenshot","name":"a"}"#,
        r#"{"cmd":"wait","frames":1}"#,
        r#"{"cmd":"scenario","name":"play"}"#,
        r#"{"cmd":"tilt","on":true,"strength":0.5}"#,
        r#"{"cmd":"dump_state","name":"s"}"#,
        r#"{"cmd":"set_tier","tier":"low"}"#,
        r#"{"cmd":"set_grade","grade":"rich-1"}"#,
        r#"{"cmd":"set_grass","density":1.2}"#,
        r#"{"cmd":"set_grass_distance","scale":2}"#,
        r#"{"cmd":"set_reduced_motion","on":true}"#,
        r#"{"cmd":"set_car_cap","cap":1}"#,
        r#"{"cmd":"set_frame_cap","fps":60}"#,
        r#"{"cmd":"set_time_of_day","hour":21.5,"auto":true,"speed":"min5"}"#,
        r#"{"cmd":"set_weather","cover":0.6,"offset":[120,-75],"wind":[0,0],"rain":0.6,"snow":0.5,"fog":0.3,"storm":1,"wetness":0.4,"snow_lying":0.5,"lightning":false}"#,
        r#"{"cmd":"set_season","season":"winter","turn":true,"auto":true,"length":"min5"}"#,
        r#"{"cmd":"set_season_look","snow_cover":0.6,"grass_press":0.5,"tint":1.2}"#,
        r#"{"cmd":"erupt","q":0,"r":3,"at":5,"hold":true}"#,
        r#"{"cmd":"exit"}"#,
        r#"{"cmd":"select_tile","id":"meadow"}"#,
        r#"{"cmd":"hover","q":1,"r":0}"#,
        r#"{"cmd":"rotate","dir":"cw"}"#,
        r#"{"cmd":"level","dir":"up"}"#,
        r#"{"cmd":"shape","dir":"next"}"#,
        r#"{"cmd":"place","q":1,"r":0,"level":1}"#,
        r#"{"cmd":"pin","q":1,"r":0}"#,
        r#"{"cmd":"unpin"}"#,
        r#"{"cmd":"replace","q":1,"r":0}"#,
        r#"{"cmd":"undo"}"#,
        r#"{"cmd":"redo"}"#,
        r#"{"cmd":"bulldoze","q":1,"r":0}"#,
        r#"{"cmd":"set_tool","mode":"bulldoze"}"#,
        r#"{"cmd":"toggle","what":"inventory"}"#,
        r#"{"cmd":"photo","dof":"tilt","focus":64,"aperture":2.8,"exposure":0.3,"fov":50,"roll":0,"pause_agents":true,"filter":"mono","filter_strength":1,"vignette":0.5,"vignette_softness":0.5,"grain":0.2,"aberration":0.1,"focus_at":[0.5,0.62]}"#,
        r#"{"cmd":"photo_export","scale":2,"name":"hex-world"}"#,
        r#"{"cmd":"save","tag":"autosave","path":null,"volumes":{"master":0.8,"music":0.55,"sfx":0.75,"ambience":0.7,"ui":0.5}}"#,
        r#"{"cmd":"load","path":null}"#,
        r#"{"cmd":"new_world"}"#,
        r#"{"cmd":"walk","on":true,"pointer_lock":false}"#,
        r#"{"cmd":"walk_to","x":4,"z":-2,"heading":90,"pitch":-5}"#,
        r#"{"cmd":"walk_step","forward":1,"right":0,"seconds":2,"sprint":false}"#,
        r#"{"cmd":"set_walk_speed","speed":4.2}"#,
        r#"{"cmd":"walk_look","heading":180,"pitch":0}"#,
        r#"{"cmd":"ride","on":true}"#,
        r#"{"cmd":"ride_look","yaw":-90,"pitch":0}"#,
        r#"{"cmd":"drive","throttle":1,"brake":0,"exit":"left"}"#,
        r#"{"cmd":"turn_round"}"#,
        r#"{"cmd":"horn"}"#,
        r#"{"cmd":"helm","ahead":1,"turn":-0.5}"#,
        r#"{"cmd":"set_car_paint","paint":"red"}"#,
        r#"{"cmd":"debug","lod_tint":true,"force_lod":"auto","perf":true,"grid":false,"sockets":false,"colliders":false,"scatter":false,"networks":false}"#,
    ];

    /// Exhaustive on purpose: a new command fails to compile here until it has a sample above.
    fn command_tag(c: &Command) -> &'static str {
        match c {
            Command::Camera { .. } => "camera",
            Command::Screenshot { .. } => "screenshot",
            Command::Wait { .. } => "wait",
            Command::Scenario { .. } => "scenario",
            Command::Tilt { .. } => "tilt",
            Command::DumpState { .. } => "dump_state",
            Command::SetTier { .. } => "set_tier",
            Command::SetGrade { .. } => "set_grade",
            Command::SetGrass { .. } => "set_grass",
            Command::SetGrassDistance { .. } => "set_grass_distance",
            Command::SetReducedMotion { .. } => "set_reduced_motion",
            Command::SetCarCap { .. } => "set_car_cap",
            Command::SetFrameCap { .. } => "set_frame_cap",
            Command::SetTimeOfDay { .. } => "set_time_of_day",
            Command::SetWeather { .. } => "set_weather",
            Command::SetSeason { .. } => "set_season",
            Command::SetSeasonLook { .. } => "set_season_look",
            Command::Erupt { .. } => "erupt",
            Command::Exit => "exit",
            Command::SelectTile { .. } => "select_tile",
            Command::Hover { .. } => "hover",
            Command::Rotate { .. } => "rotate",
            Command::Level { .. } => "level",
            Command::Shape { .. } => "shape",
            Command::Place { .. } => "place",
            Command::Pin { .. } => "pin",
            Command::Unpin => "unpin",
            Command::Replace { .. } => "replace",
            Command::Undo => "undo",
            Command::Redo => "redo",
            Command::Bulldoze { .. } => "bulldoze",
            Command::SetTool { .. } => "set_tool",
            Command::Toggle { .. } => "toggle",
            Command::Photo { .. } => "photo",
            Command::PhotoExport { .. } => "photo_export",
            Command::Save { .. } => "save",
            Command::Load { .. } => "load",
            Command::NewWorld => "new_world",
            Command::Walk { .. } => "walk",
            Command::WalkTo { .. } => "walk_to",
            Command::WalkStep { .. } => "walk_step",
            Command::SetWalkSpeed { .. } => "set_walk_speed",
            Command::WalkLook { .. } => "walk_look",
            Command::Ride { .. } => "ride",
            Command::RideLook { .. } => "ride_look",
            Command::Drive { .. } => "drive",
            Command::TurnRound => "turn_round",
            Command::Helm { .. } => "helm",
            Command::Horn => "horn",
            Command::SetCarPaint { .. } => "set_car_paint",
            Command::Debug { .. } => "debug",
        }
    }

    fn commands() -> BTreeMap<String, Vec<String>> {
        let mut out = BTreeMap::new();
        for s in COMMAND_SAMPLES {
            let cmd = &parse_script(&format!("[{s}]")).unwrap()[0];
            let v: Value = serde_json::from_str(s).unwrap();
            let tag = v["cmd"].as_str().unwrap();
            assert_eq!(command_tag(cmd), tag, "sample {s}");
            let mut fields: Vec<String> = v
                .as_object()
                .unwrap()
                .keys()
                .filter(|k| *k != "cmd")
                .cloned()
                .collect();
            fields.sort();
            assert!(
                out.insert(tag.to_owned(), fields).is_none(),
                "duplicate sample {tag}"
            );
        }
        let tags: Vec<String> = out.keys().cloned().collect();
        assert_eq!(
            tags,
            serde_variants::<Command>(r#"{"cmd":"__none__"}"#),
            "a command lacks a sample"
        );
        out
    }

    /// One sample of every event. The exhaustive match below forces a sample for a new variant.
    fn event_samples() -> Vec<GameEvent> {
        let samples = vec![
            GameEvent::TilePlaced {
                q: 1,
                r: 0,
                tile: "meadow".into(),
                rotation: 0,
                level: 1,
            },
            GameEvent::PlacementRefused {
                q: 1,
                r: 0,
                tile: "ocean".into(),
                rotation: 0,
                level: 0,
                reason: "edges [3] do not fit".into(),
                code: None,
            },
            GameEvent::TileBulldozed {
                q: 1,
                r: 0,
                tile: "meadow".into(),
            },
            GameEvent::BulldozeRefused {
                q: 1,
                r: 0,
                reason: "no tile here".into(),
            },
            GameEvent::TileReplaced {
                q: 1,
                r: 0,
                tile: "forest".into(),
                rotation: 2,
                level: 1,
                replaced: "meadow".into(),
            },
            GameEvent::Undone,
            GameEvent::Redone,
            GameEvent::TileSelected {
                tile: "meadow".into(),
            },
            GameEvent::GhostRotated {
                rotation: 1,
                level: 1,
                valid: true,
            },
            GameEvent::HoverChanged {
                cell: Some(Axial::new(1, 0)),
            },
            GameEvent::PinChanged {
                cell: Some(Axial::new(1, 0)),
            },
            GameEvent::ToolChanged { mode: Tool::Place },
            GameEvent::InventoryToggled { open: true },
            GameEvent::PhotoModeToggled { on: true },
            GameEvent::ActionRefused {
                action: "undo",
                reason: "nothing to undo".into(),
            },
            GameEvent::RiseStage {
                q: 1,
                r: 0,
                tile: "meadow".into(),
                stage: "column",
                skipped: false,
            },
            GameEvent::CarPulledOut {
                id: 3,
                q: -2,
                r: 1,
                x: -41.57,
                z: 24.0,
            },
            GameEvent::CarParked {
                id: 3,
                q: 3,
                r: -1,
                x: 69.28,
                z: -24.0,
            },
            GameEvent::PhotoExported {
                name: "hex-world".into(),
                width: 2880,
                height: 1800,
            },
            GameEvent::PhotoExportFailed {
                name: "hex-world".into(),
                reason: "too large".into(),
            },
            GameEvent::Saved {
                tag: Some("autosave".into()),
                tiles: 2,
                bytes: 120,
            },
            GameEvent::Loaded {
                tiles: 2,
                version: 1,
                settings: Some(crate::persist::SettingsJson {
                    quality: "auto",
                    tilt_shift: true,
                    tilt_shift_strength: 0.5,
                    volumes: crate::persist::SavedSettings::default().volumes.into(),
                }),
            },
            GameEvent::LoadRefused {
                code: "bad_magic",
                reason: "not a .hexworld file".into(),
                version: None,
            },
            GameEvent::WalkModeToggled { on: true },
            GameEvent::TrainDeparted {
                id: 1,
                x: -27.71,
                z: -24.0,
            },
            GameEvent::TrainAtLineEnd {
                id: 1,
                x: 37.07,
                z: 0.0,
            },
            GameEvent::BoatStroke {
                id: 0,
                x: 3.5,
                z: 20.1,
            },
            GameEvent::SailFlap {
                id: 3,
                x: -40.2,
                z: 8.0,
            },
            GameEvent::ShipEngine {
                id: 1 << 40,
                x: 175.0,
                z: 38.5,
            },
            GameEvent::ShipHorn {
                id: 1 << 40,
                x: 175.0,
                z: 38.5,
            },
            GameEvent::Thunder { storm: 0.8 },
            GameEvent::Eruption {
                q: 0,
                r: -3,
                x: -41.57,
                z: -72.0,
                phase: "burst",
            },
        ];
        let mut seen = [false; 32];
        for e in &samples {
            let i = match e {
                GameEvent::TilePlaced { .. } => 0,
                GameEvent::PlacementRefused { .. } => 1,
                GameEvent::TileBulldozed { .. } => 2,
                GameEvent::BulldozeRefused { .. } => 3,
                GameEvent::Undone => 4,
                GameEvent::Redone => 5,
                GameEvent::TileSelected { .. } => 6,
                GameEvent::GhostRotated { .. } => 7,
                GameEvent::HoverChanged { .. } => 8,
                GameEvent::ToolChanged { .. } => 9,
                GameEvent::InventoryToggled { .. } => 10,
                GameEvent::PhotoModeToggled { .. } => 11,
                GameEvent::ActionRefused { .. } => 12,
                GameEvent::RiseStage { .. } => 13,
                GameEvent::PhotoExported { .. } => 14,
                GameEvent::PhotoExportFailed { .. } => 15,
                GameEvent::Saved { .. } => 16,
                GameEvent::Loaded { .. } => 17,
                GameEvent::LoadRefused { .. } => 18,
                GameEvent::PinChanged { .. } => 19,
                GameEvent::CarPulledOut { .. } => 20,
                GameEvent::CarParked { .. } => 21,
                GameEvent::TileReplaced { .. } => 22,
                GameEvent::WalkModeToggled { .. } => 23,
                GameEvent::TrainDeparted { .. } => 24,
                GameEvent::TrainAtLineEnd { .. } => 25,
                GameEvent::BoatStroke { .. } => 26,
                GameEvent::SailFlap { .. } => 27,
                GameEvent::Thunder { .. } => 28,
                GameEvent::Eruption { .. } => 29,
                GameEvent::ShipEngine { .. } => 30,
                GameEvent::ShipHorn { .. } => 31,
            };
            seen[i] = true;
        }
        assert!(seen.iter().all(|s| *s), "an event variant lacks a sample");
        samples
    }

    fn keys(v: &Value) -> Vec<String> {
        let mut k: Vec<String> = v.as_object().expect("an object").keys().cloned().collect();
        k.sort();
        k
    }

    fn events() -> BTreeMap<String, Vec<String>> {
        event_samples()
            .iter()
            .map(|e| {
                let v = serde_json::to_value(e).unwrap();
                let tag = v["type"].as_str().unwrap().to_owned();
                (tag, keys(&v).into_iter().filter(|k| k != "type").collect())
            })
            .collect()
    }

    fn edge_status_names() -> Vec<String> {
        let mut v: Vec<String> = [
            EdgeStatus::Compatible,
            EdgeStatus::Incompatible,
            EdgeStatus::Neutral,
        ]
        .iter()
        .map(|s| {
            serde_json::to_value(s)
                .unwrap()
                .as_str()
                .unwrap()
                .to_owned()
        })
        .collect();
        v.sort();
        assert_eq!(v, serde_variants::<EdgeStatus>(r#""__none__""#));
        v
    }

    /// The ghost's flow directions (`hex_core::FlowDir`, RQ11 O2), exhaustive so a new one reaches
    /// this file.
    fn flow_dir_names() -> Vec<String> {
        use hex_core::FlowDir;
        [FlowDir::In, FlowDir::Out]
            .iter()
            .map(|d| {
                match d {
                    FlowDir::In | FlowDir::Out => {}
                }
                serde_json::to_value(d)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .to_owned()
            })
            .collect()
    }

    /// The `play` object as `publish_state` builds it (game, cars, rise) with every optional part
    /// filled: a ghost, a bulldoze target, a result, a rising tile.
    fn play_shapes() -> Value {
        let mut g = GameState::new(1);
        g.apply(Action::SelectTile("meadow".into()));
        g.apply(Action::Place(Axial::new(1, 0)));
        g.apply(Action::Hover(Some(Axial::new(-1, 0))));
        let mut place = g.state_json();
        crate::sim::CarSim::new(&g.world, &g.catalog).extend_state(&mut place);
        let rising = vec![(Axial::new(1, 0), "meadow".to_owned(), "column", 0.25)];
        crate::control::extend_play_rise(&mut place, rising, false);
        let view = Transform::from_xyz(0.0, 60.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y);
        crate::control::extend_play_view(&mut place, Some(&view));
        crate::control::extend_play_time_of_day(&mut place, &Default::default());
        crate::control::extend_play_weather(
            &mut place,
            crate::control::weather_json(None, None, None),
        );
        crate::control::extend_play_orbit(&mut place, Some(&view));
        place["volcanoes"] = hex_play::volcano::Volcanoes::sample().state_json();
        place["folk"] = hex_play::folk::Folk::sample().state_json();
        g.apply(Action::SetTool(Tool::Bulldoze));
        g.apply(Action::Hover(Some(Axial::new(1, 0))));
        let bulldoze = g.state_json();
        let mut photo = crate::photo::state_json(
            &crate::photo::PhotoSettings::default(),
            &crate::photo::PhotoSession::default(),
            &crate::photo::PhotoExports::default(),
            &crate::photo::PhotoFocus {
                point: Some(Vec3::ZERO),
                hit: Some("tree"),
                ..Default::default()
            },
            false,
            0,
            None,
        );
        crate::photo_fx::extend_state(&mut photo, &Default::default(), false);
        let grade = crate::control::grade_json(hex_render::Grade::default());
        let grass: Value = serde_json::from_str(&hex_play::play::grass::report(
            &Default::default(),
            Default::default(),
            Default::default(),
            "on",
            0,
        ))
        .unwrap();
        let walk = crate::walk::state_json(
            &crate::walk::WalkSession {
                driving: Some(crate::drive::DriveState {
                    junctions: vec![Default::default()],
                    ..Default::default()
                }),
                boat: Some(Default::default()),
                ..Default::default()
            },
            &hex_play::walk::WalkGround::default(),
        );
        json!({
            "frame_cap": keys(&crate::frame_cap::FrameCap(Some(60)).json()),
            "walk": keys(&walk),
            "driving": keys(&walk["driving"]),
            "boat": keys(&walk["boat"]),
            "junction_ahead": keys(&walk["driving"]["junctions"][0]),
            "grade": keys(&grade),
            "grass": keys(&grass),
            "grade_preset": keys(&grade["presets"][0]),
            "play": keys(&place),
            "ghost": keys(&place["ghost"]),
            "mega_slot": keys(&place["mega_slots"][0]),
            "orientation": keys(&place["mega_slots"][0]["orientations"][0]),
            "bulldoze": keys(&bulldoze["bulldoze"]),
            "fits": keys(&place["fits"]),
            "fits_entry": keys(&place["fits"]["entries"][0]),
            "last_result": keys(&place["last_result"]),
            "tile": keys(&place["tiles"][0]),
            "rising": keys(&place["rising"][0]),
            "orbit": keys(&place["orbit"]),
            "time_of_day": keys(&place["time_of_day"]),
            "weather": keys(&place["weather"]),
            "volcano": keys(&place["volcanoes"][0]),
            "folk": keys(&place["folk"]),
            "folk_person": keys(&place["folk"]["list"][0]),
            "cell": keys(&place["hovered"]),
            "hovered_kind": ["empty", "slot", "tile"],
            "photo": keys(&photo),
        })
    }

    fn kind_name(k: SocketKind) -> String {
        serde_json::to_value(k)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    }

    fn catalog(c: &TileCatalog) -> Value {
        let tiles: Vec<Value> = c
            .tiles()
            .iter()
            .map(|t| {
                let (stopped, rail) = c.rail_ends(t);
                json!({
                    "id": t.id,
                    "edges": t.edges.iter().map(|e| kind_name(e.kind)).collect::<Vec<_>>(),
                    "stopped": (0..6).map(|e| stopped & (1 << e) != 0).collect::<Vec<_>>(),
                    "rail": rail,
                    "land": t.edges.iter().map(|e| serde_json::to_value(e.land).unwrap()).collect::<Vec<_>>(),
                    "scatter": t.props.scatter.iter().map(|s| s.piece.0.as_str()).collect::<Vec<_>>(),
                    "period": t.orientation_period(),
                    "heights": t.edges.iter().map(|e| { let (s, f) = e.corners(); [s, f] }).collect::<Vec<_>>(),
                    "lanes": t.edges.iter().map(|e| e.lane.map(|l| [l.offset, l.width, f32::from(l.deck)])).collect::<Vec<_>>(),
                    "raisable": t.raisable,
                    "top": t.top(),
                    "tunnel": t.tunnel.as_ref().map(|m| m.edge),
                    "footprint": t.is_mega(),
                    "outer": t.footprint.as_ref().map(|f| f.outer.iter().map(|e| json!({
                        "kind": kind_name(e.kind),
                        "height": e.height,
                        "profile": e.profile,
                    })).collect::<Vec<_>>()),
                })
            })
            .collect();
        let directional: Vec<String> = SocketKind::ALL
            .iter()
            .filter(|&&k| c.sockets().directional(k))
            .map(|&k| kind_name(k))
            .collect();
        let compatible: BTreeMap<String, Vec<String>> = SocketKind::ALL
            .iter()
            .map(|&a| {
                let ok = SocketKind::ALL
                    .iter()
                    .filter(|&&b| c.sockets().kinds_compatible(a, b))
                    .map(|&b| kind_name(b))
                    .collect();
                (kind_name(a), ok)
            })
            .collect();
        json!({
            "start": hex_core::START_TILE,
            "tiles": tiles,
            "picker": c.picker(),
            "compatible": compatible,
            "stopped_end_ground": kind_name(hex_core::rail_end::STOPPED_END_GROUND),
            "directional": directional,
            "hex_radius": HEX_RADIUS,
            "max_level": hex_core::MAX_LEVEL,
            "max_save_bytes": hex_core::save::MAX_SAVE_BYTES,
            "save_format": hex_core::SAVE_FORMAT_VERSION,
            // The geometry pin: outer edge j is (ring cell, local edge), so TypeScript reads it.
            "footprint_outer": (0..hex_core::footprint::OUTER_EDGES as u8)
                .map(hex_core::footprint::outer_edge)
                .map(|(ring, edge)| [ring, edge])
                .collect::<Vec<_>>(),
        })
    }

    /// The `hex_world_*` wasm exports the shim's `WasmBindings` interface drives
    /// (web/ui/src/shim.ts), sorted; `bridge-sync.test.ts` asserts the two lists equal.
    fn wasm_exports() -> Vec<String> {
        let mut names: Vec<String> = [
            "hex_world_ready",
            "hex_world_state_json",
            "hex_world_diag_json",
            "hex_world_events",
            "hex_world_cell_rect",
            "hex_world_cmd",
            "hex_world_inbox_len",
            "hex_world_screenshot",
            "hex_world_take_shot",
            "hex_world_take_save",
            "hex_world_save_now",
            "hex_world_load",
            "hex_world_inspect",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        names.sort();
        names
    }

    fn schema() -> Value {
        let c = TileCatalog::builtin().unwrap();
        let tool: Vec<String> = serde_variants::<Tool>(r#""__none__""#);
        // Exhaustive on purpose, so a new tool reaches this file.
        for t in [Tool::Place, Tool::Bulldoze] {
            match t {
                Tool::Place | Tool::Bulldoze => {}
            }
        }
        json!({
            "about": "Generated by the hex-app bridge schema test (make ui-schema). The web UI overlay's bridge types are checked against it (web/ui/test/bridge-sync.test.ts).",
            "commands": commands(),
            "events": events(),
            "exports": wasm_exports(),
            "enums": {
                "tool": tool,
                "spin": serde_variants::<Spin>(r#""__none__""#),
                "level_step": serde_variants::<LevelStep>(r#""__none__""#),
                "shape_step": serde_variants::<ShapeStep>(r#""__none__""#),
                "toggle": serde_variants::<Toggle>(r#""__none__""#),
                "drive_exit": serde_variants::<crate::control::DriveExit>(r#""__none__""#),
                "car_paint": hex_play::cars::PAINT_NAMES,
                "dof": serde_variants::<crate::photo::Dof>(r#""__none__""#),
                "photo_filter": serde_variants::<crate::photo_fx::PhotoFilter>(r#""__none__""#),
                "edge_status": edge_status_names(),
                "flow_dir": flow_dir_names(),
                "refusal": Refusal::codes(),
                "grade": hex_render::Grade::ALL.iter().map(|g| g.name()).collect::<Vec<_>>(),
                "grass": hex_play::play::grass::Density::ALIASES.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
                "grass_distance": hex_play::play::grass::GrassDistance::ALIASES.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
                "day_speed": serde_variants::<hex_core::DaySpeed>(r#""__none__""#),
                "season": serde_variants::<hex_render::wind::Season>(r#""__none__""#),
                "season_length": serde_variants::<hex_render::season::SeasonLength>(r#""__none__""#),
            },
            "state": play_shapes(),
            "catalog": catalog(&c),
        })
    }

    #[test]
    fn schema_matches_web_ui() {
        let pretty = |v: &Value| format!("{}\n", serde_json::to_string_pretty(v).unwrap());
        let schema = pretty(&schema());
        if std::env::var_os("HEXW_UPDATE_SCHEMA").is_some() {
            std::fs::write(SCHEMA_PATH, &schema).unwrap();
            return;
        }
        let stale =
            "is stale: run `make ui-schema`, then update web/ui/src until `make ui-test` passes";
        assert!(COMMITTED == schema, "web/ui/src/bridge-schema.json {stale}");
    }

    #[test]
    fn cell_rect_projects_the_origin_cell_around_the_view_centre() {
        let proj = PerspectiveProjection {
            aspect_ratio: 1.6,
            ..Default::default()
        };
        let t = Transform::from_xyz(0.0, 80.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y);
        let gt = GlobalTransform::from(t);
        let view = View {
            clip_from_world: proj.get_clip_from_view() * gt.to_matrix().inverse(),
            origin: Vec2::ZERO,
            size: Vec2::new(1280.0, 800.0),
        };
        let [l, t, r, b] = cell_rect(&view, Axial::ORIGIN, 0, 0).unwrap();
        assert!(
            l < 640.0 && r > 640.0 && t < 400.0 && b > 400.0,
            "{l} {t} {r} {b}"
        );
        // East is to the right on screen from a camera south of the world.
        let [el, ..] = cell_rect(&view, Axial::new(1, 0), 0, 0).unwrap();
        assert!(el > l);
        // A raised cell's rectangle sits higher on screen by its levels, so its box follows the tile.
        let [_, rt, _, rb] = cell_rect(&view, Axial::ORIGIN, 2, 0).unwrap();
        assert!(rt < t && rb < b, "level 2: {rt} {rb} against {t} {b}");
        // A hillside's high corner lifts the top only: the bottom stays on the tile's level.
        let [_, ht, _, hb] = cell_rect(&view, Axial::ORIGIN, 0, 1).unwrap();
        assert!(
            ht < t && (hb - b).abs() < 1e-3,
            "rise 1: {ht} {hb} against {t} {b}"
        );
        // Behind the camera.
        assert!(cell_rect(&view, Axial::new(0, 40), 0, 0).is_none());
    }
}
