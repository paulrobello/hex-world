//! PRD §9.4 hooks for the atmosphere phases (D7). Every hook is plumbed through to the shaders and
//! is inert at the MVP values: noon, no snow, dry, summer tint, open water. The asset gate
//! (`tests/hooks/mod.rs`, part of `kit_gate`) holds every manifest piece and every kit and water
//! shader to them.
//!
//! | Hook | Channel |
//! |---|---|
//! | Emissive, night-only intensity | masks.B × `night` uniform (`hooks.wesl` `surface`) |
//! | Snow accumulation + up-facing coverage | masks.R × `snow` × smoothstep(N.y) |
//! | Wetness/porosity | masks.G × `wetness` |
//! | Foliage seasonal tint index | per-instance `MeshTag` on a `FLAG_FOLIAGE` slot |
//! | Seasonal blossom | unique ORM.A (1 - blossom) on a `FLAG_BLOSSOM` slot, hidden by that tag outside summer |
//! | Time-of-day block (sun, sky, fog, exposure) | [`TimeOfDay`] → [`atmosphere`], noon in the MVP |
//! | Water freeze | `WaterParams::freeze` |
//!
//! None adds a sampled texture: masks is binding 101 of `KitExt`/`CarExt`, the rest are uniforms or
//! the mesh uniform's tag. `--kit_hooks snow|wet|night|dusk|freeze` drives them for verification
//! shots (docs/checkpoints/hooks/).
use bevy::{
    camera::Exposure,
    light::EnvironmentMapLight,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};
use hex_assets::{PieceEntry, PieceKind, Slot};
pub use hex_core::DaySpeed;

use crate::{
    ActiveScenario, Scenario,
    config::{KitHooks, RenderConfig},
    lighting::{IBL_INTENSITY, KIT_SUN_DIR},
    water::WaterMaterial,
    weather::{WeatherFrame, receiver_shadow},
};

/// The MVP's fixed hour.
pub const NOON: f32 = 12.0;
/// `kit_hooks=dusk`: the sun about 3 degrees above the horizon.
pub const DUSK: f32 = 17.75;
/// The noon sun (lx), as `scene::setup` spawns it.
pub const NOON_SUN_LUX: f32 = 30_000.0;
/// Season index of an untagged instance: summer, the MVP look (`hooks.wesl` `season_tint`).
pub const SEASON_SUMMER: u32 = 0;
/// The autumn indices `season_tint` knows (`kit_hooks=autumn` tags foliage with these): early
/// autumn orange, late autumn red (owner SQ11 O2, 2026-12-21).
pub const SEASON_AUTUMN: [u32; 2] = [1, 2];
/// Spring foliage and grass: a fresher green, blossom shown (`hooks.wesl` `blossom_shown`).
pub const SEASON_SPRING: u32 = 3;
/// Winter on deciduous foliage: dull grey-brown, blossom hidden.
pub const SEASON_WINTER: u32 = 4;
/// Winter on evergreen foliage (conifer needles and cores): their green with a slight cold cast,
/// under the snow `kit_material.wesl` dusts on the needles (owner Q5, 2026-12-20).
pub const SEASON_WINTER_EVERGREEN: u32 = 5;
/// Autumn grass: straw-green.
pub const GRASS_AUTUMN: u32 = 6;
/// Winter grass: dull straw-grey.
pub const GRASS_WINTER: u32 = 7;
/// Autumn on the grasses and crops (`FLAG_STRAW`: wheat, marram, reeds): a straw hue of unit
/// luminance, applied after `kit_material.wesl` moves the texel 0.75 of the way to its luminance
/// (scaled by the tint dial), so the wheat stays gold and the green reeds turn straw (owner SQ3 O1,
/// 2026-12-22).
pub const SEASON_AUTUMN_STRAW: u32 = 8;
/// Winter on the willows, grasses and crops (`FLAG_WINTER_STRAW`): a paler, duller straw than autumn's, applied the same way, not the
/// oaks' rust (owner WLQ5 O1, 2026-12-26; FLQ1 O1, 2026-12-28).
pub const SEASON_WINTER_STRAW: u32 = 9;
/// Every index `hooks.wesl` `season_tint` has an arm for (0 is its default arm).
pub const SEASON_INDICES: [u32; 9] = [
    SEASON_AUTUMN[0],
    SEASON_AUTUMN[1],
    SEASON_SPRING,
    SEASON_WINTER,
    SEASON_WINTER_EVERGREEN,
    GRASS_AUTUMN,
    GRASS_WINTER,
    SEASON_AUTUMN_STRAW,
    SEASON_WINTER_STRAW,
];
/// The tileable set of tree bark: the one tree slot that is not foliage.
pub const BARK_SET: &str = "bark";

/// The time-of-day block: one hour value drives the sun, the moon, the sky (IBL), fog, exposure
/// and the night factor of the emissive hook. Noon with `auto` off is the default.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct TimeOfDay {
    /// 0..24.
    pub hour: f32,
    /// The clock runs at `speed` while set.
    pub auto: bool,
    pub speed: DaySpeed,
}

impl Default for TimeOfDay {
    fn default() -> Self {
        Self {
            hour: NOON,
            auto: false,
            speed: DaySpeed::Off,
        }
    }
}

impl TimeOfDay {
    pub fn for_hooks(h: KitHooks) -> TimeOfDay {
        TimeOfDay {
            hour: if h == KitHooks::Dusk { DUSK } else { NOON },
            ..TimeOfDay::default()
        }
    }

    pub fn is_noon(self) -> bool {
        self.hour == NOON
    }

    /// Moves the clock by `dt_seconds` of real time while `auto` is set and `speed` is not `Off`.
    /// Non-finite and negative steps are ignored. The hour wraps into 0..24.
    pub fn advance(&mut self, dt_seconds: f32) {
        let Some(day_seconds) = self.speed.day_seconds() else {
            return;
        };
        if !self.auto || !dt_seconds.is_finite() || dt_seconds <= 0.0 {
            return;
        }
        self.set_hour(self.hour + dt_seconds / day_seconds * 24.0);
    }

    /// Sets the hour, wrapping into 0..24. A non-finite value leaves the clock unchanged.
    pub fn set_hour(&mut self, h: f32) {
        if let Some(h) = wrap_hour(h) {
            self.hour = h;
        }
    }
}

/// `h` wrapped into 0..24, `None` when it is not finite.
fn wrap_hour(h: f32) -> Option<f32> {
    if !h.is_finite() {
        return None;
    }
    let w = h.rem_euclid(24.0);
    Some(if w >= 24.0 { 0.0 } else { w })
}

/// The horizon fog of the sunrise and sunset windows: linear, clear to `start` and full at `end`
/// (m from the camera, before [`fog_range`] moves them out by the camera's distance to its view).
/// `color`'s alpha is the window weight, which the linear falloff multiplies by its ramp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HorizonFog {
    pub color: Color,
    pub start: f32,
    pub end: f32,
}

/// Owner 2026-12-08: no fog within editing range at any hour, only a horizon band at sunrise and
/// sunset. Clear to 1,500 m, full by 4,000 m.
pub const FOG_START: f32 = 1500.0;
pub const FOG_END: f32 = 4000.0;
/// The sunset horizon (linear, alpha 1). Fog is mixed in after exposure and is not scaled by it,
/// so it is kept dim enough not to glow over the exposed land at dusk.
const FOG_WARM: [f32; 3] = [0.42, 0.26, 0.16];
/// The fog's last trace as the light goes: a cool dark blue, never orange.
const FOG_COOL: [f32; 3] = [0.025, 0.035, 0.07];
/// The exposure offset at full night (stops). Owner 2026-12-08: about -1.5, so the night stays
/// readable in edit mode (was -2.5, which turned the fog into a brown haze).
pub const NIGHT_EV100_OFFSET: f32 = -1.5;
/// The sky (IBL) intensity at full night as a share of noon's: the ambient floor that keeps tiles,
/// sockets and outlines legible at the night exposure.
pub const NIGHT_SKY_FLOOR: f32 = 0.22;

/// `fog`'s range for a camera whose view meets the ground `anchor` m away: both ends move out by
/// that distance, so a far orbit camera keeps the world it looks at clear.
pub fn fog_range(fog: &HorizonFog, anchor: f32) -> (f32, f32) {
    let a = if anchor.is_finite() {
        anchor.max(0.0)
    } else {
        0.0
    };
    (fog.start + a, fog.end + a)
}

/// Distance from a camera at `pos` looking along `forward` to the ground plane it views: along the
/// view ray, or for a ray at or above the horizon the camera height over the shallowest orbit pitch.
pub fn view_anchor(pos: Vec3, forward: Vec3) -> f32 {
    const MIN_SIN: f32 = 0.14;
    pos.y.max(0.0) / (-forward.y).max(MIN_SIN)
}

/// What the time-of-day block drives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    /// Unit vector toward the sun.
    pub sun_dir: Vec3,
    pub sun_lux: f32,
    pub sun_color: Color,
    /// IBL intensity (the sky), for the keyframe blend `sky::env_blend(hour)` binds.
    pub sky: f32,
    /// Only inside the sunrise and sunset windows: `None` by day and at full night.
    pub fog: Option<HorizonFog>,
    /// Added to the camera's EV100.
    pub ev100_offset: f32,
    /// 0 by day, 1 at night: scales the emissive hook (masks.B).
    pub night: f32,
    /// Unit vector toward the moon: the sun arc shifted 12 h.
    pub moon_dir: Vec3,
    pub moon_lux: f32,
    pub moon_color: Color,
    /// Star visibility: 0 by day, 1 in deep night.
    pub star: f32,
}

/// Moon illuminance at its highest. Must stay low enough that at the night exposure
/// ([`NIGHT_EV100_OFFSET`]) it adds shadow definition without lifting the ambient-lit map.
pub const MOON_LUX_PEAK: f32 = 420.0;
/// Sun elevation (sine) at which the key light swaps between sun and moon.
const KEY_SWAP_ELEV: f32 = -0.02;
/// Half-width of the elevation band around the swap where the key light is dimmed.
const KEY_BAND: f32 = 0.06;
/// Key light lux at the swap, as a fraction of the current `moon_lux`.
const KEY_FLOOR: f32 = 0.04;

impl Atmosphere {
    /// The single shadow-casting key light as `(direction toward it, lux, colour)`. It is the sun
    /// while the sun is above [`KEY_SWAP_ELEV`] and the moon after. Inside [`KEY_BAND`] of the
    /// swap the lux eases down to a floor, so the direction changes at the dimmest point.
    pub fn key(&self) -> (Vec3, f32, Color) {
        let (dir, lux, color) = if self.sun_dir.y > KEY_SWAP_ELEV {
            (self.sun_dir, self.sun_lux, self.sun_color)
        } else {
            (self.moon_dir, self.moon_lux, self.moon_color)
        };
        let w = smoothstep(0.0, KEY_BAND, (self.sun_dir.y - KEY_SWAP_ELEV).abs());
        if w >= 1.0 {
            return (dir, lux, color);
        }
        let floor = KEY_FLOOR * self.moon_lux;
        (dir, floor + (lux - floor).max(0.0) * w, color)
    }
}

pub(crate) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The sun's arc at `hour`: the unit direction toward it and its elevation sine. 06:00 to 18:00
/// runs through the noon direction, with the hour clamped a quarter arc past each horizon.
pub(crate) fn sun_arc(hour: f32) -> (Vec3, f32) {
    let noon = KIT_SUN_DIR.normalize();
    let t = ((hour - 6.0) / 12.0).clamp(-0.25, 1.25);
    let elev = noon.y.asin() * (std::f32::consts::PI * t).sin();
    let az = noon.z.atan2(noon.x) + (t - 0.5) * 2.0;
    (
        Vec3::new(elev.cos() * az.cos(), elev.sin(), elev.cos() * az.sin()),
        elev.sin(),
    )
}

/// The atmosphere at `hour`. Noon returns the look-dev values exactly (no curve is evaluated), so
/// the MVP look cannot drift. Other hours are a first pass for the day/night phase: the sun runs
/// an arc from 06:00 to 18:00 through the noon direction, warming and dimming toward the horizon,
/// and the moon runs the same arc 12 h later. A non-finite hour reads as noon.
pub fn atmosphere(hour: f32) -> Atmosphere {
    let hour = wrap_hour(hour).unwrap_or(NOON);
    let noon = KIT_SUN_DIR.normalize();
    let (moon_dir, moon_s) = sun_arc((hour + 12.0).rem_euclid(24.0));
    let moon_lux = MOON_LUX_PEAK * smoothstep(-0.05, 0.35, moon_s);
    let moon_color = Color::linear_rgb(0.62, 0.72, 1.0);
    if hour == NOON {
        return Atmosphere {
            sun_dir: noon,
            sun_lux: NOON_SUN_LUX,
            sun_color: Color::WHITE,
            sky: IBL_INTENSITY,
            fog: None,
            ev100_offset: 0.0,
            night: 0.0,
            moon_dir,
            moon_lux,
            moon_color,
            star: 0.0,
        };
    }
    let (sun_dir, s) = sun_arc(hour);
    let day = smoothstep(-0.05, 0.35, s);
    let warm = 1.0 - smoothstep(0.05, 0.4, s);
    let sun_color = Color::linear_rgb(1.0, 1.0 - 0.45 * warm, 1.0 - 0.72 * warm);
    // The fog window: in as the sun's centre reaches the horizon (owner 2026-12-10: no sunset glow
    // before the sun is half set), out by full night.
    let window = (1.0 - smoothstep(-0.03, 0.03, s)) * smoothstep(-0.15, -0.03, s);
    let glow = smoothstep(-0.1, 0.05, s);
    let mix = |i: usize| FOG_COOL[i] + (FOG_WARM[i] - FOG_COOL[i]) * glow;
    Atmosphere {
        sun_dir,
        sun_lux: NOON_SUN_LUX * day,
        sun_color,
        sky: IBL_INTENSITY
            * (NIGHT_SKY_FLOOR + (1.0 - NIGHT_SKY_FLOOR) * day)
            * crate::sky::env_gain(hour),
        fog: (window > 0.0).then(|| HorizonFog {
            color: Color::linear_rgba(mix(0), mix(1), mix(2), window),
            start: FOG_START,
            end: FOG_END,
        }),
        ev100_offset: NIGHT_EV100_OFFSET * (1.0 - day),
        night: 1.0 - smoothstep(-0.05, 0.15, s),
        moon_dir,
        moon_lux,
        moon_color,
        star: 1.0 - smoothstep(-0.2, 0.05, s),
    }
}

/// The surface hook uniforms (snow, wetness, night) for a `kit_hooks` value: all 0 by default.
pub fn surface_hooks(h: KitHooks) -> [f32; 3] {
    match h {
        KitHooks::Snow => [1.0, 0.0, 0.0],
        KitHooks::Wet => [0.0, 1.0, 0.0],
        KitHooks::Night => [0.0, 0.0, 1.0],
        KitHooks::Dusk => [0.0, 0.0, atmosphere(DUSK).night],
        KitHooks::None | KitHooks::Freeze | KitHooks::Autumn => [0.0; 3],
    }
}

/// The effective (snow, wetness) a hooked surface shades with: the stronger of its static
/// verification values (`kit_hooks=snow|wet`, [`surface_hooks`]) and the live surface word
/// (`crate::surface_weather::SurfaceWeather::uniform`), except where the slot is sheltered from the
/// weather, which keeps only its static values. `hooks.wesl` `live`'s CPU twin.
pub fn live_surface(snow: f32, wetness: f32, surface: Vec4, sheltered: bool) -> (f32, f32) {
    if sheltered {
        return (snow, wetness);
    }
    (snow.max(surface.x), wetness.max(surface.y))
}

/// The water freeze value for a `kit_hooks` value: 0 (open water) by default.
pub fn water_freeze(h: KitHooks) -> f32 {
    if h == KitHooks::Freeze { 1.0 } else { 0.0 }
}

/// A foliage slot takes the per-instance seasonal tint: every alpha-tested slot (leaf cards,
/// needles, flower clumps), every slot of a tree except its bark, and every slot the manifest marks
/// `foliage` (opaque plants on other pieces: dune grass, reeds, hedges).
pub fn is_foliage(p: &PieceEntry, slot: &Slot) -> bool {
    slot.foliage
        || slot.alpha_cutoff.is_some()
        || (p.kind == PieceKind::Tree && slot.tileable.as_deref() != Some(BARK_SET))
}

/// Conifers: the forest pines and spruce saplings, whose needles stay on through the winter; the desert's
/// plants; and the rim tufts: dead straw, which no season greens or reddens, and the tundra's sedge and
/// the swamp's sedge and tall grass, which turn straw in autumn ([`STRAW_PIECES`]) and take only the light dusting of snow.
pub const EVERGREEN_PIECES: [&str; 10] = [
    "tree_forest",
    "sapling_spruce",
    "shrub_desert",
    "cactus_saguaro",
    "cactus_column",
    "cactus_barrel",
    "straw_tuft",
    "sedge_swamp",
    "swamp_tuft",
    "sedge_tuft",
];

/// A piece whose foliage is evergreen: a conifer of [`EVERGREEN_PIECES`] or one of its variants
/// (`tree_forest_b`, `sapling_spruce_c`).
pub fn is_evergreen(p: &PieceEntry) -> bool {
    EVERGREEN_PIECES
        .iter()
        .any(|c| p.id == *c || p.id.strip_prefix(c).is_some_and(|v| v.starts_with('_')))
}

/// The meadow wildflowers: the clumps and single stems, whose petals the lying snow dulls and
/// buries (owner SQ8 O2, 2026-12-21).
pub const WILDFLOWER_PIECES: [&str; 2] = ["wildflower_clump", "wildflower_single"];
/// Flower slots on other pieces that the lying snow dulls like the wildflowers: the station's
/// flower boxes (owner SQ4 O1, 2026-12-22).
pub const WILDFLOWER_SLOTS: [&str; 1] = ["rail_station_flowers"];

/// `id` is `piece` or one of its variants (`piece_b`).
fn piece_or_variant(id: &str, piece: &str) -> bool {
    id == piece || id.strip_prefix(piece).is_some_and(|v| v.starts_with('_'))
}

/// A slot the lying snow dulls and buries: a slot of a wildflower piece of [`WILDFLOWER_PIECES`]
/// (or a variant, `wildflower_clump_b`) or a slot of [`WILDFLOWER_SLOTS`]. Callers also require
/// [`is_foliage`].
pub fn is_wildflower(p: &PieceEntry, slot: &str) -> bool {
    WILDFLOWER_PIECES.iter().any(|c| piece_or_variant(&p.id, c)) || WILDFLOWER_SLOTS.contains(&slot)
}

/// The grasses and crops that turn straw in autumn rather than orange and red (owner SQ3 O1,
/// 2026-12-22): the wheat, the marram, the reeds and the tundra's and swamp's sedge. The willows too, whose
/// leaves turn yellow, not the oak's orange and red.
pub const STRAW_PIECES: [&str; 8] = [
    "wheat_field",
    "beach_dunegrass",
    "river_reeds",
    "reed_bed",
    "sedge_swamp",
    "swamp_tuft",
    "sedge_tuft",
    "tree_willow",
];

/// A slot that takes the straw autumn index ([`SEASON_AUTUMN_STRAW`]) instead of the leaf ones: a
/// slot of a [`STRAW_PIECES`] piece or its variants. Callers also require [`is_foliage`].
pub fn is_straw(p: &PieceEntry) -> bool {
    STRAW_PIECES.iter().any(|c| piece_or_variant(&p.id, c))
}

/// A slot that also stays straw in winter ([`SEASON_WINTER_STRAW`]): every [`STRAW_PIECES`] slot. The willows' first
/// (owner WLQ5 O1), then the grasses and crops, which the winter leaf index turned salmon pink (owner FLQ1 O1,
/// 2026-12-28). Callers also require [`is_foliage`].
pub fn is_winter_straw(p: &PieceEntry) -> bool {
    is_straw(p)
}

/// Scenarios lit by the look-dev sun, IBL and exposure (`scene::setup`); P0 scenarios keep theirs.
/// The exposure offset (stops, `ev100` added) that [`apply_time_of_day`] puts on the camera in
/// scenario `s` at `tod`: 0 outside the look-dev scenarios it drives.
pub fn tod_ev100_offset(s: Scenario, tod: &TimeOfDay) -> f32 {
    if lookdev(s) {
        atmosphere(tod.hour).ev100_offset
    } else {
        0.0
    }
}

pub(crate) fn lookdev(s: Scenario) -> bool {
    matches!(
        s,
        Scenario::Kit | Scenario::Water | Scenario::WaterKit | Scenario::Play
    )
}

/// The most of the key light the global (whole-map) cloud dimming takes away, at full density over
/// [`GLOBAL_SAMPLE_POINT`]. It is modest on purpose: the sun leaks through a cloud, the ambient
/// carries the rest, and the ground receivers add the local, spatial shade on top (see
/// [`receiver_residual_scale`]).
pub const KEY_GLOBAL_DIM: f32 = 0.35;
/// The world point the global dimming samples: the world origin, so no camera (a warmup frame, a
/// stale transform, a high orbit pan) can change the light of the whole map.
pub const GLOBAL_SAMPLE_POINT: Vec3 = Vec3::ZERO;
/// While clouds drift, the key's lux is rewritten only once it has moved this fraction of its
/// unclouded value: every write re-extracts the light, as for the direction below.
pub const KEY_LUX_STEP: f32 = 0.01;
/// The cloud drift of a fresh [`WeatherFrame`] (m/s, world xz), so clouds move with the hour
/// parked. Cover stays 0 (clear) until something sets it.
pub const DEFAULT_CLOUD_WIND: Vec2 = Vec2::new(6.0, 2.5);

/// The fraction of the key light the global dimming takes away along `key_dir` (toward the key): 0
/// under clear weather, exactly, and at most [`KEY_GLOBAL_DIM`]. It samples the one cloud field the
/// sky and the receivers read at [`GLOBAL_SAMPLE_POINT`].
pub fn global_key_dim(key_dir: Vec3, weather: &WeatherFrame) -> f32 {
    KEY_GLOBAL_DIM * receiver_shadow(GLOBAL_SAMPLE_POINT, key_dir, weather)
}

/// The share of the clear key lux the directional light carries: `1 - global_key_dim`. 1 under clear
/// weather, exactly.
pub fn key_cloud_scale(key_dir: Vec3, weather: &WeatherFrame) -> f32 {
    1.0 - global_key_dim(key_dir, weather)
}

/// The factor a ground receiver multiplies its direct light by, on top of a light already dimmed by
/// `global_dim` ([`global_key_dim`]), so that the surface ends up with the stronger of the global
/// and its own local dimming `local_dim` (a fraction of the clear key light, 0..1) and never the
/// product of the two:
///
/// `(1 - max(local_dim, global_dim)) / (1 - global_dim)`, which is 1 where the local dimming does
/// not exceed the global one. The denominator is the light's own scale (`key_cloud_scale`), so
/// `light * receiver_residual_scale` is `clear * (1 - max(local, global))`. A `global_dim` of 1 or
/// more returns 1 (nothing is left to dim).
pub fn receiver_residual_scale(local_dim: f32, global_dim: f32) -> f32 {
    let g = global_dim.clamp(0.0, 1.0);
    if g >= 1.0 {
        return 1.0;
    }
    (1.0 - local_dim.clamp(0.0, 1.0).max(g)) / (1.0 - g)
}

/// Where full rain and snow fog is complete, past the view anchor: nearer than the hour's
/// [`FOG_END`], so heavy rain closes the horizon in. Rain and snow alone keep the horizon band,
/// clear to [`FOG_START`] past the anchor.
pub const WEATHER_FOG_END: f32 = 2600.0;
/// The fog dial (and a storm, as [`STORM_FOG`] of its intensity) brings the start in from
/// [`FOG_START`] to the view anchor, reaching it at this dial value (owner PQ-E O1, 2026-12-21:
/// the PQ5 start was past every world the game builds, so weather fog never showed).
pub const WEATHER_FOG_NEAR_AT: f32 = 0.5;
/// The near fog's end past the anchor at a full dial (m): it is `WEATHER_FOG_NEAR_END / dial`,
/// so fog 0.6 is full 500 m past the anchor and fog 1.0 at 300 m, and the end moves out to the
/// horizon band's as the dial falls to 0.
pub const WEATHER_FOG_NEAR_END: f32 = 300.0;
/// A storm fogs like the fog dial at this share of its intensity (above fog 0.6, so a storm greys
/// the world more than fog 0.6).
pub const STORM_FOG: f32 = 0.8;
/// How much a full storm darkens the fog's grey, so it matches the storm's dimmed land and sky
/// instead of glowing over them (fog is mixed in after exposure).
pub const STORM_FOG_DARKEN: f32 = 0.5;
/// The weather fog's colour at the noon sky: a neutral grey, scaled by the hour's sky intensity so
/// night weather fog stays dark. Fog is mixed in after exposure, so it is kept dim.
const WEATHER_FOG_GREY: [f32; 3] = [0.30, 0.32, 0.35];

/// The share of a pixel `fog` mixes in at `past` m beyond the start of [`fog_range`]'s offset
/// (that is, past the view anchor): Bevy's linear falloff (`bevy_pbr` `fog.wesl` `linear_fog`,
/// over the camera-to-fragment distance), times the colour's alpha.
pub fn fog_share(fog: &HorizonFog, past: f32) -> f32 {
    let ramp = 1.0 - ((fog.end - past) / (fog.end - fog.start)).clamp(0.0, 1.0);
    fog.color.alpha() * ramp
}

/// The fog under `p`: the hour's horizon fog `hour` exactly when no weather fogs (fog, rain,
/// snow and storm all 0), else at least as dense, fading toward the hour's colour at night (`sky`,
/// the hour's IBL intensity). Rain and snow alone keep the horizon band (clear to [`FOG_START`]
/// past the view anchor). The fog dial and a storm bring the start in to the anchor
/// ([`WEATHER_FOG_NEAR_AT`]) and the end to [`WEATHER_FOG_NEAR_END`] over the dial, so the half
/// of the view nearer than the anchor always stays clear. The only writer of `DistanceFog` stays
/// [`apply_time_of_day`], which composes it.
pub fn weather_fog(
    hour: Option<HorizonFog>,
    p: &crate::precip::Precipitation,
    sky: f32,
) -> Option<HorizonFog> {
    let p = p.clamped();
    let near = p.fog.max(STORM_FOG * p.storm);
    let w = near.max(0.6 * p.rain_now()).max(0.5 * p.snow);
    if w <= 0.0 {
        return hour;
    }
    let lift = (sky / IBL_INTENSITY).clamp(0.0, 1.0);
    let grey = Vec3::from(WEATHER_FOG_GREY) * lift * (1.0 - STORM_FOG_DARKEN * p.storm);
    let alpha = 0.35 + 0.6 * w;
    let horizon_end = FOG_END + (WEATHER_FOG_END - FOG_END) * w;
    let (start, end) = if near > 0.0 {
        let pull = (near / WEATHER_FOG_NEAR_AT).min(1.0);
        (
            FOG_START * (1.0 - pull),
            (WEATHER_FOG_NEAR_END / near).min(horizon_end),
        )
    } else {
        (FOG_START, horizon_end)
    };
    let (color, alpha) = match hour {
        Some(h) => {
            let c = h.color.to_linear();
            let hc = Vec3::new(c.red, c.green, c.blue);
            (hc.lerp(grey, w), c.alpha.max(alpha))
        }
        None => (grey, alpha),
    };
    Some(HorizonFog {
        color: Color::linear_rgba(color.x, color.y, color.z, alpha),
        start,
        end,
    })
}

/// No two lightning pulses begin nearer than this (s of game time; owner PQ6 O2).
pub const LIGHTNING_MIN_GAP_SECS: f32 = 8.0;
/// The most a pulse brightens the sky's clouds and the image-based light (+60%).
pub const LIGHTNING_MAX_BOOST: f32 = 0.6;
/// A pulse's rise and its fade (s): one soft flash, never a strobe.
const LIGHTNING_RISE: f32 = 0.06;
const LIGHTNING_FADE: f32 = 0.3;
/// The share of slots a full storm flashes in.
const LIGHTNING_RATE: f32 = 0.7;

/// The lightning envelope at game time `t` (s) in a storm of intensity `storm`: 0..1, a single
/// pulse (about 60 ms up, 300 ms down) at a hashed time in each slot that flashes. Slots are two
/// minimum gaps long and a pulse starts in the first half, so pulse starts are always at least
/// [`LIGHTNING_MIN_GAP_SECS`] apart. A pure function of `t`: a fixed clock replays it and a held
/// capture holds it. 0 at storm 0.
pub fn lightning_flash(t: f32, storm: f32, seed: u32) -> f32 {
    if storm.is_nan() || storm <= 0.0 || !t.is_finite() || t < 0.0 {
        return 0.0;
    }
    let slot_len = 2.0 * LIGHTNING_MIN_GAP_SECS;
    let slot = (t / slot_len).floor();
    let bits = ((slot as i64 as u64) << 16) ^ (seed as u64).wrapping_mul(0x9e37_79b9);
    if crate::config::unit_hash(bits ^ 0x11a7_0000_0000_0001) >= storm.min(1.0) * LIGHTNING_RATE {
        return 0.0;
    }
    let span = LIGHTNING_MIN_GAP_SECS - LIGHTNING_RISE - LIGHTNING_FADE;
    let start = slot * slot_len + span * crate::config::unit_hash(bits ^ 0x11a7_0000_0000_0002);
    let d = t - start;
    if d <= 0.0 || d >= LIGHTNING_RISE + LIGHTNING_FADE {
        return 0.0;
    }
    if d < LIGHTNING_RISE {
        smoothstep(0.0, LIGHTNING_RISE, d)
    } else {
        let f = 1.0 - (d - LIGHTNING_RISE) / LIGHTNING_FADE;
        f * f
    }
}

/// The lightning seed every view shares (the pulses are a property of the world's storm).
pub const LIGHTNING_SEED: u32 = 0x5707;

/// The boost a pulse adds to the sky's clouds and the image-based light at game time `t` under
/// `p`: up to [`LIGHTNING_MAX_BOOST`], and 0 with lightning switched off or under reduced motion.
pub fn lightning_boost(t: f32, p: &crate::precip::Precipitation, reduced_motion: bool) -> f32 {
    if reduced_motion || !p.lightning {
        return 0.0;
    }
    LIGHTNING_MAX_BOOST * lightning_flash(t, p.clamped().storm, LIGHTNING_SEED)
}

/// hex-play's reduced-motion setting, mirrored here so the render crate (which cannot depend on
/// hex-play) can switch lightning off under it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReducedMotionMirror(pub bool);

/// The lightning boost this frame ([`lightning_boost`] on game time), 0 between pulses. Written
/// only while it moves, so a clear sky never marks it changed.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct LightningFlash(pub f32);

/// Steps [`LightningFlash`] on game time (`Time`, virtual: a held capture holds the flash).
pub fn advance_lightning(
    time: Res<Time>,
    precip: Option<Res<crate::precip::Precipitation>>,
    reduced: Option<Res<ReducedMotionMirror>>,
    mut flash: ResMut<LightningFlash>,
) {
    let p = precip.as_deref().copied().unwrap_or_default();
    let reduced = reduced.is_some_and(|r| r.0);
    flash.set_if_neq(LightningFlash(lightning_boost(
        time.elapsed_secs_wrapped(),
        &p,
        reduced,
    )));
}

/// Carries the clouds downwind by the frame's game time. It reads `Time` (virtual time), which a
/// held capture pauses, so a held frame holds the clouds, and never the time-of-day slider or wall
/// time. Touches the resource only while clouds are up and moving.
pub fn advance_weather(time: Res<Time>, mut weather: ResMut<WeatherFrame>) {
    if weather.cloud_cover > 0.0 && weather.wind_xz_mps != Vec2::ZERO && time.delta_secs() > 0.0 {
        weather.advance(time.delta_secs());
    }
}

/// The key direction moves in steps of at least this angle while the clock runs: every write
/// re-extracts the light and moves the shadow cascades the kit's per-view cull reads. 0.5 degrees.
pub const KEY_RECOMPUTE_RAD: f32 = 0.5 * std::f32::consts::PI / 180.0;
/// The most real time one frame advances the clock by. A hidden tab or a stalled frame resumes
/// where it left off rather than skipping through the day.
pub const MAX_CLOCK_STEP_SECS: f32 = 5.0;

/// Runs the clock by the real time of the frame, clamped to [`MAX_CLOCK_STEP_SECS`]. It reads
/// `Time<Real>`: `Time<Virtual>` caps a frame at 250 ms, which would slow the day on a slow frame.
/// Touches the resource only while it runs, so `is_changed` means the hour moved.
pub fn advance_time_of_day(time: Res<Time<Real>>, mut tod: ResMut<TimeOfDay>) {
    if !tod.auto || tod.speed.day_seconds().is_none() {
        return;
    }
    tod.advance(time.delta_secs().min(MAX_CLOCK_STEP_SECS));
}

/// Drives the key light, sky, fog and exposure from [`TimeOfDay`]. Does nothing at noon with
/// `auto` off until the clock has first left that state: the look-dev values `scene::setup` spawns
/// are the noon row of [`atmosphere`] (asserted in the tests), so default captures are untouched.
/// After that noon is applied like any hour, so scrubbing back restores the look-dev rig.
///
/// While `auto` runs, the key's direction is rewritten only once it has moved more than
/// [`KEY_RECOMPUTE_RAD`] (the sun-to-moon swap always passes); a held hour writes it exactly.
///
/// Clouds (`WeatherFrame::cloud_cover` above 0) also lift the untouched-noon guard and scale the
/// key's lux by [`key_cloud_scale`], sampled at [`GLOBAL_SAMPLE_POINT`] and never at a camera. The
/// key's direction, colour, the ambient and the exposure are the hour's, as without clouds. Clearing
/// the clouds writes the exact clear lux back.
#[allow(clippy::too_many_arguments)]
pub fn apply_time_of_day(
    tod: Res<TimeOfDay>,
    weather: Res<WeatherFrame>,
    scenario: Res<ActiveScenario>,
    config: Res<RenderConfig>,
    precip: Option<Res<crate::precip::Precipitation>>,
    flash: Option<Res<LightningFlash>>,
    mut driven: Local<bool>,
    mut commands: Commands,
    mut suns: Query<(&mut DirectionalLight, &mut Transform)>,
    mut cams: Query<
        (
            Entity,
            &mut Exposure,
            Option<&mut EnvironmentMapLight>,
            Option<&mut DistanceFog>,
            Option<&GlobalTransform>,
        ),
        With<Camera3d>,
    >,
) {
    let precip = precip.as_deref().copied().unwrap_or_default();
    if !lookdev(scenario.0)
        || (!crate::sky::leaves_weather_default(*tod, &weather, &precip) && !*driven)
    {
        return;
    }
    *driven = true;
    let mut a = atmosphere(tod.hour);
    a.fog = weather_fog(a.fog, &precip, a.sky);
    // A lightning pulse lifts the image-based light (`sky::blend_env_keyframes` takes it over
    // once the keyframe blend runs).
    a.sky *= 1.0 + flash.map_or(0.0, |f| f.0);
    let (key_dir, clear_lux, key_color) = a.key();
    let key_lux = clear_lux * key_cloud_scale(key_dir, &weather);
    let lux_step = if weather.cloud_cover > 0.0 {
        KEY_LUX_STEP * clear_lux
    } else {
        0.0
    };
    for (mut light, mut t) in &mut suns {
        if (light.illuminance - key_lux).abs() > lux_step {
            light.illuminance = key_lux;
        }
        if light.color != key_color {
            light.color = key_color;
        }
        let want = Transform::from_translation(key_dir * 500.0).looking_at(Vec3::ZERO, Vec3::Y);
        let moved = (-t.forward().as_vec3()).angle_between(key_dir);
        let write = if tod.auto {
            !moved.is_finite() || moved > KEY_RECOMPUTE_RAD
        } else {
            *t != want
        };
        if write {
            *t = want;
        }
    }
    for (e, mut exposure, env, fog, at) in &mut cams {
        let ev100 = config.ev100.get() + a.ev100_offset;
        if exposure.ev100 != ev100 {
            exposure.ev100 = ev100;
        }
        if let Some(mut env) = env
            && env.intensity != a.sky
        {
            env.intensity = a.sky;
        }
        match (a.fog, fog) {
            (Some(want), fog) => {
                let anchor = at.map_or(0.0, |g| view_anchor(g.translation(), *g.forward()));
                let (start, end) = fog_range(&want, anchor);
                let next = DistanceFog {
                    color: want.color,
                    falloff: FogFalloff::Linear { start, end },
                    ..default()
                };
                match fog {
                    Some(mut f) => {
                        let same = f.color == next.color
                            && matches!(f.falloff, FogFalloff::Linear { start: s, end: x }
                                if s == start && x == end);
                        if !same {
                            *f = next;
                        }
                    }
                    None => {
                        commands.entity(e).insert(next);
                    }
                }
            }
            (None, Some(_)) => {
                commands.entity(e).remove::<DistanceFog>();
            }
            (None, None) => {}
        }
    }
}

/// Writes `atmosphere(hour).night` into the emissive hook uniform of every kit and car material,
/// so windows and lamps light as the hour moves. `surface_hooks(kit_hooks)` stays the static path
/// for verification shots and is never overwritten while the clock rests at noon.
pub fn apply_night_emissive(
    tod: Res<TimeOfDay>,
    scenario: Res<ActiveScenario>,
    mut driven: Local<bool>,
    kit: Option<ResMut<Assets<crate::kit_material::KitMaterial>>>,
    cars: Option<ResMut<Assets<crate::car_material::CarMaterial>>>,
) {
    if !lookdev(scenario.0) || (tod.is_noon() && !tod.auto && !*driven) {
        return;
    }
    *driven = true;
    let night = atmosphere(tod.hour).night;
    if let Some(mut kit) = kit {
        let stale: Vec<_> = kit
            .iter()
            .filter(|(_, m)| m.extension.params.night != night)
            .map(|(id, _)| id)
            .collect();
        for id in stale {
            if let Some(mut m) = kit.get_mut(id) {
                m.extension.params.night = night;
            }
        }
    }
    if let Some(mut cars) = cars {
        let stale: Vec<_> = cars
            .iter()
            .filter(|(_, m)| m.extension.params.night != night)
            .map(|(id, _)| id)
            .collect();
        for id in stale {
            if let Some(mut m) = cars.get_mut(id) {
                m.extension.params.night = night;
            }
        }
    }
}

/// Sets a water material's freeze: the uniform, and the `WATER_FREEZE` variant that reads it (off
/// at 0, so open water keeps the approved shader).
pub fn set_freeze(m: &mut WaterMaterial, f: f32) {
    m.params.freeze = f;
    m.key.freeze = f > 0.0;
}

/// `kit_hooks=freeze`: freezes every water material, the sea with the rivers. Runs only for that
/// verification variant.
fn apply_freeze(config: Res<RenderConfig>, mut water: ResMut<Assets<WaterMaterial>>) {
    let f = water_freeze(config.kit_hooks);
    let ids: Vec<_> = water
        .iter()
        .filter(|(_, m)| m.params.freeze != f || m.params.freeze_sea != 1.0)
        .map(|(id, _)| id)
        .collect();
    for id in ids {
        if let Some(mut m) = water.get_mut(id) {
            set_freeze(&mut m, f);
            m.params.freeze_sea = 1.0;
        }
    }
}

/// `kit_hooks=autumn`: tags each untagged foliage instance with an autumn index. Runs only for
/// that verification variant; MVP instances stay untagged (summer).
fn apply_autumn(
    mut commands: Commands,
    kit: Res<Assets<crate::kit_material::KitMaterial>>,
    untagged: Query<
        (Entity, &MeshMaterial3d<crate::kit_material::KitMaterial>),
        Without<bevy::mesh::MeshTag>,
    >,
) {
    for (e, m) in &untagged {
        let Some(mat) = kit.get(&m.0) else {
            continue;
        };
        if mat.extension.params.flags & crate::kit_material::FLAG_FOLIAGE != 0 {
            let i = (crate::config::unit_hash(e.to_bits()) * 2.0) as usize;
            commands
                .entity(e)
                .insert(bevy::mesh::MeshTag::new(SEASON_AUTUMN[i.min(1)]));
        }
    }
}

pub struct HooksPlugin {
    pub hooks: KitHooks,
}

impl Plugin for HooksPlugin {
    fn build(&self, app: &mut App) {
        let hooks = self.hooks;
        app.insert_resource(TimeOfDay::for_hooks(hooks))
            .init_resource::<crate::precip::Precipitation>()
            .init_resource::<crate::precip::BaseCover>()
            .init_resource::<ReducedMotionMirror>()
            .init_resource::<LightningFlash>()
            .insert_resource(WeatherFrame {
                wind_xz_mps: DEFAULT_CLOUD_WIND,
                ..default()
            })
            .add_systems(
                Update,
                (
                    advance_weather,
                    advance_time_of_day,
                    advance_lightning,
                    apply_time_of_day,
                    crate::sky::blend_env_keyframes,
                    apply_night_emissive,
                )
                    .chain(),
            )
            .add_systems(
                Update,
                apply_freeze.run_if(move || hooks == KitHooks::Freeze),
            )
            .add_systems(
                Update,
                apply_autumn.run_if(move || hooks == KitHooks::Autumn),
            )
            .add_plugins(crate::season::SeasonPlugin { hooks });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_surface_takes_the_stronger_of_static_and_live() {
        let live = Vec4::new(0.6, 0.3, 0.9, 0.0);
        assert_eq!(live_surface(0.0, 0.0, live, false), (0.6, 0.3));
        assert_eq!(
            live_surface(1.0, 0.0, live, false),
            (1.0, 0.3),
            "kit_hooks=snow"
        );
        assert_eq!(
            live_surface(0.0, 1.0, live, false),
            (0.6, 1.0),
            "kit_hooks=wet"
        );
        assert_eq!(live_surface(0.2, 0.1, Vec4::ZERO, false), (0.2, 0.1));
        assert_eq!(
            live_surface(0.0, 0.0, live, true),
            (0.0, 0.0),
            "sheltered: no live surface"
        );
        assert_eq!(
            live_surface(1.0, 1.0, live, true),
            (1.0, 1.0),
            "a sheltered slot keeps its static verification values"
        );
        let src = include_str!("hooks.wesl");
        let f = &src[src.find("fn live(").expect("hooks.wesl live")..];
        let body = &f[..f.find("\n}").unwrap()];
        for needle in [
            "max(snow, surface.x)",
            "max(wetness, surface.y)",
            "if (sheltered) {",
        ] {
            assert!(body.contains(needle), "hooks.wesl live: {needle}");
        }
    }

    /// The noon row is the look-dev rig `scene::setup` spawns, bit for bit.
    #[test]
    fn noon_is_the_lookdev_rig() {
        let a = atmosphere(NOON);
        assert_eq!(a.sun_dir, KIT_SUN_DIR.normalize());
        let shine = crate::lighting::sun_transform().forward().as_vec3();
        assert!(shine.dot(-a.sun_dir) > 0.9999);
        assert_eq!(a.sun_lux, NOON_SUN_LUX);
        assert_eq!(a.sun_color, Color::WHITE);
        assert_eq!(a.sky, IBL_INTENSITY);
        assert_eq!(a.fog, None);
        assert_eq!(a.ev100_offset, 0.0);
        assert_eq!(a.night, 0.0);
        assert!(TimeOfDay::default().is_noon());
        assert!(TimeOfDay::for_hooks(KitHooks::None).is_noon());
    }

    /// The MVP default drives every hook to its neutral value.
    #[test]
    fn mvp_defaults_are_neutral() {
        assert_eq!(RenderConfig::default().kit_hooks, KitHooks::None);
        assert_eq!(surface_hooks(KitHooks::None), [0.0; 3]);
        assert_eq!(water_freeze(KitHooks::None), 0.0);
        assert_eq!(crate::water::WaterParams::default().freeze, 0.0);
        let open = crate::water::WaterKey::for_tier(crate::post::QualityTier::High);
        assert!(!open.freeze);
        assert!(!format!("{:?}", open.defs()).contains("WATER_FREEZE"));
        let frozen = crate::water::WaterKey {
            freeze: true,
            ..open
        };
        assert!(format!("{:?}", frozen.defs()).contains("WATER_FREEZE"));
    }

    #[test]
    fn dusk_is_low_warm_dim_and_partly_night() {
        let a = atmosphere(DUSK);
        assert!(a.sun_dir.y > 0.0 && a.sun_dir.y < 0.1, "{:?}", a.sun_dir);
        assert!(a.sun_lux < NOON_SUN_LUX / 3.0);
        // The sun is still up at DUSK, so no horizon fog yet (it starts with the sun half set).
        assert!(a.fog.is_none() && a.ev100_offset < 0.0);
        assert!(a.night > 0.2 && a.night < 0.8, "{}", a.night);
        assert_eq!(surface_hooks(KitHooks::Dusk)[2], a.night);
        assert!(!TimeOfDay::for_hooks(KitHooks::Dusk).is_noon());
        assert_eq!(water_freeze(KitHooks::Freeze), 1.0);
    }

    /// Every hour of the day on a 0.01 h step.
    fn day_hours() -> impl Iterator<Item = f32> {
        (0..2400).map(|i| i as f32 * 0.01)
    }

    /// Owner 2026-12-08: fog only in the sunrise and sunset windows, gone by full night.
    #[test]
    fn fog_shows_only_around_sunrise_and_sunset() {
        for h in day_hours() {
            let fogged = atmosphere(h).fog.is_some();
            let window = (5.0..8.0).contains(&h) || (16.0..19.0).contains(&h);
            assert!(!fogged || window, "fog at {h}");
        }
        for h in [0.0, 2.0, 4.0, 4.9, 19.0, 21.5, 23.0, 9.0, 12.0, 15.0] {
            assert_eq!(atmosphere(h).fog, None, "{h}");
        }
        assert!(atmosphere(18.0).fog.is_some() && atmosphere(6.0).fog.is_some());
    }

    /// Nothing within editing range hazes at any hour: the fog is clear to at least 1,500 m from
    /// the camera before the view-distance anchor moves it further out.
    #[test]
    fn fog_starts_at_least_1500_m_out_at_every_hour() {
        for h in day_hours() {
            if let Some(f) = atmosphere(h).fog {
                assert!(f.start >= 1500.0, "{h}: {}", f.start);
                assert!(f.end >= f.start + 2000.0, "{h}: {} {}", f.start, f.end);
                let (s, e) = fog_range(&f, 2500.0);
                assert_eq!((s, e), (f.start + 2500.0, f.end + 2500.0));
                assert_eq!(fog_range(&f, f32::NAN), (f.start, f.end));
            }
        }
    }

    /// The fog's last trace after sunset is a cool dark blue, never orange; at sunset it is warm.
    /// Owner 2026-12-10: none while the sun's centre is above the horizon.
    #[test]
    fn no_horizon_fog_before_the_sun_is_half_set() {
        for h in day_hours() {
            if sun_arc(h).1 > 0.03 {
                assert_eq!(atmosphere(h).fog, None, "{h}");
            }
        }
    }

    /// The fog's last trace after sunset is a cool dark blue, never orange; at sunset it is warm.
    #[test]
    fn residual_night_fog_is_cool_dark_blue() {
        for h in day_hours() {
            let a = atmosphere(h);
            let Some(f) = a.fog else { continue };
            let c = f.color.to_linear();
            if a.sun_dir.y < -0.09 {
                assert!(c.blue > c.red && c.blue > c.green, "{h}: {c:?}");
                assert!(c.blue < 0.1, "{h}: {c:?}");
            }
        }
        let dusk = atmosphere(18.0).fog.unwrap().color.to_linear();
        assert!(dusk.red > dusk.blue, "{dusk:?}");
    }

    /// Owner 2026-12-08: the night exposure opens about 1.5 stops (was 2.5), and the ground keeps an
    /// ambient floor.
    #[test]
    fn night_exposure_and_ambient_floor_keep_the_map_readable() {
        for h in day_hours() {
            let a = atmosphere(h);
            assert!(a.ev100_offset >= -1.6, "{h}: {}", a.ev100_offset);
            let floor = IBL_INTENSITY * NIGHT_SKY_FLOOR * crate::sky::env_gain(h);
            assert!(a.sky >= floor * 0.999, "{h}: {} < {floor}", a.sky);
        }
        assert_eq!(atmosphere(0.0).ev100_offset, NIGHT_EV100_OFFSET);
    }

    /// The anchor is the distance along the view ray to the ground, clamped at the shallowest
    /// orbit pitch for a ray at or above the horizon.
    #[test]
    fn view_anchor_follows_the_view_ray_to_the_ground() {
        let down = Vec3::new(0.0, -1.0, -1.0).normalize();
        let d = view_anchor(Vec3::new(0.0, 100.0, 0.0), down);
        assert!((d - 100.0 * std::f32::consts::SQRT_2).abs() < 1e-3, "{d}");
        let flat = view_anchor(Vec3::new(0.0, 14.0, 0.0), Vec3::NEG_Z);
        assert!((flat - 100.0).abs() < 1e-3, "{flat}");
        assert_eq!(view_anchor(Vec3::new(0.0, -5.0, 0.0), down), 0.0);
    }

    fn running(hour: f32, speed: DaySpeed) -> TimeOfDay {
        TimeOfDay {
            hour,
            auto: true,
            speed,
        }
    }

    #[test]
    fn advance_wraps_past_24() {
        let mut t = running(23.5, DaySpeed::Min1);
        t.advance(2.5);
        assert!((t.hour - 0.5).abs() < 1e-4, "{}", t.hour);
        let mut t = running(0.0, DaySpeed::Min1);
        t.advance(60.0);
        assert!(t.hour < 1e-4 || (24.0 - t.hour) < 1e-4, "{}", t.hour);
        assert!((0.0..24.0).contains(&t.hour));
    }

    #[test]
    fn advance_ignores_non_finite_and_negative_dt() {
        for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -5.0, 0.0] {
            let mut t = running(10.0, DaySpeed::Min5);
            t.advance(dt);
            assert_eq!(t.hour, 10.0, "dt {dt}");
        }
        let mut held = TimeOfDay {
            auto: false,
            ..running(10.0, DaySpeed::Min5)
        };
        held.advance(30.0);
        assert_eq!(held.hour, 10.0);
        let mut off = running(10.0, DaySpeed::Off);
        off.advance(30.0);
        assert_eq!(off.hour, 10.0);
    }

    #[test]
    fn set_hour_wraps_negative_and_rejects_nan() {
        let mut t = TimeOfDay::default();
        t.set_hour(-1.0);
        assert!((t.hour - 23.0).abs() < 1e-5);
        t.set_hour(25.5);
        assert!((t.hour - 1.5).abs() < 1e-5);
        t.set_hour(24.0);
        assert_eq!(t.hour, 0.0);
        t.set_hour(-1e-9);
        assert!((0.0..24.0).contains(&t.hour), "{}", t.hour);
        t.set_hour(7.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            t.set_hour(bad);
            assert_eq!(t.hour, 7.0);
        }
    }

    #[test]
    fn speed_day_seconds_are_60_300_1200_and_none_for_off() {
        assert_eq!(DaySpeed::Off.day_seconds(), None);
        assert_eq!(DaySpeed::Min1.day_seconds(), Some(60.0));
        assert_eq!(DaySpeed::Min5.day_seconds(), Some(300.0));
        assert_eq!(DaySpeed::Min20.day_seconds(), Some(1200.0));
        assert_eq!(DaySpeed::default(), DaySpeed::Off);
    }

    #[test]
    fn noon_atmosphere_is_unchanged_with_default_time_of_day() {
        let t = TimeOfDay::default();
        assert_eq!((t.hour, t.auto, t.speed), (NOON, false, DaySpeed::Off));
        let a = atmosphere(t.hour);
        assert_eq!(a.sun_dir, KIT_SUN_DIR.normalize());
        assert_eq!(a.sun_lux, NOON_SUN_LUX);
        assert_eq!(a.sun_color, Color::WHITE);
        assert_eq!(a.sky, IBL_INTENSITY);
        assert_eq!(a.fog, None);
        assert_eq!(a.ev100_offset, 0.0);
        assert_eq!(a.night, 0.0);
        assert_eq!(a.star, 0.0);
        let (dir, lux, color) = a.key();
        assert_eq!((dir, lux, color), (a.sun_dir, NOON_SUN_LUX, Color::WHITE));
    }

    #[test]
    fn moon_is_up_at_midnight_and_below_horizon_at_noon() {
        let night = atmosphere(0.0);
        assert!(night.moon_dir.y > 0.5, "{:?}", night.moon_dir);
        assert!(night.moon_lux > 0.9 * MOON_LUX_PEAK, "{}", night.moon_lux);
        assert!(night.sun_dir.y < 0.0 && night.sun_lux == 0.0);
        assert_eq!(night.star, 1.0);
        assert!((night.moon_dir.length() - 1.0).abs() < 1e-5);
        let day = atmosphere(NOON);
        assert!(day.moon_dir.y < 0.0, "{:?}", day.moon_dir);
        assert_eq!(day.moon_lux, 0.0);
    }

    #[test]
    fn key_light_lux_has_a_minimum_between_sun_and_moon() {
        const STEPS: usize = 2400;
        let key: Vec<(f32, f32, f32)> = (0..STEPS)
            .map(|i| {
                let h = i as f32 * 0.01;
                let a = atmosphere(h);
                (h, a.key().1, a.sun_dir.y)
            })
            .collect();
        let max_step = (0..STEPS)
            .map(|i| (key[i].1 - key[(i + 1) % STEPS].1).abs())
            .fold(0.0_f32, f32::max);
        assert!(max_step < 0.05 * NOON_SUN_LUX, "lux jump {max_step}");
        let minima: Vec<usize> = (0..STEPS)
            .filter(|&i| {
                let (prev, next) = (key[(i + STEPS - 1) % STEPS].1, key[(i + 1) % STEPS].1);
                key[i].1 < prev && key[i].1 <= next
            })
            .collect();
        assert_eq!(minima.len(), 2, "{minima:?}");
        let crossings: Vec<f32> = (0..STEPS)
            .filter(|&i| {
                key[i].2 <= 0.0 && key[(i + 1) % STEPS].2 > 0.0
                    || key[i].2 > 0.0 && key[(i + 1) % STEPS].2 <= 0.0
            })
            .map(|i| key[i].0)
            .collect();
        assert_eq!(crossings.len(), 2, "{crossings:?}");
        for c in crossings {
            assert!(
                minima.iter().any(|&m| {
                    let d = (key[m].0 - c).abs();
                    d.min(24.0 - d) < 1.0
                }),
                "no minimum within 1 h of the crossing at {c}: {minima:?}"
            );
        }
        for &m in &minima {
            assert!(key[m].1 < 0.001 * NOON_SUN_LUX, "{}", key[m].1);
        }
    }

    /// A rig that runs `apply_time_of_day` for real under `weather`, with a camera at a known
    /// world position holding sentinel exposure and sky values.
    fn weather_rig(hour: f32, weather: crate::weather::WeatherFrame) -> (App, Entity, Entity) {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .insert_resource(ActiveScenario(Scenario::Kit))
            .insert_resource(RenderConfig::default())
            .add_plugins(HooksPlugin {
                hooks: KitHooks::None,
            })
            .insert_resource(TimeOfDay {
                hour,
                ..TimeOfDay::default()
            })
            .insert_resource(weather);
        let sun = app
            .world_mut()
            .spawn((
                DirectionalLight {
                    illuminance: 1234.0,
                    ..default()
                },
                Transform::default(),
            ))
            .id();
        let cam = app
            .world_mut()
            .spawn((
                Camera3d::default(),
                Exposure { ev100: 3.0 },
                EnvironmentMapLight {
                    intensity: 7.0,
                    ..default()
                },
                GlobalTransform::from_translation(Vec3::new(40.0, 2.0, -25.0)),
            ))
            .id();
        app.update();
        app.update();
        (app, sun, cam)
    }

    #[test]
    fn weather_fog_is_the_hours_fog_when_clear() {
        let clear = crate::precip::Precipitation::default();
        for h in day_hours() {
            let a = atmosphere(h);
            assert_eq!(weather_fog(a.fog, &clear, a.sky), a.fog, "{h}");
        }
    }

    fn precip(rain: f32, snow: f32, fog: f32, storm: f32) -> crate::precip::Precipitation {
        crate::precip::Precipitation {
            rain,
            snow,
            fog,
            storm,
            ..default()
        }
    }

    /// The default play camera (`hex_play::play`, (14, 95, 125) toward (14, 0, 16)): the view
    /// anchor, and how far past it the ground at the top of a 45° frame lies (slant, as fog
    /// measures it).
    fn play_camera_reach() -> (f32, f32) {
        let pos = Vec3::new(14.0, 95.0, 125.0);
        let fwd = (Vec3::new(14.0, 0.0, 16.0) - pos).normalize();
        let anchor = view_anchor(pos, fwd);
        let top = Quat::from_axis_angle(fwd.cross(Vec3::Y).normalize(), 22.5f32.to_radians()) * fwd;
        let far = pos.y / -top.y;
        (anchor, far - anchor)
    }

    /// Rain and snow alone keep the horizon band (clear to 1,500 m past the view anchor, PQ5).
    #[test]
    fn rain_and_snow_fog_keeps_the_horizon_start() {
        for p in [
            precip(1.0, 0.0, 0.0, 0.0),
            precip(0.0, 1.0, 0.0, 0.0),
            precip(0.4, 0.7, 0.0, 0.0),
        ] {
            for h in day_hours().step_by(25) {
                let a = atmosphere(h);
                let f = weather_fog(a.fog, &p, a.sky).expect("weather fogs the horizon");
                assert_eq!(f.start, FOG_START, "{h}");
                assert!(f.end > f.start + 500.0, "{h}: {} {}", f.start, f.end);
            }
        }
    }

    /// Owner PQ-E O1 (2026-12-21): the fog dial and storms bring the start in so weather fog reads
    /// over a play-size world. The view anchor itself stays clear, so the near half of the view
    /// never fogs, and the start never leaves the horizon band's.
    #[test]
    fn fog_dial_brings_the_start_in_to_the_view_anchor() {
        let mut last = (FOG_START, f32::INFINITY);
        for i in 0..=20 {
            let dial = i as f32 / 20.0;
            for h in day_hours().step_by(25) {
                let a = atmosphere(h);
                let Some(f) = weather_fog(a.fog, &precip(0.0, 0.0, dial, 0.0), a.sky) else {
                    assert_eq!(dial, 0.0);
                    continue;
                };
                assert!((0.0..=FOG_START).contains(&f.start), "{dial}: {}", f.start);
                assert!(f.end > f.start + 150.0, "{dial}: {} {}", f.start, f.end);
                assert_eq!(fog_share(&f, 0.0), 0.0, "{dial}: the anchor stays clear");
                let alpha = f.color.alpha();
                assert!(alpha > 0.0 && alpha <= 1.0, "{alpha}");
                if h == NOON {
                    assert!(f.start <= last.0 && f.end <= last.1, "{dial}: monotonic");
                    last = (f.start, f.end);
                }
            }
        }
        let noon = |p| weather_fog(None, &p, atmosphere(NOON).sky).unwrap();
        assert_eq!(noon(precip(0.0, 0.0, WEATHER_FOG_NEAR_AT, 0.0)).start, 0.0);
        // A trace of fog is the horizon band, so the dial has no jump at 0.
        let trace = noon(precip(0.0, 0.0, 0.01, 0.0));
        assert!(
            trace.start > 0.95 * FOG_START && trace.end > 3000.0,
            "{trace:?}"
        );
    }

    /// At the default play camera fog 0.6 reads at the far edge of the frame without swallowing
    /// it, the near half stays clear, and a storm greys it more than fog 0.6.
    #[test]
    fn weather_fog_reads_at_play_distance() {
        let (anchor, past) = play_camera_reach();
        assert!((130.0..160.0).contains(&anchor), "{anchor}");
        assert!((120.0..220.0).contains(&past), "{past}");
        let noon = |p| weather_fog(None, &p, atmosphere(NOON).sky).unwrap();
        let fog = noon(precip(0.0, 0.0, 0.6, 0.0));
        let storm = noon(precip(0.0, 0.0, 0.0, 1.0));
        let far = fog_share(&fog, past);
        assert!((0.15..0.4).contains(&far), "fog 0.6 at the far edge: {far}");
        assert!(fog_share(&storm, past) > far + 0.05, "storm greys more");
        assert!(fog_share(&noon(precip(0.0, 0.0, 1.0, 0.0)), past) < 0.6);
        // Clear weather and rain alone leave the play frame untouched.
        let rain = noon(precip(1.0, 0.0, 0.0, 0.0));
        assert_eq!(fog_share(&rain, past), 0.0);
        assert_eq!(weather_fog(None, &precip(0.0, 0.0, 0.0, 0.0), 1.0), None);
        // The far orbit (2,500 m) moves the whole range out with its anchor, as for the hour's fog.
        let (s, e) = fog_range(&fog, 2500.0);
        assert_eq!((s, e), (fog.start + 2500.0, fog.end + 2500.0));
    }

    /// A storm's fog is darker than fog 0.6's grey, so it never glows over the storm-dimmed land.
    #[test]
    fn storm_fog_is_darker_than_plain_fog() {
        let sky = atmosphere(NOON).sky;
        let lum = |c: Color| {
            let l = c.to_linear();
            l.red + l.green + l.blue
        };
        let fog = weather_fog(None, &precip(0.0, 0.0, 0.6, 0.0), sky).unwrap();
        let storm = weather_fog(None, &precip(0.0, 0.0, 0.0, 1.0), sky).unwrap();
        assert!(lum(storm.color) < 0.6 * lum(fog.color), "{storm:?} {fog:?}");
    }

    #[test]
    fn weather_fog_stays_dark_at_night() {
        let p = crate::precip::Precipitation {
            fog: 1.0,
            ..default()
        };
        let day = weather_fog(None, &p, atmosphere(NOON).sky).unwrap();
        let night = weather_fog(None, &p, atmosphere(0.0).sky).unwrap();
        let lum = |c: Color| {
            let l = c.to_linear();
            l.red + l.green + l.blue
        };
        assert!(
            lum(night.color) < 0.35 * lum(day.color),
            "{:?} {:?}",
            night.color,
            day.color
        );
        let dusk = atmosphere(18.0);
        let both = weather_fog(dusk.fog, &p, dusk.sky).unwrap();
        assert!(both.start >= 0.0 && fog_share(&both, 0.0) == 0.0);
    }

    #[test]
    fn weather_fog_applies_at_untouched_noon_with_clear_clouds() {
        let (mut app, _, cam) = weather_rig(NOON, crate::weather::WeatherFrame::default());
        assert!(
            app.world().get::<DistanceFog>(cam).is_none(),
            "clear noon: no fog"
        );
        app.insert_resource(crate::precip::Precipitation {
            fog: 1.0,
            ..default()
        });
        app.update();
        app.update();
        let fog = app
            .world()
            .get::<DistanceFog>(cam)
            .expect("weather fog at noon");
        let FogFalloff::Linear { start, .. } = fog.falloff else {
            panic!("linear falloff");
        };
        // Fog 1.0 starts at the view anchor: the rig's level camera 2 m up sees the ground at
        // 2 / 0.14 m.
        let anchor = view_anchor(Vec3::new(40.0, 2.0, -25.0), Vec3::NEG_Z);
        assert!((start - anchor).abs() < 1e-3, "{start} {anchor}");
    }

    /// Rising edges of the flash envelope (a pulse begins) over `secs` at the fixed 60 Hz step.
    fn flash_edges(storm: f32, seed: u32, secs: f32) -> (Vec<f32>, f32) {
        let (mut edges, mut peak, mut prev) = (vec![], 0.0f32, 0.0f32);
        for i in 0..(secs * 60.0) as u32 {
            let t = i as f32 / 60.0;
            let f = lightning_flash(t, storm, seed);
            assert!((0.0..=1.0).contains(&f), "{t}: {f}");
            if f > 0.0 && prev == 0.0 {
                edges.push(t);
            }
            peak = peak.max(f);
            prev = f;
        }
        (edges, peak)
    }

    #[test]
    fn lightning_is_single_pulses_at_least_eight_seconds_apart() {
        for seed in [0, 1, 0xdead_beef] {
            let (edges, peak) = flash_edges(1.0, seed, 3600.0);
            assert!(edges.len() > 30, "a full storm flashes: {}", edges.len());
            for w in edges.windows(2) {
                assert!(w[1] - w[0] >= LIGHTNING_MIN_GAP_SECS, "{w:?}");
            }
            assert!(peak <= 1.0 && peak > 0.5, "{peak}");
            assert!(peak * LIGHTNING_MAX_BOOST <= LIGHTNING_MAX_BOOST);
            let (light, _) = flash_edges(0.3, seed, 3600.0);
            assert!(light.len() < edges.len(), "a light storm flashes less");
        }
        let (none, peak) = flash_edges(0.0, 7, 3600.0);
        assert!(none.is_empty() && peak == 0.0);
        // One pulse is a single rise and fall: within a pulse the envelope never dips and rises.
        let mut rising = true;
        let mut prev = 0.0;
        for i in 0..(600 * 60) {
            let f = lightning_flash(i as f32 / 60.0, 1.0, 3);
            if f == 0.0 {
                rising = true;
            } else if f < prev {
                rising = false;
            } else {
                assert!(
                    rising || f == prev,
                    "a double flicker at {}",
                    i as f32 / 60.0
                );
            }
            prev = f;
        }
    }

    #[test]
    fn lightning_is_off_under_reduced_motion() {
        let storm = crate::precip::Precipitation {
            storm: 1.0,
            ..default()
        };
        let peak = |p: &crate::precip::Precipitation, reduced: bool| {
            (0..3600 * 60)
                .map(|i| lightning_boost(i as f32 / 60.0, p, reduced))
                .fold(0.0f32, f32::max)
        };
        assert!(peak(&storm, false) > 0.0);
        assert!(peak(&storm, false) <= LIGHTNING_MAX_BOOST);
        assert_eq!(peak(&storm, true), 0.0, "reduced motion");
        let off = crate::precip::Precipitation {
            lightning: false,
            ..storm
        };
        assert_eq!(peak(&off, false), 0.0, "switched off");
    }

    #[test]
    fn lightning_replays_on_the_fixed_clock() {
        for i in 0..20_000 {
            let t = i as f32 / 60.0;
            assert_eq!(lightning_flash(t, 0.8, 5), lightning_flash(t, 0.8, 5));
        }
    }

    /// What a frame of `apply_time_of_day` left on the rig.
    fn lit(app: &App, sun: Entity, cam: Entity) -> (f32, Color, Transform, f32, f32) {
        let w = app.world();
        let l = w.get::<DirectionalLight>(sun).unwrap();
        (
            l.illuminance,
            l.color,
            *w.get::<Transform>(sun).unwrap(),
            w.get::<Exposure>(cam).unwrap().ev100,
            w.get::<EnvironmentMapLight>(cam).unwrap().intensity,
        )
    }

    #[test]
    fn cloud_occlusion_only_scales_key_lux() {
        use crate::weather::WeatherFrame;
        let overcast = WeatherFrame {
            cloud_cover: 1.0,
            ..default()
        };
        for hour in [10.0, NOON] {
            let (clear_app, sun, cam) = weather_rig(hour, WeatherFrame::default());
            let (clear_lux, clear_color, clear_t, clear_ev, clear_sky) = lit(&clear_app, sun, cam);
            let (app, sun, cam) = weather_rig(hour, overcast);
            let (lux, color, t, ev, sky) = lit(&app, sun, cam);
            let a = atmosphere(hour);
            assert!(
                lux < a.key().1 && lux >= a.key().1 * (1.0 - KEY_GLOBAL_DIM) * 0.999,
                "hour {hour}: overcast lux {lux} against clear {clear_lux}"
            );
            assert!(lux >= 0.0 && lux.is_finite());
            assert_eq!(color, a.key().2, "hour {hour}: colour is the key's");
            assert!((-t.forward().as_vec3()).angle_between(a.key().0) < 1e-4);
            assert_eq!(ev, RenderConfig::default().ev100.get() + a.ev100_offset);
            assert_eq!(sky, a.sky, "ambient is not occluded");
            assert!(lux > 0.0, "some direct light leaks through: {lux}");
            if hour == NOON {
                // Clear noon is the untouched default: the rig keeps its values.
                assert_eq!((clear_lux, clear_ev, clear_sky), (1234.0, 3.0, 7.0));
                continue;
            }
            assert_eq!((clear_color, clear_ev, clear_sky), (color, ev, sky));
            assert_eq!(clear_t.rotation, t.rotation, "direction is unchanged");
            assert_eq!(
                clear_lux,
                a.key().1,
                "the clear path is the key's exact lux"
            );
        }
    }

    /// The global dimming samples a fixed world point, never a camera: the lux is the same wherever
    /// the camera is (or is not, during warmup), and clearing the clouds restores the exact lux.
    #[test]
    fn global_key_dimming_ignores_the_camera_and_clear_restores_exact_lux() {
        use crate::weather::WeatherFrame;
        let frame = WeatherFrame {
            cloud_cover: 0.5,
            cloud_offset_xz: Vec2::new(31.0, -17.0),
            ..default()
        };
        let lux_with_camera_at = |at: Vec3| {
            let (mut app, sun, cam) = weather_rig(10.0, frame);
            app.world_mut()
                .entity_mut(cam)
                .insert(GlobalTransform::from_translation(at));
            app.update();
            lit(&app, sun, cam).0
        };
        let reference = lux_with_camera_at(Vec3::new(40.0, 2.0, -25.0));
        for at in [
            Vec3::new(-900.0, 2.0, 700.0),
            Vec3::new(300.0, 1800.0, -200.0),
            Vec3::new(5000.0, 90.0, 5000.0),
            Vec3::ZERO,
        ] {
            assert_eq!(lux_with_camera_at(at), reference, "camera at {at}");
        }
        let clear_lux = atmosphere(10.0).key().1;
        assert!(reference < clear_lux, "clouds dim: {reference}");
        assert!(
            reference > 0.6 * clear_lux,
            "global dimming is modest: {reference}"
        );
        let (mut app, sun, cam) = weather_rig(10.0, frame);
        app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = 0.0;
        app.update();
        assert_eq!(
            lit(&app, sun, cam).0,
            clear_lux,
            "clearing restores the exact clear lux"
        );
        let (mut app, sun, cam) = weather_rig(NOON, frame);
        app.world_mut().resource_mut::<WeatherFrame>().cloud_cover = 0.0;
        app.update();
        assert_eq!(
            lit(&app, sun, cam).0,
            NOON_SUN_LUX,
            "also at the untouched noon"
        );
    }

    /// A receiver on a light already dimmed globally ends at the stronger of the two dimmings.
    #[test]
    fn receivers_take_the_stronger_of_global_and_local_dimming() {
        for global in [0.0, 0.1, KEY_GLOBAL_DIM] {
            for local in [0.0, 0.05, 0.2, 0.5, 1.0] {
                let got = (1.0 - global) * receiver_residual_scale(local, global);
                let want = 1.0 - f32::max(local, global);
                assert!(
                    (got - want).abs() < 1e-6,
                    "global {global} local {local}: {got}"
                );
            }
        }
        assert_eq!(
            receiver_residual_scale(0.3, 0.0),
            0.7,
            "clear light: just the local shade"
        );
        assert_eq!(
            receiver_residual_scale(0.1, 0.3),
            1.0,
            "local under global adds nothing"
        );
        assert_eq!(receiver_residual_scale(0.5, 1.0), 1.0);
    }

    #[test]
    fn clouds_drift_with_game_time_and_hold_when_it_pauses() {
        use crate::weather::WeatherFrame;
        use bevy::time::Virtual;
        let (mut app, _, _) = weather_rig(
            10.0,
            WeatherFrame {
                cloud_cover: 0.5,
                wind_xz_mps: Vec2::new(8.0, -4.0),
                ..default()
            },
        );
        let at = |app: &App| app.world().resource::<WeatherFrame>().cloud_offset_xz;
        let start = at(&app);
        app.update();
        let moved = at(&app);
        assert!(moved != start, "game time carries the clouds: {moved}");
        app.world_mut().resource_mut::<Time<Virtual>>().pause();
        app.update();
        let held = at(&app);
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(at(&app), held, "a paused clock holds the clouds");
        // Moving the hour never moves the clouds.
        app.world_mut().resource_mut::<Time<Virtual>>().unpause();
        app.world_mut().resource_mut::<TimeOfDay>().set_hour(15.0);
        let calm = WeatherFrame {
            wind_xz_mps: Vec2::ZERO,
            ..*app.world().resource::<WeatherFrame>()
        };
        *app.world_mut().resource_mut::<WeatherFrame>() = calm;
        let before = at(&app);
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(at(&app), before);
        let clear = WeatherFrame::default();
        assert_eq!(key_cloud_scale(Vec3::Y, &clear), 1.0);
    }

    #[test]
    fn key_is_the_sun_by_day_and_the_moon_at_night() {
        let day = atmosphere(10.0);
        assert_eq!(day.key().0, day.sun_dir);
        let night = atmosphere(1.0);
        assert_eq!(night.key().0, night.moon_dir);
        assert_eq!(night.key().2, night.moon_color);
    }
}
