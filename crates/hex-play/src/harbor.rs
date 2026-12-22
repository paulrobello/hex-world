//! The harbour tile's works at runtime (owner answers 2026-12-21, `docs/review/2026-12-20-owner-queue.md`
//! HQ1, HQ3, HQ4): where boats may sail and moor, where the basin water lies calm, and where birds
//! perch. Pure functions of the tile frame, no Bevy systems.
//!
//! The works are the `harbor` ground hero at the tile origin (yaw 0), built by
//! `scripts/blender/kit/_harbor.py` in its coast frame (s, a): s seaward along the straight beach's
//! normal, a along the coast toward edge 5. In rotation-0 tile-local runtime XZ (Blender (x, y, z)
//! exports as (x, z, -y)) that is s = 0.866 x + 0.5 z and a = 0.5 x - 0.866 z, and s is
//! [`crate::water::tiles::Coastline::seaward`] of the tile's straight coast at every rotation.
//!
//! - **Keep-out (HQ4).** [`HarborWorks::keeps_out`]: the quay and apron (s below the quay face), the
//!   breakwater's whole disc and the slipway, each with a margin. It is a convex envelope rather than
//!   the thin walls, so a sailing route's [`crate::boats::plan::SAIL_CLEAR`] disc, sampled at 12 rim
//!   points, cannot straddle the breakwater head between samples. The basin lies inside it, so no
//!   route enters the basin either.
//! - **Berths (HQ4).** [`BERTHS`]: a sailing boat in the basin at `anchor-prop-1` and a rowing boat
//!   alongside the jetty's seaward end. The jetty end's `anchor-prop-0` (0.6 m past the jetty, 1.4 m
//!   short of the breakwater's inner face) has room for no hull, so the rowing berth lies 2.25 m from
//!   it, the nearest pose with 0.2 m clear of the jetty and the wall.
//! - **Calm (HQ3).** [`calm`]: 1 over the basin inside the breakwater's inner face, easing to 0
//!   under the breakwater (hidden by its stone) and across the mouth, so the open sea outside the
//!   wall keeps its full waves and every tile edge is 0.
//! - **Perches (HQ1).** [`perches`]: the bollard tops and the store's ridge, in the tile frame. The
//!   store is the shared `house_cottage_b`, so its ridge belongs to the harbour's list and never to
//!   the cottage piece, which stands in inland tiles too.
use bevy::math::{Quat, Vec2, Vec3};

/// The harbour piece and tile id.
pub const PIECE: &str = "harbor";

/// `_harbor.py`: the quay face (s), the apron and walkway top over the tile (m).
pub const QS: f32 = 5.0;
pub const QT: f32 = 0.3;
/// `_harbor.py`: the breakwater's centre (s, a), centreline radius and half width, and its end
/// angle (radians from +a toward +s).
pub const BREAK_CENTRE: (f32, f32) = (QS, -1.0);
pub const RB: f32 = 6.2;
pub const HW: f32 = 1.2;
pub const THETA_END: f32 = 130.0 * std::f32::consts::PI / 180.0;
/// `_harbor.py`: the slipway (a from, a to, seaward end s).
pub const SLIPWAY: (f32, f32, f32) = (-12.6, -9.4, 7.5);
/// `_harbor.py`: the jetty's half width (with the planks' 0.04 m overhang) and its seaward end (s).
pub const JETTY: (f32, f32) = (0.94, 8.5);
/// `_harbor.py` `BOLLARDS`: on the quay edge at these a, 0.55 m behind the face ...
pub const QUAY_BOLLARDS: [f32; 5] = [-7.5, -1.6, 1.9, 8.0, 12.0];
/// ... and on the breakwater walk at these angles (degrees), 0.5 m out from its inner face.
pub const BREAK_BOLLARDS: [f32; 2] = [52.0, 98.0];
/// `_harbor.py` bollard profile: the cap's top over the walk (m).
pub const BOLLARD_TOP: f32 = 0.55;
/// `_harbor.py` sockets in (s, a) and yaw (degrees, Blender, about +z).
pub const ANCHOR_PROP_0: (f32, f32) = (J_END_SOCKET, 0.0);
pub const ANCHOR_PROP_1: (f32, f32) = (QS + 1.6, -6.8);
const J_END_SOCKET: f32 = 8.5 + 0.6;

/// Margin (m) the sailing keep-out adds round the works: the sea_water test samples a route's disc
/// at 12 rim points, and the envelope must be wider than the gap between two of them.
pub const KEEP_MARGIN: f32 = 1.0;
/// The calm's angular fade (degrees from +a toward +s about the breakwater's centre) past the
/// mouth, which spans the head's 130 degrees to the quay face's 180: full calm to the first, none
/// from the second (that side lies under the quay and apron).
pub const MOUTH_FADE: (f32, f32) = (185.0, 205.0);
/// How much of the open sea's waves, swash and wave foam the basin keeps at full calm (owner HQ3 O1:
/// calmer, not still).
pub const CALM_KEEP: f32 = 0.25;

/// The store on the harbour tile: `house_cottage_b` at `data/tiles/harbor.ron`'s hero placement.
pub const STORE: StorePlacement = StorePlacement {
    piece: "house_cottage_b",
    at: (4.054, -7.821),
    yaw_deg: 30.0,
    y: 0.3,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StorePlacement {
    pub piece: &'static str,
    pub at: (f32, f32),
    pub yaw_deg: f32,
    pub y: f32,
}

/// `house_cottage_b`'s ridge (`_house_slate.py`, LOD0): the slate ridge's top line runs along the
/// piece's z at x 0, between the stacks at z +-2.65 (each 0.9 m long, so clear inside |z| 2.2),
/// measured against the GLB (`store_ridge_perches_sit_on_the_cottage_ridge`).
pub const STORE_RIDGE_Y: f32 = 4.28;
/// Ridge perch z on the store: five between the stacks, 0.9 m apart (a starling at 4x is 0.79 m
/// long and sits across the ridge).
pub const STORE_RIDGE_Z: [f32; 5] = [-1.8, -0.9, 0.0, 0.9, 1.8];

/// Tile-local runtime XZ (rotation 0) of the coast frame point (s, a).
pub fn local(s: f32, a: f32) -> Vec2 {
    let (c, h) = (30f32.to_radians().cos(), 0.5);
    // Blender (x, y) = s N + a T with N (cos30, -sin30), T (sin30, cos30); runtime z = -y.
    let x = s * c + a * h;
    let y = -s * h + a * c;
    Vec2::new(x, -y)
}

/// The coast frame (s, a) of tile-local runtime XZ (rotation 0).
pub fn coast(p: Vec2) -> (f32, f32) {
    let c = 30f32.to_radians().cos();
    (c * p.x + 0.5 * p.y, 0.5 * p.x - c * p.y)
}

/// A berth: where a boat of `kind` lies in the basin, its origin (s, a) and its bow's heading in the
/// coast frame (degrees from +s toward +a).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Berth {
    pub sailing: bool,
    pub at: (f32, f32),
    pub heading_deg: f32,
    /// The socket it answers (`anchor-prop-<n>`).
    pub socket: u8,
}

/// The harbour's berths, sailing first: the sailing boat lies along the basin at `anchor-prop-1`
/// (bow toward +a, the socket's yaw 60 in Blender), 0.7 m off the socket so the hull keeps 0.25 m
/// from the steps and the wall; the rowing boat lies alongside the jetty's seaward end, bow out.
pub const BERTHS: [Berth; 2] = [
    Berth {
        sailing: true,
        at: (7.2, -6.4),
        heading_deg: 90.0,
        socket: 1,
    },
    Berth {
        sailing: false,
        at: (7.9, -1.9),
        heading_deg: 0.0,
        socket: 0,
    },
];

impl Berth {
    /// Its origin and unit heading in tile-local runtime XZ (rotation 0).
    pub fn local(&self) -> (Vec2, Vec2) {
        let (s, a) = self.at;
        let h = self.heading_deg.to_radians();
        let tip = local(s + h.cos(), a + h.sin());
        let p = local(s, a);
        (p, (tip - p).normalize())
    }
}

/// The works in a tile's frame: answers in (s, a).
pub struct HarborWorks;

impl HarborWorks {
    /// Whether (s, a) lies on or within [`KEEP_MARGIN`] of the works, the basin included: no
    /// sailing route goes there.
    pub fn keeps_out(s: f32, a: f32) -> bool {
        let m = KEEP_MARGIN;
        let (cs, ca) = BREAK_CENTRE;
        let r = ((s - cs).powi(2) + (a - ca).powi(2)).sqrt();
        s < QS + m
            || r < RB + HW + m
            || ((SLIPWAY.0 - m..=SLIPWAY.1 + m).contains(&a) && s < SLIPWAY.2 + m)
    }

    /// Whether (s, a) is solid works, where a hull must not lie: the quay, the breakwater and its
    /// head, the jetty, the steps and the slipway.
    pub fn solid(s: f32, a: f32) -> bool {
        let (cs, ca) = BREAK_CENTRE;
        let (ds, da) = (s - cs, a - ca);
        let r = (ds * ds + da * da).sqrt();
        let th = ds.atan2(da);
        let head = (cs + RB * THETA_END.sin(), ca + RB * THETA_END.cos());
        s < QS
            || ((0.0..=THETA_END).contains(&th) && (RB - HW..=RB + HW).contains(&r))
            || ((s - head.0).powi(2) + (a - head.1).powi(2)).sqrt() <= HW
            || (s < JETTY.1 && a.abs() < JETTY.0)
            || (s < QS + 1.0 && (-5.8..=-2.5).contains(&a))
            || ((SLIPWAY.0..=SLIPWAY.1).contains(&a) && s < SLIPWAY.2)
    }
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The basin's calm at (s, a) in [0, 1]. Behind the breakwater (0 to 130 degrees round from its
/// root) it is 1 inside the inner face and eases to 0 under the stone at the outer face. Across the
/// mouth (130 to 180 degrees, between the head and the quay, where the sailing berth lies) it holds
/// to the breakwater's centreline radius and eases out 1 m past its outer radius. The open sea
/// outside the wall keeps its full waves. The calm reaches at most 8.4 m from the breakwater's
/// centre, and the harbour tile's nearest edge (edge 1, toward 120 degrees) lies 9.03 m from it,
/// so every tile edge is 0 and neighbours agree.
pub fn calm(s: f32, a: f32) -> f32 {
    let (cs, ca) = BREAK_CENTRE;
    let (ds, da) = (s - cs, a - ca);
    let r = (ds * ds + da * da).sqrt();
    let mut th = ds.atan2(da).to_degrees();
    if th < -90.0 {
        th += 360.0;
    }
    let mouth = smoothstep(THETA_END.to_degrees(), THETA_END.to_degrees() + 20.0, th);
    let start = RB - HW + HW * mouth;
    let end = RB + HW + mouth;
    let radial = 1.0 - smoothstep(start, end, r);
    let side = 1.0 - smoothstep(MOUTH_FADE.0, MOUTH_FADE.1, th);
    (radial * side).clamp(0.0, 1.0)
}

/// The perches of the harbour tile, tile-local runtime XZ at rotation 0 (the harbour hero stands at
/// the origin with yaw 0, so this is also its piece frame): each bollard's cap top, then the store's
/// ridge between its stacks.
/// The level direction a gull perched on the harbour faces (tile-local, rotation 0): seaward, +s of
/// the coast frame, which is the store's +x (its door to the sea, yaw 30), across its ridge.
pub fn seaward() -> Vec3 {
    let d = local(1.0, 0.0) - local(0.0, 0.0);
    Vec3::new(d.x, 0.0, d.y)
}

pub fn perches() -> Vec<Vec3> {
    let mut out: Vec<Vec3> = QUAY_BOLLARDS
        .iter()
        .map(|&a| {
            let p = local(QS - 0.55, a);
            Vec3::new(p.x, QT + BOLLARD_TOP, p.y)
        })
        .collect();
    let (cs, ca) = BREAK_CENTRE;
    for deg in BREAK_BOLLARDS {
        let (sin, cos) = deg.to_radians().sin_cos();
        let r = RB - HW + 0.5;
        let p = local(cs + r * sin, ca + r * cos);
        out.push(Vec3::new(p.x, QT + BOLLARD_TOP, p.y));
    }
    let yaw = Quat::from_rotation_y(-STORE.yaw_deg.to_radians());
    let at = Vec3::new(STORE.at.0, STORE.y, STORE.at.1);
    out.extend(
        STORE_RIDGE_Z
            .iter()
            .map(|&z| at + yaw * Vec3::new(0.0, STORE_RIDGE_Y, z)),
    );
    out
}

/// The coast frame (s, a) of world-oriented offset `d` from the centre of a harbour tile placed at
/// `rotation`.
pub fn tile_coast(rotation: u8, d: Vec2) -> (f32, f32) {
    let l = hex_render::kit_runtime::piece_rotation(rotation).inverse() * Vec3::new(d.x, 0.0, d.y);
    coast(Vec2::new(l.x, l.z))
}

/// World-oriented offset from the tile centre of tile-local `p` (rotation 0) on a tile at
/// `rotation`.
pub fn tile_offset(rotation: u8, p: Vec2) -> Vec2 {
    let w = hex_render::kit_runtime::piece_rotation(rotation) * Vec3::new(p.x, 0.0, p.y);
    Vec2::new(w.x, w.z)
}

#[cfg(test)]
mod tests;
