//! What the sky is doing now (P5 precipitation): rain, snow, weather fog and storm intensities,
//! each 0..1. Session state, never saved (owner PQ10 O1). Kept apart from the cloud snapshot
//! (`crate::weather::WeatherFrame`) and from what the ground remembers
//! (`crate::surface_weather::SurfaceWeather`). The default is clear: every intensity 0, and
//! nothing that reads this resource draws or writes anything for it.
use bevy::prelude::*;

/// The precipitation intensities. A storm implies rain at `max(rain, storm)` ([`Self::rain_now`]).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Precipitation {
    pub rain: f32,
    pub snow: f32,
    pub fog: f32,
    pub storm: f32,
    /// Lightning pulses in a storm (owner PQ6 O2: on by default, always off under reduced motion).
    /// Not an intensity: [`Self::is_clear`] ignores it.
    pub lightning: bool,
}

impl Default for Precipitation {
    fn default() -> Self {
        Self {
            rain: 0.0,
            snow: 0.0,
            fog: 0.0,
            storm: 0.0,
            lightning: true,
        }
    }
}

/// The least cloud cover a full storm sets ([`storm_cover`]).
pub const STORM_MIN_COVER: f32 = 0.85;
/// The least cloud cover full rain or snow sets: falling rain under a cloudless sky reads wrong.
pub const PRECIP_MIN_COVER: f32 = 0.6;

impl Precipitation {
    /// Every intensity exactly 0.
    pub fn is_clear(&self) -> bool {
        self.rain == 0.0 && self.snow == 0.0 && self.fog == 0.0 && self.storm == 0.0
    }

    /// Each intensity clamped into 0..=1; a NaN reads as 0.
    pub fn clamped(self) -> Self {
        let c = |v: f32| if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) };
        Self {
            rain: c(self.rain),
            snow: c(self.snow),
            fog: c(self.fog),
            storm: c(self.storm),
            lightning: self.lightning,
        }
    }

    /// The rain falling now: a storm rains at least its own intensity.
    pub fn rain_now(&self) -> f32 {
        let p = self.clamped();
        p.rain.max(p.storm)
    }
}

/// The cloud cover under `p`: at least [`STORM_MIN_COVER`] × storm and [`PRECIP_MIN_COVER`] ×
/// max(rain, snow), and never below `cover`. Applied wherever intensities are set (the command
/// and the start flags), so the key light dims and the wind strengthens through the existing
/// cloud path.
pub fn storm_cover(cover: f32, p: &Precipitation) -> f32 {
    let p = p.clamped();
    let cover = if cover.is_nan() { 0.0 } else { cover };
    cover
        .max(STORM_MIN_COVER * p.storm)
        .max(PRECIP_MIN_COVER * p.rain.max(p.snow))
}

/// The cloud cover precipitation raised the sky from ([`precip_cover`]): `Some` while rain, snow,
/// fog or a storm holds the cover at [`storm_cover`], so clearing the weather puts the sky back
/// as it was rather than leaving it overcast. `None` under a clear sky.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct BaseCover(pub Option<f32>);

/// The cloud cover and its remembered base after precipitation becomes `p`. `cover` is the cover
/// now and `base` the cover before precipitation raised it. `explicit` is a cover the same command
/// set, which becomes the new base. While `p` is not clear the cover is [`storm_cover`] of the
/// base, so lighter rain lowers a raised sky again; once `p` is clear the base comes back and is
/// forgotten.
pub fn precip_cover(
    cover: f32,
    base: Option<f32>,
    explicit: Option<f32>,
    p: &Precipitation,
) -> (f32, Option<f32>) {
    let from = explicit.or(base).unwrap_or(cover);
    if p.clamped().is_clear() {
        (from, None)
    } else {
        (storm_cover(from, p), Some(from))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Owner follow-up (PQ-B): the HUD's dials back to 0 put the sky back as it was.
    #[test]
    fn clearing_the_weather_restores_the_cover_it_raised() {
        let rain = Precipitation {
            rain: 1.0,
            ..default()
        };
        let storm = Precipitation {
            storm: 1.0,
            ..default()
        };
        let clear = Precipitation::default();
        // A clear sky at 0.2 rains: raised to 0.6, 0.2 remembered.
        let (c, b) = precip_cover(0.2, None, None, &rain);
        assert_eq!((c, b), (PRECIP_MIN_COVER, Some(0.2)));
        // A storm on top raises it further from the same base, not from the raised cover.
        let (c, b) = precip_cover(c, b, None, &storm);
        assert_eq!((c, b), (STORM_MIN_COVER, Some(0.2)));
        // Lighter rain lowers the raised sky again.
        let light = Precipitation {
            rain: 0.5,
            ..default()
        };
        let (c, b) = precip_cover(c, b, None, &light);
        assert_eq!((c, b), (0.3, Some(0.2)));
        // Every dial at 0: the remembered cover comes back and is forgotten.
        assert_eq!(precip_cover(c, b, None, &clear), (0.2, None));
        // A cover set in the same command is the new base.
        assert_eq!(
            precip_cover(0.6, Some(0.2), Some(0.9), &rain),
            (0.9, Some(0.9))
        );
        assert_eq!(precip_cover(0.6, Some(0.2), Some(0.1), &clear), (0.1, None));
        // Clear stays clear: no base, the cover untouched.
        assert_eq!(precip_cover(0.4, None, None, &clear), (0.4, None));
    }

    #[test]
    fn the_default_is_clear_with_lightning_allowed() {
        let p = Precipitation::default();
        assert!(p.is_clear());
        assert!(p.lightning, "owner PQ6 O2: on by default in storms");
        assert_eq!(p.rain_now(), 0.0);
        let no_lightning = Precipitation {
            lightning: false,
            ..default()
        };
        assert!(no_lightning.is_clear(), "lightning is not an intensity");
        for p in [
            Precipitation {
                rain: 0.1,
                ..default()
            },
            Precipitation {
                snow: 0.1,
                ..default()
            },
            Precipitation {
                fog: 0.1,
                ..default()
            },
            Precipitation {
                storm: 0.1,
                ..default()
            },
        ] {
            assert!(!p.is_clear(), "{p:?}");
        }
    }

    #[test]
    fn clamped_keeps_every_intensity_in_range() {
        let p = Precipitation {
            rain: 2.0,
            snow: -1.0,
            fog: f32::NAN,
            storm: f32::INFINITY,
            lightning: false,
        }
        .clamped();
        assert_eq!((p.rain, p.snow, p.fog, p.storm), (1.0, 0.0, 0.0, 1.0));
        assert!(!p.lightning);
    }

    #[test]
    fn storm_raises_cover_and_implies_rain() {
        let storm = Precipitation {
            storm: 1.0,
            ..default()
        };
        assert_eq!(storm.rain_now(), 1.0);
        assert_eq!(storm_cover(0.0, &storm), STORM_MIN_COVER);
        let half = Precipitation {
            rain: 0.7,
            storm: 0.5,
            ..default()
        };
        assert_eq!(half.rain_now(), 0.7, "the stronger of rain and storm");
        assert_eq!(storm_cover(0.95, &storm), 0.95, "a higher cover holds");
    }

    #[test]
    fn precipitation_raises_a_minimum_cover() {
        let rain = Precipitation {
            rain: 1.0,
            ..default()
        };
        assert_eq!(storm_cover(0.0, &rain), PRECIP_MIN_COVER);
        let snow = Precipitation {
            snow: 0.5,
            ..default()
        };
        assert_eq!(storm_cover(0.0, &snow), PRECIP_MIN_COVER * 0.5);
        assert_eq!(storm_cover(0.9, &rain), 0.9, "a higher cover is left alone");
        let fog = Precipitation {
            fog: 1.0,
            ..default()
        };
        assert_eq!(storm_cover(0.2, &fog), 0.2, "fog alone raises no cover");
        assert_eq!(storm_cover(0.3, &Precipitation::default()), 0.3);
        assert_eq!(storm_cover(f32::NAN, &rain), PRECIP_MIN_COVER);
    }
}
