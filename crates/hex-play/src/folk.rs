//! Townspeople on the town tiles' pavements (PRD §15 P6, `docs/kit/town-contract.md`).
//!
//! - **Where.** A town tile has one pavement strip between each two neighbouring paved arms ([`strips_of`]).
//!   A strip has two lanes, both one way: along the kerb with the road on the left, and along the shops with
//!   it on the right ([`Leg`]). Where a paved seam joins two tiles, each lane runs on into the same lane next
//!   door; at an open end the lane turns round into the other one. So every lane has one way in and one way
//!   out, and nobody meets head-on.
//! - **Room.** A person keeps [`GAP`] behind the one ahead, across seams too, and stops while the walker
//!   stands in their way.
//! - **Crossing.** On a town crossing some leave the kerb lane, wait at the kerb and walk over to the kerb lane
//!   on the far side ([`Leg::Cross`]). `hex_sim::zebra` says when they may step out, and is told who waits and
//!   who is on the road ([`Folk::at_zebras`]). One waits a side, clear of the lane, and the others walk on.
//! - **How many.** Every town tile is home to about six people. The world shows [`crowd`] of them: up to
//!   [`HIGH_TIER_CAP`] on High, fewer on lower tiers and after dark. Each has a fixed rank, so a changed
//!   number only adds or removes the last ranked. They fade in and out.
//! - **Determinism.** The state is a pure function of the view, the world seed, the ticks run, the crowd and
//!   the walker's path. Re-derived from the view, never saved.
//! - **Drawing.** One entity a person, with the kit parts under it; the person word (`hex_render::person`) on
//!   every part's `MeshTag` walks, dresses and fades it. The gait phase advances by the ground covered over
//!   the rig's stride, so a planted foot keeps still.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use bevy::{mesh::MeshTag, prelude::*};
use hex_core::{Axial, HEX_RADIUS, LEVEL_STEP, TileDef, cell_seed};
use hex_render::{
    ActiveScenario, AgentsPaused, RenderConfig, Scenario, SceneEntity,
    hooks::TimeOfDay,
    kit_instances::kit_ablate,
    lighthouse::beam_night,
    person::{self, COLOURS},
    post::QualityTier,
    scene::{Lod, lod_range},
};

use crate::{
    farm::{TICK_SECONDS, WalkerAt, to_world},
    play::{PlayCatalog, PlayKit, PlaySystems, PlayView, rise::PlayRises},
    walk::{BODY_RADIUS, WalkGround},
};

/// The pavement's height over the tile (m).
pub const PAVEMENT_Y: f32 = 0.2;
/// The kerb and shop lanes, as distances from an arm's axis (m), and how far out along it they run before
/// they turn round or cross the seam.
pub const LANES: [f32; 2] = [4.2, 4.9];
pub const LANE_END: f32 = 11.6;
/// The shop lane's radius round a junction's corner (m); the kerb lane is concentric.
const CORNER: f32 = 1.595;
/// The shop lane's radius at the inside corner of the sharp bend (m), as at an open end.
const SHARP_CORNER: f32 = 0.35;
/// The tile's border along an arm (m).
const BORDER: f32 = HEX_RADIUS * 0.866_025_4;
/// How far out along its arms a bend's road starts to turn (m): `_road_bend.py` JOINT.
const ROAD_JOINT: f32 = 6.0;
/// A crossing lane's distance from the tile's middle (m), and the radius of its turns off and onto the kerb lanes.
const CROSS_X: f32 = 0.75;
const CROSS_R: f32 = 0.4;
const CROSS_TURN: f32 = CROSS_R * std::f32::consts::FRAC_PI_2;
/// Where people wait, from the road's middle (m), and how far along the crossing lane that is.
const WAIT_Z: f32 = 3.55;
const WAIT_S: f32 = CROSS_TURN + LANES[0] - CROSS_R - WAIT_Z;
/// A crossing lane's length (m).
const CROSS_LEN: f32 = 2.0 * (CROSS_TURN + LANES[0] - CROSS_R);
/// Where on the kerb lane a crossing lane leaves it (m), and how far on the other one joins it.
const SPLIT: f32 = LANE_END - CROSS_X - CROSS_R;
const BETWEEN: f32 = 2.0 * (CROSS_X + CROSS_R);
/// Where on that stretch people let those coming off the road go first, and from how far (m) before the join.
const GIVE_WAY: f32 = 1.05;
const COMING: f32 = 4.0;
/// How far along the two ways from a split people still stand in each other's way (m): on the crossing lane, and on
/// the kerb lane.
const NEAR_SPLIT: [f32; 2] = [0.8, 0.9];
/// Share of the people coming to a crossing who cross.
const CROSS_SHARE: f32 = 0.6;
/// People at home on a town tile (owner TWQ3 O1: about six a tile).
pub const PER_TILE: usize = 6;
/// People in a world on High (owner TWQ3 O1).
pub const HIGH_TIER_CAP: usize = 200;
/// Share of them out at midnight.
const NIGHT_SHARE: f32 = 0.3;
/// Least distance along the lane from a person to the one ahead (m), and from which they slow for it.
pub const GAP: f32 = 1.1;
const SLOW: f32 = 0.8;
/// A person's half width, for keeping clear of the walker (m).
pub const HALF_WIDTH: f32 = 0.28;
/// How near the walker a person comes: both bodies and a gap (m). Less than the lanes are apart, so a walker
/// in one lane lets the other pass.
pub const WALKER_CLEAR: f32 = BODY_RADIUS + HALF_WIDTH + 0.05;
/// Walking speeds are drawn from this range (m/s): an easy stroll (owner 2026-12-27, 20 % under the first build).
const SPEED: (f32, f32) = (0.84, 1.08);
/// Speed change per tick (m/s), reaching walking speed in about half a second.
const ACCEL: f32 = 2.4 * TICK_SECONDS;
/// Opacity change per tick of someone coming or going.
const FADE: f32 = TICK_SECONDS / 1.2;

/// The person pieces, in the order the seed picks from.
pub const PIECES: &[&str] = &[
    "person_cap",
    "person_scarf",
    "person_overcoat",
    "person_cardigan",
    "person_apron",
    "person_dungarees",
];

/// Whether `piece` may wear these colours (`person_motion.wesl` `upper` and `lower`). Left out are the pairs
/// that read as one garment, and colours that vanish against what a person always wears.
fn suits(piece: &str, upper: u32, lower: u32) -> bool {
    const MUSTARD: u32 = 8;
    match piece {
        "person_scarf" => ![5, MUSTARD].contains(&upper),
        "person_overcoat" => upper != MUSTARD && ![(5, 7), (5, 9)].contains(&(upper, lower)),
        "person_cardigan" => {
            ![(0, 2), (0, 9), (2, 0), (4, 4), (5, 7), (5, 9), (7, 4)].contains(&(upper, lower))
        }
        "person_apron" => ![4, 7, MUSTARD].contains(&upper),
        "person_dungarees" => {
            [0, 1, 3, 8].contains(&lower) && ![(1, 3), (2, 0), (3, 1)].contains(&(upper, lower))
        }
        _ => upper != MUSTARD,
    }
}

/// People out in a world with `homes` places on `tier` at `night` (0 by day, 1 at midnight).
pub fn crowd(homes: usize, tier: QualityTier, night: f32) -> usize {
    let cap = HIGH_TIER_CAP * tier.agent_cap_percent() as usize / 100;
    let share = 1.0 - (1.0 - NIGHT_SHARE) * night.clamp(0.0, 1.0);
    (homes.min(cap) as f32 * share).round() as usize
}

/// The pavement strips of a tile paved at the edges of `paved` (one bit each): from each paved arm to the
/// next one round. None for a single paved arm.
pub fn strips_of(paved: u8) -> Vec<[u8; 2]> {
    let arms: Vec<u8> = (0..6).filter(|e| paved >> e & 1 == 1).collect();
    if arms.len() < 2 {
        return vec![];
    }
    (0..arms.len())
        .map(|i| [arms[i], arms[(i + 1) % arms.len()]])
        .collect()
}

/// The paved edges of `def`, one bit each.
pub fn paved_edges(def: &TileDef) -> u8 {
    (0..6).fold(0, |m, e| m | u8::from(def.edges[e].pavement) << e)
}

/// A stretch of lane on a strip from arm a to arm b.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Leg {
    /// Along the kerb from arm b to arm a, and along the shops from a to b.
    Kerb,
    Shop,
    /// The turn at an open end: kerb to shop at arm a, shop to kerb at arm b.
    KerbTurn,
    ShopTurn,
    /// The crossing of a joined seam into the tile next door: the kerb lane at arm a, the shop lane at b.
    KerbOut,
    ShopOut,
    /// On a town crossing `Kerb` ends where one crossing lane leaves it. Then come the stretch to where the other
    /// joins, and the rest of the kerb lane.
    KerbBetween,
    KerbAfter,
    /// Over the road, from this strip's kerb lane to the other's.
    Cross,
}

/// The height of the ground over the tile `z` from the middle of the road on a crossing lane (m): the dropped kerb's
/// paving, the kerb and the crowned road (`docs/kit/town-contract.md`, "Crossing").
pub(crate) fn crossing_y(z: f32) -> f32 {
    let z = z.abs();
    if z >= 3.0 {
        0.1 + (0.1 * (z - 3.25) / 0.65).clamp(0.0, 0.1)
    } else if z >= 1.5 {
        0.1 - (z - 1.5) / 75.0
    } else {
        0.11 - z / 150.0
    }
}

/// The tile-frame point and heading `s` along the crossing lane from the kerb lane at +z.
fn crossing(s: f32) -> (Vec2, Vec2) {
    let from_end = CROSS_LEN - s;
    if s < CROSS_TURN {
        let (sin, cos) = (s / CROSS_R).sin_cos();
        let c = Vec2::new(-CROSS_X - CROSS_R, LANES[0] - CROSS_R);
        (c + CROSS_R * Vec2::new(sin, cos), Vec2::new(cos, -sin))
    } else if from_end < CROSS_TURN {
        let (sin, cos) = (from_end / CROSS_R).sin_cos();
        let c = Vec2::new(-CROSS_X - CROSS_R, CROSS_R - LANES[0]);
        (c + CROSS_R * Vec2::new(sin, -cos), Vec2::new(-cos, -sin))
    } else {
        (
            Vec2::new(-CROSS_X, LANES[0] - CROSS_R - (s - CROSS_TURN)),
            Vec2::NEG_Y,
        )
    }
}

/// A place on the lanes: a tile, one of its strips, a leg of it and the distance along that (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub cell: Axial,
    pub strip: u8,
    pub leg: Leg,
    pub s: f32,
}

impl Place {
    fn lane(&self) -> (Axial, u8, Leg) {
        (self.cell, self.strip, self.leg)
    }
}

/// The direction of arm `e` in the tile frame.
fn arm(e: u8) -> Vec2 {
    Vec2::from_angle((60.0 * f32::from(e)).to_radians())
}

/// How a tile's pavement turns between two arms: the distance from both arms' axes to the centre it turns
/// about, and which side of the lanes that is.
///
/// A junction's corner and the sharp bend's inside turn about a point behind the shop lane. A bend's other
/// pavements follow its road's arc, whose centre lies on the inside of the bend: `_road_bend.py` JOINT along
/// each arm.
fn turning(steps: u8, bend: bool) -> Option<(f32, f32)> {
    let half = (30.0 * f32::from(steps)).to_radians();
    let road = ROAD_JOINT * half.tan().abs();
    match steps {
        1 => Some((LANES[1] + SHARP_CORNER, 1.0)),
        2 if bend => Some((road, 1.0)),
        2 => Some((LANES[1] + CORNER, 1.0)),
        3 => None,
        _ => Some((road, -1.0)),
    }
}

/// A strip's lane `d` from the arms, walked from arm a to arm b, on a tile that is a bend or not: its length,
/// and the tile-frame point and heading at `s`.
fn along_strip([a, b]: [u8; 2], bend: bool, d: f32, s: f32) -> (f32, Vec2, Vec2) {
    let steps = (b + 6 - a) % 6;
    let (ua, ub) = (arm(a), arm(b));
    // The turn's centre is `depth` to the lane's side of both axes, or to the other side round the outside.
    let (r, foot, side, angle) = match turning(steps, bend) {
        Some((depth, side)) => {
            let half = (30.0 * f32::from(steps)).to_radians();
            (
                depth - side * d,
                depth / half.tan().abs(),
                side,
                (std::f32::consts::PI - 2.0 * half).abs(),
            )
        }
        None => (0.0, 0.0, 1.0, 0.0),
    };
    let run = LANE_END - foot;
    let arc = r * angle;
    let len = 2.0 * run + arc;
    let (p, h) = if s < run || angle == 0.0 && s < len / 2.0 {
        (ua * (LANE_END - s) + ua.perp() * d, -ua)
    } else if s < run + arc {
        let centre = ua * foot + ua.perp() * side * (r + side * d);
        let turn = Vec2::from_angle(-side * (s - run) / r);
        (
            centre + turn.rotate(-ua.perp() * side) * r,
            turn.rotate(-ua),
        )
    } else {
        (ub * (LANE_END - (len - s)) - ub.perp() * d, ub)
    };
    (len, p, h)
}

/// A town tile's lanes.
#[derive(Clone, Debug, PartialEq)]
pub struct Street {
    pub tile: String,
    pub rotation: u8,
    pub level: u8,
    pub strips: Vec<[u8; 2]>,
    /// A town crossing: its road runs through edges 0 and 3.
    pub zebra: bool,
}

impl Street {
    /// Whether the road turns: two arms, not opposite.
    fn bend(&self) -> bool {
        matches!(self.strips[..], [[a, b], _] if (b + 6 - a) % 6 != 3)
    }
}

/// The lanes of every town tile, joined across the paved seams.
#[derive(Clone, Debug, Default)]
pub struct Lanes {
    pub streets: BTreeMap<Axial, Street>,
    /// Joined seams, from both sides: a tile and the world edge the lanes cross.
    joined: BTreeSet<(Axial, u8)>,
}

impl Lanes {
    /// The arm a turn or a crossing is at.
    fn end_arm(strip: [u8; 2], leg: Leg) -> Option<u8> {
        match leg {
            Leg::Kerb | Leg::Shop | Leg::KerbBetween | Leg::KerbAfter | Leg::Cross => None,
            Leg::KerbTurn | Leg::KerbOut => Some(strip[0]),
            Leg::ShopTurn | Leg::ShopOut => Some(strip[1]),
        }
    }

    fn length(&self, (cell, strip, leg): (Axial, u8, Leg)) -> f32 {
        let t = &self.streets[&cell];
        let strip = t.strips[strip as usize];
        match leg {
            Leg::Kerb if t.zebra => SPLIT,
            Leg::KerbBetween => BETWEEN,
            Leg::KerbAfter => SPLIT,
            Leg::Cross => CROSS_LEN,
            Leg::Kerb => along_strip(strip, t.bend(), LANES[0], 0.0).0,
            Leg::Shop => along_strip(strip, t.bend(), LANES[1], 0.0).0,
            Leg::KerbTurn | Leg::ShopTurn => std::f32::consts::PI * (LANES[1] - LANES[0]) / 2.0,
            Leg::KerbOut | Leg::ShopOut => 2.0 * (BORDER - LANE_END),
        }
    }

    /// The lane that follows, over the road for one who means to `cross`. `None` only on a seam whose far tile is
    /// gone.
    fn next(&self, (cell, strip, leg): (Axial, u8, Leg), cross: bool) -> Option<(Axial, u8, Leg)> {
        let t = self.streets.get(&cell)?;
        let [a, b] = t.strips[strip as usize];
        let joined = |e: u8| self.joined.contains(&(cell, (e + t.rotation) % 6));
        let over = |e: u8, side: usize, leg: Leg| {
            let world = (e + t.rotation) % 6;
            let n = cell.neighbor(world);
            let far = self.streets.get(&n)?;
            let local = (world + 9 - far.rotation % 6) % 6;
            let i = far.strips.iter().position(|s| s[side] == local)?;
            Some((n, i as u8, leg))
        };
        match leg {
            Leg::Kerb if t.zebra && cross => Some((cell, strip, Leg::Cross)),
            Leg::Kerb if t.zebra => Some((cell, strip, Leg::KerbBetween)),
            Leg::KerbBetween => Some((cell, strip, Leg::KerbAfter)),
            Leg::Cross => Some((cell, 1 - strip, Leg::KerbAfter)),
            Leg::Kerb | Leg::KerbAfter if joined(a) => Some((cell, strip, Leg::KerbOut)),
            Leg::Kerb | Leg::KerbAfter => Some((cell, strip, Leg::KerbTurn)),
            Leg::Shop if joined(b) => Some((cell, strip, Leg::ShopOut)),
            Leg::Shop => Some((cell, strip, Leg::ShopTurn)),
            Leg::KerbTurn => Some((cell, strip, Leg::Shop)),
            Leg::ShopTurn => Some((cell, strip, Leg::Kerb)),
            Leg::KerbOut => over(a, 1, Leg::Kerb),
            Leg::ShopOut => over(b, 0, Leg::Shop),
        }
    }

    /// The place `d` further along.
    fn onward(&self, mut p: Place, d: f32, cross: bool) -> Place {
        p.s += d;
        loop {
            let len = self.length(p.lane());
            if p.s < len {
                return p;
            }
            let Some((cell, strip, leg)) = self.next(p.lane(), cross) else {
                p.s = len;
                return p;
            };
            p = Place {
                cell,
                strip,
                leg,
                s: p.s - len,
            };
        }
    }

    /// The world point (on the pavement) and heading at a place.
    pub fn pose(&self, p: Place) -> (Vec3, Vec2) {
        let t = &self.streets[&p.cell];
        let strip = t.strips[p.strip as usize];
        let r = (LANES[1] - LANES[0]) / 2.0;
        let mid = (LANES[0] + LANES[1]) / 2.0;
        let turn = |u: Vec2, side: f32| {
            let (sin, cos) = (p.s / r).sin_cos();
            let centre = u * LANE_END + u.perp() * mid * side;
            (
                centre + (u * sin - u.perp() * cos) * r,
                u * cos + u.perp() * sin,
            )
        };
        let (at, dir) = match p.leg {
            Leg::Kerb | Leg::KerbBetween | Leg::KerbAfter => {
                let before = match p.leg {
                    Leg::Kerb => 0.0,
                    Leg::KerbBetween => SPLIT,
                    _ => SPLIT + BETWEEN,
                };
                let len = along_strip(strip, t.bend(), LANES[0], 0.0).0;
                let (_, at, dir) = along_strip(strip, t.bend(), LANES[0], len - before - p.s);
                (at, -dir)
            }
            Leg::Cross => {
                // The two lanes are each other turned half round.
                let side = if strip[0] == 0 { 1.0 } else { -1.0 };
                let (at, dir) = crossing(p.s);
                (at * side, dir * side)
            }
            Leg::Shop => {
                let (_, at, dir) = along_strip(strip, t.bend(), LANES[1], p.s);
                (at, dir)
            }
            Leg::KerbTurn => turn(arm(strip[0]), 1.0),
            Leg::ShopTurn => turn(arm(strip[1]), -1.0),
            Leg::KerbOut => {
                let u = arm(strip[0]);
                (u * (LANE_END + p.s) + u.perp() * LANES[0], u)
            }
            Leg::ShopOut => {
                let u = arm(strip[1]);
                (u * (LANE_END + p.s) - u.perp() * LANES[1], u)
            }
        };
        let w = to_world(p.cell, t.rotation, at);
        let d = to_world(p.cell, t.rotation, at + dir) - w;
        let over = if p.leg == Leg::Cross {
            crossing_y(at.y)
        } else {
            PAVEMENT_Y
        };
        let y = f32::from(t.level) * LEVEL_STEP + over;
        (w.extend(y).xzy(), d)
    }

    /// Whether the pavements of the tiles either side of `cell`'s world edge `e` meet there: both paved,
    /// on one level and settled.
    fn meets(&self, cell: Axial, e: u8, settled: &impl Fn(Axial) -> bool) -> bool {
        let n = cell.neighbor(e);
        let (Some(t), Some(o)) = (self.streets.get(&cell), self.streets.get(&n)) else {
            return false;
        };
        let paved = |t: &Street, e: u8| {
            let local = (e + 6 - t.rotation % 6) % 6;
            t.strips.iter().any(|s| s[0] == local)
        };
        t.level == o.level && paved(t, e) && paved(o, (e + 3) % 6) && settled(cell) && settled(n)
    }
}

/// SplitMix64 over `seed`.
fn mix(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut x = *seed;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The next draw in [0, 1).
fn draw(seed: &mut u64) -> f32 {
    (mix(seed) >> 40) as f32 / (1u64 << 24) as f32
}

/// Someone who lives on a town tile: who they are, and where they appear.
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    /// The lowest ranks are out first.
    rank: u64,
    pub who: Townsperson,
    piece: &'static str,
    upper: u32,
    lower: u32,
    pace: f32,
    phase: f32,
    at: Place,
}

/// The homes of the town tile at `cell` in a world of `world_seed`, spread along its strips.
fn homes_of(lanes: &Lanes, cell: Axial, world_seed: u64) -> Vec<Home> {
    let strips = lanes.streets[&cell].strips.len();
    let mut seed = cell_seed(world_seed, cell) ^ 0x466f_6c6b;
    (0..PER_TILE)
        .map(|index| {
            let strip = (index % strips) as u8;
            let zebra = lanes.streets[&cell].zebra;
            let first = lanes.length((cell, strip, Leg::Kerb));
            let kerb = if zebra { 2.0 * SPLIT + BETWEEN } else { first };
            let both = kerb + lanes.length((cell, strip, Leg::Shop));
            let part = both / (PER_TILE / strips) as f32;
            let s = ((index / strips) as f32 + 0.7 * draw(&mut seed)) * part;
            let (leg, s) = if s < first {
                (Leg::Kerb, s)
            } else if s < first + BETWEEN && s < kerb {
                (Leg::KerbBetween, s - first)
            } else if s < kerb {
                (Leg::KerbAfter, s - first - BETWEEN)
            } else {
                (Leg::Shop, s - kerb)
            };
            let phase = draw(&mut seed);
            let pace = SPEED.0 + (SPEED.1 - SPEED.0) * draw(&mut seed);
            let mut pick = |n: u32| ((draw(&mut seed) * n as f32) as u32).min(n - 1);
            let piece = PIECES[pick(PIECES.len() as u32) as usize];
            let (upper, lower) = loop {
                let c = (pick(COLOURS), pick(COLOURS));
                if suits(piece, c.0, c.1) {
                    break c;
                }
            };
            Home {
                who: Townsperson { cell, index },
                piece,
                upper,
                lower,
                pace,
                phase,
                at: Place {
                    cell,
                    strip,
                    leg,
                    s,
                },
                rank: mix(&mut seed),
            }
        })
        .collect()
}

/// What a person's drawing is made from, at one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    pos: Vec3,
    dir: Vec2,
    phase: f32,
    walk: f32,
    opacity: f32,
}

/// Someone out on the pavements.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub who: Townsperson,
    pub piece: &'static str,
    pub at: Place,
    pub speed: f32,
    /// The speed they like to walk at.
    pace: f32,
    upper: u32,
    lower: u32,
    /// Whether they mean to cross at the crossing they are coming to, and what the next choice is drawn from.
    cross: bool,
    chance: u64,
    now: Shown,
    before: Shown,
}

impl Person {
    /// The world position, heading, person word and opacity `alpha` of the way from the tick before to the
    /// latest.
    pub fn pose(&self, alpha: f32) -> (Vec3, Vec2, u32, f32) {
        let (a, b) = (&self.before, &self.now);
        let mix = |a: f32, b: f32| a + (b - a) * alpha;
        let phase = (a.phase + (b.phase - a.phase).rem_euclid(1.0) * alpha).fract();
        let opacity = mix(a.opacity, b.opacity);
        let word = person::person_word(phase, mix(a.walk, b.walk), self.upper, self.lower, opacity);
        let dir = a.dir.lerp(b.dir, alpha).normalize_or(b.dir);
        (a.pos.lerp(b.pos, alpha), dir, word, opacity)
    }
}

/// The people of the world's town tiles.
#[derive(Resource, Default)]
pub struct Folk {
    pub lanes: Lanes,
    pub people: Vec<Person>,
    /// Everyone who could be out, by rank.
    homes: Vec<Home>,
    epoch: u64,
    seed: u64,
    /// The crossings where people may step out this tick.
    walk: BTreeSet<Axial>,
}

impl Folk {
    /// Takes the world's town tiles. Whoever stands on a tile that changed or left is gone, and comes back
    /// at home.
    fn set_streets(&mut self, streets: BTreeMap<Axial, Street>, world_seed: u64) {
        let old = std::mem::replace(&mut self.lanes.streets, streets);
        let new = &self.lanes.streets;
        let same = |cell: &Axial| new.get(cell).is_some_and(|t| old.get(cell) == Some(t));
        self.people.retain(|p| same(&p.at.cell));
        self.lanes
            .joined
            .retain(|(cell, e)| same(cell) && same(&cell.neighbor(*e)));
        self.homes = new
            .keys()
            .flat_map(|c| homes_of(&self.lanes, *c, world_seed))
            .collect();
        self.homes
            .sort_by_key(|h| (h.rank, h.who.cell, h.who.index));
        self.drop_stranded();
    }

    /// Removes anyone on a crossing that is no longer there.
    fn drop_stranded(&mut self) {
        let lanes = &self.lanes;
        self.people.retain(|p| {
            !matches!(p.at.leg, Leg::KerbOut | Leg::ShopOut) || {
                let t = &lanes.streets[&p.at.cell];
                let e = Lanes::end_arm(t.strips[p.at.strip as usize], p.at.leg);
                e.is_some_and(|e| lanes.joined.contains(&(p.at.cell, (e + t.rotation) % 6)))
            }
        });
    }

    /// Joins the seams whose tiles have settled and parts the others. A seam joins only once nobody is
    /// turning round at it, so no two lanes run into one.
    fn join(&mut self, settled: &impl Fn(Axial) -> bool) {
        let turning: HashSet<(Axial, u8)> = self
            .people
            .iter()
            .filter(|p| matches!(p.at.leg, Leg::KerbTurn | Leg::ShopTurn))
            .filter_map(|p| {
                let t = &self.lanes.streets[&p.at.cell];
                let e = Lanes::end_arm(t.strips[p.at.strip as usize], p.at.leg)?;
                Some((p.at.cell, (e + t.rotation) % 6))
            })
            .collect();
        let mut parted = false;
        for cell in self.lanes.streets.keys().copied().collect::<Vec<_>>() {
            for e in 0..3u8 {
                let ends = [(cell, e), (cell.neighbor(e), e + 3)];
                let meets = self.lanes.meets(cell, e, settled);
                if !meets {
                    for end in ends {
                        parted |= self.lanes.joined.remove(&end);
                    }
                } else if !ends.iter().any(|end| turning.contains(end)) {
                    self.lanes.joined.extend(ends);
                }
            }
        }
        if parted {
            self.drop_stranded();
        }
    }

    /// Who is at each town crossing: how many wait at a kerb and how many are on the road, the walker at world
    /// `walker` among them.
    pub fn at_zebras(&self, walker: Option<Vec2>) -> BTreeMap<Axial, [u32; 2]> {
        let zebras = self.lanes.streets.iter().filter(|t| t.1.zebra);
        let mut at: BTreeMap<Axial, [u32; 2]> = zebras.map(|t| (*t.0, [0; 2])).collect();
        for p in self.people.iter().filter(|p| p.at.leg == Leg::Cross) {
            let (Some(n), s) = (at.get_mut(&p.at.cell), p.at.s) else {
                continue;
            };
            n[0] += u32::from(s > CROSS_TURN / 2.0 && s <= WAIT_S + 1e-3);
            n[1] += u32::from(s > WAIT_S + 1e-3 && s < CROSS_LEN - WAIT_S);
        }
        if let Some(w) = walker {
            for (cell, n) in &mut at {
                let middle = to_world(*cell, 0, Vec2::ZERO);
                let along = to_world(*cell, self.lanes.streets[cell].rotation, Vec2::X) - middle;
                let (x, z) = (
                    (w - middle).dot(along).abs(),
                    (w - middle).perp_dot(along).abs(),
                );
                n[0] += u32::from(x < 1.5 && (3.25..3.95).contains(&z));
                n[1] += u32::from(x < 1.5 + BODY_RADIUS && z < 3.25);
            }
        }
        at
    }

    /// Sets the crossings where people may step out on the next tick.
    pub fn let_walk(&mut self, cells: BTreeSet<Axial>) {
        self.walk = cells;
    }

    /// One tick with `crowd` people wanted, the walker's feet at world `walker` and the tiles `settled`
    /// says have finished rising.
    pub fn tick(&mut self, crowd: usize, walker: Option<Vec2>, settled: impl Fn(Axial) -> bool) {
        self.join(&settled);
        let mut on: HashMap<(Axial, u8, Leg), Vec<(f32, usize)>> = HashMap::new();
        let mut speeds = Vec::with_capacity(self.people.len());
        for (i, p) in self.people.iter().enumerate() {
            on.entry(p.at.lane()).or_default().push((p.at.s, i));
            speeds.push(p.speed);
        }
        let on_lane = |lane| on.get(&lane).into_iter().flatten().copied();
        let wanted: HashSet<Townsperson> = self.homes.iter().take(crowd).map(|h| h.who).collect();
        let lanes = &self.lanes;
        for (i, p) in self.people.iter_mut().enumerate() {
            let mut lane = p.at.lane();
            let mut ahead = f32::MAX;
            let (cell, strip, leg) = lane;
            // One waits a side: with somebody there already they walk on.
            if p.cross
                && leg == Leg::Kerb
                && on_lane((cell, strip, Leg::Cross)).any(|o| o.0 <= WAIT_S)
            {
                p.cross = false;
            }
            // A line to stop at.
            let mut line = f32::MAX;
            match leg {
                Leg::Cross if p.at.s <= WAIT_S + 1e-3 => {
                    let far = 1 - strip;
                    // Nobody steps out onto a pavement with no room to land.
                    let full = on_lane((cell, far, Leg::KerbAfter))
                        .filter(|o| o.0 < 2.0)
                        .chain(on_lane((cell, far, Leg::KerbBetween)).filter(|o| o.0 > GIVE_WAY))
                        .any(|o| speeds[o.1] < 0.2);
                    let taken = walker.is_some_and(|w| {
                        (0..12).any(|k| {
                            let s = CROSS_LEN - WAIT_S + 0.25 * k as f32;
                            let at = Place { s: 0.0, ..p.at };
                            let at = lanes.pose(lanes.onward(at, s, true)).0.xz();
                            at.distance(w) < WALKER_CLEAR + 0.1
                        })
                    });
                    if !self.walk.contains(&cell) || full || taken {
                        line = WAIT_S - p.at.s;
                    }
                }
                Leg::KerbBetween if p.at.s <= GIVE_WAY => {
                    let mut coming = on_lane((cell, 1 - strip, Leg::Cross));
                    if coming.any(|o| o.0 > CROSS_LEN - COMING) {
                        line = GIVE_WAY - p.at.s;
                    }
                }
                _ => {}
            }
            // Those on the other way from the split, or into the join, as if they were on this one.
            let beside = match leg {
                Leg::Cross | Leg::KerbBetween => {
                    let cross = leg == Leg::Cross;
                    let (other, near) = if cross {
                        (Leg::KerbBetween, NEAR_SPLIT[1])
                    } else {
                        (Leg::Cross, NEAR_SPLIT[0])
                    };
                    let split = on_lane((cell, strip, other))
                        .filter(|o| o.0 < near)
                        .map(|o| (o.0 - p.at.s, o.1))
                        .collect::<Vec<_>>();
                    let left = lanes.length(p.at.lane()) - p.at.s;
                    let join = on_lane((cell, 1 - strip, other))
                        .filter(|o| {
                            if cross {
                                o.0 > GIVE_WAY
                            } else {
                                p.at.s > GIVE_WAY
                            }
                        })
                        .map(|o| (left - (lanes.length((cell, 1 - strip, other)) - o.0), o.1));
                    split.into_iter().chain(join).collect()
                }
                Leg::Kerb if lanes.streets[&cell].zebra => {
                    let (other, near) = if p.cross {
                        (Leg::KerbBetween, NEAR_SPLIT[1])
                    } else {
                        (Leg::Cross, NEAR_SPLIT[0])
                    };
                    on_lane((cell, strip, other))
                        .filter(|o| o.0 < near)
                        .map(|o| (SPLIT - p.at.s + o.0, o.1))
                        .collect()
                }
                _ => vec![],
            };
            for (d, j) in beside {
                if d > 0.0 || d == 0.0 && j > i {
                    ahead = ahead.min(d);
                }
            }
            // Distance from the person to the start of `lane`.
            let mut start = -p.at.s;
            while start < GAP + SLOW {
                let first = on
                    .get(&lane)
                    .into_iter()
                    .flatten()
                    .filter(|(s, j)| start + s > 0.0 || start + s == 0.0 && *j > i)
                    .map(|(s, _)| start + s)
                    .fold(f32::MAX, f32::min);
                if first < f32::MAX {
                    ahead = ahead.min(first);
                    break;
                }
                start += lanes.length(lane);
                let Some(next) = lanes.next(lane, p.cross) else {
                    break;
                };
                lane = next;
            }
            // The walker is in the way when the next steps lead closer than arm's length.
            let here = p.now.pos.xz();
            let blocked = walker.is_some_and(|w| {
                let now = here.distance(w);
                now < WALKER_CLEAR + 0.7
                    && (1..=5).any(|k| {
                        let step = lanes.onward(p.at, 0.12 * k as f32, p.cross);
                        let d = lanes.pose(step).0.xz().distance(w);
                        d < WALKER_CLEAR && d < now
                    })
            });
            let want = if blocked {
                0.0
            } else {
                p.pace * ((ahead - GAP).min(line) / SLOW).clamp(0.0, 1.0)
            };
            // Stopping is sharper than setting off, so nobody walks into the walker.
            p.speed += (want - p.speed).clamp(-3.0 * ACCEL, ACCEL);
            // Nobody runs over the line they stop at.
            let step = (p.speed * TICK_SECONDS).min(line.max(0.0));
            let was = p.at.lane();
            p.at = lanes.onward(p.at, step, p.cross);
            if p.at.lane() != was {
                p.cross = p.at.leg == Leg::Kerb
                    && lanes.streets[&p.at.cell].zebra
                    && draw(&mut p.chance) < CROSS_SHARE;
            }
            p.before = p.now;
            (p.now.pos, p.now.dir) = lanes.pose(p.at);
            p.now.walk = (p.speed / p.pace).clamp(0.0, 1.0);
            if let Some(r) = person::rig(p.piece) {
                p.now.phase = (p.now.phase + step / r.stride(p.now.walk)).fract();
            }
            let fade = if wanted.contains(&p.who) { FADE } else { -FADE };
            p.now.opacity = (p.now.opacity + fade).clamp(0.0, 1.0);
        }
        self.people
            .retain(|p| p.now.opacity > 0.0 || p.before.opacity > 0.0);
        if self.people.len() >= crowd {
            return;
        }
        let out: HashSet<Townsperson> = self.people.iter().map(|p| p.who).collect();
        for h in self.homes.iter().take(crowd) {
            if out.contains(&h.who) || !settled(h.at.cell) {
                continue;
            }
            let (pos, dir) = self.lanes.pose(h.at);
            let near = |p: &Person| p.now.pos.distance(pos) < 2.0 * GAP;
            if self.people.iter().any(near)
                || walker.is_some_and(|w| w.distance(pos.xz()) < 2.0 * GAP)
            {
                continue;
            }
            let now = Shown {
                pos,
                dir,
                phase: h.phase,
                walk: 1.0,
                opacity: 0.0,
            };
            self.people.push(Person {
                who: h.who,
                piece: h.piece,
                at: h.at,
                speed: h.pace,
                pace: h.pace,
                upper: h.upper,
                lower: h.lower,
                cross: false,
                chance: h.rank,
                now: Shown {
                    opacity: FADE,
                    ..now
                },
                before: now,
            });
        }
    }

    /// One person on one street, for the state's shape in the bridge schema.
    pub fn sample() -> Self {
        let now = Shown {
            pos: Vec3::ZERO,
            dir: Vec2::X,
            phase: 0.0,
            walk: 1.0,
            opacity: 1.0,
        };
        Self {
            people: vec![Person {
                who: Townsperson {
                    cell: Axial::ORIGIN,
                    index: 0,
                },
                piece: PIECES[0],
                at: Place {
                    cell: Axial::ORIGIN,
                    strip: 0,
                    leg: Leg::Kerb,
                    s: 0.0,
                },
                speed: SPEED.0,
                pace: SPEED.0,
                upper: 0,
                lower: 0,
                cross: false,
                chance: 0,
                now,
                before: now,
            }],
            ..default()
        }
    }

    /// `play.folk` in the state JSON.
    pub fn state_json(&self) -> serde_json::Value {
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        let list: Vec<serde_json::Value> = self
            .people
            .iter()
            .map(|p| {
                let (pos, dir, _, opacity) = p.pose(1.0);
                let stride = person::rig(p.piece).map_or(0.0, |r| r.stride(p.now.walk));
                serde_json::json!({
                    "cell": [p.at.cell.q, p.at.cell.r],
                    "home": [p.who.cell.q, p.who.cell.r],
                    "index": p.who.index,
                    "piece": p.piece,
                    "pos": [round(pos.x), round(pos.z)],
                    "dir": [round(dir.x), round(dir.y)],
                    "speed": round(p.speed),
                    "phase": round(p.now.phase),
                    "stride": round(stride),
                    "opacity": round(opacity),
                })
            })
            .collect();
        serde_json::json!({ "people": list.len(), "homes": self.homes.len(), "list": list })
    }
}

/// A person's parent entity: their home tile and their place in its list.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Townsperson {
    pub cell: Axial,
    pub index: usize,
}

pub struct FolkPlugin;

impl Plugin for FolkPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Folk>()
            .add_systems(FixedUpdate, tick)
            .add_systems(Update, (sync, draw_people).chain().after(PlaySystems));
    }
}

/// Follows the view's town tiles.
fn sync(
    active: Res<ActiveScenario>,
    view: Res<PlayView>,
    catalog: Res<PlayCatalog>,
    mut folk: ResMut<Folk>,
) {
    if active.0 != Scenario::Play {
        if !folk.lanes.streets.is_empty() {
            *folk = Folk::default();
        }
        return;
    }
    if !view.is_changed() && !active.is_changed() {
        return;
    }
    if folk.epoch != view.epoch || folk.seed != view.world_seed {
        *folk = Folk {
            epoch: view.epoch,
            seed: view.world_seed,
            ..default()
        };
    }
    let streets: BTreeMap<Axial, Street> = view
        .tiles
        .iter()
        .filter_map(|t| {
            let def = catalog.0.get(&t.tile)?;
            let strips = strips_of(paved_edges(def));
            let street = Street {
                tile: t.tile.clone(),
                rotation: t.rotation,
                level: t.level,
                strips,
                zebra: def.zebra,
            };
            (!street.strips.is_empty()).then_some((t.cell, street))
        })
        .collect();
    if folk.lanes.streets != streets {
        folk.set_streets(streets, view.world_seed);
    }
}

/// The people's fixed tick. The app runs it after the cars', which decides where they may step out.
#[allow(clippy::too_many_arguments)]
pub fn tick(
    active: Res<ActiveScenario>,
    paused: Res<AgentsPaused>,
    rises: Res<PlayRises>,
    walker: Res<WalkerAt>,
    tod: Res<TimeOfDay>,
    config: Res<RenderConfig>,
    mut folk: ResMut<Folk>,
) {
    if active.0 != Scenario::Play || paused.0 || folk.homes.is_empty() && folk.people.is_empty() {
        return;
    }
    let wanted = if kit_ablate().folk {
        0
    } else {
        crowd(folk.homes.len(), config.tier, beam_night(&tod, &config))
    };
    folk.tick(wanted, walker.0, |cell| rises.settled_cell(cell));
}

/// Moves each person's entity between the last two ticks and writes their person word on its parts, with
/// one entity for everyone out whose piece is in the kit.
#[allow(clippy::too_many_arguments)]
fn draw_people(
    mut commands: Commands,
    paused: Res<AgentsPaused>,
    fixed: Res<Time<Fixed>>,
    kit: Option<Res<PlayKit>>,
    folk: Res<Folk>,
    ground: Option<ResMut<WalkGround>>,
    mut drawn: Query<(Entity, &Townsperson, &mut Transform, &Children)>,
    mut tags: Query<&mut MeshTag>,
    mut held: Local<f32>,
) {
    if !paused.0 {
        *held = fixed.overstep_fraction();
    }
    let Some(PlayKit::Ready(pieces)) = kit.as_deref() else {
        return;
    };
    let mut want: HashMap<Townsperson, (&'static str, Transform, u32)> = HashMap::new();
    let mut feet = vec![];
    for p in &folk.people {
        let (pos, dir, word, opacity) = p.pose(*held);
        let facing = Quat::from_rotation_y(dir.x.atan2(dir.y));
        let at = Transform::from_translation(pos).with_rotation(facing);
        if opacity > 0.5 {
            feet.push((p.piece, pos.xz()));
        }
        want.insert(p.who, (p.piece, at, word));
    }
    if let Some(mut ground) = ground {
        ground
            .bypass_change_detection()
            .pose_folk(feet.into_iter(), HALF_WIDTH);
    }
    for (e, who, mut t, children) in &mut drawn {
        let Some((_, at, word)) = want.remove(who) else {
            commands.entity(e).try_despawn();
            continue;
        };
        t.set_if_neq(at);
        for part in children.iter() {
            if let Ok(mut tag) = tags.get_mut(part) {
                tag.set_if_neq(MeshTag::new(word));
            }
        }
    }
    for (who, (piece, at, word)) in want {
        let Some(parts) = pieces.get(piece) else {
            continue;
        };
        commands
            .spawn((who, at, Visibility::default(), SceneEntity))
            .with_children(|c| {
                for part in parts {
                    c.spawn((
                        Mesh3d(part.mesh.clone()),
                        MeshMaterial3d(part.material.clone()),
                        MeshTag::new(word),
                        lod_range(part.lod),
                        Lod(part.lod as u8),
                    ));
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STREET: u8 = 0b001001;
    /// Marks a street with a crossing.
    const ZEBRA: u8 = 1 << 7;
    const JUNCTION: u8 = 0b010101;
    /// The bends: edges 0 and 2, and 0 and 1.
    const WIDE: u8 = 0b000101;
    const SHARP: u8 = 0b000011;

    /// A world of town tiles: (q, r, paved edges, rotation).
    fn world(tiles: &[(i32, i32, u8, u8)]) -> Folk {
        let mut f = Folk::default();
        f.set_streets(streets(tiles), 1);
        f
    }

    fn streets(tiles: &[(i32, i32, u8, u8)]) -> BTreeMap<Axial, Street> {
        tiles
            .iter()
            .map(|&(q, r, paved, rotation)| {
                let street = Street {
                    tile: String::new(),
                    rotation,
                    level: 0,
                    strips: strips_of(paved & 0b111111),
                    zebra: paved & ZEBRA != 0,
                };
                (Axial::new(q, r), street)
            })
            .collect()
    }

    /// A junction with a street on each arm, one arm two streets long.
    fn town() -> Folk {
        world(&[
            (0, 0, JUNCTION, 0),
            (1, 0, STREET, 0),
            (2, 0, STREET, 3),
            (-1, 1, STREET, 2),
            (0, -1, STREET, 1),
        ])
    }

    /// A street into a wide bend, a street, and a sharp bend.
    fn bends() -> Folk {
        world(&[
            (-1, 0, STREET, 0),
            (0, 0, WIDE, 3),
            (1, -1, STREET, 2),
            (2, -2, SHARP, 2),
        ])
    }

    const ALL: usize = usize::MAX;

    fn run(f: &mut Folk, ticks: usize, walker: Option<Vec2>) {
        for _ in 0..ticks {
            f.tick(ALL, walker, |_| true);
        }
    }

    fn lanes_of(l: &Lanes) -> Vec<(Axial, u8, Leg)> {
        let mut out = vec![];
        for (cell, t) in &l.streets {
            for (i, strip) in t.strips.iter().enumerate() {
                let open = |leg| {
                    let e = Lanes::end_arm(*strip, leg).unwrap();
                    !l.joined.contains(&(*cell, (e + t.rotation) % 6))
                };
                let (kerb, shop) = (open(Leg::KerbTurn), open(Leg::ShopTurn));
                for (leg, there) in [
                    (Leg::Kerb, true),
                    (Leg::Shop, true),
                    (Leg::KerbTurn, kerb),
                    (Leg::KerbOut, !kerb),
                    (Leg::ShopTurn, shop),
                    (Leg::ShopOut, !shop),
                ] {
                    if there {
                        out.push((*cell, i as u8, leg));
                    }
                }
            }
        }
        out
    }

    fn assert_apart(f: &Folk, what: &str) {
        for (i, a) in f.people.iter().enumerate() {
            for b in &f.people[..i] {
                let d = a.now.pos.distance(b.now.pos);
                assert!(d > 2.0 * HALF_WIDTH, "{what}: {:?} {:?} {d}", a.at, b.at);
            }
        }
    }

    #[test]
    fn the_town_tiles_have_strips_and_country_roads_have_none() {
        assert_eq!(strips_of(STREET), [[0, 3], [3, 0]]);
        assert_eq!(strips_of(JUNCTION), [[0, 2], [2, 4], [4, 0]]);
        assert_eq!(strips_of(WIDE), [[0, 2], [2, 0]]);
        assert_eq!(strips_of(SHARP), [[0, 1], [1, 0]]);
        assert!(strips_of(0).is_empty());
        assert!(strips_of(1).is_empty());
        let c = PlayCatalog::default().0;
        for t in c.tiles() {
            assert_eq!(
                strips_of(paved_edges(t)).is_empty(),
                paved_edges(t) == 0,
                "{}",
                t.id
            );
        }
        assert_eq!(paved_edges(c.get("town_street").unwrap()), STREET);
        assert_eq!(paved_edges(c.get("town_junction").unwrap()), JUNCTION);
    }

    /// The junction's lanes run where its pavement was measured for them
    /// (`docs/checkpoints/town-junction/handback/measures.json`).
    #[test]
    fn the_junction_lanes_match_the_piece() {
        for (d, r, turn_out, end) in [
            (4.2, 2.295, [1.762, 5.348], [-2.163, 12.146]),
            (4.9, 1.595, [2.369, 5.698], [-1.556, 12.496]),
        ] {
            let len = along_strip([0, 2], false, d, 0.0).0;
            let run = 11.6 - 3.75;
            let arc = r * std::f32::consts::FRAC_PI_3;
            for (s, want) in [
                (0.0, [11.6, d]),
                (run, [3.75, d]),
                (run + arc, turn_out),
                (len, end),
            ] {
                let p = along_strip([0, 2], false, d, s).1;
                assert!(p.distance(want.into()) < 2e-3, "{d} at {s}: {p} {want:?}");
            }
        }
    }

    /// Every lane is followed by one lane and follows one, and its end is the other's start: same point,
    /// same heading.
    #[test]
    fn the_lanes_join_up() {
        for mut f in [
            world(&[(0, 0, STREET, 0)]),
            world(&[(0, 0, JUNCTION, 1)]),
            world(&[(0, 0, WIDE, 4)]),
            world(&[(0, 0, SHARP, 2)]),
            bends(),
            town(),
        ] {
            f.join(&|_| true);
            let l = &f.lanes;
            let all = lanes_of(l);
            let after: BTreeSet<_> = all.iter().map(|x| l.next(*x, false).unwrap()).collect();
            assert_eq!(after, all.iter().copied().collect());
            let place = |(cell, strip, leg), s| Place {
                cell,
                strip,
                leg,
                s,
            };
            for x in all {
                let (end, a) = l.pose(place(x, l.length(x)));
                let (start, b) = l.pose(place(l.next(x, false).unwrap(), 0.0));
                assert!(end.distance(start) < 1e-3, "{x:?}: {end} {start}");
                assert!(a.distance(b) < 1e-3, "{x:?}: {a} {b}");
            }
        }
        // Three arms joined to a street, and one street to the next, counted from both sides.
        let mut f = town();
        f.join(&|_| true);
        assert_eq!(f.lanes.joined.len(), 8);
    }

    /// The heading is the direction of travel, and everyone keeps to the paving with room for a body: off
    /// the kerb, off the threshold, and clear of the rounded end.
    #[test]
    fn the_lanes_stay_in_the_walking_band() {
        for paved in [STREET, JUNCTION] {
            let mut f = world(&[(0, 0, paved, 0)]);
            f.join(&|_| true);
            let l = &f.lanes;
            for (cell, strip, leg) in lanes_of(l) {
                let n = 2000;
                let len = l.length((cell, strip, leg));
                let step = len / n as f32;
                let at = |i| {
                    let s = i as f32 * step;
                    l.pose(Place {
                        cell,
                        strip,
                        leg,
                        s,
                    })
                };
                for i in 0..n {
                    let ((p, d), (q, _)) = (at(i), at(i + 1));
                    let (p, q) = (p.xz(), q.xz());
                    assert!(
                        (q - p - d * step).length() < 0.02 * step + 1e-4,
                        "{leg:?} {i}"
                    );
                    let arms = (0..6).filter(|e| paved >> e & 1 == 1).map(arm);
                    let z = arms
                        .filter(|u| p.dot(*u) > 0.0)
                        .map(|u| p.perp_dot(u).abs())
                        .fold(f32::MAX, f32::min);
                    let corner = paved == JUNCTION && p.length() < 8.0;
                    let shops = if corner { 5.4 } else { 5.2 };
                    if z < f32::MAX {
                        assert!(
                            z - HALF_WIDTH > 3.9 && z + HALF_WIDTH < shops,
                            "{leg:?} z {z}"
                        );
                        let x = (p.length_squared() - z * z).sqrt();
                        let end = Vec2::new((x - 11.8).max(0.0), (z - 4.1).max(0.0));
                        assert!(
                            x < 11.0 || end.length() + HALF_WIDTH < 1.2,
                            "leaves the end at {p}"
                        );
                    }
                }
            }
        }
    }

    /// How far `p` is from the road's centre line on a bend between edges 0 and `b` (`_road_bend.py`): the two
    /// arms in to 6 m and the arc between them.
    fn from_the_road(p: Vec2, b: u8) -> f32 {
        let rho = ROAD_JOINT * (30.0 * f32::from(b)).to_radians().tan();
        let c = Vec2::new(ROAD_JOINT, rho);
        let on_arm = |u: Vec2| (p.dot(u) >= ROAD_JOINT).then(|| p.perp_dot(u).abs());
        let arc = (p.distance(c) - rho).abs();
        let arms = [on_arm(arm(0)), on_arm(arm(b))].into_iter().flatten();
        let between = (p - c).dot(-c) > 0.0 && on_arm(arm(0)).is_none() && on_arm(arm(b)).is_none();
        arms.chain(between.then_some(arc)).fold(f32::MAX, f32::min)
    }

    /// Round both bends everyone faces the way they walk and keeps between the kerb and the shops
    /// (`docs/kit/town-contract.md`, "Bends"): on the sharp inside, by the nearer arm's axis.
    #[test]
    fn the_lanes_follow_the_bends() {
        for (paved, b) in [(WIDE, 2), (SHARP, 1)] {
            let f = world(&[(0, 0, paved, 0)]);
            let l = &f.lanes;
            for (cell, strip, leg) in lanes_of(l) {
                if !matches!(leg, Leg::Kerb | Leg::Shop) {
                    continue;
                }
                let n = 2000;
                let step = l.length((cell, strip, leg)) / n as f32;
                let at = |i| {
                    let s = i as f32 * step;
                    l.pose(Place {
                        cell,
                        strip,
                        leg,
                        s,
                    })
                };
                for i in 0..n {
                    let ((p, d), (q, _)) = (at(i), at(i + 1));
                    let (p, q) = (p.xz(), q.xz());
                    assert!(
                        (q - p - d * step).length() < 0.02 * step + 1e-4,
                        "{paved:b} {strip} {leg:?} {i}"
                    );
                    let inside = strip == 0;
                    let z = if paved == SHARP && inside {
                        p.perp_dot(arm(0)).abs().min(p.perp_dot(arm(1)).abs())
                    } else {
                        from_the_road(p, b)
                    };
                    let want = if leg == Leg::Kerb { LANES[0] } else { LANES[1] };
                    // The sharp corner rounds a little to the outside of the lanes' lines.
                    let over = if paved == SHARP && inside { 0.53 } else { 2e-3 };
                    assert!(
                        z > want - 2e-3 && z < want + over,
                        "{paved:b} {strip} {leg:?} at {p}: {z}"
                    );
                    assert!(
                        z + HALF_WIDTH < 5.36,
                        "{paved:b} {strip} {leg:?} at {p}: {z}"
                    );
                }
            }
        }
    }

    #[test]
    fn people_walk_through_the_bends_and_never_touch() {
        let mut f = bends();
        let mut seen: HashMap<Townsperson, BTreeSet<Axial>> = default();
        for t in 0..9000 {
            f.tick(ALL, None, |_| true);
            if t % 10 == 0 {
                assert_apart(&f, "bends");
                for p in &f.people {
                    seen.entry(p.who).or_default().insert(p.at.cell);
                }
            }
        }
        assert!(seen.values().any(|c| c.len() == 4), "{seen:?}");
    }

    #[test]
    fn people_are_repeatable_and_never_touch() {
        let (mut a, mut b) = (town(), town());
        run(&mut a, 100, None);
        run(&mut b, 100, None);
        assert_eq!(a.people, b.people);
        for mut f in [world(&[(2, -1, STREET, 0)]), town()] {
            let homes = f.homes.len();
            assert_eq!(homes, PER_TILE * f.lanes.streets.len());
            for k in 0..6000 {
                f.tick(ALL, None, |_| true);
                assert_apart(&f, &format!("tick {k}"));
            }
            assert_eq!(f.people.len(), homes);
            assert!(
                f.people
                    .iter()
                    .all(|p| p.speed > 0.3 && p.now.opacity == 1.0)
            );
        }
    }

    /// A town shows all six people, each in several colours that suit them.
    #[test]
    fn everyone_is_seen_in_colours_that_suit_them() {
        let cells: Vec<_> = (0..40).map(|q| (q, 0, STREET, 0)).collect();
        let f = world(&cells);
        for piece in PIECES {
            assert!(person::rig(piece).is_some(), "{piece} has no rig");
            let of = f.homes.iter().filter(|h| h.piece == *piece);
            let worn: HashSet<(u32, u32)> = of.map(|h| (h.upper, h.lower)).collect();
            assert!(worn.len() > 10, "{piece}: {}", worn.len());
            assert!(worn.iter().all(|c| suits(piece, c.0, c.1)), "{piece}");
        }
    }

    /// Between ticks nobody jumps, seams included, and people do visit the tiles next door.
    #[test]
    fn people_walk_from_tile_to_tile() {
        let mut f = town();
        let mut away = 0;
        for _ in 0..2000 {
            f.tick(ALL, None, |_| true);
            for p in &f.people {
                let d = p.now.pos.distance(p.before.pos);
                assert!(d <= SPEED.1 * TICK_SECONDS + 1e-3, "{:?} moved {d}", p.at);
                away += usize::from(p.at.cell != p.who.cell);
            }
        }
        assert!(away > 1000, "{away}");
    }

    /// A walker standing in one lane leaves the other walking.
    #[test]
    fn a_walker_in_one_lane_lets_the_other_pass() {
        const { assert!(WALKER_CLEAR < LANES[1] - LANES[0]) };
        let mut f = world(&[(0, 0, STREET, 0)]);
        run(&mut f, 1, None);
        let w = Vec2::new(2.0, LANES[1]);
        let mut passed = 0;
        for _ in 0..1200 {
            f.tick(ALL, Some(w), |_| true);
            let crossed = |p: &&Person| p.before.pos.x < 2.0 && p.now.pos.x >= 2.0;
            passed += f
                .people
                .iter()
                .filter(|p| p.now.pos.z > 0.0)
                .filter(crossed)
                .count();
        }
        assert!(passed > 0);
    }

    /// Wherever the walker stands on the lanes, turns, corners and seams included, nobody steps into them.
    #[test]
    fn nobody_walks_into_the_walker_anywhere() {
        let mut f = town();
        f.join(&|_| true);
        for (cell, strip, leg) in lanes_of(&f.lanes) {
            let len = f.lanes.length((cell, strip, leg));
            for (part, off) in [(0.2, 0.0), (0.5, 0.3), (0.8, -0.3)] {
                let s = part * len;
                let (at, dir) = f.lanes.pose(Place {
                    cell,
                    strip,
                    leg,
                    s,
                });
                let w = at.xz() + dir.perp() * off;
                let mut f = town();
                for k in 0..500 {
                    f.tick(ALL, Some(w), |_| true);
                    for p in &f.people {
                        let (d, was) = (p.now.pos.xz().distance(w), p.before.pos.xz().distance(w));
                        assert!(
                            d > BODY_RADIUS + HALF_WIDTH || d >= was || k < 8,
                            "{w} tick {k}: {d}"
                        );
                    }
                }
            }
        }
    }

    /// People queue behind the walker, across a seam too, and walk on afterwards.
    #[test]
    fn people_wait_for_the_walker() {
        let mut f = world(&[(0, 0, STREET, 0), (1, 0, STREET, 0)]);
        run(&mut f, 1, None);
        // The kerb lane of the +z pavement, just over the seam, walked toward +x.
        let w = Vec2::new(BORDER + 1.0, LANES[0]);
        run(&mut f, 1500, Some(w));
        let queue: Vec<&Person> = f
            .people
            .iter()
            .filter(|p| p.speed < 0.05 && p.now.pos.x < w.x && p.now.pos.x > w.x - 6.0)
            .collect();
        assert!(queue.len() > 1, "{}", queue.len());
        assert!(queue.iter().any(|p| p.now.pos.x < BORDER));
        assert_apart(&f, "queue");
        run(&mut f, 400, None);
        assert!(f.people.iter().all(|p| p.speed > 0.3));
    }

    /// A tile taken away takes whoever is on it or crossing to it, and they come back at home; a tile that
    /// is still rising is an open end.
    #[test]
    fn nobody_is_left_in_the_air() {
        let two = [(0, 0, STREET, 0), (1, 0, STREET, 0)];
        let mut f = world(&two);
        for _ in 0..1000 {
            f.tick(ALL, None, |c| c == Axial::ORIGIN);
            assert!(f.people.iter().all(|p| p.now.pos.x < 13.0));
        }
        assert_eq!(f.people.len(), PER_TILE);
        for wait in 0..60 {
            run(&mut f, 23, None);
            f.set_streets(streets(&two[..1]), 1);
            for k in 0..40 {
                f.tick(ALL, None, |_| true);
                assert!(f.people.iter().all(|p| p.now.pos.x < 13.0), "{wait} {k}");
                assert_apart(&f, "parted");
            }
            f.set_streets(streets(&two), 1);
        }
        run(&mut f, 600, None);
        assert_eq!(f.people.len(), 2 * PER_TILE);
    }

    #[test]
    fn the_crowd_follows_the_tier_and_the_night() {
        use QualityTier::*;
        assert_eq!(crowd(1000, High, 0.0), 200);
        assert_eq!(crowd(1000, Ultra, 0.0), 200);
        assert_eq!(crowd(1000, Medium, 0.0), 100);
        assert_eq!(crowd(1000, Low, 0.0), 50);
        assert_eq!(crowd(1000, High, 1.0), 60);
        assert_eq!(crowd(12, Low, 0.0), 12);
        let mut f = town();
        run(&mut f, 200, None);
        let all: HashSet<Townsperson> = f.people.iter().map(|p| p.who).collect();
        // Those who leave fade out over a second or so; the rest stay, and the same ones come back.
        f.tick(10, None, |_| true);
        assert_eq!(f.people.len(), all.len());
        for _ in 0..60 {
            f.tick(10, None, |_| true);
        }
        assert_eq!(f.people.len(), 10);
        let first: HashSet<Townsperson> = f.homes.iter().take(10).map(|h| h.who).collect();
        assert!(f.people.iter().all(|p| first.contains(&p.who)));
        run(&mut f, 900, None);
        let back: HashSet<Townsperson> = f.people.iter().map(|p| p.who).collect();
        assert_eq!(back, all);
    }

    /// Cars and people together, as the app ticks them.
    struct Town {
        cars: hex_sim::Simulation,
        folk: Folk,
    }

    impl Town {
        /// Crossings and streets between two junctions with two house clusters each (`hex_sim`'s `zebra.rs`).
        fn new(seed: u64, street: &[&'static str]) -> Self {
            let c = PlayCatalog::default().0;
            let config = hex_sim::SimConfig {
                spawn_per_destination_hz: 0.2,
                ..Default::default()
            };
            let mut cars = hex_sim::Simulation::new(seed, config);
            let n = street.len() as i32;
            let mut tiles: Vec<_> = (0..n).map(|r| (0, r, street[r as usize], 1)).collect();
            tiles.extend([
                (0, n, "town_junction", 0),
                (1, n, "house_cluster", 3),
                (-1, n + 1, "house_cluster", 5),
                (0, -1, "town_junction", 1),
                (-1, -1, "house_cluster", 0),
                (1, -2, "house_cluster", 2),
            ]);
            let mut streets = BTreeMap::new();
            for (q, r, id, rotation) in tiles {
                let (cell, def) = (Axial::new(q, r), c.get(id).unwrap());
                cars.apply_place(cell, def, rotation);
                let strips = strips_of(paved_edges(def));
                if !strips.is_empty() {
                    let street = Street {
                        tile: id.into(),
                        rotation,
                        level: 0,
                        strips,
                        zebra: def.zebra,
                    };
                    streets.insert(cell, street);
                }
            }
            let mut folk = Folk::default();
            folk.set_streets(streets, seed);
            Self { cars, folk }
        }

        fn tick(&mut self, walker: Option<Vec2>) {
            let at = self.folk.at_zebras(walker);
            let people = at.iter().map(|(c, n)| {
                let [waiting, on_road] = *n;
                (*c, hex_sim::AtZebra { waiting, on_road })
            });
            self.cars.zebras_mut().report(&people.collect());
            self.cars.tick();
            let walk = self.cars.zebras().iter().filter(|z| z.1.walk());
            self.folk.let_walk(walk.map(|z| z.0).collect());
            self.folk.tick(ALL, walker, |_| true);
        }

        /// How far `p` is from the nearest car's body.
        fn to_nearest_car(&self, p: Vec2) -> f32 {
            let cars = self.cars.cars().iter().map(|c| c.pose_at(1.0));
            cars.map(|c| {
                let d = p - Vec2::from(c.pos);
                let dir = Vec2::from(c.dir);
                let out = Vec2::new(d.dot(dir).abs() - 2.7, d.perp_dot(dir).abs() - 1.0);
                out.max(Vec2::ZERO).length()
            })
            .fold(f32::MAX, f32::min)
        }
    }

    const CROSSINGS: [&[&str]; 3] = [
        &["town_crossing"],
        &["town_crossing", "town_crossing"],
        &["town_street", "town_crossing", "town_street"],
    ];

    /// People and cars on every kind of town with crossings: nobody is on the road but on a crossing, no car comes
    /// near one who is, nobody touches or jumps, and both sides keep moving.
    #[test]
    fn people_cross_while_cars_wait() {
        for street in CROSSINGS {
            for seed in 1..4 {
                let mut t = Town::new(seed, street);
                let mut waited: HashMap<Townsperson, u32> = default();
                let (mut crossed, mut longest) = (0, 0);
                for k in 0..12_000 {
                    t.tick(None);
                    let what = format!("{street:?} seed {seed} tick {k}");
                    assert_apart(&t.folk, &what);
                    for p in &t.folk.people {
                        let far = p.now.pos.distance(p.before.pos);
                        assert!(
                            far <= SPEED.1 * TICK_SECONDS + 0.02,
                            "{what}: {:?} jumped {far}",
                            p.at
                        );
                        let near = t.to_nearest_car(p.now.pos.xz());
                        assert!(
                            near > HALF_WIDTH + 0.2,
                            "{what}: {:?} {near} from a car",
                            p.at
                        );
                        let wait = waited.entry(p.who).or_default();
                        *wait = if p.speed < 0.02 { *wait + 1 } else { 0 };
                        longest = longest.max(*wait);
                        let s = p.at.s;
                        let half = CROSS_LEN / 2.0;
                        let step = p.speed * TICK_SECONDS;
                        crossed +=
                            u32::from(p.at.leg == Leg::Cross && s >= half && s - step < half);
                    }
                }
                assert!(crossed > 12, "{street:?} {seed}: {crossed} crossed");
                assert!(longest < 1200, "{street:?} {seed}: stood {longest}");
                assert!(
                    t.cars.departures() > 40,
                    "{street:?} {seed}: {}",
                    t.cars.departures()
                );
            }
        }
    }

    /// The same town and seed give the same people and cars.
    #[test]
    fn a_crossing_is_repeatable() {
        let go = || {
            let mut t = Town::new(2, CROSSINGS[1]);
            (0..3000).for_each(|_| t.tick(None));
            let cars: Vec<_> = t
                .cars
                .cars()
                .iter()
                .map(|c| (c.id(), c.distance()))
                .collect();
            (t.folk.people, cars)
        };
        let (a, b) = (go(), go());
        assert!(a == b);
    }

    /// The player on foot: cars stop while they stand on the bars or wait at the kerb, and nobody walks into them
    /// wherever they stand on the crossing.
    #[test]
    fn the_walker_is_let_over_and_never_walked_into() {
        let cell = Axial::ORIGIN;
        for (x, z) in [
            (0.0, 0.0),
            (-0.75, 1.5),
            (0.75, 3.6),
            (-0.75, 3.6),
            (-0.75, -3.6),
            (-1.0, -4.0),
            (-1.3, -4.2),
        ] {
            let mut t = Town::new(3, CROSSINGS[0]);
            (0..200).for_each(|_| t.tick(None));
            let w = to_world(cell, 1, Vec2::new(x, z));
            let (mut held, mut walk) = (0, 0);
            for k in 0..3000 {
                t.tick(Some(w));
                assert_apart(&t.folk, "walker");
                let zebra = t.cars.zebras().get(cell).unwrap();
                held += u32::from(zebra.held());
                walk += u32::from(zebra.walk());
                for p in &t.folk.people {
                    let (d, was) = (p.now.pos.xz().distance(w), p.before.pos.xz().distance(w));
                    assert!(
                        d > BODY_RADIUS + HALF_WIDTH || d >= was || k < 20,
                        "{x} {z} tick {k}: {:?} {d}",
                        p.at
                    );
                }
                if k > 200 && z.abs() < 3.0 {
                    assert!(
                        zebra.held() && t.to_nearest_car(w) > 1.0,
                        "{x} {z} tick {k}"
                    );
                }
            }
            assert!(held > 300 && walk > 100, "{x} {z}: held {held} walk {walk}");
        }
    }

    /// The crossing lanes run where the contract puts them, clear of the beacons, and turn into each other's.
    #[test]
    fn the_crossing_lanes_join_the_kerb_lanes() {
        let f = world(&[(0, 0, STREET | ZEBRA, 0)]);
        let l = &f.lanes;
        for strip in 0..2u8 {
            let at = |leg, s| {
                l.pose(Place {
                    cell: Axial::ORIGIN,
                    strip,
                    leg,
                    s,
                })
            };
            let far = |leg, s| {
                l.pose(Place {
                    cell: Axial::ORIGIN,
                    strip: 1 - strip,
                    leg,
                    s,
                })
            };
            for (a, b) in [
                (at(Leg::Kerb, SPLIT), at(Leg::Cross, 0.0)),
                (at(Leg::Kerb, SPLIT), at(Leg::KerbBetween, 0.0)),
                (at(Leg::KerbBetween, BETWEEN), at(Leg::KerbAfter, 0.0)),
                (at(Leg::Cross, CROSS_LEN), far(Leg::KerbAfter, 0.0)),
            ] {
                assert!(
                    a.0.distance(b.0) < 1e-3 && a.1.distance(b.1) < 1e-3,
                    "{a:?} {b:?}"
                );
            }
            let n = 1000;
            for i in 0..n {
                let step = CROSS_LEN / n as f32;
                let ((p, d), (q, _)) = (
                    at(Leg::Cross, i as f32 * step),
                    at(Leg::Cross, (i + 1) as f32 * step),
                );
                assert!(
                    ((q - p).xz() - d * step).length() < 0.02 * step + 1e-4,
                    "{i}"
                );
                assert!((q.y - p.y).abs() < 0.03, "{i}: a step of {}", q.y - p.y);
                for post in [Vec2::new(-2.65, 3.62), Vec2::new(2.65, -3.62)] {
                    assert!(p.xz().distance(post) > 0.15 + HALF_WIDTH + 0.1);
                }
            }
            let (p, _) = at(Leg::Cross, WAIT_S);
            assert!(
                (p.z.abs() - WAIT_Z).abs() < 1e-3 && (p.x.abs() - CROSS_X).abs() < 1e-3,
                "{p}"
            );
        }
    }

    /// A crossing taken away takes whoever is on it, and one with no cars about still lets people over.
    #[test]
    fn a_crossing_that_goes_leaves_nobody_on_the_road() {
        let mut t = Town::new(1, CROSSINGS[0]);
        while !t
            .folk
            .people
            .iter()
            .any(|p| p.at.leg == Leg::Cross && p.at.s > 3.0)
        {
            t.tick(None);
        }
        let mut streets = t.folk.lanes.streets.clone();
        streets.remove(&Axial::ORIGIN);
        t.cars.apply_bulldoze(Axial::ORIGIN);
        t.folk.set_streets(streets, 1);
        for _ in 0..200 {
            t.tick(None);
            assert!(t.folk.people.iter().all(|p| p.at.leg != Leg::Cross));
        }
    }
}
