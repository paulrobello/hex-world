//! The input-action layer (PRD §4.5): keyboard and mouse map to [`Action`]s, script and bridge
//! commands enqueue the same actions, and only actions change the camera or the game. Touch (P7)
//! and a first-person controller (P8) add bindings here without touching the game.
use std::collections::VecDeque;

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use hex_core::{Axial, LevelDir, RotateDir};
use serde::{Deserialize, Serialize};

/// The player's tool: place tiles or bulldoze them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    #[default]
    Place,
    Bulldoze,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Orbit around the focus point by a screen-space drag in pixels.
    Orbit(Vec2),
    /// Pan in fractions of the view distance: x to the right, y forward along the ground.
    Pan(Vec2),
    /// Wheel notches, positive zooms in.
    Zoom(f32),
    /// Photo mode's free camera: metres along the view's horizontal right (x), world up (y) and
    /// the view direction (z).
    Fly(Vec3),
    /// Photo mode's mouse look by a drag in pixels (x turns right, y tilts down).
    Look(Vec2),
    /// Left-click: apply the current tool (place or bulldoze) at the hovered cell.
    Primary,
    /// Shift+click: place the selected tile on the hovered slot at once, at the ghost's rotation
    /// for that slot, with no pin step. A pin on another slot stays. Anywhere else, in bulldoze
    /// mode or with nothing hovered it is a plain [`Action::Primary`].
    QuickPlace,
    /// Ctrl or Cmd+click: [`Action::Replace`] at the hovered cell.
    QuickReplace,
    /// Swap the placed tile at a cell for the selected tile, at the ghost's rotation when that
    /// fits, else the first rotation that fits. On a free slot it places as [`Action::QuickPlace`].
    Replace(Axial),
    /// Place the selected tile at a cell. A cell other than the hovered one is hovered first.
    /// Clears any pinned slot first, so the rotation is the one legal at this cell.
    Place(Axial),
    /// [`Action::Place`] on a chosen level (the script `place` command's `level`): at the ghost's
    /// rotation where it is legal on that level, else the first legal rotation there; refused when
    /// the level has no legal orientation.
    PlaceAtLevel(Axial, u8),
    /// Pin a free slot: the ghost and the inventory stay on it while the pointer moves.
    Pin(Axial),
    /// Clear the pinned slot.
    Unpin,
    /// Esc outside photo mode: unpins a pinned slot, else leaves photo mode (nothing otherwise).
    Escape,
    Bulldoze(Axial),
    /// Pointer or script hover; `None` hovers nothing.
    Hover(Option<Axial>),
    /// Cycle the ghost rotation: `Forward` is clockwise viewed from above (R), `Back` is Shift+R.
    Rotate(RotateDir),
    /// Step the ghost one level: `Up` is E, `Down` is Q (owner 2026-11-24).
    Level(LevelDir),
    /// Step the ghost's picker-group member (shape) on its level: `Forward` is T, `Back` is
    /// Shift+T (owner 2026-11-24).
    Shape(RotateDir),
    Undo,
    Redo,
    ToggleBulldoze,
    SetTool(Tool),
    ToggleInventory,
    TogglePhoto,
    /// Esc in photo mode: leaves it; does nothing outside it.
    ExitPhoto,
    SelectTile(String),
    /// Select the n-th inventory tile (catalog order), from the number-key binding.
    SelectNth(usize),
    /// F: enter or leave first-person walk mode.
    ToggleWalk,
    /// Enter (`true`) or leave walk mode; the `walk` command and the HUD button.
    SetWalk(bool),
    /// Esc in walk mode: leaves it; does nothing outside it.
    ExitWalk,
    /// Walk mode: ground offset in metres, x to the walker's right and y forward.
    Stride(Vec2),
    /// Walk mode's mouse look in pixels (x turns right, y tilts down).
    WalkLook(Vec2),
    /// Walk mode: E boards the vehicle in reach, or gets off the one ridden.
    Ride,
    /// Driving: throttle and brake (0 or 1) while W or S is down.
    Pedals(Vec2),
    /// Driving: A (-1) or D (1) steps the exit taken at the next junction.
    Steer(i32),
    /// In a boat: the helm (x to starboard, y ahead, -1 to 1) while W, S, A or D is down.
    Helm(Vec2),
    /// At the ship's wheel: H sounds her horn.
    Horn,
    /// Driving: R turns the car round.
    TurnRound,
    /// Driving: C gives the car its next paint.
    Repaint,
    /// Walk mode: Space hops.
    Hop,
}

impl Action {
    /// Camera actions move the view; every other action goes to the game.
    pub fn is_camera(&self) -> bool {
        matches!(
            self,
            Action::Orbit(_) | Action::Pan(_) | Action::Zoom(_) | Action::Fly(_) | Action::Look(_)
        )
    }

    /// Walk actions move the walker (`walk::sync`); they never reach the game or the orbit camera.
    pub fn is_walk(&self) -> bool {
        matches!(
            self,
            Action::Stride(_)
                | Action::WalkLook(_)
                | Action::Hop
                | Action::Ride
                | Action::Pedals(_)
                | Action::Steer(_)
                | Action::Helm(_)
                | Action::Horn
                | Action::TurnRound
                | Action::Repaint
        )
    }
}

/// Actions waiting for this frame's `apply_actions`, from input, picking and commands.
#[derive(Resource, Default)]
pub struct ActionQueue(pub VecDeque<Action>);

/// One frame of raw input, decoupled from Bevy so the binding map is unit-testable.
#[derive(Clone, Debug, Default)]
pub struct InputFrame {
    pub just_pressed: Vec<KeyCode>,
    pub held: Vec<KeyCode>,
    pub mouse_just_pressed: Vec<MouseButton>,
    pub mouse_held: Vec<MouseButton>,
    /// Pointer motion in pixels this frame.
    pub motion: Vec2,
    /// Vertical wheel travel this frame in notches (lines), positive away from the user.
    pub wheel: f32,
    pub dt: f32,
}

impl InputFrame {
    fn held_any(&self, keys: &[KeyCode]) -> bool {
        keys.iter().any(|k| self.held.contains(k))
    }

    fn pressed(&self, k: KeyCode) -> bool {
        self.just_pressed.contains(&k)
    }

    /// Ctrl on every platform, Cmd on macOS.
    fn ctrl_or_cmd(&self) -> bool {
        self.held_any(&[
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ])
    }

    fn shift(&self) -> bool {
        self.held_any(&[KeyCode::ShiftLeft, KeyCode::ShiftRight])
    }
}

/// Mouse orbit is in pixels; pan converts pixels to view-distance fractions.
const DRAG_PAN_PER_PX: f32 = 0.0012;
/// Keyboard pan speed in view distances per second.
const KEY_PAN_SPEED: f32 = 0.8;
/// Pixel-unit scroll (trackpads, browsers) per wheel notch.
pub const PIXELS_PER_NOTCH: f32 = 40.0;
/// Photo free-camera speed in metres per second (WASD, Q/E); Shift flies four times faster.
pub const FLY_SPEED: f32 = 12.0;
/// Photo free-camera dolly per wheel notch, in metres.
const FLY_PER_NOTCH: f32 = 2.0;

/// Number keys 1..9, 0, -, = select inventory tiles 1..12 (a provisional binding, not in §4.5).
const SELECT_KEYS: [KeyCode; 12] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Digit0,
    KeyCode::Minus,
    KeyCode::Equal,
];

/// Photo mode's bindings (§4.5): P or Esc leaves, WASD flies, Q/E move down and up, a left or right
/// drag looks around and the wheel dollies. Nothing places, rotates or opens a panel.
pub fn map_photo_input(f: &InputFrame) -> Vec<Action> {
    let mut out = vec![];
    if f.pressed(KeyCode::KeyP) && !f.ctrl_or_cmd() {
        out.push(Action::TogglePhoto);
    } else if f.pressed(KeyCode::Escape) {
        out.push(Action::ExitPhoto);
    }
    if f.motion != Vec2::ZERO
        && (f.mouse_held.contains(&MouseButton::Left) || f.mouse_held.contains(&MouseButton::Right))
    {
        out.push(Action::Look(f.motion));
    }
    if !f.ctrl_or_cmd() {
        let axis = |pos: &[KeyCode], neg: &[KeyCode]| {
            f.held_any(pos) as i32 as f32 - f.held_any(neg) as i32 as f32
        };
        let dir = Vec3::new(
            axis(
                &[KeyCode::KeyD, KeyCode::ArrowRight],
                &[KeyCode::KeyA, KeyCode::ArrowLeft],
            ),
            axis(&[KeyCode::KeyE], &[KeyCode::KeyQ]),
            axis(
                &[KeyCode::KeyW, KeyCode::ArrowUp],
                &[KeyCode::KeyS, KeyCode::ArrowDown],
            ),
        );
        let speed = FLY_SPEED * if f.shift() { 4.0 } else { 1.0 };
        let mut step = dir.normalize_or_zero() * speed * f.dt;
        step.z += f.wheel * FLY_PER_NOTCH;
        if step != Vec3::ZERO {
            out.push(Action::Fly(step));
        }
    }
    out
}

/// What the movement keys work in walk mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seated {
    /// On foot, or a passenger.
    No,
    Car,
    Boat,
}

/// Walk mode's bindings (PRD P8): F or Esc leaves, P opens photo mode from the walker's eye, WASD
/// or the arrows walk at the `speed` setting (Shift sprints at twice it), Space hops, E boards the
/// vehicle in reach or gets off, and the mouse
/// looks while a button is held or the page holds the pointer lock. In a car W and S are the
/// pedals, A and D step the next junction's exit, R turns round and C changes the paint. In a boat WASD is the helm and H the
/// ship's horn. Nothing places or rotates.
pub fn map_walk_input(
    f: &InputFrame,
    pointer_lock: bool,
    speed: crate::walk::WalkSpeed,
    at: Seated,
) -> Vec<Action> {
    let mut out = vec![];
    let ctrl = f.ctrl_or_cmd();
    if f.pressed(KeyCode::KeyF) && !ctrl {
        out.push(Action::ToggleWalk);
    } else if f.pressed(KeyCode::Escape) {
        out.push(Action::ExitWalk);
    } else if f.pressed(KeyCode::KeyP) && !ctrl {
        out.push(Action::TogglePhoto);
    }
    if f.pressed(KeyCode::Space) && at == Seated::No {
        out.push(Action::Hop);
    }
    if f.pressed(KeyCode::KeyE) && !ctrl {
        out.push(Action::Ride);
    }
    if f.motion != Vec2::ZERO
        && (pointer_lock
            || f.mouse_held.contains(&MouseButton::Left)
            || f.mouse_held.contains(&MouseButton::Right))
    {
        out.push(Action::WalkLook(f.motion));
    }
    if !ctrl {
        let axis = |pos: &[KeyCode], neg: &[KeyCode]| {
            f.held_any(pos) as i32 as f32 - f.held_any(neg) as i32 as f32
        };
        let dir = Vec2::new(
            axis(
                &[KeyCode::KeyD, KeyCode::ArrowRight],
                &[KeyCode::KeyA, KeyCode::ArrowLeft],
            ),
            axis(
                &[KeyCode::KeyW, KeyCode::ArrowUp],
                &[KeyCode::KeyS, KeyCode::ArrowDown],
            ),
        );
        if at == Seated::Boat {
            if dir != Vec2::ZERO {
                out.push(Action::Helm(dir));
            }
            if f.pressed(KeyCode::KeyH) {
                out.push(Action::Horn);
            }
        } else if at == Seated::Car {
            let pedals = Vec2::new(
                f32::from(f.held_any(&[KeyCode::KeyW, KeyCode::ArrowUp])),
                f32::from(f.held_any(&[KeyCode::KeyS, KeyCode::ArrowDown])),
            );
            if pedals != Vec2::ZERO {
                out.push(Action::Pedals(pedals));
            }
            for (keys, step) in [
                ([KeyCode::KeyA, KeyCode::ArrowLeft], -1),
                ([KeyCode::KeyD, KeyCode::ArrowRight], 1),
            ] {
                if keys.iter().any(|k| f.pressed(*k)) {
                    out.push(Action::Steer(step));
                }
            }
            if f.pressed(KeyCode::KeyR) {
                out.push(Action::TurnRound);
            }
            if f.pressed(KeyCode::KeyC) {
                out.push(Action::Repaint);
            }
        } else if dir != Vec2::ZERO {
            out.push(Action::Stride(dir.normalize() * speed.of(f.shift()) * f.dt));
        }
    }
    out
}

/// The §4.5 bindings. `rotate_wheel` carries fractional Ctrl+wheel travel between frames, so one
/// notch is one rotation step and a trackpad flick rotates at most once per frame.
pub fn map_input(f: &InputFrame, rotate_wheel: &mut f32) -> Vec<Action> {
    let mut out = vec![];
    let ctrl = f.ctrl_or_cmd();
    let shift = f.shift();

    if ctrl && f.pressed(KeyCode::KeyZ) {
        out.push(if shift { Action::Redo } else { Action::Undo });
    }
    if !ctrl {
        if f.pressed(KeyCode::KeyR) {
            out.push(Action::Rotate(if shift {
                RotateDir::Back
            } else {
                RotateDir::Forward
            }));
        }
        if f.pressed(KeyCode::KeyE) {
            out.push(Action::Level(LevelDir::Up));
        }
        if f.pressed(KeyCode::KeyQ) {
            out.push(Action::Level(LevelDir::Down));
        }
        if f.pressed(KeyCode::KeyT) {
            out.push(Action::Shape(if shift {
                RotateDir::Back
            } else {
                RotateDir::Forward
            }));
        }
        if f.pressed(KeyCode::KeyB) {
            out.push(Action::ToggleBulldoze);
        }
        if f.pressed(KeyCode::KeyP) {
            out.push(Action::TogglePhoto);
        }
        if f.pressed(KeyCode::KeyF) {
            out.push(Action::ToggleWalk);
        }
        for (i, k) in SELECT_KEYS.iter().enumerate() {
            if f.pressed(*k) {
                out.push(Action::SelectNth(i));
            }
        }
    }
    if f.pressed(KeyCode::Tab) {
        out.push(Action::ToggleInventory);
    }
    if f.pressed(KeyCode::Escape) {
        out.push(Action::Escape);
    }

    if f.mouse_just_pressed.contains(&MouseButton::Left) {
        out.push(if ctrl {
            Action::QuickReplace
        } else if shift {
            Action::QuickPlace
        } else {
            Action::Primary
        });
    }
    if f.motion != Vec2::ZERO {
        if f.mouse_held.contains(&MouseButton::Right) {
            out.push(Action::Orbit(f.motion));
        } else if f.mouse_held.contains(&MouseButton::Middle) {
            out.push(Action::Pan(
                Vec2::new(-f.motion.x, f.motion.y) * DRAG_PAN_PER_PX,
            ));
        }
    }
    if !ctrl {
        let axis = |pos: &[KeyCode], neg: &[KeyCode]| {
            f.held_any(pos) as i32 as f32 - f.held_any(neg) as i32 as f32
        };
        let dir = Vec2::new(
            axis(
                &[KeyCode::KeyD, KeyCode::ArrowRight],
                &[KeyCode::KeyA, KeyCode::ArrowLeft],
            ),
            axis(
                &[KeyCode::KeyW, KeyCode::ArrowUp],
                &[KeyCode::KeyS, KeyCode::ArrowDown],
            ),
        );
        if dir != Vec2::ZERO {
            out.push(Action::Pan(dir.normalize() * KEY_PAN_SPEED * f.dt));
        }
    }

    if ctrl {
        *rotate_wheel += f.wheel;
        if rotate_wheel.abs() >= 1.0 {
            out.push(Action::Rotate(if *rotate_wheel > 0.0 {
                RotateDir::Forward
            } else {
                RotateDir::Back
            }));
            *rotate_wheel = 0.0;
        }
    } else {
        *rotate_wheel = 0.0;
        if f.wheel != 0.0 {
            out.push(Action::Zoom(f.wheel));
        }
    }
    out
}

/// While the run owns the game ([`crate::control::CommandQueue::owns_input`]), clears this
/// frame's keyboard and mouse state before any `Update` system reads it, so the direct key reads
/// outside [`read_input`] (F3 in `hex-play`, T in `hex-render`) stay inert too.
pub fn drop_live_input(
    script: Res<crate::control::CommandQueue>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
    mut scroll: ResMut<AccumulatedMouseScroll>,
) {
    if !script.owns_input() {
        return;
    }
    keys.reset_all();
    mouse.reset_all();
    *motion = default();
    *scroll = default();
}

/// Holds T as the shape key while the play scenario places tiles (not in photo or walk mode), so
/// `hex-render`'s tilt-shift T toggle stands aside there ([`TiltKeyBlocked`]).
///
/// [`TiltKeyBlocked`]: hex_render::tilt_shift::TiltKeyBlocked
pub fn claim_t_key(
    game: Res<crate::game::GameState>,
    scenario: Option<Res<hex_render::ActiveScenario>>,
    blocked: Option<ResMut<hex_render::tilt_shift::TiltKeyBlocked>>,
) {
    let Some(mut blocked) = blocked else {
        return;
    };
    let claimed = scenario.is_some_and(|s| s.0 == hex_render::Scenario::Play)
        && !game.photo_mode
        && !game.walk_mode;
    if blocked.0 != claimed {
        blocked.0 = claimed;
    }
}

/// Reads this frame's keyboard and mouse into the action queue.
#[allow(clippy::too_many_arguments)]
pub fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time>,
    game: Res<crate::game::GameState>,
    walk: Res<crate::walk::WalkSession>,
    script: Res<crate::control::CommandQueue>,
    mut rotate_wheel: Local<f32>,
    mut queue: ResMut<ActionQueue>,
) {
    if script.owns_input() {
        return;
    }
    let wheel = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / PIXELS_PER_NOTCH,
    };
    let frame = InputFrame {
        just_pressed: keys.get_just_pressed().copied().collect(),
        held: keys.get_pressed().copied().collect(),
        mouse_just_pressed: mouse.get_just_pressed().copied().collect(),
        mouse_held: mouse.get_pressed().copied().collect(),
        motion: motion.delta,
        wheel,
        dt: time.delta_secs(),
    };
    if game.photo_mode {
        *rotate_wheel = 0.0;
        queue.0.extend(map_photo_input(&frame));
    } else if game.walk_mode {
        *rotate_wheel = 0.0;
        let at = match walk.mount {
            Some(crate::ride::Mount::Car(_)) => Seated::Car,
            Some(crate::ride::Mount::Boat(_)) => Seated::Boat,
            _ => Seated::No,
        };
        queue
            .0
            .extend(map_walk_input(&frame, walk.pointer_lock, walk.speed, at));
    } else {
        queue.0.extend(map_input(&frame, &mut rotate_wheel));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(keys: &[KeyCode], held: &[KeyCode]) -> Vec<Action> {
        let f = InputFrame {
            just_pressed: keys.to_vec(),
            held: held.iter().chain(keys).copied().collect(),
            ..default()
        };
        map_input(&f, &mut 0.0)
    }

    #[test]
    fn single_keys_map_to_the_table() {
        assert_eq!(
            press(&[KeyCode::KeyR], &[]),
            [Action::Rotate(RotateDir::Forward)]
        );
        assert_eq!(press(&[KeyCode::KeyE], &[]), [Action::Level(LevelDir::Up)]);
        assert_eq!(
            press(&[KeyCode::KeyQ], &[]),
            [Action::Level(LevelDir::Down)]
        );
        assert_eq!(
            press(&[KeyCode::KeyT], &[]),
            [Action::Shape(RotateDir::Forward)]
        );
        assert_eq!(
            press(&[KeyCode::KeyT], &[KeyCode::ShiftLeft]),
            [Action::Shape(RotateDir::Back)]
        );
        assert_eq!(press(&[KeyCode::KeyB], &[]), [Action::ToggleBulldoze]);
        assert_eq!(press(&[KeyCode::Tab], &[]), [Action::ToggleInventory]);
        assert_eq!(press(&[KeyCode::Escape], &[]), [Action::Escape]);
        assert_eq!(press(&[KeyCode::KeyP], &[]), [Action::TogglePhoto]);
        assert_eq!(press(&[KeyCode::Digit3], &[]), [Action::SelectNth(2)]);
        assert_eq!(press(&[KeyCode::Equal], &[]), [Action::SelectNth(11)]);
        assert_eq!(press(&[KeyCode::KeyF], &[]), [Action::ToggleWalk]);
    }

    #[test]
    fn walk_mode_walks_sprints_hops_looks_and_leaves() {
        use crate::walk::WalkSpeed;
        let map_walk_input =
            |f: &InputFrame, lock: bool| map_walk_input(f, lock, WalkSpeed::default(), Seated::No);
        let f = InputFrame {
            held: vec![KeyCode::KeyW],
            dt: 0.5,
            ..default()
        };
        assert_eq!(
            map_walk_input(&f, false),
            [Action::Stride(Vec2::new(0.0, 5.0 * 0.5))],
            "W walks at the default 5.0 m/s"
        );
        let sprint = InputFrame {
            held: vec![KeyCode::KeyD, KeyCode::ShiftLeft],
            dt: 1.0,
            ..default()
        };
        assert_eq!(
            map_walk_input(&sprint, false),
            [Action::Stride(Vec2::new(10.0, 0.0))],
            "Shift sprints at twice the walk speed"
        );
        let set = WalkSpeed::new(6.0).unwrap();
        assert_eq!(
            super::map_walk_input(&f, false, set, Seated::No),
            [Action::Stride(Vec2::new(0.0, 3.0))],
            "the setting changes the walk"
        );
        assert_eq!(
            super::map_walk_input(&sprint, false, set, Seated::No),
            [Action::Stride(Vec2::new(12.0, 0.0))],
            "and the sprint stays twice it"
        );
        let press = |k| InputFrame {
            just_pressed: vec![k],
            held: vec![k],
            ..default()
        };
        assert_eq!(map_walk_input(&press(KeyCode::Space), false), [Action::Hop]);
        assert_eq!(
            map_walk_input(&press(KeyCode::KeyE), false),
            [Action::Ride],
            "E boards and gets off"
        );
        assert_eq!(
            map_walk_input(&press(KeyCode::KeyF), false),
            [Action::ToggleWalk]
        );
        assert_eq!(
            map_walk_input(&press(KeyCode::Escape), false),
            [Action::ExitWalk]
        );
        assert_eq!(
            map_walk_input(&press(KeyCode::KeyP), false),
            [Action::TogglePhoto],
            "P opens photo mode from the walker's eye"
        );
        let aboard = |held: Vec<KeyCode>| {
            let f = InputFrame { held, ..default() };
            super::map_walk_input(&f, false, set, Seated::Boat)
        };
        assert_eq!(
            aboard(vec![KeyCode::KeyW, KeyCode::KeyD]),
            [Action::Helm(Vec2::ONE)],
            "W and D held steer a boat ahead and to starboard"
        );
        assert_eq!(
            aboard(vec![KeyCode::KeyS, KeyCode::ArrowLeft]),
            [Action::Helm(-Vec2::ONE)]
        );
        assert!(aboard(vec![]).is_empty(), "a script's helm holds");
        assert_eq!(
            super::map_walk_input(&press(KeyCode::KeyH), false, set, Seated::Boat),
            [Action::Horn]
        );
        assert!(
            aboard(vec![KeyCode::KeyH]).is_empty(),
            "a held H sounds the horn once"
        );
        for k in [
            KeyCode::KeyR,
            KeyCode::KeyT,
            KeyCode::KeyB,
            KeyCode::KeyH,
            KeyCode::Tab,
            KeyCode::Digit1,
        ] {
            assert!(
                map_walk_input(&press(k), false).is_empty(),
                "{k:?} is inert in walk mode"
            );
        }
        let hover = InputFrame {
            motion: Vec2::new(6.0, 2.0),
            ..default()
        };
        assert!(
            map_walk_input(&hover, false).is_empty(),
            "no look without a button"
        );
        assert_eq!(
            map_walk_input(&hover, true),
            [Action::WalkLook(Vec2::new(6.0, 2.0))],
            "the pointer lock looks with no button"
        );
        let drag = InputFrame {
            mouse_just_pressed: vec![MouseButton::Left],
            mouse_held: vec![MouseButton::Left],
            motion: Vec2::new(-3.0, 1.0),
            ..default()
        };
        assert_eq!(
            map_walk_input(&drag, false),
            [Action::WalkLook(Vec2::new(-3.0, 1.0))],
            "a click looks, never places"
        );
        assert!(Action::Hop.is_walk() && !Action::Hop.is_camera());
    }

    #[test]
    fn modifiers_pick_the_variant() {
        assert_eq!(
            press(&[KeyCode::KeyR], &[KeyCode::ShiftLeft]),
            [Action::Rotate(RotateDir::Back)]
        );
        for ctrl in [KeyCode::ControlLeft, KeyCode::SuperRight] {
            assert_eq!(press(&[KeyCode::KeyZ], &[ctrl]), [Action::Undo]);
            assert_eq!(
                press(&[KeyCode::KeyZ], &[ctrl, KeyCode::ShiftRight]),
                [Action::Redo]
            );
            // Ctrl/Cmd+R is the browser's reload, not a rotation.
            assert!(press(&[KeyCode::KeyR], &[ctrl]).is_empty());
        }
        assert!(press(&[KeyCode::KeyZ], &[]).is_empty(), "bare Z is unbound");
    }

    #[test]
    fn mouse_buttons_and_drags() {
        let click = InputFrame {
            mouse_just_pressed: vec![MouseButton::Left],
            mouse_held: vec![MouseButton::Left],
            ..default()
        };
        assert_eq!(map_input(&click, &mut 0.0), [Action::Primary]);

        let orbit = InputFrame {
            mouse_held: vec![MouseButton::Right],
            motion: Vec2::new(10.0, -4.0),
            ..default()
        };
        assert_eq!(
            map_input(&orbit, &mut 0.0),
            [Action::Orbit(Vec2::new(10.0, -4.0))]
        );

        let pan = InputFrame {
            mouse_held: vec![MouseButton::Middle],
            motion: Vec2::new(100.0, 50.0),
            ..default()
        };
        let [Action::Pan(d)] = map_input(&pan, &mut 0.0)[..] else {
            panic!("middle-drag must pan");
        };
        assert!(d.x < 0.0 && d.y > 0.0, "grab semantics: {d}");

        let hover_only = InputFrame {
            motion: Vec2::new(5.0, 5.0),
            ..default()
        };
        assert!(map_input(&hover_only, &mut 0.0).is_empty());
    }

    fn click_with(held: &[KeyCode]) -> Vec<Action> {
        let f = InputFrame {
            held: held.to_vec(),
            mouse_just_pressed: vec![MouseButton::Left],
            mouse_held: vec![MouseButton::Left],
            ..default()
        };
        map_input(&f, &mut 0.0)
    }

    #[test]
    fn modifier_clicks_place_and_replace() {
        assert_eq!(click_with(&[]), [Action::Primary], "a plain click pins");
        for shift in [KeyCode::ShiftLeft, KeyCode::ShiftRight] {
            assert_eq!(click_with(&[shift]), [Action::QuickPlace]);
        }
        for m in [
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
            KeyCode::SuperLeft,
            KeyCode::SuperRight,
        ] {
            assert_eq!(click_with(&[m]), [Action::QuickReplace], "{m:?}");
            assert_eq!(
                click_with(&[m, KeyCode::ShiftLeft]),
                [Action::QuickReplace],
                "Ctrl or Cmd wins over Shift"
            );
        }
        let held_only = InputFrame {
            held: vec![KeyCode::ShiftLeft],
            mouse_held: vec![MouseButton::Left],
            ..default()
        };
        assert!(
            map_input(&held_only, &mut 0.0).is_empty(),
            "only the press acts, not a held button"
        );
    }

    #[test]
    fn wasd_and_arrows_pan() {
        let f = InputFrame {
            held: vec![KeyCode::KeyW, KeyCode::ArrowRight],
            dt: 0.5,
            ..default()
        };
        let [Action::Pan(d)] = map_input(&f, &mut 0.0)[..] else {
            panic!("expected one pan");
        };
        assert!(d.x > 0.0 && d.y > 0.0);
        assert!((d.length() - KEY_PAN_SPEED * 0.5).abs() < 1e-5);
    }

    #[test]
    fn wheel_zooms_and_ctrl_wheel_rotates_once_per_notch() {
        let zoom = InputFrame {
            wheel: 2.0,
            ..default()
        };
        assert_eq!(map_input(&zoom, &mut 0.0), [Action::Zoom(2.0)]);

        let mut acc = 0.0;
        let half = InputFrame {
            held: vec![KeyCode::ControlLeft],
            wheel: 0.5,
            ..default()
        };
        assert!(map_input(&half, &mut acc).is_empty(), "half a notch");
        assert_eq!(
            map_input(&half, &mut acc),
            [Action::Rotate(RotateDir::Forward)]
        );
        let flick = InputFrame {
            held: vec![KeyCode::ControlLeft],
            wheel: -7.0,
            ..default()
        };
        assert_eq!(
            map_input(&flick, &mut acc),
            [Action::Rotate(RotateDir::Back)],
            "a flick rotates once, never zooms"
        );
    }

    #[test]
    fn photo_mode_flies_looks_and_leaves() {
        let fly = InputFrame {
            held: vec![KeyCode::KeyW, KeyCode::KeyE],
            dt: 0.5,
            ..default()
        };
        let [Action::Fly(d)] = map_photo_input(&fly)[..] else {
            panic!("WASD/QE fly in photo mode");
        };
        assert!(d.z > 0.0 && d.y > 0.0 && d.x == 0.0, "{d}");
        assert!((d.length() - FLY_SPEED * 0.5).abs() < 1e-4);
        let down = InputFrame {
            held: vec![KeyCode::KeyQ],
            dt: 1.0,
            ..default()
        };
        assert_eq!(
            map_photo_input(&down),
            [Action::Fly(Vec3::new(0.0, -FLY_SPEED, 0.0))]
        );

        let look = InputFrame {
            mouse_just_pressed: vec![MouseButton::Left],
            mouse_held: vec![MouseButton::Left],
            motion: Vec2::new(8.0, -3.0),
            ..default()
        };
        assert_eq!(
            map_photo_input(&look),
            [Action::Look(Vec2::new(8.0, -3.0))],
            "a click looks, never places"
        );
        let press = |k| InputFrame {
            just_pressed: vec![k],
            held: vec![k],
            ..default()
        };
        assert_eq!(
            map_photo_input(&press(KeyCode::KeyP)),
            [Action::TogglePhoto]
        );
        assert_eq!(
            map_photo_input(&press(KeyCode::Escape)),
            [Action::ExitPhoto]
        );
        for k in [
            KeyCode::KeyR,
            KeyCode::KeyT,
            KeyCode::KeyB,
            KeyCode::Tab,
            KeyCode::Digit1,
        ] {
            assert!(
                map_photo_input(&press(k)).is_empty(),
                "{k:?} is inert in photo mode"
            );
        }
        assert!(Action::Fly(Vec3::X).is_camera() && Action::Look(Vec2::X).is_camera());
    }

    #[test]
    fn camera_actions_are_classified() {
        assert!(Action::Zoom(1.0).is_camera());
        assert!(Action::Pan(Vec2::X).is_camera());
        assert!(!Action::Primary.is_camera());
        assert!(!Action::Undo.is_camera());
    }

    /// The F key `read_input` maps to an action this frame, with `queue` as the command queue.
    fn read_f_key(queue: crate::control::CommandQueue) -> Vec<Action> {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyF);
        world.insert_resource(keys);
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<AccumulatedMouseMotion>();
        world.init_resource::<AccumulatedMouseScroll>();
        world.init_resource::<Time>();
        world.insert_resource(crate::game::GameState::new(1));
        world.init_resource::<crate::walk::WalkSession>();
        world.init_resource::<ActionQueue>();
        world.insert_resource(queue);
        world.run_system_once(read_input).unwrap();
        world.resource::<ActionQueue>().0.iter().cloned().collect()
    }

    #[test]
    fn a_running_script_ignores_live_input() {
        use crate::control::{Command, CommandQueue};
        assert_eq!(read_f_key(CommandQueue::default()), [Action::ToggleWalk]);
        let script = CommandQueue::scripted([Command::Wait { frames: 30 }]);
        assert!(script.owns_input());
        assert!(
            read_f_key(script).is_empty(),
            "a key typed into a scripted run's window must not act before the script does"
        );
        // Once the script has run out, the window's input acts again.
        assert!(!CommandQueue::scripted([]).owns_input());
        assert_eq!(read_f_key(CommandQueue::scripted([])), [Action::ToggleWalk]);
    }

    /// T is the shape key while the play scenario places tiles, so tilt-shift's T stands aside;
    /// in photo mode, walk mode and the other scenarios T toggles tilt-shift.
    #[test]
    fn play_placing_claims_t_from_tilt_shift() {
        use bevy::ecs::system::RunSystemOnce;
        use hex_render::{ActiveScenario, Scenario, tilt_shift::TiltKeyBlocked};
        let claimed = |scenario: Scenario, photo: bool, walk: bool| {
            let mut world = World::new();
            let mut game = crate::game::GameState::new(1);
            game.photo_mode = photo;
            game.walk_mode = walk;
            world.insert_resource(game);
            world.insert_resource(ActiveScenario(scenario));
            world.init_resource::<TiltKeyBlocked>();
            world.run_system_once(claim_t_key).unwrap();
            world.resource::<TiltKeyBlocked>().0
        };
        assert!(claimed(Scenario::Play, false, false));
        assert!(!claimed(Scenario::Play, true, false), "photo mode");
        assert!(!claimed(Scenario::Play, false, true), "walk mode");
        assert!(!claimed(Scenario::Kit, false, false), "outside play");
    }

    /// Whether T (tilt-shift, read in `hex-render`) and F3 (FPS counter, read in `hex-play`) still
    /// read as just pressed after `drop_live_input` ran with `queue` as the command queue.
    fn t_and_f3_after_drop(queue: crate::control::CommandQueue) -> [bool; 2] {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        let mut keys = ButtonInput::<KeyCode>::default();
        keys.press(KeyCode::KeyT);
        keys.press(KeyCode::F3);
        world.insert_resource(keys);
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<AccumulatedMouseMotion>();
        world.init_resource::<AccumulatedMouseScroll>();
        world.insert_resource(queue);
        world.run_system_once(drop_live_input).unwrap();
        let keys = world.resource::<ButtonInput<KeyCode>>();
        [
            keys.just_pressed(KeyCode::KeyT),
            keys.just_pressed(KeyCode::F3),
        ]
    }

    #[test]
    fn a_running_script_or_thumbs_run_drops_t_and_f3() {
        use crate::control::{Command, CommandQueue};
        assert_eq!(t_and_f3_after_drop(CommandQueue::default()), [true, true]);
        assert_eq!(
            t_and_f3_after_drop(CommandQueue::scripted([Command::Wait { frames: 30 }])),
            [false, false],
            "a stray T or F3 during a scripted capture must not change the frame"
        );
        assert_eq!(
            t_and_f3_after_drop(CommandQueue::scripted([])),
            [true, true]
        );
        let mut thumbs = CommandQueue::default();
        thumbs.hold_input();
        assert_eq!(t_and_f3_after_drop(thumbs), [false, false]);
    }

    /// The drop runs after Bevy's input systems and before `Update`, where T and F3 are read.
    #[test]
    fn a_t_press_reaches_update_only_when_the_run_does_not_own_input() {
        use crate::control::{Command, CommandQueue};
        use bevy::input::{ButtonState, keyboard::Key, keyboard::KeyboardInput};

        #[derive(Resource, Default)]
        struct SawT(bool);

        let saw_t = |queue: CommandQueue| {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, bevy::input::InputPlugin))
                .add_plugins(crate::app_plugins::ActionsPlugin)
                .insert_resource(crate::game::GameState::new(1))
                .init_resource::<crate::walk::WalkSession>()
                .insert_resource(queue)
                .init_resource::<SawT>()
                .add_systems(
                    Update,
                    |keys: Res<ButtonInput<KeyCode>>, mut saw: ResMut<SawT>| {
                        saw.0 |= keys.just_pressed(KeyCode::KeyT);
                    },
                );
            let window = app.world_mut().spawn_empty().id();
            app.world_mut().write_message(KeyboardInput {
                key_code: KeyCode::KeyT,
                logical_key: Key::Character("t".into()),
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            });
            app.update();
            app.world().resource::<SawT>().0
        };
        assert!(saw_t(CommandQueue::default()));
        assert!(!saw_t(CommandQueue::scripted([Command::Wait {
            frames: 30
        }])));
    }
}
