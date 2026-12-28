//! The season and the weather drive the shared wind field (P5, `wind.wesl`).
//!
//! [`Season`] and the cloud cover ([`WeatherFrame::cloud_cover`]) pick a [`WindTarget`]: how far the
//! prevailing direction turns, the pace the gusts and patches travel at (the gust frequency), and
//! strength and gust multipliers. [`drive_wind`] eases the live [`WindState`] toward it on the game
//! clock (`Time`, virtual time: a held capture holds it, a fixed clock steps it 1/60 s a frame, and
//! nothing reads wall time) and publishes [`WindUniform`], which the grass (`GrassParams`), the kit
//! vertex stages (binding 104, `KIT_WIND`) and the kit wind compute pass read.
//!
//! The field scrolls by `drift = base + velocity * t`. When the pace or direction changes, `base` is
//! re-anchored in that frame so the drift at `t` is unchanged: a blend never slides the bands already
//! on the ground. Summer under a clear sky is exactly the fixed field `wind.wesl` drew before P5
//! (direction and velocity (0.8, 0.6), base 0, multipliers 1), so default captures and the reference
//! thumbnails do not move.
use bevy::{prelude::*, render::storage::ShaderBuffer};

use crate::weather::WeatherFrame;

/// The kit materials' wind buffer (binding 104, vertex stage): one [`WindUniform`], rewritten in
/// place when it changes, so no kit bind group is rebuilt.
pub const KIT_WIND: Handle<ShaderBuffer> =
    bevy::asset::uuid_handle!("8d1d6f43-6a8e-4b6f-9f61-2d0b7e1c5a39");

/// The prevailing direction (unit, world xz) the season and weather turn.
pub const PREVAILING: Vec2 = Vec2::new(0.8, 0.6);
/// `wind.wesl`'s still-air floor, gust and patch amplitudes, mirrored for the peak cap.
const BASE: f32 = 0.12;
const GUST_AMP: f32 = 0.55;
const PATCH_AMP: f32 = 0.14;
/// The strongest push any (season, cover) may reach, as a multiple of summer's clear-sky peak.
/// Foliage lean grows with the push unclamped, so a stronger target has its strength scaled down.
pub const PEAK_MAX: f32 = 1.5;
/// Time constant (s of game time) of the ease toward a new target: about 95% of the change lands
/// within three of these.
pub const BLEND_SECS: f32 = 6.0;
/// A blended value this close to its target snaps onto it, so the blend ends and the uniform stops
/// changing.
const SNAP: f32 = 1.0e-4;

/// The season the wind follows. Session state: set by `--season`, `?season=` or the `set_season`
/// command, not saved with the world (like the weather). Summer is the default, the look every
/// existing capture and thumbnail was taken in.
#[derive(
    Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Season {
    Spring,
    #[default]
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Season; 4] = [
        Season::Spring,
        Season::Summer,
        Season::Autumn,
        Season::Winter,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Season::Spring => "spring",
            Season::Summer => "summer",
            Season::Autumn => "autumn",
            Season::Winter => "winter",
        }
    }

    /// The season after this one.
    pub fn next(self) -> Season {
        match self {
            Season::Spring => Season::Summer,
            Season::Summer => Season::Autumn,
            Season::Autumn => Season::Winter,
            Season::Winter => Season::Spring,
        }
    }

    pub fn parse(s: &str) -> Option<Season> {
        Season::ALL.into_iter().find(|v| v.name() == s)
    }

    /// The season's clear-sky wind: summer is the pre-P5 field, spring a little livelier and backed
    /// toward the north-east, autumn gustier and veered, winter the strongest and fastest steady wind.
    fn clear(self) -> WindTarget {
        let (turn, pace, strength, gust) = match self {
            Season::Spring => (0.25, 1.1, 1.05, 1.1),
            Season::Summer => return WindTarget::CALM,
            Season::Autumn => (-0.3, 1.2, 1.1, 1.2),
            Season::Winter => (-0.6, 1.25, 1.15, 1.05),
        };
        WindTarget {
            turn,
            pace,
            strength,
            gust,
        }
    }
}

/// What the season and weather ask of the wind field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindTarget {
    /// Turn of the prevailing direction (rad, counter-clockwise from [`PREVAILING`] in xz).
    pub turn: f32,
    /// Multiplier on how fast every layer scrolls downwind: the gust frequency.
    pub pace: f32,
    /// Multiplier on the whole push.
    pub strength: f32,
    /// Multiplier on the gust layer's amplitude.
    pub gust: f32,
}

impl WindTarget {
    /// Summer under a clear sky: the fixed field.
    pub const CALM: WindTarget = WindTarget {
        turn: 0.0,
        pace: 1.0,
        strength: 1.0,
        gust: 1.0,
    };

    /// The prevailing direction (unit, world xz). Exactly [`PREVAILING`] at no turn.
    pub fn direction(self) -> Vec2 {
        if self.turn == 0.0 {
            return PREVAILING;
        }
        Vec2::from_angle(self.turn).rotate(PREVAILING)
    }

    /// The drift velocity every layer scrolls by (m/s per unit of layer speed).
    pub fn velocity(self) -> Vec2 {
        self.direction() * self.pace
    }

    /// The strongest push this target gives, as a multiple of [`WindTarget::CALM`]'s.
    pub fn peak(self) -> f32 {
        (BASE + GUST_AMP * self.gust + PATCH_AMP) * self.strength / (BASE + GUST_AMP + PATCH_AMP)
    }

    fn fields(self) -> [f32; 4] {
        [self.turn, self.pace, self.strength, self.gust]
    }

    fn from_fields([turn, pace, strength, gust]: [f32; 4]) -> Self {
        Self {
            turn,
            pace,
            strength,
            gust,
        }
    }
}

/// The wind for `season` under cloud `cover` (0 clear to 1 overcast; clamped, a non-number is
/// clear). Cloud adds pace, strength and gusts and backs the wind a little; the result never peaks
/// above [`PEAK_MAX`].
pub fn wind_target(season: Season, cover: f32) -> WindTarget {
    let c = if cover.is_nan() {
        0.0
    } else {
        cover.clamp(0.0, 1.0)
    };
    let s = season.clear();
    if c == 0.0 {
        return s;
    }
    let mut t = WindTarget {
        turn: s.turn + 0.15 * c,
        pace: s.pace * (1.0 + 0.25 * c),
        strength: s.strength * (1.0 + 0.1 * c),
        gust: s.gust * (1.0 + 0.15 * c),
    };
    let peak = t.peak();
    if peak > PEAK_MAX {
        t.strength *= PEAK_MAX / peak;
    }
    t
}

/// `now` eased toward `target` by `dt` seconds of game time, with the time constant
/// [`BLEND_SECS`]. A zero, negative or non-finite `dt` returns `now`; a value within the snap
/// distance of its target lands on it exactly.
pub fn blend(now: WindTarget, target: WindTarget, dt: f32) -> WindTarget {
    if !(dt.is_finite() && dt > 0.0) || now == target {
        return now;
    }
    let k = 1.0 - (-dt / BLEND_SECS).exp();
    let (a, b) = (now.fields(), target.fields());
    WindTarget::from_fields(std::array::from_fn(|i| {
        let v = a[i] + (b[i] - a[i]) * k;
        if (b[i] - v).abs() < SNAP { b[i] } else { v }
    }))
}

/// The drift base that keeps `base + velocity * t` where it was at time `t` when the velocity
/// changes from `from` to `to`.
pub fn reanchor(base: Vec2, from: Vec2, to: Vec2, t: f32) -> Vec2 {
    if from == to || !t.is_finite() {
        return base;
    }
    base + (from - to) * t
}

/// The live wind: the blended target and the drift base. `started` is false until the first frame,
/// which takes the target at once (a `--season` or `--clouds` run starts in its wind, not blending
/// from summer).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WindState {
    pub now: WindTarget,
    pub base: Vec2,
    pub started: bool,
}

impl Default for WindState {
    fn default() -> Self {
        Self {
            now: WindTarget::CALM,
            base: Vec2::ZERO,
            started: false,
        }
    }
}

/// What every wind consumer reads: `a` is (direction xy, drift base xy), `b` is (velocity xy,
/// strength, gust), `wind.wesl` `WindParams`.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct WindUniform {
    pub a: Vec4,
    pub b: Vec4,
}

impl Default for WindUniform {
    fn default() -> Self {
        WindUniform::of(WindTarget::CALM, Vec2::ZERO)
    }
}

impl WindUniform {
    pub fn of(w: WindTarget, base: Vec2) -> Self {
        let (d, v) = (w.direction(), w.velocity());
        Self {
            a: Vec4::new(d.x, d.y, base.x, base.y),
            b: Vec4::new(v.x, v.y, w.strength, w.gust),
        }
    }

    fn buffer(self) -> ShaderBuffer {
        ShaderBuffer::new(vec![self.a.to_array(), self.b.to_array()], default())
    }
}

/// One frame of [`drive_wind`], free of the ECS: the next state for `season`, `cover`, the frame's
/// game delta `dt` and its wind clock `t` (the `globals.time` the shaders read this frame).
pub fn next_state(state: WindState, season: Season, cover: f32, dt: f32, t: f32) -> WindState {
    let target = wind_target(season, cover);
    if !state.started {
        return WindState {
            now: target,
            base: Vec2::ZERO,
            started: true,
        };
    }
    let now = blend(state.now, target, dt);
    WindState {
        now,
        base: reanchor(state.base, state.now.velocity(), now.velocity(), t),
        started: true,
    }
}

/// Eases the wind toward the season's and weather's target and publishes the uniform. Runs after
/// the frame's commands (`hooks::apply_time_of_day`), so a `set_season` or `set_weather` is seen in
/// the frame it runs.
pub fn drive_wind(
    time: Res<Time>,
    season: Res<Season>,
    weather: Res<WeatherFrame>,
    mut state: ResMut<WindState>,
    mut out: ResMut<WindUniform>,
) {
    let next = next_state(
        *state,
        *season,
        weather.cloud_cover,
        time.delta_secs(),
        time.elapsed_secs_wrapped(),
    );
    state.set_if_neq(next);
    out.set_if_neq(WindUniform::of(next.now, next.base));
}

/// Rewrites the kit wind buffer when the uniform changed.
pub fn apply_kit_wind(wind: Res<WindUniform>, mut buffers: ResMut<Assets<ShaderBuffer>>) {
    if wind.is_changed() {
        buffers
            .insert(KIT_WIND.id(), wind.buffer())
            .expect("fixed UUID");
    }
}

pub struct WindPlugin;

impl Plugin for WindPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Assets<ShaderBuffer>>()
            .init_resource::<Season>()
            .init_resource::<WindState>()
            .init_resource::<WindUniform>()
            .add_systems(
                Update,
                (drive_wind, apply_kit_wind)
                    .chain()
                    .after(crate::hooks::apply_time_of_day),
            );
        // Present before the first frame: a kit material whose buffer is missing never prepares.
        app.world_mut()
            .resource_mut::<Assets<ShaderBuffer>>()
            .insert(KIT_WIND.id(), WindUniform::default().buffer())
            .expect("fixed UUID");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const COVERS: [f32; 6] = [0.0, 0.2, 0.5, 0.65, 0.8, 1.0];

    #[test]
    fn summer_under_a_clear_sky_is_exactly_the_fixed_field() {
        let t = wind_target(Season::Summer, 0.0);
        assert_eq!(t, WindTarget::CALM);
        assert_eq!(t.direction(), Vec2::new(0.8, 0.6));
        assert_eq!(t.velocity(), Vec2::new(0.8, 0.6));
        let u = WindUniform::default();
        assert_eq!(u.a, Vec4::new(0.8, 0.6, 0.0, 0.0));
        assert_eq!(u.b, Vec4::new(0.8, 0.6, 1.0, 1.0));
        // The default run starts there and never leaves, whatever the frame's delta.
        let mut s = WindState::default();
        for frame in 0..600 {
            s = next_state(
                s,
                Season::Summer,
                0.0,
                1.0 / 60.0,
                10.0 + frame as f32 / 60.0,
            );
            assert_eq!(WindUniform::of(s.now, s.base), u, "frame {frame}");
        }
        assert_eq!(wind_target(Season::Summer, f32::NAN), WindTarget::CALM);
        assert_eq!(wind_target(Season::Summer, -1.0), WindTarget::CALM);
    }

    #[test]
    fn every_season_and_cover_gives_a_bounded_distinct_wind() {
        for season in Season::ALL {
            let mut last_peak = 0.0;
            for c in COVERS {
                let t = wind_target(season, c);
                for v in t.fields() {
                    assert!(v.is_finite(), "{season:?} {c}: {t:?}");
                }
                assert!(t.pace >= 1.0 && t.pace < 1.7, "{season:?} {c}: {t:?}");
                assert!(t.strength > 0.9 && t.gust >= 1.0, "{season:?} {c}: {t:?}");
                assert!(t.turn.abs() < 1.0, "{season:?} {c}: {t:?}");
                assert!(t.peak() <= PEAK_MAX + 1e-5, "{season:?} {c}: {}", t.peak());
                assert!((t.direction().length() - 1.0).abs() < 1e-5);
                assert!(t.peak() >= last_peak - 1e-6, "cloud never calms the wind");
                last_peak = t.peak();
            }
            // Cloud makes every season windier and faster.
            let (clear, overcast) = (wind_target(season, 0.0), wind_target(season, 1.0));
            assert!(overcast.peak() > clear.peak() && overcast.pace > clear.pace);
        }
        // Each season differs from summer in strength, gust frequency and direction.
        let summer = wind_target(Season::Summer, 0.0);
        for season in [Season::Spring, Season::Autumn, Season::Winter] {
            let t = wind_target(season, 0.0);
            assert!(t.peak() > summer.peak(), "{season:?}");
            assert!(t.pace > summer.pace, "{season:?}");
            assert!(t.turn != 0.0, "{season:?}");
        }
    }

    #[test]
    fn the_blend_moves_smoothly_on_game_time_and_lands_exactly() {
        let from = wind_target(Season::Summer, 0.0);
        let to = wind_target(Season::Winter, 0.8);
        // No game time, no motion: a held capture holds the wind.
        for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert_eq!(blend(from, to, dt), from, "dt {dt}");
        }
        let dt = 1.0 / 60.0;
        let mut now = from;
        let mut frames = 0;
        while now != to {
            let next = blend(now, to, dt);
            for i in 0..4 {
                let (a, b, goal, start) = (
                    now.fields()[i],
                    next.fields()[i],
                    to.fields()[i],
                    from.fields()[i],
                );
                // Monotonic toward the target, and no frame moves more than dt / BLEND_SECS of the
                // whole change (1/360 at 60 fps): no visible step.
                assert!((goal - b).abs() <= (goal - a).abs() + 1e-7, "field {i}");
                assert!(
                    (b - a).abs() <= (goal - start).abs() * dt / BLEND_SECS + 1e-4,
                    "field {i}: {a} -> {b}"
                );
            }
            now = next;
            frames += 1;
            assert!(frames < 60 * 120, "the blend ends");
        }
        let secs = frames as f32 * dt;
        assert!(secs > 2.0 * BLEND_SECS, "a gentle change: {secs} s");
        // Within three time constants most of the change has landed.
        let mut early = from;
        for _ in 0..(3.0 * BLEND_SECS / dt) as usize {
            early = blend(early, to, dt);
        }
        assert!((to.pace - early.pace).abs() < 0.06 * (to.pace - from.pace).abs());
    }

    /// The `v * t` trap: with `t` in the thousands of seconds, scaling a velocity multiplied by
    /// absolute time would throw the gust bands hundreds of metres. The anchored drift moves only by
    /// the frame's own step at every switch and through the whole blend.
    #[test]
    fn the_drift_is_continuous_through_a_switch_and_the_blend() {
        let drift = |s: &WindState, t: f32| s.base + s.now.velocity() * t;
        let dt = 1.0 / 60.0;
        let mut s = next_state(WindState::default(), Season::Summer, 0.0, dt, 1800.0);
        let mut t = 1800.0;
        let mut seasons = [
            Season::Winter,
            Season::Spring,
            Season::Autumn,
            Season::Summer,
        ]
        .into_iter()
        .cycle();
        let mut season = Season::Summer;
        for frame in 0..60 * 60 {
            if frame % 600 == 0 {
                season = seasons.next().unwrap();
            }
            let cover = if frame % 900 < 450 { 0.0 } else { 0.9 };
            let before = drift(&s, t);
            t += dt;
            let next = next_state(s, season, cover, dt, t);
            // At this frame's clock the new drift continues the old one by its own velocity.
            let step = drift(&next, t) - before;
            let expected = s.now.velocity() * dt;
            assert!(
                (step - expected).length() < 2e-3,
                "frame {frame}: step {step} vs {expected}"
            );
            assert!(step.length() < 0.05, "frame {frame}: {step}");
            s = next;
        }
    }

    #[test]
    fn the_first_frame_takes_the_target_at_once_and_a_held_clock_holds_everything() {
        let s = next_state(WindState::default(), Season::Autumn, 0.65, 1.0 / 60.0, 10.0);
        assert!(s.started);
        assert_eq!(s.now, wind_target(Season::Autumn, 0.65));
        assert_eq!(s.base, Vec2::ZERO, "the start anchors at t = 0");
        // Pinned clock (thumbs: elapsed fixed, delta nonzero) and settled target: nothing moves.
        let mut held = s;
        for _ in 0..100 {
            held = next_state(held, Season::Autumn, 0.65, 1.0 / 60.0, 10.0);
        }
        assert_eq!(held, s);
        // A paused clock (held capture) holds a blend in progress.
        let mid = next_state(s, Season::Winter, 0.0, 1.0, 11.0);
        assert_ne!(mid.now, s.now);
        assert_eq!(next_state(mid, Season::Winter, 0.0, 0.0, 11.0), mid);
    }

    fn rig() -> App {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .insert_resource(crate::ActiveScenario(crate::Scenario::Kit))
            .insert_resource(crate::RenderConfig::default())
            .add_plugins((
                crate::hooks::HooksPlugin {
                    hooks: crate::config::KitHooks::None,
                },
                WindPlugin,
            ));
        app
    }

    fn kit_wind(app: &App) -> [Vec4; 2] {
        let data = app
            .world()
            .resource::<Assets<ShaderBuffer>>()
            .get(&KIT_WIND)
            .unwrap()
            .cast_slice::<[f32; 4]>()
            .unwrap()
            .to_vec();
        [Vec4::from_array(data[0]), Vec4::from_array(data[1])]
    }

    #[test]
    fn the_plugin_publishes_the_season_and_weather_into_the_kit_buffer() {
        let mut app = rig();
        let calm = WindUniform::default();
        assert_eq!(
            kit_wind(&app),
            [calm.a, calm.b],
            "present before the first frame"
        );
        app.update();
        assert_eq!(*app.world().resource::<WindUniform>(), calm);
        app.world_mut().insert_resource(Season::Winter);
        app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = 0.7;
        app.update();
        let first = *app.world().resource::<WindUniform>();
        assert_ne!(first, calm, "the change starts in the frame it is set");
        assert_eq!(kit_wind(&app), [first.a, first.b]);
        for _ in 0..30 {
            app.update();
        }
        let later = *app.world().resource::<WindUniform>();
        assert!(
            later.b.z > first.b.z,
            "still easing toward winter: {later:?}"
        );
    }

    fn source(rel: &str) -> String {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let src = std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        src.lines()
            .map(|l| l.split("//").next().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_wesl_field_validates_and_shares_the_mirrored_constants() {
        use wgpu::naga;
        let src = include_str!("wind.wesl");
        let module = naga::front::wgsl::parse_str(src).unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
        for (name, cpu) in [
            ("BASE", BASE),
            ("GUST_AMP", GUST_AMP),
            ("PATCH_AMP", PATCH_AMP),
        ] {
            let line = src
                .lines()
                .find_map(|l| l.strip_prefix(&format!("const {name}: f32 = ")))
                .unwrap_or_else(|| panic!("const {name} missing"));
            assert_eq!(
                line.trim_end_matches(';').parse::<f32>().unwrap(),
                cpu,
                "{name}"
            );
        }
        let code = source("crates/hex-render/src/wind.rs");
        assert!(code.contains("pub const PREVAILING: Vec2 = Vec2::new(0.8, 0.6);"));
        assert!(
            !src.contains("const PREVAILING"),
            "the direction is an input, not a constant"
        );
    }

    /// Every place the field is sampled passes the published parameters: the grass pose (forward and
    /// prepass share it), the kit foliage field (kit vertex, kit prepass and the instanced compute
    /// pass), so forward, prepass and shadow positions stay identical.
    #[test]
    fn every_wind_consumer_passes_the_published_parameters() {
        let grass = source("crates/hex-render/src/grass_common.wesl");
        assert!(
            grass.contains(
                "wind::sample(root_w.xz, t, wind::WindParams(grass.wind_a, grass.wind_b))"
            )
        );
        assert_eq!(grass.matches("wind::sample(").count(), 1);
        let foliage = source("crates/hex-render/src/foliage_wind.wesl");
        assert!(foliage.contains("wind::sample(p, t, w)"));
        assert_eq!(foliage.matches("wind::sample(").count(), 1);
        let common = source("crates/hex-render/src/kit_common.wesl");
        assert!(common.contains("@binding(104) var<storage, read> kit_wind: wind::WindParams;"));
        for path in [
            "assets/shaders/kit_vertex.wesl",
            "assets/shaders/kit_prepass.wesl",
        ] {
            let src = source(path);
            assert!(
                src.contains(
                    "foliage_wind::field(rest, wind_origin, tree, t, kit_common::kit_wind)"
                ),
                "{path}"
            );
            assert_eq!(src.matches("foliage_wind::field(").count(), 1, "{path}");
        }
        let compute = source("assets/shaders/kit_wind.wesl");
        assert!(
            compute.contains("foliage_wind::field(origin, origin, true, globals.time, params)")
        );
        let material = source("crates/hex-render/src/kit_material.rs");
        assert!(material.contains("#[storage(104, read_only, visibility(vertex))]"));
        assert!(material.contains("wind: crate::wind::KIT_WIND"));
    }
}
