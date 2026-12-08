//! Environment keyframes and the procedural sky layer (P5 day/night, S1).
//!
//! Bevy 0.20.1's camera `EnvironmentMapLight` holds one diffuse and one specular map and no blend
//! weight, and its light probes blend only where binding arrays exist (not on WebGPU). So the two
//! baked keyframes either side of the hour are mixed on the GPU into one cubemap pair the camera
//! binds (`env_blend`), with the weight easing across the whole span between keyframe hours
//! ([`env_blend`]). Every keyframe is baked to the noon diffuse map's mean luminance
//! (`make lookdev-ibl-keyframes`); dawn and dusk carry [`Keyframe::sky_gain`] into the mix, so at
//! a keyframe hour the light is that keyframe's alone at the gain it had before the blend.
//!
//! The sky layer draws the sun disc, the moon disc and procedural stars behind the world
//! (`assets/shaders/sky.wesl`, no sampled texture). It is spawned the first time it shows, so the
//! untouched noon default draws exactly what it drew before.
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{EnvironmentMapLight, NotShadowCaster, Skybox},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, CompareFunction, RenderPipelineDescriptor, ShaderType,
        SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use crate::{
    ActiveScenario,
    hooks::{Atmosphere, TimeOfDay, atmosphere, lookdev, smoothstep},
};

pub const SKY_SHADER: &str = "shaders/sky.wesl";

/// The baked environment keyframes (`assets/kit/p1/ibl/<stem>.{diffuse,specular}.ktx2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Keyframe {
    Night,
    Dawn,
    Noon,
    Dusk,
}

impl Keyframe {
    pub const ALL: [Keyframe; 4] = [
        Keyframe::Night,
        Keyframe::Dawn,
        Keyframe::Noon,
        Keyframe::Dusk,
    ];

    pub fn stem(self) -> &'static str {
        match self {
            Keyframe::Night => "night",
            Keyframe::Dawn => "dawn",
            Keyframe::Noon => "noon",
            Keyframe::Dusk => "dusk",
        }
    }

    /// The hour the keyframe stands for: dawn and dusk are the bake hours in
    /// `assets-source/lookdev/lookdev.json`; night has no sun and stands for midnight.
    pub fn hour(self) -> f32 {
        match self {
            Keyframe::Night => 0.0,
            Keyframe::Dawn => 6.5,
            Keyframe::Noon => crate::hooks::NOON,
            Keyframe::Dusk => 17.5,
        }
    }

    /// Up-facing (+Y) diffuse irradiance relative to noon at equal intensity: `diffuseUpVsNoon` in
    /// `assets-source/lookdev/lookdev.json` (asserted in the tests). Rebaking a keyframe changes it.
    pub fn up_vs_noon(self) -> f32 {
        match self {
            Keyframe::Night => 0.9239,
            Keyframe::Dawn => 0.5997,
            Keyframe::Noon => 1.0,
            Keyframe::Dusk => 0.6008,
        }
    }

    /// Factor on the sky (IBL) intensity while this keyframe is bound. Dawn and dusk lift their
    /// up-facing light back to noon's; night's 8% shortfall is under the swap tolerance and kept.
    pub fn sky_gain(self) -> f32 {
        match self {
            Keyframe::Dawn | Keyframe::Dusk => 1.0 / self.up_vs_noon(),
            Keyframe::Night | Keyframe::Noon => 1.0,
        }
    }

    pub fn diffuse_path(self) -> String {
        format!("kit://p1/ibl/{}.diffuse.ktx2", self.stem())
    }

    pub fn specular_path(self) -> String {
        format!("kit://p1/ibl/{}.specular.ktx2", self.stem())
    }
}

/// The keyframes either side of `hour` in clock order and the weight of the later one, eased
/// (smoothstep) across the whole span between their hours: 0 exactly at the earlier keyframe's
/// hour. `(Noon, Dusk, 0.0)` for a non-finite hour.
pub fn env_blend(hour: f32) -> (Keyframe, Keyframe, f32) {
    if !hour.is_finite() {
        return (Keyframe::Noon, Keyframe::Dusk, 0.0);
    }
    let h = hour.rem_euclid(24.0);
    let all = Keyframe::ALL;
    let i = all.iter().rposition(|k| k.hour() <= h).unwrap_or(0);
    let (a, b) = (all[i], all[(i + 1) % all.len()]);
    let span = (b.hour() - a.hour()).rem_euclid(24.0);
    (a, b, smoothstep(0.0, span, h - a.hour()))
}

/// The sky gain of the blend at `hour`: the keyframes' [`Keyframe::sky_gain`] mixed by
/// [`env_blend`]'s weight. Exactly the keyframe's own gain at its hour.
pub fn env_gain(hour: f32) -> f32 {
    let (a, b, t) = env_blend(hour);
    (1.0 - t) * a.sky_gain() + t * b.sky_gain()
}

/// The texel weights of [`env_blend`]'s two keyframes in the blended maps, summing to 1: each
/// keyframe's share of [`env_gain`], which the camera's intensity carries. `[1, 0]` at a keyframe
/// hour, so the blended maps are that keyframe's texels exactly.
pub fn env_weights(hour: f32) -> [f32; 2] {
    let (a, b, t) = env_blend(hour);
    let g = env_gain(hour);
    [(1.0 - t) * a.sky_gain() / g, t * b.sky_gain() / g]
}

/// Up-facing (+Y) irradiance of the blended maps relative to noon at equal intensity.
pub fn env_up(hour: f32) -> f32 {
    let (a, b, _) = env_blend(hour);
    let [wa, wb] = env_weights(hour);
    wa * a.up_vs_noon() + wb * b.up_vs_noon()
}

/// The camera's IBL intensity while `bound`'s maps are still on it and the blend is not yet
/// written: the up-facing light the blend would give at `sky`, so the wait for the download does
/// not step the light an orbit camera mostly sees. `sky` exactly when the blend is `bound` alone.
pub fn unblended_intensity(sky: f32, hour: f32, bound: Keyframe) -> f32 {
    let up = env_up(hour);
    if up == bound.up_vs_noon() {
        sky
    } else {
        sky * up / bound.up_vs_noon()
    }
}

/// Points each look-dev camera at the blended keyframe maps ([`crate::env_blend`]) and keeps its
/// intensity on `Atmosphere.sky`. Does nothing until the clock first leaves the untouched noon
/// default; then it loads all four pairs (the dawn, dusk and night pairs are about 12 MiB, so they
/// are not part of the initial download), creates the blend target and hands the GPU pass its job.
/// A camera moves from its keyframe maps to the target only once the pass has written it; until
/// then [`unblended_intensity`] holds its up-facing light. A camera whose maps are neither a
/// keyframe pair nor the target is left alone. Runs after `apply_time_of_day`.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn blend_env_keyframes(
    tod: Res<TimeOfDay>,
    scenario: Res<ActiveScenario>,
    server: Option<Res<AssetServer>>,
    images: Option<ResMut<Assets<Image>>>,
    blend: Option<ResMut<crate::env_blend::EnvBlend>>,
    mut maps: Local<Vec<(Keyframe, Handle<Image>, Handle<Image>)>>,
    mut target: Local<Option<(Handle<Image>, Handle<Image>)>>,
    mut cams: Query<(&mut EnvironmentMapLight, Option<&mut Skybox>), With<Camera3d>>,
) {
    let Some(server) = server else {
        return;
    };
    if !lookdev(scenario.0) || (maps.is_empty() && !leaves_default(*tod)) {
        return;
    }
    if maps.is_empty() {
        *maps = Keyframe::ALL
            .iter()
            .map(|&k| {
                (
                    k,
                    server.load(k.diffuse_path()),
                    server.load(k.specular_path()),
                )
            })
            .collect();
    }
    let pair = |k: Keyframe| maps.iter().find(|m| m.0 == k);
    let loaded =
        |k: Keyframe| pair(k).is_some_and(|(_, d, s)| server.is_loaded(d) && server.is_loaded(s));
    if target.is_none()
        && let Some(mut images) = images
        && let Some(noon) = pair(Keyframe::Noon)
        && let (Some(d), Some(s)) = (images.get(&noon.1), images.get(&noon.2))
    {
        let (d, s) = (
            crate::env_blend::target_like(d),
            crate::env_blend::target_like(s),
        );
        *target = Some((images.add(d), images.add(s)));
    }
    let (from, to, _) = env_blend(tod.hour);
    let mut written = false;
    if let (Some(mut blend), Some((td, ts))) = (blend, target.as_ref()) {
        if loaded(from)
            && loaded(to)
            && let (Some(f), Some(t)) = (pair(from), pair(to))
        {
            let job = crate::env_blend::EnvBlendJob {
                from: [f.1.id(), f.2.id()],
                to: [t.1.id(), t.2.id()],
                target: [td.id(), ts.id()],
                weights: env_weights(tod.hour),
            };
            if blend.job != Some(job) {
                blend.job = Some(job);
            }
        }
        written = blend.written();
    }
    let a = atmosphere(tod.hour);
    for (mut env, sky) in &mut cams {
        let mut sky = sky;
        let on_target = target
            .as_ref()
            .is_some_and(|(_, s)| s.id() == env.specular_map.id());
        let i = if on_target {
            a.sky
        } else {
            let Some(bound) = maps
                .iter()
                .find(|m| m.2.id() == env.specular_map.id())
                .map(|m| m.0)
            else {
                continue;
            };
            match target.as_ref() {
                Some((d, s)) if written => {
                    env.diffuse_map = d.clone();
                    env.specular_map = s.clone();
                    if let Some(sky) = sky.as_mut() {
                        sky.image = Some(s.clone());
                    }
                    a.sky
                }
                _ => unblended_intensity(a.sky, tod.hour, bound),
            }
        };
        if env.intensity != i {
            env.intensity = i;
        }
        if let Some(mut sky) = sky
            && sky.brightness != i
        {
            sky.brightness = i;
        }
    }
}

/// The clock has left the untouched noon default (Auto off), the state every capture is made in.
pub fn leaves_default(t: TimeOfDay) -> bool {
    !(t.is_noon() && !t.auto)
}

/// The sky layer's uniform (`sky.wesl` `Sky`). `w` of `sun` and `moon` is the body's visibility
/// (0 below the horizon), `star` the star field's.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType, Reflect)]
pub struct SkyParams {
    pub sun: Vec4,
    pub sun_color: Vec4,
    pub moon: Vec4,
    pub moon_color: Vec4,
    pub star: f32,
}

/// The moon disc's brightness at the horizon, against 1 at full moonlight: it stays a visible disc
/// while it rises, where its light (`moon_lux`) is still near 0.
const MOON_FLOOR: f32 = 0.35;

/// The layer's uniform for `a`. `walking`: the camera draws its environment specular map (the
/// keyframe blend) as its skybox, which already holds the baked sun, so the disc is left out.
pub fn sky_params(a: &Atmosphere, walking: bool) -> SkyParams {
    let up = |y: f32| smoothstep(-0.03, 0.02, y);
    let lin = |c: Color| {
        let l = c.to_linear();
        Vec4::new(l.red, l.green, l.blue, 0.0)
    };
    SkyParams {
        sun: a
            .sun_dir
            .extend(if walking { 0.0 } else { up(a.sun_dir.y) }),
        sun_color: lin(a.sun_color),
        moon: a.moon_dir.extend(up(a.moon_dir.y)),
        moon_color: lin(a.moon_color)
            .with_w(MOON_FLOOR + (1.0 - MOON_FLOOR) * a.moon_lux / crate::hooks::MOON_LUX_PEAK),
        star: a.star,
    }
}

/// The layer shows once the clock has left the default (`departed`, latched by the caller so
/// scrubbing back to noon keeps the sun) while the sun, the moon or the stars are up.
pub fn sky_visible(departed: bool, a: &Atmosphere) -> bool {
    departed && (a.sun_dir.y > -0.03 || a.moon_dir.y > -0.03 || a.star > 0.0)
}

/// The sun disc, moon disc and stars (`sky.wesl`): unlit, added onto the background only.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct SkyMaterial {
    #[uniform(100)]
    pub params: SkyParams,
}

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        SKY_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SKY_SHADER.into()
    }

    /// Premultiplied blending with the shader's alpha 0: an additive layer.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    /// Sorts before every other transparent draw, so mist and affordances blend over the sky.
    fn depth_bias(&self) -> f32 {
        -1.0e9
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        // The vertex stage puts every fragment at reverse-Z depth 0 (infinitely far), so with this
        // test only pixels no geometry wrote take the layer.
        descriptor.primitive.cull_mode = None;
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_compare = Some(CompareFunction::GreaterEqual);
            ds.depth_write_enabled = Some(false);
        }
        Ok(())
    }
}

/// The spawned layer and whether the clock has left the default since startup.
#[derive(Default)]
pub struct SkyLayer {
    entity: Option<(Entity, Handle<SkyMaterial>)>,
    departed: bool,
}

/// Spawns the sky layer the first time it shows (never at the untouched default, so default
/// captures draw what they drew before) and keeps its uniform and visibility on the atmosphere.
/// Not a `SceneEntity`: it outlives scenario and tier respawns, and hides outside look-dev.
#[allow(clippy::too_many_arguments)]
pub fn sync_sky_layer(
    mut commands: Commands,
    tod: Res<TimeOfDay>,
    scenario: Res<ActiveScenario>,
    mut layer: Local<SkyLayer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<SkyMaterial>>,
    walkers: Query<Has<Skybox>, With<Camera3d>>,
    mut vis: Query<&mut Visibility>,
) {
    layer.departed |= leaves_default(*tod);
    let a = atmosphere(tod.hour);
    let show = lookdev(scenario.0) && sky_visible(layer.departed, &a);
    let live = layer
        .entity
        .as_ref()
        .is_some_and(|(e, _)| vis.get(*e).is_ok());
    if !show && !live {
        return;
    }
    let params = sky_params(&a, walkers.iter().any(|w| w));
    if !live {
        let mat = mats.add(SkyMaterial { params });
        let e = commands
            .spawn((
                Mesh3d(meshes.add(sky_mesh())),
                MeshMaterial3d(mat.clone()),
                Transform::default(),
                Visibility::Visible,
                NoFrustumCulling,
                NotShadowCaster,
                Name::new("sky layer"),
            ))
            .id();
        layer.entity = Some((e, mat));
        return;
    }
    let Some((e, mat)) = layer.entity.as_ref() else {
        return;
    };
    if show
        && let Some(m) = mats.get(mat)
        && m.params != params
        && let Some(mut m) = mats.get_mut(mat)
    {
        m.params = params;
    }
    let want = if show {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    if let Ok(mut v) = vis.get_mut(*e)
        && *v != want
    {
        *v = want;
    }
}

/// A unit-ish cube around the origin: the vertex stage reads its positions as view directions.
fn sky_mesh() -> Mesh {
    Mesh::from(Cuboid::new(2.0, 2.0, 2.0))
}

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            MaterialPlugin::<SkyMaterial>::default(),
            crate::env_blend::EnvBlendPlugin,
        ))
        .add_systems(
            Update,
            sync_sky_layer.after(crate::hooks::apply_time_of_day),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::KitHooks,
        hooks::{DaySpeed, NOON},
        lighting::IBL_INTENSITY,
    };

    /// Each keyframe's per-face diffuse irradiance relative to noon (+X, -X, +Y, -Y, +Z, -Z):
    /// `diffuseFacesVsNoon` in `assets-source/lookdev/lookdev.json`, noon all 1.
    fn faces(k: Keyframe) -> [f32; 6] {
        if k == Keyframe::Noon {
            return [1.0; 6];
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets-source/lookdev/lookdev.json"
        );
        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let f = &doc["iblKeyframes"]["keyframes"][k.stem()]["diffuseFacesVsNoon"];
        std::array::from_fn(|i| f[i].as_f64().unwrap() as f32)
    }

    /// The diffuse light on each face direction at `hour` relative to noon, with the day curve the
    /// whole map shares (`atmosphere`'s night-floor-to-1 day curve) left out: the blend's gain times the
    /// texel mix of the two keyframes, what the blended map gives at intensity `sky / curve`.
    fn blend_light(hour: f32, faces: &dyn Fn(Keyframe) -> [f32; 6]) -> [f32; 6] {
        let (a, b, _) = env_blend(hour);
        let [wa, wb] = env_weights(hour);
        let (fa, fb) = (faces(a), faces(b));
        std::array::from_fn(|i| env_gain(hour) * (wa * fa[i] + wb * fb[i]))
    }

    /// The largest change of any face's light over `window` hours of clock, as a fraction of the
    /// larger of the two, sampling every 0.01 h across the day.
    fn worst_step(light: &dyn Fn(f32) -> [f32; 6], window: f32) -> (f32, f32, usize) {
        let mut worst = (0.0, 0.0, 0);
        for i in 0..2400 {
            let h = i as f32 / 100.0;
            let (l0, l1) = (light(h), light(h + window));
            for f in 0..6 {
                let step = (l1[f] - l0[f]).abs() / l0[f].max(l1[f]);
                if step > worst.0 {
                    worst = (step, h, f);
                }
            }
        }
        worst
    }

    #[test]
    fn env_blend_spans_neighbouring_keyframes_around_the_clock() {
        assert_eq!(env_blend(0.0), (Keyframe::Night, Keyframe::Dawn, 0.0));
        assert_eq!(env_blend(3.25), (Keyframe::Night, Keyframe::Dawn, 0.5));
        assert_eq!(env_blend(9.25), (Keyframe::Dawn, Keyframe::Noon, 0.5));
        assert_eq!(env_blend(14.75), (Keyframe::Noon, Keyframe::Dusk, 0.5));
        assert_eq!(env_blend(20.75), (Keyframe::Dusk, Keyframe::Night, 0.5));
        let (a, b, t) = env_blend(23.99);
        assert_eq!((a, b), (Keyframe::Dusk, Keyframe::Night));
        assert!(t > 0.9999, "{t}");
        assert_eq!(env_blend(-1.0), env_blend(23.0));
        assert_eq!(env_blend(30.0), env_blend(6.0));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(env_blend(bad), (Keyframe::Noon, Keyframe::Dusk, 0.0));
            assert_eq!(env_weights(bad), [1.0, 0.0]);
            assert_eq!(env_gain(bad), 1.0);
        }
        for i in 0..2400 {
            let h = i as f32 / 100.0;
            let [wa, wb] = env_weights(h);
            assert!((wa + wb - 1.0).abs() < 1e-6, "{h}");
            assert!(
                (0.0..=1.0).contains(&wa) && (0.0..=1.0).contains(&wb),
                "{h}"
            );
            // The weight eases in and out of each keyframe, so the mix moves slowest at its hours.
            let g = |h: f32| env_gain(h);
            assert!((g(h + 0.01) - g(h)).abs() < 0.02, "{h}");
        }
    }

    /// At a keyframe's hour the blend is that keyframe alone at the gain it had before the blend:
    /// weight exactly 1, gain exactly its own, so the sky intensity is unchanged bit for bit.
    #[test]
    fn a_keyframe_hour_is_that_keyframe_alone() {
        for k in Keyframe::ALL {
            let h = k.hour();
            let (a, _, t) = env_blend(h);
            assert_eq!((a, t), (k, 0.0), "{k:?}");
            assert_eq!(env_weights(h), [1.0, 0.0], "{k:?}");
            assert_eq!(env_gain(h).to_bits(), k.sky_gain().to_bits(), "{k:?}");
            assert_eq!(env_up(h), k.up_vs_noon(), "{k:?}");
            assert_eq!(unblended_intensity(1500.0, h, k), 1500.0, "{k:?}");
        }
        assert_eq!(env_gain(24.0), Keyframe::Night.sky_gain());
    }

    /// The fix for the swap's pop: on every face direction, the blended light changes by at most
    /// 5% of the larger value over 0.1 h of clock (0.25 s at the fastest day, 1 minute; a whole
    /// span between keyframes takes 14 to 16 s there). The swap at each midpoint stepped the worst
    /// face by 75% in one frame. The day curve every face shares (`NIGHT_SKY_FLOOR` up to 1) is not part
    /// of the blend and is left out: on its own it steps about 25% per 0.1 h near the horizon
    /// crossings, which the test prints.
    #[test]
    fn the_blend_moves_every_face_under_5_percent_per_tenth_of_an_hour() {
        let (step, h, f) = worst_step(&|h| blend_light(h, &faces), 0.1);
        let swap = |h: f32| {
            let (a, b, t) = env_blend(h);
            let k = if t < 0.5 { a } else { b };
            let fk = faces(k);
            std::array::from_fn(|i| k.sky_gain() * fk[i])
        };
        let (before, bh, bf) = worst_step(&swap, 0.1);
        let lit = |h: f32| {
            let l = blend_light(h, &faces);
            let curve = atmosphere(h).sky / env_gain(h) / IBL_INTENSITY;
            std::array::from_fn(|i| curve * l[i])
        };
        let (with_curve, ch, cf) = worst_step(&lit, 0.1);
        println!(
            "per 0.1 h, worst face: swap {before:.4} (h {bh}, face {bf}), blend {step:.4} \
             (h {h}, face {f}), blend with the day curve {with_curve:.4} (h {ch}, face {cf})"
        );
        assert!(step < 0.05, "{step} at {h} face {f}");
        assert!(before > 0.5, "the swap model must show the pop: {before}");
    }

    #[test]
    fn noon_is_the_lookdev_sky() {
        assert_eq!(Keyframe::Noon.sky_gain(), 1.0);
        assert_eq!(atmosphere(NOON).sky, IBL_INTENSITY);
        assert_eq!(
            Keyframe::Noon.diffuse_path(),
            "kit://p1/ibl/noon.diffuse.ktx2"
        );
        assert_eq!(
            Keyframe::Noon.specular_path(),
            "kit://p1/ibl/noon.specular.ktx2"
        );
    }

    #[test]
    fn star_intensity_is_zero_at_noon_and_one_at_midnight() {
        assert_eq!(atmosphere(NOON).star, 0.0);
        assert_eq!(atmosphere(0.0).star, 1.0);
        assert_eq!(sky_params(&atmosphere(0.0), false).star, 1.0);
        assert_eq!(sky_params(&atmosphere(NOON), false).star, 0.0);
    }

    /// The sky intensity is the Task 1 curve times the blend's gain, and dawn and dusk lift their
    /// up-facing light back to noon's.
    #[test]
    fn sky_gain_follows_the_blend() {
        for h in [3.0, 6.5, 9.25, 14.75, 17.5, 21.0] {
            let a = atmosphere(h);
            let curve = a.sky / env_gain(h) / IBL_INTENSITY;
            assert!(
                (crate::hooks::NIGHT_SKY_FLOOR..=1.0).contains(&curve),
                "{h} {curve}"
            );
        }
        let a = atmosphere(6.0);
        let b = atmosphere(10.0);
        assert!(
            a.sky > b.sky * crate::hooks::NIGHT_SKY_FLOOR,
            "{} {}",
            a.sky,
            b.sky
        );
        assert!((Keyframe::Dawn.sky_gain() * 0.5997 - 1.0).abs() < 1e-6);
        assert!((Keyframe::Dusk.sky_gain() * 0.6008 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn keyframe_constants_match_the_bake_provenance() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets-source/lookdev/lookdev.json"
        );
        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let keys = &doc["iblKeyframes"]["keyframes"];
        for k in [Keyframe::Night, Keyframe::Dawn, Keyframe::Dusk] {
            let e = &keys[k.stem()];
            let up = e["diffuseUpVsNoon"].as_f64().unwrap() as f32;
            assert_eq!(k.up_vs_noon(), up, "{k:?}");
            assert_eq!(e["diffuseMeanVsNoon"].as_f64(), Some(1.0), "{k:?}");
            if let Some(h) = e["hour"].as_f64() {
                assert_eq!(k.hour(), h as f32, "{k:?}");
            }
            let file = format!(
                "{}/../../assets/kit/p1/ibl/{}.diffuse.ktx2",
                env!("CARGO_MANIFEST_DIR"),
                k.stem()
            );
            assert!(std::path::Path::new(&file).exists(), "{file}");
        }
        assert!(keys["night"]["hour"].is_null());
    }

    /// While the keyframes are still loading, the camera's own keyframe maps are rescaled so the
    /// up-facing light is what the blend would give.
    #[test]
    fn an_unwritten_blend_keeps_the_up_facing_light_continuous() {
        for h in [3.0, 3.5, 9.0, 9.5, 15.0, 20.5, 21.0] {
            let a = atmosphere(h);
            for bound in Keyframe::ALL {
                let i = unblended_intensity(a.sky, h, bound);
                let got = i * bound.up_vs_noon();
                let target = a.sky * env_up(h);
                assert!((got / target - 1.0).abs() < 1e-5, "{h} {bound:?}");
            }
        }
        let up = |h: f32| atmosphere(h).sky * env_up(h);
        let (step, h, _) = worst_step(&|h| [up(h); 6], 0.01);
        assert!(step < 0.05, "{step} at {h}");
    }

    fn tod(hour: f32, auto: bool) -> TimeOfDay {
        TimeOfDay {
            hour,
            auto,
            speed: if auto { DaySpeed::Min5 } else { DaySpeed::Off },
        }
    }

    #[test]
    fn sky_layer_is_hidden_at_the_untouched_noon_default() {
        let t = TimeOfDay::default();
        assert!(!leaves_default(t));
        assert!(!sky_visible(leaves_default(t), &atmosphere(t.hour)));
        let night_hooks = TimeOfDay::for_hooks(KitHooks::Night);
        assert!(
            !leaves_default(night_hooks),
            "kit_hooks=night stays at noon"
        );
        assert!(!sky_visible(false, &atmosphere(NOON)));
    }

    #[test]
    fn sky_layer_shows_once_the_clock_has_left_the_default() {
        for h in [0.0, 5.0, 6.5, 10.0, 17.75, 22.0] {
            assert!(leaves_default(tod(h, false)), "{h}");
            assert!(sky_visible(true, &atmosphere(h)), "{h}");
        }
        assert!(leaves_default(tod(NOON, true)));
        assert!(
            sky_visible(true, &atmosphere(NOON)),
            "scrubbed back to noon"
        );
        assert!(leaves_default(TimeOfDay::for_hooks(KitHooks::Dusk)));
    }

    #[test]
    fn sky_params_follow_the_atmosphere() {
        let night = sky_params(&atmosphere(0.0), false);
        assert_eq!(night.sun.w, 0.0, "the sun is below the horizon");
        assert!(night.moon.w > 0.9);
        assert_eq!(night.moon_color.w, 1.0, "full moonlight");
        let day = sky_params(&atmosphere(10.0), false);
        assert_eq!(day.sun.w, 1.0);
        assert_eq!(day.moon.w, 0.0, "the moon is below the horizon");
        assert_eq!(day.moon_color.w, MOON_FLOOR);
        let a = atmosphere(10.0);
        assert_eq!(day.sun.truncate(), a.sun_dir);
        // A walker's skybox is the bound keyframe's map, which already carries its sun.
        assert_eq!(sky_params(&a, true).sun.w, 0.0);
        // Nothing is ever up that draws below the horizon.
        assert!(!sky_visible(
            true,
            &Atmosphere {
                sun_dir: Vec3::NEG_Y,
                moon_dir: Vec3::NEG_Y,
                star: 0.0,
                ..a
            }
        ));
    }
}
