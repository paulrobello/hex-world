//! The volcano's eruption (P6, `docs/superpowers/specs/2026-12-23-volcano-design.md`): when each
//! placed volcano erupts, and what of it is drawn over the kit piece, which is the volcano at rest.
//!
//! - **When.** Once when its tile finishes rising, then on its own every [`INTERVAL`] seconds (start
//!   to start, seeded by the world and the cell) of the app clock, and on the `erupt` command. A
//!   volcano drawn without a rise (a loaded world, a rebuild) waits its interval. [`Volcanoes`] is
//!   keyed by cell and re-derived from the view: nothing is saved, and a removed tile takes its
//!   eruption with it.
//! - **What.** [`timeline::weights`] of the eruption's seconds drives everything: the lava part's
//!   material ([`lava`]), one draw of smoke, ash and embers ([`plume`]) and the camera shake
//!   (`play::rise::shake`). At rest only a wisp and a faint crater glow draw, both on the shader's
//!   clock, so a resting volcano writes no uniform.
//! - **Cues.** Each phase's start is an [`EruptionCue`], which the app publishes as the `eruption`
//!   event for the audio layer.
//!
//! The thumbnail renderer ([`NoEruptions`]) draws the bare piece. Under [`ReducedMotion`] the lava
//! brightens and dims in place, with no smoke, embers or shake.
use std::collections::BTreeMap;

use bevy::{camera::visibility::NoAutoAabb, light::NotShadowCaster, prelude::*};
use hex_core::Axial;
use hex_render::{
    ActiveScenario, Scenario, SceneEntity,
    config::RenderConfig,
    post::QualityTier,
    volcano::{PIECE, VolcanoLava},
};

use crate::play::{
    PlaySpawned, PlaySystems, PlayView,
    rise::{PlayRises, ReducedMotion, RiseCue, RiseMessage, hash01},
    tile_rest,
};

pub mod lava;
pub mod plume;
pub mod timeline;

use lava::{LavaMaterial, LavaParams};
use plume::{PlumeMaterial, PlumeParams};
use timeline::{END, Phase, Weights, weights};

/// Shortest and longest time (s) from one eruption's start to the next.
pub const INTERVAL: (f32, f32) = (300.0, 600.0);

/// Seconds the resting smoke takes to gather over a tile that has just risen.
const GATHER: f32 = 3.0;

/// The camera shake fades out between these distances (m) from the vent, so a volcano across the
/// map does not shake the view.
const SHAKE_FADE: (f32, f32) = (200.0, 500.0);

/// Leaves the lava, the smoke and the eruptions out: the thumbnail renderer draws the volcano at
/// rest, with nothing that moves.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct NoEruptions;

/// Whether placed tile `id` is a volcano.
pub fn is_volcano(id: &str) -> bool {
    id == PIECE
}

/// Seconds from the start of eruption `n` at `cell` (0: from when it was first drawn) to the next.
pub fn interval(world_seed: u64, cell: Axial, n: u32) -> f32 {
    let salt = (world_seed ^ (world_seed >> 32)) as u32;
    INTERVAL.0 + (INTERVAL.1 - INTERVAL.0) * hash01(cell, n, salt ^ 0x701c)
}

/// The start of one phase of an eruption, at the volcano's vent.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct EruptionCue {
    pub cell: Axial,
    /// World XZ of the vent (m).
    pub pos: Vec2,
    pub phase: Phase,
}

/// One `erupt` command.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EruptRequest {
    /// The volcano's cell, any cell of its footprint; `None` is every volcano.
    pub cell: Option<Axial>,
    /// The second of the eruption to start at; the cues before it are not sent.
    pub at: f32,
    /// Stay at that second until the next `erupt`.
    pub hold: bool,
}

/// One placed volcano.
#[derive(Clone, Debug, Default)]
pub struct Volcano {
    /// Its tile's origin (world): the vent stands over it.
    pos: Vec3,
    /// Its tile stands settled: only then does it smoke, glow or erupt.
    ready: bool,
    /// The resting smoke's strength, 0 to 1: it gathers over [`GATHER`] once the tile stands.
    smoke: f32,
    /// Seconds into the running eruption, `None` at rest.
    t: Option<f32>,
    held: bool,
    /// Seconds until it erupts by itself.
    wait: f32,
    /// Eruptions so far, which seeds the next interval.
    count: u32,
    /// Phases announced in the running eruption.
    announced: usize,
    lava: Option<Handle<LavaMaterial>>,
    plume: Option<(Entity, Handle<PlumeMaterial>)>,
}

impl Volcano {
    pub fn phase(&self) -> Phase {
        self.t.map_or(Phase::Rest, Phase::at)
    }

    fn weights(&self, reduced: bool) -> Weights {
        self.t.map_or(Weights::REST, |t| weights(t, reduced))
    }

    /// Starts an eruption `at` seconds in; at or past [`END`] it is at rest.
    fn erupt(&mut self, at: f32, next: f32) {
        self.t = (at < END).then_some(at.max(0.0));
        self.held = false;
        self.announced = Phase::STARTS.iter().filter(|(_, s)| *s < at).count();
        self.wait = next;
        self.count += 1;
    }

    /// Runs the clocks on by `dt`; a due eruption starts. `next` is the interval after it.
    fn advance(&mut self, dt: f32, next: impl Fn(u32) -> f32) {
        if self.held {
            return;
        }
        self.smoke = (self.smoke + dt / GATHER).min(1.0);
        self.wait -= dt;
        if let Some(t) = &mut self.t {
            *t += dt;
            if *t >= END {
                self.t = None;
            }
        }
        if self.wait <= 0.0 {
            self.erupt(0.0, next(self.count + 1));
        }
    }

    /// The phases that started since the last call.
    fn due(&mut self) -> &'static [(Phase, f32)] {
        let Some(t) = self.t else { return &[] };
        let started = Phase::STARTS.iter().filter(|(_, s)| *s <= t).count();
        let from = self.announced.min(started);
        self.announced = started;
        &Phase::STARTS[from..started]
    }
}

/// Every placed volcano, by its tile's cell.
#[derive(Resource, Default)]
pub struct Volcanoes {
    cells: BTreeMap<Axial, Volcano>,
    epoch: u64,
    requests: Vec<EruptRequest>,
}

impl Volcanoes {
    /// One volcano at rest, for the bridge's schema.
    pub fn sample() -> Self {
        Self {
            cells: BTreeMap::from([(Axial::ORIGIN, Volcano::default())]),
            ..default()
        }
    }

    /// Queues an `erupt` command for this frame's [`run`].
    pub fn request(&mut self, r: EruptRequest) {
        self.requests.push(r);
    }

    /// `play.volcanoes`: each volcano's cell, phase, seconds into its eruption (tenths, `null` at
    /// rest), whole seconds until it erupts by itself (`null` before its tile has risen and while
    /// held) and whether `erupt` holds it.
    pub fn state_json(&self) -> serde_json::Value {
        self.cells
            .iter()
            .map(|(c, v)| {
                serde_json::json!({
                    "q": c.q,
                    "r": c.r,
                    "phase": v.phase().name(),
                    "t": v.t.map(|t| (f64::from(t) * 10.0).round() / 10.0),
                    "next_in": (v.ready && !v.held).then(|| v.wait.max(0.0).ceil() as u32),
                    "held": v.held,
                })
            })
            .collect::<Vec<_>>()
            .into()
    }

    /// The camera shake at `eye`, as a weight on the tile rise's: the strongest of the eruptions,
    /// each fading out with distance, times that distance (m). One held for a capture is still.
    pub fn shake(&self, eye: Vec3) -> f32 {
        self.cells
            .values()
            .filter(|v| !v.held)
            .map(|v| {
                let d = eye.distance(v.pos);
                let near =
                    1.0 - ((d - SHAKE_FADE.0) / (SHAKE_FADE.1 - SHAKE_FADE.0)).clamp(0.0, 1.0);
                v.weights(false).shake * near * d
            })
            .fold(0.0, f32::max)
    }

    /// Matches the volcanoes to a changed view's tiles: a new world starts afresh, a removed tile
    /// is forgotten and a new one waits its first interval. Returns the smoke of the forgotten.
    fn reconcile(&mut self, view: &PlayView) -> Vec<Entity> {
        let mut gone = vec![];
        let fresh = std::mem::replace(&mut self.epoch, view.epoch) != view.epoch;
        self.cells.retain(|c, v| {
            let keep = !fresh
                && view
                    .tiles
                    .iter()
                    .any(|t| t.cell == *c && is_volcano(&t.tile));
            if !keep {
                gone.extend(v.plume.take().map(|(e, _)| e));
            }
            keep
        });
        for t in view.tiles.iter().filter(|t| is_volcano(&t.tile)) {
            let v = self.cells.entry(t.cell).or_insert_with(|| Volcano {
                wait: interval(view.world_seed, t.cell, 0),
                ..default()
            });
            v.pos = tile_rest(t).translation;
        }
        gone
    }

    /// Puts to rest every volcano whose tile does not stand settled (it rises, or waits for its
    /// pack).
    fn follow_rises(&mut self, settled: impl Fn(Axial) -> bool) {
        for (c, v) in &mut self.cells {
            v.ready = settled(*c);
            if !v.ready {
                v.t = None;
                v.held = false;
                v.smoke = 0.0;
            }
        }
    }

    /// Applies the queued `erupt` commands; returns how many reached no volcano.
    fn take_requests(&mut self, view: &PlayView) -> usize {
        let mut missed = 0;
        for r in std::mem::take(&mut self.requests) {
            let at = r.cell.map(|c| view.members.get(&c).copied().unwrap_or(c));
            let mut hit = false;
            for (c, v) in self.cells.iter_mut().filter(|(_, v)| v.ready) {
                if at.is_none_or(|a| a == *c) {
                    v.erupt(r.at, interval(view.world_seed, *c, v.count + 1));
                    v.held = r.hold;
                    hit = true;
                }
            }
            missed += usize::from(!hit);
        }
        missed
    }
}

/// Runs every volcano's clock: after the rises, so an eruption starts in the frame its tile settles.
#[allow(clippy::too_many_arguments)]
pub fn run(
    mut commands: Commands,
    time: Res<Time>,
    active: Res<ActiveScenario>,
    none: Option<Res<NoEruptions>>,
    view: Res<PlayView>,
    rises: Res<PlayRises>,
    mut risen: MessageReader<RiseMessage>,
    mut volcanoes: ResMut<Volcanoes>,
    mut cues: MessageWriter<EruptionCue>,
) {
    if active.0 != Scenario::Play || none.is_some() {
        risen.clear();
        volcanoes.requests.clear();
        return;
    }
    let volcanoes = volcanoes.as_mut();
    if view.is_changed() {
        for e in volcanoes.reconcile(&view) {
            commands.entity(e).try_despawn();
        }
    }
    volcanoes.follow_rises(|c| rises.settled_cell(c));
    let seed = view.world_seed;
    for v in volcanoes.cells.iter_mut().filter(|(_, v)| v.ready) {
        v.1.advance(time.delta_secs(), |n| interval(seed, *v.0, n));
    }
    for m in risen.read().filter(|m| m.cue == RiseCue::Settled) {
        if let Some(v) = volcanoes.cells.get_mut(&m.cell).filter(|v| v.ready) {
            v.erupt(0.0, interval(seed, m.cell, v.count + 1));
        }
    }
    let missed = volcanoes.take_requests(&view);
    if missed > 0 {
        warn!("erupt command: no volcano stands there, skipped");
    }
    for (cell, v) in &mut volcanoes.cells {
        let pos = v.pos.xz();
        for (phase, _) in v.due() {
            cues.write(EruptionCue {
                cell: *cell,
                pos,
                phase: *phase,
            });
        }
    }
}

/// The volcano a dressed lava part belongs to.
#[derive(Component, Clone, Copy)]
pub struct LavaOf(Axial);

/// Writes `params` when they differ, so a resting volcano touches no asset.
macro_rules! set_params {
    ($materials:expr, $handle:expr, $params:expr) => {
        if $materials.get($handle).is_some_and(|m| m.params != $params)
            && let Some(mut m) = $materials.get_mut($handle)
        {
            m.params = $params;
        }
    };
}

/// Draws each volcano's lava and smoke from its weights.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut commands: Commands,
    active: Res<ActiveScenario>,
    config: Res<RenderConfig>,
    reduced: Res<ReducedMotion>,
    spawned: Option<Res<PlaySpawned>>,
    mut volcanoes: ResMut<Volcanoes>,
    mut parts: Query<(Entity, &ChildOf, &mut Visibility, Option<&LavaOf>), With<VolcanoLava>>,
    bodies: Query<&ChildOf>,
    alive: Query<(), With<plume::VolcanoPlume>>,
    mut plume_mesh: Local<Option<(QualityTier, Handle<Mesh>)>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lavas: ResMut<Assets<LavaMaterial>>,
    mut plumes: ResMut<Assets<PlumeMaterial>>,
) {
    let (Scenario::Play, Some(spawned)) = (active.0, spawned) else {
        return;
    };
    // A new tier's mesh draws every volcano's smoke afresh, as a scenario switch does.
    let stale = plume_mesh.as_ref().is_some_and(|(t, _)| *t != config.tier);
    if stale {
        *plume_mesh = None;
    }
    for (cell, v) in &mut volcanoes.bypass_change_detection().cells {
        let seed = hash01(*cell, 0, 0x1a7a);
        let params = LavaParams::new(&v.weights(reduced.0), v.t, v.held, seed);
        let lava = v
            .lava
            .get_or_insert_with(|| lavas.add(LavaMaterial { params }));
        set_params!(lavas, &*lava, params);
        if let Some((e, _)) = &v.plume
            && (stale || reduced.0 || !alive.contains(*e))
        {
            commands.entity(*e).try_despawn();
            v.plume = None;
        }
        if reduced.0 {
            continue;
        }
        // Drawn from the start of the rise, though nothing shows yet: its pipeline and the lava's are
        // then compiled before the eruption needs them.
        let params = PlumeParams::new(v.t, v.held, v.smoke, config.tier);
        match &v.plume {
            Some((_, h)) => set_params!(plumes, h, params),
            None => {
                let (_, mesh) = plume_mesh.get_or_insert_with(|| {
                    let mesh = plume::mesh(&plume::particles(config.tier));
                    (config.tier, meshes.add(mesh))
                });
                let material = plumes.add(PlumeMaterial {
                    params,
                    wind: hex_render::wind::KIT_WIND,
                });
                let e = commands
                    .spawn((
                        plume::VolcanoPlume,
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        Transform::from_translation(v.pos)
                            .with_rotation(Quat::from_rotation_y(seed * std::f32::consts::TAU)),
                        // The vertex shader moves the particles off the mesh's own bounds.
                        plume::bounds(),
                        NoAutoAabb,
                        NotShadowCaster,
                        SceneEntity,
                    ))
                    .id();
                v.plume = Some((e, material));
            }
        }
    }
    for (e, body, mut vis, of) in &mut parts {
        let volcano = match of {
            Some(LavaOf(cell)) => volcanoes.cells.get(cell),
            None => {
                // The lava hangs from its LOD's body, and that from the tile's root.
                let root = bodies.get(body.parent()).map(ChildOf::parent);
                let found = volcanoes.cells.iter().find(|(c, _)| {
                    let drawn = spawned.tiles.get(c).map(|(_, r)| *r);
                    drawn.is_some() && drawn == root.ok()
                });
                if let Some((cell, Volcano { lava: Some(h), .. })) = found {
                    commands
                        .entity(e)
                        .insert((MeshMaterial3d(h.clone()), LavaOf(*cell)));
                }
                found.map(|(_, v)| v)
            }
        };
        // The resting crater glows, so the part shows as long as the volcano is in the world.
        let want = if volcano.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        vis.set_if_neq(want);
    }
}

pub struct VolcanoPlugin;

impl Plugin for VolcanoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Volcanoes>()
            .add_message::<EruptionCue>()
            .add_plugins((
                MaterialPlugin::<LavaMaterial>::default(),
                MaterialPlugin::<PlumeMaterial>::default(),
            ))
            .add_systems(Update, (run, draw).chain().after(PlaySystems));
    }
}

#[cfg(test)]
mod tests;
