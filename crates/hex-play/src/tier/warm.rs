//! Pipeline warm-up for a quality change (PRD §9.2). A change in play keeps the scene
//! (`super::retier_play`), so what is left of its stall is creating the new tier's render
//! pipelines: the camera's SSAO and normal prepass key every mesh pipeline, and the water's shader
//! variant follows the tier. On the web the browser compiles each new pipeline in its GPU process
//! and presents nothing meanwhile, seconds with a cold Metal shader cache. So once the play scene
//! has been idle for [`STABLE_FRAMES`] after READY with pipelines it has not warmed, a hidden camera
//! with each neighbouring tier's view components draws the same view into a small image for a few
//! frames, beside a copy of a water surface on that tier's variant that only it sees. Bevy then holds
//! those tiers' pipelines, and a later change to them creates none. Runs again whenever the scene
//! has created pipelines since (a pack, a new piece, a tier change). On by default on the web only
//! (`tier_warm`, `RenderConfig::tier_warm`).
use std::sync::atomic::{AtomicUsize, Ordering};

use bevy::{
    asset::RenderAssetUsages,
    camera::{RenderTarget, visibility::RenderLayers},
    diagnostic::FrameCount,
    light::NotShadowCaster,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_resource::{
            Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureUsages,
        },
        sync_world::RenderEntity,
    },
};

use super::TierChoice;
use crate::{
    play::PlayKit,
    water::{WaterKey, WaterMaterial, WaterSurface, tiles::PlayWaterCamera, wave_count},
};
use hex_render::{
    AgentsPaused, SceneEntity,
    config::{PostMode, RenderConfig},
    post::{QualityTier, TierWarmCamera, set_camera_ssao},
};

/// No warm-up before READY (`diag::READY_FRAME`), so it never delays it.
pub const WARM_AFTER_FRAME: u32 = 120;
/// Frames the pipeline count and the tier must hold, with none being created, before a warm-up starts.
pub const STABLE_FRAMES: u32 = 60;
/// Frames a warm camera draws at least, and at most while pipelines are still being created. A new
/// view's key gains the environment map a frame or two after it first draws (Bevy gathers its light
/// probes late), so a shorter warm-up specializes for a key no game camera has.
pub const MIN_FRAMES: u32 = 10;
/// Frames with nothing waiting that a warm-up draws past [`MIN_FRAMES`] before it ends. The per-view
/// queues specialize through the warm cameras on different frames (the kit chunk queue, material
/// preparation, pack completions), and the first quiet frame can precede a path's first request, so
/// the warm-up must hold through that variance instead of ending at the earliest quiet frame.
pub const WARM_SETTLE_FRAMES: u32 = 30;
pub const MAX_FRAMES: u32 = 120;
/// The layer only warm cameras see: their copy of a water surface on another tier's variant.
pub const WARM_LAYER: usize = 7;
/// Width of the warm target; the height follows the game camera's aspect.
const TARGET_WIDTH: u32 = 256;

/// Render pipelines in the cache, and those not yet created, as the render world last saw them.
static CACHED: AtomicUsize = AtomicUsize::new(0);
static WAITING: AtomicUsize = AtomicUsize::new(0);

/// The tier whose pipelines a warm-up at `tier` creates: High and Medium warm each other, and Low
/// warms Medium (Ultra draws with High's pipelines). Medium does not warm Low: that would put a
/// second compile right after every change to Medium.
pub fn targets(tier: QualityTier) -> &'static [QualityTier] {
    use QualityTier::*;
    match tier {
        High | Ultra => &[Medium],
        Medium => &[High],
        Low => &[Medium],
    }
}

/// `state().tier.warm`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WarmReport {
    pub enabled: bool,
    /// A warm camera is drawing.
    pub active: bool,
    /// Warm-ups finished.
    pub runs: u32,
    /// The tiers the latest warm-up created pipelines for.
    pub tiers: Vec<QualityTier>,
    /// Pipelines the latest warm-up added to the cache, and the frames it drew.
    pub added: usize,
    pub frames: u32,
    /// Render pipelines in the cache.
    pub pipelines: usize,
    /// The latest warm-up ran at the tier in force and no pipeline was created since: a change to
    /// its tiers now creates none.
    pub current: bool,
}

impl WarmReport {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "enabled": self.enabled,
            "active": self.active,
            "runs": self.runs,
            "tiers": self.tiers.iter().map(|t| t.name()).collect::<Vec<_>>(),
            "added": self.added,
            "frames": self.frames,
            "pipelines": self.pipelines,
            "current": self.current,
        })
    }
}

/// A warm-up in flight.
struct Live {
    entities: Vec<Entity>,
    frames: u32,
    quiet: u32,
    before: usize,
    from: QualityTier,
    tiers: Vec<QualityTier>,
    /// The run started with a water sample to copy. False when the water pack was still streaming
    /// at start: its cameras never drew the water variant, and the run cannot cover it.
    had_sample: bool,
}

/// Frames play has drawn with no pipeline created or waiting, and no quality change.
#[derive(Default)]
struct Idle {
    last: Option<(usize, QualityTier)>,
    frames: u32,
}

impl Idle {
    /// A quality change restarts the count: a warm-up that started with it would compile pipelines
    /// inside the change, and for the old water variant, which trails it (`super::WaterRetier`).
    fn tick(&mut self, cached: usize, waiting: usize, tier: QualityTier) {
        let now = Some((cached, tier));
        if self.last != now || waiting > 0 {
            self.last = now;
            self.frames = 0;
        } else {
            self.frames = self.frames.saturating_add(1);
        }
    }
}

#[derive(Default)]
pub(super) struct WarmState {
    /// The cache size and tier the latest warm-up finished at.
    done: Option<(usize, QualityTier)>,
    idle: Idle,
    live: Option<Live>,
    target: Option<Handle<Image>>,
}

/// A copy of a game camera seen through `tier`: the components a camera built at the tier would
/// key its pipelines on, drawing into `target`, before the game camera and seeing the warm layer.
fn spawn_camera(
    commands: &mut Commands,
    game: Entity,
    camera: &Camera,
    tier: QualityTier,
    config: &RenderConfig,
    target: Handle<Image>,
) -> Entity {
    let mut game = commands.entity(game);
    // Denying a component also drops the components that require it (`Camera3d` requires `Camera`)
    // unless `without_required_by_components` says otherwise.
    let mut warm = game.clone_and_spawn_with_opt_out(|b| {
        b.without_required_by_components(|b| {
            b.deny::<(RenderEntity, Camera, RenderTarget, RenderLayers)>();
        });
    });
    warm.insert((
        Camera {
            order: -1 - tier as isize,
            is_active: true,
            ..camera.clone()
        },
        RenderTarget::Image(target.into()),
        RenderLayers::from_layers(&[0, WARM_LAYER]),
        TierWarmCamera,
    ));
    if config.post == PostMode::Full {
        set_camera_ssao(&mut warm, tier);
    }
    crate::water::tiles::set_transmission(&mut warm, tier);
    warm.id()
}

fn target_image(aspect: f32) -> Image {
    let height = ((TARGET_WIDTH as f32 / aspect.max(0.1)).round() as u32).clamp(64, 1024);
    let mut img = Image::new_uninit(
        Extent3d {
            width: TARGET_WIDTH,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_descriptor.usage =
        TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
    img
}

/// Starts a warm-up once the play scene is idle with pipelines it has not warmed, and ends it once
/// the warm cameras' pipelines exist.
#[allow(clippy::too_many_arguments)]
pub(super) fn warm(
    mut commands: Commands,
    mut state: Local<WarmState>,
    mut choice: ResMut<TierChoice>,
    (config, active, frame, kit, paused): (
        Res<RenderConfig>,
        Res<hex_render::ActiveScenario>,
        Res<FrameCount>,
        Option<Res<PlayKit>>,
        Option<Res<AgentsPaused>>,
    ),
    cameras: Query<
        (Entity, &Camera, &GlobalTransform),
        (
            With<Camera3d>,
            With<PlayWaterCamera>,
            With<SceneEntity>,
            Without<TierWarmCamera>,
        ),
    >,
    water: Query<(&Mesh3d, &MeshMaterial3d<WaterMaterial>), With<WaterSurface>>,
    (mut images, mut water_mats): (ResMut<Assets<Image>>, ResMut<Assets<WaterMaterial>>),
) {
    let cached = CACHED.load(Ordering::Acquire);
    let waiting = WAITING.load(Ordering::Acquire);
    let report = |choice: &mut TierChoice, live: bool, current: bool| {
        let w = &mut choice.warm;
        w.enabled = config.tier_warm;
        w.active = live;
        w.pipelines = cached;
        w.current = current;
    };
    let warmed = |done: Option<(usize, QualityTier)>| {
        done.is_some_and(|(n, tier)| n >= cached && tier == config.tier)
    };
    // A live run that started with no water to copy never drew the water variant: its copy could
    // not spawn, and on the web the water pack streams the surfaces in mid-run. Water has arrived:
    // restart the run with a copy instead of ending it claiming a coverage it lacks.
    let mut restarting = false;
    if state
        .live
        .as_ref()
        .is_some_and(|live| !live.had_sample && !water.is_empty())
    {
        let live = state.live.take().expect("checked above");
        for e in live.entities {
            commands.entity(e).try_despawn();
        }
        info!("tier: warm-up restarted: water arrived after the run started without a copy");
        restarting = true;
    } else if let Some(live) = &mut state.live {
        live.frames += 1;
        live.quiet = if waiting == 0 { live.quiet + 1 } else { 0 };
        if (live.frames >= MIN_FRAMES && live.quiet >= WARM_SETTLE_FRAMES)
            || live.frames >= MAX_FRAMES
        {
            let live = state.live.take().unwrap();
            for e in live.entities {
                commands.entity(e).try_despawn();
            }
            let w = &mut choice.warm;
            w.runs += 1;
            w.added = cached.saturating_sub(live.before);
            w.frames = live.frames;
            w.tiers = live.tiers;
            info!(
                "tier: warm-up for {:?} added {} pipelines in {} frames",
                w.tiers, w.added, w.frames
            );
            state.done = Some((cached, live.from));
            state.idle.frames = 0;
            report(&mut choice, false, warmed(state.done));
        } else {
            report(&mut choice, true, false);
        }
        return;
    }
    if !restarting {
        report(&mut choice, false, warmed(state.done));
        state.idle.tick(cached, waiting, config.tier);
        let idle = config.tier_warm
            && active.0 == hex_render::Scenario::Play
            && frame.0 > WARM_AFTER_FRAME
            && matches!(kit.as_deref(), Some(PlayKit::Ready(_)))
            && !choice.rebuilding()
            && !paused.is_some_and(|p| p.0)
            && state.idle.frames >= STABLE_FRAMES;
        if !idle || warmed(state.done) {
            return;
        }
    }
    let Some((game, camera, at)) = cameras.iter().find(|(_, c, _)| c.is_active) else {
        return;
    };
    let aspect = camera
        .logical_viewport_size()
        .map_or(16.0 / 9.0, |s| s.x / s.y.max(1.0));
    let target = state
        .target
        .get_or_insert_with(|| images.add(target_image(aspect)))
        .clone();
    let tiers = targets(config.tier).to_vec();
    let mut entities = vec![];
    // In front of the camera, so the warm view draws it whatever the game view shows.
    let ahead = Transform::from_translation(at.translation() + at.forward() * 40.0);
    let sample = water
        .iter()
        .next()
        .and_then(|(mesh, mat)| Some((mesh.0.clone(), water_mats.get(&mat.0)?.clone())));
    // Source of truth for the pipeline set a warm-up must cover: the per-view specializations the
    // render queues create for a camera carrying the target tier's components, enumerated in
    // crates/hex-render/src/kit_instances.rs `queue_kit` — KitKey = view key | primitive topology |
    // material pipeline bits | LOD-band dither, plus the material's StandardMaterialKey bits — for
    // the instanced chunk path, bevy_pbr's material queue for the per-entity meshes, and
    // `WaterKey::for_tier` for the water variant. The warm set reproduces exactly those inputs per
    // neighbour tier: a clone of the game camera with the tier's SSAO and transmission
    // (`set_camera_ssao`, `set_transmission`), drawing the live scene, beside a water copy on the
    // tier's variant that only the warm cameras see.
    for &tier in &tiers {
        entities.push(spawn_camera(
            &mut commands,
            game,
            camera,
            tier,
            &config,
            target.clone(),
        ));
        if let Some((mesh, mat)) = &sample {
            let key = WaterKey {
                freeze: mat.key.freeze,
                ..WaterKey::for_tier(tier)
            };
            if key == mat.key {
                continue;
            }
            let mut m = mat.clone();
            m.key = key;
            m.params.wave_count = wave_count(tier);
            entities.push(
                commands
                    .spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(water_mats.add(m)),
                        ahead,
                        RenderLayers::layer(WARM_LAYER),
                        NotShadowCaster,
                        TierWarmCamera,
                        SceneEntity,
                    ))
                    .id(),
            );
        }
    }
    info!("tier: warming {tiers:?} ({cached} pipelines cached)");
    state.live = Some(Live {
        entities,
        frames: 0,
        quiet: 0,
        before: cached,
        from: config.tier,
        tiers,
        had_sample: sample.is_some(),
    });
    report(&mut choice, true, false);
}

/// Frames after a season change over which [`SeasonWarmReport::switch_added`] counts the pipelines
/// the change created.
pub const SWITCH_WINDOW: u32 = 60;

/// Leaves out the season warm-up (the thumbnail renderer, which holds summer).
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct NoSeasonWarm;

/// `state().season.warm`: the water's other freeze variant compiled before a season change can ask
/// for it, and what the latest change created.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct SeasonWarmReport {
    /// A warm camera is drawing the other variant.
    pub active: bool,
    /// Warm-ups finished.
    pub runs: u32,
    /// The water key in force has its other freeze variant compiled at the tier in force: a season
    /// change now creates no pipeline.
    pub current: bool,
    /// Season changes seen, and the pipelines the latest one added over [`SWITCH_WINDOW`] frames
    /// (`None` while the window is open or before the first change).
    pub switches: u32,
    pub switch_added: Option<usize>,
    /// The latest run's first frame (`FrameCount`) and its length in frames, so a frame-time
    /// trace can find the run's hitch.
    pub last_start: Option<u32>,
    pub last_frames: u32,
}

impl SeasonWarmReport {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "active": self.active,
            "runs": self.runs,
            "current": self.current,
            "switches": self.switches,
            "switch_added": self.switch_added,
            "last_start": self.last_start,
            "last_frames": self.last_frames,
        })
    }
}

/// The variant a season change to or from winter asks for at `current`: the same tier key with the
/// rivers' ice compiled in or out. Every other season input is a uniform, buffer or tag.
pub fn season_warm_key(current: WaterKey) -> WaterKey {
    WaterKey {
        freeze: !current.freeze,
        ..current
    }
}

#[derive(Default)]
pub(super) struct SeasonWarmState {
    warmed: Vec<(QualityTier, WaterKey)>,
    live: Option<(Vec<Entity>, u32, u32, (QualityTier, WaterKey))>,
    idle: Idle,
    switch: Option<(usize, u32)>,
    target: Option<Handle<Image>>,
}

/// Keeps the water's other freeze variant compiled: once play is idle after READY, a hidden camera
/// at the tier in force draws a copy of a water surface on that variant, on the warm layer only,
/// for a few frames. Whatever the season, the variant it would switch to then exists. Also counts
/// the pipelines each season change creates ([`SeasonWarmReport::switch_added`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn season_warm(
    mut commands: Commands,
    mut state: Local<SeasonWarmState>,
    mut report: ResMut<SeasonWarmReport>,
    (config, active, frame, kit, season, skip): (
        Res<RenderConfig>,
        Res<hex_render::ActiveScenario>,
        Res<FrameCount>,
        Option<Res<PlayKit>>,
        Option<Res<hex_render::wind::Season>>,
        Option<Res<NoSeasonWarm>>,
    ),
    cameras: Query<
        (Entity, &Camera, &GlobalTransform),
        (
            With<Camera3d>,
            With<PlayWaterCamera>,
            With<SceneEntity>,
            Without<TierWarmCamera>,
        ),
    >,
    water: Query<(&Mesh3d, &MeshMaterial3d<WaterMaterial>), With<WaterSurface>>,
    (mut images, mut water_mats): (ResMut<Assets<Image>>, ResMut<Assets<WaterMaterial>>),
) {
    let cached = CACHED.load(Ordering::Acquire);
    let waiting = WAITING.load(Ordering::Acquire);
    // A change after READY: the season a run starts in is inserted at startup.
    if season.is_some_and(|s| s.is_changed()) && frame.0 > WARM_AFTER_FRAME {
        report.switches += 1;
        report.switch_added = None;
        state.switch = Some((cached, 0));
    }
    if let Some((before, frames)) = &mut state.switch {
        *frames += 1;
        if *frames >= SWITCH_WINDOW {
            report.switch_added = Some(cached.saturating_sub(*before));
            state.switch = None;
        }
    }
    let sample = water
        .iter()
        .next()
        .and_then(|(mesh, mat)| Some((mesh.0.clone(), water_mats.get(&mat.0)?.clone())));
    let tier = config.tier;
    if let Some((_, m)) = &sample {
        let drawn = (tier, m.key);
        if !state.warmed.contains(&drawn) {
            state.warmed.push(drawn);
        }
    }
    let want = sample.as_ref().map(|(_, m)| (tier, season_warm_key(m.key)));
    report.current = want.is_some_and(|w| state.warmed.contains(&w));
    if let Some((entities, frames, quiet, key)) = &mut state.live {
        *frames += 1;
        *quiet = if waiting == 0 { *quiet + 1 } else { 0 };
        if (*frames >= MIN_FRAMES && *quiet >= WARM_SETTLE_FRAMES) || *frames >= MAX_FRAMES {
            for e in entities.drain(..) {
                commands.entity(e).try_despawn();
            }
            let (key, ran) = (*key, *frames);
            state.live = None;
            if !state.warmed.contains(&key) {
                state.warmed.push(key);
            }
            report.runs += 1;
            report.active = false;
            report.last_frames = ran;
            report.current = want.is_some_and(|w| state.warmed.contains(&w));
            info!("season: warmed the water's {:?} variant", key.1);
        }
        return;
    }
    state.idle.tick(cached, waiting, tier);
    let idle = skip.is_none()
        && config.season_warm
        && active.0 == hex_render::Scenario::Play
        && frame.0 > WARM_AFTER_FRAME
        && matches!(kit.as_deref(), Some(PlayKit::Ready(_)))
        && state.idle.frames >= STABLE_FRAMES;
    let (Some(want), Some((mesh, mat)), true) = (want, sample, idle) else {
        return;
    };
    if report.current {
        return;
    }
    let Some((game, camera, at)) = cameras.iter().find(|(_, c, _)| c.is_active) else {
        return;
    };
    let aspect = camera
        .logical_viewport_size()
        .map_or(16.0 / 9.0, |s| s.x / s.y.max(1.0));
    let target = state
        .target
        .get_or_insert_with(|| images.add(target_image(aspect)))
        .clone();
    let cam = spawn_camera(&mut commands, game, camera, tier, &config, target);
    // Only the copy: the scene's own pipelines are the game camera's already.
    commands.entity(cam).insert(RenderLayers::layer(WARM_LAYER));
    let mut m = mat;
    m.key = want.1;
    let copy = commands
        .spawn((
            Mesh3d(mesh),
            MeshMaterial3d(water_mats.add(m)),
            Transform::from_translation(at.translation() + at.forward() * 40.0),
            RenderLayers::layer(WARM_LAYER),
            NotShadowCaster,
            TierWarmCamera,
            SceneEntity,
        ))
        .id();
    info!("season: warming the water's {:?} variant", want.1);
    state.live = Some((vec![cam, copy], 0, 0, want));
    report.active = true;
    report.last_start = Some(frame.0);
}

/// Render world: publishes the pipeline cache's size and what it still has to create.
pub(super) fn count_pipelines(cache: Res<PipelineCache>) {
    CACHED.store(cache.pipelines().count(), Ordering::Release);
    WAITING.store(cache.waiting_pipelines().count(), Ordering::Release);
}

pub(super) fn build(app: &mut App) {
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.add_systems(Render, count_pipelines.in_set(RenderSystems::Cleanup));
    }
}

#[cfg(all(test, feature = "gate-tools"))]
mod tests {
    #[test]
    fn warm_ups_start_after_ready() {
        assert_eq!(super::WARM_AFTER_FRAME, crate::diag::READY_FRAME);
    }
}

#[cfg(test)]
mod target_tests {
    use super::*;
    use QualityTier::*;

    #[test]
    fn warm_targets_are_the_neighbours_with_other_pipelines() {
        assert_eq!(targets(High), &[Medium]);
        assert_eq!(targets(Ultra), &[Medium]);
        assert_eq!(targets(Medium), &[High]);
        assert_eq!(targets(Low), &[Medium]);
        for t in [Low, Medium, High, Ultra] {
            assert!(!targets(t).contains(&t));
        }
    }

    #[test]
    fn the_season_warms_the_other_freeze_variant_of_the_key_in_force() {
        for t in [Low, Medium, High, Ultra] {
            for frozen in [false, true] {
                let current = WaterKey {
                    freeze: frozen,
                    ..WaterKey::for_tier(t)
                };
                let w = season_warm_key(current);
                assert_eq!(w.freeze, !frozen, "{t:?}");
                assert_eq!(season_warm_key(w), current, "{t:?}: back again");
                assert_eq!(
                    WaterKey {
                        freeze: frozen,
                        ..w
                    },
                    current,
                    "{t:?}: only the freeze def differs"
                );
            }
        }
    }

    #[test]
    fn a_quality_change_or_a_new_pipeline_restarts_the_idle_count() {
        let mut idle = Idle::default();
        let mut run = |cached, waiting, tier, frames| {
            for _ in 0..frames {
                idle.tick(cached, waiting, tier);
            }
            idle.frames
        };
        assert!(run(9, 0, High, STABLE_FRAMES + 1) >= STABLE_FRAMES);
        assert_eq!(run(9, 0, Medium, 1), 0, "the change itself");
        assert_eq!(run(9, 0, Medium, 5), 5);
        assert_eq!(run(10, 0, Medium, 1), 0, "a new pipeline");
        assert_eq!(run(10, 1, Medium, 3), 0, "one still waiting");
    }

    #[test]
    fn the_settle_window_fits_inside_the_frame_cap() {
        const { assert!(MIN_FRAMES + WARM_SETTLE_FRAMES <= MAX_FRAMES) };
    }
}
