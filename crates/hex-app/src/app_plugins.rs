//! The `hex-app` plugins and `AppSet`, the chain `hex-app`'s `Update` systems are placed in:
//! commands run before the game applies them, and state is published after the cars and the view
//! are updated. A few systems (`capture::hold_time`, `exit_guard::arm_on_request`) order with
//! `.after(...)` instead, and `hex-play` and `hex-render` order their own sets.
use bevy::app::OnAppExitSystems;
use bevy::ecs::{schedule::ScheduleConfigs, system::ScheduleSystem};
use bevy::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
use crate::exit_guard;
use crate::{actions, capture, control, persist, photo, photo_fx};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AppSet {
    Frame,
    Flags,
    Input,
    Hover,
    Commands,
    Apply,
    Photo,
    Focus,
    Walk,
    Export,
    Effects,
    Persist,
    Latest,
    Packs,
    View,
    Mirror,
    Cars,
    State,
    Diagnostics,
    Exit,
}

/// Chains the [`AppSet`]s in their order.
pub(crate) fn order_sets(app: &mut App) {
    app.configure_sets(
        Update,
        (
            AppSet::Frame,
            AppSet::Flags,
            AppSet::Input,
            AppSet::Hover,
            AppSet::Commands,
            AppSet::Apply,
            AppSet::Photo,
            AppSet::Focus,
            AppSet::Walk,
            AppSet::Export,
            AppSet::Effects,
            AppSet::Persist,
            AppSet::Latest,
            AppSet::Packs,
            AppSet::View,
            AppSet::Mirror,
            AppSet::Cars,
            AppSet::State,
            AppSet::Diagnostics,
            AppSet::Exit,
        )
            .chain(),
    );
}

/// Places a system that runs scripted commands in [`AppSet::Commands`], after the frame's cloud and
/// clock advance and before the key light, sky and receivers read them. A command that sets the
/// weather or the hour is therefore observed in the frame it runs, and it is not then moved by the
/// same frame's advance: a `set_weather` offset is exactly the one asked for. This pins
/// `hex_render::hooks`' `advance_time_of_day` (which `advance_weather` precedes) and the surface's
/// `drive_surface` before the commands and `apply_time_of_day` after them, so a scripted `wetness`
/// or `snow_lying` is not stepped by the frame it is set in.
pub(crate) fn in_commands_slot<M>(
    systems: impl IntoScheduleConfigs<ScheduleSystem, M>,
) -> ScheduleConfigs<ScheduleSystem> {
    systems
        .in_set(AppSet::Commands)
        .after(hex_render::hooks::advance_time_of_day)
        .after(hex_render::surface_weather::drive_surface)
        .before(hex_render::hooks::apply_time_of_day)
}

pub(crate) struct ActionsPlugin;

impl Plugin for ActionsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<actions::ActionQueue>()
            .add_systems(Update, actions::read_input.in_set(AppSet::Input))
            .add_systems(
                PreUpdate,
                (actions::drop_live_input, actions::claim_t_key).after(bevy::input::InputSystems),
            );
    }
}

pub(crate) struct PhotoPlugin;

impl Plugin for PhotoPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<photo::PhotoSettings>()
            .init_resource::<photo::PhotoSession>()
            .init_resource::<photo::PhotoExports>()
            .init_resource::<photo::PhotoFocus>()
            .add_systems(
                Update,
                photo::sync
                    .in_set(AppSet::Photo)
                    .after(hex_render::hooks::apply_time_of_day),
            )
            .add_systems(Update, photo::focus_pick.in_set(AppSet::Focus))
            .add_systems(Update, photo::run_exports.in_set(AppSet::Export));
    }
}

pub(crate) struct PhotoFxPlugin;

impl Plugin for PhotoFxPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<photo_fx::PhotoFxSettings>()
            .add_systems(Update, photo_fx::sync.in_set(AppSet::Effects));
    }
}

pub(crate) struct PersistPlugin;

impl Plugin for PersistPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<persist::PersistQueue>()
            .init_resource::<persist::SavedSettings>()
            .add_systems(Update, persist::run.in_set(AppSet::Persist))
            .add_systems(Update, persist::keep_latest.in_set(AppSet::Latest))
            .add_systems(Last, persist::save_on_exit.in_set(OnAppExitSystems));
    }
}

pub(crate) struct ControlPlugin;

impl Plugin for ControlPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<control::ExitRequest>()
            .add_systems(Update, in_commands_slot(control::run_commands))
            .add_systems(Update, capture::hold_time.after(control::run_commands))
            .add_systems(Update, control::publish_state.in_set(AppSet::State))
            .add_systems(Update, control::exit_when_idle.in_set(AppSet::Exit))
            .add_systems(Last, control::dump_state_on_exit.in_set(OnAppExitSystems));
        // Every exit write runs in `OnAppExitSystems`, after the window-close `AppExit`
        // (`ExitSystems`); the process ends after them instead of in Bevy's teardown.
        #[cfg(not(target_arch = "wasm32"))]
        {
            app.add_systems(
                Update,
                exit_guard::arm_on_request.after(control::exit_when_idle),
            )
            .add_systems(Last, exit_guard::exit_after_writes.after(OnAppExitSystems));
            exit_guard::add_render_delay(app);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::cmd_set_weather;
    use bevy::time::{TimePlugin, TimeUpdateStrategy, Virtual};
    use hex_render::{
        ActiveScenario, RenderConfig, Scenario,
        config::KitHooks,
        hooks::{self, HooksPlugin},
        kit_material::KitMaterial,
        receivers::{ReceiverWeather, ReceiverWeatherPlugin},
        water::{TerrainMaterial, WaterMaterial},
        weather::WeatherFrame,
        wind::{Season, WindPlugin, WindUniform, wind_target},
    };

    /// What the stand-in for `control::run_commands` applies on its next run.
    #[derive(Resource, Default)]
    struct Pending(Option<Patch>);

    /// The season the stand-in sets on its next run.
    #[derive(Resource, Default)]
    struct PendingSeason(Option<Season>);

    fn scripted_season(mut pending: ResMut<PendingSeason>, mut season: ResMut<Season>) {
        if let Some(s) = pending.0.take() {
            season.set_if_neq(s);
        }
    }

    type Patch = (Option<f32>, Option<[f32; 2]>, Option<[f32; 2]>);

    /// `run_commands` itself drains the process-wide `INBOX` and reads `READY`, which other tests
    /// share, so the test runs this stand-in in the slot `in_commands_slot` gives it.
    fn scripted(mut pending: ResMut<Pending>, mut weather: ResMut<WeatherFrame>) {
        if let Some((cover, offset, wind)) = pending.0.take() {
            cmd_set_weather(&mut weather, cover, offset, wind);
        }
    }

    /// The precipitation half of a pending `set_weather`.
    #[derive(Resource, Default)]
    struct PendingPrecip(Option<crate::control::PrecipPatch>);

    fn scripted_precip(
        mut pending: ResMut<PendingPrecip>,
        mut weather: ResMut<WeatherFrame>,
        mut precip: ResMut<hex_render::precip::Precipitation>,
        mut surface: ResMut<hex_render::surface_weather::SurfaceWeather>,
        mut base: ResMut<hex_render::precip::BaseCover>,
    ) {
        if let Some(patch) = pending.0.take() {
            crate::control::cmd_set_precip(
                &mut weather,
                &mut precip,
                &mut surface,
                &mut base,
                None,
                patch,
            );
        }
    }

    fn rig(start: WeatherFrame) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .insert_resource(ActiveScenario(Scenario::Kit))
            .insert_resource(RenderConfig::default())
            .add_plugins((
                HooksPlugin {
                    hooks: KitHooks::None,
                },
                ReceiverWeatherPlugin,
                WindPlugin,
            ))
            .init_resource::<Assets<KitMaterial>>()
            .init_resource::<Assets<WaterMaterial>>()
            .init_resource::<Assets<TerrainMaterial>>()
            .init_resource::<Pending>()
            .init_resource::<PendingSeason>()
            .init_resource::<PendingPrecip>()
            .insert_resource(start)
            .add_systems(
                Update,
                in_commands_slot((scripted, scripted_season, scripted_precip)),
            );
        let sun = app
            .world_mut()
            .spawn((DirectionalLight::default(), Transform::default()))
            .id();
        app.update();
        app.update();
        (app, sun)
    }

    fn cloudy_start() -> WeatherFrame {
        WeatherFrame {
            cloud_cover: 0.4,
            cloud_offset_xz: Vec2::new(10.0, 10.0),
            wind_xz_mps: hooks::DEFAULT_CLOUD_WIND,
        }
    }

    fn lux(app: &App, sun: Entity) -> f32 {
        app.world()
            .get::<DirectionalLight>(sun)
            .unwrap()
            .illuminance
    }

    /// A command that sets the weather is observed by the key light and the receivers in the same
    /// `update()` it ran in, and the offset is exactly the one asked for: the frame's cloud advance
    /// ran before the command, so wind did not move it afterwards. Starts with clouds up and the
    /// default wind, so an unordered command would pick up wind x dt (or be read a frame late).
    #[test]
    fn a_scripted_weather_is_observed_in_the_frame_it_runs() {
        let (mut app, sun) = rig(cloudy_start());
        let before = lux(&app, sun);
        let want = Vec2::new(250.0, -130.0);
        app.world_mut().resource_mut::<Pending>().0 =
            Some((Some(1.0), Some(want.to_array()), None));
        app.update();

        let frame = *app.world().resource::<WeatherFrame>();
        assert_eq!(frame.cloud_offset_xz, want, "no wind carried it this frame");
        assert_eq!(frame.cloud_cover, 1.0);
        let published = app.world().resource::<ReceiverWeather>().0;
        assert_eq!(published.xy(), want, "receivers read the new offset");
        assert_eq!(published.z, 1.0, "receivers read the new cover");
        let (key_dir, clear, _) = hooks::atmosphere(12.0).key();
        let scale = hooks::key_cloud_scale(key_dir, &frame);
        assert!(scale < 0.7, "full cover dims the key: {scale}");
        assert!(
            (lux(&app, sun) - clear * scale).abs() <= 0.011 * clear,
            "the key light carries this frame's cover: {} vs {}",
            lux(&app, sun),
            clear * scale
        );
        assert!(lux(&app, sun) < before, "{} vs {before}", lux(&app, sun));
    }

    /// A scripted surface (`wetness`, `snow_lying`) reaches the receivers' published surface word
    /// in the frame it runs, exactly as asked: `drive_surface` stepped before the command, so the
    /// frame does not dry or melt it. A storm raises the cover in the same write.
    #[test]
    fn a_set_weather_surface_value_is_observed_the_same_frame() {
        use hex_render::receivers::ReceiverSurface;
        let (mut app, _) = rig(WeatherFrame::default());
        assert_eq!(app.world().resource::<ReceiverSurface>().0, Vec4::ZERO);
        app.world_mut().resource_mut::<PendingPrecip>().0 = Some(crate::control::PrecipPatch {
            storm: Some(1.0),
            wetness: Some(0.4),
            snow_lying: Some(0.5),
            ..default()
        });
        app.update();
        let word = app.world().resource::<ReceiverSurface>().0;
        assert_eq!((word.x, word.y), (0.5, 0.4), "snow and wetness as set");
        assert_eq!(word.z, 1.0, "the storm rains now");
        assert_eq!(
            app.world().resource::<WeatherFrame>().cloud_cover,
            hex_render::precip::STORM_MIN_COVER,
            "a storm raises the cover"
        );
    }

    /// Every dial back to 0 (the HUD's weather controls) puts back the cover the storm raised.
    #[test]
    fn clearing_set_weather_restores_the_cover_the_storm_raised() {
        let (mut app, _) = rig(WeatherFrame {
            cloud_cover: 0.25,
            ..default()
        });
        app.world_mut().resource_mut::<PendingPrecip>().0 = Some(crate::control::PrecipPatch {
            storm: Some(1.0),
            ..default()
        });
        app.update();
        let cover = |app: &App| app.world().resource::<WeatherFrame>().cloud_cover;
        assert_eq!(cover(&app), hex_render::precip::STORM_MIN_COVER);
        app.world_mut().resource_mut::<PendingPrecip>().0 = Some(crate::control::PrecipPatch {
            storm: Some(0.0),
            ..default()
        });
        app.update();
        assert_eq!(cover(&app), 0.25, "the cover from before the storm");
        assert_eq!(
            app.world().resource::<hex_render::precip::BaseCover>().0,
            None
        );
    }

    /// A command that sets the season or the cover moves the published wind in the frame it runs (the
    /// wind is driven after the command slot), and the wind then eases toward the new target on
    /// game time: a held capture holds it mid-blend.
    #[test]
    fn a_scripted_season_moves_the_wind_in_the_frame_it_runs() {
        let (mut app, _) = rig(WeatherFrame::default());
        let calm = *app.world().resource::<WindUniform>();
        assert_eq!(
            calm,
            WindUniform::default(),
            "summer, clear: the fixed field"
        );
        app.world_mut().resource_mut::<PendingSeason>().0 = Some(Season::Winter);
        app.update();
        let first = *app.world().resource::<WindUniform>();
        assert_ne!(first, calm, "observed in the frame it ran");
        let target = wind_target(Season::Winter, 0.0);
        assert!(
            first.b.z > 1.0 && first.b.z < target.strength,
            "easing: {first:?}"
        );

        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.update();
        let held = *app.world().resource::<WindUniform>();
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(
            *app.world().resource::<WindUniform>(),
            held,
            "a held clock holds the blend"
        );
        app.world_mut().resource_mut::<Time<Virtual>>().unpause();

        // Cover drives the wind too, also in the frame it is set.
        app.update();
        let before = *app.world().resource::<WindUniform>();
        app.world_mut().resource_mut::<Pending>().0 = Some((Some(1.0), None, None));
        app.update();
        let after = *app.world().resource::<WindUniform>();
        let step = |u: WindUniform| u.b.xy().length();
        assert!(
            step(after) - step(before) > 0.5 * (step(before) - step(first)).abs(),
            "the cover pushes the pace up at once: {before:?} -> {after:?}"
        );
    }

    /// A held capture pauses `Time<Virtual>`, and while it does neither the sky's cloud field nor
    /// the receivers' uniform nor the key light move, wind or not. Clearing the cover then writes
    /// exact clear values in the frame it runs.
    #[test]
    fn a_held_weather_stays_put_and_clearing_it_is_exact() {
        let (mut app, sun) = rig(cloudy_start());
        app.world_mut().resource_mut::<Pending>().0 = Some((Some(0.8), Some([40.0, 25.0]), None));
        app.update();
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.update();
        let held = (
            *app.world().resource::<WeatherFrame>(),
            app.world().resource::<ReceiverWeather>().0,
            lux(&app, sun),
        );
        assert_eq!(held.0.cloud_offset_xz, Vec2::new(40.0, 25.0));
        for _ in 0..90 {
            app.update();
        }
        assert_eq!(*app.world().resource::<WeatherFrame>(), held.0);
        assert_eq!(app.world().resource::<ReceiverWeather>().0, held.1);
        assert_eq!(lux(&app, sun), held.2);

        app.world_mut().resource_mut::<Time<Virtual>>().unpause();
        app.update();
        assert_ne!(
            app.world().resource::<WeatherFrame>().cloud_offset_xz,
            held.0.cloud_offset_xz,
            "positive control: unheld wind carries the clouds"
        );

        app.world_mut().resource_mut::<Pending>().0 = Some((Some(0.0), None, None));
        app.update();
        assert_eq!(app.world().resource::<ReceiverWeather>().0, Vec4::ZERO);
        let (_, clear, _) = hooks::atmosphere(12.0).key();
        assert_eq!(lux(&app, sun), clear, "the exact clear lux is written back");
    }

    /// Still air pins the offset on unheld frames too: zero wind is what makes a scripted offset
    /// fixed for a capture that waits frames before its shot.
    #[test]
    fn a_calm_scripted_weather_is_fixed_across_unheld_frames() {
        let (mut app, _) = rig(cloudy_start());
        app.world_mut().resource_mut::<Pending>().0 =
            Some((Some(0.6), Some([77.0, -33.0]), Some([0.0, 0.0])));
        app.update();
        let at = app.world().resource::<WeatherFrame>().cloud_offset_xz;
        assert_eq!(at, Vec2::new(77.0, -33.0));
        for _ in 0..120 {
            app.update();
            assert_eq!(app.world().resource::<WeatherFrame>().cloud_offset_xz, at);
        }
        assert_eq!(app.world().resource::<ReceiverWeather>().0.xy(), at);
    }
}
