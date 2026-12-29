//! Riding a vehicle from walk mode (PRD P8): the mount inside [`WalkSession`]. E (or the `ride`
//! command) boards the train vehicle in reach, else takes a boat ([`crate::helm`]) or a car
//! ([`crate::drive`]), and gets off again. While mounted the walker's feet and eye are the vehicle's drawn transform times its seat,
//! and the mouse turns the view as an offset from the vehicle's yaw, so the view turns with the
//! vehicle.
//!
//! [`sync`] runs after the vehicles' poses and the walk ground are written and before the state is
//! published, so the eye and the drawn vehicle use the same pose in the same frame.
use bevy::prelude::*;
use hex_play::{
    boats::{BoatSystems, Boats},
    ride::{self, NoStepOff, Seat},
    trains::{StockPose, TrainKit, TrainsView, placed},
    walk::WalkGround,
};
use hex_render::{ActiveScenario, Scenario};

use crate::app_plugins::AppSet;
use crate::drive::{CarRide, Cars};
use crate::game::{GameEvent, GameState};
use crate::helm::{self, Bank, BoatOffer, BoatRide};
use crate::walk::{
    self, EYE_HEIGHT, LOOK_RAD_PER_PX, MAX_PITCH, WalkRequest, WalkSession, Walker, yaw_of_heading,
};

/// What the walker rides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mount {
    Train(TrainRide),
    Car(CarRide),
    Boat(BoatRide),
}

impl Mount {
    /// The kind as `state().walk.riding` reports it.
    pub fn kind(&self) -> &'static str {
        match self {
            Mount::Train(_) => "train",
            Mount::Car(_) => "car",
            Mount::Boat(_) => "boat",
        }
    }

    pub fn train(&self) -> Option<&TrainRide> {
        match self {
            Mount::Train(r) => Some(r),
            Mount::Car(_) | Mount::Boat(_) => None,
        }
    }
}

/// A seat on one vehicle of a train and the view from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrainRide {
    pub vehicle: u64,
    pub train: u64,
    pub seat: Seat,
    /// The view's yaw (radians, positive left) from the vehicle's engine end.
    pub look: f32,
    pub pitch: f32,
}

/// What E would board: the train vehicle with the seat, or a car of the walker's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum InReach {
    Train { vehicle: u64, train: u64 },
    Car,
    Boat(BoatOffer),
}

impl InReach {
    /// The kind as `state().walk.boards` reports it.
    pub fn kind(&self) -> &'static str {
        match self {
            InReach::Train { .. } => "train",
            InReach::Car => "car",
            InReach::Boat(_) => "boat",
        }
    }

    /// The vehicle and train ids it would ride.
    pub fn train(&self) -> Option<(u64, u64)> {
        match *self {
            InReach::Train { vehicle, train } => Some((vehicle, train)),
            InReach::Car | InReach::Boat(_) => None,
        }
    }

    /// The kind of boat it would take.
    pub fn boat(&self) -> Option<&'static str> {
        match self {
            InReach::Boat(b) => Some(b.kind().name()),
            _ => None,
        }
    }
}

/// The E key and the `ride` command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RideRequest {
    /// Board when walking, get off when riding.
    Toggle,
    Board,
    Leave,
    /// Look, in degrees: `yaw` clockwise from the vehicle's engine end, or the car's nose.
    Look {
        yaw: Option<f32>,
        pitch: Option<f32>,
    },
    /// Driving: hold the pedals (0 to 1; `None` keeps one as it is) and pick an exit.
    Drive {
        throttle: Option<f32>,
        brake: Option<f32>,
        exit: Option<hex_sim::Exit>,
    },
    /// Driving: turn round in the road.
    TurnRound,
    /// In a boat: hold the helm (-1 to 1; `None` keeps one as it is).
    Helm {
        ahead: Option<f32>,
        turn: Option<f32>,
    },
    /// At the ship's wheel: sound her horn.
    Horn,
}

/// The pitch (radians) a rider boards at.
pub(crate) const BOARD_PITCH: f32 = -0.06;

/// The walker yaw that faces a vehicle's engine end: the vehicle's yaw runs from +x toward +z, the
/// walker's from -z toward -x.
pub fn yaw_of_vehicle(yaw: f32) -> f32 {
    -yaw - std::f32::consts::FRAC_PI_2
}

/// The walker on `seat`: the eye is the drawn transform times the seat, the feet under it.
pub fn rider(r: &TrainRide, v: &StockPose, ground: &WalkGround) -> Walker {
    let eye = placed(Some(ground), v).transform_point(r.seat.eye);
    Walker {
        feet: eye - Vec3::Y * EYE_HEIGHT,
        yaw: yaw_of_vehicle(v.yaw) + r.look,
        pitch: r.pitch,
        eye_y: eye.y,
        vy: 0.0,
        airborne: false,
    }
}

fn refusal(e: NoStepOff) -> &'static str {
    match e {
        NoStepOff::Tunnel => "tunnel",
        NoStepOff::Viaduct => "viaduct",
        NoStepOff::Bridge => "bridge",
        NoStepOff::NoRoom => "no_room",
    }
}

pub(crate) fn refuse(s: &mut WalkSession, reason: &'static str) {
    s.ride_refused = Some(reason);
    crate::game::publish_event(&GameEvent::ActionRefused {
        action: "ride",
        reason: reason.into(),
    });
}

/// Boards, rides and leaves (see the module docs). Photo mode holds the camera while it is open;
/// the mount waits and takes the camera back at the vehicle's pose when it closes.
#[allow(clippy::too_many_arguments)]
pub fn sync(
    game: Res<GameState>,
    active: Res<ActiveScenario>,
    view: Res<TrainsView>,
    kit: Res<TrainKit>,
    ground: Res<WalkGround>,
    mut session: ResMut<WalkSession>,
    mut cars: Cars,
    mut boats: Option<ResMut<Boats>>,
    mut bank: Local<Bank>,
    mut cams: Query<&mut Transform, hex_render::post::GameCamera>,
) {
    let s = &mut *session;
    let keys = std::mem::take(&mut s.keys);
    cars.repaint(s.paint);
    let walking = game.walk_mode && s.saved.is_some();
    if !walking {
        s.end_ride();
    }
    // Leaving walk mode, a load and a scenario switch all end here with the car still on the road.
    let play = active.0 == Scenario::Play;
    if !play && matches!(s.mount, Some(Mount::Car(_))) {
        s.end_ride();
    }
    if !matches!(s.mount, Some(Mount::Car(_))) {
        cars.abandon();
    }
    if (!walking || !play)
        && let Some(b) = &mut boats
        && b.player().is_some()
    {
        b.give_up();
    }
    if !walking {
        return;
    }
    if game.photo_mode {
        if let (Some(Mount::Boat(r)), Some(b)) = (&mut s.mount, &mut boats) {
            r.held = Vec2::ZERO;
            b.helm = Vec2::ZERO;
        }
        if let Some(Mount::Car(r)) = &mut s.mount {
            r.held = Vec2::ZERO;
            r.getting_out = None;
            cars.release();
        }
        return;
    }
    let vehicles: &[StockPose] = if play { &view.vehicles } else { &[] };
    let was = s.mount;
    s.in_reach = None;
    if s.mount.is_none() {
        let near = ride::boarding(vehicles, &ground, s.walker.feet, |k| kit.draws(k));
        if play {
            cars.request_kit();
        }
        // A train, a boat that lies here, a car, a boat brought to the bank: the last is on offer
        // along every shore, so it gives way to all that is there already.
        let sea = boats.as_deref().filter(|_| play && !ground.is_empty());
        s.in_reach = near
            .map(|(v, _)| InReach::Train {
                vehicle: v.id,
                train: v.train,
            })
            .or_else(|| helm::in_reach(sea?, &s.walker, &ground).map(InReach::Boat))
            .or_else(|| (play && cars.offers(&s.walker, &ground)).then_some(InReach::Car))
            .or_else(|| helm::at_bank(sea?, &s.walker, &ground, &mut bank).map(InReach::Boat));
        if let Some(WalkRequest::Ride(r)) = s.requests.front().copied() {
            s.requests.pop_front();
            match (r, near) {
                (RideRequest::Toggle | RideRequest::Board, Some((v, seat))) => board(s, v, seat),
                (RideRequest::Toggle | RideRequest::Board, None) if play => {
                    match (s.in_reach, &mut boats) {
                        (Some(InReach::Boat(offer)), Some(b)) => {
                            helm::board(b, s, &ground, offer);
                        }
                        _ => cars.board(s, &ground),
                    }
                }
                (RideRequest::Toggle | RideRequest::Board, None) => refuse(s, "nothing_in_reach"),
                (RideRequest::Leave | RideRequest::Look { .. }, _) => refuse(s, "not_riding"),
                (RideRequest::Drive { .. } | RideRequest::TurnRound, _) => {
                    refuse(s, "not_driving");
                }
                (RideRequest::Helm { .. } | RideRequest::Horn, _) => refuse(s, "not_steering"),
            }
        }
    }
    match s.mount {
        Some(Mount::Train(mut r)) => match vehicles.iter().find(|v| v.id == r.vehicle) {
            Some(v) => ride_on(s, &mut r, v, vehicles, &ground),
            None => {
                let feet = ride::put_off(vehicles, &ground, s.walker.feet);
                put_down(s, feet);
                info!("ride: the vehicle is gone, put down at {feet}");
            }
        },
        Some(Mount::Car(mut r)) => cars.drive_on(s, &mut r, keys, vehicles, &ground),
        Some(Mount::Boat(mut r)) => match &mut boats {
            Some(b) => helm::steer_on(b, s, &mut r, keys.helm, &ground),
            None => s.mount = None,
        },
        None => {}
    }
    if (was.is_some() || s.mount.is_some())
        && let Some(mut t) = cams.iter_mut().next()
    {
        t.set_if_neq(walk::eye(&s.walker));
    }
}

fn board(s: &mut WalkSession, v: &StockPose, seat: Seat) {
    s.mount = Some(Mount::Train(TrainRide {
        vehicle: v.id,
        train: v.train,
        seat,
        look: seat.look,
        pitch: BOARD_PITCH,
    }));
    s.in_reach = None;
    s.ride_refused = None;
    s.blocked = None;
    info!("ride: boarded vehicle {} of train {}", v.id, v.train);
}

/// Stands the walker at `feet`, off the vehicle, facing as it did.
pub(crate) fn put_down(s: &mut WalkSession, feet: Vec3) {
    s.mount = None;
    s.driving = None;
    s.boat = None;
    s.ride_refused = None;
    s.walker = Walker {
        feet,
        eye_y: feet.y + EYE_HEIGHT,
        vy: 0.0,
        airborne: false,
        ..s.walker
    };
}

/// One frame aboard `v`: the look, the queued requests, then the eye on this frame's pose.
fn ride_on(
    s: &mut WalkSession,
    r: &mut TrainRide,
    v: &StockPose,
    vehicles: &[StockPose],
    ground: &WalkGround,
) {
    r.look -= s.look.x * LOOK_RAD_PER_PX;
    r.pitch = (r.pitch - s.look.y * LOOK_RAD_PER_PX).clamp(-MAX_PITCH, MAX_PITCH);
    // Nobody walks aboard: the keys and a scripted walk must not add up and move the walker when
    // it gets off.
    (s.stride, s.look, s.hop) = (Vec2::ZERO, Vec2::ZERO, false);
    s.script = None;
    s.moved = 0.0;
    s.walker = rider(r, v, ground);
    while let Some(q) = s.requests.pop_front() {
        match q {
            WalkRequest::Ride(RideRequest::Toggle | RideRequest::Leave) => {
                match ride::step_off(vehicles, ground, v, s.walker.feet.xz()) {
                    Ok(feet) => {
                        put_down(s, feet);
                        info!("ride: got off at {feet}");
                        return;
                    }
                    Err(e) => refuse(s, refusal(e)),
                }
            }
            WalkRequest::Ride(RideRequest::Board) => refuse(s, "riding"),
            WalkRequest::Ride(RideRequest::Drive { .. } | RideRequest::TurnRound) => {
                refuse(s, "not_driving");
            }
            WalkRequest::Ride(RideRequest::Helm { .. } | RideRequest::Horn) => {
                refuse(s, "not_steering")
            }
            WalkRequest::Ride(RideRequest::Look { yaw, pitch }) => {
                if let Some(y) = yaw.filter(|y| y.is_finite()) {
                    r.look = yaw_of_heading(y);
                }
                set_pitch(r, pitch);
            }
            WalkRequest::Look { heading, pitch } => {
                if let Some(h) = heading.filter(|h| h.is_finite()) {
                    r.look = yaw_of_heading(h) - yaw_of_vehicle(v.yaw);
                }
                set_pitch(r, pitch);
            }
            WalkRequest::To {
                x,
                z,
                heading,
                pitch,
            } => {
                let mut w = s.walker;
                match walk::stand_at(ground, &mut w, Vec2::new(x, z)) {
                    Ok(()) => {
                        walk::look_at(&mut w, heading, pitch);
                        s.walker = w;
                        put_down(s, w.feet);
                        s.blocked = None;
                        return;
                    }
                    Err(b) => {
                        warn!("walk_to ({x}, {z}) refused while riding: {}", b.reason());
                        s.blocked = Some(b);
                    }
                }
            }
            WalkRequest::Step { .. } => refuse(s, "riding"),
        }
    }
    s.walker = rider(r, v, ground);
    s.mount = Some(Mount::Train(*r));
}

fn set_pitch(r: &mut TrainRide, pitch: Option<f32>) {
    if let Some(p) = pitch.filter(|p| p.is_finite()) {
        r.pitch = p.to_radians().clamp(-MAX_PITCH, MAX_PITCH);
    }
}

/// Adds [`sync`] where the module docs say it runs.
pub fn add(app: &mut App) {
    app.add_systems(
        Update,
        sync.in_set(AppSet::Cars)
            .after(walk::sync)
            .after(crate::sim::publish_trains)
            .after(crate::sim::publish_cars)
            .after(BoatSystems)
            .after(hex_play::walk::sync),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::photo::{PhotoExports, PhotoSession, PhotoSettings};
    use crate::sim::CarSim;
    use crate::walk::{OrbitSnapshot, eye};
    use hex_play::play::PlayTile;
    use hex_play::trains::{PlayStock, StockKind};
    use hex_play::walk::PieceShape;
    use hex_render::AgentsPaused;
    use std::collections::{BTreeMap, HashMap};

    /// The six straights and three bends round the start meadow, at `level`, with a viaduct on the
    /// west side when raised.
    fn rail_loop(level: u8) -> GameState {
        let mut g = GameState::new(1);
        let mut put = |id: &str, cells: &[(i32, i32)], level: u8| {
            g.apply(Action::SelectTile(id.into()));
            for (q, r) in cells {
                let c = hex_core::Axial::new(*q, *r);
                g.apply(Action::PlaceAtLevel(c, level));
                assert!(g.world.tile(c).is_some(), "{id} at {q},{r}");
            }
        };
        let straights = [(0, -1), (1, -1), (1, 0), (0, 1), (-1, 1)];
        put("rail_straight", &straights, level);
        if level == 1 {
            put("rail_viaduct_l1", &[(-1, 0)], 0);
        } else {
            put("rail_straight", &[(-1, 0)], level);
        }
        put("rail_bend_60", &[(2, -1), (-1, 2), (-1, -1)], level);
        g
    }

    /// Flat placeholder ground on each tile's level, with the rail lifts the trains ride.
    fn ground(g: &GameState) -> WalkGround {
        let tiles: Vec<PlayTile> = g
            .world
            .tiles()
            .iter()
            .map(|(c, t)| PlayTile {
                cell: *c,
                tile: t.def.clone(),
                rotation: t.rotation,
                level: t.level,
            })
            .collect();
        WalkGround::build(
            &tiles,
            &g.catalog,
            1,
            &[],
            &mut |_| None,
            &mut PieceShape::fallback,
            &BTreeMap::new(),
        )
    }

    /// The app's own systems from the walker to the drawn trains, ordered only by the constraints
    /// the app declares; the camera is an orbit camera and one train is on the loop.
    fn rig(level: u8) -> (App, Entity, Transform) {
        let g = rail_loop(level);
        let mut sim = CarSim::new(&g.world, &g.catalog);
        for _ in 0..20 * hex_sim::TICK_HZ {
            sim.tick();
        }
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .insert_resource(Time::<Fixed>::from_hz(f64::from(hex_sim::TICK_HZ)))
            .insert_resource(ActiveScenario(Scenario::Play))
            .insert_resource(ground(&g))
            .insert_resource(g)
            .insert_resource(sim)
            .insert_resource(TrainKit::Ready(HashMap::from(
                StockKind::ALL.map(|k| (k, vec![])),
            )))
            .init_resource::<TrainsView>()
            .init_resource::<hex_play::cars::CarsView>()
            .init_resource::<hex_play::cars::CarKit>()
            .init_resource::<WalkSession>()
            .init_resource::<AgentsPaused>()
            .init_resource::<PhotoSession>()
            .init_resource::<PhotoSettings>()
            .init_resource::<PhotoExports>()
            .add_systems(FixedUpdate, crate::sim::tick);
        add(&mut app);
        crate::app_plugins::order_sets(&mut app);
        app.add_systems(
            Update,
            (
                crate::sim::publish_trains.in_set(AppSet::Cars),
                walk::sync.in_set(AppSet::Walk),
                crate::photo::sync.in_set(AppSet::Photo),
            ),
        )
        .add_systems(PostUpdate, hex_play::trains::sync);
        let orbit = Transform::from_xyz(0.0, 60.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y);
        let cam = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                orbit,
                Projection::Perspective(PerspectiveProjection::default()),
            ))
            .id();
        app.update();
        app.update();
        (app, cam, orbit)
    }

    fn act(app: &mut App, a: Action) {
        app.world_mut().resource_mut::<GameState>().apply(a);
    }

    fn ask(app: &mut App, r: WalkRequest) {
        app.world_mut()
            .resource_mut::<WalkSession>()
            .requests
            .push_back(r);
    }

    fn session(app: &App) -> &WalkSession {
        app.world().resource::<WalkSession>()
    }

    fn camera(app: &App, cam: Entity) -> Transform {
        *app.world().get::<Transform>(cam).unwrap()
    }

    fn vehicle(app: &App, id: u64) -> StockPose {
        let v = &app.world().resource::<TrainsView>().vehicles;
        *v.iter().find(|v| v.id == id).expect("in the view")
    }

    /// The transform the vehicle `id` is drawn with this frame.
    fn drawn(app: &mut App, id: u64) -> Transform {
        let mut q = app.world_mut().query::<(&PlayStock, &Transform)>();
        *q.iter(app.world()).find(|(s, _)| s.0 == id).unwrap().1
    }

    fn state(app: &App) -> serde_json::Value {
        walk::state_json(session(app), app.world().resource::<WalkGround>())
    }

    /// Walk mode with the walker 1.2 m off the engine's side, where E boards.
    fn beside(app: &mut App) {
        act(app, Action::SetWalk(true));
        app.update();
        let v = vehicle(app, 0);
        let at = Vec2::from(v.pos) + Vec2::from_angle(v.yaw).perp() * 2.7;
        let y = placed(Some(app.world().resource::<WalkGround>()), &v)
            .translation
            .y
            - hex_play::trains::RAIL_TOP_Y;
        let mut s = app.world_mut().resource_mut::<WalkSession>();
        s.walker.feet = Vec3::new(at.x, y, at.y);
        s.walker.eye_y = y + EYE_HEIGHT;
    }

    fn aboard(app: &mut App) -> TrainRide {
        beside(app);
        ask(app, WalkRequest::Ride(RideRequest::Toggle));
        app.update();
        riding(app)
    }

    fn riding(app: &App) -> TrainRide {
        match session(app).mount {
            Some(Mount::Train(r)) => r,
            _ => panic!("not riding: {}", state(app)),
        }
    }

    /// Rides until the ridden vehicle's centre is over a tile the test wants.
    fn ride_to(app: &mut App, want: impl Fn(&str) -> bool) {
        for _ in 0..60 * 60 * 3 {
            let v = vehicle(app, riding(app).vehicle);
            let g = app.world().resource::<WalkGround>();
            if g.tile_at(v.pos.into()).is_some_and(|(_, t)| want(t)) {
                return;
            }
            app.update();
        }
        panic!("the train never got there");
    }

    /// The point of the schedule: for every frame of a moving ride, through bends, the camera is
    /// the transform the vehicle is drawn with that frame times the seat.
    #[test]
    fn the_eye_is_the_drawn_vehicle_times_the_seat_in_the_same_frame() {
        let (mut app, cam, _) = rig(1);
        let r = aboard(&mut app);
        assert_eq!(r.seat, ride::ENGINE_SEAT);
        let (mut metres, mut turned, mut last) = (0.0, 0.0f32, drawn(&mut app, r.vehicle));
        for _ in 0..60 * 20 {
            app.update();
            let body = drawn(&mut app, r.vehicle);
            let cam = camera(&app, cam);
            let want = body.transform_point(r.seat.eye);
            assert!(cam.translation.distance(want) < 1e-4, "{cam:?} {want}");
            assert_eq!(cam, eye(&session(&app).walker));
            // Facing the engine end throughout, wherever the bend has turned it.
            let ahead = (body.rotation * Vec3::X).xz();
            assert!(cam.forward().xz().normalize().distance(ahead) < 1e-3);
            metres += body.translation.distance(last.translation);
            turned += body.rotation.angle_between(last.rotation);
            last = body;
        }
        assert!(metres > 60.0, "the train moved {metres} m");
        assert!(turned > 1.5, "through a bend: {turned} rad");
    }

    #[test]
    fn e_boards_a_moving_train_and_the_state_names_it() {
        let (mut app, _, _) = rig(0);
        beside(&mut app);
        let from = vehicle(&app, 0).pos;
        app.update();
        assert_ne!(vehicle(&app, 0).pos, from, "it is moving");
        let v = state(&app);
        assert_eq!(v["boards"], "train");
        assert_eq!(
            (&v["boards_vehicle"], &v["boards_train"]),
            (&0.into(), &0.into())
        );
        assert!(v["riding"].is_null() && v["vehicle"].is_null());
        app.world_mut()
            .resource_mut::<WalkSession>()
            .intent(&Action::Ride);
        app.update();
        let v = state(&app);
        assert_eq!(v["riding"], "train");
        assert_eq!((&v["vehicle"], &v["train"]), (&0.into(), &0.into()));
        assert!(v["boards"].is_null() && v["ride_refused"].is_null());
    }

    #[test]
    fn nothing_in_reach_is_refused_and_the_walker_stays() {
        let (mut app, _, _) = rig(0);
        act(&mut app, Action::SetWalk(true));
        app.update();
        app.world_mut().resource_mut::<WalkSession>().walker.feet = Vec3::ZERO;
        ask(&mut app, WalkRequest::Ride(RideRequest::Board));
        app.update();
        assert!(session(&app).mount.is_none());
        assert_eq!(session(&app).ride_refused, Some("nothing_in_reach"));
        ask(&mut app, WalkRequest::Ride(RideRequest::Leave));
        app.update();
        assert_eq!(session(&app).ride_refused, Some("not_riding"));
        assert_eq!(session(&app).walker.feet.xz(), Vec2::ZERO);
    }

    /// The look is an offset from the vehicle: turned with the mouse or `ride_look` it holds
    /// through a bend, and `walk_look` takes a compass heading at that moment.
    #[test]
    fn the_look_turns_with_the_vehicle_through_a_bend() {
        let (mut app, _, _) = rig(0);
        aboard(&mut app);
        ask(
            &mut app,
            WalkRequest::Ride(RideRequest::Look {
                yaw: Some(90.0),
                pitch: Some(-10.0),
            }),
        );
        app.update();
        let right_of = |app: &App| {
            let v = vehicle(app, 0);
            let (fwd, _) = walk::axes(session(app).walker.yaw);
            (fwd.distance(Vec2::from_angle(v.yaw).perp()), v.yaw)
        };
        let (off, yaw) = right_of(&app);
        assert!(off < 1e-4, "90 degrees is the right-hand side");
        assert!((session(&app).walker.pitch + 10f32.to_radians()).abs() < 1e-5);
        ride_to(&mut app, |t| t.starts_with("rail_bend"));
        for _ in 0..180 {
            app.update();
            assert!(right_of(&app).0 < 1e-3);
        }
        assert!((right_of(&app).1 - yaw).abs() > 0.3, "the bend turned it");

        app.world_mut().resource_mut::<WalkSession>().look = Vec2::new(200.0, 0.0);
        let before = riding(&app).look;
        app.update();
        assert!((before - riding(&app).look - 200.0 * LOOK_RAD_PER_PX).abs() < 1e-5);
        ask(
            &mut app,
            WalkRequest::Look {
                heading: Some(123.0),
                pitch: None,
            },
        );
        app.update();
        let h = walk::heading_deg(session(&app).walker.yaw);
        assert!((h - 123.0).abs() < 0.1, "{h}");
    }

    /// Keys held aboard do not add up: getting off puts the walker beside the train, still.
    #[test]
    fn getting_off_stands_beside_the_train_and_forgets_held_keys() {
        let (mut app, cam, orbit) = rig(1);
        aboard(&mut app);
        ride_to(&mut app, |t| t == "rail_straight");
        for _ in 0..30 {
            let mut s = app.world_mut().resource_mut::<WalkSession>();
            s.intent(&Action::Stride(Vec2::new(0.0, 0.08)));
            s.intent(&Action::Hop);
            app.update();
        }
        ask(&mut app, WalkRequest::Ride(RideRequest::Leave));
        app.update();
        let feet = session(&app).walker.feet;
        assert!(session(&app).mount.is_none());
        assert_eq!(feet.y, hex_core::LEVEL_STEP, "on the raised ground");
        assert!(ride::distance(&vehicle(&app, 0), feet.xz()) < 3.0);
        assert_eq!(camera(&app, cam), eye(&session(&app).walker));
        app.update();
        assert_eq!(session(&app).walker.feet, feet);
        act(&mut app, Action::ExitWalk);
        app.update();
        assert_eq!(camera(&app, cam), orbit);
    }

    #[test]
    fn getting_off_on_a_viaduct_is_refused_and_the_ride_goes_on() {
        let (mut app, _, _) = rig(1);
        let r = aboard(&mut app);
        ride_to(&mut app, |t| t == "rail_viaduct_l1");
        // Its middle, clear of the abutments' level ground.
        for _ in 0..60 {
            app.update();
        }
        ask(&mut app, WalkRequest::Ride(RideRequest::Toggle));
        app.update();
        assert_eq!(session(&app).ride_refused, Some("viaduct"));
        assert_eq!(riding(&app).vehicle, r.vehicle);
        assert_eq!(state(&app)["ride_refused"], "viaduct");
        ride_to(&mut app, |t| t == "rail_straight");
        for _ in 0..60 {
            app.update();
        }
        ask(&mut app, WalkRequest::Ride(RideRequest::Toggle));
        app.update();
        assert!(session(&app).mount.is_none(), "{}", state(&app));
        assert_eq!(session(&app).ride_refused, None);
    }

    /// `walk_step` is refused aboard; `walk_to` gets off and stands there, or stays aboard where
    /// nothing stands.
    #[test]
    fn the_walk_commands_aboard() {
        let (mut app, _, _) = rig(0);
        aboard(&mut app);
        let step = WalkRequest::Step {
            forward: 1.0,
            right: 0.0,
            seconds: 2.0,
            sprint: false,
        };
        ask(&mut app, step);
        app.update();
        assert_eq!(session(&app).ride_refused, Some("riding"));
        assert!(session(&app).script.is_none());
        let to = |x: f32, z: f32| WalkRequest::To {
            x,
            z,
            heading: Some(90.0),
            pitch: None,
        };
        ask(&mut app, to(500.0, 0.0));
        app.update();
        riding(&app);
        assert_eq!(state(&app)["blocked"], "edge");
        ask(&mut app, to(1.0, 2.0));
        app.update();
        assert!(session(&app).mount.is_none());
        assert_eq!(session(&app).walker.feet, Vec3::new(1.0, 0.0, 2.0));
        assert!((walk::heading_deg(session(&app).walker.yaw) - 90.0).abs() < 1e-3);
        assert!(session(&app).blocked.is_none());
    }

    /// Bulldozed track takes its train: the rider ends on the ground nearby, walking.
    #[test]
    fn a_vanished_train_puts_the_rider_on_the_ground() {
        for photo in [false, true] {
            let (mut app, cam, orbit) = rig(1);
            aboard(&mut app);
            let was = session(&app).walker.feet;
            if photo {
                act(&mut app, Action::TogglePhoto);
                app.update();
            }
            let mut g = rail_loop(1);
            for c in g.world.tiles().keys().copied().collect::<Vec<_>>() {
                g.apply(Action::Bulldoze(c));
            }
            let w = app.world_mut();
            w.resource_mut::<CarSim>().mirror(&g.world, &g.catalog);
            w.resource_mut::<TrainsView>().vehicles.clear();
            app.update();
            if photo {
                act(&mut app, Action::TogglePhoto);
                app.update();
            }
            let s = session(&app);
            assert!(s.mount.is_none() && s.saved.is_some(), "photo {photo}");
            assert!(s.walker.feet.xz().distance(was.xz()) < 24.0);
            assert_eq!(s.walker.feet.y, hex_core::LEVEL_STEP);
            assert_eq!(camera(&app, cam), eye(&s.walker));
            act(&mut app, Action::ExitWalk);
            app.update();
            assert_eq!(camera(&app, cam), orbit);
        }
    }

    /// A load ends walk mode between the walker and the vehicles: the loaded orbit camera stands.
    #[test]
    fn a_load_while_riding_ends_the_ride_and_keeps_the_loaded_camera() {
        let (mut app, cam, _) = rig(0);
        aboard(&mut app);
        let loaded = Transform::from_xyz(5.0, 40.0, 50.0).looking_at(Vec3::ZERO, Vec3::Y);
        // As `persist::run` does after a load.
        app.add_systems(
            Update,
            (move |mut game: ResMut<GameState>,
                   mut s: ResMut<WalkSession>,
                   mut cams: Query<&mut Transform, With<Camera3d>>,
                   mut done: Local<bool>| {
                if !std::mem::replace(&mut *done, true) {
                    *cams.single_mut().unwrap() = loaded;
                    if let Some(OrbitSnapshot { transform, .. }) = s.saved.as_mut() {
                        *transform = loaded;
                    }
                    game.apply(Action::SetWalk(false));
                }
            })
            .in_set(AppSet::Persist),
        );
        app.update();
        assert_eq!(camera(&app, cam), loaded, "in the frame of the load");
        app.update();
        assert_eq!(camera(&app, cam), loaded);
        let s = session(&app);
        assert!(s.mount.is_none() && s.saved.is_none());
        assert!(state(&app)["riding"].is_null());
    }

    /// Photo mode from the seat: agents paused, the train holds and so does the seat; running, the
    /// train goes on under the free camera and leaving returns to the seat where it is now.
    #[test]
    fn photo_mode_returns_to_the_same_seat() {
        for pause in [true, false] {
            let (mut app, cam, orbit) = rig(1);
            let r = aboard(&mut app);
            app.world_mut().resource_mut::<PhotoSettings>().pause_agents = pause;
            app.update();
            let (seat, from) = (camera(&app, cam), vehicle(&app, 0).pos);
            act(&mut app, Action::TogglePhoto);
            for _ in 0..60 {
                app.update();
            }
            let held = camera(&app, cam);
            assert!(held.translation.distance(seat.translation) < 0.2);
            let went = Vec2::from(vehicle(&app, 0).pos).distance(from.into());
            assert_eq!(went < 0.2, pause, "the train went {went} m");
            act(&mut app, Action::TogglePhoto);
            app.update();
            assert_eq!(riding(&app), r, "the same vehicle, seat and look");
            let body = drawn(&mut app, r.vehicle);
            let want = body.transform_point(r.seat.eye);
            assert!(camera(&app, cam).translation.distance(want) < 1e-4);
            act(&mut app, Action::ExitWalk);
            app.update();
            assert_eq!(
                camera(&app, cam),
                orbit,
                "F and Esc restore the orbit camera"
            );
            assert!(session(&app).mount.is_none());
        }
    }
}
