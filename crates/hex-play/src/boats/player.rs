//! The boat the player steers (PRD P8, `docs/superpowers/specs/2026-12-28-steer-boats-design.md`),
//! with no Bevy systems: where its hull fits, how it moves and where one is got and left.
//!
//! - **Free.** Unlike the others it follows no route: it runs along its bow and turns, also at
//!   rest. [`Waters::trouble`] says how far a hull lies where it cannot: over water shallower than
//!   its draft, on a bank, a stage, the harbour's works, a rock or another boat, under a bridge, at
//!   a waterfall or over the map's edge. A step is taken only where there is none, or less than
//!   before, so a boat that something was put on top of can still leave.
//! - **Along the shore.** A step ahead that is barred is tried again turned off the bow, up to
//!   [`SLIDE_MAX`], so a boat slides along what it meets, its bow easing round. A turn that would
//!   swing the stern into something is tried with a small push away from it.
//! - **The ship** answers her helm slowly: her rudder and engine follow it, and she needs way on to
//!   turn. She lies off the beach nearest the world's middle ([`ship_berth`]) and is never brought.
//! - **Its own state.** It is no part of the [`BoatPlan`], which is made anew when the water
//!   changes. A boat taken from the plan is named by [`PlayerBoat::taken`]: the plan neither moves
//!   nor draws it meanwhile.
use bevy::math::{Vec2, Vec3, Vec3Swizzles};

use super::plan::{
    Boat, BoatCue, BoatKind, BoatPlan, PlayerHull, TICK_SECONDS, TRAIL_SECONDS, leeward,
};
use crate::{
    boids::plan::cell_at,
    harbor::{self, HarborWorks},
    walk::WalkGround,
    water::{
        WaterField,
        tiles::{PLUNGE_R, WaterKind, edge_dir, pool_centre},
    },
};
use hex_core::HEX_RADIUS;

/// The id the player's boat is drawn and heard by: past any plan's, short of the landing stages',
/// and exact as a JavaScript number.
pub const PLAYER_BOAT: u64 = 1 << 40;
/// The id of the ship at anchor ([`BoatPlan::ship`]).
pub const SHIP: u64 = 1 << 41;

/// How a kind of boat handles.
pub struct Handling {
    /// Speeds (m/s) ahead and astern, and how fast they are reached and lost (m/s²).
    pub ahead: f32,
    pub astern: f32,
    pub gain: f32,
    pub drag: f32,
    /// Turning (rad/s) and how fast it is reached (rad/s²).
    pub turn: f32,
    pub turn_gain: f32,
    /// Water (m) it needs under its waterline.
    pub draft: f32,
    /// Metres per oar stroke: longer than the other rowers' as it is faster.
    pub stroke_m: f32,
    /// The share of `turn` it has at rest, and the speed (m/s) at which it has all of it.
    pub turn_at_rest: f32,
    pub steerage: f32,
}

/// Faster than the boats on their routes (1.1 and 2.4 m/s), under or near a 5 m/s walk.
pub fn handling(kind: BoatKind) -> Handling {
    match kind {
        BoatKind::Rowing => Handling {
            ahead: 2.6,
            astern: 1.2,
            gain: 1.3,
            drag: 0.9,
            turn: 0.9,
            turn_gain: 2.4,
            draft: 0.15,
            stroke_m: 4.0,
            turn_at_rest: 1.0,
            steerage: 0.0,
        },
        BoatKind::Sailing => Handling {
            ahead: 4.8,
            astern: 1.4,
            gain: 1.2,
            drag: 0.8,
            turn: 0.7,
            turn_gain: 1.6,
            draft: 0.32,
            stroke_m: 4.0,
            turn_at_rest: 1.0,
            steerage: 0.0,
        },
        // Ten seconds to full speed and fifteen to lose it. Her tightest circle is 7 m in radius,
        // at steerage way.
        BoatKind::Ship => Handling {
            ahead: 5.4,
            astern: 1.8,
            gain: 0.55,
            drag: 0.36,
            turn: 0.36,
            turn_gain: 0.3,
            draft: 1.52,
            stroke_m: 4.0,
            turn_at_rest: 0.2,
            steerage: 2.5,
        },
    }
}

/// The player's eye aboard, in the boat's frame (x to the bow, y over the waterline, z to
/// starboard), for a boom on `boom` (+1 starboard, -1 port): the rower's stern seat, and beside the
/// tiller on the windward side, where the mainsail hides least of the way ahead.
pub fn seat(kind: BoatKind, boom: f32) -> Vec3 {
    match kind {
        BoatKind::Rowing => Vec3::new(-1.15, 1.35, 0.0),
        BoatKind::Sailing => Vec3::new(-1.75, 1.25, -0.55 * boom),
        // Its `anchor-prop-0`, behind the wheel.
        BoatKind::Ship => Vec3::new(-0.85, 2.95, 0.0),
    }
}

/// Seconds the ship's rudder takes from amidships to hard over, and her engine from stopped to full.
const RUDDER_SECONDS: f32 = 1.6;
const ENGINE_SECONDS: f32 = 2.5;
/// Turns of her screw a second at full speed.
const SCREW_TURNS: f32 = 2.2;
/// How far off the bow (rad) a barred boat slides.
const SLIDE_MAX: f32 = 1.0;
const SLIDES: usize = 5;
/// The push (m) a turn in a tight place may take in one tick.
const TURN_PUSH: f32 = 0.08;
/// Room (m) kept between a hull's outline and a bridge's stone: the stems reach a little past the
/// outline.
const ARCH_GAP: f32 = 0.35;
/// How far (m) from its hull the walker reaches a boat and is put ashore from it, and how far (m)
/// from the walker one is brought to the bank.
pub const REACH: f32 = 3.0;
pub const BRING_REACH: f32 = 7.0;
/// [`REACH`] of the ship: she draws too much to come nearer than this to dry sand, so her crew's
/// boat is taken for granted.
pub const SHIP_REACH: f32 = 11.0;

fn reach(kind: BoatKind) -> f32 {
    if kind == BoatKind::Ship {
        SHIP_REACH
    } else {
        REACH
    }
}
/// Lowest and highest (m) feet that reach a boat may be over its waterline: wading, and on a quay
/// or a bank's top.
const FEET: (f32, f32) = (-0.7, 2.2);

/// What stops the boat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Shore,
    Bridge,
    Waterfall,
    Edge,
    Boat,
}

impl Stop {
    pub fn name(self) -> &'static str {
        match self {
            Stop::Shore => "shore",
            Stop::Bridge => "bridge",
            Stop::Waterfall => "waterfall",
            Stop::Edge => "edge",
            Stop::Boat => "boat",
        }
    }
}

/// Half extents of the hull (m): the bow (the sailing boat's with its bowsprit), the stern and the
/// beam.
fn extents(kind: BoatKind) -> (f32, f32, f32) {
    match kind {
        BoatKind::Rowing => (1.8, 1.8, 0.7),
        BoatKind::Sailing => (3.1, 2.55, 0.95),
        BoatKind::Ship => (8.1, 8.1, 2.34),
    }
}

/// The ship's rail from bow to stern, (x, half breadth) in m
/// (`docs/checkpoints/ship_drifter/handback/hull.json` `railHalf`, its first row the stem at the
/// waterline, which stands out past the rail): it steers by this against other hulls, rocks and works.
const SHIP_RAIL: [(f32, f32); 17] = [
    (8.100, 0.070),
    (7.170, 0.524),
    (6.120, 1.041),
    (5.210, 1.408),
    (4.110, 1.765),
    (2.910, 2.048),
    (1.500, 2.250),
    (0.000, 2.335),
    (-1.600, 2.337),
    (-3.200, 2.305),
    (-4.600, 2.201),
    (-5.810, 1.979),
    (-6.720, 1.655),
    (-7.300, 1.306),
    (-7.780, 0.800),
    (-7.980, 0.399),
    (-8.100, 0.018),
];
/// Her waterline (`waterlineHalf`): it must float.
const SHIP_WATERLINE: [(f32, f32); 7] = [
    (8.090, 0.065),
    (4.100, 1.401),
    (1.500, 2.076),
    (-1.600, 2.168),
    (-4.245, 1.999),
    (-5.725, 1.514),
    (-6.765, 0.199),
];

/// A hull's outline in world XZ, `gap` metres wider all round, convex.
pub fn hull(kind: BoatKind, p: Vec2, h: Vec2, gap: f32) -> Vec<Vec2> {
    if kind == BoatKind::Ship {
        let at = |(x, z): (f32, f32), side: f32| {
            p + h * (x + gap * x / 8.1) + h.perp() * side * (z + gap)
        };
        let port = SHIP_RAIL.iter().rev().map(|r| at(*r, -1.0));
        return SHIP_RAIL.iter().map(|r| at(*r, 1.0)).chain(port).collect();
    }
    let (bow, stern, beam) = extents(kind);
    let (bow, stern, beam) = (bow + gap, stern + gap, beam + gap);
    let side = h.perp();
    [
        (bow, 0.15),
        (bow * 0.4, 1.0),
        (-stern * 0.5, 1.0),
        (-stern, 0.65),
        (-stern, -0.65),
        (-stern * 0.5, -1.0),
        (bow * 0.4, -1.0),
        (bow, -0.15),
    ]
    .map(|(x, z)| p + h * x + side * z * beam)
    .to_vec()
}

/// Where a hull must float: its waterline's ends, quarters and beams, in the boat's frame.
fn soundings(kind: BoatKind) -> Vec<Vec2> {
    let (l, b) = match kind {
        BoatKind::Rowing => (1.6, 0.45),
        BoatKind::Sailing => (2.3, 0.6),
        BoatKind::Ship => {
            return SHIP_WATERLINE
                .iter()
                .flat_map(|(x, z)| [Vec2::new(*x, *z), Vec2::new(*x, -z)])
                .collect();
        }
    };
    [
        (l, 0.0),
        (l * 0.55, b * 0.7),
        (l * 0.55, -b * 0.7),
        (0.0, b),
        (0.0, -b),
        (-l * 0.8, b * 0.7),
        (-l * 0.8, -b * 0.7),
        (-l, 0.0),
    ]
    .map(Vec2::from)
    .to_vec()
}

/// How far (m) two convex outlines overlap: the least push that parts them, 0 when apart.
pub fn overlap(a: &[Vec2], b: &[Vec2]) -> f32 {
    let mut least = f32::MAX;
    for poly in [a, b] {
        for i in 0..poly.len() {
            let n = (poly[(i + 1) % poly.len()] - poly[i])
                .perp()
                .normalize_or_zero();
            if n == Vec2::ZERO {
                continue;
            }
            let span = |q: &[Vec2]| {
                q.iter()
                    .map(|p| p.dot(n))
                    .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)))
            };
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            least = least.min(a1.min(b1) - a0.max(b0));
            if least <= 0.0 {
                return 0.0;
            }
        }
    }
    if least == f32::MAX { 0.0 } else { least }
}

/// How far (m) `p` is from a convex outline; 0 inside it.
fn distance(poly: &[Vec2], p: Vec2) -> f32 {
    let n = poly.len();
    let turns: Vec<f32> = (0..n)
        .map(|i| (poly[(i + 1) % n] - poly[i]).perp_dot(p - poly[i]))
        .collect();
    if turns.iter().all(|t| *t >= 0.0) || turns.iter().all(|t| *t <= 0.0) {
        return 0.0;
    }
    (0..n)
        .map(|i| {
            let (a, ab) = (poly[i], poly[(i + 1) % n] - poly[i]);
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
            p.distance(a + ab * t)
        })
        .fold(f32::MAX, f32::min)
}

/// The water a hull is tried in.
#[derive(Clone, Copy)]
pub struct Waters<'a> {
    pub plan: &'a BoatPlan,
    pub ground: Option<&'a WalkGround>,
    /// The plan boat the player's was: not in its way.
    pub taken: Option<u64>,
}

impl Waters<'_> {
    /// The tile's waterline (m) and the depth of still water at `p`: `None` where no boat goes
    /// (dry land, a tile's own pools, off the map).
    fn water(&self, p: Vec2) -> Option<(f32, f32)> {
        let w = self.plan.cells.get(&cell_at(p))?;
        if !floats(&w.kind) {
            return None;
        }
        let f = w.field();
        Some((f.level(), f.water(p.x, p.y).depth))
    }

    /// How far a hull at `p` heading `h` lies where it cannot, and what bars it most; 0 where it
    /// floats free.
    pub fn trouble(&self, kind: BoatKind, p: Vec2, h: Vec2) -> (f32, Option<Stop>) {
        let mut sum = 0.0;
        let mut worst = (0.0, None);
        let mut add = |v: f32, why: Stop| {
            sum += v;
            if v > worst.0 {
                worst = (v, Some(why));
            }
        };
        let draft = handling(kind).draft;
        let level = self.water(p).map(|w| w.0);
        let poly = hull(kind, p, h, 0.0);
        for at in soundings(kind) {
            let q = p + h * at.x + h.perp() * at.y;
            match self.water(q) {
                Some((l, _)) if level.is_some_and(|m| m != l) => add(1.0, Stop::Waterfall),
                Some((_, depth)) => add((draft - depth).max(0.0), Stop::Shore),
                None if self.ground.is_some_and(|g| g.tile_at(q).is_some())
                    || self.plan.cells.contains_key(&cell_at(q)) =>
                {
                    add(1.0, Stop::Shore)
                }
                None => add(1.0, Stop::Edge),
            }
        }
        // Masts, bowsprits and seated heads are all over the hull, and none passes the arch: it
        // stops short of the stone, on either side.
        let here = cell_at(p);
        for c in std::iter::once(here).chain((0..6).map(|e| here.neighbor(e))) {
            if let Some(arch) = self.plan.bridges.get(&c) {
                let clear = hull(kind, p, h, ARCH_GAP);
                add(overlap(&clear, &arch.outline()), Stop::Bridge);
            }
            let Some(w) = self.plan.cells.get(&c) else {
                continue;
            };
            let centre = Vec2::from(c.to_world(HEX_RADIUS));
            for f in &w.falls {
                let out = edge_dir(f.edge);
                let seam = centre + out * HEX_RADIUS * 0.866_025_4;
                // Above it the lip, below it the pool's foam.
                let (at, r) = if f.upper {
                    (seam, 2.0)
                } else {
                    (pool_centre(seam, -out, f.drop), PLUNGE_R)
                };
                let d = if f.upper {
                    let on_top = level == Some(w.field().level());
                    let reach = poly
                        .iter()
                        .map(|q| (*q - seam).dot(out))
                        .fold(f32::MIN, f32::max);
                    if on_top && (p - seam).dot(out.perp()).abs() < 6.0 {
                        reach + r
                    } else {
                        0.0
                    }
                } else {
                    r - distance(&poly, at)
                };
                add(d.max(0.0), Stop::Waterfall);
            }
            if w.tile.tile == harbor::PIECE {
                for i in 0..poly.len() {
                    let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                    let n = (a.distance(b) / 0.5).ceil().max(4.0);
                    for k in 0..n as usize {
                        let (s, t) =
                            harbor::tile_coast(w.tile.rotation, a.lerp(b, k as f32 / n) - centre);
                        if s.hypot(t) < 1.5 * HEX_RADIUS && HarborWorks::solid(s, t) {
                            add(0.2, Stop::Shore);
                        }
                    }
                }
            }
        }
        let far = |other: BoatKind| (extents(kind).1 + extents(other).1 + 2.0).powi(2);
        for s in &self.plan.stages {
            if s.origin.distance_squared(p) < far(BoatKind::Rowing) {
                let deck = [(-0.75, -1.4), (1.45, -1.4), (1.45, 1.4), (-0.75, 1.4)]
                    .map(|(x, z)| s.origin + s.x * x + s.z() * z);
                add(overlap(&poly, &deck), Stop::Shore);
            }
        }
        if let Some(g) = self.ground {
            for o in g.fixed_obstacles(p) {
                add(overlap(&poly, &o.poly), Stop::Shore);
            }
        }
        for b in &self.plan.boats {
            if Some(b.id) == self.taken {
                continue;
            }
            let (q, k) = self.plan.pose(b);
            if q.distance_squared(p) < far(b.kind) {
                add(overlap(&poly, &hull(b.kind, q, k, 0.0)), Stop::Boat);
            }
        }
        if let Some((q, k)) = self.plan.ship.filter(|_| self.taken != Some(SHIP))
            && q.distance_squared(p) < far(BoatKind::Ship)
        {
            add(overlap(&poly, &hull(BoatKind::Ship, q, k, 0.0)), Stop::Boat);
        }
        (sum, worst.1)
    }

    fn free(&self, kind: BoatKind, p: Vec2, h: Vec2) -> bool {
        self.trouble(kind, p, h).0 <= 0.0
    }

    /// The free place nearest `p` and `h`, within 1.5 m.
    fn settle(&self, kind: BoatKind, p: Vec2, h: Vec2) -> Option<(Vec2, Vec2)> {
        for r in 0..=6 {
            for turn in [0.0f32, 0.15, -0.15, 0.4, -0.4] {
                let k = h.rotate(Vec2::from_angle(turn));
                for i in 0..if r == 0 { 1 } else { 12 } {
                    let a = i as f32 * std::f32::consts::TAU / 12.0;
                    let q = p + Vec2::from_angle(a) * r as f32 * 0.25;
                    if self.free(kind, q, k) {
                        return Some((q, k));
                    }
                }
            }
        }
        None
    }

    /// The boat of the plan or the player's `own` that feet at `feet` reach: its plan id (`None`
    /// for `own`) and kind. The ship, which is in reach from much of a beach, only when it looks
    /// her way (`ahead`): turned from her, the same sand has a sailing boat. The player's own, which
    /// it has just left, either way.
    pub fn in_reach(
        &self,
        own: Option<&PlayerBoat>,
        feet: Vec3,
        ahead: Vec2,
    ) -> Option<(Option<u64>, BoatKind)> {
        self.nearest(own, feet, ahead, REACH, |_| true)
    }

    /// The boat lying still near enough to come to the bank instead of another.
    pub fn lying(
        &self,
        own: Option<&PlayerBoat>,
        feet: Vec3,
        ahead: Vec2,
    ) -> Option<(Option<u64>, BoatKind)> {
        self.nearest(own, feet, ahead, BRING_REACH, |b| !b.moving())
    }

    fn nearest(
        &self,
        own: Option<&PlayerBoat>,
        feet: Vec3,
        ahead: Vec2,
        within: f32,
        which: impl Fn(&Boat) -> bool,
    ) -> Option<(Option<u64>, BoatKind)> {
        let own = own.map(|b| (None, b.kind, b.pos, b.heading));
        let ship = self.plan.ship.filter(|_| self.taken != Some(SHIP));
        let ship = ship.map(|(p, h)| (Some(SHIP), BoatKind::Ship, p, h));
        self.plan
            .boats
            .iter()
            .filter(|b| Some(b.id) != self.taken && which(b))
            .map(|b| {
                let (p, h) = self.plan.pose(b);
                (Some(b.id), b.kind, p, h)
            })
            .chain(own)
            .chain(ship)
            .filter(|(_, _, p, _)| self.reaches(*p, feet))
            .filter(|(id, kind, p, _)| {
                *kind != BoatKind::Ship
                    || id.is_none()
                    || (*p - feet.xz()).normalize_or_zero().dot(ahead) > 0.5
            })
            .map(|(id, kind, p, h)| (distance(&hull(kind, p, h, 0.0), feet.xz()), id, kind))
            .filter(|(d, _, kind)| *d <= within.max(reach(*kind)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, kind)| (id, kind))
    }

    /// Whether feet at `feet` are near the height of the water at `p`.
    fn reaches(&self, p: Vec2, feet: Vec3) -> bool {
        self.water(p)
            .is_some_and(|(level, _)| (FEET.0..=FEET.1).contains(&(feet.y - level)))
    }

    /// Where a boat is brought for a walker at `feet` looking along `ahead`: the nearest free place
    /// within [`BRING_REACH`], its bow as near `ahead` as it fits. A rowing boat on a river, a
    /// sailing boat on the sea.
    pub fn bring(&self, feet: Vec3, ahead: Vec2) -> Option<(BoatKind, Vec2, Vec2)> {
        // The boat taken goes back to its place when another is: that place is not free.
        let back = Waters {
            taken: None,
            ..*self
        };
        let here = cell_at(feet.xz());
        if !std::iter::once(here)
            .chain((0..6).map(|e| here.neighbor(e)))
            .any(|c| self.plan.cells.get(&c).is_some_and(|w| floats(&w.kind)))
        {
            return None;
        }
        let steps = (BRING_REACH / 0.5) as usize;
        for r in 1..=steps {
            let r = r as f32 * 0.5;
            let n = (r * std::f32::consts::TAU / 0.7).ceil() as usize;
            for i in 0..n {
                // Straight ahead first, then to either side.
                let a = (i as f32 / 2.0).ceil() * if i % 2 == 0 { 1.0 } else { -1.0 };
                let dir = ahead.rotate(Vec2::from_angle(a * std::f32::consts::TAU / n as f32));
                let p = feet.xz() + dir * r;
                let kind = match self.plan.cells.get(&cell_at(p)).map(|w| &w.kind) {
                    Some(WaterKind::River | WaterKind::Spring(_)) => BoatKind::Rowing,
                    Some(k) if floats(k) => BoatKind::Sailing,
                    _ => continue,
                };
                let deep = self.water(p).is_some_and(|w| w.1 >= handling(kind).draft);
                if !deep || !self.reaches(p, feet) {
                    continue;
                }
                for k in [
                    0.0f32, 1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0, 5.0, -5.0, 6.0,
                ] {
                    let h = ahead.rotate(Vec2::from_angle(k * std::f32::consts::FRAC_PI_6));
                    if back.free(kind, p, h) {
                        return Some((kind, p, h));
                    }
                }
            }
        }
        None
    }
}

/// Water (m) under the ship's waterline where she lies and turns: her draft and some to spare.
const SHIP_DEPTH: f32 = 1.7;
/// Radius (m) of the open water beside her berth: she turns about within it, end for end.
const SHIP_ROOM: f32 = 9.5;
/// Least distance (m) from her middle to a river mouth's tile centre: half the mouth, half her length
/// and room for a boat to pass, 8 m out.
const MOUTH_CLEAR: f32 = 18.0;
/// Least gap (m) between her at anchor and the way of a sailing boat.
const ROUTE_GAP: f32 = 1.2;

/// Where the player's ship lies at anchor: along a beach, as near it as she floats so that a walker
/// on the sand reaches her, with water to turn about in beside her, no boat's way through her and
/// clear of river mouths, which she would bar.
/// Of all such places the one nearest the world's middle, where a player starts. `None` when the
/// sea has none.
pub fn ship_berth(plan: &BoatPlan) -> Option<(Vec2, Vec2)> {
    let waters = Waters {
        plan,
        ground: None,
        taken: None,
    };
    let deep = |p: Vec2| waters.water(p).is_some_and(|w| w.1 >= SHIP_DEPTH);
    let mut places: Vec<(f32, Vec2, Vec2)> = vec![];
    for (c, w) in &plan.cells {
        let WaterKind::Coast(coast) = w.kind else {
            continue;
        };
        let centre = Vec2::from(c.to_world(HEX_RADIUS));
        for i in -4..=4 {
            for j in -4..=4 {
                let q = Vec2::new(i as f32, j as f32) * 3.0;
                if cell_at(centre + q) != *c || !(5.0..14.0).contains(&coast.seaward(q)) {
                    continue;
                }
                let s = coast.seaward(q);
                let out = Vec2::new(
                    coast.seaward(q + Vec2::X * 0.1) - s,
                    coast.seaward(q + Vec2::Y * 0.1) - s,
                )
                .normalize_or(Vec2::X);
                places.push(((centre + q).length_squared(), centre + q - out * s, out));
            }
        }
    }
    places.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.x.total_cmp(&b.1.x))
            .then(a.1.y.total_cmp(&b.1.y))
    });
    let mouths: Vec<Vec2> = plan
        .cells
        .iter()
        .filter(|(_, w)| matches!(w.kind, WaterKind::RiverMouth(_)))
        .map(|(c, _)| Vec2::from(c.to_world(HEX_RADIUS)))
        .collect();
    let clear = |p: Vec2, h: Vec2| {
        if mouths.iter().any(|m| m.distance(p) < MOUTH_CLEAR) {
            return false;
        }
        let mine = hull(BoatKind::Ship, p, h, ROUTE_GAP);
        plan.routes.iter().all(|r| {
            let n = (r.length() / 1.5).ceil() as usize;
            (0..n).all(|k| {
                let (q, d) = r.at(r.length() * k as f32 / n as f32);
                q.distance_squared(p) > 150.0
                    || overlap(&mine, &hull(BoatKind::Sailing, q, d, 0.0)) <= 0.0
            })
        })
    };
    places.into_iter().find_map(|(_, shore, out)| {
        (0..5).find_map(|k| {
            let p = shore + out * (8.0 + 0.6 * k as f32);
            // Bow to the right along the shore, seen from it: the way she leaves it is open sea.
            let h = out.perp();
            let room = || {
                (0..5).any(|k| {
                    let c = p + out * (3.0 + 2.5 * k as f32);
                    (0..24).all(|i| {
                        let a = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.0);
                        deep(c + a * SHIP_ROOM) && deep(c + a * SHIP_ROOM * 0.5)
                    }) && (0..6).all(|i| {
                        let a = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_6);
                        waters.free(BoatKind::Ship, c, a)
                    })
                })
            };
            (soundings(BoatKind::Ship)
                .iter()
                .all(|s| deep(p + h * s.x + h.perp() * s.y))
                && waters.free(BoatKind::Ship, p, h)
                && clear(p, h)
                && room())
            .then_some((p, h))
        })
    })
}

/// Whether water of `kind` carries boats: rivers, their springs and mouths, and the sea.
fn floats(kind: &WaterKind) -> bool {
    matches!(
        kind,
        WaterKind::River
            | WaterKind::Spring(_)
            | WaterKind::RiverMouth(_)
            | WaterKind::Coast(_)
            | WaterKind::Ocean
    )
}

/// The player's boat on the current tick.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerBoat {
    pub kind: BoatKind,
    pub pos: Vec2,
    /// Unit.
    pub heading: Vec2,
    /// m/s along the bow, negative astern; and turning (rad/s, positive to starboard).
    pub speed: f32,
    pub yaw_rate: f32,
    /// Oar stroke phase and trail, as [`super::plan::Rower`]'s.
    pub stroke: f32,
    pub trail: f32,
    /// The boom's side (+1 starboard), and the helmsman's place easing after it.
    pub boom: f32,
    pub seat_side: f32,
    /// The ship's rudder and engine as they answer the helm (-1 to 1), and her screw's turns.
    pub rudder: f32,
    pub engine: f32,
    pub screw: f32,
    /// The plan boat it was; `None` for one brought to the bank.
    pub taken: Option<u64>,
    /// What stopped it on the latest tick.
    pub stop: Option<Stop>,
}

impl PlayerBoat {
    fn at(kind: BoatKind, pos: Vec2, heading: Vec2, taken: Option<u64>) -> Self {
        let boom = leeward(heading, 1.0);
        Self {
            kind,
            pos,
            heading,
            speed: 0.0,
            yaw_rate: 0.0,
            stroke: 0.0,
            trail: 1.0,
            boom,
            seat_side: boom,
            rudder: 0.0,
            engine: 0.0,
            screw: 0.0,
            taken,
            stop: None,
        }
    }

    /// Takes the plan's boat `id` where it lies.
    pub fn take(plan: &BoatPlan, ground: Option<&WalkGround>, id: u64) -> Option<Self> {
        let (kind, p, h) = match plan.ship {
            Some((p, h)) if id == SHIP => (BoatKind::Ship, p, h),
            _ => {
                let b = plan.boats.iter().find(|b| b.id == id)?;
                let (p, h) = plan.pose(b);
                (b.kind, p, h)
            }
        };
        let waters = Waters {
            plan,
            ground,
            taken: Some(id),
        };
        let (p, h) = waters.settle(kind, p, h)?;
        Some(Self::at(kind, p, h, Some(id)))
    }

    /// Brings one to a walker at `feet` looking along `ahead`.
    pub fn bring(waters: &Waters, feet: Vec3, ahead: Vec2) -> Option<Self> {
        let (kind, p, h) = waters.bring(feet, ahead)?;
        Some(Self::at(kind, p, h, None))
    }

    pub fn hull(&self) -> PlayerHull {
        PlayerHull {
            at: self.pos,
            poly: hull(self.kind, self.pos, self.heading, 0.0),
            taken: self.taken,
        }
    }

    /// After the water changed: moved to the nearest free place, or `false` when there is none.
    pub fn refloat(&mut self, plan: &BoatPlan, ground: Option<&WalkGround>) -> bool {
        self.taken = self.taken.filter(|id| {
            if self.kind == BoatKind::Ship {
                return plan.ship.is_some();
            }
            plan.boats
                .iter()
                .any(|b| b.id == *id && b.kind == self.kind)
        });
        let waters = Waters {
            plan,
            ground,
            taken: self.taken,
        };
        match waters.settle(self.kind, self.pos, self.heading) {
            Some((p, h)) => {
                (self.pos, self.heading) = (p, h);
                true
            }
            None => false,
        }
    }

    /// One tick under `helm` (x turns to starboard, y ahead; -1 to 1 each).
    pub fn tick(
        &mut self,
        plan: &BoatPlan,
        ground: Option<&WalkGround>,
        helm: Vec2,
    ) -> Vec<BoatCue> {
        let dt = TICK_SECONDS;
        let hd = handling(self.kind);
        let ease = |v: f32, to: f32, by: f32| v + (to - v).clamp(-by, by);
        let want = helm.y.clamp(-1.0, 1.0) * if helm.y < 0.0 { hd.astern } else { hd.ahead };
        let rate = if want == 0.0 { hd.drag } else { hd.gain };
        // Checking the way it has on is quicker than gathering it.
        let rate = if want * self.speed < 0.0 {
            rate * 2.0
        } else {
            rate
        };
        self.speed = ease(self.speed, want, rate * dt);
        let ship = self.kind == BoatKind::Ship;
        if ship {
            self.rudder = ease(self.rudder, helm.x.clamp(-1.0, 1.0), dt / RUDDER_SECONDS);
            self.engine = ease(self.engine, helm.y.clamp(-1.0, 1.0), dt / ENGINE_SECONDS);
        }
        let wheel = if ship {
            self.rudder
        } else {
            helm.x.clamp(-1.0, 1.0)
        };
        let way = if hd.steerage > 0.0 {
            (self.speed.abs() / hd.steerage).min(1.0)
        } else {
            1.0
        };
        let turn = hd.turn * (hd.turn_at_rest + (1.0 - hd.turn_at_rest) * way);
        self.yaw_rate = ease(self.yaw_rate, wheel * turn, hd.turn_gain * dt);
        self.stop = None;
        if self.speed != 0.0 || self.yaw_rate != 0.0 {
            let waters = Waters {
                plan,
                ground,
                taken: self.taken,
            };
            self.step(&waters, self.speed * dt, self.yaw_rate * dt);
        }
        self.work(helm)
    }

    /// Moves `d` metres along the bow and turns by `turn`, or as near to that as there is room for.
    fn step(&mut self, waters: &Waters, d: f32, turn: f32) {
        let (now, _) = waters.trouble(self.kind, self.pos, self.heading);
        let (p0, h0) = (self.pos, self.heading);
        let turned = |a: f32| h0.rotate(Vec2::from_angle(a)).normalize_or(h0);
        let ok = |p: Vec2, h: Vec2| {
            let (t, why) = waters.trouble(self.kind, p, h);
            if t <= 0.0 || t < now - 1e-4 {
                Ok(())
            } else {
                Err(why)
            }
        };
        let h1 = turned(turn);
        let why = match ok(p0 + h1 * d, h1) {
            Ok(()) => {
                (self.pos, self.heading) = (p0 + h1 * d, h1);
                return;
            }
            Err(why) => why,
        };
        self.stop = why;
        // An arch's face stands askew: along it a boat would end in the corner by the bank.
        if d != 0.0 && turn == 0.0 && why == Some(Stop::Bridge) {
            self.speed = 0.0;
            return;
        }
        if d != 0.0 {
            // Along what bars it, the way it is turning first; the bow (astern, the stern) eases
            // round with it when the player asks for no turn.
            let first = if turn == 0.0 {
                1.0
            } else {
                turn.signum() * d.signum()
            };
            // Head on, a short step ahead is still open when the slides are: no reason to turn.
            let barred = ok(p0 + h0 * d * 0.1, h0).is_err();
            for i in 1..=SLIDES {
                let off = SLIDE_MAX * i as f32 / SLIDES as f32;
                for side in [first, -first] {
                    let a = off * side;
                    let move_ = h0.rotate(Vec2::from_angle(a)) * d * off.cos().max(0.25);
                    let nudge = side * 0.35 * handling(self.kind).turn * TICK_SECONDS;
                    // The bow follows only a slide that is open without it: turning to make room
                    // would swing a boat that meets a bridge head on broadside to it.
                    let tries = if turn == 0.0 {
                        [h0, h0]
                    } else {
                        [turned(turn), h0]
                    };
                    for h in tries {
                        if ok(p0 + move_, h).is_ok() {
                            self.pos = p0 + move_;
                            self.heading =
                                if turn == 0.0 && barred && ok(self.pos, turned(nudge)).is_ok() {
                                    turned(nudge)
                                } else {
                                    h
                                };
                            self.speed *= 1.0 - 0.12 * off.sin();
                            return;
                        }
                    }
                }
            }
            self.speed = 0.0;
        }
        if turn != 0.0 {
            for r in 0..=2 {
                for i in 0..if r == 0 { 1 } else { 8 } {
                    let push = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4)
                        * TURN_PUSH
                        * r as f32
                        / 2.0;
                    if ok(p0 + push, h1).is_ok() {
                        (self.pos, self.heading) = (p0 + push, h1);
                        return;
                    }
                }
            }
            self.yaw_rate = 0.0;
        }
    }

    /// The oars and sails for this tick, and what they sound.
    fn work(&mut self, helm: Vec2) -> Vec<BoatCue> {
        let dt = TICK_SECONDS;
        let mut cues = vec![];
        match self.kind {
            BoatKind::Rowing => {
                // Turning at rest is rowed too.
                let way =
                    self.speed + 0.8 * self.yaw_rate.abs() * if helm.y < 0.0 { -1.0 } else { 1.0 };
                let rowing = helm != Vec2::ZERO;
                let to = if rowing { 0.0 } else { 1.0 };
                let by = dt / TRAIL_SECONDS;
                self.trail += (to - self.trail).clamp(-by, by);
                if rowing {
                    let next = self.stroke + dt * way / handling(self.kind).stroke_m;
                    self.stroke = next.rem_euclid(1.0);
                    if next != self.stroke && self.trail < 0.5 {
                        cues.push(BoatCue::Stroke {
                            id: PLAYER_BOAT,
                            at: self.pos,
                        });
                    }
                }
            }
            BoatKind::Sailing => {
                let side = leeward(self.heading, self.boom);
                if side != self.boom {
                    self.boom = side;
                    cues.push(BoatCue::SailFlap {
                        id: PLAYER_BOAT,
                        at: self.pos,
                    });
                }
                self.seat_side += (self.boom - self.seat_side).clamp(-1.5 * dt, 1.5 * dt);
            }
            BoatKind::Ship => {
                let was = self.screw;
                self.screw += self.engine * SCREW_TURNS * dt;
                // A beat every second turn.
                if (self.screw / 2.0).floor() != (was / 2.0).floor() {
                    cues.push(BoatCue::Engine {
                        id: PLAYER_BOAT,
                        at: self.pos,
                    });
                }
            }
        }
        cues
    }

    /// Where the player stands after leaving: the standable ground nearest the boat within
    /// [`REACH`] ([`SHIP_REACH`]) of its hull, dry before wading.
    pub fn ashore(&self, plan: &BoatPlan, ground: &WalkGround) -> Option<Vec3> {
        let level = plan.cells.get(&cell_at(self.pos))?.field().level();
        let outline = hull(self.kind, self.pos, self.heading, 0.0);
        let (bow, ..) = extents(self.kind);
        let near = |f: Vec3| {
            distance(&outline, f.xz()) <= reach(self.kind)
                && (FEET.0..=FEET.1).contains(&(f.y - level))
        };
        let dry = |f: Vec3| near(f) && ground.water_depth(f.xz()) <= 0.0;
        ground
            .nearest_stand_where(self.pos, bow + reach(self.kind), dry)
            .or_else(|| ground.nearest_stand_where(self.pos, bow + reach(self.kind), near))
    }
}

#[cfg(test)]
mod tests;
