//! Shared weather field (P5): one stationary cloud plane and one density function.
//!
//! `weather.wesl` (`hex_render::weather`) is the GPU twin: same constants, same expressions. The
//! sky pass (`assets/shaders/sky.wesl`) builds its lobes on [`sky_cloud_shape`] of the same density
//! at [`project_to_cloud_plane`] of the view ray, a receiver shadows itself by [`receiver_shadow`]
//! along its ray to the light, and the key light's lux is scaled by the sample at the viewer, so
//! all three read one field. [`sky_cloud_shape`] and [`sky_cloud_fade`] are the CPU twins of the
//! sky-only WESL functions of those names, which live in sky_cloud.wesl with their constants.
//!
//! The field is texture-free: hash-lattice value noise sampled at `world_xz - cloud_offset_xz`.
//! The offset only moves through [`WeatherFrame::advance`], which the caller feeds game delta (so a
//! held capture holds the clouds), never the time-of-day slider or wall time. A default frame has
//! cover 0, which is exactly clear.
use bevy::prelude::*;

/// Height of the cloud plane above world y = 0 (m).
pub const CLOUD_PLANE_Y: f32 = 400.0;
const CLOUD_SCALE: f32 = 220.0;
const CLOUD_DETAIL_SCALE: f32 = 90.0;
const CLOUD_DETAIL_WEIGHT: f32 = 0.35;
const CLOUD_SOFT: f32 = 0.2;
/// The sky's cover remap exponent: the visible cloud thresholds the density at `cover^this`, so
/// mid cover leaves open sky between cloud forms where the ground field (which keeps the plain
/// cover) is already mostly shadowed. 1 would match the ground field. At cover .65 the sky's mean
/// opacity is 0.23 (1.75 gave 0.41, "too many clouds", owner 2026-12-11) and 68% of it is open.
const SKY_COVER_POWER: f32 = 2.2;
/// The sky's edge half-width in density units, tighter than `CLOUD_SOFT` so forms read as clouds
/// with soft edges rather than a veil.
const SKY_CLOUD_SOFT: f32 = 0.08;
/// Floor on a ray's elevation when it is projected, bounding the plane position to
/// `(CLOUD_PLANE_Y - origin.y) / MIN_RAY_Y` metres from the origin.
const MIN_RAY_Y: f32 = 0.05;
/// A receiver's shadow fades from none at `FADE_LO` light elevation (sine) to full at `FADE_HI`.
const FADE_LO: f32 = 0.05;
const FADE_HI: f32 = 0.25;
/// The visible cloud is fully shown from this view elevation (sine) up, and absent at and below
/// `MIN_RAY_Y`, where the projection clamps and every elevation of one azimuth lands on the same
/// plane point (vertical streaks).
const SKY_FADE_HI: f32 = 0.2;
/// The most of its direct light a ground receiver loses to its own cloud shadow. The sun leaks
/// through a cloud and the ambient carries the rest, so even solid cover leaves the ground
/// readable (measured: without the cap, cloudy noon ground sat at about half of clear).
pub const RECEIVER_MAX_DIM: f32 = 0.6;

/// Fixed `(plane position, offset, cover)` samples (m) for CPU/GPU parity evidence. The GPU
/// readback in the integration task must match `pinned_parity_samples`'s CPU values.
pub const PARITY_SAMPLES: [(Vec2, Vec2, f32); 6] = [
    (Vec2::new(-450.0, -300.0), Vec2::new(120.0, -75.0), 0.5),
    (Vec2::new(-337.5, -412.5), Vec2::new(120.0, -75.0), 0.5),
    (Vec2::new(0.0, -187.5), Vec2::new(120.0, -75.0), 0.5),
    (Vec2::new(187.5, 187.5), Vec2::new(120.0, -75.0), 0.3),
    (Vec2::new(300.0, -300.0), Vec2::new(120.0, -75.0), 0.3),
    (Vec2::new(150.0, 412.5), Vec2::new(120.0, -75.0), 0.8),
];

/// Cloud cover, drift and wind for the current frame. Only the cloud fields are defined: a
/// precipitation field waits for its first consumer.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Default)]
pub struct WeatherFrame {
    /// 0 is clear (exactly no opacity anywhere), 1 is solid cover.
    pub cloud_cover: f32,
    /// How far the cloud field has been carried from its origin (m, world xz).
    pub cloud_offset_xz: Vec2,
    /// The cloud advection velocity (m/s, world xz).
    pub wind_xz_mps: Vec2,
}

impl WeatherFrame {
    /// Carries the clouds downwind by `delta_seconds` of game time. A zero, negative or
    /// non-finite delta leaves the field where it was.
    pub fn advance(&mut self, delta_seconds: f32) {
        if delta_seconds.is_finite() && delta_seconds > 0.0 {
            self.cloud_offset_xz += self.wind_xz_mps * delta_seconds;
        }
    }
}

fn hash(x: u32) -> u32 {
    let mut h = x.wrapping_mul(747796405).wrapping_add(2891336453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277803737);
    (h >> 22) ^ h
}

pub(crate) fn lattice(x: i32, y: i32, seed: u32) -> f32 {
    let h = hash((x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ seed);
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

/// `wind.wesl` `value_noise`, bit for bit in its lattice.
pub fn noise(p: Vec2, seed: u32) -> f32 {
    let c = p.floor();
    let f = p - c;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, y) = (c.x as i32, c.y as i32);
    let a = lattice(x, y, seed);
    let b = lattice(x + 1, y, seed);
    let d = lattice(x, y + 1, seed);
    let e = lattice(x + 1, y + 1, seed);
    a.lerp(b, u.x).lerp(d.lerp(e, u.x), u.y)
}

fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Cloud density at plane position `world_xz` (m) for a field carried by `offset_xz` (m): 0 is
/// open sky and 1 is solid. `cover` is clamped to `0.0..=1.0`; 0 returns exactly 0 and 1 returns
/// 1 at every point. Opacity never falls as cover rises.
pub fn cloud_opacity(world_xz: Vec2, offset_xz: Vec2, cover: f32) -> f32 {
    let c = cover.clamp(0.0, 1.0);
    if c.is_nan() || c <= 0.0 {
        return 0.0;
    }
    let n = cloud_density(world_xz, offset_xz);
    let t = (1.0 + CLOUD_SOFT).lerp(-CLOUD_SOFT, c);
    smoothstep(t - CLOUD_SOFT, t + CLOUD_SOFT, n)
}

/// The cloud the sky draws at plane position `world_xz`: the same drifting density as
/// [`cloud_opacity`], thresholded at `cover^SKY_COVER_POWER` with a `SKY_CLOUD_SOFT` edge.
/// Cover 0 returns exactly 0 and cover 1 returns 1 at every point, and opacity never falls as
/// cover rises. Only the sky uses it: ground receivers, the key light and the IBL keep
/// [`cloud_opacity`], so the shadow field is unchanged.
pub fn sky_cloud_shape(world_xz: Vec2, offset_xz: Vec2, cover: f32) -> f32 {
    let c = cover.clamp(0.0, 1.0);
    if c.is_nan() || c <= 0.0 {
        return 0.0;
    }
    let n = cloud_density(world_xz, offset_xz);
    let t = (1.0 + SKY_CLOUD_SOFT).lerp(-SKY_CLOUD_SOFT, c.powf(SKY_COVER_POWER));
    smoothstep(t - SKY_CLOUD_SOFT, t + SKY_CLOUD_SOFT, n)
}

/// The drifting noise field both [`cloud_opacity`] and [`sky_cloud_shape`] threshold, in `0.0..=1.0`.
fn cloud_density(world_xz: Vec2, offset_xz: Vec2) -> f32 {
    let p = world_xz - offset_xz;
    (noise(p / CLOUD_SCALE, 0x2f6b) + CLOUD_DETAIL_WEIGHT * noise(p / CLOUD_DETAIL_SCALE, 0x4d1f))
        / (1.0 + CLOUD_DETAIL_WEIGHT)
}

/// Where a ray from `origin` along `dir` (any length) crosses the cloud plane, as world xz. The
/// ray's elevation is floored at `MIN_RAY_Y`, so a grazing or downward ray lands at a finite
/// point. A zero or non-finite `dir` returns the origin's xz. The sky pass and every receiver use
/// this one convention.
pub fn project_to_cloud_plane(origin: Vec3, dir: Vec3) -> Vec2 {
    let d = dir.normalize_or_zero();
    if d == Vec3::ZERO {
        return origin.xz();
    }
    let rise = (CLOUD_PLANE_Y - origin.y).max(0.0);
    origin.xz() + d.xz() * (rise / d.y.max(MIN_RAY_Y))
}

/// The factor the sky's visible cloud is multiplied by along a view ray of elevation `dir_y` (sine):
/// 0 at and below `MIN_RAY_Y`, easing to 1 at `SKY_FADE_HI`. Only the sky uses it: a receiver's
/// projection is untouched.
pub fn sky_cloud_fade(dir_y: f32) -> f32 {
    smoothstep(MIN_RAY_Y, SKY_FADE_HI, dir_y)
}

/// How much of the light a cloud blocks at `world_pos`: 0 is none and 1 is all. `light_dir`
/// points toward the light (any length). The cloud sampled is the one on the ray to the light, and
/// the shadow fades to 0 as the light reaches the horizon, where that ray is too long to say
/// anything about the receiver. Non-finite or degenerate input returns 0.
pub fn receiver_shadow(world_pos: Vec3, light_dir: Vec3, frame: &WeatherFrame) -> f32 {
    let d = light_dir.normalize_or_zero();
    if d == Vec3::ZERO {
        return 0.0;
    }
    let fade = smoothstep(FADE_LO, FADE_HI, d.y);
    if fade <= 0.0 {
        return 0.0;
    }
    let plane = project_to_cloud_plane(world_pos, d);
    fade * cloud_opacity(plane, frame.cloud_offset_xz, frame.cloud_cover)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> impl Iterator<Item = Vec2> {
        (-20..20).flat_map(|x| (-20..20).map(move |z| Vec2::new(x as f32, z as f32) * 97.0))
    }

    fn windy(cover: f32) -> WeatherFrame {
        WeatherFrame {
            cloud_cover: cover,
            cloud_offset_xz: Vec2::new(31.0, -17.0),
            wind_xz_mps: Vec2::new(4.0, 3.0),
        }
    }

    #[test]
    fn clear_weather_has_no_cloud_opacity() {
        let clear = WeatherFrame::default();
        assert_eq!(clear.cloud_cover, 0.0);
        let sun = Vec3::new(0.3, 0.8, 0.5).normalize();
        for offset in [Vec2::ZERO, Vec2::new(123.0, -456.0), Vec2::splat(1.0e5)] {
            for p in grid() {
                assert_eq!(cloud_opacity(p, offset, 0.0), 0.0, "{p} at {offset}");
            }
        }
        for p in grid() {
            assert_eq!(
                receiver_shadow(p.extend(2.0).xzy(), sun, &clear),
                0.0,
                "{p}"
            );
        }
        // Positive control: the field is not simply zero. Full cover occludes everywhere and
        // opacity never falls as cover rises.
        let off = Vec2::new(31.0, -17.0);
        for p in grid() {
            assert!(cloud_opacity(p, off, 1.0) > 0.99, "{p}");
            let mut last = 0.0;
            for c in [0.0, 0.25, 0.5, 0.75, 1.0] {
                let o = cloud_opacity(p, off, c);
                assert!((0.0..=1.0).contains(&o) && o >= last, "{p} cover {c}: {o}");
                last = o;
            }
        }
        assert!(
            grid().any(|p| {
                let o = cloud_opacity(p, off, 0.5);
                o > 0.05 && o < 0.95
            }),
            "half cover has soft edges"
        );
    }

    /// Sky coverage over a regular 6 km square around the origin: the ground field at cover .65
    /// is 85% mean opacity and 1.6% clear (a solid sheet when looked at), the sky's shape is not.
    /// The thresholds here were retuned with `SKY_COVER_POWER` 1.75 to 2.2 (owner 2026-12-11).
    #[test]
    fn the_sky_shape_leaves_clear_sky_between_clouds_at_mid_cover() {
        let off = Vec2::new(31.0, -17.0);
        let (mut n, mut clear, mut thick, mut soft, mut sum) = (0u32, 0u32, 0u32, 0u32, 0.0f32);
        for i in 0..120 {
            for j in 0..120 {
                let p = Vec2::new(i as f32 - 60.0, j as f32 - 60.0) * 50.0;
                let o = sky_cloud_shape(p, off, 0.65);
                assert!((0.0..=1.0).contains(&o), "{p}: {o}");
                n += 1;
                sum += o;
                clear += (o < 0.1) as u32;
                thick += (o > 0.9) as u32;
                soft += (0.1..=0.9).contains(&o) as u32;
            }
        }
        let f = |k: u32| k as f32 / n as f32;
        assert!(f(clear) > 0.55, "open sky between clouds: {}", f(clear));
        assert!((0.08..0.3).contains(&f(thick)), "cloud forms: {}", f(thick));
        assert!(f(soft) > 0.1, "soft edges: {}", f(soft));
        assert!(sum / (n as f32) < 0.35, "mean opacity {}", sum / n as f32);
    }

    #[test]
    fn the_sky_shape_is_clear_at_zero_opaque_at_one_and_monotonic() {
        let off = Vec2::new(31.0, -17.0);
        for p in grid() {
            assert_eq!(sky_cloud_shape(p, off, 0.0), 0.0, "{p}");
            assert_eq!(sky_cloud_shape(p, off, -1.0), 0.0, "{p}");
            assert_eq!(sky_cloud_shape(p, off, f32::NAN), 0.0, "{p}");
            assert_eq!(sky_cloud_shape(p, off, 1.0), 1.0, "{p}");
            assert_eq!(sky_cloud_shape(p, off, 7.0), 1.0, "{p}");
            let mut last = 0.0;
            for k in 0..=20 {
                let o = sky_cloud_shape(p, off, k as f32 / 20.0);
                assert!((0.0..=1.0).contains(&o) && o >= last, "{p} step {k}: {o}");
                last = o;
            }
        }
        // The ground field is what it was: the remap is sky-only.
        let ground: f32 = grid().map(|p| cloud_opacity(p, off, 0.65)).sum::<f32>() / 1600.0;
        assert!(ground > 0.8, "ground field keeps its cover: {ground}");
    }

    #[test]
    fn mid_cover_sky_is_sparse_with_wide_open_sky() {
        let off = Vec2::new(31.0, -17.0);
        let (mut n, mut clear, mut sum) = (0u32, 0u32, 0.0f32);
        for i in 0..120 {
            for j in 0..120 {
                let p = Vec2::new(i as f32 - 60.0, j as f32 - 60.0) * 50.0;
                let o = sky_cloud_shape(p, off, 0.65);
                n += 1;
                sum += o;
                clear += (o < 0.1) as u32;
            }
        }
        let (mean, open) = (sum / n as f32, clear as f32 / n as f32);
        // Paul 2026-12-11: ".65 is too many clouds". Was 0.41 mean and 0.48 open sky.
        assert!(mean < 0.28, "mean sky opacity {mean}");
        assert!(open > 0.62, "open sky {open}");
        // Cover still builds to a distinct overcast: .8 is mostly cloud, 1 is solid.
        let at = |c: f32| {
            let mut s = 0.0;
            for i in 0..60 {
                for j in 0..60 {
                    s += sky_cloud_shape(
                        Vec2::new(i as f32 - 30.0, j as f32 - 30.0) * 100.0,
                        off,
                        c,
                    );
                }
            }
            s / 3600.0
        };
        assert!(at(0.8) > 0.6, "cover .8 reads as heavy cloud: {}", at(0.8));
        assert!(at(0.95) > 0.97, "cover .95 is overcast: {}", at(0.95));
        assert_eq!(at(1.0), 1.0);
    }

    #[test]
    fn cloud_phase_only_advances_with_game_delta() {
        let mut f = windy(0.5);
        let start = f.cloud_offset_xz;
        for _ in 0..10 {
            f.advance(0.0);
        }
        assert_eq!(f.cloud_offset_xz, start);
        for bad in [-1.0, f32::NAN, f32::INFINITY] {
            f.advance(bad);
            assert_eq!(f.cloud_offset_xz, start, "delta {bad}");
        }
        f.advance(2.0);
        assert_ne!(f.cloud_offset_xz, start);
        assert!((f.cloud_offset_xz - (start + f.wind_xz_mps * 2.0)).length() < 1e-4);
        // Still air never moves the field.
        let mut calm = WeatherFrame {
            wind_xz_mps: Vec2::ZERO,
            ..windy(0.5)
        };
        calm.advance(5.0);
        assert_eq!(calm.cloud_offset_xz, windy(0.5).cloud_offset_xz);
    }

    #[test]
    fn receiver_shadow_stays_finite_and_fades_at_horizon() {
        let frame = windy(0.5);
        let mut max_high = 0.0f32;
        for step in 0..=40 {
            let elevation = (step as f32 / 40.0) * std::f32::consts::FRAC_PI_2;
            let dir = Vec3::new(
                elevation.cos() * 0.6,
                elevation.sin(),
                elevation.cos() * 0.8,
            );
            for p in grid() {
                let s = receiver_shadow(p.extend(3.0).xzy(), dir, &frame);
                assert!(
                    s.is_finite() && (0.0..=1.0).contains(&s),
                    "{p} el {elevation}: {s}"
                );
                if step >= 20 {
                    max_high = max_high.max(s);
                }
            }
        }
        assert!(max_high > 0.3, "a high sun shadows somewhere: {max_high}");
        // At and below the horizon, and for degenerate directions, nothing is occluded.
        for dir in [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.6, -0.3, 0.8),
            Vec3::new(0.6, 0.01, 0.8).normalize(),
            Vec3::ZERO,
            Vec3::new(f32::NAN, 1.0, 0.0),
        ] {
            for p in grid() {
                assert_eq!(
                    receiver_shadow(p.extend(0.0).xzy(), dir, &frame),
                    0.0,
                    "{dir}"
                );
            }
        }
        // Projection stays bounded even at a grazing light.
        let far = project_to_cloud_plane(Vec3::ZERO, Vec3::new(1.0, 0.0001, 0.0));
        assert!(far.is_finite() && far.length() < 1.0e4, "{far}");
    }

    #[test]
    fn raised_receiver_projects_to_a_different_cloud_position() {
        let frame = windy(0.5);
        let dir = Vec3::new(0.5, 0.7, 0.2).normalize();
        let ground = Vec3::new(40.0, 0.0, -25.0);
        let raised = ground + Vec3::Y * 60.0;
        let a = project_to_cloud_plane(ground, dir);
        let b = project_to_cloud_plane(raised, dir);
        assert!((a - b).length() > 10.0, "{a} vs {b}");
        assert!(
            grid().any(|p| {
                let g = receiver_shadow(p.extend(0.0).xzy(), dir, &frame);
                let r = receiver_shadow(p.extend(60.0).xzy(), dir, &frame);
                (g - r).abs() > 0.05
            }),
            "height changes which cloud shadows a receiver"
        );
    }

    #[test]
    fn the_visible_cloud_fades_out_before_the_projection_clamps() {
        // Under MIN_RAY_Y every ray lands on one plane position per azimuth, so any opacity there
        // shows as vertical streaks. The sky's cloud has to be gone before that, then ramp in.
        assert_eq!(sky_cloud_fade(0.0), 0.0);
        assert_eq!(sky_cloud_fade(-0.5), 0.0);
        for step in 0..=100 {
            let dy = MIN_RAY_Y * step as f32 / 100.0;
            assert_eq!(sky_cloud_fade(dy), 0.0, "clamped band at {dy}");
        }
        let mut last = 0.0;
        for step in 0..=200 {
            let dy = step as f32 / 200.0;
            let f = sky_cloud_fade(dy);
            assert!((0.0..=1.0).contains(&f) && f >= last, "{dy}: {f}");
            last = f;
        }
        assert!(
            sky_cloud_fade(MIN_RAY_Y + 0.01) > 0.0,
            "ramps smoothly above the band"
        );
        assert!(sky_cloud_fade(MIN_RAY_Y + 0.01) < 0.2, "and starts gently");
        assert_eq!(sky_cloud_fade(0.5), 1.0, "overhead is untouched");
        assert_eq!(sky_cloud_fade(1.0), 1.0);
    }

    #[test]
    fn pinned_parity_samples() {
        let pinned = [
            0.592_259_9,
            0.324_046_3,
            0.422_697_78,
            0.281_799_02,
            0.572_988_1,
            0.897_089_7,
        ];
        for ((p, o, c), want) in PARITY_SAMPLES.into_iter().zip(pinned) {
            let got = cloud_opacity(p, o, c);
            assert!((got - want).abs() < 1e-5, "{p} {o} {c}: {got} vs {want}");
        }
    }

    #[test]
    fn the_wesl_mirror_validates_and_shares_every_constant() {
        use wgpu::naga;
        let src = include_str!("weather.wesl");
        let sky = include_str!("sky_cloud.wesl");
        let module = naga::front::wgsl::parse_str(src).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        for name in [
            "cloud_density",
            "cloud_opacity",
            "cloud_plane_xz",
            "receiver_shadow",
            "receiver_direct_scale",
        ] {
            assert!(
                module
                    .functions
                    .iter()
                    .any(|(_, f)| f.name.as_deref() == Some(name)),
                "{name} missing from weather.wesl"
            );
        }
        // The library holds the shared field only: the sky's lobes, shape and fade live in sky_cloud.wesl.
        for gone in ["SKY_", "sky_", "slab", "erosion"] {
            assert!(!src.contains(gone), "sky-only {gone} left in weather.wesl");
        }
        let wesl_const = |text: &str, name: &str| -> f32 {
            let line = text
                .lines()
                .find_map(|l| l.strip_prefix(&format!("const {name}: f32 = ")))
                .unwrap_or_else(|| panic!("const {name} missing"));
            line.trim_end_matches(';').parse().unwrap()
        };
        for (name, cpu) in [
            ("CLOUD_PLANE_Y", CLOUD_PLANE_Y),
            ("CLOUD_SCALE", CLOUD_SCALE),
            ("CLOUD_DETAIL_SCALE", CLOUD_DETAIL_SCALE),
            ("CLOUD_DETAIL_WEIGHT", CLOUD_DETAIL_WEIGHT),
            ("CLOUD_SOFT", CLOUD_SOFT),
            ("MIN_RAY_Y", MIN_RAY_Y),
            ("FADE_LO", FADE_LO),
            ("FADE_HI", FADE_HI),
            ("RECEIVER_MAX_DIM", RECEIVER_MAX_DIM),
        ] {
            assert_eq!(wesl_const(src, name), cpu, "{name}");
        }
        for (name, cpu) in [
            ("SKY_COVER_POWER", SKY_COVER_POWER),
            ("SKY_CLOUD_SOFT", SKY_CLOUD_SOFT),
            ("SKY_FADE_HI", SKY_FADE_HI),
        ] {
            assert_eq!(wesl_const(sky, name), cpu, "sky_cloud.wesl {name}");
        }
    }
}
