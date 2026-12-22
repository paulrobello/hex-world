//! The play scenario's plugins, one per concern (tiles, scatter, grass, rise, ghost, affordances).
//! `PlaySet` chains the concerns inside `PlaySystems`, but systems within one set are unordered: a
//! system that reads another's output from the same frame belongs in a later set or needs an
//! explicit `.after(...)`.
use bevy::prelude::*;

use super::{
    PlayCatalog, PlaySystems, PlayView, affordances, ghost, grass, grass_gpu, rise, scatter,
};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum PlaySet {
    Kit,
    Tiles,
    Scatter,
    Grass,
    Rise,
    Ghost,
    Affordances,
}

pub struct PlayPlugin;

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        app.configure_sets(
            Update,
            (
                PlaySet::Kit,
                PlaySet::Tiles,
                PlaySet::Scatter,
                PlaySet::Grass,
                PlaySet::Rise,
                PlaySet::Ghost,
                PlaySet::Affordances,
            )
                .chain()
                .in_set(PlaySystems),
        )
        .add_plugins((
            TilesPlugin,
            ScatterPlugin,
            GrassPlugin,
            RisePlugin,
            GhostPlugin,
            AffordancesPlugin,
            MistPlugin,
            crate::precip::PrecipPlugin,
        ));
    }
}

struct TilesPlugin;
impl Plugin for TilesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<super::chunks::PlayChunks>()
            .add_systems(
                Update,
                super::chunks::restore
                    .after(PlaySet::Kit)
                    .before(PlaySet::Tiles),
            )
            .add_systems(
                Update,
                super::chunks::settle
                    .after(PlaySet::Rise)
                    .in_set(PlaySystems),
            )
            .add_systems(
                Update,
                // Before settle: a rebuild in the same frame already carries the new season, and
                // its set, inserted after this one, is the one that stays.
                super::chunks::retag_season
                    .before(super::chunks::settle)
                    .in_set(PlaySystems),
            )
            .init_resource::<PlayView>()
            .init_resource::<PlayCatalog>()
            .add_systems(
                Update,
                (super::start_kit, super::finish_kit)
                    .chain()
                    .in_set(PlaySet::Kit),
            )
            .add_systems(Update, super::sync.in_set(PlaySet::Tiles))
            .add_systems(
                Update,
                super::tunnels::bores
                    .after(super::sync)
                    .in_set(PlaySet::Tiles),
            )
            .add_systems(
                Update,
                super::tunnels::cut_walls
                    .after(super::sync)
                    .in_set(PlaySet::Tiles),
            )
            .add_systems(
                Update,
                super::tunnels::portal_slots
                    .after(rise::animate)
                    .in_set(PlaySet::Rise),
            );
    }
}

struct ScatterPlugin;
impl Plugin for ScatterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<scatter::PlayScatter>()
            .init_resource::<scatter::ScatterLayouts>()
            .init_resource::<scatter::ScatterReport>()
            .add_systems(Update, scatter::sync.in_set(PlaySet::Scatter));
    }
}

struct GrassPlugin;
impl Plugin for GrassPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<grass::PlayGrass>()
            .init_resource::<grass::GrassReport>()
            .add_plugins(grass_gpu::GrassGpuPlugin)
            .add_systems(Update, grass::sync.in_set(PlaySet::Grass));
    }
}

/// Mirrors [`rise::ReducedMotion`] into the render crate's [`hex_render::hooks::ReducedMotionMirror`]
/// (hex-render cannot depend on hex-play), so lightning is off under it.
fn mirror_reduced_motion(
    reduced: Res<rise::ReducedMotion>,
    mirror: Option<ResMut<hex_render::hooks::ReducedMotionMirror>>,
) {
    if let Some(mut m) = mirror {
        m.set_if_neq(hex_render::hooks::ReducedMotionMirror(reduced.0));
    }
}

struct RisePlugin;
impl Plugin for RisePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<rise::PlayRises>()
            .init_resource::<rise::ReducedMotion>()
            .init_resource::<rise::CameraShake>()
            .init_resource::<rise::PlayDust>()
            .add_message::<rise::RiseMessage>()
            .add_systems(First, (rise::unshake, mirror_reduced_motion))
            .add_systems(
                PostUpdate,
                rise::shake.before(bevy::transform::TransformSystems::Propagate),
            )
            .add_systems(
                Update,
                (rise::advance, rise::animate, rise::sink, rise::dust)
                    .chain()
                    .in_set(PlaySet::Rise),
            );
    }
}

struct MistPlugin;
impl Plugin for MistPlugin {
    fn build(&self, app: &mut App) {
        use crate::water::mist;
        app.init_resource::<mist::PlayMist>()
            .add_plugins(MaterialPlugin::<mist::FallMistMaterial>::default())
            .add_systems(Update, mist::sync.in_set(PlaySet::Scatter));
    }
}

struct GhostPlugin;
impl Plugin for GhostPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ghost::GhostMeshes>()
            .init_resource::<ghost::GhostDrawn>()
            .init_resource::<ghost::GhostReport>()
            .add_plugins(MaterialPlugin::<ghost::GhostMaterial>::default())
            .add_systems(Update, ghost::sync.in_set(PlaySet::Ghost));
    }
}

struct AffordancesPlugin;
impl Plugin for AffordancesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<affordances::Affordances>()
            .add_plugins(MaterialPlugin::<affordances::AffordanceMaterial>::default())
            .add_systems(
                Update,
                (
                    affordances::sync,
                    affordances::occlude,
                    affordances::animate,
                )
                    .chain()
                    .in_set(PlaySet::Affordances),
            );
    }
}
