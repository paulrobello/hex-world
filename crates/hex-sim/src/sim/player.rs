//! The one car a player drives (P8): lane-bound, inside the fixed-tick traffic.
//!
//! It is never one of [`Simulation::cars`]: it owns no house or spot, does not count toward the car
//! cap, takes no car id and draws nothing from the simulation's generator, so a world nobody drives
//! in runs exactly as it would without this module.
//!
//! - **Path.** The car follows the right-hand lane of a run of road links (`Leg`) that always
//!   reaches past what it could need to stop in. The run is laid again only ahead of the stretch
//!   the car has already claimed, so the cars reacting to it never see that stretch change.
//! - **Traffic.** It joins the rules of [`crate::traffic`] and the forecourt rule as one more car.
//!   Unlike the others it cannot stop at once, so they also know its stopping distance, and a rule
//!   that caps it brakes it. A stopped car the player is not driving claims only the road under
//!   it, and the cars queued behind it claim no further than the car ahead: others drive round
//!   wherever its body leaves them room.
//! - **No lock.** A player may stop inside a junction, where the traffic rules alone would let the
//!   cars it holds up stop across each other for good. A car that has been near it goes nowhere that
//!   could happen until its trip ends (`Guard`), also once the player's car has gone.
//! - **No overlap.** Whatever the rules decide, the player's car moves only to where no other car
//!   stands, and then no other car moves into it. Other cars stop at once, so if no body
//!   overlapped it before a tick, none does after.
//! - **Level crossings.** Trains do not look for cars, so the player's car may stand on a deck only
//!   while no train is near (`Deck`).

use super::{
    Axial, Car, CarId, Home, LAMP_RAMP, ParkedCar, SimConfig, Simulation, SpotRef, TICK_SECONDS,
    manoeuvre, meets_any,
};
use crate::geom::{self, LanePath, Pose, Vec2};
use crate::network::{LinkId, Network, NodeId};
use crate::rail::{CAR_CROSSING_STOP, CAR_LENGTH, CAR_QUEUE_GAP, CAR_QUEUE_SPACING, Railway};
use crate::traffic::{CAR_WIDTH, LOOK_AHEAD, MERGE_HOLD, bodies_meet};
use crate::zebra::{CAR_ZEBRA_STOP, Zebra, Zebras};

/// The id [`Simulation::fade`] and the traffic rules know the player's car by. Car ids count up
/// from 0, so no other car ever has it.
pub const PLAYER_CAR: CarId = CarId(u64::MAX);

/// Top speed (m/s), a little over the traffic's 8. With [`BRAKE`] it stops within the traffic
/// rules' look-ahead less the room a merge needs (`claim`).
pub const TOP_SPEED: f32 = 9.5;
/// Full throttle (m/s²): the traffic's 8 m/s in under three seconds.
pub const ACCEL: f32 = 3.0;
/// Full brake, and the rate the rules brake at when they have the room (m/s²).
pub const BRAKE: f32 = 7.0;
/// Rolling with neither pedal (m/s²).
pub const COAST: f32 = 1.0;
/// Sideways grip (m/s²): a bend is taken at `sqrt(CORNER_GRIP · radius)`.
pub const CORNER_GRIP: f32 = 5.0;
/// Acceleration while the car is being driven off a crossing (m/s²).
pub const CLEAR_ACCEL: f32 = 4.0;
/// Speed of a three-point turn (m/s).
pub const TURN_SPEED: f32 = 2.2;

/// Ticks a driven car that both waits for another and is what keeps it from moving stands before it
/// edges out, and the speed it does so at (m/s).
const EDGE_TICKS: u32 = 30;
const EDGE_SPEED: f32 = 1.5;

/// Where the car's centre stops short of a road's end (m): the room a three-point turn needs ahead
/// of it, so it can turn there with a car standing right behind it.
pub const END_STOP: f32 = 6.6;
/// The same where the road ends too close for that, as when it was just cut: half a car and half a
/// meter.
const END_LIMIT: f32 = 0.5 * CAR_LENGTH + 0.5;
/// Path kept behind the car's centre (m): past the ramp its lamps go down over after a tunnel.
const BACK: f32 = LAMP_RAMP + 2.0;
/// Path laid ahead of the car's centre (m): its largest claim, and a tile more so the corners inside
/// the claim are never next to the path's end, where lanes are rounded differently.
const PLAN_AHEAD: f32 = LOOK_AHEAD + 2.0 * geom::APOTHEM;
/// How far before a junction node the lanes to its exits may part (m): the longest corner arc's
/// tangent, half of a junction tile's arm.
const PARTING: f32 = 8.0;
/// Turns under this many degrees count as straight on.
const STRAIGHT_DEG: f32 = 20.0;
/// Exits within this many degrees of each other are equally straight.
const STRAIGHT_TIE_DEG: f32 = 1.0;
/// Two lanes this close (m), with this cosine between them, are one lane.
const SAME_LANE: f32 = 0.02;
const SAME_WAY: f32 = 0.9995;
/// How far apart the lanes to two exits of one junction run before they part (m), and the distance
/// a car steers from one to the other over.
const DRIFT: f32 = 0.3;
const DRIFT_RUN: f32 = 5.0;
/// The farthest the car's centre may be from a changed road's lane and still steer onto it (m).
const RESEAT: f32 = 1.6;
/// The farthest any part of the body on its lane may be from a road's centre line (m).
const ON_ROAD: f32 = 3.3;
/// The farthest any corner of the body may swing from the centre line in a three-point turn (m):
/// the tunnel arch's half span.
const TURN_REACH: f32 = 3.9;
/// Gap kept between the player's body and every other car's (m), whatever the traffic rules say.
const BODY_MARGIN: f32 = 0.02;
/// The gap others keep to the stretch it needs to stop in (m): over [`BODY_MARGIN`], so none comes
/// so near that it has to brake harder than it can.
const KEEP_OUT: f32 = 0.08;
/// The same between two others near it: they pass that close by design, so only a real overlap (5 cm
/// all round) counts.
const TOUCH: f32 = -0.1;
/// How near the player's car disturbs another (m), which is then kept off the others until its trip
/// ends; how far along its path each is looked at for that, and how closely.
const WATCH: f32 = 60.0;
const TRACK: f32 = 14.0;
const PLACE: f32 = 0.25;
/// The gap kept at those places: under the quarter meter cars turning past each other leave, and
/// over what two bodies can close to between one place and the next.
const PLACE_GAP: f32 = 0.12;
/// Meters of road free of bodies that let a car near the player's, kept waiting
/// [`crate::traffic::STARVE_TICKS`], go on whatever the rules say (m): more than the queue gap, so
/// a car in a queue never does.
const OPEN_WAY: f32 = 3.0;
/// The same, around the whole sweep of a three-point turn (m).
const TURN_MARGIN: f32 = 0.25;
/// A new car needs this much of every other car's road ahead clear (m): a second at their speed.
const SPAWN_CLEAR: f32 = 8.0;
/// A train this close to a deck (m) keeps the player's car off it even while the crossing is open:
/// one at rest there can turn round, and from rest it needs over five seconds to cover this.
const TRAIN_NEAR: f32 = 8.0;
/// A car this little past a line (m) stands at it: its place is a sum of many rounded steps.
const AT_LINE: f32 = 0.05;
/// Where a person stands beside the car (m from its centre): on the verge, off the kerb.
const STAND_ASIDE: f32 = 2.0;

/// A way out of a junction, as the driver sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Exit {
    Left,
    Straight,
    Right,
}

/// What the player asks of the car. The pedals hold until the next [`Simulation::drive`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DriveInput {
    /// 0 to 1.
    pub throttle: f32,
    /// 0 to 1; any brake cuts the throttle.
    pub brake: f32,
    /// A press: the exit to take at the first junction ahead that is not
    /// [`JunctionAhead::locked`], ignored where that junction has no such exit. The next tick uses
    /// it once, so a later call with `None` neither cancels nor repeats it.
    pub exit: Option<Exit>,
}

/// A junction on the car's path.
#[derive(Clone, Debug, PartialEq)]
pub struct JunctionAhead {
    /// Meters from the car's centre to the junction node.
    pub distance: f32,
    /// The exits it offers, left to right. A forecourt's own drive is not one.
    pub exits: Vec<Exit>,
    /// The exit the car will take.
    pub chosen: Exit,
    /// Whether the car has claimed the road into it already, so the choice can no longer change.
    pub locked: bool,
}

/// What keeps the car from going faster, for the HUD.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Limit {
    /// Nothing but the pedals and the top speed.
    None,
    /// A bend.
    Bend,
    /// Another car: following it, or giving way.
    Traffic,
    /// A level crossing that is closed, has a train beside it, or has no room beyond it.
    Crossing,
    /// People are crossing, or about to, on a zebra crossing.
    Zebra,
    /// The crossing is closing and the car is being driven off its deck. The pedals do nothing.
    LeavingCrossing,
    /// The road ends ([`Simulation::turn_round`]).
    RoadEnd,
}

/// Why a car could not be placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpawnRefusal {
    /// The player already has a car.
    AlreadyDriving,
    /// No open road lane within reach.
    NoRoad,
    /// Another car stands there or is about to drive through.
    Occupied,
    /// On a level crossing, in its stop line's place or in the room cars need to clear it.
    Crossing,
    /// Where cars turn in and out of a parking tile.
    Forecourt,
}

/// Why the car could not turn round.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TurnRefusal {
    /// There is no car, or it is fading out.
    NoCar,
    /// It is still rolling, or turning already.
    Moving,
    /// The road is too narrow or too bent here, or the car stands in a junction.
    NoRoom,
    /// Another car is in the way.
    Blocked,
    /// The turn would swing over a railway or a zebra crossing.
    Crossing,
}

/// Why the car was taken away.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerLost {
    /// The player left it and it faded out.
    Left,
    /// The road under it was removed or changed.
    RoadGone,
    /// The tunnel it was in is gone.
    TunnelGone,
    /// A train reached it. Only a train appearing on or beside a deck can: a moving one is seen
    /// in time.
    Train,
}

/// One road link of the car's path, in its direction of travel.
#[derive(Clone, Debug, PartialEq)]
struct Leg {
    link: LinkId,
    /// Whether it is travelled from the link's `a` end to its `b` end.
    forward: bool,
    /// The centre line in travel order, to tell a link from another later laid under its id.
    points: Vec<Vec2>,
    hidden: bool,
    /// Where it starts, in meters along the car's path (negative once the path's back is cut).
    start: f32,
}

impl Leg {
    fn new(net: &Network, link: LinkId, forward: bool) -> Option<Self> {
        let l = net.link(link)?;
        let mut points = l.points().to_vec();
        if !forward {
            points.reverse();
        }
        Some(Self {
            link,
            forward,
            points,
            hidden: l.hidden(),
            start: 0.0,
        })
    }

    fn length(&self) -> f32 {
        geom::polyline_length(&self.points)
    }

    /// The node it runs to.
    fn end(&self, net: &Network) -> Option<NodeId> {
        let (a, b) = net.link(self.link)?.ends();
        Some(if self.forward { b } else { a })
    }

    /// Whether the graph still has this link where it was.
    fn stands(&self, net: &Network) -> bool {
        Leg::new(net, self.link, self.forward).is_some_and(|l| l.points == self.points)
    }

    fn reversed(&self) -> Self {
        let mut points = self.points.clone();
        points.reverse();
        Self {
            forward: !self.forward,
            points,
            ..self.clone()
        }
    }
}

/// The unit direction of the first step of `points`.
fn first_dir(points: &[Vec2]) -> Vec2 {
    LanePath::new(points, 0.0).pose_at_distance(0.0).dir
}

/// Whether `link` is a parking tile's drive off a through road (the bakery's spur): the parking
/// paths' ground, not a road to take.
fn is_drive(net: &Network, link: LinkId) -> bool {
    net.link(link).is_some_and(|l| {
        let (a, b) = l.ends();
        [(a, b), (b, a)].into_iter().any(|(end, root)| {
            net.node(end).is_some_and(|n| n.destination().is_some())
                && net.node(root).is_some_and(|n| n.links().len() >= 3)
        })
    })
}

/// The ways on from the end of `leg`, left to right, with each one's turn in degrees (right is
/// positive).
fn ways_on(net: &Network, leg: &Leg) -> Vec<(Exit, f32, Leg)> {
    let Some(node) = leg.end(net) else {
        return vec![];
    };
    let Some(n) = net.node(node) else {
        return vec![];
    };
    let back: Vec<Vec2> = leg.points.iter().rev().copied().collect();
    let into = geom::scale(first_dir(&back), -1.0);
    let mut out: Vec<(Exit, f32, Leg)> = n
        .links()
        .iter()
        .filter(|l| **l != leg.link && !is_drive(net, **l))
        .filter_map(|l| {
            let next = Leg::new(net, *l, net.link(*l)?.ends().0 == node)?;
            let dir = first_dir(&next.points);
            let turn = geom::cross(into, dir)
                .atan2(geom::dot(into, dir))
                .to_degrees();
            let exit = if turn < -STRAIGHT_DEG {
                Exit::Left
            } else if turn > STRAIGHT_DEG {
                Exit::Right
            } else {
                Exit::Straight
            };
            Some((exit, turn, next))
        })
        .collect();
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out
}

/// The way on a car takes with no choice made: the straightest, and of two equally straight (a Y
/// junction's arms, 60 degrees either side) the right one, which crosses no oncoming lane.
fn default_way(ways: &[(Exit, f32, Leg)]) -> Option<&(Exit, f32, Leg)> {
    let least = ways.iter().map(|w| w.1.abs()).min_by(f32::total_cmp)?;
    ways.iter()
        .rev()
        .find(|w| w.1.abs() <= least + STRAIGHT_TIE_DEG)
}

/// Adds legs to `legs` by [`default_way`] until they are `length` meters long, or the road ends.
fn extend(net: &Network, legs: &mut Vec<Leg>, length: f32) {
    let mut total: f32 = legs.iter().map(Leg::length).sum();
    while total < length {
        let Some(last) = legs.last() else { return };
        let ways = ways_on(net, last);
        let Some((_, _, next)) = default_way(&ways) else {
            return;
        };
        total += next.length();
        legs.push(next.clone());
    }
}

/// The lane along `legs`, with each leg's `start` set to where it begins on it.
fn lay(legs: &mut [Leg], offset: f32) -> LanePath {
    let mut line: Vec<Vec2> = vec![];
    for leg in legs.iter() {
        line.extend(leg.points.iter().skip(usize::from(!line.is_empty())));
    }
    let lane = LanePath::rounded(&line, offset);
    // Each node is looked for a link's length on from the one before, so a road that comes back to a
    // place it has passed is not taken for that pass.
    let (mut at, mut length) = (0.0, 0.0);
    for (k, leg) in legs.iter_mut().enumerate() {
        if k > 0 {
            let reach = (at + 0.5 * length, at + 1.5 * length + 3.0);
            at = lane.project(leg.points[0], reach.0, reach.1).1;
        }
        leg.start = at;
        length = leg.length();
    }
    lane
}

/// What crosses the roads: the railways, and people on the zebra crossings.
#[derive(Clone, Copy)]
pub(super) struct Over<'a> {
    rails: &'a Railway,
    zebras: &'a Zebras,
}

impl<'a> Over<'a> {
    pub(super) fn new(rails: &'a Railway, zebras: &'a Zebras) -> Self {
        Self { rails, zebras }
    }

    /// Whether a car body at `p` reaches a railway or a zebra crossing's bars.
    fn fouls(&self, p: Pose) -> bool {
        self.rails.decks().any(|d| Railway::fouls(d.1, p))
            || self.zebras.iter().any(|z| z.1.fouls(p))
    }
}

/// A level crossing or a zebra crossing on the car's path, in meters along it.
#[derive(Clone, Debug, PartialEq)]
struct Deck {
    cell: Axial,
    /// A zebra crossing: nothing runs over it, so the car stops for it or drives through, and is never driven off.
    zebra: bool,
    /// The stop line, where other cars hold too.
    stop: f32,
    /// Between these a train on the crossing would touch the car's body. On a zebra crossing from the stop line.
    foul: (f32, f32),
    /// Where the car stands clear beyond it.
    exit: f32,
}

/// A three-point turn under way: strokes driven one after the other, alternately forward and in
/// reverse.
#[derive(Clone, Debug, PartialEq)]
struct Turn {
    strokes: Vec<(LanePath, bool)>,
    /// The stroke being driven, and the meters along it at the previous tick and now.
    k: usize,
    prev: f32,
    s: f32,
    /// The car's poses along the whole turn.
    sweep: Vec<Pose>,
}

impl Turn {
    fn pose(&self, k: usize, d: f32) -> Pose {
        let (path, reverse) = &self.strokes[k];
        let mut pose = path.pose_at_distance(d);
        if *reverse {
            pose.dir = geom::scale(pose.dir, -1.0);
        }
        pose
    }

    fn done(&self) -> bool {
        self.k + 1 == self.strokes.len() && self.s >= self.strokes[self.k].0.length()
    }

    /// The turn from `at`, on a lane `offset` right of its road's centre line, to the lane going
    /// back. `ahead` swings forward first and needs 6.3 m of road ahead of the car's centre and
    /// 2.7 m behind it; otherwise it backs first and needs them the other way round.
    fn new(at: Pose, offset: f32, ahead: bool) -> Self {
        let (f, r) = (at.dir, geom::right_of(at.dir));
        let centre = geom::sub(at.pos, geom::scale(r, offset));
        let side = if ahead { 1.0 } else { -1.0 };
        let place = |x: f32, y: f32, left_deg: f32| {
            let (sin, cos) = (side * left_deg.to_radians()).sin_cos();
            Pose {
                pos: geom::add(
                    centre,
                    geom::add(geom::scale(f, side * x), geom::scale(r, y)),
                ),
                dir: geom::sub(geom::scale(f, cos), geom::scale(r, sin)),
            }
        };
        let poses = [
            at,
            place(4.0, -0.9, 60.0),
            place(4.0, 0.9, 120.0),
            place(0.0, -offset, 180.0),
        ];
        let strokes: Vec<(LanePath, bool)> = poses
            .windows(2)
            .enumerate()
            .map(|(k, w)| {
                let reverse = (k % 2 == 1) == ahead;
                (LanePath::new(&geom::hermite_leg(w, reverse), 0.0), reverse)
            })
            .collect();
        let mut turn = Self {
            strokes,
            k: 0,
            prev: 0.0,
            s: 0.0,
            sweep: vec![],
        };
        for k in 0..turn.strokes.len() {
            let len = turn.strokes[k].0.length();
            let steps = (len / super::DRIVE_STEP).ceil() as usize;
            let poses = (0..=steps).map(|i| turn.pose(k, len * i as f32 / steps as f32));
            turn.sweep.extend(poses.collect::<Vec<_>>());
        }
        turn
    }
}

/// A car's body and the places it is about to be in, for [`Guard`]. The places are fixed points of
/// its path, every [`PLACE`] meters from its start, so they do not shift as it moves.
struct Track {
    body: Pose,
    /// Its body at each place from the last one it has passed to [`TRACK`] meters on.
    places: Vec<Pose>,
    /// The first of `places`, counted along the path.
    first: usize,
    /// The place it has reached, an index of `places`, and the one it can come to rest at: the same
    /// but for the player's car.
    now: usize,
    at: usize,
}

impl Track {
    /// The track of `car`, which cannot come to rest within less than `rest` meters.
    fn new(car: &Car, rest: f32) -> Self {
        let first = (car.s / PLACE) as usize;
        let mut track = Self {
            body: car.pose_at_distance(car.s),
            places: (0..=(TRACK / PLACE) as usize)
                .map(|k| car.pose_at_distance((first + k) as f32 * PLACE))
                .collect(),
            first,
            now: 0,
            at: 0,
        };
        track.now = track.place(car.s);
        track.at = track.place(car.s + rest);
        track
    }

    /// The place at or next after `s` meters along the path.
    fn place(&self, s: f32) -> usize {
        ((s / PLACE - 1e-3).ceil().max(0.0) as usize)
            .saturating_sub(self.first)
            .min(self.places.len() - 1)
    }

    /// Meters along the path to place `k`.
    fn meters(&self, k: usize) -> f32 {
        (self.first + k) as f32 * PLACE
    }
}

/// Which pairs of places of two cars leave an order in which both can drive on: from the far ends
/// back, a pair is open when the bodies there keep [`PLACE_GAP`] and one of the two can take a step
/// to a pair that is open. So from an open pair one of the cars can always go on to another.
struct Ways {
    m: usize,
    open: Vec<bool>,
}

impl Ways {
    /// `None` when the two never come close, so every pair is open.
    fn new(a: &Track, b: &Track) -> Option<Self> {
        let (a, b) = (&a.places, &b.places);
        let meet = |i: usize, j: usize| near(a[i], b[j]) && bodies_meet(a[i], b[j], PLACE_GAP);
        let (n, m) = (a.len(), b.len());
        let mut open = vec![true; n * m];
        let mut any = false;
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                let on = i + 1 == n || j + 1 == m || open[(i + 1) * m + j] || open[i * m + j + 1];
                open[i * m + j] = on && !meet(i, j);
                any |= !open[i * m + j];
            }
        }
        any.then_some(Self { m, open })
    }

    fn open(&self, i: usize, j: usize) -> bool {
        self.open[i * self.m + j]
    }
}

/// Keeps the cars near the player's from getting stuck on each other for good. The traffic rules
/// alone rely on cars seldom stopping inside a junction; round a player's car, which may stop
/// anywhere, they do, and two that stop each across the other's way never move again. So each of
/// two cars goes only to places from which both can still drive on ([`Ways`]).
pub(super) struct Guard {
    /// The other cars' tracks, in their order, then the player's: `None` for one in its spot or
    /// away from every car the player's has disturbed.
    tracks: Vec<Option<Track>>,
    /// Each pair of tracks, the lower index first, that come close.
    pairs: Vec<(usize, usize, Ways)>,
}

impl Guard {
    /// The guard round the player's car and every car it has disturbed ([`Car::disturbed`]), or
    /// `None` when there is neither.
    pub(super) fn new(player: Option<&PlayerCar>, cars: &[Car]) -> Option<Self> {
        let at: Vec<Vec2> = cars.iter().map(|c| c.pose_at_distance(c.s).pos).collect();
        let marked: Vec<Vec2> = (cars.iter().zip(&at))
            .filter(|(c, _)| c.disturbed && c.s > 0.0)
            .map(|(_, p)| *p)
            .collect();
        if player.is_none() && marked.is_empty() {
            return None;
        }
        let reach = 2.0 * TRACK + CAR_LENGTH;
        let mut tracks: Vec<Option<Track>> = (cars.iter().zip(&at))
            .map(|(c, p)| {
                let near = c.s > 0.0 && marked.iter().any(|m| geom::dist(*m, *p) < reach);
                near.then(|| Track::new(c, 0.0))
            })
            .collect();
        tracks.push(
            player
                .filter(|p| p.turn.is_none())
                .map(|p| Track::new(&p.car, p.rest())),
        );
        let mut pairs = vec![];
        for (i, a) in tracks.iter().enumerate() {
            for (j, b) in tracks.iter().enumerate().skip(i + 1) {
                if let (Some(a), Some(b)) = (a, b)
                    && geom::dist(a.body.pos, b.body.pos) < reach
                    && let Some(ways) = Ways::new(a, b)
                {
                    pairs.push((i, j, ways));
                }
            }
        }
        Some(Self { tracks, pairs })
    }

    /// The farthest place car `i` may go on to, from where it is up to `to`, with every other car
    /// where it is. A pair that is not open already holds neither: stopping would help nobody.
    fn farthest(&self, i: usize, to: usize) -> usize {
        let Some(me) = &self.tracks[i] else { return to };
        let mut far = to.max(me.at);
        for (a, b, ways) in &self.pairs {
            let (other, first) = match (*a == i, *b == i) {
                (true, _) => (*b, true),
                (_, true) => (*a, false),
                _ => continue,
            };
            let Some(other) = &self.tracks[other] else {
                continue;
            };
            // Against everywhere the other still has to pass before it can rest, not its rest alone.
            let open = |k: usize| {
                (other.now..=other.at).all(|o| {
                    if first {
                        ways.open(k, o)
                    } else {
                        ways.open(o, k)
                    }
                })
            };
            if open(me.at)
                && let Some(shut) = (me.at..=far).find(|k| !open(*k))
            {
                far = shut - 1;
            }
        }
        far
    }

    /// Whether car `i`, or the player's for `None`, has [`OPEN_WAY`] meters before it with no body on
    /// them: whatever then keeps it waiting is a rule, and not a car it would touch.
    pub(super) fn open_way(&self, i: Option<usize>) -> bool {
        let i = i.unwrap_or(self.tracks.len() - 1);
        let Some(me) = &self.tracks[i] else {
            return false;
        };
        let ahead = &me.places[..=(OPEN_WAY / PLACE) as usize];
        self.tracks
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, t)| t.as_ref())
            .all(|t| {
                !ahead
                    .iter()
                    .any(|a| near(*a, t.body) && bodies_meet(*a, t.body, BODY_MARGIN))
            })
    }

    /// Moves car `i` toward `next` meters along its path, as far as it may go. Returns where to.
    pub(super) fn moves(&mut self, i: usize, car: &Car, next: f32) -> f32 {
        let Some(me) = &self.tracks[i] else {
            return next;
        };
        let to = me.place(next);
        let far = self.farthest(i, to);
        let next = if far < to {
            next.min(me.meters(far)).max(car.s)
        } else {
            next
        };
        let (was, then) = (me.body, car.pose_at_distance(next));
        let touches =
            |b: Pose| near(then, b) && bodies_meet(then, b, TOUCH) && !bodies_meet(was, b, TOUCH);
        let others = self.tracks[..self.tracks.len() - 1].iter().enumerate();
        if others
            .filter(|(j, _)| *j != i)
            .filter_map(|(_, t)| t.as_ref())
            .any(|t| touches(t.body))
        {
            return car.s;
        }
        if let Some(me) = &mut self.tracks[i] {
            me.at = me.place(next).max(me.at);
            me.now = me.at;
            me.body = then;
        }
        next
    }

    /// How far the player's car may go, to a stop, with every other car where it is.
    pub(super) fn room(&self, s: f32) -> f32 {
        let i = self.tracks.len() - 1;
        let Some(me) = &self.tracks[i] else {
            return f32::INFINITY;
        };
        let end = me.places.len() - 1;
        let far = self.farthest(i, end);
        if far < end {
            (me.meters(far) - s).max(0.0)
        } else {
            f32::INFINITY
        }
    }

    /// Takes in where the player's car has moved to.
    pub(super) fn player_moved(&mut self, player: &PlayerCar) {
        let car = &player.car;
        if let Some(Some(me)) = self.tracks.last_mut() {
            me.now = me.place(car.s);
            me.at = me.place(car.s + player.rest());
            me.body = car.pose_at_distance(car.s);
        }
    }
}

/// Whether two bodies are near enough to touch.
fn near(a: Pose, b: Pose) -> bool {
    let d = geom::sub(a.pos, b.pos);
    geom::dot(d, d) < (CAR_LENGTH + CAR_WIDTH).powi(2)
}

/// The meters a car at `v` m/s needs to stop, the tick it starts braking in included.
fn stopping(v: f32) -> f32 {
    v * v / (2.0 * BRAKE) + v * TICK_SECONDS
}

/// The meters a car at `v` m/s covers when it brakes fully from the next tick on, tick by tick, so
/// that the place it comes to rest at does not shift while it brakes.
fn braking_run(v: f32) -> f32 {
    let b = BRAKE * TICK_SECONDS;
    let n = (v / b).floor();
    (n * v - 0.5 * b * n * (n + 1.0)).max(0.0) * TICK_SECONDS
}

/// The highest speed whose [`stopping`] distance is `room`.
fn speed_for(room: f32) -> f32 {
    let b = BRAKE * TICK_SECONDS;
    (b * b + 2.0 * BRAKE * room.max(0.0)).sqrt() - b
}

/// How far ahead a car that needs `stopping` meters to stop claims the road: far enough that when a
/// car already nosing into a merge comes into sight there, there is still room to stop behind it.
fn claim(stopping: f32) -> f32 {
    (stopping + CAR_QUEUE_SPACING + MERGE_HOLD + 0.5).min(LOOK_AHEAD)
}

/// The four corners of a car body at `p`.
fn corners(p: Pose) -> [Vec2; 4] {
    let (f, r) = (0.5 * CAR_LENGTH, 0.5 * CAR_WIDTH);
    let side = geom::right_of(p.dir);
    [(f, r), (f, -r), (-f, r), (-f, -r)].map(|(a, b)| {
        geom::add(
            p.pos,
            geom::add(geom::scale(p.dir, a), geom::scale(side, b)),
        )
    })
}

/// The distance from `p` to the nearest road's centre line.
fn off_road(net: &Network, p: Vec2) -> f32 {
    net.links()
        .map(|(_, l)| geom::distance_to_polyline(p, l.points()))
        .fold(f32::INFINITY, f32::min)
}

/// The car a player drives.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerCar {
    /// Its place on its path, as the traffic rules see any car.
    car: Car,
    legs: Vec<Leg>,
    decks: Vec<Deck>,
    junctions: Vec<JunctionAhead>,
    /// Whether the road ends where the path does.
    ends: bool,
    speed: f32,
    input: DriveInput,
    limit: Limit,
    turn: Option<Turn>,
    /// Whether its body kept another car from moving on the last tick.
    in_the_way: bool,
    /// Whether it is edging out past a car that waits for it to move ([`EDGE_TICKS`]).
    edging: bool,
    /// The road graph's version `legs` were last checked against.
    version: u64,
    leaving: Option<(u64, u64)>,
}

impl PlayerCar {
    /// The pose between the previous tick (`alpha = 0`) and the latest one (`alpha = 1`), as
    /// [`Car::pose_at`]. `dir` is the way the nose points, in a three-point turn's reverse too.
    pub fn pose_at(&self, alpha: f32) -> Pose {
        match &self.turn {
            Some(t) => {
                let a = alpha.clamp(0.0, 1.0);
                t.pose(t.k, t.prev + (t.s - t.prev) * a)
            }
            None => self.car.pose_at(alpha),
        }
    }

    /// How lit its headlights are in a tunnel, as [`Car::lamps_at`].
    pub fn lamps_at(&self, alpha: f32) -> f32 {
        self.car.lamps_at(alpha)
    }

    /// Speed in m/s, never negative: [`PlayerCar::reversing`] tells which way.
    pub fn speed(&self) -> f32 {
        self.speed
    }

    /// Whether it is backing, in a three-point turn.
    pub fn reversing(&self) -> bool {
        self.turn.as_ref().is_some_and(|t| t.strokes[t.k].1)
    }

    /// Whether it is making a three-point turn. The pedals do nothing until it ends.
    pub fn turning(&self) -> bool {
        self.turn.is_some()
    }

    /// What holds the car back now.
    pub fn limit(&self) -> Limit {
        self.limit
    }

    /// The junctions on its path, nearest first. [`DriveInput::exit`] sets the first one that is not
    /// locked.
    pub fn junctions(&self) -> &[JunctionAhead] {
        &self.junctions
    }

    /// Meters it can still drive before it stops at its road's end, when its path reaches one.
    pub fn road_end(&self) -> Option<f32> {
        self.ends
            .then(|| (self.car.path.length() - END_STOP - self.car.s).max(0.0))
    }

    /// The road link it is on and those its path takes after it, in travel order.
    pub fn links(&self) -> Vec<LinkId> {
        let here = self.leg_at(self.car.s);
        self.legs[here..].iter().map(|l| l.link).collect()
    }

    /// The lane it follows.
    pub fn path(&self) -> &LanePath {
        &self.car.path
    }

    /// Meters along [`PlayerCar::path`]. The path is cut and laid again as the car drives, so this
    /// is not a running total.
    pub fn distance(&self) -> f32 {
        self.car.s
    }

    /// Whether its centre is inside a tunnel.
    pub fn in_tunnel(&self) -> bool {
        let s = self.car.s;
        self.car.hidden.iter().any(|&(a, b)| s >= a && s <= b)
    }

    /// Where a person leaving the car stands and faces: on the verge at its right, looking the way
    /// it points. `None` in a tunnel, during a three-point turn and where that is on a railway.
    pub fn beside(&self) -> Option<Pose> {
        if self.in_tunnel() || self.turning() {
            return None;
        }
        let on_rails = |d: &Deck| self.car.s > d.stop && self.car.s < d.exit;
        if self.decks.iter().any(on_rails) {
            return None;
        }
        let p = self.pose_at(1.0);
        Some(Pose {
            pos: geom::add(p.pos, geom::scale(geom::right_of(p.dir), STAND_ASIDE)),
            dir: p.dir,
        })
    }

    pub(super) fn leaving(&self) -> Option<(u64, u64)> {
        self.leaving
    }

    pub(super) fn car(&self) -> &Car {
        &self.car
    }

    /// The input in force: a car being left brakes.
    fn pedals(&self) -> DriveInput {
        if self.leaving.is_some() {
            DriveInput {
                brake: 1.0,
                ..DriveInput::default()
            }
        } else {
            self.input
        }
    }

    /// Meters it cannot help driving on: to a stop at the full brake, and off a deck it is on.
    fn rest(&self) -> f32 {
        let s = self.car.s;
        let deck = self
            .decks
            .iter()
            .find(|d| !d.zebra && s > d.stop && s < d.exit);
        braking_run(self.speed).max(deck.map_or(0.0, |d| d.exit - s))
    }

    /// Whether braking at up to twice the full brake stops it by `at`, or it stands there.
    fn makes(&self, at: f32) -> bool {
        let (s, v) = (self.car.s, self.speed);
        at >= s - AT_LINE && v * v <= 4.0 * BRAKE * (at - s + AT_LINE)
    }

    /// Whether it is on the bars of the zebra crossing on `cell`, turning over them, or too near to stop.
    pub(super) fn takes(&self, cell: Axial, z: &Zebra) -> bool {
        if let Some(t) = &self.turn {
            return t.sweep.iter().any(|p| z.fouls(*p));
        }
        let s = self.car.s;
        let coming = |d: &Deck| d.zebra && d.cell == cell && s < d.exit && !self.makes(d.stop);
        z.fouls(self.car.pose_at_distance(s)) || self.speed > 0.0 && self.decks.iter().any(coming)
    }

    /// Whether the player means it to move.
    fn driven_on(&self) -> bool {
        let p = self.pedals();
        self.turn.is_none() && p.throttle > 0.0 && p.brake <= 0.0
    }

    /// The ticks it has stood still as the merge rules count them: a car whose player does not want
    /// to go is not kept waiting by anyone, so it earns no turn by standing.
    pub(super) fn kept_waiting(&self) -> u32 {
        if self.driven_on() {
            self.car.waiting
        } else {
            0
        }
    }

    /// Whether `other` may not move from where it stands to `next` meters along its path: its body
    /// would touch the player's anywhere it still needs to stop in, or enter the sweep of its
    /// three-point turn. So the player's car never has a body put in front of it that it cannot
    /// stop short of.
    pub(super) fn bars(&self, other: &Car, next: f32) -> bool {
        let (now, then) = (
            other.pose_at_distance(other.s),
            other.pose_at_distance(next),
        );
        match &self.turn {
            Some(t) => {
                let near = geom::dist(then.pos, t.sweep[0].pos) < 4.0 * CAR_LENGTH;
                let meets = |p| t.sweep.iter().any(|q| bodies_meet(p, *q, TURN_MARGIN));
                near && meets(then) && !meets(now)
            }
            None => {
                let run = self.speed * self.speed / (2.0 * BRAKE);
                let near = geom::dist(then.pos, self.pose_at(1.0).pos) < run + 2.0 * CAR_LENGTH;
                near && (0..)
                    .map(|k| 0.5 * PLACE * k as f32)
                    .take_while(|d| *d < run + 0.5 * PLACE)
                    .map(|d| self.car.path.pose_at_distance(self.car.s + d.min(run)))
                    .any(|me| bodies_meet(then, me, KEEP_OUT) && !bodies_meet(now, me, KEEP_OUT))
            }
        }
    }

    /// Whether any of `cars`, or the player's car, stands on `path` between `from` and `to` meters
    /// along it, going the same way. `skip` is the car whose path it is.
    fn on_path(&self, path: &LanePath, from: f32, to: f32, cars: &[Car], skip: CarId) -> bool {
        let on = |p: Pose| {
            let (off, at) = path.project(p.pos, from, to);
            off < 1.5 && at > from && at < to && {
                geom::dot(path.pose_at_distance(at).dir, p.dir) > 0.5
            }
        };
        (skip != PLAYER_CAR && on(self.pose_at(1.0)))
            || cars
                .iter()
                .any(|c| c.id != skip && on(c.pose_at_distance(c.s)))
    }

    /// Whether a car standing at `at` is near enough for the player's to be why.
    pub(super) fn near(&self, at: Vec2) -> bool {
        geom::dist(at, self.pose_at(1.0).pos) < WATCH
    }

    /// Finds the queue behind it. While it stands, each car in it claims the road only up to the car
    /// ahead: its way on is shut, so it must not keep others waiting for it at a junction beyond,
    /// least of all one the player's car is itself waiting for.
    fn find_queue(&self, cars: &mut [Car]) {
        for c in cars.iter_mut() {
            c.claim = LOOK_AHEAD;
        }
        if self.speed > 0.0 {
            return;
        }
        let mut queue: Vec<CarId> = vec![];
        let mut ahead = vec![self.pose_at(1.0)];
        while let Some(front) = ahead.pop() {
            for c in cars.iter_mut() {
                if c.waiting == 0 || c.s <= 0.0 || queue.contains(&c.id) {
                    continue;
                }
                let (off, at) = c.path.project(front.pos, c.s, c.s + LOOK_AHEAD);
                let same = geom::dot(c.path.pose_at_distance(at).dir, front.dir) > 0.5;
                if off < 1.5 && same && at > c.s + 0.5 * CAR_LENGTH {
                    c.claim = at - c.s;
                    queue.push(c.id);
                    ahead.push(c.pose_at_distance(c.s));
                }
            }
        }
    }

    /// Decides whether it edges out: it has stood [`EDGE_TICKS`] while a car waits for it to move, or
    /// four times that `held` by a rule before an `open` way. It then goes on at a crawl wherever
    /// no body is, until neither holds. Crossings and road ends still stop it.
    pub(super) fn edge_out(&mut self, held: bool, open: bool) {
        let due = |ticks| self.edging || self.car.waiting >= ticks;
        self.edging = self.driven_on()
            && (self.in_the_way && due(EDGE_TICKS) || held && open && due(4 * EDGE_TICKS));
    }

    /// Moves the car one tick. `cap` and `drive` are how far the traffic and forecourt rules let it
    /// go, in meters along its path.
    pub(super) fn advance(
        &mut self,
        cap: f32,
        drive: f32,
        cars: &[Car],
        parked: &[ParkedCar],
        rails: Over<'_>,
        round: Option<&Guard>,
    ) {
        if self.turn.is_some() {
            self.advance_turn();
            return;
        }
        let s = self.car.s;
        let v = self.speed;
        let end = self.car.path.length() - END_STOP;
        let makes = |at: f32| self.makes(at);
        let mut forced: Option<f32> = None;
        // The nearest crossing hold: where, and the farthest it may go if it cannot stop there.
        let mut crossing = f32::INFINITY;
        let mut why = Limit::Crossing;
        for deck in self.decks.iter().filter(|d| s < d.exit) {
            let shut = if deck.zebra {
                rails.zebras.get(deck.cell).is_some_and(Zebra::held)
            } else {
                rails.rails.crossing_unsafe(deck.cell, TRAIN_NEAR)
            };
            if s > deck.foul.0 + AT_LINE {
                if shut && !deck.zebra {
                    forced = Some(deck.exit);
                }
                continue;
            }
            let beyond = deck.exit + CAR_QUEUE_SPACING;
            let from = s.min(deck.stop) + 0.1;
            let room = end >= deck.exit - 1e-3
                && !self.on_path(&self.car.path, from, beyond, cars, PLAYER_CAR);
            if !shut && room {
                continue;
            }
            if makes(deck.stop) {
                let hold = deck.stop.max(s);
                if hold < crossing {
                    crossing = hold;
                    why = match (deck.zebra, shut) {
                        (false, _) => Limit::Crossing,
                        (true, true) => Limit::Zebra,
                        (true, false) => Limit::Traffic,
                    };
                }
            } else if deck.zebra {
                // Too late to stop for it: nobody steps out until it is through (`takes`).
            } else if makes(deck.foul.0) {
                // Past the line but short of the deck it stops where it can, and goes no nearer.
                crossing = crossing.min((s + v * v / (2.0 * BRAKE)).min(deck.foul.0).max(s));
            } else if shut {
                // Too late to stop short of the deck: over it is the quicker way off it.
                forced = Some(deck.exit);
            }
        }
        let edging = self.edging;
        let room = round.map_or(f32::INFINITY, |g| g.room(s));
        let clear = s + self.clear_ahead(cars, parked);
        // (hold, how far past it the car may brake, why). A slack of infinity marks a rule: where
        // the car cannot stop for it at the full brake it runs on past, and others mind it there.
        let holds = [
            match forced {
                // Only a body in the way holds a car leaving a deck, and there was none in its exit
                // when it went on.
                Some(exit) => (cap.max(exit), f32::INFINITY, Limit::Traffic),
                None if edging => (f32::INFINITY, 0.0, Limit::Traffic),
                None => (cap.min(drive), f32::INFINITY, Limit::Traffic),
            },
            (crossing, 0.0, why),
            // Driven off a deck it goes whatever it locks with.
            match forced {
                None => (s + room, f32::INFINITY, Limit::Traffic),
                Some(_) => (f32::INFINITY, 0.0, Limit::Traffic),
            },
            (clear, 0.0, Limit::Traffic),
            (end, END_STOP - END_LIMIT, Limit::RoadEnd),
        ];

        let pedals = self.pedals();
        let brake = BRAKE * TICK_SECONDS;
        let mut want = if forced.is_some() {
            v + CLEAR_ACCEL * TICK_SECONDS
        } else if pedals.brake > 0.0 {
            v - brake * pedals.brake.min(1.0)
        } else if pedals.throttle > 0.0 {
            v + ACCEL * pedals.throttle.min(1.0) * TICK_SECONDS
        } else {
            v - COAST * TICK_SECONDS
        }
        .clamp(0.0, if edging { EDGE_SPEED } else { TOP_SPEED });
        let mut limit = Limit::None;
        let bend = self.bend_speed();
        if bend < want {
            want = bend.max(v - brake).max(0.0);
            limit = Limit::Bend;
        }
        let mut last = f32::INFINITY;
        for (hold, slack, why) in holds {
            let room = hold - s;
            let ease = speed_for(room);
            if ease >= want {
                continue;
            }
            limit = why;
            if room >= 0.0 && ease >= v - brake {
                want = ease;
                last = last.min(hold);
                continue;
            }
            if slack == f32::INFINITY {
                want = want.min((v - brake).max(0.0));
                continue;
            }
            // It cannot stop there at the full brake: it brakes as hard as the slack allows.
            let room = (room + slack).max(0.0);
            let hard = if room > 0.0 {
                (v * v / (2.0 * room) * TICK_SECONDS).max(brake)
            } else {
                v
            };
            want = want.min((v - hard).max(0.0));
            last = last.min(hold.max(s) + slack);
        }
        let mut next = (s + want * TICK_SECONDS).min(last).max(s);
        let (now, then) = (
            self.car.path.pose_at_distance(s),
            self.car.path.pose_at_distance(next),
        );
        let into = |p: Pose| {
            geom::dist(p.pos, then.pos) < 2.0 * CAR_LENGTH
                && bodies_meet(p, then, BODY_MARGIN)
                && !bodies_meet(p, now, BODY_MARGIN)
        };
        if cars.iter().any(|c| into(c.pose_at_distance(c.s))) || parked.iter().any(|c| into(c.pose))
        {
            next = s;
            limit = Limit::Traffic;
        }
        self.car.prev = s;
        self.car.s = next;
        self.speed = (next - s) / TICK_SECONDS;
        self.limit = if forced.is_some() {
            Limit::LeavingCrossing
        } else {
            limit
        };
        self.car.waiting = if next == s {
            self.car.waiting.saturating_add(1)
        } else {
            0
        };
    }

    /// Meters it can drive before its body meets one standing where it does now, looked for as far
    /// as it could need to stop in.
    fn clear_ahead(&self, cars: &[Car], parked: &[ParkedCar]) -> f32 {
        let (path, s) = (&self.car.path, self.car.s);
        let here = path.pose_at_distance(s);
        let reach = stopping(self.speed + ACCEL * TICK_SECONDS) + 1.0;
        let bodies: Vec<Pose> = cars
            .iter()
            .map(|c| c.pose_at_distance(c.s))
            .chain(parked.iter().map(|c| c.pose))
            .filter(|p| geom::dist(p.pos, here.pos) < reach + 2.0 * CAR_LENGTH)
            .filter(|p| !bodies_meet(*p, here, BODY_MARGIN))
            .collect();
        (1..)
            .map(|k| PLACE * k as f32)
            .take_while(|d| !bodies.is_empty() && *d <= reach + PLACE)
            .find(|d| {
                let there = path.pose_at_distance(s + d);
                bodies.iter().any(|p| bodies_meet(*p, there, BODY_MARGIN))
            })
            .map_or(f32::INFINITY, |d| d - PLACE)
    }

    /// The fastest it may go now to take every bend ahead at that bend's speed.
    fn bend_speed(&self) -> f32 {
        let path = &self.car.path;
        let mut out = TOP_SPEED;
        let mut d = 0.0;
        while d <= stopping(TOP_SPEED) {
            let at = self.car.s + d;
            let (a, b) = (
                path.pose_at_distance(at - 1.0).dir,
                path.pose_at_distance(at + 1.0).dir,
            );
            let turn = geom::dot(a, b).clamp(-1.0, 1.0).acos();
            if turn > 1e-3 {
                let v2 = CORNER_GRIP * 2.0 / turn;
                out = out.min((v2 + 2.0 * BRAKE * d).sqrt());
            }
            d += 0.5;
        }
        out
    }

    fn advance_turn(&mut self) {
        let Some(t) = &mut self.turn else { return };
        if t.s >= t.strokes[t.k].0.length() && t.k + 1 < t.strokes.len() {
            t.k += 1;
            t.s = 0.0;
            self.speed = 0.0;
        }
        let room = t.strokes[t.k].0.length() - t.s;
        let v = (self.speed + ACCEL * TICK_SECONDS)
            .min(TURN_SPEED)
            .min(speed_for(room).max(0.05));
        t.prev = t.s;
        t.s += (v * TICK_SECONDS).min(room);
        self.speed = (t.s - t.prev) / TICK_SECONDS;
        self.limit = Limit::None;
        self.car.waiting = self.car.waiting.saturating_add(1);
    }

    /// The leg the point `at` meters along the path is on.
    fn leg_at(&self, at: f32) -> usize {
        self.legs.partition_point(|l| l.start <= at).max(1) - 1
    }

    /// Replaces the path ahead with the lane along `legs`, whose first `shared` are this car's own,
    /// changing nothing nearer than `lo` meters along it. The old path is kept up to the last point
    /// where the two lanes are one. A lane slants a little toward the corner it leads to all along
    /// the road before it, so where two exits' lanes have parted by less than [`DRIFT`] at `lo` the
    /// car steers across. `false`, changing nothing, when they are farther apart.
    fn relay(&mut self, mut legs: Vec<Leg>, shared: usize, lo: f32, offset: f32) -> bool {
        let old: Vec<f32> = legs.iter().take(shared).map(|l| l.start).collect();
        let lane = lay(&mut legs, offset);
        // The new lane's point beside the path's at `c`: how far off, where, whether it is parallel.
        let beside = |c: f32| {
            let k = old.partition_point(|s| *s <= c).max(1) - 1;
            let guess = legs[k].start + (c - old[k]);
            let at = self.car.path.pose_at_distance(c);
            let (off, p) = lane.project(at.pos, guess - 3.0, guess + 3.0);
            (off, p, geom::dot(lane.pose_at_distance(p).dir, at.dir))
        };
        let mut c = self.car.path.length();
        let mut found = None;
        while c >= lo {
            let (off, p, cos) = beside(c);
            if off < SAME_LANE && cos > SAME_WAY {
                found = Some((c, p, vec![]));
                break;
            }
            c -= 0.5;
        }
        if found.is_none() && lo <= self.car.path.length() {
            let (off, p, cos) = beside(lo);
            if off < DRIFT && cos > 0.99 && p + DRIFT_RUN < lane.length() - END_LIMIT {
                let ends = [
                    self.car.path.pose_at_distance(lo),
                    lane.pose_at_distance(p + DRIFT_RUN),
                ];
                found = Some((lo, p + DRIFT_RUN, geom::hermite_leg(&ends, false)));
            }
        }
        let Some((c, p, join)) = found else {
            return false;
        };
        let shift = c + geom::polyline_length(&join) - p;
        for (k, leg) in legs.iter_mut().enumerate() {
            // A leg already begun keeps its place; one past the splice is where the lane puts it.
            leg.start = match old.get(k) {
                Some(&o) if o <= c => o,
                _ => leg.start + shift,
            };
        }
        self.splice(legs, c, &join, &lane, p);
        true
    }

    /// Cuts the path [`BACK`] behind the car and at `c`, and goes on through `middle` and along
    /// `lane` from `p`. The legs' starts are given in the old path's meters.
    fn splice(&mut self, mut legs: Vec<Leg>, c: f32, middle: &[Vec2], lane: &LanePath, p: f32) {
        // Whole places, so those ahead stay where they are ([`Track`]).
        let from = ((self.car.s - BACK).max(0.0) / PLACE).floor() * PLACE;
        let mut points = self.car.path.slice(from, c);
        points.extend(middle.iter().skip(1));
        // Lanes up to [`SAME_LANE`] apart are joined over a meter, not a step that would kink.
        let on = if middle.is_empty() { p + 1.0 } else { p };
        points.extend(
            lane.slice(on.min(lane.length()), lane.length())
                .into_iter()
                .skip(usize::from(!middle.is_empty())),
        );
        self.car.path = LanePath::new(&points, 0.0);
        self.car.s -= from;
        self.car.prev -= from;
        for leg in &mut legs {
            leg.start -= from;
        }
        let behind = legs
            .iter()
            .skip(1)
            .take_while(|l| l.start < self.car.s - BACK)
            .count();
        legs.drain(..behind);
        self.car.links = legs.iter().map(|l| l.link).collect();
        self.legs = legs;
    }

    /// Finds the tunnels and crossings on the path again.
    fn survey(&mut self, rails: Over<'_>) {
        let end = |k: usize| {
            self.legs
                .get(k + 1)
                .map_or(self.car.path.length(), |l| l.start)
        };
        self.car.hidden = (0..self.legs.len())
            .filter(|&k| self.legs[k].hidden)
            .map(|k| (self.legs[k].start, end(k)))
            .collect();
        let mut decks = vec![];
        for (k, leg) in self.legs.iter().enumerate().filter(|(_, l)| !l.hidden) {
            for (cell, band) in rails.rails.decks().filter(|d| d.0 == leg.link.cell) {
                let (off, at) = self.car.path.project(band.pos, leg.start, end(k));
                if off > 3.0 {
                    continue;
                }
                let steps = -100..=100;
                let mut fouls = steps
                    .map(|i| at + 0.1 * i as f32)
                    .filter(|d| Railway::fouls(band, self.car.path.pose_at_distance(*d)));
                let first = fouls.next().unwrap_or(at);
                let last = fouls.next_back().unwrap_or(first);
                let foul = (first - 0.1, last + 0.1);
                decks.push(Deck {
                    cell,
                    zebra: false,
                    stop: (at - CAR_CROSSING_STOP).min(foul.0),
                    foul,
                    exit: (at + CAR_CROSSING_STOP).max(foul.1),
                });
            }
            if let Some(z) = rails.zebras.get(leg.link.cell) {
                let (off, at) = self.car.path.project(z.at().pos, leg.start, end(k));
                if off <= 3.0 {
                    let (stop, exit) = (at - CAR_ZEBRA_STOP, at + CAR_ZEBRA_STOP);
                    decks.push(Deck {
                        cell: leg.link.cell,
                        zebra: true,
                        stop,
                        foul: (stop, exit),
                        exit,
                    });
                }
            }
        }
        decks.sort_by(|a, b| a.stop.total_cmp(&b.stop));
        self.decks = decks;
    }

    /// Puts the car on the lane nearest to it that goes its way, steering onto it when it is not on
    /// it already. `Err` when none is close enough.
    fn seat(&mut self, net: &Network, rails: Over<'_>, offset: f32) -> Result<(), PlayerLost> {
        let here = self.car.path.pose_at_distance(self.car.s);
        let mut best: Option<(f32, Leg)> = None;
        for (id, _) in net.links().filter(|(id, _)| !is_drive(net, *id)) {
            for forward in [true, false] {
                let Some(leg) = Leg::new(net, id, forward) else {
                    continue;
                };
                let lane = LanePath::new(&leg.points, offset);
                let (off, at) = lane.project(here.pos, 0.0, lane.length());
                if off <= RESEAT
                    && geom::dot(lane.pose_at_distance(at).dir, here.dir) > 0.8
                    && best.as_ref().is_none_or(|b| off < b.0 - 1e-3)
                {
                    best = Some((off, leg));
                }
            }
        }
        let (_, leg) = best.ok_or(PlayerLost::RoadGone)?;
        let mut legs = vec![];
        legs.extend(way_before(net, &leg));
        legs.push(leg);
        let own = legs.len() - 1;
        let ahead = legs.iter().map(Leg::length).sum::<f32>() + PLAN_AHEAD;
        extend(net, &mut legs, ahead);
        let lane = lay(&mut legs, offset);
        let from = legs[own].start - 3.0;
        let until = legs.get(own + 1).map_or(lane.length(), |l| l.start + 3.0);
        let (_, at) = lane.project(here.pos, from, until);
        let rebase = |legs: &mut Vec<Leg>, by: f32| legs.iter_mut().for_each(|l| l.start += by);
        let mut c = (self.car.s + claim(stopping(self.speed))).min(self.car.path.length());
        while c >= self.car.s {
            let old = self.car.path.pose_at_distance(c);
            let guess = at + c - self.car.s;
            let (off, p) = lane.project(old.pos, guess - 1.0, guess + 1.0);
            if off < SAME_LANE && geom::dot(lane.pose_at_distance(p).dir, old.dir) > SAME_WAY {
                rebase(&mut legs, c - p);
                self.splice(legs, c, &[], &lane, p);
                self.survey(rails);
                return Ok(());
            }
            c -= 0.5;
        }
        let s = self.car.s;
        for reach in [2.0, 3.0, 6.0, 8.0, 10.0] {
            if at + reach > lane.length() - END_LIMIT {
                break;
            }
            let on = lane.pose_at_distance(at + reach);
            let join = geom::hermite_leg(&[here, on], false);
            if LanePath::new(&join, 0.0).max_turn_deg(1.0) > 30.0 {
                continue;
            }
            rebase(&mut legs, s + geom::polyline_length(&join) - (at + reach));
            self.splice(legs, s, &join, &lane, at + reach);
            self.survey(rails);
            return Ok(());
        }
        Err(PlayerLost::RoadGone)
    }

    /// Checks the car against a road graph that changed: it stays on its path where the road still
    /// runs, takes another way on where only the road ahead went, and is lost where the road under
    /// any part of it did.
    fn revalidate(
        &mut self,
        net: &Network,
        rails: Over<'_>,
        offset: f32,
    ) -> Result<(), PlayerLost> {
        let gone = if self.in_tunnel() {
            PlayerLost::TunnelGone
        } else {
            PlayerLost::RoadGone
        };
        if let Some(t) = &self.turn {
            let still = t
                .sweep
                .iter()
                .all(|p| corners(*p).iter().all(|c| off_road(net, *c) <= TURN_REACH))
                && !rails
                    .rails
                    .decks()
                    .any(|(_, band)| t.sweep.iter().any(|q| Railway::fouls(band, *q)));
            return if still { Ok(()) } else { Err(gone) };
        }
        let s = self.car.s;
        let half = 0.5 * CAR_LENGTH;
        let on = [s - half, s, s + half]
            .iter()
            .all(|d| off_road(net, self.car.path.pose_at_distance(*d).pos) <= ON_ROAD);
        if !on {
            return Err(gone);
        }
        let here = self.leg_at(s);
        let standing = self.legs[here..]
            .iter()
            .take_while(|l| l.stands(net))
            .count();
        // The next leg must still follow from this one: a new tile can cut two that both stand.
        let mut keep = usize::from(standing > 0);
        while keep < standing {
            let (a, b) = (&self.legs[here + keep - 1], &self.legs[here + keep]);
            let follows = ways_on(net, a).iter().any(|w| w.2.link == b.link);
            if !follows {
                break;
            }
            keep += 1;
        }
        if keep > 0 {
            let mut legs = self.legs[..here + keep].to_vec();
            let shared = legs.len();
            let behind: f32 = s - self.legs[0].start;
            extend(net, &mut legs, behind + PLAN_AHEAD);
            if self.relay(legs, shared, s, offset) {
                self.survey(rails);
                return Ok(());
            }
        }
        self.seat(net, rails, offset).map_err(|_| gone)
    }

    /// Applies the player's choice at the next open junction and keeps the path long enough.
    fn steer(&mut self, net: &Network, rails: Over<'_>, offset: f32) {
        let s = self.car.s;
        let press = self.input.exit.take().filter(|_| self.leaving.is_none());
        if let Some(exit) = press
            && let Some((k, _)) = self
                .nodes_ahead(net)
                .into_iter()
                .find(|(_, j)| !j.locked)
                .filter(|(_, j)| j.chosen != exit && j.exits.contains(&exit))
        {
            let mut legs = self.legs[..=k].to_vec();
            let way = ways_on(net, &legs[k]).into_iter().find(|w| w.0 == exit);
            if let Some((_, _, next)) = way {
                legs.push(next);
                let behind = s - self.legs[0].start;
                extend(net, &mut legs, behind + PLAN_AHEAD);
                if self.relay(legs, k + 1, s + self.car.claim, offset) {
                    self.survey(rails);
                }
            }
        }
        let s = self.car.s;
        if self.car.path.length() - s < PLAN_AHEAD {
            let mut legs = self.legs.clone();
            let shared = legs.len();
            let behind = s - legs[0].start;
            extend(net, &mut legs, behind + PLAN_AHEAD + geom::APOTHEM);
            if legs.len() > shared && self.relay(legs, shared, s, offset) {
                self.survey(rails);
            }
        }
        self.ends = self.legs.last().is_none_or(|l| ways_on(net, l).is_empty());
        self.junctions = self.nodes_ahead(net).into_iter().map(|n| n.1).collect();
    }

    /// The junctions on the path ahead, each with the index of the leg that runs up to it.
    fn nodes_ahead(&self, net: &Network) -> Vec<(usize, JunctionAhead)> {
        let s = self.car.s;
        (0..self.legs.len().saturating_sub(1))
            .filter(|&k| self.legs[k + 1].start > s)
            .filter_map(|k| {
                let ways = ways_on(net, &self.legs[k]);
                let next = self.legs[k + 1].link;
                let chosen = ways.iter().find(|w| w.2.link == next)?.0;
                let at = self.legs[k + 1].start;
                (ways.len() > 1).then(|| {
                    let ahead = JunctionAhead {
                        distance: at - s,
                        exits: ways.iter().map(|w| w.0).collect(),
                        chosen,
                        locked: at - PARTING < s + self.car.claim,
                    };
                    (k, ahead)
                })
            })
            .collect()
    }

    /// Sets what the traffic rules are told of it this tick.
    fn declare(&mut self) {
        let mut stop = stopping((self.speed + ACCEL * TICK_SECONDS).min(TOP_SPEED));
        if self.speed <= 0.0 && !self.driven_on() {
            self.car.stopping = 0.0;
            self.car.claim = 0.5 * CAR_LENGTH;
            return;
        }
        self.car.claim = claim(stop);
        let s = self.car.s;
        if let Some(d) = self
            .decks
            .iter()
            .find(|d| !d.zebra && s + stop > d.stop && s < d.exit)
        {
            // It may have to drive on to the far side whatever is there, so others leave it that.
            stop = stop.max(d.exit - s);
            self.car.claim = claim(stop);
        }
        self.car.stopping = stop;
    }
}

/// The leg a car most likely came by to be on `leg`: the straightest way into its start.
fn way_before(net: &Network, leg: &Leg) -> Option<Leg> {
    default_way(&ways_on(net, &leg.reversed())).map(|w| w.2.reversed())
}

impl Simulation {
    /// The player's car, if there is one.
    pub fn player(&self) -> Option<&PlayerCar> {
        self.player.as_ref()
    }

    /// Why the last player's car went and where it stood, until another is spawned.
    pub fn player_lost(&self) -> Option<(PlayerLost, Pose)> {
        self.player_lost
    }

    /// Where [`Simulation::spawn_player`] would put a car, or why it would not.
    pub fn player_place(
        &self,
        at: Vec2,
        reach: f32,
        heading: Option<Vec2>,
    ) -> Result<Pose, SpawnRefusal> {
        self.place_player(at, reach, heading)
            .map(|p| p.pose_at(1.0))
    }

    /// Puts a car for the player at rest on the open road lane point nearest to `at`, which is at
    /// most `reach` meters away; near a road's end the car stands back from it, up to
    /// [`END_STOP`] farther. With a `heading`, a lane going that way (within a right angle) is taken
    /// before a nearer one that does not. Changes nothing when it is refused.
    pub fn spawn_player(
        &mut self,
        at: Vec2,
        reach: f32,
        heading: Option<Vec2>,
    ) -> Result<(), SpawnRefusal> {
        let mut player = self.place_player(at, reach, heading)?;
        player.steer(
            &self.roads,
            Over::new(&self.rails, &self.zebras),
            self.config.lane_offset,
        );
        self.player = Some(player);
        self.player_lost = None;
        Ok(())
    }

    fn place_player(
        &self,
        at: Vec2,
        reach: f32,
        heading: Option<Vec2>,
    ) -> Result<PlayerCar, SpawnRefusal> {
        if self.player.is_some() {
            return Err(SpawnRefusal::AlreadyDriving);
        }
        let (net, offset) = (&self.roads, self.config.lane_offset);
        // (against the heading, distance, leg, meters along its lane)
        let mut best: Option<(bool, f32, Leg, f32)> = None;
        for (id, link) in net.links() {
            if link.hidden() || is_drive(net, id) {
                continue;
            }
            for forward in [true, false] {
                let Some(leg) = Leg::new(net, id, forward) else {
                    continue;
                };
                let lane = LanePath::new(&leg.points, offset);
                let (off, s) = lane.project(at, 0.0, lane.length());
                let against =
                    heading.is_some_and(|h| geom::dot(lane.pose_at_distance(s).dir, h) < 0.0);
                if off <= reach
                    && best
                        .as_ref()
                        .is_none_or(|b| (against, off) < (b.0, b.1 - 1e-3) || !against && b.0)
                {
                    best = Some((against, off, leg, s));
                }
            }
        }
        let (_, _, leg, _) = best.ok_or(SpawnRefusal::NoRoad)?;
        let mut legs = vec![];
        legs.extend(way_before(net, &leg));
        legs.push(leg);
        let own = legs.len() - 1;
        let length = legs.iter().map(Leg::length).sum::<f32>() + PLAN_AHEAD;
        extend(net, &mut legs, length);
        let lane = lay(&mut legs, offset);
        let until = legs.get(own + 1).map_or(lane.length(), |l| l.start);
        let (_, s) = lane.project(at, legs[own].start, until);
        if lane.length() < 2.0 * END_STOP {
            return Err(SpawnRefusal::NoRoad);
        }
        let s = s.clamp(END_STOP, lane.length() - END_STOP);
        let nowhere = SpotRef {
            cell: Axial::new(i32::MIN, i32::MIN),
            index: usize::MAX,
        };
        let mut player = PlayerCar {
            car: Car {
                id: PLAYER_CAR,
                home: Home {
                    cell: nowhere.cell,
                    house: u16::MAX,
                },
                from: nowhere,
                to: nowhere,
                origin: NodeId(u32::MAX),
                destination: NodeId(u32::MAX),
                links: legs.iter().map(|l| l.link).collect(),
                path: lane,
                reverse: 0.0,
                lanes: (0.0, f32::INFINITY),
                prev: s,
                s,
                crossings: vec![],
                zebras: vec![],
                waiting: 0,
                drives: (0.0, f32::INFINITY),
                hidden: vec![],
                claim: 0.5 * CAR_LENGTH,
                stopping: 0.0,
                stranded: false,
                pushing: false,
                disturbed: false,
            },
            legs,
            decks: vec![],
            junctions: vec![],
            ends: false,
            speed: 0.0,
            input: DriveInput::default(),
            limit: Limit::None,
            turn: None,
            in_the_way: false,
            edging: false,
            version: net.version(),
            leaving: None,
        };
        player.survey(Over::new(&self.rails, &self.zebras));
        let pose = player.pose_at(1.0);
        if geom::dist(pose.pos, at) > reach + END_STOP {
            return Err(SpawnRefusal::NoRoad);
        }
        let half = 0.5 * CAR_LENGTH;
        if player
            .decks
            .iter()
            .any(|d| s > d.stop - half && s < d.exit + CAR_QUEUE_SPACING)
        {
            return Err(SpawnRefusal::Crossing);
        }
        if self.in_forecourt(pose) {
            return Err(SpawnRefusal::Forecourt);
        }
        let taken = |c: &Car| {
            (0..)
                .map(|k| 0.5 * k as f32)
                .take_while(|d| *d <= SPAWN_CLEAR && (c.s > 0.0 || *d <= 0.0))
                .any(|d| bodies_meet(pose, c.pose_at_distance(c.s + d), CAR_QUEUE_GAP))
        };
        if self.cars.iter().any(taken)
            || self
                .parked
                .iter()
                .any(|c| bodies_meet(pose, c.pose, CAR_QUEUE_GAP))
        {
            return Err(SpawnRefusal::Occupied);
        }
        Ok(player)
    }

    /// Whether a car body at `p` would stand where cars turn in or out of a parking tile, or in a
    /// pull-out or turn-in under way.
    fn in_forecourt(&self, p: Pose) -> bool {
        let drives = self.clusters.values().flat_map(|c| &c.spots).any(|s| {
            [&s.enter, &s.back, &s.back_alt, &s.leave]
                .into_iter()
                .any(|poses| meets_any(p, poses))
        });
        drives
            || self
                .cars
                .iter()
                .filter_map(manoeuvre)
                .any(|m| meets_any(p, &m.sweep))
    }

    /// Sets what the player asks of the car, until the next call. Does nothing without one.
    pub fn drive(&mut self, input: DriveInput) {
        if let Some(p) = &mut self.player {
            // Frames come faster than ticks: a press stays until a tick has used it.
            let exit = input.exit.or(p.input.exit);
            p.input = DriveInput { exit, ..input };
        }
    }

    /// Starts a three-point turn onto the other lane where the car stands: forward first where the
    /// road runs on, else backing first, so it works at a road's end. It takes about seven seconds.
    /// Every other car keeps out of its whole sweep from now until it ends, and it starts only when
    /// none is in it, so it is never blocked half way.
    pub fn turn_round(&mut self) -> Result<(), TurnRefusal> {
        let Some(p) = &mut self.player else {
            return Err(TurnRefusal::NoCar);
        };
        if p.leaving.is_some() {
            return Err(TurnRefusal::NoCar);
        }
        if p.speed > 0.0 || p.turn.is_some() {
            return Err(TurnRefusal::Moving);
        }
        let at = p.pose_at(1.0);
        let bodies: Vec<Pose> = self
            .cars
            .iter()
            .map(|c| c.pose_at_distance(c.s))
            .chain(self.parked.iter().map(|c| c.pose))
            .collect();
        let mut why = TurnRefusal::NoRoom;
        for ahead in [true, false] {
            let turn = Turn::new(at, self.config.lane_offset, ahead);
            let fits = |p: &Pose| {
                corners(*p)
                    .iter()
                    .all(|c| off_road(&self.roads, *c) <= TURN_REACH)
            };
            if !turn.sweep.iter().all(fits) {
                continue;
            }
            // The far lane must be where the turn ends.
            let end = turn.sweep[turn.sweep.len() - 1];
            let lands = self.roads.links().any(|(id, _)| {
                !is_drive(&self.roads, id)
                    && [true, false].into_iter().any(|forward| {
                        Leg::new(&self.roads, id, forward).is_some_and(|leg| {
                            let lane = LanePath::new(&leg.points, self.config.lane_offset);
                            let (off, s) = lane.project(end.pos, 0.0, lane.length());
                            off < 0.1 && geom::dot(lane.pose_at_distance(s).dir, end.dir) > 0.99
                        })
                    })
            });
            if !lands {
                continue;
            }
            let over = Over::new(&self.rails, &self.zebras);
            if turn.sweep.iter().any(|q| over.fouls(*q)) {
                why = TurnRefusal::Crossing;
                continue;
            }
            // Rehearsed to its end, so a turn that starts is never left without a lane to take.
            let mut after = p.clone();
            after.turn = Some(Turn {
                k: turn.strokes.len() - 1,
                s: turn.strokes[turn.strokes.len() - 1].0.length(),
                ..turn.clone()
            });
            if after
                .finish_turn(
                    &self.roads,
                    Over::new(&self.rails, &self.zebras),
                    self.config.lane_offset,
                )
                .is_err()
            {
                continue;
            }
            let hit = |b: &Pose| turn.sweep.iter().any(|q| bodies_meet(*b, *q, TURN_MARGIN));
            if bodies.iter().any(hit) {
                why = TurnRefusal::Blocked;
                continue;
            }
            p.car.prev = p.car.s;
            p.turn = Some(turn);
            return Ok(());
        }
        Err(why)
    }

    /// Gives the car up: it brakes, fades out over `fade_ticks` ([`Simulation::fade`] of
    /// [`PLAYER_CAR`]; [`super::CAR_FADE_TICKS`], or 0 under reduced motion) and is gone after them.
    /// Until then other cars still keep off it. [`PlayerCar::beside`] is where its driver stands.
    pub fn leave(&mut self, fade_ticks: u64) {
        if fade_ticks == 0 {
            if let Some(p) = self.player.take() {
                self.lose(PlayerLost::Left, p.pose_at(1.0));
            }
        } else if let Some(p) = &mut self.player {
            p.leaving
                .get_or_insert((self.ticks, self.ticks + fade_ticks));
        }
    }

    /// Records why the car went and lets the queue behind it claim its road again.
    fn lose(&mut self, why: PlayerLost, at: Pose) {
        self.player_lost = Some((why, at));
        for c in &mut self.cars {
            c.claim = LOOK_AHEAD;
        }
    }

    /// Takes the player's car for this tick, its path checked against the roads as they are now and
    /// its claims declared. `None` when there is none, or it is gone.
    pub(super) fn ready_player(&mut self) -> Option<PlayerCar> {
        let mut p = self.player.take()?;
        let at = p.pose_at(1.0);
        if p.leaving.is_some_and(|(_, end)| end < self.ticks) {
            self.lose(PlayerLost::Left, at);
            return None;
        }
        let SimConfig {
            lane_offset: offset,
            ..
        } = self.config;
        let version = self.roads.version();
        let mut fate = Ok(());
        if p.version != version {
            p.version = version;
            fate = p.revalidate(&self.roads, Over::new(&self.rails, &self.zebras), offset);
        }
        if fate.is_ok() && p.turn.as_ref().is_some_and(Turn::done) {
            fate = p.finish_turn(&self.roads, Over::new(&self.rails, &self.zebras), offset);
        }
        if let Err(why) = fate {
            self.lose(why, at);
            return None;
        }
        if p.turn.is_none() {
            p.steer(&self.roads, Over::new(&self.rails, &self.zebras), offset);
        }
        p.declare();
        p.find_queue(&mut self.cars);
        Some(p)
    }

    /// Puts the player's car back after its tick, unless a train has reached it.
    pub(super) fn settle_player(&mut self, player: Option<PlayerCar>, in_the_way: bool) {
        let Some(mut p) = player else { return };
        p.in_the_way = in_the_way;
        let at = p.pose_at(1.0);
        // A new train stands where it is for the whole tick, the car may only have left there.
        if self.rails.hits_train(at) || self.rails.hits_train(p.pose_at(0.0)) {
            self.lose(PlayerLost::Train, at);
        } else {
            // As the next tick will see them when it applies a press.
            p.junctions = p
                .nodes_ahead(&self.roads)
                .into_iter()
                .map(|n| n.1)
                .collect();
            self.player = Some(p);
        }
    }
}

impl PlayerCar {
    /// Takes the lane going back, once a three-point turn has reached it.
    fn finish_turn(
        &mut self,
        net: &Network,
        rails: Over<'_>,
        offset: f32,
    ) -> Result<(), PlayerLost> {
        let Some(t) = self.turn.take() else {
            return Ok(());
        };
        let end = t.pose(t.k, t.s);
        // A straight run up to where it stands, for the rules that look behind a car's centre.
        let tail = geom::sub(end.pos, geom::scale(end.dir, CAR_LENGTH));
        self.car.path = LanePath::new(&[tail, end.pos], 0.0);
        self.car.s = self.car.path.length();
        self.car.prev = self.car.s;
        self.legs.clear();
        self.speed = 0.0;
        self.car.waiting = 0;
        self.seat(net, rails, offset)
    }
}
