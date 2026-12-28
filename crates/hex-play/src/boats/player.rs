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
    }
}

/// How far off the bow (rad) a barred boat slides.
const SLIDE_MAX: f32 = 1.0;
const SLIDES: usize = 5;
/// The push (m) a turn in a tight place may take in one tick.
const TURN_PUSH: f32 = 0.08;
/// How far (m) from its hull the walker reaches a boat and is put ashore from it, and how far (m)
/// from the walker one is brought to the bank.
pub const REACH: f32 = 3.0;
pub const BRING_REACH: f32 = 7.0;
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
    }
}

/// A hull's outline in world XZ, `gap` metres wider all round, convex.
pub fn hull(kind: BoatKind, p: Vec2, h: Vec2, gap: f32) -> Vec<Vec2> {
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
fn soundings(kind: BoatKind) -> [Vec2; 8] {
    let (l, b) = match kind {
        BoatKind::Rowing => (1.6, 0.45),
        BoatKind::Sailing => (2.3, 0.6),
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
        let (bow, stern, _) = extents(kind);
        for q in [p + h * bow, p, p - h * stern] {
            if self.plan.bridges.contains(&cell_at(q)) {
                add(1.0, Stop::Bridge);
            }
        }
        let here = cell_at(p);
        for c in std::iter::once(here).chain((0..6).map(|e| here.neighbor(e))) {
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
                    for k in 0..4 {
                        let (s, t) =
                            harbor::tile_coast(w.tile.rotation, a.lerp(b, k as f32 / 4.0) - centre);
                        if s.hypot(t) < 1.5 * HEX_RADIUS && HarborWorks::solid(s, t) {
                            add(0.2, Stop::Shore);
                        }
                    }
                }
            }
        }
        for s in &self.plan.stages {
            if s.origin.distance_squared(p) < 64.0 {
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
            if q.distance_squared(p) < 64.0 {
                add(overlap(&poly, &hull(b.kind, q, k, 0.0)), Stop::Boat);
            }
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
    /// for `own`) and kind.
    pub fn in_reach(
        &self,
        own: Option<&PlayerBoat>,
        feet: Vec3,
    ) -> Option<(Option<u64>, BoatKind)> {
        self.nearest(own, feet, REACH, |_| true)
    }

    /// The boat lying still near enough to come to the bank instead of another.
    pub fn lying(&self, own: Option<&PlayerBoat>, feet: Vec3) -> Option<(Option<u64>, BoatKind)> {
        self.nearest(own, feet, BRING_REACH, |b| !b.moving())
    }

    fn nearest(
        &self,
        own: Option<&PlayerBoat>,
        feet: Vec3,
        reach: f32,
        which: impl Fn(&Boat) -> bool,
    ) -> Option<(Option<u64>, BoatKind)> {
        let own = own.map(|b| (None, b.kind, b.pos, b.heading));
        self.plan
            .boats
            .iter()
            .filter(|b| Some(b.id) != self.taken && which(b))
            .map(|b| {
                let (p, h) = self.plan.pose(b);
                (Some(b.id), b.kind, p, h)
            })
            .chain(own)
            .filter(|(_, _, p, _)| self.reaches(*p, feet))
            .map(|(id, kind, p, h)| (distance(&hull(kind, p, h, 0.0), feet.xz()), id, kind))
            .filter(|(d, ..)| *d <= reach)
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
                    if self.free(kind, p, h) {
                        return Some((kind, p, h));
                    }
                }
            }
        }
        None
    }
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
            taken,
            stop: None,
        }
    }

    /// Takes the plan's boat `id` where it lies.
    pub fn take(plan: &BoatPlan, ground: Option<&WalkGround>, id: u64) -> Option<Self> {
        let b = plan.boats.iter().find(|b| b.id == id)?;
        let waters = Waters {
            plan,
            ground,
            taken: Some(id),
        };
        let (p, h) = plan.pose(b);
        let (p, h) = waters.settle(b.kind, p, h)?;
        Some(Self::at(b.kind, p, h, Some(id)))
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
        self.yaw_rate = ease(
            self.yaw_rate,
            helm.x.clamp(-1.0, 1.0) * hd.turn,
            hd.turn_gain * dt,
        );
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
        }
        cues
    }

    /// Where the player stands after leaving: the standable ground nearest the boat within
    /// [`REACH`] of its hull, dry before wading.
    pub fn ashore(&self, plan: &BoatPlan, ground: &WalkGround) -> Option<Vec3> {
        let level = plan.cells.get(&cell_at(self.pos))?.field().level();
        let outline = hull(self.kind, self.pos, self.heading, 0.0);
        let (bow, ..) = extents(self.kind);
        let near = |f: Vec3| {
            distance(&outline, f.xz()) <= REACH && (FEET.0..=FEET.1).contains(&(f.y - level))
        };
        let dry = |f: Vec3| near(f) && ground.water_depth(f.xz()) <= 0.0;
        ground
            .nearest_stand_where(self.pos, bow + REACH, dry)
            .or_else(|| ground.nearest_stand_where(self.pos, bow + REACH, near))
    }
}

#[cfg(test)]
mod tests;
