//! Boats in `scenario=play` (owner D4, 2026-10-20): rowing boats on the rivers and sailing boats on
//! the sea, some moored at a landing stage or anchored off a beach. [`plan`] decides them and moves
//! them on the fixed tick; this module keeps them in step with the view, draws them riding the
//! water surface, swings their oars and sails, tells the walker where they are and the water where
//! not to draw.
//!
//! - **Derived.** The plan is rebuilt from the view's water tiles (and bridges) and the world seed
//!   when either changes, and never saved: a loaded world starts its boats afresh.
//! - **Riding the water.** A boat stands on the water surface at its hull: the water's Gerstner
//!   sum (a CPU port of `water_common.wesl`, damped as `wave_atten`) and the beach swash, on the
//!   water clock ([`WaterClock`]), heaved to the mean of four hull samples and pitched and rolled
//!   to their slope. Rivers are flat. The water also drops its surface inside each hull
//!   ([`hex_render::water::WaterParams::hulls`]), so swell never shows through the floor.
//! - **Parts.** The oars and sails are part nodes (`hex_assets::part_of`) drawn at
//!   `placement * node * swing`: oars stroke with the boat's stroke phase (sweep ±35°, the blade
//!   buried 4.3° on the drive and lifted 6° on the recovery) or trail (80° aft, 5° up) while moored
//!   or passing a mooring; the sails swing to leeward by half the angle between the wind and the
//!   heading (main up to 70°, jib 45°), and the sailing boat heels a little to leeward.
//! - **Walker.** Each drawn boat blocks as `boat` by its collider footprint, the landing stage's
//!   deck is ground ([`WalkGround::pose_boats`]) and its bollards block as `stage`.
//! - **The player's boat.** [`player`] steers one, kept here beside the plan. It is drawn, clipped,
//!   lit and heard like the others under its own id, and it always has one of the clip's hulls.
//! - **Lamps.** At night each boat shows a lamp rig parented to its hull ([`lamps`]).
use std::collections::{BTreeMap, HashMap, HashSet};

use bevy::{
    gltf::{Gltf, GltfMesh, GltfNode},
    prelude::*,
};
use hex_assets::part_of;
use hex_core::Axial;

pub mod lamps;
pub mod plan;
pub mod player;
pub mod smoke;

use player::{PLAYER_BOAT, PlayerBoat, SHIP, Waters};

use plan::{BoatCue, BoatKind, BoatPlan, Motion, TICK_SECONDS};

use crate::{
    boids::plan::cell_at,
    play::{PlayCatalog, PlayKit, PlaySystems, PlayView, packs::PlayPacks, rise::PlayRises},
    walk::WalkGround,
    water::{
        HULL_SLOTS, MAX_HULLS, WASH_AMP, WaterClock, WaterField, WaterMaterial, WaterSample,
        tiles::WATER_Y, tiles::water_kind,
    },
};
use hex_render::{
    ActiveScenario, AgentsPaused, Scenario, SceneEntity,
    kit_material::{KitMaterial, build_material, slot_requests},
    scene::{Lod, lod_range},
};

/// The landing stage piece.
pub const STAGE_PIECE: &str = "landing_stage";

/// Stations along each hull in [`HULL_SECTIONS`], from [`hull_span`]'s stern to its bow.
pub const HULL_STATIONS: usize = 17;
/// The heights over a boat's origin (m) each section is measured at.
pub const HULL_HEIGHTS: [f32; 4] = [-0.1, 0.0, 0.15, 0.4];
/// Water this far (m) over a boat's origin is over its sheer.
pub const HULL_TOP: f32 = 0.6;

/// Each hull's half breadth (m) at [`HULL_HEIGHTS`], station by station, the rowing boat's then the
/// sailing boat's: 12 mm inside the planking (`the_hull_sections_follow_the_planking`). The water
/// draws nothing in them (`water.wesl` `HULL_SECTIONS`, the same numbers).
pub const HULL_SECTIONS: [[f32; 4]; 2 * HULL_STATIONS] = [
    [0.018, 0.193, 0.323, 0.388],
    [0.018, 0.246, 0.398, 0.464],
    [0.018, 0.296, 0.460, 0.529],
    [0.018, 0.350, 0.512, 0.586],
    [0.018, 0.385, 0.549, 0.626],
    [0.018, 0.418, 0.580, 0.659],
    [0.018, 0.439, 0.598, 0.677],
    [0.018, 0.447, 0.603, 0.682],
    [0.018, 0.443, 0.596, 0.674],
    [0.018, 0.417, 0.564, 0.639],
    [0.018, 0.372, 0.516, 0.587],
    [0.018, 0.317, 0.458, 0.524],
    [0.018, 0.254, 0.385, 0.449],
    [0.018, 0.179, 0.298, 0.370],
    [0.018, 0.109, 0.216, 0.288],
    [0.000, 0.050, 0.123, 0.196],
    [0.000, 0.018, 0.026, 0.088],
    [0.205, 0.343, 0.458, 0.552],
    [0.258, 0.421, 0.539, 0.642],
    [0.314, 0.493, 0.616, 0.725],
    [0.360, 0.545, 0.684, 0.795],
    [0.401, 0.587, 0.735, 0.848],
    [0.440, 0.623, 0.779, 0.890],
    [0.457, 0.639, 0.797, 0.907],
    [0.466, 0.644, 0.800, 0.909],
    [0.460, 0.633, 0.783, 0.889],
    [0.425, 0.591, 0.735, 0.836],
    [0.382, 0.537, 0.675, 0.769],
    [0.332, 0.477, 0.594, 0.684],
    [0.258, 0.397, 0.494, 0.583],
    [0.186, 0.304, 0.401, 0.479],
    [0.082, 0.212, 0.294, 0.372],
    [0.028, 0.112, 0.183, 0.257],
    [0.028, 0.030, 0.073, 0.133],
];

/// Where along the bow (m) a hull's sections start and end.
pub fn hull_span(kind: BoatKind) -> (f32, f32) {
    match kind {
        BoatKind::Rowing => (-1.6, 1.6),
        BoatKind::Sailing => (-2.32, 2.16),
        BoatKind::Ship => (-8.1, 8.09),
    }
}

/// Whether the water leaves out `p`, in the boat's own frame: `inside_hull` in `water.wesl`.
pub fn hull_holds(kind: BoatKind, p: Vec3) -> bool {
    // The ship's deck is closed and stands over the swell (`no_sea_shows_on_the_floor`).
    if kind == BoatKind::Ship {
        return false;
    }
    let (stern, bow) = hull_span(kind);
    let u = (p.x - stern) / (bow - stern) * (HULL_STATIONS - 1) as f32;
    if !(0.0..(HULL_STATIONS - 1) as f32).contains(&u) || p.y >= HULL_TOP {
        return false;
    }
    let first = if kind == BoatKind::Rowing {
        0
    } else {
        HULL_STATIONS
    };
    let k = first + u as usize;
    let at = |i: usize| {
        HULL_SECTIONS[k][i] + (HULL_SECTIONS[k + 1][i] - HULL_SECTIONS[k][i]) * u.fract()
    };
    let [h0, h1, h2, h3] = HULL_HEIGHTS;
    let part = |a: f32, b: f32| ((p.y - a) / (b - a)).clamp(0.0, 1.0);
    let mut w = at(0) * part(2.0 * h0 - h1, h0);
    w += (at(1) - at(0)) * part(h0, h1);
    w += (at(2) - at(1)) * part(h1, h2);
    w += (at(3) - at(2)) * part(h2, h3);
    p.z.abs() < w
}

/// A drawn hull's two vectors for the water ([`hex_render::water::WaterParams::hulls`]).
fn hull_clip(kind: BoatKind, tr: &Transform) -> [Vec4; 2] {
    let fwd = tr.rotation * Vec3::X;
    let h = Vec2::new(fwd.x, fwd.z).normalize_or(Vec2::X);
    let pitch = fwd.y.clamp(-1.0, 1.0).asin();
    let roll = (-(tr.rotation * Vec3::Z).y / pitch.cos())
        .clamp(-1.0, 1.0)
        .asin();
    let kind = if kind == BoatKind::Rowing { 0.0 } else { 1.0 };
    [
        Vec4::new(tr.translation.x, tr.translation.z, h.x, h.y),
        Vec4::new(kind, pitch, tr.translation.y, roll),
    ]
}

/// The player's ship under way, in a hull's place: the water draws her wash instead of leaving her
/// out (`ship_wash` in `water.wesl`): kind 2, her speed as a share of full, astern below 0, and the
/// curve of her track (1/m, + to starboard).
fn ship_wash(b: &PlayerBoat, tr: &Transform) -> [Vec4; 2] {
    let full = player::handling(b.kind).ahead;
    let [at, _] = hull_clip(b.kind, tr);
    let curve = b.yaw_rate / b.speed.abs().max(1.0);
    [
        at,
        Vec4::new(
            2.0,
            b.speed / full,
            tr.translation.y,
            curve.clamp(-0.12, 0.12),
        ),
    ]
}

/// The boats of the view, re-derived when its water changes.
#[derive(Resource, Default)]
pub struct Boats {
    pub plan: BoatPlan,
    /// Each boat's pose before the latest tick (world XZ, heading), by index.
    prev: Vec<(Vec2, Vec2)>,
    key: Vec<(Axial, String, u8)>,
    epoch: u64,
    seed: u64,
    /// The boat the player steers, and its position, heading, stroke and helmsman's side before
    /// the latest tick.
    player: Option<PlayerBoat>,
    player_prev: Option<PlayerBoat>,
    /// The player's helm: x to starboard, y ahead.
    pub helm: Vec2,
    /// The horn was asked for; the next tick sounds it.
    pub horn: bool,
    /// When the boats were last drawn: the fixed step's fraction (held while the agents pause), the
    /// water clock and the water's wave count.
    frac: f32,
    water_t: f32,
    waves: u32,
}

impl Boats {
    /// The boats of `plan`, with none of the player's.
    pub fn of(plan: BoatPlan) -> Self {
        Self {
            plan,
            ..Self::default()
        }
    }

    pub fn player(&self) -> Option<&PlayerBoat> {
        self.player.as_ref()
    }

    /// Gives the player `boat`, in place of any it had.
    pub fn board(&mut self, boat: PlayerBoat) {
        self.player_prev = Some(boat.clone());
        self.player = Some(boat);
        self.helm = Vec2::ZERO;
    }

    /// The player's boat is gone; one taken from the plan is the plan's again.
    pub fn give_up(&mut self) {
        self.player = None;
        self.player_prev = None;
        self.helm = Vec2::ZERO;
    }

    /// Stops the player's boat where it lies.
    pub fn moor(&mut self) {
        self.helm = Vec2::ZERO;
        if let Some(b) = &mut self.player {
            (b.speed, b.yaw_rate) = (0.0, 0.0);
            self.player_prev = self.player.clone();
        }
    }

    /// The water as the player's boat meets it.
    pub fn waters<'a>(&'a self, ground: &'a WalkGround) -> Waters<'a> {
        Waters {
            plan: &self.plan,
            ground: Some(ground),
            taken: self.player.as_ref().and_then(|b| b.taken),
        }
    }

    /// The player's boat as it is drawn this frame.
    fn player_transform(&self) -> Option<Transform> {
        let (b, p, h) = self.player_between()?;
        Some(ride(b.kind, p, h, player_heel(b), |q| {
            surface_y(&self.plan.cells, q, self.water_t, self.waves)
        }))
    }

    /// The player's eye aboard, the boat's drawn heading and the view's tip (rad, up at the bow):
    /// the seat on the drawn boat. The boat's roll is left out and its pitch damped, which would
    /// rock the horizon.
    pub fn player_eye(&self) -> Option<(Vec3, Vec2, f32)> {
        let tr = self.player_transform()?;
        let (b, _, h) = self.player_between()?;
        let was = self
            .player_prev
            .as_ref()
            .map_or(b.seat_side, |q| q.seat_side);
        let seat = player::seat(b.kind, was + (b.seat_side - was) * self.frac);
        if b.kind == BoatKind::Ship {
            // Fast in her wheelhouse: high over the water, it moves with her roll and pitch.
            let pitch = (tr.rotation * Vec3::X).y.clamp(-1.0, 1.0).asin();
            return Some((tr.transform_point(seat), h, 0.5 * pitch));
        }
        let across = h.perp() * seat.z + h * seat.x;
        let pitch = (tr.rotation * Vec3::X).y.clamp(-1.0, 1.0).asin();
        Some((
            tr.translation + Vec3::new(across.x, seat.y, across.y),
            h,
            0.3 * pitch,
        ))
    }

    /// The player's boat with its position and heading between the last two ticks.
    fn player_between(&self) -> Option<(&PlayerBoat, Vec2, Vec2)> {
        let b = self.player.as_ref()?;
        let was = self.player_prev.as_ref().unwrap_or(b);
        Some((
            b,
            was.pos.lerp(b.pos, self.frac),
            was.heading
                .lerp(b.heading, self.frac)
                .normalize_or(b.heading),
        ))
    }

    /// `play.boats` in the state JSON: every boat's kind, state, cell and world position, and the
    /// landing stages.
    pub fn state_json(&self) -> serde_json::Value {
        let round = |v: f32| (v * 1000.0).round() / 1000.0;
        let taken = self.player.as_ref().and_then(|b| b.taken);
        let list: Vec<serde_json::Value> = self
            .plan
            .boats
            .iter()
            .filter(|b| Some(b.id) != taken)
            .map(|b| {
                let (p, h) = self.plan.pose(b);
                let c = cell_at(p);
                serde_json::json!({
                    "id": b.id,
                    "kind": b.kind.name(),
                    "state": if b.moving() { "moving" } else { "moored" },
                    "cell": [c.q, c.r],
                    "pos": [round(p.x), round(p.y)],
                    "heading": [round(h.x), round(h.y)],
                })
            })
            .collect();
        let stages: Vec<serde_json::Value> = self
            .plan
            .stages
            .iter()
            .map(|s| {
                serde_json::json!({
                    "cell": [s.cell.q, s.cell.r],
                    "pos": [round(s.origin.x), round(s.origin.y)],
                })
            })
            .collect();
        let count = |k: BoatKind| self.plan.boats.iter().filter(|b| b.kind == k).count();
        serde_json::json!({
            "rowing": count(BoatKind::Rowing),
            "sailing": count(BoatKind::Sailing),
            "ship": self.plan.ship.filter(|_| taken != Some(SHIP)).map(|(p, h)| {
                let c = cell_at(p);
                serde_json::json!({
                    "cell": [c.q, c.r],
                    "pos": [round(p.x), round(p.y)],
                    "heading": [round(h.x), round(h.y)],
                })
            }),
            "list": list,
            "stages": stages,
            "ticks": self.plan.ticks,
        })
    }
}

/// Sound cues asked for by the latest ticks, drained by `hex-app` into its event stream.
#[derive(Resource, Default)]
pub struct BoatCues(pub Vec<BoatCue>);

/// A drawn boat (its id) or landing stage (`u64::MAX - index`).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoatEntity(pub u64);

/// Which animatable part a child draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    OarPort,
    OarStbd,
    Main,
    Jib,
    Wheel,
    Rudder,
    Propeller,
}

impl PartKind {
    fn of(name: &str) -> Option<PartKind> {
        Some(match name {
            "oar_port" => PartKind::OarPort,
            "oar_stbd" => PartKind::OarStbd,
            "main" => PartKind::Main,
            "jib" => PartKind::Jib,
            "wheel" => PartKind::Wheel,
            "rudder" => PartKind::Rudder,
            "propeller" => PartKind::Propeller,
            _ => return None,
        })
    }
}

/// A part child: its node transform in the piece frame, swung each frame.
#[derive(Component, Clone, Copy, Debug)]
pub struct BoatPart {
    pub kind: PartKind,
    pub base: Transform,
}

/// One drawable primitive of a part node.
#[derive(Clone)]
struct PartMesh {
    kind: PartKind,
    lod: usize,
    base: Transform,
    mesh: Handle<Mesh>,
    material: Handle<KitMaterial>,
}

/// The boats' part meshes per piece, built once their pack is in.
#[derive(Resource, Default)]
pub struct BoatParts(HashMap<String, Vec<PartMesh>>);

/// The drawn sail swing per boat (main, jib in radians), eased toward the wanted swing.
#[derive(Resource, Default)]
pub struct SailSwing(HashMap<u64, (f32, f32)>);

pub struct BoatsPlugin;

/// The boats of a frame: after it [`Boats::player_eye`] is on the boat as drawn.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BoatSystems;

impl Plugin for BoatsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Boats>()
            .init_resource::<BoatCues>()
            .init_resource::<BoatParts>()
            .init_resource::<SailSwing>()
            .init_resource::<lamps::BoatLampAssets>()
            .init_resource::<smoke::FunnelSmoke>()
            .add_plugins(MaterialPlugin::<smoke::SmokeMaterial>::default())
            .add_systems(FixedUpdate, (tick, smoke::tick).chain())
            .add_systems(
                Update,
                (
                    sync,
                    build_parts,
                    draw,
                    lamps::attach,
                    lamps::update,
                    smoke::draw,
                )
                    .chain()
                    .in_set(BoatSystems)
                    .after(PlaySystems)
                    .after(crate::walk::sync),
            );
    }
}

/// The view's tiles that decide its boats: water tiles (bridges among them).
fn water_key(view: &PlayView, catalog: &PlayCatalog) -> Vec<(Axial, String, u8)> {
    view.tiles
        .iter()
        .filter(|t| {
            catalog
                .0
                .get(&t.tile)
                .is_some_and(|d| water_kind(d, t.rotation).is_some())
        })
        .map(|t| (t.cell, t.tile.clone(), t.rotation))
        .collect()
}

/// Leaves the boats and landing stages out of play: the thumbnail renderer (`--thumbs`) draws
/// each tile at rest, and a boat on a river tile's image would be an agent, not the tile.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct NoBoats;

/// Re-derives the boats when the view's water, epoch or seed changes.
pub fn sync(
    active: Res<ActiveScenario>,
    view: Res<PlayView>,
    catalog: Res<PlayCatalog>,
    no_boats: Option<Res<NoBoats>>,
    mut boats: ResMut<Boats>,
) {
    if active.0 != Scenario::Play || no_boats.is_some() {
        if boats.plan != BoatPlan::default() {
            *boats = Boats::default();
        }
        return;
    }
    if !view.is_changed() && !active.is_changed() {
        return;
    }
    let key = water_key(&view, &catalog);
    if key == boats.key && boats.epoch == view.epoch && boats.seed == view.world_seed {
        return;
    }
    let plan = BoatPlan::new(&view.tiles, &catalog.0, view.world_seed);
    boats.prev = plan.poses().iter().map(|p| (p.2, p.3)).collect();
    boats.plan = plan;
    let same_world = boats.epoch == view.epoch && boats.seed == view.world_seed;
    boats.key = key;
    boats.epoch = view.epoch;
    boats.seed = view.world_seed;
    // Another world has none of this one's boats; an edit moves it off what was placed on it.
    // The walk ground is a frame behind the view, so it is left out here: `player` boats clear
    // what it adds by themselves.
    let boats = &mut *boats;
    if let Some(b) = &mut boats.player
        && (!same_world || !b.refloat(&boats.plan, None))
    {
        boats.give_up();
    }
}

/// The fixed tick, while the play scenario runs and photo mode has not paused the agents.
pub fn tick(
    active: Res<ActiveScenario>,
    paused: Res<AgentsPaused>,
    ground: Option<Res<WalkGround>>,
    mut boats: ResMut<Boats>,
    mut cues: ResMut<BoatCues>,
) {
    if active.0 != Scenario::Play
        || paused.0
        || (boats.plan.boats.is_empty() && boats.player.is_none())
    {
        return;
    }
    let boats = &mut *boats;
    boats.prev = boats.plan.poses().iter().map(|p| (p.2, p.3)).collect();
    if let Some(b) = &mut boats.player {
        boats.player_prev = Some(b.clone());
        // No drawn tile is ground yet: the hull still sounds the plan's water.
        let ground = ground.as_deref().filter(|g| !g.is_empty());
        cues.0.extend(b.tick(&boats.plan, ground, boats.helm));
        if std::mem::take(&mut boats.horn) && b.kind == BoatKind::Ship {
            cues.0.push(BoatCue::Horn {
                id: player::PLAYER_BOAT,
                at: b.pos,
            });
        }
    }
    let hull = boats.player.as_ref().map(PlayerBoat::hull);
    cues.0
        .extend(boats.plan.tick_around(hull.as_ref(), ground.as_deref()));
    if cues.0.len() > 64 {
        let n = cues.0.len() - 64;
        cues.0.drain(..n);
    }
}

/// Builds each boat piece's part meshes once its GLB and body parts are in, reusing the body's
/// material per slot.
fn build_parts(
    kit: Option<Res<PlayKit>>,
    packs: Option<Res<PlayPacks>>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    gltf_nodes: Res<Assets<GltfNode>>,
    mut parts: ResMut<BoatParts>,
    (server, mut materials, config): (
        Res<AssetServer>,
        ResMut<Assets<KitMaterial>>,
        Res<hex_render::RenderConfig>,
    ),
) {
    let (Some(kit), Some(packs)) = (kit, packs) else {
        return;
    };
    let PlayKit::Ready(pieces) = &*kit else {
        return;
    };
    for kind in [BoatKind::Rowing, BoatKind::Sailing, BoatKind::Ship] {
        let id = kind.piece();
        if parts.0.contains_key(id) {
            continue;
        }
        let (Some(body), Some(g)) = (pieces.get(id), packs.glb(id).and_then(|h| gltfs.get(h)))
        else {
            continue;
        };
        let Some(entry) = packs.manifest.pieces.iter().find(|e| e.id == id) else {
            continue;
        };
        // A slot only a part carries (the sails' cloth) gets its own material, as `play` builds them.
        let mut own: HashMap<String, Option<Handle<KitMaterial>>> = HashMap::new();
        let mut out = vec![];
        for lod in 0..3usize {
            for (name, h) in &g.named_nodes {
                let Some(kind) = part_of(id, lod, name).and_then(PartKind::of) else {
                    continue;
                };
                let Some(node) = gltf_nodes.get(h) else {
                    continue;
                };
                let Some(gm) = node.mesh.as_ref().and_then(|m| gltf_meshes.get(m)) else {
                    continue;
                };
                for prim in &gm.primitives {
                    let slot = prim
                        .material
                        .as_ref()
                        .and_then(|mh| {
                            g.named_materials
                                .iter()
                                .find(|(_, v)| *v == mh)
                                .map(|(k, _)| k.to_string())
                        })
                        .unwrap_or_default();
                    let material = match body.iter().find(|b| b.slot == slot) {
                        Some(b) => Some(b.material.clone()),
                        None => own
                            .entry(slot.clone())
                            .or_insert_with(|| {
                                let s = entry.slots.get(&slot)?;
                                match slot_requests(&packs.manifest, entry, s, packs.family) {
                                    Ok(r) => Some(materials.add(build_material(
                                        &server,
                                        s,
                                        &r,
                                        config.kit_hooks,
                                    ))),
                                    Err(e) => {
                                        warn!("boats: {e}, slot {slot} skipped");
                                        None
                                    }
                                }
                            })
                            .clone(),
                    };
                    if let Some(material) = material {
                        out.push(PartMesh {
                            kind,
                            lod,
                            base: node.transform,
                            mesh: prim.mesh.clone(),
                            material,
                        });
                    }
                }
            }
        }
        parts.0.insert(id.to_owned(), out);
    }
}

// --- The water surface (a CPU port of `water_common.wesl`) ---

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Each wave's draw for its heading and its phase, `water_common.wesl`'s numbers.
pub const WAVE_HEADING: [f32; 8] = [
    0.96875,
    0.91534424,
    0.171875,
    0.115234375,
    0.796875,
    0.8203125,
    0.59765625,
    0.08984375,
];
pub const WAVE_PHASE: [f32; 8] = [
    0.37890625, 0.8652344, 0.08984375, 0.9042969, 0.5703125, 0.9140625, 0.8183594, 0.06640625,
];

/// The Gerstner sum's displacement of rest point `p` at time `t` over `count` waves.
pub fn gerstner(p: Vec2, t: f32, count: u32) -> Vec3 {
    const WIND_ANGLE: f32 = 2.8;
    const WAVE_L0: f32 = 7.5;
    const WAVE_RATIO: f32 = 0.74;
    const WAVE_AMP_PER_M: f32 = 0.015;
    const WAVE_STEEPNESS: f32 = 0.8;
    let mut out = Vec3::ZERO;
    for i in 0..(count as usize).min(8) {
        let fi = i as f32;
        let a = WIND_ANGLE + (WAVE_HEADING[i] - 0.5) * 1.4;
        let d = Vec2::new(a.cos(), a.sin());
        let l = WAVE_L0 * WAVE_RATIO.powf(fi);
        let k = std::f32::consts::TAU / l;
        let w = (9.81 * k).sqrt();
        let amp = WAVE_AMP_PER_M * l;
        let q = (WAVE_STEEPNESS / (k * amp * count as f32)).min(1.0);
        let f = k * d.dot(p) - w * t + WAVE_PHASE[i] * std::f32::consts::TAU;
        let (s, c) = f.sin_cos();
        out += Vec3::new(q * amp * d.x * c, amp * s, q * amp * d.y * c);
    }
    out
}

/// How much of the waves and of the swash the water shows at a sample `calm` by the harbour's works.
fn damping(s: &WaterSample, calm: f32) -> (f32, f32) {
    // A harbour basin's calm damps the waves and swash as `water.wesl` does.
    let keep = (1.0 - (1.0 - crate::harbor::CALM_KEEP) * calm) * (1.0 - s.river);
    (
        smoothstep(0.05, 2.5, s.depth) * keep,
        (1.0 - smoothstep(0.3, 2.5, s.depth)) * keep,
    )
}

/// The beach swash (`water_common::swash`).
fn swash(shore: f32, t: f32) -> f32 {
    let a = 0.6 * (0.95 * t - 0.45 * shore).sin() + 0.4 * (0.61 * t - 0.3 * shore + 1.7).sin();
    a * 0.7 + 0.3
}

/// The drawn water surface's height at world XZ `p` (the water's rest level off the water).
pub fn surface_y(
    cells: &BTreeMap<Axial, crate::water::tiles::CellWater>,
    p: Vec2,
    t: f32,
    count: u32,
) -> f32 {
    let Some(cw) = cells.get(&cell_at(p)) else {
        return WATER_Y;
    };
    let field = cw.field();
    let s = field.water(p.x, p.y);
    let (atten, wash) = damping(&s, field.calm(p.x, p.y));
    field.level() + gerstner(p, t, count).y * atten + WASH_AMP * swash(s.shore, t) * wash
}

/// A boat's transform riding the surface at `p` heading `h`: heaved to the mean of its bow,
/// stern and side samples and pitched and rolled to their slope, heeled by `heel` (radians,
/// + to starboard).
pub fn ride(
    kind: BoatKind,
    p: Vec2,
    h: Vec2,
    heel: f32,
    height: impl Fn(Vec2) -> f32,
) -> Transform {
    let (a, b) = match kind {
        BoatKind::Rowing => (1.5, 0.6),
        BoatKind::Sailing => (2.2, 0.8),
        BoatKind::Ship => return ride_ship(p, h, heel, height),
    };
    let side = Vec2::new(-h.y, h.x);
    let (bow, stern) = (height(p + h * a), height(p - h * a));
    let (stbd, port) = (height(p + side * b), height(p - side * b));
    let y = (bow + stern + stbd + port) / 4.0;
    let pitch = ((bow - stern) / (2.0 * a)).atan();
    let roll = -((stbd - port) / (2.0 * b)).atan() + heel;
    let yaw = h.y.atan2(h.x);
    Transform::from_xyz(p.x, y, p.y).with_rotation(
        Quat::from_rotation_y(-yaw) * Quat::from_rotation_z(pitch) * Quat::from_rotation_x(roll),
    )
}

/// [`ride`] for the ship: she spans the waves, so she rides the mean of the water all along her and
/// its slopes, which are far smaller than a boat's.
fn ride_ship(p: Vec2, h: Vec2, heel: f32, height: impl Fn(Vec2) -> f32) -> Transform {
    const X: [f32; 5] = [-6.0, -3.0, 0.0, 3.0, 6.0];
    const Z: f32 = 1.7;
    let (mut y, mut pitch, mut roll) = (0.0, 0.0, 0.0);
    for x in X {
        let at = |z: f32| height(p + h * x + h.perp() * z);
        let (stbd, port) = (at(Z), at(-Z));
        y += (stbd + port) / 10.0;
        pitch += x * (stbd + port) / 2.0 / 90.0;
        roll += (stbd - port) / (2.0 * Z) / 5.0;
    }
    Transform::from_xyz(p.x, y, p.y).with_rotation(
        Quat::from_rotation_y(-h.y.atan2(h.x))
            * Quat::from_rotation_z(pitch.atan())
            * Quat::from_rotation_x(heel - roll.atan()),
    )
}

/// The oars' (sweep, dip) in degrees for the port oar at stroke phase `phase` with `trail` (0
/// rowing, 1 trailed); the starboard oar mirrors both.
pub fn oar_angles(phase: f32, trail: f32) -> (f32, f32) {
    let a = std::f32::consts::TAU * phase;
    let s = a.sin();
    let sweep = -35.0 * a.cos();
    let dip = if s > 0.0 { -4.3 * s } else { -6.0 * s };
    (sweep + (80.0 - sweep) * trail, dip + (5.0 - dip) * trail)
}

/// The sails' wanted swing (main, jib) in radians for heading `h` with the boom on `side`.
pub fn sail_angles(h: Vec2, side: f32) -> (f32, f32) {
    let from = -plan::WIND_TO;
    let off = h.dot(from).clamp(-1.0, 1.0).acos() / 2.0;
    let main = off.clamp(10f32.to_radians(), 70f32.to_radians());
    let jib = off.clamp(8f32.to_radians(), 45f32.to_radians());
    (main * side, jib * side)
}

/// Whether a drawn entity, a boat of hull `hull` or a stage (`None`), can go on drawing the wanted
/// boat of `kind` (`boat`) or stage: a replan can hand an id to a boat of the other kind, whose
/// hull and parts differ, so that entity is despawned and the boat drawn anew.
fn same_body(hull: Option<BoatKind>, kind: BoatKind, boat: bool) -> bool {
    if boat {
        hull == Some(kind)
    } else {
        hull.is_none()
    }
}

/// Puts the player's hull first in the water's clip. When that is full, the hull farthest from it
/// gives up its place.
fn clip_first(hulls: &mut Vec<(BoatKind, Transform)>, own: (BoatKind, Transform)) {
    let far = |h: &(BoatKind, Transform)| h.1.translation.distance_squared(own.1.translation);
    if hulls.len() >= MAX_HULLS
        && let Some(i) = (0..hulls.len()).max_by(|a, b| far(&hulls[*a]).total_cmp(&far(&hulls[*b])))
    {
        hulls.remove(i);
    }
    hulls.insert(0, own);
}

/// How far (rad, + to starboard) the player's boat heels: the sailing boat to leeward with its way.
fn player_heel(b: &PlayerBoat) -> f32 {
    match b.kind {
        BoatKind::Rowing => 0.0,
        BoatKind::Sailing => {
            0.1 * b.seat_side * (b.speed / player::handling(b.kind).ahead).max(0.0)
        }
        // Out of the turn.
        BoatKind::Ship => {
            -0.05 * b.yaw_rate * b.speed.abs()
                / (player::handling(b.kind).turn * player::handling(b.kind).ahead)
        }
    }
}

/// How far a boat's parts are swung.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Swing {
    /// [`oar_angles`] (degrees) and [`sail_angles`] (radians).
    oar: (f32, f32),
    sail: (f32, f32),
    /// The ship's wheel, rudder and screw (radians), the first two + for a turn to starboard.
    ship: (f32, f32, f32),
}

/// The ship's wheel turns this far (rad) and her rudder this far (rad, `hull.json` `swingDeg`) at
/// full helm.
const WHEEL_TURN: f32 = 4.4;
const RUDDER_TURN: f32 = 0.61;

fn swing(kind: PartKind, s: &Swing) -> Quat {
    let (sail, ship) = (s.sail, s.ship);
    let (sweep, dip) = (s.oar.0.to_radians(), s.oar.1.to_radians());
    match kind {
        PartKind::OarPort => Quat::from_rotation_y(sweep) * Quat::from_rotation_x(dip),
        PartKind::OarStbd => Quat::from_rotation_y(-sweep) * Quat::from_rotation_x(-dip),
        PartKind::Main => Quat::from_rotation_y(sail.0),
        PartKind::Jib => Quat::from_rotation_y(sail.1),
        PartKind::Wheel => Quat::from_rotation_x(ship.0),
        PartKind::Rudder => Quat::from_rotation_y(ship.1),
        PartKind::Propeller => Quat::from_rotation_x(ship.2),
    }
}

/// Spawns and despawns the boat and stage entities, poses them between the last two ticks on the
/// water surface, swings their parts, and hands their footprints to the walker and their hulls to
/// the water.
#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    active: Res<ActiveScenario>,
    paused: Res<AgentsPaused>,
    fixed: Res<Time<Fixed>>,
    time: Res<Time>,
    mut boats: ResMut<Boats>,
    kit: Option<Res<PlayKit>>,
    parts: Res<BoatParts>,
    rises: Res<PlayRises>,
    clock: Option<Res<WaterClock>>,
    mut water: ResMut<Assets<WaterMaterial>>,
    mut swing_state: ResMut<SailSwing>,
    mut drawn: Query<(
        Entity,
        &BoatEntity,
        Option<&lamps::BoatHull>,
        &mut Transform,
        &mut Visibility,
    )>,
    mut part_q: Query<(&BoatPart, &ChildOf, &mut Transform), Without<BoatEntity>>,
    ground: Option<ResMut<WalkGround>>,
) {
    let pieces = match kit.as_deref() {
        Some(PlayKit::Ready(p)) if active.0 == Scenario::Play => Some(p),
        _ => None,
    };
    let t = clock.map_or(0.0, |c| c.t);
    let count = water.iter().next().map_or(8, |(_, m)| m.params.wave_count);
    let boats = boats.bypass_change_detection();
    if !paused.0 {
        boats.frac = fixed.overstep_fraction();
    }
    (boats.water_t, boats.waves) = (t, count);
    let boats = &*boats;
    let frac = boats.frac;
    let cells = &boats.plan.cells;
    // Wanted entities: boats by id, stages by u64::MAX - index.
    let mut want: HashMap<u64, (Transform, BoatKind, Option<Swing>, bool)> = HashMap::new();
    let mut hulls: Vec<(BoatKind, Transform)> = vec![];
    let mut posed: Vec<(&'static str, Transform)> = vec![];
    let mut stages: Vec<Transform> = vec![];
    if pieces.is_some() {
        for (i, s) in boats.plan.stages.iter().enumerate() {
            let y = cells.get(&s.cell).map_or(WATER_Y, |c| c.field().level());
            let tr = Transform::from_xyz(s.origin.x, y, s.origin.y)
                .with_rotation(Quat::from_rotation_y(-s.yaw()));
            let shown = rises.settled_cell(s.cell);
            if shown {
                stages.push(tr);
            }
            want.insert(u64::MAX - i as u64, (tr, BoatKind::Rowing, None, shown));
        }
        let dt = time.delta_secs().min(0.1);
        let taken = boats.player.as_ref().and_then(|b| b.taken);
        for (i, b) in boats.plan.boats.iter().enumerate() {
            if Some(b.id) == taken {
                continue;
            }
            let (p1, h1) = boats.plan.pose(b);
            let (p0, h0) = boats.prev.get(i).copied().unwrap_or((p1, h1));
            let p = p0 + (p1 - p0) * frac;
            let h = (h0 + (h1 - h0) * frac).normalize_or(h1);
            let (oar, sail, heel) = match &b.motion {
                Motion::Rowing(r) => {
                    let phase = r.stroke + TICK_SECONDS * plan::ROW_SPEED / plan::STROKE_M * frac;
                    (oar_angles(phase - phase.floor(), r.trail), (0.0, 0.0), 0.0)
                }
                Motion::Moored { .. } => (oar_angles(0.0, 1.0), (0.0, 0.0), 0.0),
                Motion::Sailing(s) => {
                    let wanted = sail_angles(h, s.boom);
                    let cur = swing_state.0.entry(b.id).or_insert(wanted);
                    let step = 40f32.to_radians() * dt;
                    cur.0 += (wanted.0 - cur.0).clamp(-step, step);
                    cur.1 += (wanted.1 - cur.1).clamp(-step, step);
                    ((0.0, 0.0), *cur, 0.1 * s.boom)
                }
                Motion::Anchored { heading, .. } => ((0.0, 0.0), sail_angles(*heading, 1.0), 0.0),
                // At a harbour berth: sails amidships, oars trailed.
                Motion::Berthed { .. } => (oar_angles(0.0, 1.0), (0.0, 0.0), 0.0),
            };
            let tr = ride(b.kind, p, h, heel, |q| surface_y(cells, q, t, count));
            let shown = rises.settled_cell(cell_at(p));
            if shown {
                hulls.push((b.kind, tr));
                posed.push((b.kind.piece(), tr));
            }
            want.insert(
                b.id,
                (
                    tr,
                    b.kind,
                    Some(Swing {
                        oar,
                        sail,
                        ..default()
                    }),
                    shown,
                ),
            );
        }
        if let Some((p, h)) = boats.plan.ship.filter(|_| taken != Some(SHIP)) {
            let tr = ride(BoatKind::Ship, p, h, 0.0, |q| surface_y(cells, q, t, count));
            let shown = rises.settled_cell(cell_at(p));
            if shown {
                posed.push((BoatKind::Ship.piece(), tr));
            }
            want.insert(SHIP, (tr, BoatKind::Ship, Some(Swing::default()), shown));
        }
        if let (Some(b), Some(tr)) = (&boats.player, boats.player_transform()) {
            let was = boats.player_prev.as_ref().unwrap_or(b);
            let mix = |a: f32, b: f32| a + (b - a) * frac;
            let parts = match b.kind {
                BoatKind::Rowing => {
                    // The short way round from the catch.
                    let step = (b.stroke - was.stroke + 0.5).rem_euclid(1.0) - 0.5;
                    let phase = (was.stroke + step * frac).rem_euclid(1.0);
                    let trail = was.trail + (b.trail - was.trail) * frac;
                    Swing {
                        oar: oar_angles(phase, trail),
                        ..default()
                    }
                }
                BoatKind::Sailing => {
                    let wanted = sail_angles(b.heading, b.boom);
                    let cur = swing_state.0.entry(PLAYER_BOAT).or_insert(wanted);
                    let step = 70f32.to_radians() * dt;
                    cur.0 += (wanted.0 - cur.0).clamp(-step, step);
                    cur.1 += (wanted.1 - cur.1).clamp(-step, step);
                    Swing {
                        sail: *cur,
                        ..default()
                    }
                }
                BoatKind::Ship => {
                    let rudder = mix(was.rudder, b.rudder);
                    let turns = mix(was.screw, b.screw);
                    Swing {
                        ship: (
                            WHEEL_TURN * rudder,
                            RUDDER_TURN * rudder,
                            std::f32::consts::TAU * turns.fract(),
                        ),
                        ..default()
                    }
                }
            };
            clip_first(&mut hulls, (b.kind, tr));
            posed.push((b.kind.piece(), tr));
            want.insert(PLAYER_BOAT, (tr, b.kind, Some(parts), true));
        } else {
            swing_state.0.remove(&PLAYER_BOAT);
        }
    }
    // Despawn the unwanted; move the rest.
    let mut have = HashSet::new();
    let mut swings: HashMap<Entity, Swing> = HashMap::new();
    for (e, be, hull, mut tr, mut vis) in &mut drawn {
        match want.get(&be.0) {
            Some((t, kind, angles, shown))
                if same_body(hull.map(|h| h.0), *kind, angles.is_some()) && have.insert(be.0) =>
            {
                if *tr != *t {
                    *tr = *t;
                }
                let v = if *shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *vis != v {
                    *vis = v;
                }
                if let Some(a) = angles {
                    swings.insert(e, *a);
                }
            }
            _ => commands.entity(e).try_despawn(),
        }
    }
    for (part, parent, mut tr) in &mut part_q {
        if let Some(a) = swings.get(&parent.parent()) {
            let q = part.base.rotation * swing(part.kind, a);
            let next = Transform {
                rotation: q,
                ..part.base
            };
            if *tr != next {
                *tr = next;
            }
        }
    }
    if let Some(pieces) = pieces {
        for (id, (tr, kind, angles, shown)) in &want {
            if have.contains(id) {
                continue;
            }
            let piece = if angles.is_some() {
                kind.piece()
            } else {
                STAGE_PIECE
            };
            let Some(body) = pieces.get(piece) else {
                continue;
            };
            let part_meshes = parts.0.get(piece).cloned().unwrap_or_default();
            if angles.is_some() && part_meshes.is_empty() {
                continue;
            }
            let mut e = commands.spawn((
                BoatEntity(*id),
                *tr,
                if *shown {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                SceneEntity,
            ));
            if angles.is_some() {
                e.insert(lamps::BoatHull(*kind));
            }
            e.with_children(|c| {
                for part in body {
                    c.spawn((
                        Mesh3d(part.mesh.clone()),
                        MeshMaterial3d(part.material.clone()),
                        Transform::default(),
                        lod_range(part.lod),
                        Lod(part.lod as u8),
                    ));
                }
                for pm in &part_meshes {
                    c.spawn((
                        BoatPart {
                            kind: pm.kind,
                            base: pm.base,
                        },
                        Mesh3d(pm.mesh.clone()),
                        MeshMaterial3d(pm.material.clone()),
                        pm.base,
                        lod_range(pm.lod),
                        Lod(pm.lod as u8),
                    ));
                }
            });
        }
    }
    // The water's hull clip.
    let mut packed = [Vec4::ZERO; HULL_SLOTS];
    let n = hulls.len().min(MAX_HULLS);
    for (i, (kind, tr)) in hulls.iter().take(MAX_HULLS).enumerate() {
        [packed[2 * i], packed[2 * i + 1]] = match (kind, &boats.player) {
            (BoatKind::Ship, Some(b)) => ship_wash(b, tr),
            _ => hull_clip(*kind, tr),
        };
    }
    let stale: Vec<_> = water
        .iter()
        .filter(|(_, m)| m.params.boat_count != n as u32 || m.params.hulls != packed)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut m) = water.get_mut(id) {
            m.params.hulls = packed;
            m.params.boat_count = n as u32;
        }
    }
    if let Some(mut ground) = ground {
        ground.bypass_change_detection().pose_boats(&posed, &stages);
    }
}

#[cfg(test)]
mod tests;
