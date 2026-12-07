//! Environment keyframes and the procedural sky layer (P5 day/night, S1).
//!
//! Bevy 0.20.1's camera `EnvironmentMapLight` holds one diffuse and one specular map and no blend
//! weight, so the camera swaps to the nearer baked keyframe at each midpoint between keyframe hours
//! ([`env_keyframe`]). Every keyframe is baked to the noon diffuse map's mean luminance
//! (`make lookdev-ibl-keyframes`); `hooks::atmosphere` scales dawn and dusk by [`Keyframe::sky_gain`]
//! so the up-facing light, what the orbit camera mostly sees, is continuous across each swap.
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

/// The keyframe nearer `hour` (around the clock), so the camera swaps at the midpoints between
/// keyframe hours. Noon for 12.0 exactly and for a non-finite hour.
pub fn env_keyframe(hour: f32) -> Keyframe {
    if hour == crate::hooks::NOON || !hour.is_finite() {
        return Keyframe::Noon;
    }
    let h = hour.rem_euclid(24.0);
    let dist = |k: Keyframe| {
        let d = (h - k.hour()).abs();
        d.min(24.0 - d)
    };
    Keyframe::ALL
        .into_iter()
        .min_by(|a, b| dist(*a).total_cmp(&dist(*b)))
        .unwrap_or(Keyframe::Noon)
}

/// The camera's IBL intensity while `bound`'s maps are still on it and `want`'s are loading: the
/// up-facing light `want` would give at `sky`, so a swap waiting on a download does not step.
pub fn bound_intensity(sky: f32, want: Keyframe, bound: Keyframe) -> f32 {
    if want == bound {
        sky
    } else {
        sky * want.up_vs_noon() / bound.up_vs_noon()
    }
}

/// Swaps each look-dev camera's environment maps to [`env_keyframe`]'s pair, keeping
/// `Atmosphere.sky` continuous through [`bound_intensity`]. Does nothing until the clock first
/// leaves the untouched noon default; then it loads all four pairs (the dawn, dusk and night pairs
/// are about 12 MiB, so they are not part of the initial download) and swaps a camera only once
/// the target pair has been loaded for a frame, so the render world has it when the handles move.
/// A camera whose maps are not a keyframe pair is left alone. Runs after `apply_time_of_day`.
#[allow(clippy::type_complexity)]
pub fn swap_env_keyframe(
    tod: Res<TimeOfDay>,
    scenario: Res<ActiveScenario>,
    server: Option<Res<AssetServer>>,
    mut maps: Local<Vec<(Keyframe, Handle<Image>, Handle<Image>)>>,
    mut ready: Local<[bool; 4]>,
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
    let loaded: Vec<bool> = maps
        .iter()
        .map(|(_, d, s)| server.is_loaded(d) && server.is_loaded(s))
        .collect();
    let a = atmosphere(tod.hour);
    let want = env_keyframe(tod.hour);
    let wi = Keyframe::ALL.iter().position(|&k| k == want).unwrap_or(2);
    let swappable = ready[wi] && loaded[wi];
    for (mut env, sky) in &mut cams {
        let Some(mut bound) = maps
            .iter()
            .find(|m| m.2.id() == env.specular_map.id())
            .map(|m| m.0)
        else {
            continue;
        };
        let mut sky = sky;
        if bound != want && swappable {
            let (_, d, s) = &maps[wi];
            env.diffuse_map = d.clone();
            env.specular_map = s.clone();
            if let Some(sky) = sky.as_mut() {
                sky.image = Some(s.clone());
            }
            bound = want;
        }
        let i = bound_intensity(a.sky, want, bound);
        if env.intensity != i {
            env.intensity = i;
        }
        if let Some(mut sky) = sky
            && sky.brightness != i
        {
            sky.brightness = i;
        }
    }
    for (r, l) in ready.iter_mut().zip(loaded) {
        *r = l;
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

/// The layer's uniform for `a`. `walking`: the camera draws the bound keyframe as its skybox, whose
/// specular map already holds the baked sun, so the disc is left out.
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
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default())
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

    fn midpoints() -> Vec<(f32, Keyframe, Keyframe)> {
        let mut ks = Keyframe::ALL.to_vec();
        ks.sort_by(|a, b| a.hour().total_cmp(&b.hour()));
        (0..ks.len())
            .map(|i| {
                let (a, b) = (ks[i], ks[(i + 1) % ks.len()]);
                let span = (b.hour() - a.hour()).rem_euclid(24.0);
                ((a.hour() + span / 2.0).rem_euclid(24.0), a, b)
            })
            .collect()
    }

    #[test]
    fn env_keyframe_changes_only_at_midpoints_and_covers_every_hour() {
        let mids = midpoints();
        assert_eq!(
            mids.iter().map(|m| m.0).collect::<Vec<_>>(),
            vec![3.25, 9.25, 14.75, 20.75]
        );
        let mut seen = std::collections::HashSet::new();
        let steps = 24 * 400;
        for i in 0..steps {
            let (h0, h1) = (i as f32 / 400.0, (i + 1) as f32 / 400.0);
            let (k0, k1) = (env_keyframe(h0), env_keyframe(h1 % 24.0));
            seen.insert(k0);
            if k0 != k1 {
                let m = mids
                    .iter()
                    .find(|m| m.0 >= h0 && m.0 <= h1)
                    .unwrap_or_else(|| panic!("{k0:?} -> {k1:?} between {h0} and {h1}"));
                assert_eq!((k0, k1), (m.1, m.2));
            }
        }
        assert_eq!(seen.len(), 4, "{seen:?}");
        for k in Keyframe::ALL {
            assert_eq!(env_keyframe(k.hour()), k);
        }
        assert_eq!(env_keyframe(23.99), Keyframe::Night);
        assert_eq!(env_keyframe(-1.0), Keyframe::Night);
        assert_eq!(env_keyframe(30.0), Keyframe::Dawn);
    }

    #[test]
    fn env_keyframe_at_noon_is_noon() {
        assert_eq!(env_keyframe(NOON), Keyframe::Noon);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(env_keyframe(bad), Keyframe::Noon);
        }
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

    /// The light on an up-facing surface, sky intensity times the bound keyframe's +Y irradiance,
    /// steps by less than 15% across every swap.
    #[test]
    fn up_facing_light_steps_under_15_percent_at_every_midpoint() {
        let up = |h: f32| atmosphere(h).sky * env_keyframe(h).up_vs_noon();
        for (m, a, b) in midpoints() {
            let (before, after) = (up(m - 1e-3), up(m + 1e-3));
            let step = (after / before - 1.0).abs();
            assert!(step < 0.15, "{a:?} -> {b:?} at {m}: {before} -> {after}");
        }
    }

    /// Off the midpoints the curve is the Task 1 curve times the bound keyframe's gain, so the noon
    /// keyframe's hours keep the look-dev sky.
    #[test]
    fn sky_gain_applies_only_to_dawn_and_dusk_hours() {
        for h in [10.0, 12.5, 14.0] {
            assert_eq!(env_keyframe(h), Keyframe::Noon);
        }
        let a = atmosphere(6.0);
        let b = atmosphere(10.0);
        assert!(a.sky > b.sky * 0.08, "{} {}", a.sky, b.sky);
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

    /// While the target keyframe's maps are still loading, the bound maps are rescaled so the
    /// up-facing light is what the target would give.
    #[test]
    fn a_pending_swap_keeps_the_up_facing_light_continuous() {
        for h in [3.0, 3.5, 9.0, 9.5, 15.0, 20.5, 21.0] {
            let a = atmosphere(h);
            let want = env_keyframe(h);
            for bound in Keyframe::ALL {
                let i = bound_intensity(a.sky, want, bound);
                let got = i * bound.up_vs_noon();
                let target = a.sky * want.up_vs_noon();
                assert!((got / target - 1.0).abs() < 1e-5, "{h} {bound:?}");
            }
            assert_eq!(bound_intensity(a.sky, want, want), a.sky);
        }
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
