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
//! (`assets/shaders/sky.wesl`), with the clouds a quarter-resolution pass draws
//! ([`crate::sky_cloud_pass`]). It is spawned the first time it shows, so the
//! untouched noon default draws exactly what it drew before.
//!
//! A walker sees the environment as a `Skybox`. The baked keyframes each hold their own sun as a
//! few hard texels of mip 0 (dawn and dusk a 1-by-2 texel spike of 25,000 to 35,000 against a sky
//! near 10, noon a 65,504 core in a halo), at their bake hour's position. Blended across the clock
//! they put a second and third sun in the sky away from the light, and magnified at eye height a
//! dawn or dusk spike draws as a small white square (the owner's 14:00 report, 2026-12-10, with
//! dusk at 0.42 of the blend). So the walker's sky is its own map ([`sky_map`]): each keyframe's
//! specular mip 0 with the sun taken out, blended like the lighting maps, and the sky layer draws
//! the one sun disc where the light comes from. The lighting maps keep their suns.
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
    hooks::{Atmosphere, TimeOfDay, atmosphere, lookdev, smoothstep, sun_arc},
    sky_cloud_pass::{SkyCloudPassPlugin, SkyClouds},
    weather::WeatherFrame,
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

    /// The angular radius (degrees) around the keyframe's brightest texel that [`sky_map`] clears
    /// of its baked sun. Dawn and dusk are a 1-by-2 texel spike on a smooth horizon glow; noon's
    /// sun sits in a bright cloud whose sun-lit halo runs past 12 degrees. Night has no sun.
    pub fn sun_radius_deg(self) -> Option<f32> {
        match self {
            Keyframe::Night => None,
            Keyframe::Dawn | Keyframe::Dusk => Some(1.5),
            Keyframe::Noon => Some(20.0),
        }
    }
}

/// The unit direction a cubemap texel stands for, in the cube's own frame (+X, -X, +Y, -Y, +Z,
/// -Z faces, texel centres). Bevy's skybox and IBL look up `(x, y, -z)` for world `(x, y, z)`.
pub fn cube_dir(face: usize, x: usize, y: usize, size: usize) -> Vec3 {
    let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
    match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    }
    .normalize()
}

/// Rec.709 luminance of an RGBA16F texel.
fn luma(t: &[half::f16]) -> f32 {
    0.2126 * t[0].to_f32() + 0.7152 * t[1].to_f32() + 0.0722 * t[2].to_f32()
}

/// Clears the baked sun out of RGBA16F cube texels (`faces` of `size` squared, face-major). The
/// texels within `radius_deg` of the brightest texel that are brighter than the brightest
/// luminance in the two degrees just outside the radius (the cap) are filled with the sky around
/// them: each takes the mean colour of its 8 same-face neighbours that are not over the cap, the
/// outermost first, until none is left. Capping alone left a dawn or dusk spike's texels at the
/// cap, half again the sky beside them, which still drew as a faint rectangle. Returns the
/// brightest texel's direction in the cube frame and the cap.
pub fn strip_sun(texels: &mut [half::f16], size: usize, radius_deg: f32) -> (Vec3, f32) {
    let texel = |i: usize| (i / (size * size), i % size, (i / size) % size);
    let n = texels.len() / 4;
    let Some(sun) = (0..n).max_by(|&a, &b| {
        luma(&texels[a * 4..a * 4 + 4]).total_cmp(&luma(&texels[b * 4..b * 4 + 4]))
    }) else {
        return (Vec3::Y, 0.0);
    };
    let (f, x, y) = texel(sun);
    let sun = cube_dir(f, x, y, size);
    let (inner, outer) = (
        radius_deg.to_radians().cos(),
        (radius_deg + 2.0).to_radians().cos(),
    );
    let angle = |i: usize| {
        let (f, x, y) = texel(i);
        cube_dir(f, x, y, size).dot(sun)
    };
    let cap = (0..n)
        .filter(|&i| (outer..inner).contains(&angle(i)))
        .map(|i| luma(&texels[i * 4..i * 4 + 4]))
        .fold(0.0f32, f32::max);
    let mut hot: Vec<bool> = (0..n)
        .map(|i| angle(i) >= inner && luma(&texels[i * 4..i * 4 + 4]) > cap)
        .collect();
    let mut left: Vec<usize> = (0..n).filter(|&i| hot[i]).collect();
    while !left.is_empty() {
        let mut filled = vec![];
        for &i in &left {
            let (f, x, y) = texel(i);
            let (mut sum, mut k) = ([0.0f32; 3], 0.0f32);
            for (dx, dy) in (-1i32..=1).flat_map(|dx| (-1i32..=1).map(move |dy| (dx, dy))) {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if (dx, dy) == (0, 0)
                    || !(0..size as i32).contains(&nx)
                    || !(0..size as i32).contains(&ny)
                {
                    continue;
                }
                let j = f * size * size + ny as usize * size + nx as usize;
                if !hot[j] {
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += texels[j * 4 + c].to_f32();
                    }
                    k += 1.0;
                }
            }
            if k > 0.0 {
                filled.push((i, sum.map(|s| s / k)));
            }
        }
        // Isolated from any cooler neighbour on its face (none in the shipped keyframes): cap it.
        if filled.is_empty() {
            for &i in &left {
                let t = &mut texels[i * 4..i * 4 + 4];
                let l = luma(t);
                for c in &mut t[..3] {
                    *c = half::f16::from_f32(c.to_f32() * cap / l);
                }
            }
            break;
        }
        for (i, rgb) in filled {
            for (c, v) in rgb.into_iter().enumerate() {
                texels[i * 4 + c] = half::f16::from_f32(v);
            }
            hot[i] = false;
        }
        left.retain(|&i| hot[i]);
    }
    (sun, cap)
}

/// The walker's sky for keyframe `k`: mip 0 of its specular map (the HDRI-sharp level the skybox
/// samples) with [`strip_sun`] applied, a one-level RGBA16F cubemap with the source's sampler.
/// `None` when the source is not a readable RGBA16F cubemap.
pub fn sky_map(specular: &Image, k: Keyframe) -> Option<Image> {
    let d = &specular.texture_descriptor;
    let size = d.size.width as usize;
    let len = 6 * size * size * 8;
    let data = specular.data.as_ref()?;
    if d.format != crate::env_blend::FORMAT
        || d.size.depth_or_array_layers != 6
        || d.size.height != d.size.width
        || data.len() < len
    {
        return None;
    }
    let mut texels: Vec<half::f16> = data[..len]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&b| half::f16::from_le_bytes(b))
        .collect();
    if let Some(r) = k.sun_radius_deg() {
        strip_sun(&mut texels, size, r);
    }
    let bytes: Vec<u8> = texels
        .iter()
        .flat_map(|t| t.to_bits().to_le_bytes())
        .collect();
    let mut img = Image::new(
        d.size,
        d.dimension,
        bytes,
        crate::env_blend::FORMAT,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_view_descriptor = Some(bevy::render::render_resource::TextureViewDescriptor {
        dimension: Some(bevy::render::render_resource::TextureViewDimension::Cube),
        ..default()
    });
    img.sampler = specular.sampler.clone();
    Some(img)
}

/// Sun elevation sine above which the noon keyframe holds alone: the sun's centre on the horizon.
/// Owner 2026-12-10: the sunset glow starts only once the sun is half below the horizon (and the
/// sunrise glow is gone once it is half up).
const NOON_HOLD_ELEV: f32 = 0.0;
/// Sun elevation sine below which the night keyframe holds alone: where `atmosphere`'s stars are
/// fully out (`star`'s lower edge).
const NIGHT_HOLD_ELEV: f32 = -0.36;

impl Keyframe {
    /// The sun elevation sine at which the blend is this keyframe alone: dawn and dusk at their
    /// hold hours with the sun about 6 degrees below the horizon (their skies peak in the
    /// twilight, not at the bake hour's 6 degrees up), noon and night at their hold edges.
    fn hold_elev(self) -> f32 {
        match self {
            Keyframe::Noon => NOON_HOLD_ELEV,
            Keyframe::Night => NIGHT_HOLD_ELEV,
            Keyframe::Dawn | Keyframe::Dusk => sun_arc(self.hold_hour()).1,
        }
    }

    /// The hour the blend is this keyframe alone: half an hour before sunrise and after sunset for
    /// dawn and dusk (the sun arc crosses the horizon at 06:00 and 18:00), midway between the
    /// sun's centre on the horizon and the night edge; [`Keyframe::hour`] for noon and night.
    pub fn hold_hour(self) -> f32 {
        match self {
            Keyframe::Dawn => 5.25,
            Keyframe::Dusk => 18.75,
            Keyframe::Night | Keyframe::Noon => self.hour(),
        }
    }
}

/// The keyframes either side of `hour` in [`Keyframe::hold_hour`] order and the weight of the later
/// one, eased (smoothstep) on the sun's elevation between the two keyframes' [`Keyframe::hold_elev`],
/// not on the clock: the dusk sky comes in only as the sun lowers past [`NOON_HOLD_ELEV`], is whole
/// at 18:45 and is gone once the sun is [`NIGHT_HOLD_ELEV`] below the horizon. 0 exactly at the
/// earlier keyframe's hold hour. `(Noon, Dusk, 0.0)` for a non-finite hour.
pub fn env_blend(hour: f32) -> (Keyframe, Keyframe, f32) {
    if !hour.is_finite() {
        return (Keyframe::Noon, Keyframe::Dusk, 0.0);
    }
    let h = hour.rem_euclid(24.0);
    let all = Keyframe::ALL;
    let i = all.iter().rposition(|k| k.hold_hour() <= h).unwrap_or(0);
    let (a, b) = (all[i], all[(i + 1) % all.len()]);
    (a, b, smoothstep(a.hold_elev(), b.hold_elev(), sun_arc(h).1))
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

/// The walker's sky once the sun-stripped blend ([`sky_map`]) is written: what a walking camera's
/// `Skybox` shows in place of the specular map. `None` until then (and at the untouched noon
/// default, whose specular map's sun is where the light comes from).
#[derive(Resource, Default, Clone)]
pub struct WalkerSky(pub Option<Handle<Image>>);

/// Points each look-dev camera at the blended keyframe maps ([`crate::env_blend`]) and keeps its
/// intensity on `Atmosphere.sky`. Does nothing until the clock first leaves the untouched noon
/// default; then it loads all four pairs (the dawn, dusk and night pairs are about 12 MiB, so they
/// are not part of the initial download), creates the blend target and hands the GPU pass its job.
/// A camera moves from its keyframe maps to the target only once the pass has written it; until
/// then [`unblended_intensity`] holds its up-facing light. A camera whose maps are neither a
/// keyframe pair nor the target is left alone. It also builds each keyframe's [`sky_map`] once its
/// specular map loads, blends them into the walker's sky with the same weights, publishes it as
/// [`WalkerSky`] once written, and points any camera's `Skybox` at it. Runs after
/// `apply_time_of_day`. Clouds count as leaving the default ([`leaves_default`]): a walker under
/// them at the untouched noon needs the sun-stripped sky as much as at any other hour.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn blend_env_keyframes(
    tod: Res<TimeOfDay>,
    scenario: Res<ActiveScenario>,
    server: Option<Res<AssetServer>>,
    images: Option<ResMut<Assets<Image>>>,
    blend: Option<ResMut<crate::env_blend::EnvBlend>>,
    walker_sky: Option<ResMut<WalkerSky>>,
    weather: Option<Res<WeatherFrame>>,
    precip: Option<Res<crate::precip::Precipitation>>,
    flash: Option<Res<crate::hooks::LightningFlash>>,
    mut maps: Local<Vec<(Keyframe, Handle<Image>, Handle<Image>)>>,
    mut skies: Local<Vec<(Keyframe, Handle<Image>)>>,
    mut target: Local<Option<[Handle<Image>; crate::env_blend::MAPS]>>,
    mut cams: Query<(&mut EnvironmentMapLight, Option<&mut Skybox>), With<Camera3d>>,
) {
    let Some(server) = server else {
        return;
    };
    let weather = weather.as_deref().copied().unwrap_or_default();
    let precip = precip.as_deref().copied().unwrap_or_default();
    if !lookdev(scenario.0) || (maps.is_empty() && !leaves_weather_default(*tod, &weather, &precip))
    {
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
    let sky_of = |skies: &[(Keyframe, Handle<Image>)], k: Keyframe| {
        skies.iter().find(|m| m.0 == k).map(|m| m.1.clone())
    };
    if let Some(mut images) = images {
        // Each keyframe's sun-stripped sky, built once its specular map is in.
        for (k, _, s) in maps.iter() {
            if sky_of(&skies, *k).is_none()
                && server.is_loaded(s)
                && let Some(sky) = images.get(s).and_then(|img| sky_map(img, *k))
            {
                skies.push((*k, images.add(sky)));
            }
        }
        if target.is_none()
            && let Some(noon) = pair(Keyframe::Noon)
            && let Some(sky) = sky_of(&skies, Keyframe::Noon)
            && let (Some(d), Some(s), Some(sky)) =
                (images.get(&noon.1), images.get(&noon.2), images.get(&sky))
        {
            let shapes = [d, s, sky].map(crate::env_blend::target_like);
            *target = Some(shapes.map(|t| images.add(t)));
        }
    }
    let loaded = |k: Keyframe| {
        pair(k).is_some_and(|(_, d, s)| server.is_loaded(d) && server.is_loaded(s))
            && sky_of(&skies, k).is_some()
    };
    let (from, to, _) = env_blend(tod.hour);
    let mut written = false;
    if let (Some(mut blend), Some([td, ts, tsky])) = (blend, target.as_ref()) {
        if loaded(from)
            && loaded(to)
            && let (Some(f), Some(t), Some(fsky), Some(tsky_src)) = (
                pair(from),
                pair(to),
                sky_of(&skies, from),
                sky_of(&skies, to),
            )
        {
            let job = crate::env_blend::EnvBlendJob {
                from: [f.1.id(), f.2.id(), fsky.id()],
                to: [t.1.id(), t.2.id(), tsky_src.id()],
                target: [td.id(), ts.id(), tsky.id()],
                weights: env_weights(tod.hour),
            };
            if blend.job != Some(job) {
                blend.job = Some(job);
            }
        }
        written = blend.written();
    }
    let stripped = target.as_ref().filter(|_| written).map(|t| t[2].clone());
    if let Some(mut w) = walker_sky
        && w.0 != stripped
    {
        w.0 = stripped.clone();
    }
    let a = atmosphere(tod.hour);
    let boost = 1.0 + flash.map_or(0.0, |f| f.0);
    for (mut env, sky) in &mut cams {
        let on_target = target
            .as_ref()
            .is_some_and(|t| t[1].id() == env.specular_map.id());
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
                Some([d, s, _]) if written => {
                    env.diffuse_map = d.clone();
                    env.specular_map = s.clone();
                    a.sky
                }
                _ => unblended_intensity(a.sky, tod.hour, bound),
            }
        };
        // A lightning pulse lifts the image-based light only, not the walker's visible sky.
        if env.intensity != i * boost {
            env.intensity = i * boost;
        }
        if let Some(mut sky) = sky {
            if let Some(s) = &stripped
                && sky.image.as_ref() != Some(s)
            {
                sky.image = Some(s.clone());
            }
            if sky.brightness != i {
                sky.brightness = i;
            }
        }
    }
}

/// The clock has left the untouched noon default (Auto off), the state every capture is made in.
pub fn clock_left_default(t: TimeOfDay) -> bool {
    !(t.is_noon() && !t.auto)
}

/// The look has left the untouched default: the clock has moved, or clouds are up. The procedural
/// sky, the sun-stripped walker sky and the clock's light rewrites all start from here, so clear
/// noon draws what it always drew and cloudy noon gets the one sun, the one sky.
pub fn leaves_default(t: TimeOfDay, weather: &WeatherFrame) -> bool {
    clock_left_default(t) || weather.cloud_cover > 0.0
}

/// [`leaves_default`], and also any precipitation, fog or storm: fog, rain or snow at the
/// untouched noon under a clear sky still reach the fog and lightning paths.
pub fn leaves_weather_default(
    t: TimeOfDay,
    weather: &WeatherFrame,
    p: &crate::precip::Precipitation,
) -> bool {
    leaves_default(t, weather) || !p.is_clear()
}

/// The sky layer's uniform (`sky.wesl` `Sky`). `w` of `sun` and `moon` is the body's visibility
/// (0 below the horizon), `star` the star field's.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType, Reflect)]
pub struct SkyParams {
    pub sun: Vec4,
    pub sun_color: Vec4,
    pub moon: Vec4,
    pub moon_color: Vec4,
    /// xy the cloud field's offset (m), z its cover (0 draws no cloud), w the share of the visible
    /// skybox the cloud-free background replaces (0 keeps the skybox; see [`background_share`]).
    pub cloud: Vec4,
    /// rgb the cloud's linear radiance before the view's exposure, a unused.
    pub cloud_color: Vec4,
    /// rgb the cloud-free background's linear radiance at the horizon and at the zenith, before
    /// the view's exposure (`sky.wesl` `sky_background`). Zero unless `cloud.w` is up.
    pub bg_horizon: Vec4,
    pub bg_zenith: Vec4,
    pub star: f32,
}

/// The moon disc's brightness at the horizon, against 1 at full moonlight: it stays a visible disc
/// while it rises, where its light (`moon_lux`) is still near 0.
const MOON_FLOOR: f32 = 0.35;

/// The layer's uniform for `a`. `baked_sun`: a walking camera's skybox is still a map that holds
/// a baked sun (the noon specular map at the untouched default, where that sun is where the light
/// comes from, or a keyframe map before the walker's sky is written), so the disc is left out.
/// Over the sun-stripped [`WalkerSky`] the disc is the one sun. The cloud entries carry `weather`
/// (`sky.wesl` composites the same field the key light and the receivers sample).
pub fn sky_params(a: &Atmosphere, baked_sun: bool, weather: &WeatherFrame) -> SkyParams {
    let up = |y: f32| smoothstep(-0.03, 0.02, y);
    let lin = |c: Color| {
        let l = c.to_linear();
        Vec4::new(l.red, l.green, l.blue, 0.0)
    };
    SkyParams {
        sun: a
            .sun_dir
            .extend(if baked_sun { 0.0 } else { up(a.sun_dir.y) }),
        sun_color: lin(a.sun_color),
        moon: a.moon_dir.extend(up(a.moon_dir.y)),
        moon_color: lin(a.moon_color)
            .with_w(MOON_FLOOR + (1.0 - MOON_FLOOR) * a.moon_lux / crate::hooks::MOON_LUX_PEAK),
        cloud: weather
            .cloud_offset_xz
            .extend(weather.cloud_cover.clamp(0.0, 1.0))
            .extend(0.0),
        cloud_color: cloud_radiance(a).extend(0.0),
        bg_horizon: Vec4::ZERO,
        bg_zenith: Vec4::ZERO,
        star: a.star,
    }
}

/// The noon sky's cloud-free colours (linear, in the baked map's own units: the skybox's brightness
/// multiplies them like it does a texel). Read off the noon specular map by elevation band: the
/// horizon haze at sine 0 to .05 averages (.42, .46, .55), and the clear mid and upper sky at .5 to
/// .7 averages (.23, .31, .56). Prototype values: confirm by eye against the walker's sky.
const NOON_BG_HORIZON: Vec3 = Vec3::new(0.42, 0.46, 0.55);
const NOON_BG_ZENITH: Vec3 = Vec3::new(0.17, 0.26, 0.52);

/// The noon map's texel weight below which the background is not drawn. The premultiplied blend
/// can only scale the skybox down, never remove one keyframe's part of it, so a share also dims the
/// dusk or dawn sky blended in. Held to the weights where noon dominates, that dimming is under 15%
/// of a minor part, and the dusk and dawn skies are otherwise untouched.
const BACKGROUND_SHARE_FROM: f32 = 0.85;

/// The share of the walker's visible skybox that the cloud-free background replaces: the noon map's
/// texel weight (`env_weights`), the only one of the four keyframes it stands in for, eased from
/// [`BACKGROUND_SHARE_FROM`] to 1. 1 at the noon hold, 0 from there through the dusk, night and
/// dawn skies.
pub fn background_share(hour: f32) -> f32 {
    let (a, b, _) = env_blend(hour);
    let [wa, wb] = env_weights(hour);
    let noon = |k: Keyframe, w: f32| if k == Keyframe::Noon { w } else { 0.0 };
    smoothstep(
        BACKGROUND_SHARE_FROM,
        1.0,
        (noon(a, wa) + noon(b, wb)).clamp(0.0, 1.0),
    )
}

/// `params` with the cloud-free background that replaces `share` of the visible skybox: the noon
/// gradient at the atmosphere's sky intensity (the skybox's brightness, so it follows the hour
/// exactly as the map it stands in for). Does nothing for clear cover (the clear path is the
/// unclouded value exactly) or a zero share.
pub fn with_background(mut params: SkyParams, a: &Atmosphere, share: f32) -> SkyParams {
    let drawn = params.cloud.z > 0.0 && share > 0.0;
    if !drawn {
        return params;
    }
    params.cloud.w = share.min(1.0);
    params.bg_horizon = (NOON_BG_HORIZON * a.sky).extend(0.0);
    params.bg_zenith = (NOON_BG_ZENITH * a.sky).extend(0.0);
    params
}

/// The share of the sky's brightness a lit cloud shows.
const CLOUD_ALBEDO: f32 = 0.9;
/// How far a cloud takes the key's colour (sunset orange, moonlight blue) from neutral grey.
const CLOUD_TINT: f32 = 0.5;

/// A cloud's linear radiance before exposure: the ambient sky (cd/m2, the unit the walker's
/// skybox brightness is in) tinted toward the key light, so it follows the hour's brightness and
/// colour. Exposure is applied in the shader, as Bevy's skybox does.
fn cloud_radiance(a: &Atmosphere) -> Vec3 {
    let k = a.key().2.to_linear();
    let tint = Vec3::ONE.lerp(Vec3::new(k.red, k.green, k.blue), CLOUD_TINT);
    tint * (a.sky * CLOUD_ALBEDO)
}

/// The layer shows once the clock has left the default (`departed`, latched by the caller so
/// scrubbing back to noon keeps the sun) while the sun, the moon or the stars are up.
pub fn sky_visible(departed: bool, a: &Atmosphere) -> bool {
    departed && (a.sun_dir.y > -0.03 || a.moon_dir.y > -0.03 || a.star > 0.0)
}

/// The sun disc, moon disc and stars (`sky.wesl`): unlit, drawn over the background only, with the
/// cloud slab composited over them when cover is up (and, for a walker, the cloud-free background
/// over the baked skybox: [`with_background`]).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct SkyMaterial {
    #[uniform(100)]
    pub params: SkyParams,
    /// The cloud pass's target ([`crate::sky_cloud_pass`]), read only under cloud cover.
    #[texture(101)]
    #[sampler(102)]
    pub clouds: Handle<Image>,
}

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        SKY_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SKY_SHADER.into()
    }

    /// Premultiplied blending: alpha 0 adds the discs and stars, a cloud's opacity in alpha covers
    /// them.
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
    /// The cloud target generation the material was last bound at.
    clouds: u32,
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
    walkers: Query<&Skybox, With<Camera3d>>,
    walker_sky: Option<Res<WalkerSky>>,
    weather: Option<Res<WeatherFrame>>,
    flash: Option<Res<crate::hooks::LightningFlash>>,
    mut clouds: ResMut<SkyClouds>,
    mut vis: Query<&mut Visibility>,
) {
    let weather = weather.as_deref().copied().unwrap_or_default();
    // A clock departure or clouds going up latch the layer. The walker's sky stays sun-stripped
    // once `blend_env_keyframes` has started, so clouds that clear at the untouched noon keep the
    // procedural sun over it, as scrubbing back to noon does.
    layer.departed |= clock_left_default(*tod) || weather.cloud_cover > 0.0;
    let a = atmosphere(tod.hour);
    let show = lookdev(scenario.0) && sky_visible(layer.departed, &a);
    let live = layer
        .entity
        .as_ref()
        .is_some_and(|(e, _)| vis.get(*e).is_ok());
    // Written only on a change, so a clear sky extracts nothing.
    if clouds.shown != (show && weather.cloud_cover > 0.0) {
        clouds.shown = !clouds.shown;
    }
    if !show && !live {
        return;
    }
    let stripped = walker_sky.as_ref().and_then(|w| w.0.as_ref());
    let baked_sun = walkers.iter().any(|s| s.image.as_ref() != stripped);
    // The prototype background stands in for a walker's visible skybox only: an orbit camera has
    // none, so its backdrop and the clouds over it are untouched. A full share also covers the baked
    // sun, so the procedural disc is the one sun.
    let share = if weather.cloud_cover > 0.0 && walkers.iter().next().is_some() {
        background_share(tod.hour)
    } else {
        0.0
    };
    let mut params = with_background(
        sky_params(&a, baked_sun && share < 1.0, &weather),
        &a,
        share,
    );
    // A lightning pulse lights the clouds from within (`hooks::lightning_boost`, 0 between pulses).
    params.cloud_color *= 1.0 + flash.map_or(0.0, |f| f.0);
    if clouds.shown && clouds.params != params {
        clouds.params = params;
    }
    let rebind = layer.clouds != clouds.generation;
    layer.clouds = clouds.generation;
    if !live {
        let mat = mats.add(SkyMaterial {
            params,
            clouds: clouds.target.clone(),
        });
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
    if (show || rebind)
        && let Some(m) = mats.get(mat)
        && (m.params != params || rebind)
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
        app.init_resource::<WalkerSky>()
            .add_plugins((
                MaterialPlugin::<SkyMaterial>::default(),
                crate::env_blend::EnvBlendPlugin,
                SkyCloudPassPlugin,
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
    fn env_blend_follows_the_sun_not_the_clock() {
        assert_eq!(env_blend(0.0), (Keyframe::Night, Keyframe::Dawn, 0.0));
        // The sun is high: noon alone, no dusk glow (the clock blend gave dusk 0.42 at 14:00).
        for h in [9.0, 12.0, 14.0, 15.5] {
            let (a, b, t) = env_blend(h);
            let w_low = if a == Keyframe::Noon { t } else { 1.0 - t };
            assert!(w_low < 1e-6, "{h}: {a:?}->{b:?} {t}");
        }
        // Past the night edge: night alone (the clock blend still held dusk at 21:00).
        for h in [20.0, 21.0, 22.0, 2.0, 4.0] {
            let [wa, wb] = env_weights(h);
            let (a, b, _) = env_blend(h);
            let night = if a == Keyframe::Night { wa } else { wb };
            assert!((night - 1.0).abs() < 1e-6, "{h}: {a:?}->{b:?} {wa} {wb}");
        }
        // Between the edges the low-sun keyframe takes over as the sun drops.
        let dusk = |h: f32| env_blend(h).2;
        // The dusk sky stays off until the sun's centre is on the horizon and is whole at 18:45.
        for h in [17.0, 17.5, 17.9, 18.0] {
            assert!(dusk(h) < 1e-6, "{h}: {}", dusk(h));
        }
        assert!(dusk(18.1) > 0.0 && dusk(18.1) < dusk(18.3) && dusk(18.3) < 1.0);
        assert_eq!(env_blend(18.75), (Keyframe::Dusk, Keyframe::Night, 0.0));
        assert_eq!(env_blend(5.25), (Keyframe::Dawn, Keyframe::Noon, 0.0));
        // Dawn mirrors it: the dawn sky is gone once the sun's centre is up.
        let (a, b, t) = env_blend(6.0);
        assert_eq!((a, b), (Keyframe::Dawn, Keyframe::Noon));
        assert!((t - 1.0).abs() < 1e-6, "{t}");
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
            let h = k.hold_hour();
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
    /// 30% of the larger value over 0.1 h of clock (0.25 s at the fastest day, 1 minute). The blend
    /// follows the sun's height, so each twilight crossing takes about an hour of clock; the swap at
    /// each midpoint stepped the worst face by 75% in one frame. The day curve every face shares (`NIGHT_SKY_FLOOR` up to 1) is not part
    /// of the blend and is left out: on its own it steps about 25% per 0.1 h near the horizon
    /// crossings, which the test prints.
    #[test]
    fn the_blend_moves_every_face_under_30_percent_per_tenth_of_an_hour() {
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
        assert!(step < 0.3, "{step} at {h} face {f}");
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
        assert_eq!(
            sky_params(&atmosphere(0.0), false, &WeatherFrame::default()).star,
            1.0
        );
        assert_eq!(
            sky_params(&atmosphere(NOON), false, &WeatherFrame::default()).star,
            0.0
        );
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
        let clear = WeatherFrame::default();
        assert!(!leaves_default(t, &clear));
        assert!(!sky_visible(leaves_default(t, &clear), &atmosphere(t.hour)));
        let night_hooks = TimeOfDay::for_hooks(KitHooks::Night);
        assert!(
            !leaves_default(night_hooks, &clear),
            "kit_hooks=night stays at noon"
        );
        assert!(!sky_visible(false, &atmosphere(NOON)));
    }

    #[test]
    fn sky_layer_shows_once_the_clock_has_left_the_default() {
        let clear = WeatherFrame::default();
        for h in [0.0, 5.0, 6.5, 10.0, 17.75, 22.0] {
            assert!(leaves_default(tod(h, false), &clear), "{h}");
            assert!(sky_visible(true, &atmosphere(h)), "{h}");
        }
        assert!(leaves_default(tod(NOON, true), &clear));
        assert!(
            sky_visible(true, &atmosphere(NOON)),
            "scrubbed back to noon"
        );
        assert!(leaves_default(TimeOfDay::for_hooks(KitHooks::Dusk), &clear));
    }

    /// A keyframe's specular map as the asset loader reads it (main-world data kept).
    fn specular(k: Keyframe) -> Image {
        use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
        let path = format!(
            "{}/../../assets/kit/p1/ibl/{}.specular.ktx2",
            env!("CARGO_MANIFEST_DIR"),
            k.stem()
        );
        Image::from_buffer(
            &std::fs::read(path).unwrap(),
            ImageType::Extension("ktx2"),
            CompressedImageFormats::NONE,
            false,
            ImageSampler::Default,
            bevy::asset::RenderAssetUsages::default(),
        )
        .unwrap()
    }

    fn texels(img: &Image) -> Vec<half::f16> {
        let size = img.texture_descriptor.size.width as usize;
        img.data.as_ref().unwrap()[..6 * size * size * 8]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&b| half::f16::from_le_bytes(b))
            .collect()
    }

    /// The brightest-luminance texel's world direction (Bevy looks up `(x, y, -z)`) and value.
    fn brightest(t: &[half::f16], size: usize) -> (Vec3, f32) {
        let i = (0..t.len() / 4)
            .max_by(|&a, &b| luma(&t[a * 4..a * 4 + 4]).total_cmp(&luma(&t[b * 4..b * 4 + 4])))
            .unwrap();
        let d = cube_dir(i / (size * size), i % size, (i / size) % size, size);
        (d * Vec3::new(1.0, 1.0, -1.0), luma(&t[i * 4..i * 4 + 4]))
    }

    /// The square sun the owner saw walking at 14:00 (2026-12-10): each baked keyframe holds its
    /// sun at its bake hour's direction (the runtime arc's `sunDirRuntime`, noon `KIT_SUN_DIR`) as
    /// a few texels thousands of times the sky's luminance, and at 14:00 the skybox blend is noon
    /// and dusk with dusk at 0.42, so dusk's low sun showed beside noon's, neither at 14:00's sun.
    #[test]
    fn each_keyframe_bakes_its_sun_as_a_hot_spot_at_its_bake_direction() {
        let doc: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../assets-source/lookdev/lookdev.json"
            ))
            .unwrap(),
        )
        .unwrap();
        for k in [Keyframe::Dawn, Keyframe::Noon, Keyframe::Dusk] {
            let img = specular(k);
            assert_eq!(img.texture_descriptor.format, crate::env_blend::FORMAT);
            let (dir, peak) = brightest(&texels(&img), 256);
            let want = match k {
                Keyframe::Noon => crate::lighting::KIT_SUN_DIR.normalize(),
                _ => {
                    let v = &doc["iblKeyframes"]["keyframes"][k.stem()]["sunDirRuntime"];
                    Vec3::from_array(std::array::from_fn(|i| v[i].as_f64().unwrap() as f32))
                        .normalize()
                }
            };
            assert!(
                dir.angle_between(want).to_degrees() < 1.0,
                "{k:?}: {dir} vs {want}"
            );
            assert!(peak > 20_000.0, "{k:?} peak {peak}");
        }
        let (a, b, _) = env_blend(14.0);
        assert_eq!((a, b), (Keyframe::Noon, Keyframe::Dusk));
        // The clock blend gave dusk 0.42 here, which put its baked sun in the walker's sky; the
        // sun-height blend gives it none while the sun is this high.
        let [_, w_dusk] = env_weights(14.0);
        assert_eq!(w_dusk, 0.0, "dusk weighs {w_dusk} at 14:00");
    }

    /// The walker's sky clears each baked sun to the sky around it and changes nothing else: the
    /// brightest texel near the sun ends no brighter than the brightest just outside the radius,
    /// a dawn or dusk spike's texels end within 10% of the sky texels beside them (capping alone
    /// left them half again brighter, a faint rectangle at eye height), every texel outside the
    /// radius is untouched, and night (no sun) is copied as it is.
    #[test]
    fn the_walker_sky_strips_each_baked_sun_and_nothing_else() {
        for k in Keyframe::ALL {
            let src = specular(k);
            let sky = sky_map(&src, k).expect("an RGBA16F cube");
            assert_eq!(sky.texture_descriptor.mip_level_count, 1);
            assert_eq!(sky.texture_descriptor.size, src.texture_descriptor.size);
            let (before, after) = (texels(&src), texels(&sky));
            let Some(r) = k.sun_radius_deg() else {
                assert_eq!(before, after, "night is unchanged");
                continue;
            };
            let (sun, _) = brightest(&before, 256);
            let sun_cube = sun * Vec3::new(1.0, 1.0, -1.0);
            if r < 2.0 {
                let i = (0..before.len() / 4)
                    .max_by(|&a, &b| {
                        luma(&before[a * 4..a * 4 + 4]).total_cmp(&luma(&before[b * 4..b * 4 + 4]))
                    })
                    .unwrap();
                let (f, x, y) = (i / 65536, i % 256, (i / 256) % 256);
                let at = |x: usize, y: usize| luma(&after[(f * 65536 + y * 256 + x) * 4..][..4]);
                let side = (at(x - 3, y) + at(x + 3, y)) / 2.0;
                for (dx, dy) in [(0, 0), (0, 1), (1, 0), (0, usize::MAX), (usize::MAX, 0)] {
                    let v = at(x.wrapping_add(dx), y.wrapping_add(dy));
                    assert!((v / side - 1.0).abs() < 0.1, "{k:?}: {v} beside sky {side}");
                }
            }
            let (mut inside_max, mut ring_max, mut changed_outside) = (0.0f32, 0.0f32, 0);
            for i in 0..before.len() / 4 {
                let c = cube_dir(i / 65536, i % 256, (i / 256) % 256, 256).dot(sun_cube);
                let deg = c.clamp(-1.0, 1.0).acos().to_degrees();
                let (b, a) = (&before[i * 4..i * 4 + 4], &after[i * 4..i * 4 + 4]);
                if deg < r {
                    inside_max = inside_max.max(luma(a));
                } else {
                    if deg < r + 2.0 {
                        ring_max = ring_max.max(luma(b));
                    }
                    changed_outside += usize::from(a != b);
                }
            }
            assert_eq!(changed_outside, 0, "{k:?}");
            assert!(
                inside_max <= ring_max * 1.001,
                "{k:?}: {inside_max} > {ring_max}"
            );
            assert!(
                inside_max < 40.0,
                "{k:?}: no hot texel is left ({inside_max})"
            );
        }
    }

    /// The sky layer's uniform as `sync_sky_layer` left it, and whether the layer is visible.
    fn layer_state(app: &mut App) -> Option<(SkyParams, bool)> {
        let mut q = app
            .world_mut()
            .query::<(&MeshMaterial3d<SkyMaterial>, &Visibility)>();
        let (m, v) = q.iter(app.world()).next()?;
        let params = app
            .world()
            .resource::<Assets<SkyMaterial>>()
            .get(&m.0)?
            .params;
        Some((params, *v == Visibility::Visible))
    }

    #[test]
    fn clouds_enable_sky_at_noon_without_baked_sun() {
        use crate::weather::WeatherFrame;
        let mut app = App::new();
        app.insert_resource(TimeOfDay::default())
            .insert_resource(ActiveScenario(crate::Scenario::Kit))
            .init_resource::<WalkerSky>()
            .init_resource::<SkyClouds>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<SkyMaterial>>()
            .add_systems(Update, sync_sky_layer);
        let baked: Handle<Image> =
            bevy::asset::uuid_handle!("7c5c1a8e-0d6b-4a43-9a51-2f7b6f0e3a12");
        let stripped: Handle<Image> =
            bevy::asset::uuid_handle!("7c5c1a8e-0d6b-4a43-9a51-2f7b6f0e3a13");
        let cam = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Skybox {
                    image: Some(baked.clone()),
                    brightness: 1500.0,
                    rotation: Quat::IDENTITY,
                },
            ))
            .id();
        // Clear and untouched: the layer is never spawned, with or without a weather resource.
        app.update();
        assert!(
            layer_state(&mut app).is_none(),
            "no layer at the clear noon"
        );
        app.insert_resource(WeatherFrame::default());
        app.update();
        assert!(
            layer_state(&mut app).is_none(),
            "no layer at the clear noon"
        );

        // Clouds at the untouched noon show the layer, but no disc over the baked sun.
        app.insert_resource(WeatherFrame {
            cloud_cover: 0.6,
            cloud_offset_xz: Vec2::new(12.0, -7.0),
            ..default()
        });
        app.update();
        let (params, visible) = layer_state(&mut app).expect("the layer spawns under clouds");
        assert!(visible);
        assert_eq!(
            params.cloud.truncate(),
            Vec3::new(12.0, -7.0, 0.6),
            "the cloud entries"
        );
        // The walker's skybox is a map here: at noon the cloud-free background replaces all of it,
        // the baked sun with it, so the procedural disc is the one sun.
        assert_eq!(params.cloud.w, 1.0, "the noon skybox is replaced");
        assert!(params.sun.w > 0.0, "{params:?}");
        assert!(params.bg_horizon.x > 0.0 && params.bg_zenith.z > 0.0);

        // An orbit camera has no skybox: nothing to replace, so it keeps the baked-sun rule.
        app.world_mut().entity_mut(cam).remove::<Skybox>();
        app.update();
        let (params, _) = layer_state(&mut app).unwrap();
        assert_eq!(params.cloud.w, 0.0, "no skybox, no background");
        assert_eq!(params.bg_horizon, Vec4::ZERO);
        app.world_mut().entity_mut(cam).insert(Skybox {
            image: Some(baked.clone()),
            brightness: 1500.0,
            rotation: Quat::IDENTITY,
        });
        app.update();
        // Past the noon hold the baked dusk sky stays, and its own sun with it.
        app.insert_resource(TimeOfDay {
            hour: 19.0,
            ..default()
        });
        app.update();
        let (params, _) = layer_state(&mut app).unwrap();
        assert_eq!(params.cloud.w, 0.0, "the dusk skybox is kept");
        assert_eq!(params.sun.w, 0.0, "the sun is below the horizon at 19:00");
        app.insert_resource(TimeOfDay::default());
        app.update();

        // Over the sun-stripped sky the layer's disc is the one sun.
        app.insert_resource(WalkerSky(Some(stripped.clone())));
        app.world_mut().get_mut::<Skybox>(cam).unwrap().image = Some(stripped);
        app.update();
        let (params, visible) = layer_state(&mut app).unwrap();
        assert!(visible && params.sun.w > 0.0, "{params:?}");
    }

    /// Clouds that go up and clear again at the untouched noon leave the walker's sky sun-stripped
    /// (`blend_env_keyframes` keeps writing it once started), so the layer must keep drawing the
    /// one sun over it: the activation latches like a clock departure.
    #[test]
    fn clouds_clearing_at_noon_keep_the_sun_over_the_stripped_walker_sky() {
        use crate::weather::WeatherFrame;
        let mut app = App::new();
        app.insert_resource(TimeOfDay::default())
            .insert_resource(ActiveScenario(crate::Scenario::Kit))
            .init_resource::<WalkerSky>()
            .init_resource::<SkyClouds>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<SkyMaterial>>()
            .insert_resource(WeatherFrame::default())
            .add_systems(Update, sync_sky_layer);
        let stripped: Handle<Image> =
            bevy::asset::uuid_handle!("7c5c1a8e-0d6b-4a43-9a51-2f7b6f0e3a14");
        app.world_mut().spawn((
            Camera3d::default(),
            Skybox {
                image: Some(stripped.clone()),
                brightness: 1500.0,
                rotation: Quat::IDENTITY,
            },
        ));
        app.insert_resource(WalkerSky(Some(stripped)));
        app.update();
        assert!(
            layer_state(&mut app).is_none(),
            "clear and untouched: no layer"
        );
        let cover = |app: &mut App, c: f32| {
            app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = c;
            app.update();
        };
        cover(&mut app, 0.7);
        let (params, visible) = layer_state(&mut app).expect("layer under clouds");
        assert!(visible && params.sun.w > 0.0 && params.cloud.z > 0.0);
        cover(&mut app, 0.0);
        let (params, visible) = layer_state(&mut app).expect("layer stays");
        assert!(visible, "the stripped walker sky still needs its sun disc");
        assert!(params.sun.w > 0.0, "{params:?}");
        assert_eq!(params.cloud, Vec4::ZERO, "no cloud is drawn when clear");
    }

    /// Whether the sky materials were written this frame.
    #[derive(Resource, Default)]
    struct Touched(bool);

    /// The cloud pass runs only while the layer shows cover (never at a clear sky, nor outside
    /// look-dev) on the layer's own uniform, and a new target size rebinds the material once.
    #[test]
    fn the_cloud_pass_follows_the_layers_cover() {
        let mut app = App::new();
        app.insert_resource(TimeOfDay::default())
            .insert_resource(ActiveScenario(crate::Scenario::Kit))
            .init_resource::<SkyClouds>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<SkyMaterial>>()
            .init_resource::<Touched>()
            .insert_resource(WeatherFrame::default())
            .add_systems(
                Update,
                (
                    sync_sky_layer,
                    |mats: Res<Assets<SkyMaterial>>, mut t: ResMut<Touched>| {
                        t.0 = mats.is_changed()
                    },
                )
                    .chain(),
            );
        let shown = |app: &mut App| {
            app.update();
            app.world().resource::<SkyClouds>().shown
        };
        assert!(!shown(&mut app), "clear noon");
        app.insert_resource(TimeOfDay {
            hour: 15.0,
            ..default()
        });
        assert!(!shown(&mut app), "the sun layer alone, no cloud");
        app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = 0.85;
        assert!(shown(&mut app), "clouds");
        let (params, _) = layer_state(&mut app).unwrap();
        assert_eq!(app.world().resource::<SkyClouds>().params, params);

        let modified = |app: &mut App| {
            app.update();
            app.world().resource::<Touched>().0
        };
        assert!(!modified(&mut app), "a still sky leaves the material alone");
        app.world_mut().resource_mut::<SkyClouds>().generation += 1;
        assert!(modified(&mut app), "a new target is bound");
        assert!(!modified(&mut app), "once");

        app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = 0.0;
        assert!(!shown(&mut app), "cleared");
        app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = 0.85;
        app.insert_resource(ActiveScenario(crate::Scenario::Single));
        assert!(!shown(&mut app), "no sky layer in this scenario");
    }

    const SKY: &str = include_str!("../../../assets/shaders/sky.wesl");
    const SKY_CLOUD: &str = include_str!("sky_cloud.wesl");

    /// `sky_cloud.wesl` (the approved warped lobes, the veil and fades, the target's encoding)
    /// compiles against the real `weather.wesl` text and imports only the shared field from it, and
    /// the fragment keeps its composite and clear-path lines. The fragment and the pass themselves
    /// (view bindings) compile on the GPU only.
    #[test]
    fn the_sky_cloud_library_validates_against_the_weather_library() {
        use wgpu::naga;
        let weather = include_str!("weather.wesl");
        let import = "import hex_render::weather::{\n    CLOUD_PLANE_Y, MIN_RAY_Y, cloud_density, cloud_plane_xz, \
                 weather_hash, weather_lattice,\n};";
        assert!(
            SKY_CLOUD.contains(import),
            "sky_cloud.wesl imports the shared field by name"
        );
        let lobes = &SKY_CLOUD[SKY_CLOUD.find("fn sky_cloud_lobes(").unwrap()..];
        let reject = lobes.find("dot(gap,gap)").expect("bank distance rejection");
        assert!(reject < lobes.find("sky_cloud_shape(").unwrap());
        for gone in [
            "SKY_CLOUD_LOBES",
            "SKY_CLOUD_FLAT_SHADE",
            "sky_cloud_slab",
            "SKY_SLAB_MIN_Y",
        ] {
            assert!(!SKY_CLOUD.contains(gone), "rejected path {gone} is back");
        }
        let src = format!("{weather}\n{}", SKY_CLOUD.replace(import, ""));
        let module = naga::front::wgsl::parse_str(&src).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        for guard in ["!(cover > 0.0)", "!(eye_y < CLOUD_PLANE_Y)"] {
            assert!(SKY_CLOUD.contains(guard), "missing guard {guard}");
        }
        // The fragment: shade scales radiance, never the opacity that occludes the discs, and the
        // replaced background goes in only behind the cloud and only on a nonzero share.
        for part in [
            "let lit = sky.cloud_color.rgb * vb::view.exposure * view.y;",
            "var rgb = (c * (1.0 - cloud) + lit * cloud) * horizon;",
            "if sky.cloud.w > 0.0 {",
            "rgb += (1.0 - k) * ba * sky_background(d) * vb::view.exposure;",
        ] {
            assert!(SKY.contains(part), "composite lost {part}");
        }
        let clear = SKY
            .find("if !(sky.cloud.z > 0.0) {\n        return vec4(c * horizon, 0.0);")
            .expect("clear cover returns the unclouded value");
        assert!(
            clear < SKY.find("let view = cloud_at(d);").unwrap(),
            "and reads no cloud target"
        );
    }

    /// The cloud target's texel (`sky_cloud_encode`), its decode and its opacity spread, and what
    /// they are for: across a lobe's edge a fetch of the encoded depth lands closer to the edge than a
    /// fetch of the opacity, a filtered flat cloud has no spread, a filtered edge does, and a texel
    /// the pass has not written is told from a written clear one.
    #[test]
    fn the_cloud_target_keeps_an_edge_and_measures_its_spread() {
        for line in [
            "return vec4(o, o * lobes.y, pow(lobes.x, 0.4), 1.0 + o * o);",
            "return vec2(t.z * t.z * sqrt(t.z), t.y / max(t.x, 1.0e-5));",
            "return sqrt(max(t.w - 1.0 - t.x * t.x, 0.0));",
        ] {
            assert!(SKY_CLOUD.contains(line), "the twin follows {line}");
        }
        let encode = |tau: f32, shade: f32| {
            let o = 1.0 - (-tau).exp();
            Vec4::new(o, o * shade, tau.powf(0.4), 1.0 + o * o)
        };
        let decode = |t: Vec4| (t.z * t.z * t.z.sqrt(), t.y / t.x.max(1e-5));
        let spread = |t: Vec4| (t.w - 1.0 - t.x * t.x).max(0.0).sqrt();
        let opacity = |tau: f32| 1.0 - (-tau).exp();
        for tau in [0.0, 1e-4, 0.3, 2.0, 16.0] {
            let t = encode(tau, 1.2);
            let (back, shade) = decode(t);
            assert!((back - tau).abs() <= 1e-4 * tau.max(1.0), "{tau}: {back}");
            assert!(tau < 1e-3 || (shade - 1.2).abs() < 1e-3, "{tau}: {shade}");
            assert!(spread(t) < 2e-3, "{tau}: a flat footprint has no spread");
            assert!(t.w >= 1.0, "a written texel, clear or not");
        }
        // One texel of an edge: the depth leaves it like distance^2.5 (`sky_lobe_tau`).
        let edge = |x: f32| 6.0 * x.max(0.0).powf(2.5);
        let (a, b) = (encode(edge(0.0), 1.2), encode(edge(1.0), 1.2));
        let (mut by_depth, mut by_opacity) = (0.0f32, 0.0f32);
        for i in 0..=20 {
            let x = i as f32 / 20.0;
            let t = a.lerp(b, x);
            by_depth = by_depth.max((opacity(decode(t).0) - opacity(edge(x))).abs());
            by_opacity = by_opacity.max((t.x - opacity(edge(x))).abs());
        }
        assert!(by_depth < 0.01, "{by_depth}");
        assert!(by_opacity > 0.2, "{by_opacity}");
        let lo = shader_const(SKY, "CLOUD_EDGE_LO");
        let hi = shader_const(SKY, "CLOUD_EDGE_HI");
        assert!(0.0 < lo && lo < hi && hi < 0.5, "{lo}..{hi}");
        assert!(
            spread(a.lerp(b, 0.5)) > hi,
            "an edge across the footprint draws its own lobes"
        );
    }

    /// A `const NAME: f32 = v;` (or `u32 = vu;`) of a shader source.
    fn shader_const(src: &str, name: &str) -> f32 {
        let v = src
            .lines()
            .find_map(|l| {
                l.strip_prefix(&format!("const {name}: f32 = "))
                    .or_else(|| l.strip_prefix(&format!("const {name}: u32 = ")))
            })
            .unwrap_or_else(|| panic!("const {name} missing"));
        v.trim_end_matches(';')
            .trim_end_matches('u')
            .parse()
            .unwrap()
    }

    fn sky_const(name: &str) -> f32 {
        shader_const(SKY_CLOUD, name)
    }

    /// CPU twin of `sky_cloud.wesl` `sky_lobe` (the approved geometry): (centre, radii) of lobe `k` of
    /// the clump in `cell`, in the cloud field's frame.
    fn lobe(cell: IVec2, k: u32) -> (Vec3, Vec3) {
        use crate::weather::lattice;
        let seed = 0x51e3u32;
        let cell_m = sky_const("SKY_LOBE_CELL_M");
        let jitter = sky_const("SKY_LOBE_JITTER");
        let at = |s: u32| lattice(cell.x, cell.y, seed ^ s);
        let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let angle = std::f32::consts::TAU * at(17);
        let axis = Vec2::new(angle.cos(), angle.sin());
        let cross = Vec2::new(-axis.y, axis.x);
        let scale = mix(0.68, 1.11, at(2));
        let ry = mix(20.0, 41.0, at(3));
        let origin = (cell.as_vec2()
            + Vec2::splat(0.5)
            + jitter * (2.0 * Vec2::new(at(0), at(1)) - Vec2::ONE))
            * cell_m;
        let sx = scale * mix(83.0, 135.0, axis.x.abs());
        let sz = scale * mix(83.0, 135.0, axis.y.abs());
        if k == 0 {
            return (
                Vec3::new(origin.x, ry + 7.0, origin.y),
                Vec3::new(sx, ry, sz),
            );
        }
        let n = 8 * k + 48;
        let along = if k == 1 || k == 4 { 1.0 } else { -1.0 } * mix(25.0, 125.0, k as f32 / 4.0);
        let across = mix(-52.0, 52.0, at(n));
        let p = origin + scale * (along * axis + across * cross);
        let size = mix(0.48, 0.82, at(n + 3)) * if k == 4 { 0.75 } else { 1.0 };
        let h = ry * mix(0.42, 0.76, at(n + 1));
        let y = mix(h + 4.0, (86.0 - h).min(ry + 32.0), at(n + 2));
        (Vec3::new(p.x, y, p.y), Vec3::new(sx * size, h, sz * size))
    }

    /// `sky_cloud.wesl` `sky_lobe_axis`: (first cell, count) along one axis.
    fn lobe_axis(lo: f32, hi: f32) -> (i32, i32) {
        let (cell_m, jitter, reach) = (
            sky_const("SKY_LOBE_CELL_M"),
            sky_const("SKY_LOBE_JITTER"),
            sky_const("SKY_LOBE_REACH"),
        );
        let first = ((lo - reach) / cell_m - 0.5 - jitter).ceil() as i32;
        let last = ((hi + reach) / cell_m - 0.5 + jitter).floor() as i32;
        (first, (last - first + 1).max(1))
    }

    /// The approved lobes' search stays bounded and loses no lobe: every lobe's cull box (1.2 radii,
    /// where the warped support ends) lies within SKY_LOBE_REACH of its clump's cell span, every
    /// lobe stands inside the SKY_SLAB_H layer, and the longest visible ray (just above the fade's
    /// MIN_RAY_Y floor) needs at most SKY_LOBE_MAX_AXIS cells per axis, so the cap never truncates.
    #[test]
    fn the_approved_lobes_stay_inside_their_search_bounds() {
        let (cell_m, jitter, reach, slab_h, max_axis) = (
            sky_const("SKY_LOBE_CELL_M"),
            sky_const("SKY_LOBE_JITTER"),
            sky_const("SKY_LOBE_REACH"),
            sky_const("SKY_SLAB_H"),
            sky_const("SKY_LOBE_MAX_AXIS") as i32,
        );
        assert_eq!(
            sky_const("SKY_LOBE_SATELLITES"),
            4.0,
            "the twin draws 4 satellites"
        );
        let (mut worst_reach, mut worst_top) = (0.0f32, 0.0f32);
        for cx in -40..40 {
            for cz in -40..40 {
                let cell = IVec2::new(cx, cz);
                // The span sky_lobe_axis assumes a clump's main centre can occupy.
                let lo = (cell.as_vec2() + Vec2::splat(0.5 - jitter)) * cell_m;
                let hi = (cell.as_vec2() + Vec2::splat(0.5 + jitter)) * cell_m;
                let main = lobe(cell, 0).0.xz();
                assert!(main.cmpge(lo - 1e-3).all() && main.cmple(hi + 1e-3).all());
                for k in 0..=4 {
                    let (c, r) = lobe(cell, k);
                    assert!(r.cmpgt(Vec3::ZERO).all(), "{cell} {k}: {r}");
                    let b = r * 1.2;
                    // The ray test uses a circle around the actual bank centre, not its cell span.
                    assert!(main.distance(c.xz()) + b.xz().max_element() <= reach);
                    let lo_edge = (lo - (c.xz() - b.xz())).max_element();
                    let hi_edge = ((c.xz() + b.xz()) - hi).max_element();
                    worst_reach = worst_reach.max(lo_edge).max(hi_edge);
                    assert!(c.y - r.y >= 0.0, "{cell} {k}: base {}", c.y - r.y);
                    worst_top = worst_top.max(c.y + r.y);
                }
            }
        }
        assert!(
            worst_reach <= reach,
            "a lobe reaches {worst_reach} m past its span"
        );
        assert!(worst_top <= slab_h, "a lobe tops out at {worst_top} m");
        // Longest horizontal run a drawn ray integrates: t_len = SKY_SLAB_H / d.y with d.y just
        // above MIN_RAY_Y (sky_cloud_fade is 0 at and below it).
        let dy = 0.0501;
        assert!(crate::weather::sky_cloud_fade(dy) > 0.0);
        let run = slab_h / dy * (1.0 - dy * dy).sqrt();
        for k in 0..2000 {
            let a = k as f32 / 2000.0 * std::f32::consts::TAU;
            for start in [-5000.0f32, -123.4, 0.0, 77.7, 4321.0] {
                let s = Vec2::new(start, -start * 0.37);
                let e = s + Vec2::new(a.cos(), a.sin()) * run;
                let (_, nx) = lobe_axis(s.x.min(e.x), s.x.max(e.x));
                let (_, nz) = lobe_axis(s.y.min(e.y), s.y.max(e.y));
                assert!(nx <= max_axis && nz <= max_axis, "{a} {start}: {nx} x {nz}");
            }
        }
    }

    /// The share of the visible skybox the cloud-free background stands in for follows the noon
    /// map's texel weight: whole at the noon hold, gone once another keyframe holds 15% of the map,
    /// smooth between, and none through dusk, night and dawn.
    #[test]
    fn the_background_share_is_the_noon_maps_share() {
        assert_eq!(background_share(NOON), 1.0);
        for h in [0.0, 3.0, 5.25, 18.75, 20.0, 23.0] {
            assert_eq!(background_share(h), 0.0, "{h}");
        }
        let mut last = 1.0f32;
        for k in 0..=48 {
            let h = NOON + k as f32 * 0.125;
            let s = background_share(h);
            assert!((0.0..=1.0).contains(&s), "{h}: {s}");
            if h < 18.75 {
                assert!(s <= last + 1e-6, "falls to dusk: {h}: {s} after {last}");
                last = s;
            }
        }
        assert_eq!(
            background_share(f32::NAN),
            1.0,
            "a non-finite hour is the noon default"
        );
        for k in 0..=96 {
            let h = k as f32 * 0.25;
            let (a, b, _) = env_blend(h);
            let [wa, wb] = env_weights(h);
            let noon = if a == Keyframe::Noon {
                wa
            } else if b == Keyframe::Noon {
                wb
            } else {
                0.0
            };
            if noon < BACKGROUND_SHARE_FROM {
                assert_eq!(background_share(h), 0.0, "{h}: noon weight {noon}");
            }
            if noon > 0.999 {
                assert_eq!(background_share(h), 1.0, "{h}: noon weight {noon}");
            }
        }
    }

    /// The clear path is the previous output exactly: a clear frame carries no background whatever
    /// the share, and with cover the colours scale with the hour's sky and only on a share.
    #[test]
    fn the_background_is_off_for_clear_cover_and_zero_share() {
        let a = atmosphere(NOON);
        let clear = sky_params(&a, false, &WeatherFrame::default());
        assert_eq!(with_background(clear, &a, 1.0), clear);
        let cloudy = sky_params(
            &a,
            false,
            &WeatherFrame {
                cloud_cover: 0.65,
                ..default()
            },
        );
        for share in [0.0, -1.0, f32::NAN] {
            assert_eq!(with_background(cloudy, &a, share), cloudy, "{share}");
        }
        let on = with_background(cloudy, &a, 5.0);
        assert_eq!(on.cloud.w, 1.0, "the share is clamped to 1");
        assert_eq!(on.cloud.truncate(), cloudy.cloud.truncate());
        assert_eq!(on.bg_horizon.truncate(), NOON_BG_HORIZON * a.sky);
        assert_eq!(on.bg_zenith.truncate(), NOON_BG_ZENITH * a.sky);
        assert_eq!(
            on.sun, cloudy.sun,
            "the background touches no disc, star or cloud entry"
        );
        assert_eq!(on.cloud_color, cloudy.cloud_color);
        assert_eq!(on.star, cloudy.star);
    }

    #[test]
    fn cloud_uniform_is_zero_for_clear_and_carries_the_frame() {
        let a = atmosphere(10.0);
        let clear = sky_params(&a, false, &WeatherFrame::default());
        assert_eq!(clear.cloud, Vec4::ZERO);
        let frame = WeatherFrame {
            cloud_cover: 2.0,
            cloud_offset_xz: Vec2::new(3.0, -4.0),
            ..default()
        };
        let p = sky_params(&a, false, &frame);
        assert_eq!(
            p.cloud,
            Vec4::new(3.0, -4.0, 1.0, 0.0),
            "cover is clamped to 1"
        );
        let day = sky_params(&atmosphere(10.0), false, &frame).cloud_color;
        let night = sky_params(&atmosphere(0.0), false, &frame).cloud_color;
        assert!(day.x > 3.0 * night.x, "{day} vs {night}");
        assert!(night.z > night.x, "moonlit cloud is blue: {night}");
    }

    #[test]
    fn sky_params_follow_the_atmosphere() {
        let night = sky_params(&atmosphere(0.0), false, &WeatherFrame::default());
        assert_eq!(night.sun.w, 0.0, "the sun is below the horizon");
        assert!(night.moon.w > 0.9);
        assert_eq!(night.moon_color.w, 1.0, "full moonlight");
        let day = sky_params(&atmosphere(10.0), false, &WeatherFrame::default());
        assert_eq!(day.sun.w, 1.0);
        assert_eq!(day.moon.w, 0.0, "the moon is below the horizon");
        assert_eq!(day.moon_color.w, MOON_FLOOR);
        let a = atmosphere(10.0);
        assert_eq!(day.sun.truncate(), a.sun_dir);
        // A walker's skybox that is still a baked map carries its own sun: no disc over it.
        assert_eq!(sky_params(&a, true, &WeatherFrame::default()).sun.w, 0.0);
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
