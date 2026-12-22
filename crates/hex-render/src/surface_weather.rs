//! The surface's weather state (P5): the one owner of the snow lying on the ground and of the
//! surfaces' wetness. The season writes only [`SurfaceWeather::season_snow`]
//! (`crate::season::season_snow`); precipitation writes [`SurfaceWeather::snow_accum`] and
//! [`SurfaceWeather::wetness`] through [`drive_surface`]. Every snow receiver (kit, grass, water
//! ice) reads [`SurfaceWeather::snow`], never a source field, so falling snow adds to the season's
//! cover rather than replacing it, and a melt never takes the cover below the season's.
use bevy::prelude::*;

use crate::precip::Precipitation;

/// Snow and wetness on the world's surfaces, each 0..1. The default is bare and dry, the summer
/// look every capture and thumbnail was taken in.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfaceWeather {
    /// Rain wetness: eases toward the rain falling now and dries back after it.
    pub wetness: f32,
    /// Snow that fell, added to the season's: builds while it snows and melts once it stops.
    pub snow_accum: f32,
    /// The season's standing snow cover (`crate::season::season_snow`).
    pub season_snow: f32,
}

/// Wetness eases toward the rain falling now with this time constant (s of game time): about 90%
/// after a minute of steady rain (owner PQ12 O1).
pub const WET_TAU_SECS: f32 = 20.0;
/// And dries back to 0 with this one.
pub const DRY_TAU_SECS: f32 = 120.0;
/// Snowfall at intensity 1 lays a full cover in this long; intensity 0.5 in twice that.
pub const SNOW_FILL_SECS: f32 = 180.0;
/// Fallen snow melts with this time constant once it stops snowing; rain melts it faster
/// ([`RAIN_MELT`]). The melt never touches `season_snow`.
pub const MELT_TAU_SECS: f32 = 240.0;
/// Rain at intensity 1 melts fallen snow this many times faster again.
pub const RAIN_MELT: f32 = 2.0;
/// A level within this of where it is easing to is that value, so the surface comes to rest
/// exactly (dry is exactly 0, a melt ends exactly on the season's cover) and stops changing.
pub const REST: f32 = 1.0e-4;

impl SurfaceWeather {
    /// The snow lying on the surface: the season's cover plus what fell, clamped to 0..1. A
    /// non-finite sum reads as bare.
    pub fn snow(&self) -> f32 {
        let s = self.season_snow + self.snow_accum;
        if s.is_nan() { 0.0 } else { s.clamp(0.0, 1.0) }
    }

    /// No rain wetness and no fallen snow (the season's cover may still lie).
    pub fn is_dry_and_bare(&self) -> bool {
        self.wetness == 0.0 && self.snow_accum == 0.0
    }

    /// The surface after `dt` s of game time under `p`. A zero, negative or non-finite `dt` is a
    /// no-op, and so is a clear sky over a dry, bare surface: `self` comes back unchanged, bit for
    /// bit. Leaves `season_snow` alone.
    pub fn step(self, p: &Precipitation, dt: f32) -> Self {
        if !dt.is_finite() || dt <= 0.0 || (p.is_clear() && self.is_dry_and_bare()) {
            return self;
        }
        let p = p.clamped();
        let rain = p.rain_now();
        let mut next = self;

        let tau = if rain > self.wetness {
            WET_TAU_SECS
        } else {
            DRY_TAU_SECS
        };
        next.wetness = ease(self.wetness.clamp(0.0, 1.0), rain, dt, tau);

        let accum = self.snow_accum.clamp(0.0, 1.0);
        next.snow_accum = if p.snow > 0.0 {
            // Fallen snow fills up to a full cover over the season's, and never past it; an
            // existing deeper layer (a winter that ended) is left to melt rather than cut.
            let room = (1.0 - self.season_snow.clamp(0.0, 1.0)).max(accum);
            (accum + dt * p.snow / SNOW_FILL_SECS).min(room)
        } else {
            ease(accum, 0.0, dt, MELT_TAU_SECS / (1.0 + RAIN_MELT * rain))
        };
        next
    }

    /// The surface word the receivers read: (snow lying, wetness, rain falling now, 0). Exactly
    /// `Vec4::ZERO` under a clear sky over a dry, bare surface outside winter.
    pub fn uniform(&self, p: &Precipitation) -> Vec4 {
        Vec4::new(self.snow(), self.wetness.clamp(0.0, 1.0), p.rain_now(), 0.0)
    }
}

/// `from` eased toward `to` over `dt` with time constant `tau`, landing on `to` within [`REST`].
fn ease(from: f32, to: f32, dt: f32, tau: f32) -> f32 {
    let next = from + (to - from) * (1.0 - (-dt / tau).exp());
    if (next - to).abs() < REST { to } else { next }
}

/// Integrates [`SurfaceWeather`] on game time (`Time`, virtual: a held capture holds it and
/// `--clock fixed` replays it). Runs with the advances, before the scripted commands, so a scripted
/// `wetness` or `snow_cover` is exactly the value asked for in its frame. Touches the resource only
/// when the step moved it, so a clear sky over a dry surface never marks it changed.
pub fn drive_surface(
    time: Res<Time>,
    precip: Res<Precipitation>,
    mut surface: ResMut<SurfaceWeather>,
) {
    let next = surface.step(&precip, time.delta_secs());
    surface.set_if_neq(next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snow_is_the_clamped_sum_of_season_and_fallen_snow() {
        assert_eq!(SurfaceWeather::default().snow(), 0.0);
        let s = |season_snow, snow_accum| SurfaceWeather {
            season_snow,
            snow_accum,
            ..default()
        };
        assert_eq!(s(0.5, 0.0).snow(), 0.5);
        assert_eq!(s(0.5, 0.25).snow(), 0.75);
        assert_eq!(s(0.75, 0.75).snow(), 1.0);
        assert_eq!(s(0.0, 0.375).snow(), 0.375, "fallen snow alone lies too");
        assert_eq!(s(-1.0, 0.0).snow(), 0.0);
        assert_eq!(s(f32::NAN, 0.2).snow(), 0.0);
        assert_eq!(
            SurfaceWeather {
                wetness: 1.0,
                ..default()
            }
            .snow(),
            0.0,
            "wetness is not snow"
        );
    }

    /// The thumbs run's `pin_clocks` keeps a nonzero delta: one 60 Hz frame.
    const THUMBS_DT: f32 = 1.0 / 60.0;

    #[test]
    fn clear_weather_never_touches_the_surface() {
        let clear = Precipitation::default();
        let mut s = SurfaceWeather::default();
        for _ in 0..10_000 {
            let next = s.step(&clear, THUMBS_DT);
            assert_eq!(next, s);
            s = next;
        }
        assert_eq!(s.uniform(&clear), Vec4::ZERO);
        let winter = SurfaceWeather {
            season_snow: 0.85,
            ..default()
        };
        assert_eq!(
            winter.step(&clear, THUMBS_DT),
            winter,
            "the season's cover stays"
        );

        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(THUMBS_DT),
            ))
            .init_resource::<Precipitation>()
            .init_resource::<SurfaceWeather>()
            .add_systems(Update, drive_surface);
        app.update();
        let tick = app.world().resource_ref::<SurfaceWeather>().last_changed();
        for _ in 0..120 {
            app.update();
        }
        assert_eq!(
            app.world().resource_ref::<SurfaceWeather>().last_changed(),
            tick,
            "the resource is never marked changed under a clear sky"
        );
        assert_eq!(*app.world().resource::<SurfaceWeather>(), default());
    }

    fn run(mut s: SurfaceWeather, p: &Precipitation, secs: f32, dt: f32) -> SurfaceWeather {
        for _ in 0..(secs / dt) as usize {
            s = s.step(p, dt);
        }
        s
    }

    #[test]
    fn snow_melts_back_to_the_season_floor_and_no_further() {
        let snowing = Precipitation {
            snow: 1.0,
            ..default()
        };
        let clear = Precipitation::default();
        for floor in [0.6, 0.0] {
            let start = SurfaceWeather {
                season_snow: floor,
                ..default()
            };
            let full = run(start, &snowing, SNOW_FILL_SECS * 1.5, 0.1);
            assert_eq!(
                full.snow(),
                1.0,
                "floor {floor}: snowfall reaches a full cover"
            );
            assert!(
                full.snow_accum <= 1.0 - floor + 1e-6,
                "floor {floor}: {}",
                full.snow_accum
            );
            let melted = run(full, &clear, MELT_TAU_SECS * 20.0, 0.1);
            assert_eq!(melted.snow(), floor, "the melt ends on the season's cover");
            assert_eq!(melted.snow_accum, 0.0);
            assert_eq!(
                melted.season_snow, floor,
                "the melt never touches season_snow"
            );
            assert_eq!(melted.step(&clear, 0.1), melted, "and comes to rest");
        }
        let raining = Precipitation {
            rain: 1.0,
            ..default()
        };
        let lying = SurfaceWeather {
            snow_accum: 0.8,
            ..default()
        };
        let dry_melt = run(lying, &clear, 60.0, 0.1).snow_accum;
        let wet_melt = run(lying, &raining, 60.0, 0.1).snow_accum;
        assert!(
            wet_melt < dry_melt,
            "rain melts snow faster: {wet_melt} vs {dry_melt}"
        );
    }

    #[test]
    fn wetness_rises_with_rain_and_dries_on_game_time_only() {
        let rain = Precipitation {
            rain: 0.6,
            ..default()
        };
        let mut s = SurfaceWeather::default();
        let mut last = 0.0;
        for _ in 0..(600.0 / 0.1) as usize {
            s = s.step(&rain, 0.1);
            assert!(s.wetness >= last && s.wetness <= 0.6, "{}", s.wetness);
            last = s.wetness;
        }
        assert_eq!(s.wetness, 0.6, "settles exactly on the rain falling now");
        let one_minute = run(SurfaceWeather::default(), &rain, 60.0, 1.0 / 60.0);
        assert!(
            one_minute.wetness >= 0.85 * 0.6,
            "about 90% after a minute (PQ12): {}",
            one_minute.wetness
        );
        let clear = Precipitation::default();
        for _ in 0..(DRY_TAU_SECS * 20.0 / 0.1) as usize {
            s = s.step(&clear, 0.1);
            assert!(s.wetness <= last, "{}", s.wetness);
            last = s.wetness;
        }
        assert_eq!(s.wetness, 0.0, "dries exactly");
        assert!(s.is_dry_and_bare());
        let wet = SurfaceWeather {
            wetness: 0.4,
            ..default()
        };
        for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(wet.step(&rain, dt), wet, "dt {dt} is a no-op");
            assert_eq!(wet.step(&clear, dt), wet, "dt {dt} is a no-op");
        }
        let storm = Precipitation {
            storm: 1.0,
            ..default()
        };
        assert!(
            SurfaceWeather::default().step(&storm, 1.0).wetness > 0.0,
            "a storm rains"
        );
    }

    #[test]
    fn the_uniform_is_snow_wetness_and_the_rain_now() {
        let p = Precipitation {
            rain: 0.3,
            storm: 0.5,
            ..default()
        };
        let s = SurfaceWeather {
            wetness: 0.25,
            snow_accum: 0.125,
            season_snow: 0.5,
        };
        assert_eq!(s.uniform(&p), Vec4::new(0.625, 0.25, 0.5, 0.0));
        assert_eq!(
            SurfaceWeather::default().uniform(&Precipitation::default()),
            Vec4::ZERO
        );
    }
}
