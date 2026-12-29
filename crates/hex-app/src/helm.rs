//! Steering a boat from walk mode (PRD P8): the third [`Mount`] of [`crate::ride`], over the boat in
//! [`hex_play::boats::player`]. E (or `ride`) takes the boat in reach, else brings one to the bank:
//! a rowing boat on a river, a sailing boat on the sea. W and S row or sail ahead and astern, A and
//! D turn, held. The ship is boarded and steered the same way, from her wheelhouse, but only where
//! she lies ([`hex_play::boats::player::ship_berth`]).
//!
//! The boat outlives the ride: left at a bank it lies there, to be taken again, until walk mode ends
//! or another is taken.
use bevy::prelude::*;
use hex_play::{
    boats::{
        Boats,
        plan::BoatKind,
        player::{PlayerBoat, Stop},
    },
    walk::WalkGround,
};
use serde::Serialize;

use crate::ride::{BOARD_PITCH, Mount, RideRequest, put_down, refuse, yaw_of_vehicle};
use crate::walk::{
    self, EYE_HEIGHT, LOOK_RAD_PER_PX, MAX_PITCH, WalkRequest, WalkSession, Walker, yaw_of_heading,
};

/// The view from the boat, and the helm a script holds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BoatRide {
    /// The view's yaw (radians, positive left) from the bow, and its pitch.
    pub look: f32,
    pub pitch: f32,
    /// The helm (x to starboard, y ahead) held by the `helm` command, until the next one or a key.
    pub held: Vec2,
}

/// `state().walk.boat`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct BoatState {
    pub kind: &'static str,
    /// m/s along the bow, negative astern.
    pub speed: f64,
    /// The helm: -1 astern to 1 ahead, and -1 to port to 1 to starboard.
    pub ahead: f64,
    pub turn: f64,
    /// What bars its way ([`Stop::name`]).
    pub stop: Option<&'static str>,
}

/// What E does about boats: the kind it would take, and whether that one lies in reach (`Some` of
/// its plan id, `None` for the player's own) or is brought to the bank.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoatOffer {
    InReach(Option<u64>, BoatKind),
    Brought(BoatKind),
}

impl BoatOffer {
    pub fn kind(self) -> BoatKind {
        match self {
            BoatOffer::InReach(_, k) | BoatOffer::Brought(k) => k,
        }
    }
}

/// The boat that would be brought to the bank, kept until the walker moves or turns: looking for
/// one tries a hull all along the shore.
#[derive(Clone, Copy, Debug, Default)]
pub struct Bank {
    asked: Option<(Vec3, f32, u64)>,
    offer: Option<BoatOffer>,
    age: u32,
}

/// How far the walker moves (m) or turns (rad), or how many frames pass, before the bank is tried again.
const BANK_MOVE: f32 = 1.0;
const BANK_TURN: f32 = 0.5;
const BANK_FRAMES: u32 = 60;

fn cm(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

/// The boat in reach of the walker.
pub fn in_reach(boats: &Boats, w: &Walker, ground: &WalkGround) -> Option<BoatOffer> {
    let (ahead, _) = walk::axes(w.yaw);
    let (id, kind) = boats
        .waters(ground)
        .in_reach(boats.player(), w.feet, ahead)?;
    Some(BoatOffer::InReach(id, kind))
}

/// The boat that lies off the bank here, else the one the walker would be brought.
pub fn at_bank(
    boats: &Boats,
    w: &Walker,
    ground: &WalkGround,
    bank: &mut Bank,
) -> Option<BoatOffer> {
    bank.age += 1;
    let same = bank.asked.is_some_and(|(feet, yaw, rev)| {
        feet.distance(w.feet) < BANK_MOVE
            && (yaw - w.yaw).abs() < BANK_TURN
            && rev == ground.revision
            && bank.age < BANK_FRAMES
    });
    if !same {
        let (ahead, _) = walk::axes(w.yaw);
        let waters = boats.waters(ground);
        *bank = Bank {
            asked: Some((w.feet, w.yaw, ground.revision)),
            offer: waters
                .lying(boats.player(), w.feet, ahead)
                .map(|(id, kind)| BoatOffer::InReach(id, kind))
                .or_else(|| waters.bring(w.feet, ahead).map(|b| BoatOffer::Brought(b.0))),
            age: 0,
        };
    }
    bank.offer
}

/// Puts the walker at the helm of the boat offered, or says why not.
pub fn board(boats: &mut Boats, s: &mut WalkSession, ground: &WalkGround, offer: BoatOffer) {
    let boat = match offer {
        BoatOffer::InReach(None, _) => boats.player().cloned(),
        BoatOffer::InReach(Some(id), _) => PlayerBoat::take(&boats.plan, Some(ground), id),
        BoatOffer::Brought(_) => {
            let (ahead, _) = walk::axes(s.walker.yaw);
            PlayerBoat::bring(&boats.waters(ground), s.walker.feet, ahead)
        }
    };
    let Some(boat) = boat else {
        refuse(s, "nothing_in_reach");
        return;
    };
    info!("helm: aboard a {} boat at {}", boat.kind.name(), boat.pos);
    boats.board(boat);
    s.mount = Some(Mount::Boat(BoatRide {
        pitch: BOARD_PITCH,
        ..default()
    }));
    s.in_reach = None;
    s.ride_refused = None;
    s.car_lost = None;
    s.blocked = None;
}

/// One frame at the helm: the keys, the look, the queued requests, then the eye on the drawn boat.
pub fn steer_on(
    boats: &mut Boats,
    s: &mut WalkSession,
    r: &mut BoatRide,
    keys: Option<Vec2>,
    ground: &WalkGround,
) {
    let Some((eye, heading, tip)) = boats.player_eye() else {
        // Another world was loaded, or its water was built over.
        let at = s.walker.feet.xz();
        let feet = ground.nearest_stand(at).unwrap_or(s.walker.feet);
        put_down(s, feet);
        info!("helm: the boat is gone, put down at {feet}");
        return;
    };
    let yaw = yaw_of_vehicle(heading.to_angle());
    r.look -= s.look.x * LOOK_RAD_PER_PX;
    r.pitch = (r.pitch - s.look.y * LOOK_RAD_PER_PX).clamp(-MAX_PITCH, MAX_PITCH);
    (s.stride, s.look, s.hop) = (Vec2::ZERO, Vec2::ZERO, false);
    s.script = None;
    s.moved = 0.0;
    if keys.is_some() {
        r.held = Vec2::ZERO;
    }
    s.walker = helmsman(r, eye, yaw, tip);
    while let Some(q) = s.requests.pop_front() {
        match q {
            WalkRequest::Ride(RideRequest::Toggle | RideRequest::Leave) => {
                match boats.player().and_then(|b| b.ashore(&boats.plan, ground)) {
                    Some(feet) => {
                        boats.moor();
                        put_down(s, feet);
                        info!("helm: ashore at {feet}");
                        return;
                    }
                    None => refuse(s, no_shore(boats)),
                }
            }
            WalkRequest::Ride(RideRequest::Board) | WalkRequest::Step { .. } => {
                refuse(s, "riding");
            }
            WalkRequest::Ride(RideRequest::Drive { .. } | RideRequest::TurnRound) => {
                refuse(s, "not_driving");
            }
            WalkRequest::Ride(RideRequest::Helm { ahead, turn }) => {
                let part = |v: Option<f32>, was: f32| {
                    v.filter(|v| v.is_finite())
                        .map_or(was, |v| v.clamp(-1.0, 1.0))
                };
                r.held = Vec2::new(part(turn, r.held.x), part(ahead, r.held.y));
            }
            // Only the ship has one.
            WalkRequest::Ride(RideRequest::Horn) => {
                boats.horn = boats.player().is_some_and(|b| b.kind == BoatKind::Ship);
            }
            WalkRequest::Ride(RideRequest::Look { yaw, pitch }) => {
                if let Some(y) = yaw.filter(|y| y.is_finite()) {
                    r.look = yaw_of_heading(y);
                }
                set_pitch(r, pitch);
            }
            WalkRequest::Look { heading, pitch } => {
                if let Some(h) = heading.filter(|h| h.is_finite()) {
                    r.look = yaw_of_heading(h) - yaw;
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
                        boats.moor();
                        s.walker = w;
                        put_down(s, w.feet);
                        s.blocked = None;
                        return;
                    }
                    Err(b) => {
                        warn!("walk_to ({x}, {z}) refused aboard: {}", b.reason());
                        s.blocked = Some(b);
                    }
                }
            }
        }
    }
    let helm = keys.unwrap_or(r.held);
    boats.helm = helm;
    s.walker = helmsman(r, eye, yaw, tip);
    s.boat = boats.player().map(|b| BoatState {
        kind: b.kind.name(),
        speed: cm(b.speed),
        ahead: cm(helm.y),
        turn: cm(helm.x),
        stop: b.stop.map(Stop::name),
    });
    s.mount = Some(Mount::Boat(*r));
}

/// Why nobody can go ashore here: the ship keeps farther off than a boat.
fn no_shore(boats: &Boats) -> &'static str {
    match boats.player().map(|b| b.kind) {
        Some(BoatKind::Ship) => "no_shore_ship",
        _ => "no_shore",
    }
}

fn set_pitch(r: &mut BoatRide, pitch: Option<f32>) {
    if let Some(p) = pitch.filter(|p| p.is_finite()) {
        r.pitch = p.to_radians().clamp(-MAX_PITCH, MAX_PITCH);
    }
}

/// The walker at the helm, its feet a walker's height under the seated eye.
fn helmsman(r: &BoatRide, eye: Vec3, yaw: f32, tip: f32) -> Walker {
    Walker {
        feet: eye - Vec3::Y * EYE_HEIGHT,
        yaw: yaw + r.look,
        pitch: (r.pitch + tip * r.look.cos()).clamp(-MAX_PITCH, MAX_PITCH),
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
    use crate::sim::CarSim;
    use hex_core::Axial;
    use hex_play::boats::{BoatCues, plan::BoatPlan};
    use hex_play::cars::{CarKit, CarsView};
    use hex_play::play::PlayTile;
    use hex_play::trains::{TrainKit, TrainsView};
    use hex_play::walk::PieceShape;
    use hex_render::{ActiveScenario, AgentsPaused, Scenario};
    use std::collections::{BTreeMap, HashMap};

    /// A river along r = 1 beside a row of meadows, on placeholder ground, with the app's own
    /// systems from the walker to the boats.
    fn rig() -> App {
        rig_with(&[])
    }

    /// [`rig`] with `extra` tiles (id, q, r), the first in place of its own.
    fn rig_with(extra: &[(&str, i32, i32)]) -> App {
        let mut g = GameState::new(1);
        let put = |g: &mut GameState, id: &str, q: i32, r: i32| {
            g.apply(Action::SelectTile(id.into()));
            let c = Axial::new(q, r);
            g.apply(Action::PlaceAtLevel(c, 0));
            assert!(g.world.tile(c).is_some(), "{id} at {q},{r}");
        };
        let free = |q: i32, r: i32| !extra.iter().any(|e| (e.1, e.2) == (q, r));
        for q in 1..4 {
            // Nothing beside the extra tiles: their other edges need not match a meadow.
            if extra.is_empty() {
                put(&mut g, "meadow", q, 0);
            }
        }
        for q in 0..4 {
            if free(q, 1) {
                put(&mut g, "river_straight", q, 1);
            } else {
                for (id, q, r) in extra {
                    put(&mut g, id, *q, *r);
                }
            }
        }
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
        let mut plan = BoatPlan::new(&tiles, &g.catalog, 1);
        plan.boats.clear();
        plan.stages.clear();
        let ground = WalkGround::build(
            &tiles,
            &g.catalog,
            1,
            &[],
            &mut |_| None,
            &mut PieceShape::fallback,
            &BTreeMap::new(),
        );
        let sim = CarSim::new(&g.world, &g.catalog);
        let mut app = App::new();
        app.add_plugins(bevy::time::TimePlugin)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(50),
            ))
            .insert_resource(Time::<Fixed>::from_hz(f64::from(hex_sim::TICK_HZ)))
            .insert_resource(ActiveScenario(Scenario::Play))
            .insert_resource(ground)
            .insert_resource(Boats::of(plan))
            .insert_resource(g)
            .insert_resource(sim)
            .insert_resource(CarKit::Ready(HashMap::new()))
            .init_resource::<BoatCues>()
            .init_resource::<TrainKit>()
            .init_resource::<TrainsView>()
            .init_resource::<CarsView>()
            .init_resource::<WalkSession>()
            .init_resource::<AgentsPaused>()
            .init_resource::<PhotoSession>()
            .init_resource::<PhotoSettings>()
            .init_resource::<PhotoExports>()
            .add_systems(FixedUpdate, (crate::sim::tick, hex_play::boats::tick));
        crate::ride::add(&mut app);
        crate::app_plugins::order_sets(&mut app);
        app.add_systems(
            Update,
            (
                walk::sync.in_set(AppSet::Walk),
                crate::photo::sync.in_set(AppSet::Photo),
            ),
        );
        app.world_mut().spawn((
            Camera3d::default(),
            Transform::from_xyz(0.0, 60.0, 80.0).looking_at(Vec3::ZERO, Vec3::Y),
            Projection::Perspective(PerspectiveProjection::default()),
        ));
        app.update();
        app
    }

    fn act(app: &mut App, a: Action) {
        app.world_mut().resource_mut::<GameState>().apply(a);
        app.update();
    }

    fn ask(app: &mut App, r: WalkRequest) {
        let mut s = app.world_mut().resource_mut::<WalkSession>();
        s.requests.push_back(r);
        app.update();
    }

    fn ride(app: &mut App, r: RideRequest) {
        ask(app, WalkRequest::Ride(r));
    }

    fn state(app: &App) -> serde_json::Value {
        walk::state_json(
            app.world().resource::<WalkSession>(),
            app.world().resource::<WalkGround>(),
        )
    }

    fn pos(app: &App) -> Vec2 {
        app.world().resource::<Boats>().player().unwrap().pos
    }

    /// On the bank of the river tile (1, 1), looking at the water.
    fn at_the_bank(app: &mut App) {
        act(app, Action::SetWalk(true));
        let river = Vec2::from(Axial::new(1, 1).to_world(hex_core::HEX_RADIUS));
        let ground = app.world().resource::<WalkGround>();
        let (z, _) = (0..40)
            .map(|k| river.y - 14.0 + k as f32 * 0.5)
            .map(|z| (z, ground.stand(Vec2::new(river.x, z))))
            .take_while(|(_, h)| h.is_ok())
            .last()
            .expect("the bank stands");
        ask(
            app,
            WalkRequest::To {
                x: river.x,
                z,
                heading: Some(180.0),
                pitch: None,
            },
        );
        app.update();
    }

    #[test]
    fn e_brings_a_rowing_boat_and_puts_ashore() {
        let mut app = rig();
        ride(
            &mut app,
            RideRequest::Helm {
                ahead: Some(1.0),
                turn: None,
            },
        );
        act(&mut app, Action::SetWalk(true));
        ride(
            &mut app,
            RideRequest::Helm {
                ahead: Some(1.0),
                turn: None,
            },
        );
        assert_eq!(state(&app)["ride_refused"], "not_steering");
        at_the_bank(&mut app);
        let v = state(&app);
        assert_eq!(
            (&v["boards"], &v["boards_boat"]),
            (&"boat".into(), &"rowing".into()),
            "{v}"
        );
        assert!(
            app.world().resource::<Boats>().player().is_none(),
            "an offer makes none"
        );
        ride(&mut app, RideRequest::Toggle);
        let v = state(&app);
        assert_eq!(
            (&v["riding"], &v["boat"]["kind"]),
            (&"boat".into(), &"rowing".into()),
            "{v}"
        );
        // A rowing boat has no horn, and asking for one is no refusal.
        ride(&mut app, RideRequest::Horn);
        assert!(!app.world().resource::<Boats>().horn);
        assert_eq!(state(&app)["ride_refused"], serde_json::Value::Null);
        let from = pos(&app);
        // Turned to the river's run, held by the script, it goes along it.
        ride(
            &mut app,
            RideRequest::Helm {
                ahead: Some(0.0),
                turn: Some(-1.0),
            },
        );
        for _ in 0..200 {
            app.update();
            if app.world().resource::<Boats>().player().unwrap().heading.x > 0.98 {
                break;
            }
        }
        ride(
            &mut app,
            RideRequest::Helm {
                ahead: Some(1.0),
                turn: Some(0.0),
            },
        );
        for _ in 0..80 {
            app.update();
        }
        assert!(pos(&app).x > from.x + 5.0, "{} from {from}", pos(&app));
        let v = state(&app);
        assert!(v["boat"]["speed"].as_f64().unwrap() > 1.0, "{v}");
        ride(&mut app, RideRequest::Board);
        assert_eq!(state(&app)["ride_refused"], "riding");
        // Ashore the boat stops and lies in reach, to be taken again.
        ride(&mut app, RideRequest::Leave);
        let v = state(&app);
        assert!(v["riding"].is_null() && v["boat"].is_null(), "{v}");
        let left = pos(&app);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(pos(&app), left);
        assert_eq!(state(&app)["boards"], "boat");
        ride(&mut app, RideRequest::Board);
        assert!(pos(&app).distance(left) < 0.1);
        // Leaving walk mode ends it.
        act(&mut app, Action::SetWalk(false));
        assert!(app.world().resource::<Boats>().player().is_none());
        assert!(state(&app)["boat"].is_null());
    }

    #[test]
    fn photo_mode_lets_go_of_the_helm_and_a_lost_boat_puts_the_walker_down() {
        let mut app = rig();
        at_the_bank(&mut app);
        ride(&mut app, RideRequest::Board);
        ride(
            &mut app,
            RideRequest::Helm {
                ahead: Some(1.0),
                turn: None,
            },
        );
        act(&mut app, Action::TogglePhoto);
        assert_eq!(app.world().resource::<Boats>().helm, Vec2::ZERO);
        act(&mut app, Action::TogglePhoto);
        app.update();
        let v = state(&app);
        assert_eq!(
            (&v["riding"], &v["boat"]["ahead"]),
            (&"boat".into(), &0.0.into()),
            "{v}"
        );
        app.world_mut().resource_mut::<Boats>().give_up();
        app.update();
        let v = state(&app);
        assert!(v["riding"].is_null() && v["boat"].is_null(), "{v}");
        let s = app.world().resource::<WalkSession>();
        let ground = app.world().resource::<WalkGround>();
        assert!(ground.stand(s.walker.feet.xz()).is_ok());
    }

    /// Where a road meets the river E takes a car before a boat is brought, but the boat left there
    /// before a car.
    #[test]
    fn a_car_comes_before_a_boat_brought_and_after_one_in_reach() {
        let mut app = rig_with(&[
            ("river_road_bridge", 2, 1),
            ("road_straight", 2, 0),
            ("road_straight", 2, -1),
            ("road_straight", 2, 2),
            ("road_straight", 2, 3),
        ]);
        act(&mut app, Action::SetWalk(true));
        let centre = Vec2::from(Axial::new(2, 1).to_world(hex_core::HEX_RADIUS));
        let mut both = None;
        for k in 0..1200 {
            let p = centre + Vec2::new((k % 40) as f32 * 0.7 - 14.0, (k / 40) as f32 - 15.0);
            let ground = app.world().resource::<WalkGround>();
            let Ok(h) = ground.stand(p) else { continue };
            let w = Walker {
                feet: Vec3::new(p.x, h, p.y),
                ..default()
            };
            let boats = app.world().resource::<Boats>();
            if in_reach(boats, &w, ground).is_none()
                && at_bank(boats, &w, ground, &mut Bank::default()).is_some()
            {
                ask(
                    &mut app,
                    WalkRequest::To {
                        x: p.x,
                        z: p.y,
                        heading: Some(0.0),
                        pitch: None,
                    },
                );
                app.update();
                if state(&app)["boards"] == "car" {
                    both = Some(p);
                    break;
                }
            }
        }
        let p = both.expect("a spot by the bridge with a car and a boat on offer");
        // The same spot with the player's boat lying within reach.
        let (w, boat) = {
            let ground = app.world().resource::<WalkGround>();
            let boats = app.world().resource::<Boats>();
            let feet = Vec3::new(p.x, ground.stand(p).unwrap(), p.y);
            let b = PlayerBoat::bring(&boats.waters(ground), feet, -Vec2::Y).unwrap();
            let w = (0..400)
                .map(|k| p + Vec2::new((k % 20) as f32 - 10.0, (k / 20) as f32 - 10.0) * 0.7)
                .filter_map(|q| Some(Vec3::new(q.x, ground.stand(q).ok()?, q.y)))
                .filter(|f| {
                    boats
                        .waters(ground)
                        .in_reach(Some(&b), *f, -Vec2::Y)
                        .is_some()
                })
                .collect::<Vec<_>>();
            (w, b)
        };
        assert!(!w.is_empty());
        app.world_mut().resource_mut::<Boats>().board(boat);
        for f in w {
            ask(
                &mut app,
                WalkRequest::To {
                    x: f.x,
                    z: f.z,
                    heading: Some(0.0),
                    pitch: None,
                },
            );
            app.update();
            assert_eq!(state(&app)["boards"], "boat", "at {f}");
        }
    }
}
