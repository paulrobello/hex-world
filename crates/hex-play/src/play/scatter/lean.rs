//! Trees that lean one way under a wide crown (the swamp's weeping willows, owner WLR1, WLQ1 to WLQ4). A
//! footprint is a disc round the trunk, which says nothing of a crown that hangs over one side, so these
//! carry their crown's outline and how low its curtains hang. Their rule comes last on its tile, so it moves
//! no other piece, and it throws many darts instead: a crown fits only in some places, most of them turned
//! one way.

use bevy::prelude::*;
use hex_core::TileDef;

use super::super::{APOTHEM, grass::cos_sin_deg};
use super::layout::{Instance, hex_reach};
use super::surface::Surface;
use super::tables::footprint;

/// A leaning piece's crown in the piece frame (x, z), before its yaw and scale; it leans along +x.
#[derive(Clone, Copy, Debug)]
pub struct Leaning {
    /// The crown's outline over every LOD, a convex 12-gon (`crowns_match_the_kit`).
    pub crown: [[f32; 2]; 12],
    /// How low its curtains hang over its foot (m): `(from x, height)`, rising in x (`floor` in
    /// `scripts/blender/kit/tree_willow*.py`).
    pub hem: &'static [(f32, f32)],
}

/// Dart throws per wanted leaning tree before it is left out.
pub(super) const LEAN_ATTEMPTS: u32 = 3000;

/// The crown at rest keeps this far (m) inside the hex border. A strong gust moves the longest tips further than this,
/// so they can touch a raised neighbour's cliff for a moment.
pub const CROWN_BORDER: f32 = 0.25;

/// How far (m) a curtain's tips stay over the ground and the water.
pub const HEM_GAP: f32 = 0.03;

/// The most a tree's lean turns off the straight way to its pool, as the tangent of the angle (about 17 degrees).
const AIM: f32 = 0.3;

/// The share of a dead tree's own crown a leaning crown keeps out of.
const BARE_CROWN: f32 = 0.8;

const WILLOW: Leaning = Leaning {
    crown: [
        [6.55, 1.47],
        [5.09, 3.99],
        [3.45, 4.94],
        [0.20, 4.94],
        [-2.53, 3.36],
        [-3.82, 1.14],
        [-3.82, 0.63],
        [-0.98, -4.29],
        [0.89, -5.37],
        [1.34, -5.37],
        [6.36, -2.47],
        [6.55, -2.14],
    ],
    hem: &[(-99.0, 0.72), (2.4, 0.08), (5.6, 0.40)],
};
const WILLOW_B: Leaning = Leaning {
    crown: [
        [4.16, 0.73],
        [2.81, 3.07],
        [2.10, 3.48],
        [-0.61, 3.48],
        [-2.55, 2.37],
        [-3.56, 0.61],
        [-3.56, 0.15],
        [-1.59, -3.27],
        [-0.57, -3.86],
        [0.96, -3.86],
        [3.83, -2.20],
        [4.16, -1.62],
    ],
    hem: &[(-99.0, 0.72), (1.8, 0.12)],
};

/// The crown of `piece`, or `None` for a piece whose footprint says enough.
pub fn leaning(piece: &str) -> Option<&'static Leaning> {
    match piece {
        "tree_willow" => Some(&WILLOW),
        "tree_willow_b" => Some(&WILLOW_B),
        _ => None,
    }
}

/// The unit direction a tree at `p` leans in, from its yaw draw `u` in [0, 1): over the nearest still pool,
/// or any way on a tile without one. Arithmetic and `sqrt` alone, so native and wasm agree.
pub(super) fn lean_dir(def: &TileDef, p: Vec2, u: f32) -> Vec2 {
    let past = |at: [f32; 2], r: f32| p.distance(Vec2::from(at)) - r;
    let pool = def
        .pools
        .iter()
        .min_by(|a, b| past(a.at, a.radius).total_cmp(&past(b.at, b.radius)));
    match pool {
        Some(d) => {
            let to = (Vec2::from(d.at) - p).normalize_or(Vec2::X);
            (to + AIM * (2.0 * u - 1.0) * to.perp()).normalize()
        }
        None => cos_sin_deg(u * 360.0),
    }
}

impl Leaning {
    /// The piece-frame point `q` (x, z) of a tree at `p` leaning along `dir`, `scale` times its size.
    pub fn place(p: Vec2, dir: Vec2, scale: f32, q: Vec2) -> Vec2 {
        p + scale * (q.x * dir + q.y * dir.perp())
    }

    /// The height its curtains keep over its foot at `x`.
    pub fn hem_at(&self, x: f32) -> f32 {
        self.hem
            .iter()
            .rfind(|(from, _)| x >= *from)
            .map_or(0.0, |&(_, h)| h)
    }

    /// Whether the crown of a tree at `p`, standing at height `y`, fits there at any scale from `lo` to `hi`: wholly
    /// inside the tile, clear of the bare crowns of `others`, and its curtains over the ground and the pools.
    pub(super) fn fits(
        &self,
        def: &TileDef,
        surface: &Surface,
        others: &[Instance],
        (p, y): (Vec2, f32),
        dir: Vec2,
        (lo, hi): (f32, f32),
    ) -> bool {
        let rim = self.crown.map(|q| Self::place(p, dir, hi, Vec2::from(q)));
        if rim.iter().any(|q| hex_reach(*q) > APOTHEM - CROWN_BORDER) {
            return false;
        }
        let bare = |i: &Instance| {
            let crown = footprint(i.piece(def.props.scatter[i.rule as usize].piece.as_str())).crown;
            crown > 0.0 && inside(&rim, i.pos.xz()) < BARE_CROWN * crown * i.scale
        };
        if others.iter().any(bare) {
            return false;
        }
        let water = def.pools.iter().map(|d| d.waterline).reduce(f32::max);
        (1..=6).all(|k| {
            self.crown.iter().all(|c| {
                let q = Vec2::from(*c) * (k as f32 / 6.0);
                [lo, hi].into_iter().all(|s| {
                    let at = Self::place(p, dir, s, q);
                    let ground = surface.at(at.x, at.y).map_or(0.0, |(h, _)| h);
                    let under = water.map_or(ground, |w| ground.max(w));
                    under + HEM_GAP <= y + s * self.hem_at(q.x)
                })
            })
        })
    }
}

/// How far (m) `p` lies outside the convex outline `rim`, negative inside.
fn inside(rim: &[Vec2; 12], p: Vec2) -> f32 {
    let edges = || (0..12).map(|k| (rim[k], rim[(k + 1) % 12]));
    let sides = |s: f32| edges().all(|(a, b)| s * (b - a).perp_dot(p - a) >= 0.0);
    if sides(1.0) || sides(-1.0) {
        return -1.0;
    }
    edges()
        .map(|(a, b)| {
            let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-9)).clamp(0.0, 1.0);
            p.distance(a + t * (b - a))
        })
        .fold(f32::MAX, f32::min)
}
