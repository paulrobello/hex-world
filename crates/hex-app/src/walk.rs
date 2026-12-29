//! First-person walk mode (PRD P8, D14): the walker stands on the kit ground at eye height, walks
//! with WASD (Shift sprints), looks with the mouse and hops with Space, and is stopped by buildings,
//! trunks, rocks, deep sea water and the map edge, and fords rivers (`hex_play::walk`). The world
//! keeps running.
//!
//! Enter and exit follow `GameState::walk_mode`, so the F key, Esc, the HUD button and the `walk`
//! command share one snapshot: entering takes the orbit camera's transform and FOV, leaving writes
//! them back exactly. Saves never see the walker: they take the snapshot's orbit camera. P opens
//! photo mode from the walker's eye (owner 2026-12-10); leaving it returns to the walker, and walk
//! mode cannot be left until it does.
use std::collections::VecDeque;

use bevy::{
    light::{EnvironmentMapLight, Skybox},
    prelude::*,
};
use hex_play::{
    play::PlaySystems,
    walk::{Blocked, WalkGround},
};
use hex_render::tilt_shift::TiltOverride;
use serde_json::{Value, json};

use crate::actions::Action;
use crate::camera::{focus, free_rotation, yaw_pitch};
use crate::drive::{DriveKeys, DriveState};
use crate::game::GameState;
use crate::helm::BoatState;
use crate::ride::{InReach, Mount, RideRequest};

/// Eye height above the feet (m).
pub const EYE_HEIGHT: f32 = 1.7;
/// The walk speed setting's lowest value and its highest (m/s); owner 2026-10-14.
pub const WALK_SPEED: f32 = 2.8;
pub const WALK_SPEED_MAX: f32 = 8.0;
/// The walk speed setting's default (m/s); owner 2026-10-20.
pub const WALK_SPEED_DEFAULT: f32 = 5.0;
/// Shift sprints at this many times the walk speed, whatever the setting.
pub const SPRINT_FACTOR: f32 = 2.0;
/// Vertical field of view while walking (degrees); leaving restores the orbit camera's.
pub const WALK_FOV_DEG: f32 = 60.0;
/// Mouse look rate (radians per pixel) and the pitch limit short of straight up or down.
pub const LOOK_RAD_PER_PX: f32 = 0.0025;
pub(crate) const MAX_PITCH: f32 = 1.4;
/// The eye eases toward its height over the ground at this rate (1/s), so kerbs and slopes glide.
const EYE_EASE: f32 = 12.0;
/// A hop's take-off speed (m/s) and gravity (m/s²): about half a metre up.
const HOP_SPEED: f32 = 3.2;
const GRAVITY: f32 = 9.81;
/// `walk_to` moves a target that is blocked (a trunk, deep water) to standable ground this close (m).
pub const WALK_TO_SNAP: f32 = 4.0;
/// The pitch the walker enters at (radians, slightly down).
const ENTRY_PITCH: f32 = -0.08;

/// The walk speed setting (m/s), always within [`WALK_SPEED`]..=[`WALK_SPEED_MAX`]. It is per
/// viewer (the overlay keeps it in localStorage), not part of the world save.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WalkSpeed(f32);

impl Default for WalkSpeed {
    fn default() -> Self {
        Self(WALK_SPEED_DEFAULT)
    }
}

impl WalkSpeed {
    /// `v` clamped to the setting's range; `None` for a value that is not finite.
    pub fn new(v: f32) -> Option<Self> {
        v.is_finite()
            .then(|| Self(v.clamp(WALK_SPEED, WALK_SPEED_MAX)))
    }

    pub fn walk(self) -> f32 {
        self.0
    }

    pub fn sprint(self) -> f32 {
        self.0 * SPRINT_FACTOR
    }

    /// The speed for a stride: sprinting or walking.
    pub fn of(self, sprint: bool) -> f32 {
        if sprint { self.sprint() } else { self.walk() }
    }
}

/// The orbit camera as walk mode found it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitSnapshot {
    pub transform: Transform,
    /// Vertical FOV in radians.
    pub fov: f32,
}

/// A request from the `walk_to`, `walk_look`, `walk_step`, `ride` and `ride_look` commands or E.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WalkRequest {
    /// Stand on the ground at world (x, z), refused where nothing stands; optional heading and pitch.
    To {
        x: f32,
        z: f32,
        heading: Option<f32>,
        pitch: Option<f32>,
    },
    /// Look at heading and pitch (degrees); either may be omitted.
    Look {
        heading: Option<f32>,
        pitch: Option<f32>,
    },
    /// Walk as if the keys were held for `seconds` of game time: `forward` and `right` in -1..1.
    Step {
        forward: f32,
        right: f32,
        seconds: f32,
        sprint: bool,
    },
    /// Board, leave, look aboard or drive a vehicle (`ride::sync` takes it).
    Ride(RideRequest),
}

/// The walker: feet on the ground, heading and pitch, the eased eye height and a hop in flight.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Walker {
    pub feet: Vec3,
    /// Yaw about +Y (0 looks toward -Z, positive turns toward -X), as `camera::yaw_pitch`.
    pub yaw: f32,
    pub pitch: f32,
    pub eye_y: f32,
    pub vy: f32,
    pub airborne: bool,
}

/// The open walk session: `saved` is `Some` while the game is in walk mode.
#[derive(Resource, Default)]
pub struct WalkSession {
    pub saved: Option<OrbitSnapshot>,
    pub walker: Walker,
    /// The page holds the pointer lock (the HUD tells the engine): mouse motion looks with no button.
    pub pointer_lock: bool,
    pub requests: VecDeque<WalkRequest>,
    /// A scripted walk in progress: direction (right, forward), sprint, game seconds left.
    pub script: Option<(Vec2, bool, f32)>,
    /// The walk speed setting; the keys and scripted walks read it every frame.
    pub speed: WalkSpeed,
    /// The paint of the car the player drives, a setting like the speed.
    pub paint: hex_play::cars::PlayerPaint,
    /// This frame's input: ground offset (right, forward) in metres, look in pixels, a hop.
    pub stride: Vec2,
    pub look: Vec2,
    pub hop: bool,
    /// The latest move's stop reason, kept until the walker next moves freely; a scripted step
    /// keeps the first stop it met until it ends.
    pub blocked: Option<Blocked>,
    /// Metres moved in the latest frame.
    pub moved: f32,
    /// Metres walked since entering.
    pub distance: f32,
    /// The vehicle the walker rides (`ride::sync` moves the walker and the camera with it).
    pub mount: Option<Mount>,
    /// The vehicle E would board now; `None` while riding.
    pub in_reach: Option<InReach>,
    /// Why the latest boarding, getting off or scripted step was refused, until one succeeds.
    pub ride_refused: Option<&'static str>,
    /// This frame's driving keys.
    pub keys: DriveKeys,
    /// The car's state while driving.
    pub driving: Option<DriveState>,
    /// The boat's state while steering one.
    pub boat: Option<BoatState>,
    /// Why the last car went from under its driver, until the next one.
    pub car_lost: Option<&'static str>,
}

impl WalkSession {
    /// The orbit camera a save should store while walking.
    pub fn orbit(&self) -> Option<Transform> {
        self.saved.map(|s| s.transform)
    }

    /// Forgets the ride (walk mode is over).
    pub fn end_ride(&mut self) {
        self.mount = None;
        self.in_reach = None;
        self.ride_refused = None;
        self.driving = None;
        self.boat = None;
        self.car_lost = None;
    }

    /// Takes a walk action from the input layer.
    pub fn intent(&mut self, a: &Action) {
        match *a {
            Action::Stride(d) => self.stride += d,
            Action::WalkLook(d) => self.look += d,
            Action::Hop => self.hop = true,
            Action::Pedals(p) => self.keys.pedals = Some(p),
            Action::Steer(n) => self.keys.steer += n,
            Action::Helm(h) => self.keys.helm = Some(h),
            Action::Horn => self
                .requests
                .push_back(WalkRequest::Ride(RideRequest::Horn)),
            Action::Repaint => self.paint = self.paint.next(),
            Action::TurnRound => self
                .requests
                .push_back(WalkRequest::Ride(RideRequest::TurnRound)),
            Action::Ride => self
                .requests
                .push_back(WalkRequest::Ride(RideRequest::Toggle)),
            _ => {}
        }
    }
}

/// Game actions refused while walking (placement, bulldoze and history), by the name `last_result`
/// and `actionRefused` report; `None` for the rest. Photo mode opens from the walker's eye.
pub fn refused_while_walking(a: &Action) -> Option<&'static str> {
    Some(match a {
        Action::Primary => "primary",
        Action::Place(_) | Action::PlaceAtLevel(..) => "place",
        Action::Pin(_) => "pin",
        Action::Bulldoze(_) => "bulldoze",
        Action::Rotate(_) => "rotate",
        Action::Level(_) => "level",
        Action::Shape(_) => "shape",
        Action::Undo => "undo",
        Action::Redo => "redo",
        Action::ToggleBulldoze | Action::SetTool(_) => "set_tool",
        _ => return None,
    })
}

/// Unit ground directions of a yaw: forward (the view's) and right.
pub fn axes(yaw: f32) -> (Vec2, Vec2) {
    (
        Vec2::new(-yaw.sin(), -yaw.cos()),
        Vec2::new(yaw.cos(), -yaw.sin()),
    )
}

/// Compass heading in degrees, clockwise viewed from above: 0 looks toward -Z, 90 toward +X.
pub fn heading_deg(yaw: f32) -> f32 {
    (-yaw.to_degrees()).rem_euclid(360.0)
}

pub fn yaw_of_heading(deg: f32) -> f32 {
    -deg.to_radians()
}

/// The eye transform of a walker.
pub fn eye(w: &Walker) -> Transform {
    Transform::from_xyz(w.feet.x, w.eye_y, w.feet.z)
        .with_rotation(free_rotation(w.yaw, w.pitch, 0.0))
}

/// Puts the walker on the standable ground nearest `p` within [`WALK_TO_SNAP`] metres, or says
/// why nothing stands at `p`.
pub(crate) fn stand_at(ground: &WalkGround, w: &mut Walker, p: Vec2) -> Result<(), Blocked> {
    let at = match ground.stand(p) {
        Ok(h) => Vec3::new(p.x, h, p.y),
        Err(b) => ground
            .nearest_stand(p)
            .filter(|q| q.xz().distance(p) <= WALK_TO_SNAP)
            .ok_or(b)?,
    };
    let h = at.y;
    w.feet = at;
    w.eye_y = h + EYE_HEIGHT;
    w.vy = 0.0;
    w.airborne = false;
    Ok(())
}

/// One frame of a scripted walk toward `dir` (right, forward) at `speed` m/s with `left` game
/// seconds to go: the ground offset for this frame and the seconds left after it.
pub fn scripted_stride(dir: Vec2, speed: f32, left: f32, dt: f32) -> (Vec2, f32) {
    let t = dt.min(left);
    (dir.normalize_or_zero() * speed * t, left - t)
}

/// One frame of walking: look, the scripted or keyed stride through the ground, the hop and the
/// eased eye. Returns the metres moved.
pub fn advance(s: &mut WalkSession, ground: &WalkGround, dt: f32) -> f32 {
    let w = &mut s.walker;
    w.yaw -= s.look.x * LOOK_RAD_PER_PX;
    w.pitch = (w.pitch - s.look.y * LOOK_RAD_PER_PX).clamp(-MAX_PITCH, MAX_PITCH);
    let mut stride = s.stride;
    let scripted = s.script.is_some();
    if let Some((dir, sprint, left)) = s.script.as_mut() {
        let (d, rest) = scripted_stride(*dir, s.speed.of(*sprint), *left, dt);
        stride += d;
        *left = rest;
        if rest <= 1e-6 {
            s.script = None;
        }
    }
    let (fwd, right) = axes(w.yaw);
    let delta = right * stride.x + fwd * stride.y;
    if s.hop && !w.airborne {
        w.vy = HOP_SPEED;
        w.airborne = true;
    }
    let before = w.feet;
    let ground_y = if delta != Vec2::ZERO {
        let step = ground.step(w.feet, delta);
        w.feet.x = step.pos.x;
        w.feet.z = step.pos.z;
        // A scripted step keeps the first stop it met: a walker that then slides along the edge or
        // a collider still ended its step short, and that is what `blocked` reports for it.
        if step.blocked.is_some() || !scripted {
            s.blocked = step.blocked;
        }
        step.pos.y
    } else {
        ground.ground(w.feet.xz()).unwrap_or(w.feet.y)
    };
    if w.airborne {
        w.feet.y += w.vy * dt;
        w.vy -= GRAVITY * dt;
        if w.feet.y <= ground_y {
            w.feet.y = ground_y;
            w.vy = 0.0;
            w.airborne = false;
        }
    } else {
        w.feet.y = ground_y;
    }
    let target = w.feet.y + EYE_HEIGHT;
    w.eye_y += (target - w.eye_y) * (1.0 - (-EYE_EASE * dt).exp());
    s.stride = Vec2::ZERO;
    s.look = Vec2::ZERO;
    s.hop = false;
    let moved = before.xz().distance(w.feet.xz());
    s.moved = moved;
    s.distance += moved;
    moved
}

/// The sky behind the walker at the IBL's intensity and rotation, dimming with the time of day:
/// the sun-stripped walker's sky (`hex_render::sky::WalkerSky`) once the clock has moved, over
/// which the sky layer draws the one sun disc where the light comes from, else the cubemap that
/// lights the scene (the untouched noon default, whose baked sun is where the light comes from).
/// The orbit camera keeps the grade's dark backdrop (owner Q4); from eye height that backdrop
/// filled everything above the horizon.
pub fn walk_sky(env: &EnvironmentMapLight, stripped: Option<&Handle<Image>>) -> Skybox {
    Skybox {
        image: Some(stripped.unwrap_or(&env.specular_map).clone()),
        brightness: env.intensity,
        rotation: env.rotation,
    }
}

/// Enters and leaves walk mode on `GameState::walk_mode` edges and walks while it is on (after
/// `game::apply_actions` and `photo::sync`). Walking puts [`walk_sky`] on the camera; leaving
/// takes it off. Photo mode opened while walking takes the walker's eye as its snapshot and hands
/// it back on exit; meanwhile the walker holds still and this leaves the camera alone.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn sync(
    mut commands: Commands,
    game: Res<GameState>,
    mut session: ResMut<WalkSession>,
    ground: Res<WalkGround>,
    time: Res<Time>,
    tilt: Option<Res<TiltOverride>>,
    walker_sky: Option<Res<hex_render::sky::WalkerSky>>,
    mut cams: Query<
        (
            Entity,
            &mut Transform,
            &mut Projection,
            Option<&EnvironmentMapLight>,
            Option<&mut Skybox>,
        ),
        hex_render::post::GameCamera,
    >,
) {
    let Some((cam, mut t, mut proj, env, sky)) = cams.iter_mut().next() else {
        return;
    };
    let stripped = walker_sky.as_ref().and_then(|w| w.0.as_ref());
    match (game.walk_mode, session.saved) {
        (true, None) => {
            let fov = match &*proj {
                Projection::Perspective(p) => p.fov,
                _ => return,
            };
            session.saved = Some(OrbitSnapshot { transform: *t, fov });
            let f = focus(&t);
            let (yaw, _) = yaw_pitch(*t.forward());
            let start = ground
                .nearest_stand(f.xz())
                .unwrap_or(Vec3::new(f.x, 0.0, f.z));
            session.walker = Walker {
                feet: start,
                yaw,
                pitch: ENTRY_PITCH,
                eye_y: start.y + EYE_HEIGHT,
                vy: 0.0,
                airborne: false,
            };
            session.blocked = None;
            session.distance = 0.0;
            if let Projection::Perspective(p) = &mut *proj {
                p.fov = WALK_FOV_DEG.to_radians();
            }
            if let Some(env) = env {
                commands.entity(cam).insert(walk_sky(env, stripped));
            }
            info!("walk mode: on at {start}");
        }
        (false, Some(snap)) => {
            *t = snap.transform;
            if let Projection::Perspective(p) = &mut *proj {
                p.fov = snap.fov;
            }
            if sky.is_some() {
                commands.entity(cam).remove::<Skybox>();
            }
            if tilt.is_some() {
                commands.remove_resource::<TiltOverride>();
            }
            let s = &mut *session;
            s.saved = None;
            s.script = None;
            s.requests.clear();
            s.pointer_lock = false;
            s.end_ride();
            (s.stride, s.look, s.hop) = (Vec2::ZERO, Vec2::ZERO, false);
            info!("walk mode: off, orbit camera restored");
            return;
        }
        (false, None) => {
            let s = &mut *session;
            s.requests.clear();
            (s.stride, s.look, s.hop) = (Vec2::ZERO, Vec2::ZERO, false);
            return;
        }
        (true, Some(_)) => match (env, sky) {
            (Some(env), Some(mut sky)) if sky.brightness != env.intensity => {
                sky.brightness = env.intensity;
            }
            (Some(env), None) => {
                commands.entity(cam).insert(walk_sky(env, stripped));
            }
            _ => {}
        },
    }
    // Photo mode opened from the walker's eye owns the camera, the lens and the tilt override
    // until it hands the eye back; the walker holds still and its scripted requests wait.
    if game.photo_mode {
        return;
    }
    // Tilt-shift is off in first person whatever the setting: a zero-strength override.
    let off = TiltOverride {
        focus_m: 1.0,
        focus_uv_y: 0.5,
        strength: 0.0,
    };
    if tilt.as_deref() != Some(&off) {
        commands.insert_resource(off);
    }
    let s = &mut *session;
    // Riding, `ride::sync` takes the requests, the look and the camera once the vehicle has moved.
    if s.mount.is_some() {
        return;
    }
    while let Some(r) = s.requests.pop_front() {
        match r {
            // Later requests wait behind it, so a script's order holds.
            WalkRequest::Ride(_) => {
                s.requests.push_front(r);
                break;
            }
            WalkRequest::To {
                x,
                z,
                heading,
                pitch,
            } => match stand_at(&ground, &mut s.walker, Vec2::new(x, z)) {
                Ok(()) => {
                    s.blocked = None;
                    s.script = None;
                    look_at(&mut s.walker, heading, pitch);
                }
                Err(b) => {
                    s.blocked = Some(b.clone());
                    warn!("walk_to ({x}, {z}) refused: {}", b.reason());
                }
            },
            WalkRequest::Look { heading, pitch } => look_at(&mut s.walker, heading, pitch),
            WalkRequest::Step {
                forward,
                right,
                seconds,
                sprint,
            } => {
                s.blocked = None;
                s.script = (seconds > 0.0 && seconds.is_finite()).then_some((
                    Vec2::new(right, forward),
                    sprint,
                    seconds,
                ));
            }
        }
    }
    advance(s, &ground, time.delta_secs());
    let e = eye(&s.walker);
    if *t != e {
        *t = e;
    }
}

pub(crate) fn look_at(w: &mut Walker, heading: Option<f32>, pitch: Option<f32>) {
    if let Some(h) = heading.filter(|h| h.is_finite()) {
        w.yaw = yaw_of_heading(h);
    }
    if let Some(p) = pitch.filter(|p| p.is_finite()) {
        w.pitch = p.to_radians().clamp(-MAX_PITCH, MAX_PITCH);
    }
}

fn round(v: f32) -> f64 {
    (f64::from(v) * 1e3).round() / 1e3
}

/// `state().walk`: whether walk mode is on, the feet, eye, heading and pitch, the ground under
/// the feet, the tile there, the water depth, what stopped the latest move, the scripted walk, and
/// the walk and sprint speeds (reported whether walk mode is on or not).
pub fn state_json(s: &WalkSession, ground: &WalkGround) -> Value {
    let on = s.saved.is_some();
    let w = &s.walker;
    let v3 = |v: Vec3| json!([round(v.x), round(v.y), round(v.z)]);
    let tile = ground.tile_at(w.feet.xz());
    json!({
        "on": on,
        "feet": on.then(|| v3(w.feet)),
        "eye": on.then(|| v3(Vec3::new(w.feet.x, w.eye_y, w.feet.z))),
        "heading": on.then(|| round(heading_deg(w.yaw))),
        "pitch": on.then(|| round(w.pitch.to_degrees())),
        "ground": on.then(|| ground.ground(w.feet.xz()).ok().map(round)).flatten(),
        "water_depth": on.then(|| round(ground.water_depth(w.feet.xz()))),
        "cell": tile.filter(|_| on).map(|(c, _)| json!({ "q": c.q, "r": c.r })),
        "tile": tile.filter(|_| on).map(|(_, t)| t),
        "blocked": s.blocked.as_ref().filter(|_| on).map(Blocked::reason),
        "blocked_by": s.blocked.as_ref().filter(|_| on).and_then(|b| b.piece()),
        "moving": on && s.moved > 0.0,
        "airborne": on && w.airborne,
        "distance": round(s.distance),
        "step_left": s.script.filter(|_| on).map(|(_, _, left)| round(left)),
        "pointer_lock": on && s.pointer_lock,
        "riding": s.mount.as_ref().map(Mount::kind),
        "vehicle": s.mount.as_ref().and_then(Mount::train).map(|r| r.vehicle),
        "train": s.mount.as_ref().and_then(Mount::train).map(|r| r.train),
        "boards": s.in_reach.as_ref().map(InReach::kind),
        "boards_vehicle": s.in_reach.and_then(|b| b.train()).map(|b| b.0),
        "boards_train": s.in_reach.and_then(|b| b.train()).map(|b| b.1),
        "boards_boat": s.in_reach.and_then(|b| b.boat()),
        "ride_refused": s.ride_refused,
        "driving": s.driving,
        "boat": s.boat,
        "car_lost": s.car_lost,
        "car_paint": s.paint.name(),
        "walk_speed": round(s.speed.walk()),
        "sprint_speed": round(s.speed.sprint()),
    })
}

/// While walking, the audio focus mix centres on the walker's feet with a one-hex spread, and the
/// listener (the camera) is the walker's head.
pub fn extend_play_view(play: &mut Value, s: &WalkSession) {
    let (Some(_), Value::Object(map)) = (s.saved, play) else {
        return;
    };
    let f = s.walker.feet;
    map.insert("focus".into(), json!([round(f.x), round(f.y), round(f.z)]));
    map.insert("zoom".into(), json!(round(EYE_HEIGHT)));
}

/// The walk resources and the ground rebuild (after the play systems, so the scatter is current).
pub struct WalkPlugin;

impl Plugin for WalkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WalkSession>()
            .init_resource::<WalkGround>()
            // The sky layer reads the walker's skybox to decide whether the camera still holds a
            // baked sun, so it runs after walk mode (and photo mode, set before it) has put the
            // skybox on the camera: no frame draws the disc over a baked sun.
            .configure_sets(
                Update,
                crate::app_plugins::AppSet::Walk.before(hex_render::sky::sync_sky_layer),
            )
            .add_systems(Update, hex_play::walk::sync.after(PlaySystems))
            .add_systems(Update, publish_walker.after(crate::ride::sync));
        crate::ride::add(app);
    }
}

/// The farm herds' walker (`hex_play::farm::WalkerAt`): the feet while walk mode is on, so an
/// animal waits rather than walk into the walker.
pub fn publish_walker(session: Res<WalkSession>, at: Option<ResMut<hex_play::farm::WalkerAt>>) {
    let Some(mut at) = at else {
        return;
    };
    let feet = session.saved.map(|_| session.walker.feet.xz());
    if at.0 != feet {
        at.0 = feet;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_match_the_camera_forward() {
        for yaw in [0.0f32, 0.7, -2.1, 3.0] {
            let t = Transform::default().with_rotation(free_rotation(yaw, 0.0, 0.0));
            let (fwd, right) = axes(yaw);
            assert!((t.forward().xz() - fwd).length() < 1e-5, "{yaw}");
            assert!((t.right().xz() - right).length() < 1e-5, "{yaw}");
            let back = yaw_of_heading(heading_deg(yaw));
            assert!(
                ((back - yaw).rem_euclid(std::f32::consts::TAU))
                    .min((yaw - back).rem_euclid(std::f32::consts::TAU))
                    < 1e-4
            );
        }
        assert!((heading_deg(yaw_of_heading(90.0)) - 90.0).abs() < 1e-4);
        assert_eq!(
            axes(yaw_of_heading(90.0)).0.round(),
            Vec2::X,
            "heading 90 is +X"
        );
    }

    #[test]
    fn a_scripted_step_walks_for_exactly_its_seconds_on_open_ground() {
        // An empty world is all edge: the walker stays put and reports it.
        let ground = WalkGround::default();
        let mut s = WalkSession {
            script: Some((Vec2::Y, false, 0.5)),
            ..Default::default()
        };
        let moved = advance(&mut s, &ground, 1.0 / 60.0);
        assert_eq!(moved, 0.0);
        assert_eq!(s.blocked, Some(Blocked::Edge));
        for _ in 0..40 {
            advance(&mut s, &ground, 1.0 / 60.0);
        }
        assert!(s.script.is_none(), "the step ends after its seconds");
    }

    /// Walks a scripted step frame by frame at 60 Hz and returns the metres covered.
    fn scripted_metres(speed: WalkSpeed, sprint: bool, seconds: f32) -> f32 {
        let (mut left, mut metres) = (seconds, 0.0);
        while left > 1e-6 {
            let (d, rest) = scripted_stride(Vec2::Y, speed.of(sprint), left, 1.0 / 60.0);
            metres += d.length();
            left = rest;
        }
        metres
    }

    #[test]
    fn a_scripted_step_covers_speed_times_seconds_and_sprint_is_twice_walk() {
        let default = WalkSpeed::default();
        assert_eq!(default.walk(), 5.0);
        assert_eq!(default.sprint(), 10.0);
        assert!((scripted_metres(default, false, 1.0) - 5.0).abs() < 1e-4);
        assert!((scripted_metres(default, true, 1.0) - 10.0).abs() < 1e-3);
        let set = WalkSpeed::new(5.0).unwrap();
        assert!((scripted_metres(set, false, 2.0) - 10.0).abs() < 1e-3);
        assert!((scripted_metres(set, true, 0.5) - 5.0).abs() < 1e-4);
        for v in [2.8, 4.3, 8.0] {
            let s = WalkSpeed::new(v).unwrap();
            assert_eq!(
                s.sprint(),
                2.0 * s.walk(),
                "sprint is always twice walk at {v}"
            );
        }
    }

    #[test]
    fn the_walk_speed_setting_clamps_to_its_range() {
        assert_eq!(WalkSpeed::new(1.0).unwrap().walk(), WALK_SPEED);
        assert_eq!(WalkSpeed::new(20.0).unwrap().walk(), WALK_SPEED_MAX);
        assert_eq!(WalkSpeed::new(6.5).unwrap().walk(), 6.5);
        assert_eq!(WalkSpeed::new(f32::NAN), None);
        assert_eq!(WalkSpeed::new(f32::INFINITY), None);
    }

    #[test]
    fn the_state_reports_the_walk_and_sprint_speeds_while_off() {
        let ground = WalkGround::default();
        let mut s = WalkSession::default();
        let v = state_json(&s, &ground);
        assert_eq!(
            (v["on"].clone(), v["walk_speed"].clone()),
            (json!(false), json!(5.0))
        );
        assert_eq!(v["sprint_speed"], json!(10.0));
        s.speed = WalkSpeed::new(7.25).unwrap();
        let v = state_json(&s, &ground);
        assert_eq!(
            (v["walk_speed"].clone(), v["sprint_speed"].clone()),
            (json!(7.25), json!(14.5))
        );
    }

    /// Walk, then photo mode from the walker's eye (owner 2026-12-10), then back: the free camera
    /// starts at the eye, photo mode owns the camera and tilt override while open, leaving it puts
    /// the walker back at the same feet and facing with walking's tilt-off override, leaving walk
    /// mode is refused until it does, and leaving walk mode afterwards restores the orbit camera.
    #[test]
    fn photo_from_walk_starts_at_the_eye_returns_to_the_walker_and_orbit_restores_after() {
        use bevy::camera::Exposure;
        use bevy::ecs::system::RunSystemOnce;
        use hex_render::{ActiveScenario, AgentsPaused, Scenario};

        use crate::photo::{PhotoExports, PhotoSession, PhotoSettings};

        let mut world = World::new();
        world.insert_resource(GameState::new(1));
        world.insert_resource(ActiveScenario(Scenario::Play));
        world.init_resource::<WalkSession>();
        world.init_resource::<WalkGround>();
        world.init_resource::<Time>();
        world.init_resource::<PhotoSession>();
        world.init_resource::<PhotoSettings>();
        world.init_resource::<PhotoExports>();
        world.init_resource::<AgentsPaused>();
        let orbit = Transform::from_xyz(0.0, 60.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y);
        let orbit_fov = PerspectiveProjection::default().fov;
        let cam = world
            .spawn((
                Camera3d::default(),
                orbit,
                Projection::Perspective(PerspectiveProjection::default()),
                Exposure { ev100: 12.0 },
            ))
            .id();
        let act = |world: &mut World, a: Action| -> Vec<crate::game::GameEvent> {
            world.resource_mut::<GameState>().apply(a)
        };
        // One frame in the app's order: photo mode, then the walker.
        let frame = |world: &mut World| {
            world.run_system_once(crate::photo::sync).unwrap();
            world.run_system_once(sync).unwrap();
        };
        let camera = |world: &mut World| {
            let t = *world.get::<Transform>(cam).unwrap();
            let Projection::Perspective(p) = world.get::<Projection>(cam).unwrap() else {
                unreachable!()
            };
            (t, p.fov)
        };

        act(&mut world, Action::SetWalk(true));
        frame(&mut world);
        world
            .resource_mut::<WalkSession>()
            .requests
            .push_back(WalkRequest::Look {
                heading: Some(200.0),
                pitch: Some(12.0),
            });
        frame(&mut world);
        let walker = world.resource::<WalkSession>().walker;
        let (eye_t, eye_fov) = camera(&mut world);
        assert_eq!(eye_t, eye(&walker));
        assert!((eye_fov - WALK_FOV_DEG.to_radians()).abs() < 1e-6);

        // P while walking opens photo mode from the eye, with no jump.
        let events = act(&mut world, Action::TogglePhoto);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, crate::game::GameEvent::PhotoModeToggled { on: true })),
            "photo mode opens while walking: {events:?}"
        );
        frame(&mut world);
        let snap = world.resource::<PhotoSession>().saved.expect("photo on");
        assert_eq!(snap.transform, eye_t, "the snapshot is the walker's eye");
        assert_eq!(snap.fov, eye_fov);
        let (entered, fov) = camera(&mut world);
        assert_eq!(entered.translation, eye_t.translation);
        assert!(entered.rotation.angle_between(eye_t.rotation) < 1e-4);
        assert!(
            (fov - eye_fov).abs() < 1e-5,
            "the panel's FOV starts at walking's"
        );
        assert!(
            world.get_resource::<TiltOverride>().unwrap().strength > 0.0,
            "photo mode's tilt preset, not walking's zero-strength override"
        );

        // Fly the free camera and leaving walk mode meanwhile is refused.
        let flown = crate::camera::apply(entered, &Action::Fly(Vec3::new(3.0, 2.0, -9.0)));
        *world.get_mut::<Transform>(cam).unwrap() = flown;
        frame(&mut world);
        assert_eq!(camera(&mut world).0.translation, flown.translation);
        assert_eq!(
            world.resource::<WalkSession>().walker,
            walker,
            "the walker holds still"
        );
        let refused = act(&mut world, Action::ExitWalk);
        assert!(
            matches!(
                &refused[..],
                [crate::game::GameEvent::ActionRefused { action: "walk", .. }]
            ),
            "{refused:?}"
        );
        assert!(world.resource::<GameState>().walk_mode);

        // Leaving photo mode hands back the eye at the same feet and facing.
        act(&mut world, Action::TogglePhoto);
        frame(&mut world);
        assert!(!world.resource::<GameState>().photo_mode);
        assert!(world.resource::<GameState>().walk_mode);
        let back = world.resource::<WalkSession>().walker;
        assert_eq!(back.feet, walker.feet);
        assert_eq!((back.yaw, back.pitch), (walker.yaw, walker.pitch));
        let (t, fov) = camera(&mut world);
        assert_eq!(t, eye(&back));
        assert!((fov - WALK_FOV_DEG.to_radians()).abs() < 1e-6);
        assert_eq!(
            world.get_resource::<TiltOverride>().map(|o| o.strength),
            Some(0.0),
            "walking's tilt-off override is back"
        );

        // Leaving walk mode now restores the orbit camera exactly.
        act(&mut world, Action::ExitWalk);
        frame(&mut world);
        assert_eq!(camera(&mut world), (orbit, orbit_fov));
        assert!(world.resource::<WalkSession>().saved.is_none());
    }

    /// Walking puts a sky on the camera at the IBL's intensity: the IBL's own cubemap at the
    /// untouched noon default, the sun-stripped walker's sky once it is written (entered again
    /// after the clock moved). It follows the time of day's dimming, and leaving restores the
    /// orbit camera's backdrop (no sky).
    #[test]
    fn walking_shows_the_sky_and_leaving_takes_it_off() {
        use bevy::ecs::system::RunSystemOnce;
        let mut world = World::new();
        world.insert_resource(GameState::new(1));
        world.init_resource::<WalkSession>();
        world.init_resource::<WalkGround>();
        world.init_resource::<Time>();
        let specular: Handle<Image> = Handle::default();
        let cam = world
            .spawn((
                Camera3d::default(),
                Transform::from_xyz(0.0, 60.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y),
                Projection::Perspective(PerspectiveProjection::default()),
                EnvironmentMapLight {
                    specular_map: specular.clone(),
                    intensity: 1500.0,
                    ..default()
                },
            ))
            .id();
        let run = |world: &mut World, walk: bool| {
            world.resource_mut::<GameState>().walk_mode = walk;
            world.run_system_once(sync).unwrap();
        };
        run(&mut world, false);
        assert!(world.get::<Skybox>(cam).is_none(), "orbit: the backdrop");
        run(&mut world, true);
        let sky = world.get::<Skybox>(cam).expect("a sky while walking");
        assert_eq!(sky.image.as_ref(), Some(&specular));
        assert_eq!(sky.brightness, 1500.0);
        assert_eq!(sky.rotation, Quat::IDENTITY);
        // Dusk dims the IBL (`hooks::apply_time_of_day`); the sky follows.
        world.get_mut::<EnvironmentMapLight>(cam).unwrap().intensity = 300.0;
        run(&mut world, true);
        assert_eq!(world.get::<Skybox>(cam).unwrap().brightness, 300.0);
        run(&mut world, false);
        assert!(world.get::<Skybox>(cam).is_none(), "orbit again: no sky");
        // With the walker's sky written, entering shows it instead of the baked-sun map.
        let stripped: Handle<Image> =
            bevy::asset::uuid_handle!("7c5c1a8e-0d6b-4a43-9a51-2f7b6f0e3a11");
        world.insert_resource(hex_render::sky::WalkerSky(Some(stripped.clone())));
        run(&mut world, true);
        let sky = world.get::<Skybox>(cam).expect("a sky while walking");
        assert_eq!(sky.image.as_ref(), Some(&stripped));
        assert_ne!(stripped, specular);
        run(&mut world, false);
        assert!(world.get::<Skybox>(cam).is_none());
    }
}
