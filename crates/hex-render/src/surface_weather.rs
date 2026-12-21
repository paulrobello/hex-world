//! The surface's weather state (P5): the one owner of the snow lying on the ground and of the
//! surfaces' wetness. The season writes only [`SurfaceWeather::season_snow`]; precipitation writes
//! [`SurfaceWeather::snow_accum`] and [`SurfaceWeather::wetness`]. Every snow receiver (kit, grass,
//! water ice) reads [`SurfaceWeather::snow`], never a source field, so falling snow adds to the
//! season's cover rather than replacing it.
use bevy::prelude::*;

/// Snow and wetness on the world's surfaces, each 0..1. The default is bare and dry, the summer
/// look every capture and thumbnail was taken in.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SurfaceWeather {
    /// Rain wetness. Precipitation's; 0 until it lands.
    pub wetness: f32,
    /// Snow that fell, added to the season's. Precipitation's; 0 until it lands.
    pub snow_accum: f32,
    /// The season's standing snow cover (`crate::season::season_snow`).
    pub season_snow: f32,
}

impl SurfaceWeather {
    /// The snow lying on the surface: the season's cover plus what fell, clamped to 0..1. A
    /// non-finite sum reads as bare.
    pub fn snow(&self) -> f32 {
        let s = self.season_snow + self.snow_accum;
        if s.is_nan() { 0.0 } else { s.clamp(0.0, 1.0) }
    }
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
}
