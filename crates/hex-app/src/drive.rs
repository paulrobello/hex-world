//! Driving a car from walk mode (PRD P8): the second [`Mount`] of [`crate::ride`], over the player's
//! car in [`hex_sim::player`]. E (or `ride`) takes a car on the lane beside the walker when no train
//! is in reach. The car keeps its lane: W and S are the pedals, A and D pick the exit at the next
//! junction, and R turns round.
//!
//! The simulation only hears of a player here, and only once one gets in: the offer is its dry run.
//! A player's car nobody rides is always given up ([`Cars::abandon`]), however the ride ended.
use bevy::{ecs::system::SystemParam, prelude::*};
use hex_play::{
    cars::{CarKit, CarPose, CarsView, PlayerPaint, placed},
    drive::{self, NoStepOut},
    play::{packs::PackRequests, rise::ReducedMotion},
    trains::StockPose,
    walk::WalkGround,
};
use hex_sim::{
    DriveInput, Exit, Limit, PLAYER_CAR, PlayerCar, PlayerLost, SpawnRefusal, TurnRefusal,
};
use serde::Serialize;

use crate::ride::{BOARD_PITCH, Mount, RideRequest, put_down, refuse, yaw_of_vehicle};
use crate::sim::CarSim;
use crate::walk::{
    self, EYE_HEIGHT, LOOK_RAD_PER_PX, MAX_PITCH, WalkRequest, WalkSession, Walker, yaw_of_heading,
};

/// The view from the driver's seat, and what the driver is asking for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CarRide {
    /// The view's yaw (radians, positive left) from the car's nose, and its pitch from the body's.
    pub look: f32,
    pub pitch: f32,
    /// Throttle and brake held by the `drive` command, until the next one or a pedal key.
    pub held: Vec2,
    /// An exit asked for with no junction in sight yet: the next one takes it.
    pub wish: Option<Exit>,
    /// Asked to get out while rolling: the car brakes and the driver gets out once it stands. Holds
    /// whether the throttle has been let go since, after which pressing it drives on instead.
    pub getting_out: Option<bool>,
}

/// This frame's driving keys.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DriveKeys {
    /// Throttle and brake, while either pedal is down.
    pub pedals: Option<Vec2>,
    /// Presses of the exit keys: -1 one exit to the left, 1 to the right.
    pub steer: i32,
    /// In a boat: the helm (x to starboard, y ahead), while any of its keys is down.
    pub helm: Option<Vec2>,
}

/// `state().walk.driving`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DriveState {
    /// m/s, never negative.
    pub speed: f64,
    pub reversing: bool,
    /// In a three-point turn.
    pub turning: bool,
    pub throttle: f64,
    pub brake: f64,
    /// Braking to let the driver out.
    pub getting_out: bool,
    /// What holds the car ([`limit_name`]).
    pub limit: &'static str,
    /// Metres left before it stops at its road's end, once that is in sight.
    pub road_end: Option<f64>,
    pub in_tunnel: bool,
    /// The junctions in sight, nearest first. The exit keys act on the first that is not locked.
    pub junctions: Vec<JunctionState>,
    /// An exit asked for before its junction is in sight.
    pub wish: Option<&'static str>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct JunctionState {
    /// Metres to it.
    pub distance: f64,
    /// The exits, left to right.
    pub exits: Vec<&'static str>,
    pub chosen: &'static str,
    /// The car is too close to change its exit.
    pub locked: bool,
}

pub fn exit_name(e: Exit) -> &'static str {
    match e {
        Exit::Left => "left",
        Exit::Straight => "straight",
        Exit::Right => "right",
    }
}

pub fn limit_name(l: Limit) -> &'static str {
    match l {
        Limit::None => "none",
        Limit::Bend => "bend",
        Limit::Traffic => "traffic",
        Limit::Crossing => "crossing",
        Limit::Zebra => "zebra",
        Limit::LeavingCrossing => "leaving_crossing",
        Limit::RoadEnd => "road_end",
    }
}

/// Why the car went, as `state().walk.car_lost` names it; `None` for one the player left.
fn lost_name(l: PlayerLost) -> Option<&'static str> {
    match l {
        PlayerLost::Left => None,
        PlayerLost::RoadGone => Some("road_gone"),
        PlayerLost::TunnelGone => Some("tunnel_gone"),
        PlayerLost::Train => Some("train"),
    }
}

fn cm(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

impl DriveState {
    fn of(p: &PlayerCar, ride: &CarRide, pedals: Vec2) -> Self {
        Self {
            speed: cm(p.speed()),
            reversing: p.reversing(),
            turning: p.turning(),
            throttle: cm(pedals.x),
            brake: cm(pedals.y),
            getting_out: ride.getting_out.is_some(),
            limit: limit_name(p.limit()),
            road_end: p.road_end().map(cm),
            in_tunnel: p.in_tunnel(),
            junctions: p
                .junctions()
                .iter()
                .map(|j| JunctionState {
                    distance: cm(j.distance),
                    exits: j.exits.iter().map(|e| exit_name(*e)).collect(),
                    chosen: exit_name(j.chosen),
                    locked: j.locked,
                })
                .collect(),
            wish: ride.wish.map(exit_name),
        }
    }
}

/// The exit `steps` along from the chosen one, left to right.
fn exit_beside(exits: &[Exit], chosen: Exit, steps: i32) -> Exit {
    let at = exits.iter().position(|e| *e == chosen).unwrap_or(0) as i32;
    let to = (at + steps).min(exits.len() as i32 - 1).max(0);
    exits.get(to as usize).copied().unwrap_or(chosen)
}

/// The cars as the mount uses them.
#[derive(SystemParam)]
pub struct Cars<'w, 's> {
    sim: ResMut<'w, CarSim>,
    pub view: ResMut<'w, CarsView>,
    kit: Res<'w, CarKit>,
    packs: Option<ResMut<'w, PackRequests>>,
    reduced: Option<Res<'w, ReducedMotion>>,
    paint: Option<ResMut<'w, PlayerPaint>>,
    /// The latest dry run and the tick it was made on: it goes over every road in the world.
    offer: Local<'s, Option<(u64, Result<(), &'static str>)>>,
}

impl Cars<'_, '_> {
    /// Gives up a player's car that nobody rides. Without one it touches nothing.
    pub fn abandon(&mut self) {
        if self.sim.player().is_some() {
            let fade = if self.reduced.as_ref().is_some_and(|r| r.0) {
                0
            } else {
                hex_sim::CAR_FADE_TICKS
            };
            self.sim.leave_player(fade);
        }
    }

    pub fn repaint(&mut self, to: PlayerPaint) {
        if let Some(p) = &mut self.paint {
            p.set_if_neq(to);
        }
    }

    /// Lets go of the pedals.
    pub fn release(&mut self) {
        if self.sim.player().is_some() {
            self.sim.drive(DriveInput::default());
        }
    }

    /// Asks for the cars' pack while there is a road to drive on.
    pub fn request_kit(&mut self) {
        if let Some(packs) = &mut self.packs
            && !packs.cars
            && self.sim.has_roads()
        {
            packs.cars = true;
        }
    }

    /// Whether E would put the walker in a car, or why not.
    fn place(&self, w: &Walker, ground: &WalkGround) -> Result<(), &'static str> {
        const NOTHING: &str = "nothing_in_reach";
        let at = w.feet.xz();
        if !self.sim.road_near(at) {
            return Err(NOTHING);
        }
        let (ahead, _) = walk::axes(w.yaw);
        let pose = self
            .sim
            .player_place(at, drive::REACH, ahead)
            .map_err(|e| match e {
                SpawnRefusal::NoRoad => NOTHING,
                SpawnRefusal::Occupied | SpawnRefusal::AlreadyDriving => "road_busy",
                SpawnRefusal::Crossing => "crossing",
                SpawnRefusal::Forecourt => "forecourt",
            })?;
        // The roads are flat to the simulation, whatever level they are on.
        if !drive::same_level(ground, &pose, w.feet.y) {
            return Err(NOTHING);
        }
        match &*self.kit {
            CarKit::Ready(_) => Ok(()),
            _ => Err("loading"),
        }
    }

    /// [`Cars::place`], made again once a tick.
    pub fn offers(&mut self, w: &Walker, ground: &WalkGround) -> bool {
        let tick = self.sim.ticks();
        let made = match *self.offer {
            Some((t, r)) if t == tick => r,
            _ => {
                let r = self.place(w, ground);
                *self.offer = Some((tick, r));
                r
            }
        };
        made.is_ok()
    }

    /// Gets the walker in, or says why not. The car joins the view in this frame, so the eye has the
    /// pose the car is drawn at from the first one.
    pub fn board(&mut self, s: &mut WalkSession, ground: &WalkGround) {
        let (ahead, _) = walk::axes(s.walker.yaw);
        let placed = self.place(&s.walker, ground).and_then(|()| {
            self.sim
                .spawn_player(s.walker.feet.xz(), drive::REACH, ahead)
                .map_err(|_| "road_busy")
        });
        if let Err(reason) = placed {
            refuse(s, reason);
            return;
        }
        self.view.cars.extend(self.sim.player_pose(1.0));
        s.mount = Some(Mount::Car(CarRide {
            pitch: BOARD_PITCH,
            ..default()
        }));
        s.in_reach = None;
        s.ride_refused = None;
        s.car_lost = None;
        s.blocked = None;
        info!("drive: in a car");
    }

    fn pose(&self) -> Option<CarPose> {
        let me = |c: &&CarPose| c.id == PLAYER_CAR.0;
        self.view.cars.iter().find(me).copied()
    }

    /// Where the driver would stand beside the car, or why it cannot get out.
    fn step_out(
        &self,
        car: &CarPose,
        trains: &[StockPose],
        ground: &WalkGround,
    ) -> Result<Vec3, &'static str> {
        let p = self.sim.player().ok_or("not_riding")?;
        if p.turning() {
            return Err("turning");
        }
        if p.in_tunnel() {
            return Err("tunnel");
        }
        if p.beside().is_none() {
            return Err("crossing");
        }
        if p.speed() > 0.0 {
            return Err("moving");
        }
        let on_road = |q: Vec2| self.sim.on_road(q);
        drive::step_out(&self.view.cars, trains, ground, car, on_road).map_err(|e| match e {
            NoStepOut::Bridge => "bridge",
            NoStepOut::NoRoom => "no_room",
        })
    }

    /// Hands the simulation this frame's pedals and exit.
    fn steer(&mut self, r: &mut CarRide, keys: DriveKeys) -> Vec2 {
        if keys.pedals.is_some() {
            r.held = Vec2::ZERO;
        }
        let mut pedals = keys.pedals.unwrap_or(r.held);
        if let Some(let_go) = &mut r.getting_out {
            if pedals.x == 0.0 {
                *let_go = true;
            } else if *let_go {
                r.getting_out = None;
            }
        }
        if r.getting_out.is_some() {
            pedals = Vec2::Y;
        }
        let open = self
            .sim
            .player()
            .and_then(|p| p.junctions().iter().find(|j| !j.locked));
        let mut exit = None;
        match open {
            Some(j) => {
                if let Some(e) = r.wish.take() {
                    exit = Some(e);
                }
                if keys.steer != 0 {
                    exit = Some(exit_beside(&j.exits, j.chosen, keys.steer));
                }
            }
            None if keys.steer < 0 => r.wish = Some(Exit::Left),
            None if keys.steer > 0 => r.wish = Some(Exit::Right),
            None => {}
        }
        self.sim.drive(DriveInput {
            throttle: pedals.x,
            brake: pedals.y,
            exit,
        });
        pedals
    }

    /// One frame at the wheel: the pedals, the look, the queued requests, then the eye on this
    /// frame's pose.
    pub fn drive_on(
        &mut self,
        s: &mut WalkSession,
        r: &mut CarRide,
        keys: DriveKeys,
        trains: &[StockPose],
        ground: &WalkGround,
    ) {
        let (Some(car), true) = (self.pose(), self.sim.player().is_some()) else {
            self.lost(s, trains, ground);
            return;
        };
        r.look -= s.look.x * LOOK_RAD_PER_PX;
        r.pitch = (r.pitch - s.look.y * LOOK_RAD_PER_PX).clamp(-MAX_PITCH, MAX_PITCH);
        (s.stride, s.look, s.hop) = (Vec2::ZERO, Vec2::ZERO, false);
        s.script = None;
        s.moved = 0.0;
        s.walker = driver(r, &car, ground);
        if r.getting_out.is_some() {
            s.requests.push_front(WalkRequest::Ride(RideRequest::Leave));
        }
        while let Some(q) = s.requests.pop_front() {
            match q {
                WalkRequest::Ride(RideRequest::Toggle | RideRequest::Leave) => {
                    match self.step_out(&car, trains, ground) {
                        Ok(feet) => {
                            put_down(s, feet);
                            self.abandon();
                            info!("drive: got out at {feet}");
                            return;
                        }
                        Err("moving") => {
                            r.held = Vec2::ZERO;
                            r.getting_out.get_or_insert(false);
                            s.ride_refused = None;
                        }
                        Err(reason) => {
                            r.getting_out = None;
                            refuse(s, reason);
                        }
                    }
                }
                WalkRequest::Ride(RideRequest::Board) | WalkRequest::Step { .. } => {
                    refuse(s, "riding");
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
                        r.look = yaw_of_heading(h) - yaw_of_vehicle(car.yaw);
                    }
                    set_pitch(r, pitch);
                }
                WalkRequest::Ride(RideRequest::Drive {
                    throttle,
                    brake,
                    exit,
                }) => {
                    let pedal = |v: Option<f32>, was: f32| {
                        v.filter(|v| v.is_finite())
                            .map_or(was, |v| v.clamp(0.0, 1.0))
                    };
                    r.held = Vec2::new(pedal(throttle, r.held.x), pedal(brake, r.held.y));
                    r.wish = exit.or(r.wish);
                }
                WalkRequest::Ride(RideRequest::TurnRound) => match self.sim.turn_round() {
                    Ok(()) => s.ride_refused = None,
                    Err(e) => refuse(
                        s,
                        match e {
                            TurnRefusal::Moving | TurnRefusal::NoCar => "turn_moving",
                            TurnRefusal::NoRoom => "turn_no_room",
                            TurnRefusal::Blocked => "turn_blocked",
                            TurnRefusal::Crossing => "turn_crossing",
                        },
                    ),
                },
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
                            self.abandon();
                            return;
                        }
                        Err(b) => {
                            warn!("walk_to ({x}, {z}) refused while driving: {}", b.reason());
                            s.blocked = Some(b);
                        }
                    }
                }
            }
        }
        let pedals = self.steer(r, keys);
        s.walker = driver(r, &car, ground);
        s.driving = self.sim.player().map(|p| DriveState::of(p, r, pedals));
        s.mount = Some(Mount::Car(*r));
    }

    /// The car is gone: its driver stands on the nearest ground.
    fn lost(&mut self, s: &mut WalkSession, trains: &[StockPose], ground: &WalkGround) {
        let lost = self.sim.player_lost();
        let at = lost.map_or(s.walker.feet.xz(), |(_, p)| Vec2::from(p.pos));
        let road = s.walker.eye_y - drive::seat().y;
        let feet = drive::put_off(&self.view.cars, trains, ground, at, road);
        put_down(s, feet);
        s.car_lost = lost.and_then(|(why, _)| lost_name(why));
        info!(
            "drive: the car is gone ({:?}), put down at {feet}",
            s.car_lost
        );
    }
}

fn set_pitch(r: &mut CarRide, pitch: Option<f32>) {
    if let Some(p) = pitch.filter(|p| p.is_finite()) {
        r.pitch = p.to_radians().clamp(-MAX_PITCH, MAX_PITCH);
    }
}

/// The walker at the wheel: the eye is the drawn transform times the seat, and the view tips with the
/// body on a ramp.
fn driver(r: &CarRide, car: &CarPose, ground: &WalkGround) -> Walker {
    let body = placed(Some(ground), car);
    let eye = body.transform_point(drive::seat());
    let climb = (body.rotation * Vec3::X).y.clamp(-1.0, 1.0).asin();
    Walker {
        feet: eye - Vec3::Y * EYE_HEIGHT,
        yaw: yaw_of_vehicle(car.yaw) + r.look,
        pitch: (r.pitch + climb * r.look.cos()).clamp(-MAX_PITCH, MAX_PITCH),
        eye_y: eye.y,
        vy: 0.0,
        airborne: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::Action;
    use crate::app_plugins::AppSet;
    use crate::game::GameState;
    use crate::photo::{PhotoExports, PhotoSession, PhotoSettings};
    use crate::walk::eye;
    use hex_core::Axial;
    use hex_play::cars::PlayCar;
    use hex_play::play::PlayTile;
    use hex_play::trains::{StockKind, TrainKit, TrainsView};
    use hex_play::walk::PieceShape;
    use hex_render::{ActiveScenario, AgentsPaused, Scenario};
    use std::collections::{BTreeMap, HashMap};

    type Tiles<'a> = &'a [(&'a str, i32, i32, u8)];

    fn world(tiles: Tiles) -> GameState {
        let mut g = GameState::new(1);
        for (id, q, r, level) in tiles {
            g.apply(Action::SelectTile((*id).into()));
            let c = Axial::new(*q, *r);
            g.apply(Action::PlaceAtLevel(c, *level));
            assert!(g.world.tile(c).is_some(), "{id} at {q},{r}");
        }
        g
    }

    /// A straight road past the start meadow, from (1, 0) to (1, 4).
    fn road(level: u8) -> GameState {
        world(&[0, 1, 2, 3, 4].map(|r| ("road_straight", 1, r, level)))
    }

    /// Flat placeholder ground on each tile's level.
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

    /// The app's own systems from the walker to the drawn cars, ordered only by what the app declares.
    fn rig(g: GameState) -> (App, Entity, Transform) {
        let sim = CarSim::new(&g.world, &g.catalog);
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
            .insert_resource(CarKit::Ready(HashMap::new()))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<hex_play::cars::CarAssets>()
            .init_resource::<TrainKit>()
            .init_resource::<TrainsView>()
            .init_resource::<CarsView>()
            .init_resource::<PackRequests>()
            .init_resource::<WalkSession>()
            .init_resource::<AgentsPaused>()
            .init_resource::<PhotoSession>()
            .init_resource::<PhotoSettings>()
            .init_resource::<PhotoExports>()
            .add_systems(FixedUpdate, crate::sim::tick);
        crate::ride::add(&mut app);
        crate::app_plugins::order_sets(&mut app);
        app.add_systems(
            Update,
            (
                crate::sim::publish_cars.in_set(AppSet::Cars),
                crate::sim::publish_trains.in_set(AppSet::Cars),
                walk::sync.in_set(AppSet::Walk),
                crate::photo::sync.in_set(AppSet::Photo),
            ),
        )
        .add_systems(PostUpdate, hex_play::cars::sync);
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
        let mut s = app.world_mut().resource_mut::<WalkSession>();
        s.requests.push_back(r);
    }

    fn intent(app: &mut App, a: Action) {
        app.world_mut().resource_mut::<WalkSession>().intent(&a);
    }

    fn pedals(app: &mut App, throttle: f32, brake: f32) {
        let (throttle, brake) = (Some(throttle), Some(brake));
        ask(
            app,
            WalkRequest::Ride(RideRequest::Drive {
                throttle,
                brake,
                exit: None,
            }),
        );
    }

    fn run(app: &mut App, frames: usize) {
        for _ in 0..frames {
            app.update();
        }
    }

    fn session(app: &App) -> &WalkSession {
        app.world().resource::<WalkSession>()
    }

    fn state(app: &App) -> serde_json::Value {
        walk::state_json(session(app), app.world().resource::<WalkGround>())
    }

    fn camera(app: &App, cam: Entity) -> Transform {
        *app.world().get::<Transform>(cam).unwrap()
    }

    fn sim(app: &App) -> &CarSim {
        app.world().resource::<CarSim>()
    }

    fn driving(app: &App) -> bool {
        matches!(session(app).mount, Some(Mount::Car(_)))
    }

    /// The transform the player's car is drawn with this frame.
    fn drawn(app: &mut App) -> Option<Transform> {
        let mut q = app.world_mut().query::<(&PlayCar, &Transform)>();
        q.iter(app.world())
            .find(|(c, _)| c.0 == PLAYER_CAR.0)
            .map(|(_, t)| *t)
    }

    /// Walk mode with the walker on the verge at `r` along the road, facing down it.
    fn beside(app: &mut App, r: i32) {
        act(app, Action::SetWalk(true));
        app.update();
        let [ax, az] = Axial::new(1, r).to_world(hex_core::HEX_RADIUS);
        let [bx, bz] = Axial::new(1, r + 1).to_world(hex_core::HEX_RADIUS);
        let ahead = Vec2::new(bx - ax, bz - az).normalize();
        let at = Vec2::new(ax, az) + ahead.perp() * 4.2;
        let y = app
            .world()
            .resource::<WalkGround>()
            .ground(Vec2::new(ax, az))
            .unwrap();
        let mut s = app.world_mut().resource_mut::<WalkSession>();
        s.walker.feet = Vec3::new(at.x, y, at.y);
        s.walker.eye_y = y + EYE_HEIGHT;
        s.walker.yaw = (-ahead.x).atan2(-ahead.y);
        // The offer is made once a tick.
        run(app, 4);
    }

    fn in_car(app: &mut App, r: i32) {
        beside(app, r);
        assert_eq!(state(app)["boards"], "car");
        intent(app, Action::Ride);
        app.update();
        assert!(driving(app), "{}", state(app));
    }

    /// The camera is the drawn car times the seat.
    fn assert_seated(app: &mut App, cam: Entity) -> Transform {
        let body = drawn(app).expect("the car is drawn");
        let at = camera(app, cam);
        let want = body.transform_point(drive::SEAT);
        assert!(at.translation.distance(want) < 1e-4, "{at:?} {want}");
        assert_eq!(at, eye(&session(app).walker));
        body
    }

    /// From the frame of getting in, through driving, a stop, and a three-point turn.
    #[test]
    fn the_eye_is_the_drawn_car_times_the_seat_in_the_same_frame() {
        let (mut app, cam, _) = rig(road(0));
        in_car(&mut app, 0);
        let start = assert_seated(&mut app, cam);
        let (mut top, mut turned, mut asked) = (0.0f64, 0.0f32, false);
        let mut last = start;
        pedals(&mut app, 1.0, 0.0);
        for k in 0..60 * 30 {
            if k == 240 {
                pedals(&mut app, 0.0, 1.0);
            }
            let d = session(&app).driving.clone().unwrap();
            if k > 240 && d.speed == 0.0 && !asked {
                asked = true;
                intent(&mut app, Action::TurnRound);
            }
            app.update();
            let body = assert_seated(&mut app, cam);
            let d = session(&app).driving.clone().unwrap();
            top = top.max(d.speed);
            if asked {
                turned += body.rotation.angle_between(last.rotation);
            }
            last = body;
        }
        assert!(top > 8.0, "{top} m/s");
        assert!(start.translation.distance(last.translation) > 15.0);
        assert!((turned - std::f32::consts::PI).abs() < 0.05, "{turned} rad");
    }

    /// Placeholder ground steps from one level to the next, so a car astride the step tips steeply.
    #[test]
    fn the_view_tips_with_the_body_on_a_climb() {
        let g = world(&[
            ("road_straight", 1, 0, 0),
            ("road_straight", 1, 1, 0),
            ("road_ramp", 1, 2, 0),
            ("road_straight", 1, 3, 1),
            ("road_straight", 1, 4, 1),
        ]);
        let (mut app, cam, _) = rig(g);
        in_car(&mut app, 0);
        pedals(&mut app, 0.6, 0.0);
        let mut steepest = 0.0f32;
        for _ in 0..60 * 14 {
            app.update();
            let body = assert_seated(&mut app, cam);
            let nose = body.rotation * Vec3::X;
            let view = *camera(&app, cam).forward();
            // The placeholder ground has cliffs for ramps, past the look's own limit.
            let want = (nose.y.asin() + BOARD_PITCH).min(MAX_PITCH);
            assert!((view.y.asin() - want).abs() < 1e-3, "{view} {nose}");
            steepest = steepest.max(nose.y);
        }
        assert!(steepest > 0.2, "{steepest}");
        assert!(session(&app).walker.eye_y > hex_core::LEVEL_STEP);
    }

    #[test]
    fn keys_drive_and_release_when_let_go() {
        let (mut app, _, _) = rig(road(0));
        in_car(&mut app, 0);
        let speed = |app: &App| session(app).driving.as_ref().unwrap().speed;
        for _ in 0..90 {
            intent(&mut app, Action::Pedals(Vec2::X));
            app.update();
        }
        let v = speed(&app);
        assert!(v > 3.0, "{v}");
        run(&mut app, 30);
        assert!(speed(&app) < v, "it coasts once W is up");
        assert_eq!(state(&app)["driving"]["throttle"], 0.0);
        // A scripted pedal holds, until a key takes over.
        pedals(&mut app, 1.0, 0.0);
        run(&mut app, 30);
        assert_eq!(state(&app)["driving"]["throttle"], 1.0);
        intent(&mut app, Action::Pedals(Vec2::Y));
        app.update();
        assert_eq!(state(&app)["driving"]["brake"], 1.0);
        app.update();
        assert_eq!(state(&app)["driving"]["throttle"], 0.0);
    }

    /// A Y junction has no straight on: A and D step between left and right, also before it is in
    /// sight.
    #[test]
    fn the_exit_keys_pick_the_way_at_the_next_junction() {
        let g = world(&[
            ("road_straight", 1, 0, 0),
            ("road_straight", 1, 1, 0),
            ("road_straight", 1, 2, 0),
            ("road_junction", 1, 3, 0),
        ]);
        let (mut app, _, _) = rig(g);
        in_car(&mut app, 1);
        run(&mut app, 8);
        let d = state(&app)["driving"].clone();
        let j = &d["junctions"][0];
        assert_eq!(j["exits"], serde_json::json!(["left", "right"]), "{d}");
        assert_eq!(j["chosen"], "right", "{d}");
        let chosen = |app: &App| state(app)["driving"]["junctions"][0]["chosen"].clone();
        for (step, want) in [(-1, "left"), (-1, "left"), (1, "right"), (-1, "left")] {
            intent(&mut app, Action::Steer(step));
            run(&mut app, 8);
            assert_eq!(chosen(&app), want);
        }
        assert_eq!(
            exit_beside(&[Exit::Left, Exit::Straight, Exit::Right], Exit::Left, 1),
            Exit::Straight
        );
        assert_eq!(exit_beside(&[], Exit::Left, 1), Exit::Left);
    }

    #[test]
    fn getting_out_brakes_first_and_stands_on_the_verge() {
        let (mut app, cam, orbit) = rig(road(0));
        in_car(&mut app, 1);
        pedals(&mut app, 1.0, 0.0);
        run(&mut app, 60);
        intent(&mut app, Action::Ride);
        app.update();
        assert!(driving(&app));
        let d = state(&app)["driving"].clone();
        assert_eq!(
            (&d["getting_out"], &d["brake"]),
            (&true.into(), &1.0.into())
        );
        assert!(state(&app)["ride_refused"].is_null());
        let mut frames = 0;
        while driving(&app) {
            app.update();
            frames += 1;
            assert!(frames < 180, "{}", state(&app));
        }
        let s = state(&app);
        assert!(
            !driving(&app) && s["driving"].is_null() && s["ride_refused"].is_null(),
            "{s}"
        );
        let feet = session(&app).walker.feet;
        assert!(!sim(&app).on_road(feet.xz()), "{feet}");
        let car = sim(&app).player_pose(1.0).expect("fading out");
        assert!(drive::distance(&car, feet.xz()) < 3.0);
        assert_eq!(camera(&app, cam), eye(&session(&app).walker));
        run(&mut app, 40);
        assert!(sim(&app).player().is_none() && drawn(&mut app).is_none());
        assert_eq!(session(&app).walker.feet, feet);
        assert_eq!(state(&app)["boards"], "car", "and it can be taken again");
        act(&mut app, Action::ExitWalk);
        app.update();
        assert_eq!(camera(&app, cam), orbit);
    }

    /// E with W still down brakes all the same; W pressed again after letting go drives on.
    #[test]
    fn the_throttle_pressed_again_calls_off_getting_out() {
        let (mut app, _, _) = rig(road(0));
        in_car(&mut app, 0);
        let go = |app: &mut App, frames: usize| {
            for _ in 0..frames {
                intent(app, Action::Pedals(Vec2::X));
                app.update();
            }
        };
        go(&mut app, 60);
        intent(&mut app, Action::Ride);
        go(&mut app, 5);
        assert_eq!(state(&app)["driving"]["getting_out"], true);
        assert_eq!(state(&app)["driving"]["brake"], 1.0);
        run(&mut app, 2);
        go(&mut app, 90);
        assert!(driving(&app));
        assert_eq!(state(&app)["driving"]["getting_out"], false);
        assert!(session(&app).driving.as_ref().unwrap().speed > 3.0);
        intent(&mut app, Action::Ride);
        go(&mut app, 150);
        assert!(!driving(&app), "W held throughout: it stops and lets out");
    }

    #[test]
    fn the_paint_key_repaints_the_car() {
        let (mut app, _, _) = rig(road(0));
        app.init_resource::<PlayerPaint>();
        in_car(&mut app, 0);
        assert_eq!(state(&app)["car_paint"], "blue");
        intent(&mut app, Action::Repaint);
        app.update();
        assert_eq!(state(&app)["car_paint"], "teal");
        assert_eq!(app.world().resource::<PlayerPaint>().name(), "teal");
    }

    /// F and Esc end walk mode before the mount hears of it; the car goes all the same.
    #[test]
    fn leaving_walk_mode_gives_the_car_up() {
        let (mut app, cam, orbit) = rig(road(0));
        in_car(&mut app, 0);
        pedals(&mut app, 1.0, 0.0);
        run(&mut app, 60);
        act(&mut app, Action::ExitWalk);
        app.update();
        assert_eq!(camera(&app, cam), orbit);
        run(&mut app, 40);
        assert!(sim(&app).player().is_none() && drawn(&mut app).is_none());
        in_car(&mut app, 0);
        assert_eq!(session(&app).driving.as_ref().unwrap().throttle, 0.0);
    }

    #[test]
    fn a_bulldozed_road_puts_the_driver_on_the_ground() {
        for (photo, level) in [(false, 0u8), (true, 0), (false, 1)] {
            let (mut app, cam, orbit) = rig(road(level));
            in_car(&mut app, 2);
            pedals(&mut app, 0.5, 0.0);
            run(&mut app, 30);
            let was = session(&app).walker.feet;
            if photo {
                app.world_mut().resource_mut::<PhotoSettings>().pause_agents = false;
                act(&mut app, Action::TogglePhoto);
                app.update();
            }
            let mut g = road(level);
            // From the far end: a tile that holds others to the start cannot go.
            for r in (0..5).rev() {
                g.apply(Action::Bulldoze(Axial::new(1, r)));
            }
            assert_eq!(g.world.tiles().len(), 1);
            let w = app.world_mut();
            w.resource_mut::<CarSim>().mirror(&g.world, &g.catalog);
            run(&mut app, 8);
            if photo {
                act(&mut app, Action::TogglePhoto);
                run(&mut app, 2);
            }
            let s = session(&app);
            assert!(s.mount.is_none() && s.saved.is_some(), "photo {photo}");
            assert_eq!(state(&app)["car_lost"], "road_gone");
            assert!(s.walker.feet.xz().distance(was.xz()) < 24.0);
            assert_eq!(s.walker.feet.y, f32::from(level) * hex_core::LEVEL_STEP);
            assert_eq!(camera(&app, cam), eye(&s.walker));
            assert!(sim(&app).player().is_none() && drawn(&mut app).is_none());
            act(&mut app, Action::ExitWalk);
            app.update();
            assert_eq!(camera(&app, cam), orbit);
        }
    }

    /// Walk mode refuses undo, so a driver cannot take the road from under the car with it.
    #[test]
    fn undo_is_refused_while_driving() {
        let (mut app, cam, _) = rig(road(0));
        in_car(&mut app, 2);
        let tiles = |app: &App| app.world().resource::<GameState>().world.tiles().len();
        let was = tiles(&app);
        act(&mut app, Action::Undo);
        run(&mut app, 8);
        assert_eq!(tiles(&app), was);
        assert!(driving(&app));
        assert_seated(&mut app, cam);
    }

    /// As `persist::run` ends walk mode after a load: the loaded camera stands and the car goes, also
    /// where the loaded world has the same road.
    #[test]
    fn a_load_while_driving_gives_the_car_up_and_keeps_the_loaded_camera() {
        let (mut app, cam, _) = rig(road(0));
        in_car(&mut app, 0);
        pedals(&mut app, 1.0, 0.0);
        run(&mut app, 30);
        let loaded = Transform::from_xyz(5.0, 40.0, 50.0).looking_at(Vec3::ZERO, Vec3::Y);
        app.add_systems(
            Update,
            (move |mut game: ResMut<GameState>,
                   mut s: ResMut<WalkSession>,
                   mut cams: Query<&mut Transform, With<Camera3d>>,
                   mut done: Local<bool>| {
                if !std::mem::replace(&mut *done, true) {
                    *cams.single_mut().unwrap() = loaded;
                    if let Some(snap) = s.saved.as_mut() {
                        snap.transform = loaded;
                    }
                    game.apply(Action::SetWalk(false));
                }
            })
            .in_set(AppSet::Persist),
        );
        app.update();
        assert_eq!(camera(&app, cam), loaded, "in the frame of the load");
        run(&mut app, 40);
        assert_eq!(camera(&app, cam), loaded);
        assert!(session(&app).mount.is_none() && session(&app).saved.is_none());
        assert!(sim(&app).player().is_none() && drawn(&mut app).is_none());
    }

    /// Photo mode lets go of the pedals: paused, the car holds; running, it rolls to a stop. Either
    /// way closing it returns to the seat.
    #[test]
    fn photo_mode_lets_go_of_the_pedals_and_returns_to_the_seat() {
        for pause in [true, false] {
            let (mut app, cam, orbit) = rig(road(0));
            in_car(&mut app, 0);
            app.world_mut().resource_mut::<PhotoSettings>().pause_agents = pause;
            pedals(&mut app, 1.0, 0.0);
            run(&mut app, 60);
            let from = sim(&app).player_pose(1.0).unwrap().pos;
            act(&mut app, Action::TogglePhoto);
            run(&mut app, 60 * 12);
            let p = sim(&app).player().expect("the car waits");
            let went = Vec2::from(sim(&app).player_pose(1.0).unwrap().pos).distance(from.into());
            if pause {
                assert!(went < 0.5, "{went} m");
            } else {
                assert!(
                    went > 0.5 && p.speed() == 0.0,
                    "{went} m, {} m/s",
                    p.speed()
                );
            }
            act(&mut app, Action::TogglePhoto);
            app.update();
            assert!(driving(&app));
            assert_seated(&mut app, cam);
            assert_eq!(state(&app)["driving"]["throttle"], 0.0);
            act(&mut app, Action::ExitWalk);
            app.update();
            assert_eq!(camera(&app, cam), orbit);
        }
    }

    #[test]
    fn the_drawn_player_has_the_simulations_id() {
        assert_eq!(drive::PLAYER_ID, PLAYER_CAR.0);
    }

    #[test]
    fn a_car_cap_change_leaves_the_players_car() {
        let (mut app, cam, _) = rig(road(0));
        in_car(&mut app, 0);
        let w = app.world_mut();
        w.resource_mut::<CarSim>().set_car_cap(0, 0);
        run(&mut app, 30);
        assert!(driving(&app));
        assert_seated(&mut app, cam);
        assert_eq!(sim(&app).player_pose(1.0).unwrap().opacity, 1.0);
    }

    /// The simulation's roads have no height, so the app must not offer one a level up or down.
    #[test]
    fn a_road_on_another_level_is_out_of_reach() {
        let (mut app, _, _) = rig(road(1));
        beside(&mut app, 1);
        assert_eq!(state(&app)["boards"], "car", "on its own level");
        let mut s = app.world_mut().resource_mut::<WalkSession>();
        s.walker.feet.y = 0.0;
        let w = s.walker;
        app.add_systems(
            Update,
            (move |mut s: ResMut<WalkSession>| s.walker = w)
                .after(walk::sync)
                .before(crate::ride::sync),
        );
        run(&mut app, 8);
        assert!(state(&app)["boards"].is_null());
        intent(&mut app, Action::Ride);
        app.update();
        assert_eq!(state(&app)["ride_refused"], "nothing_in_reach");
        assert!(sim(&app).player().is_none());
    }

    #[test]
    fn a_train_in_reach_comes_before_a_car() {
        let (mut app, _, _) = rig(road(0));
        beside(&mut app, 1);
        let feet = session(&app).walker.feet;
        app.insert_resource(TrainKit::Ready(HashMap::from(
            StockKind::ALL.map(|k| (k, vec![])),
        )));
        app.add_systems(
            Update,
            (move |mut v: ResMut<TrainsView>| {
                v.vehicles = vec![StockPose {
                    id: 0,
                    train: 0,
                    kind: StockKind::Engine,
                    pos: [feet.x, feet.z + 3.0],
                    yaw: 0.0,
                    lamps: 0.0,
                }];
            })
            .in_set(AppSet::Cars)
            .after(crate::sim::publish_trains)
            .before(crate::ride::sync),
        );
        app.update();
        assert_eq!(state(&app)["boards"], "train");
        intent(&mut app, Action::Ride);
        app.update();
        assert_eq!(state(&app)["riding"], "train");
        assert!(sim(&app).player().is_none());
    }

    /// Until the car pieces are in, E says so and nothing drives as a placeholder box.
    #[test]
    fn the_cars_pack_is_asked_for_and_waited_for() {
        let (mut app, _, _) = rig(road(0));
        app.insert_resource(CarKit::Idle);
        beside(&mut app, 1);
        run(&mut app, 8);
        assert!(app.world().resource::<PackRequests>().cars);
        assert!(state(&app)["boards"].is_null());
        intent(&mut app, Action::Ride);
        app.update();
        assert_eq!(state(&app)["ride_refused"], "loading");
        app.insert_resource(CarKit::Ready(HashMap::new()));
        run(&mut app, 8);
        assert_eq!(state(&app)["boards"], "car");

        let (mut app, _, _) = rig(world(&[("meadow", 1, 0, 0)]));
        act(&mut app, Action::SetWalk(true));
        run(&mut app, 8);
        assert!(
            !app.world().resource::<PackRequests>().cars,
            "no road, no cars"
        );
    }

    #[test]
    fn driving_commands_on_foot_and_boarding_twice_are_refused() {
        let (mut app, _, _) = rig(road(0));
        beside(&mut app, 1);
        ask(&mut app, WalkRequest::Ride(RideRequest::TurnRound));
        app.update();
        assert_eq!(state(&app)["ride_refused"], "not_driving");
        intent(&mut app, Action::Ride);
        app.update();
        ask(&mut app, WalkRequest::Ride(RideRequest::Board));
        app.update();
        assert_eq!(state(&app)["ride_refused"], "riding");
        pedals(&mut app, 1.0, 0.0);
        run(&mut app, 40);
        intent(&mut app, Action::TurnRound);
        app.update();
        assert_eq!(state(&app)["ride_refused"], "turn_moving");
        let v = state(&app);
        assert!(v["vehicle"].is_null() && v["train"].is_null(), "{v}");
    }

    /// Being offered a car all along changes nothing in the traffic.
    #[test]
    fn a_walker_offered_a_car_leaves_the_traffic_alone() {
        let village = || {
            world(&[
                ("road_straight", 1, 0, 0),
                ("road_straight", 1, 1, 0),
                ("road_junction", 1, 2, 0),
                ("house_cluster", 0, 1, 0),
                ("house_cluster", 1, 3, 0),
            ])
        };
        let list = |app: &App| {
            let mut v = serde_json::json!({});
            sim(app).extend_state(&mut v);
            v
        };
        let (mut a, _, _) = rig(village());
        let (mut b, _, _) = rig(village());
        beside(&mut a, 0);
        run(&mut b, 2);
        let mut offered = 0;
        for _ in 0..60 * 60 {
            a.update();
            b.update();
            offered += usize::from(session(&a).in_reach.is_some());
            assert_eq!(list(&a), list(&b));
        }
        assert!(offered > 1000, "{offered} frames");
    }
}
