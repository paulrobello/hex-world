//! Cloud shadow on the ground receivers (P5): kit, grass and water read one published uniform and
//! dim only their direct key light.
//!
//! [`ReceiverWeather`] is `(cloud offset x, cloud offset z, cover, global key dimming)`, all zero
//! under clear weather. Each receiver's fragment shader multiplies Bevy's
//! `PbrInput::directional_shadow_factor` (which scales the directional light's direct term only:
//! ambient, image-based light, emissives and the refracted scene behind water are untouched) by
//! `weather::receiver_direct_scale`, the WESL twin of [`direct_scale`]. The key light itself already
//! carries the global dimming (`hooks::key_cloud_scale`), so a receiver adds only the residual that
//! takes it to the stronger of the global and its own local dimming, never their product
//! (`hooks::receiver_residual_scale`).
//!
//! Kit materials bind one fixed-size buffer. Changing their individual assets would rebuild
//! every kit bind group on each shadow step.
use bevy::{prelude::*, render::storage::ShaderBuffer};

pub(crate) const KIT_WEATHER: Handle<ShaderBuffer> =
    bevy::asset::uuid_handle!("28467cb0-b48b-41cf-b0cc-8e563ac8bb62");

use crate::{
    ActiveScenario,
    hooks::{self, TimeOfDay},
    precip::Precipitation,
    season::{SeasonLook, SeasonTurn},
    surface_weather::{SurfaceWeather, drive_surface},
    water::{TerrainMaterial, WaterMaterial},
    weather::{RECEIVER_MAX_DIM, WeatherFrame, receiver_shadow},
};

/// Cloud offset drift (m) that rewrites the published uniform. The receivers' shadows lag the
/// clouds in the sky by less than this.
pub const OFFSET_STEP: f32 = 1.0;
/// Cover or global dimming change that rewrites the published uniform.
pub const LEVEL_STEP: f32 = 0.005;

/// What every ground receiver reads this frame: `(offset x, offset z, cover, global key dimming)`.
/// `Vec4::ZERO` is clear weather, and the receivers' shaders return their existing result for it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ReceiverWeather(pub Vec4);

/// The surface word every receiver reads this frame: [`SurfaceWeather::uniform`], `(snow lying,
/// wetness, rain falling now, 0)`, throttled like the cloud uniform ([`settle_surface`]).
/// `Vec4::ZERO` is a dry, bare surface under a clear sky.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ReceiverSurface(pub Vec4);

/// The uniform for `frame` under a key light toward `key_dir`. Zero when the weather is clear, and
/// where the hooks do not drive the light (`driven` false): there the key is not dimmed, so a
/// receiver would double the shade.
pub fn receiver_uniform(frame: &WeatherFrame, key_dir: Vec3, driven: bool) -> Vec4 {
    let cover = frame.cloud_cover.clamp(0.0, 1.0);
    if !driven || cover.is_nan() || cover <= 0.0 || !frame.cloud_offset_xz.is_finite() {
        return Vec4::ZERO;
    }
    Vec4::new(
        frame.cloud_offset_xz.x,
        frame.cloud_offset_xz.y,
        cover,
        hooks::global_key_dim(key_dir, frame),
    )
}

/// `want`, unless `published` is already within a visible step of it. Clear is always exact, and
/// the first non-clear value is written at once.
pub fn settle(published: Vec4, want: Vec4) -> Vec4 {
    if want == Vec4::ZERO || published == Vec4::ZERO {
        return want;
    }
    let moved = (want.xy() - published.xy()).abs().max_element() >= OFFSET_STEP
        || (want.z - published.z).abs() >= LEVEL_STEP
        || (want.w - published.w).abs() >= LEVEL_STEP;
    if moved { want } else { published }
}

/// The surface word to publish: `want`, unless `published` is already within [`LEVEL_STEP`] of it
/// on every component. Zero (dry and bare) is always exact, the first non-zero value is written at
/// once, and a surface that has come to rest (`resting`) is published exactly, so a melt or a dry
/// spell ends on its true value.
pub fn settle_surface(published: Vec4, want: Vec4, resting: bool) -> Vec4 {
    if want == Vec4::ZERO || published == Vec4::ZERO || resting {
        return want;
    }
    let moved = (want - published).abs().max_element() >= LEVEL_STEP;
    if moved { want } else { published }
}

/// The factor a receiver multiplies the directional light's direct term by at `world_pos`, with
/// `light_dir` toward the light: `weather.wesl` `receiver_direct_scale`'s CPU twin. Exactly 1 for
/// the clear uniform.
pub fn direct_scale(world_pos: Vec3, light_dir: Vec3, uniform: Vec4) -> f32 {
    if uniform.z.is_nan() || uniform.z <= 0.0 {
        return 1.0;
    }
    let frame = WeatherFrame {
        cloud_cover: uniform.z,
        cloud_offset_xz: uniform.xy(),
        wind_xz_mps: Vec2::ZERO,
    };
    let local = receiver_shadow(world_pos, light_dir, &frame).min(RECEIVER_MAX_DIM);
    hooks::receiver_residual_scale(local, uniform.w)
}

/// Publishes the uniform from the frame the key light was just driven by, and the surface word
/// from the surface the frame's advance and commands left.
pub fn publish_receiver_weather(
    tod: Res<TimeOfDay>,
    weather: Res<WeatherFrame>,
    scenario: Res<ActiveScenario>,
    precip: Option<Res<Precipitation>>,
    surface: Option<Res<SurfaceWeather>>,
    mut out: ResMut<ReceiverWeather>,
    mut out_surface: ResMut<ReceiverSurface>,
) {
    let key_dir = hooks::atmosphere(tod.hour).key().0;
    let want = receiver_uniform(&weather, key_dir, hooks::lookdev(scenario.0));
    let next = settle(out.0, want);
    if out.0 != next {
        out.0 = next;
    }
    let p = precip.as_deref().copied().unwrap_or_default();
    let resting = !surface.as_ref().is_some_and(|s| s.is_changed())
        && !precip.as_ref().is_some_and(|p| p.is_changed());
    let want = surface.as_deref().copied().unwrap_or_default().uniform(&p);
    let next = settle_surface(out_surface.0, want, resting);
    if out_surface.0 != next {
        out_surface.0 = next;
    }
}

fn write_all<A: Asset, V: PartialEq + Copy>(
    assets: &mut Assets<A>,
    uniform: V,
    read: fn(&A) -> V,
    slot: fn(&mut A) -> &mut V,
) {
    let stale: Vec<_> = assets
        .iter()
        .filter(|(_, a)| read(a) != uniform)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut a) = assets.get_mut(id) {
            *slot(&mut a) = uniform;
        }
    }
}

/// The kit's shared weather buffer (binding 103, `kit_material.wesl` `KitWeather`, 32 bytes): the
/// receivers' cloud uniform, then the surface word (x: the published [`SurfaceWeather::snow`], y:
/// its wetness, z: the season tint's strength [`SeasonLook::tint`], read only by a season-tinted
/// instance; w: the share of the old season still showing while a season turns, 0 at rest).
pub fn kit_weather_buffer(cloud: Vec4, surface: Vec4, tint: f32, turn: f32) -> ShaderBuffer {
    let word = [surface.x, surface.y, tint, turn];
    ShaderBuffer::new(vec![cloud.to_array(), word], default())
}

/// Writes the published uniform into every receiver material, including ones spawned since, and the
/// cloud and surface weather into the kit's shared buffer. Scans only when the uniform or a
/// material set changed.
pub fn apply_receiver_weather(
    weather: Res<ReceiverWeather>,
    surface: Res<ReceiverSurface>,
    fallen: Option<Res<SurfaceWeather>>,
    (look, turn): (Option<Res<SeasonLook>>, Option<Res<SeasonTurn>>),
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    water: Option<ResMut<Assets<WaterMaterial>>>,
    terrain: Option<ResMut<Assets<TerrainMaterial>>>,
) {
    let uniform = weather.0;
    let moved = weather.is_changed();
    if moved
        || surface.is_changed()
        || look.as_ref().is_some_and(|l| l.is_changed())
        || turn.as_ref().is_some_and(|t| t.is_changed())
    {
        let turn = turn.as_deref().map_or(0.0, SeasonTurn::left);
        let tint = look.as_deref().copied().unwrap_or_default().tint;
        buffers
            .insert(
                KIT_WEATHER.id(),
                kit_weather_buffer(uniform, surface.0, tint, turn),
            )
            .expect("fixed UUID");
    }
    let wet = surface.is_changed();
    if let Some(mut water) = water
        && (moved || wet || water.is_changed())
    {
        write_all(
            &mut water,
            uniform,
            |m| m.params.weather,
            |m| &mut m.params.weather,
        );
        // The rain rings and the snow on the ice: (rain falling now, snow that fell). Only the
        // fallen snow: the season's own winter ice look stays as seasons drew it.
        let want = (surface.0.z, fallen.as_deref().map_or(0.0, |f| f.snow_accum));
        for (id, want) in water
            .iter()
            .filter(|(_, m)| (m.params.rain, m.params.snow) != want)
            .map(|(id, _)| (id, want))
            .collect::<Vec<_>>()
        {
            if let Some(mut m) = water.get_mut(id) {
                (m.params.rain, m.params.snow) = want;
            }
        }
    }
    if let Some(mut terrain) = terrain
        && (moved || wet || terrain.is_changed())
    {
        write_all(
            &mut terrain,
            uniform,
            |m| m.params.weather,
            |m| &mut m.params.weather,
        );
        write_all(
            &mut terrain,
            surface.0.y,
            |m| m.params.wetness,
            |m| &mut m.params.wetness,
        );
    }
}

/// Writes the published surface word into every car material's snow and wetness, as the stronger
/// of the static `kit_hooks` value and the live one (`car_material::live_params`). Cars have no
/// shared weather binding and only one material per car slot, so they are written per material,
/// and only when the published word or the set of car materials changed: the word is already
/// throttled to visible steps, so a slow build-up writes them a few hundred times at most and a
/// steady surface never.
pub fn apply_car_surface(
    surface: Res<ReceiverSurface>,
    config: Option<Res<crate::RenderConfig>>,
    cars: Option<ResMut<Assets<crate::car_material::CarMaterial>>>,
) {
    let Some(mut cars) = cars else { return };
    if !surface.is_changed() && !cars.is_changed() {
        return;
    }
    let hooks = config.map_or(crate::KitHooks::None, |c| c.kit_hooks);
    let (snow, wetness) = crate::car_material::live_params(hooks, surface.0);
    let stale: Vec<_> = cars
        .iter()
        .filter(|(_, m)| m.extension.params.snow != snow || m.extension.params.wetness != wetness)
        .map(|(id, _)| id)
        .collect();
    for id in stale {
        if let Some(mut m) = cars.get_mut(id) {
            m.extension.params.snow = snow;
            m.extension.params.wetness = wetness;
        }
    }
}

pub struct ReceiverWeatherPlugin;

impl Plugin for ReceiverWeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Assets<ShaderBuffer>>()
            .init_resource::<ReceiverWeather>()
            .init_resource::<ReceiverSurface>()
            .init_resource::<SurfaceWeather>()
            .init_resource::<Precipitation>()
            // With the advances: after the clock, before the scripted commands (hex-app's
            // `in_commands_slot` orders itself after this) and the lighting that reads them.
            .add_systems(
                Update,
                drive_surface
                    .after(hooks::advance_time_of_day)
                    .before(hooks::apply_time_of_day),
            )
            .add_systems(
                Update,
                (
                    publish_receiver_weather,
                    (apply_receiver_weather, apply_car_surface),
                )
                    .chain()
                    .after(hooks::apply_time_of_day),
            );
        // Present before the first frame at its full 32-byte layout: a kit material whose buffer
        // is missing never prepares, and one bound to a shorter buffer fails validation.
        app.world_mut()
            .resource_mut::<Assets<ShaderBuffer>>()
            .insert(
                KIT_WEATHER.id(),
                kit_weather_buffer(Vec4::ZERO, Vec4::ZERO, SeasonLook::default().tint, 0.0),
            )
            .expect("fixed UUID");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Scenario, config::KitHooks, hooks::HooksPlugin, kit_material::KitMaterial};
    use std::path::PathBuf;

    fn shader(rel: &str) -> String {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
    }

    /// Source with `//` comments removed, so a call named only in a comment does not count.
    fn code(src: &str) -> String {
        src.lines()
            .map(|l| l.split("//").next().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn cloudy(cover: f32) -> WeatherFrame {
        WeatherFrame {
            cloud_cover: cover,
            cloud_offset_xz: Vec2::new(31.0, -17.0),
            wind_xz_mps: Vec2::new(4.0, 3.0),
        }
    }

    const SUN: Vec3 = Vec3::new(0.3, 0.8, 0.5);

    #[test]
    fn the_uniform_is_zero_for_clear_weather_and_undriven_light() {
        assert_eq!(
            receiver_uniform(&WeatherFrame::default(), SUN, true),
            Vec4::ZERO
        );
        let offset_only = WeatherFrame {
            cloud_offset_xz: Vec2::new(500.0, 9.0),
            ..default()
        };
        assert_eq!(receiver_uniform(&offset_only, SUN, true), Vec4::ZERO);
        assert_eq!(receiver_uniform(&cloudy(0.8), SUN, false), Vec4::ZERO);
        let u = receiver_uniform(&cloudy(0.8), SUN, true);
        let key = SUN.normalize();
        assert_eq!(
            u,
            Vec4::new(31.0, -17.0, 0.8, hooks::global_key_dim(key, &cloudy(0.8)))
        );
        assert!(u.w > 0.0 && u.w <= hooks::KEY_GLOBAL_DIM, "{u}");
    }

    #[test]
    fn a_receiver_takes_the_stronger_of_global_and_local_not_the_product() {
        let frame = cloudy(0.6);
        let key = SUN.normalize();
        let u = receiver_uniform(&frame, key, true);
        let g = u.w;
        assert!(g > 0.0);
        let (mut under_cloud, mut open) = (0, 0);
        for x in -30..30 {
            for z in -30..30 {
                let p = Vec3::new(x as f32 * 53.0, 0.0, z as f32 * 53.0);
                let local = receiver_shadow(p, key, &frame).min(RECEIVER_MAX_DIM);
                // The directional light is already dimmed by (1 - g); the receiver scales that.
                let seen = (1.0 - g) * direct_scale(p, key, u);
                let want = 1.0 - local.max(g);
                assert!((seen - want).abs() < 1e-5, "{p}: {seen} vs {want}");
                assert!(seen <= 1.0 - g + 1e-6, "never brighter than the dimmed key");
                if local > g + 0.1 {
                    under_cloud += 1;
                    assert!(seen < (1.0 - g) * (1.0 - 0.05), "{p}: {seen}");
                } else if local <= g {
                    open += 1;
                    assert_eq!(direct_scale(p, key, u), 1.0, "{p}: no second dimming");
                }
            }
        }
        assert!(under_cloud > 50 && open > 50, "{under_cloud} {open}");
    }

    /// A cloud never removes the whole direct term: the sun leaks through it, as it does for the
    /// global dimming, so a receiver under a solid cloud keeps `1 - RECEIVER_MAX_DIM` of the clear
    /// key light (cloudy noon measured at about half the clear ground luminance without the cap).
    #[test]
    fn a_solid_cloud_leaves_the_sun_leaking_through_the_receivers() {
        const { assert!(RECEIVER_MAX_DIM < 1.0 && RECEIVER_MAX_DIM > hooks::KEY_GLOBAL_DIM) };
        let key = SUN.normalize();
        for cover in [0.7, 1.0] {
            let frame = cloudy(cover);
            let u = receiver_uniform(&frame, key, true);
            let mut darkest = 1.0f32;
            for x in -30..30 {
                for z in -30..30 {
                    let p = Vec3::new(x as f32 * 53.0, 0.0, z as f32 * 53.0);
                    let seen = (1.0 - u.w) * direct_scale(p, key, u);
                    darkest = darkest.min(seen);
                }
            }
            assert!(
                darkest >= 1.0 - RECEIVER_MAX_DIM - 1e-5,
                "cover {cover}: {darkest}"
            );
            assert!(
                darkest < 1.0 - RECEIVER_MAX_DIM + 1e-3,
                "the cap is reached under solid cloud"
            );
        }
    }

    #[test]
    fn clear_is_exactly_one_everywhere_and_a_grazing_light_is_not_shaded() {
        for p in [Vec3::ZERO, Vec3::new(40.0, 7.0, -25.0), Vec3::splat(-3.0e3)] {
            assert_eq!(direct_scale(p, SUN, Vec4::ZERO), 1.0);
            assert_eq!(
                direct_scale(p, Vec3::ZERO, receiver_uniform(&cloudy(1.0), SUN, true)),
                1.0
            );
            let low = Vec3::new(1.0, 0.02, 0.0);
            assert_eq!(
                direct_scale(p, low, receiver_uniform(&cloudy(1.0), SUN, true)),
                1.0
            );
        }
        assert_eq!(
            direct_scale(Vec3::ZERO, SUN, Vec4::new(0.0, 0.0, f32::NAN, 0.0)),
            1.0
        );
    }

    #[test]
    fn the_uniform_is_throttled_while_clouds_drift_and_exact_when_they_clear() {
        let base = Vec4::new(10.0, 5.0, 0.5, 0.2);
        assert_eq!(settle(base, base + Vec4::new(0.4, 0.0, 0.0, 0.0)), base);
        assert_eq!(settle(base, base + Vec4::new(0.0, 0.0, 0.004, 0.0)), base);
        assert_eq!(settle(base, base + Vec4::new(0.0, 0.0, 0.0, 0.004)), base);
        let moved = base + Vec4::new(0.0, -1.0, 0.0, 0.0);
        assert_eq!(settle(base, moved), moved);
        let covered = base + Vec4::new(0.0, 0.0, 0.01, 0.0);
        assert_eq!(settle(base, covered), covered);
        assert_eq!(settle(base, Vec4::ZERO), Vec4::ZERO);
        let first = Vec4::new(0.2, 0.1, 0.01, 0.001);
        assert_eq!(settle(Vec4::ZERO, first), first);
    }

    fn rig(weather: WeatherFrame, hour: f32) -> App {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .insert_resource(ActiveScenario(Scenario::Kit))
            .insert_resource(crate::RenderConfig::default())
            .add_plugins((
                HooksPlugin {
                    hooks: KitHooks::None,
                },
                ReceiverWeatherPlugin,
            ))
            .init_resource::<Assets<KitMaterial>>()
            .init_resource::<Assets<WaterMaterial>>()
            .init_resource::<Assets<TerrainMaterial>>()
            .insert_resource(TimeOfDay {
                hour,
                ..TimeOfDay::default()
            })
            .insert_resource(weather);
        app.update();
        app
    }

    #[test]
    fn moving_weather_does_not_invalidate_kit_assets() {
        let mut app = rig(cloudy(0.7), 10.0);
        let _kit = app
            .world_mut()
            .resource_mut::<Assets<KitMaterial>>()
            .add(KitMaterial::default());
        app.update();
        let before = app.world().resource::<ReceiverWeather>().0;
        app.world_mut()
            .resource_mut::<WeatherFrame>()
            .cloud_offset_xz
            .x += 10.0;
        let tick = app
            .world()
            .resource_ref::<Assets<KitMaterial>>()
            .last_changed();
        app.update();
        assert_ne!(before, app.world().resource::<ReceiverWeather>().0);
        assert_eq!(
            tick,
            app.world()
                .resource_ref::<Assets<KitMaterial>>()
                .last_changed()
        );
    }

    fn kit_weather(app: &App) -> Vec<Vec4> {
        let buffers = app.world().resource::<Assets<ShaderBuffer>>();
        app.world()
            .resource::<Assets<KitMaterial>>()
            .iter()
            .map(|(_, m)| {
                let data = buffers
                    .get(&m.extension.weather)
                    .unwrap()
                    .cast_slice::<[f32; 4]>()
                    .unwrap();
                Vec4::from_array(data[0])
            })
            .collect()
    }

    #[test]
    fn systems_publish_into_every_receiver_material_and_clearing_zeroes_them() {
        let mut app = rig(cloudy(0.7), 10.0);
        let published = app.world().resource::<ReceiverWeather>().0;
        assert!(published.z > 0.0 && published.w > 0.0, "{published}");
        let a = app
            .world_mut()
            .resource_mut::<Assets<KitMaterial>>()
            .add(KitMaterial {
                base: default(),
                extension: default(),
            });
        let w = app
            .world_mut()
            .resource_mut::<Assets<WaterMaterial>>()
            .add(WaterMaterial {
                params: default(),
                noise: default(),
                shelters: default(),
                key: default(),
            });
        app.update();
        assert_eq!(kit_weather(&app), vec![published], "a material added later");
        let water = app.world().resource::<Assets<WaterMaterial>>();
        assert_eq!(water.get(&w).unwrap().params.weather, published);
        let _ = a;
        app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = 0.0;
        app.update();
        assert_eq!(app.world().resource::<ReceiverWeather>().0, Vec4::ZERO);
        assert_eq!(kit_weather(&app), vec![Vec4::ZERO]);
    }

    fn buffer_words(app: &App) -> Vec<[f32; 4]> {
        app.world()
            .resource::<Assets<ShaderBuffer>>()
            .get(&KIT_WEATHER)
            .unwrap()
            .cast_slice::<[f32; 4]>()
            .unwrap()
            .to_vec()
    }

    #[test]
    fn kit_weather_buffer_keeps_the_cloud_word_and_adds_the_surface_word() {
        // Present before the first Update, already the full 32-byte layout.
        let mut app = App::new();
        app.add_plugins(ReceiverWeatherPlugin);
        let before = app
            .world()
            .resource::<Assets<ShaderBuffer>>()
            .get(&KIT_WEATHER)
            .unwrap()
            .cast_slice::<[f32; 4]>()
            .unwrap()
            .len();
        assert_eq!(before * 16, 32);

        let mut app = rig(cloudy(0.7), 10.0);
        let cloud = receiver_uniform(&cloudy(0.7), hooks::atmosphere(10.0).key().0, true);
        assert_eq!(app.world().resource::<ReceiverWeather>().0, cloud);
        assert_eq!(buffer_words(&app)[0], cloud.to_array(), "the cloud word");
        assert_eq!(
            buffer_words(&app)[1],
            [0.0, 0.0, 1.0, 0.0],
            "dry, bare, default tint"
        );
        *app.world_mut().resource_mut::<SurfaceWeather>() = SurfaceWeather {
            wetness: 0.5,
            snow_accum: 0.25,
            ..default()
        };
        app.update();
        // The frame's advance dried and melted it a little under the clear sky first.
        let s = *app.world().resource::<SurfaceWeather>();
        assert!(
            s.wetness > 0.49 && s.wetness < 0.5 && s.snow_accum < 0.25,
            "{s:?}"
        );
        let words = buffer_words(&app);
        assert_eq!(words[0], cloud.to_array(), "the cloud word is unchanged");
        assert_eq!(words[1], [s.snow(), s.wetness, 1.0, 0.0]);
        assert_eq!(words.len(), 2);
    }

    #[test]
    fn the_surface_word_is_throttled_while_it_eases_and_exact_at_rest() {
        let base = Vec4::new(0.5, 0.4, 0.6, 0.0);
        let small = base + Vec4::new(0.0, 0.004, 0.0, 0.0);
        assert_eq!(settle_surface(base, small, false), base);
        assert_eq!(settle_surface(base, small, true), small, "at rest: exact");
        let moved = base + Vec4::new(2.0 * LEVEL_STEP, 0.0, 0.0, 0.0);
        assert_eq!(settle_surface(base, moved, false), moved);
        assert_eq!(settle_surface(base, Vec4::ZERO, false), Vec4::ZERO);
        let first = Vec4::new(0.0, 0.0001, 0.0, 0.0);
        assert_eq!(settle_surface(Vec4::ZERO, first, false), first);
    }

    /// Precipitation's slow ramp moves the shared buffer only on a visible step, and a clear sky
    /// over a dry surface never rewrites it.
    #[test]
    fn a_slow_ramp_rewrites_the_kit_buffer_only_on_a_visible_step() {
        let mut app = rig(WeatherFrame::default(), hooks::NOON);
        app.update();
        let changed = |app: &App| {
            app.world()
                .resource_ref::<Assets<ShaderBuffer>>()
                .last_changed()
        };
        let quiet = changed(&app);
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(changed(&app), quiet, "clear and dry: no buffer write");
        let mut writes = 0;
        let mut last = changed(&app);
        for i in 1..=200 {
            app.world_mut().resource_mut::<SurfaceWeather>().wetness = 0.5 + i as f32 * 1.0e-4;
            app.update();
            if changed(&app) != last {
                writes += 1;
                last = changed(&app);
            }
        }
        // 0.02 of ramp over LEVEL_STEP 0.005: about 4 writes, plus the final resting one at most.
        assert!(writes <= 6, "{writes} writes");
    }

    #[test]
    fn the_scan_writes_rain_and_snow_into_water_and_wetness_into_the_bed() {
        let mut app = rig(WeatherFrame::default(), hooks::NOON);
        let w = app
            .world_mut()
            .resource_mut::<Assets<WaterMaterial>>()
            .add(WaterMaterial {
                params: default(),
                noise: default(),
                shelters: default(),
                key: default(),
            });
        app.update();
        let tick = app
            .world()
            .resource_ref::<Assets<WaterMaterial>>()
            .last_changed();
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(
            app.world()
                .resource_ref::<Assets<WaterMaterial>>()
                .last_changed(),
            tick,
            "clear and dry: the water is never rewritten"
        );
        *app.world_mut().resource_mut::<Precipitation>() = Precipitation {
            rain: 0.6,
            ..default()
        };
        app.world_mut().resource_mut::<SurfaceWeather>().snow_accum = 0.5;
        app.update();
        let m = app
            .world()
            .resource::<Assets<WaterMaterial>>()
            .get(&w)
            .unwrap()
            .params;
        assert_eq!(m.rain, 0.6);
        assert!(m.snow > 0.0 && m.snow <= 0.5, "{}", m.snow);
        // The season's snow is not the ice's: winter alone leaves the ice as seasons drew it.
        {
            let mut sw = app.world_mut().resource_mut::<SurfaceWeather>();
            sw.snow_accum = 0.0;
            sw.season_snow = 0.85;
        }
        app.update();
        let snow = app
            .world()
            .resource::<Assets<WaterMaterial>>()
            .get(&w)
            .unwrap()
            .params
            .snow;
        assert_eq!(snow, 0.0, "season snow never reaches the ice word");
    }

    /// Cars have no shared buffer: their writer follows the published, already throttled surface
    /// word, so a slow ramp writes them only on a visible step and a dry, clear world never does.
    #[test]
    fn car_surface_writes_only_on_a_visible_step() {
        use crate::car_material::{CarExt, CarMaterial};
        let mut app = rig(WeatherFrame::default(), hooks::NOON);
        app.init_resource::<Assets<CarMaterial>>();
        let car = app
            .world_mut()
            .resource_mut::<Assets<CarMaterial>>()
            .add(CarMaterial {
                base: default(),
                extension: CarExt::default(),
            });
        app.update();
        let changed = |app: &App| {
            app.world()
                .resource_ref::<Assets<CarMaterial>>()
                .last_changed()
        };
        let quiet = changed(&app);
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(changed(&app), quiet, "dry and clear: no car write");
        let mut writes = 0;
        let mut last = changed(&app);
        for i in 1..=200 {
            app.world_mut().resource_mut::<SurfaceWeather>().wetness = 0.5 + i as f32 * 1.0e-4;
            app.update();
            if changed(&app) != last {
                writes += 1;
                last = changed(&app);
            }
        }
        assert!(writes <= 6, "{writes} writes");
        let w = app.world().resource::<ReceiverSurface>().0.y;
        let p = app
            .world()
            .resource::<Assets<CarMaterial>>()
            .get(&car)
            .unwrap()
            .extension
            .params;
        assert_eq!(
            (p.snow, p.wetness),
            (0.0, w),
            "the car carries the published wetness"
        );
    }

    #[test]
    fn a_kit_material_is_left_alone_while_the_uniform_holds() {
        let mut app = rig(cloudy(0.7), 10.0);
        let id = app
            .world_mut()
            .resource_mut::<Assets<KitMaterial>>()
            .add(KitMaterial {
                base: default(),
                extension: default(),
            });
        app.update();
        app.update();
        let before = kit_weather(&app);
        for _ in 0..5 {
            app.update();
        }
        let after = kit_weather(&app);
        assert!(
            app.world()
                .resource::<Assets<KitMaterial>>()
                .contains(id.id())
        );
        assert_eq!(before, after);
    }

    /// The receivers' forward shaders import the one shared sampler and call it before the
    /// lighting call, scaling only `directional_shadow_factor` (ambient, emissives and the
    /// refracted scene are not an input to it).
    #[test]
    fn every_receiver_imports_and_calls_the_shared_sampler_before_its_lighting() {
        let call = "receiver_direct_scale(";
        for (path, uniform, lighting) in [
            (
                "assets/shaders/kit_material.wesl",
                "kit_weather",
                "out.color = apply_pbr_lighting(pbr_input)",
            ),
            (
                "assets/shaders/grass.wesl",
                "gc::grass.weather",
                "pbr_functions::apply_pbr_lighting(pbr)",
            ),
            (
                "assets/shaders/water.wesl",
                "water.weather",
                "pbr_functions::apply_pbr_lighting(pbr)",
            ),
            (
                "assets/shaders/water_terrain.wesl",
                "terrain.weather",
                "pbr_functions::apply_pbr_lighting(pbr)",
            ),
        ] {
            let src = code(&shader(path));
            assert!(
                src.contains("import hex_render::weather::receiver_direct_scale;"),
                "{path}: imports the shared sampler by name"
            );
            let at = src
                .find(&format!("directional_shadow_factor *= {call}"))
                .unwrap_or_else(|| panic!("{path}: scales directional_shadow_factor"));
            let lit = src
                .find(lighting)
                .unwrap_or_else(|| panic!("{path}: {lighting}"));
            assert!(
                at < lit,
                "{path}: the shade is set before the lighting call"
            );
            let stmt = &src[at..src[at..].find(';').map(|e| at + e).unwrap()];
            assert!(stmt.contains(uniform), "{path}: reads {uniform}: {stmt}");
            assert!(
                stmt.contains("vb::lights.directional_lights[0].direction_to_light"),
                "{path}: shades along the key light: {stmt}"
            );
            assert_eq!(src.matches(call).count(), 1, "{path}: one call site");
            for banned in ["ambient", "emissive", "view_transmission"] {
                assert!(!stmt.contains(banned), "{path}: {stmt}");
            }
        }
    }

    /// Where `needle` first appears inside an `@if(<cond>) {` block of `src`, by brace depth.
    fn inside_if(src: &str, needle: &str, cond: &str) -> bool {
        let at = src.find(needle).unwrap();
        let mut stack: Vec<bool> = vec![];
        let mut pending = false;
        let bytes = src.as_bytes();
        let mut i = 0;
        while i < at {
            if src[i..].starts_with(&format!("@if({cond})")) {
                pending = true;
            }
            match bytes[i] {
                b'{' => {
                    stack.push(pending);
                    pending = false;
                }
                b'}' => {
                    stack.pop();
                }
                b';' => pending = false,
                _ => {}
            }
            i += 1;
        }
        stack.contains(&true)
    }

    #[test]
    fn the_kit_entity_and_instanced_draws_share_the_one_forward_call() {
        let wesl = code(&shader("assets/shaders/kit_material.wesl"));
        let call = "receiver_direct_scale(";
        assert!(
            !inside_if(&wesl, call, "KIT_INSTANCED"),
            "the call is not instanced-only"
        );
        assert!(
            !inside_if(&wesl, call, "!KIT_INSTANCED"),
            "the call is not entity-only"
        );
        assert!(
            !inside_if(&wesl, call, "PREPASS_PIPELINE"),
            "the deferred and prepass branch is untouched"
        );
        // Both draw paths run this module: the entity path through the material's fragment_shader,
        // the production instanced path through its own pipeline with KIT_INSTANCED.
        let material = code(&shader("crates/hex-render/src/kit_material.rs"));
        assert!(material.contains("fn fragment_shader() -> ShaderRef {\n        SHADER.into()"));
        let inst = code(&shader("crates/hex-render/src/kit_instances.rs"));
        assert!(
            inst.contains("fragment: server.load(SHADER)"),
            "instanced loads SHADER"
        );
        assert!(inst.contains("\"KIT_INSTANCED\".into()"));
        assert!(
            inst.contains(
                "use crate::kit_material::{KitMaterial, PREPASS_SHADER, SHADER, VERTEX_SHADER}"
            ),
            "the instanced SHADER is kit_material's"
        );
        assert!(material.contains("pub const SHADER: &str = \"shaders/kit_material.wesl\""));
    }

    #[test]
    fn the_wesl_residual_mirrors_receiver_residual_scale() {
        use wgpu::naga;
        let src = include_str!("weather.wesl");
        let module = naga::front::wgsl::parse_str(src).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        assert!(
            module
                .functions
                .iter()
                .any(|(_, f)| f.name.as_deref() == Some("receiver_direct_scale")),
            "receiver_direct_scale missing from weather.wesl"
        );
        let body = code(src);
        let f = &body[body.find("fn receiver_direct_scale").unwrap()..];
        for needle in [
            "if !(weather.z > 0.0) {\n        return 1.0;",
            "let g = clamp(weather.w, 0.0, 1.0);",
            "if g >= 1.0 {\n        return 1.0;",
            "min(receiver_shadow(world_pos, light_dir, weather.xy, weather.z), RECEIVER_MAX_DIM)",
            "return (1.0 - max(local, g)) / (1.0 - g);",
        ] {
            assert!(f.contains(needle), "weather.wesl: {needle}");
        }
    }
}
