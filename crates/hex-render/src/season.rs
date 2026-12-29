//! The season's visuals (P5, PRD §9.4): the foliage and grass tint index, seasonal blossom, the
//! surface snow cover and frozen rivers, all from [`Season`] (`crate::wind`).
//!
//! Summer writes nothing: no tag, no snow, no freeze, so every summer pixel is the MVP look. A
//! season change moves only uniforms, storage buffers and instance tags, except the rivers' ice,
//! the `WATER_FREEZE` pipeline variant that hex-play's season warm-up keeps compiled before a
//! change can ask for it.
use bevy::{mesh::MeshTag, prelude::*};

use crate::{
    config::KitHooks,
    hooks::{
        GRASS_AUTUMN, GRASS_WINTER, SEASON_AUTUMN, SEASON_AUTUMN_STRAW, SEASON_SPRING,
        SEASON_SUMMER, SEASON_WINTER, SEASON_WINTER_EVERGREEN, SEASON_WINTER_STRAW, set_freeze,
    },
    kit_material::{
        FLAG_ANIMAL, FLAG_EVERGREEN, FLAG_FOLIAGE, FLAG_STRAW, FLAG_WINTER_STRAW, KitMaterial,
    },
    surface_weather::SurfaceWeather,
    water::{WaterMaterial, WaterSurface},
    wind::Season,
};

/// The snow the winter season lays on the surface (`SurfaceWeather::season_snow`) by default: most
/// up-facing ground white, with the masks' R capacity still showing through where it is low.
pub const WINTER_SNOW: f32 = 0.85;
/// How much of a blade the lying snow buries at full cover, by default (`GrassParams::press`).
pub const GRASS_PRESS: f32 = 0.8;

/// The season's review dials (owner Q6, 2026-12-20): the winter snow cover, how far snow presses
/// the grass down and how strongly the season tints foliage and grass. Set by `snow_cover=`,
/// `grass_press=` and `season_tint=` and the `set_season_look` command; session state, never saved,
/// and separate from the season itself. Changing one moves only uniforms, never a pipeline.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SeasonLook {
    /// The snow winter lays (`SurfaceWeather::season_snow`), 0..1.
    pub snow_cover: f32,
    /// The share of a blade full snow buries, 0..1.
    pub grass_press: f32,
    /// The season tint's strength: 0 leaves every season's colours as summer's, 1 the authored
    /// tint, up to 2 doubles its departure from summer.
    pub tint: f32,
}

impl Default for SeasonLook {
    fn default() -> Self {
        Self {
            snow_cover: WINTER_SNOW,
            grass_press: GRASS_PRESS,
            tint: 1.0,
        }
    }
}

impl SeasonLook {
    /// Each dial clamped to its range; a non-finite value keeps the current one.
    pub fn with(
        mut self,
        snow_cover: Option<f32>,
        grass_press: Option<f32>,
        tint: Option<f32>,
    ) -> Self {
        let set = |v: Option<f32>, cur: f32, hi: f32| match v {
            Some(v) if v.is_finite() => v.clamp(0.0, hi),
            _ => cur,
        };
        self.snow_cover = set(snow_cover, self.snow_cover, 1.0);
        self.grass_press = set(grass_press, self.grass_press, 1.0);
        self.tint = set(tint, self.tint, 2.0);
        self
    }
}

/// The cell (m) the autumn split hashes on: every part of one tree or bush falls in one cell, and a
/// settled record and the entity it replaced, a fraction of a millimetre apart, agree.
const AUTUMN_CELL: f32 = 1.5;

/// The season index (`MeshTag`, `hooks.wesl` `season_tint`) of a foliage instance at world `xz`.
/// Summer is 0, the untagged look. Autumn splits deciduous foliage between early and late by place
/// (not by entity, so a part keeps its colour when its tile settles into the instanced path), and
/// conifers stay green until winter dulls them.
pub fn foliage_index(season: Season, evergreen: bool, xz: Vec2) -> u32 {
    match (season, evergreen) {
        (Season::Summer, _) | (Season::Spring | Season::Autumn, true) => SEASON_SUMMER,
        (Season::Spring, false) => SEASON_SPRING,
        (Season::Autumn, false) => SEASON_AUTUMN[(place_hash(xz) * 2.0) as usize % 2],
        (Season::Winter, false) => SEASON_WINTER,
        (Season::Winter, true) => SEASON_WINTER_EVERGREEN,
    }
}

/// 0..1 from the [`AUTUMN_CELL`] cell holding `xz`, offset half a cell so a part placed on a whole
/// metre (a hero tree at a tile centre) never sits on a cell edge.
fn place_hash(xz: Vec2) -> f32 {
    let c = (xz / AUTUMN_CELL + Vec2::splat(0.5)).floor();
    let bits = ((c.x as i32 as u32 as u64) << 32) | (c.y as i32 as u32 as u64);
    crate::config::unit_hash(bits ^ 0x5ea5_0a17_0000_0000)
}

/// The grass's season index (its group's tag, `hooks.wesl` `season_tint`).
pub fn grass_index(season: Season) -> u32 {
    match season {
        Season::Spring => SEASON_SPRING,
        Season::Summer => SEASON_SUMMER,
        Season::Autumn => GRASS_AUTUMN,
        Season::Winter => GRASS_WINTER,
    }
}

/// CPU twin of `hooks.wesl` `blossom_shown`: blossom shows in summer and spring.
pub fn blossom_shown(index: u32) -> bool {
    index == SEASON_SUMMER || index == SEASON_SPRING
}

/// The season's standing snow cover, 0..1 (`SurfaceWeather::season_snow`), at the look's dial.
pub fn season_snow(season: Season, look: &SeasonLook) -> f32 {
    if season == Season::Winter {
        look.snow_cover
    } else {
        0.0
    }
}

/// The season's river freeze, 0 (open) or 1 (ice): rivers freeze in winter, the sea never does.
pub fn season_freeze(season: Season) -> f32 {
    if season == Season::Winter { 1.0 } else { 0.0 }
}

/// A kit material's season index at world `xz`: its foliage index, or 0 for a slot the season
/// does not tint. An animal slot's tag is its herd motion word (`hex_play::farm`), never a season.
/// The grasses and crops (`FLAG_STRAW`) turn straw in autumn instead of orange and red (owner SQ3
/// O1), and they and the willows (`FLAG_WINTER_STRAW`) stay straw in winter (owner WLQ5 O1, FLQ1 O1).
pub fn kit_index(flags: u32, season: Season, xz: Vec2) -> u32 {
    if flags & FLAG_FOLIAGE == 0 || flags & FLAG_ANIMAL != 0 {
        return SEASON_SUMMER;
    }
    if season == Season::Autumn && flags & FLAG_STRAW != 0 {
        return SEASON_AUTUMN_STRAW;
    }
    if season == Season::Winter && flags & FLAG_WINTER_STRAW != 0 {
        return SEASON_WINTER_STRAW;
    }
    foliage_index(season, flags & FLAG_EVERGREEN != 0, xz)
}

/// Game seconds a turning season takes ([`SeasonTurn`]).
pub const TURN_SECS: f32 = 12.0;
/// Bits a season index takes in a tag: the season turned to sits in the low ones, the one it turns
/// from above them (`hooks.wesl` `season_to` and `season_from`).
pub const TAG_BITS: u32 = 4;

/// A season change in progress. The foliage and grass carry both seasons' indices in their tag and
/// the shaders mix the two by [`SeasonTurn::left`], a uniform, so the tags are written once as the
/// turn starts and once as it ends. At rest `from` is `None` and every tag is the plain index.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SeasonTurn {
    /// The season it turns from.
    pub from: Option<Season>,
    /// Game seconds left of [`TURN_SECS`].
    pub secs_left: f32,
}

impl SeasonTurn {
    /// The share of the old season still showing: 1 as the turn starts, 0 at rest, eased at both
    /// ends.
    pub fn left(&self) -> f32 {
        if self.from.is_none() {
            return 0.0;
        }
        let t = (self.secs_left / TURN_SECS).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// Starts turning from `now` to `next`. Turning back to the season it came from reverses in
    /// place; any other pick during a turn leaves from whichever season shows more.
    pub fn begin(&mut self, now: Season, next: Season) {
        if now == next {
            return;
        }
        if self.from == Some(next) {
            *self = Self {
                from: Some(now),
                secs_left: TURN_SECS - self.secs_left,
            };
            return;
        }
        let from = match self.from {
            Some(old) if self.left() > 0.5 && old != next => old,
            _ => now,
        };
        *self = Self {
            from: Some(from),
            secs_left: TURN_SECS,
        };
    }

    /// The turn after `dt` s of game time.
    pub fn step(self, dt: f32) -> Self {
        if self.from.is_none() || !dt.is_finite() || dt <= 0.0 {
            return self;
        }
        let secs_left = self.secs_left - dt;
        if secs_left > 0.0 {
            Self { secs_left, ..self }
        } else {
            Self::default()
        }
    }

    /// `index` of the season in force, carrying the season it turns from above it.
    fn tag(&self, now: Season, index: impl Fn(Season) -> u32) -> u32 {
        index(now) | self.from.map_or(0, |f| index(f) << TAG_BITS)
    }

    /// The tag of a kit material's foliage at world `xz` ([`kit_index`]).
    pub fn kit_tag(&self, flags: u32, now: Season, xz: Vec2) -> u32 {
        self.tag(now, |s| kit_index(flags, s, xz))
    }

    /// The grass's shared season word ([`grass_index`]).
    pub fn grass_tag(&self, now: Season) -> u32 {
        self.tag(now, grass_index)
    }

    /// A value of the season in force, mixed with the old season's while it turns.
    fn mix(&self, now: Season, value: impl Fn(Season) -> f32) -> f32 {
        match self.from {
            Some(f) => value(now) + (value(f) - value(now)) * self.left(),
            None => value(now),
        }
    }
}

/// How long a season lasts while the seasons change on their own: real minutes of play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SeasonLength {
    Min2,
    #[default]
    Min5,
    Min20,
}

impl SeasonLength {
    pub fn secs(self) -> f32 {
        match self {
            SeasonLength::Min2 => 120.0,
            SeasonLength::Min5 => 300.0,
            SeasonLength::Min20 => 1200.0,
        }
    }
}

/// Seasons that change on their own (owner, 2026-12-28), off by default. Session state like the
/// season itself, never saved.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct SeasonClock {
    pub auto: bool,
    pub length: SeasonLength,
    /// Game seconds since the season last changed, counted while `auto` is on.
    pub elapsed: f32,
}

/// Runs the season clock and the turn on game time (`Time`, virtual: a held capture holds them).
/// Runs with the advances, before the scripted commands. Touches a resource only when it moves.
pub fn advance_season(
    time: Res<Time>,
    mut clock: ResMut<SeasonClock>,
    mut turn: ResMut<SeasonTurn>,
    mut season: ResMut<Season>,
) {
    let dt = time.delta_secs();
    let next = turn.step(dt);
    turn.set_if_neq(next);
    if !clock.auto || dt <= 0.0 {
        return;
    }
    clock.elapsed += dt;
    if clock.elapsed >= clock.length.secs() {
        clock.elapsed = 0.0;
        let to = season.next();
        turn.begin(*season, to);
        *season = to;
    }
}

/// Marks an entity whose `MeshTag` the season wrote, so a later season (summer included) can
/// rewrite it without touching a tag another system owns.
#[derive(Component, Clone, Copy, Debug)]
pub struct SeasonTagged;

/// Writes `season_snow` from the season; precipitation owns the rest of [`SurfaceWeather`].
fn apply_season_snow(
    season: Res<Season>,
    look: Res<SeasonLook>,
    turn: Res<SeasonTurn>,
    mut surface: ResMut<SurfaceWeather>,
) {
    let want = turn.mix(*season, |s| season_snow(s, &look));
    if surface.season_snow != want {
        surface.season_snow = want;
    }
}

/// Freezes the rivers in winter and thaws them after; the sea stays open (`freeze_sea` 0). Drives
/// only the materials water surfaces draw with, so a warm-up's copy on the other freeze variant
/// (`hex_play::tier::warm`) keeps its key.
fn apply_season_freeze(
    season: Res<Season>,
    turn: Res<SeasonTurn>,
    water: Option<ResMut<Assets<WaterMaterial>>>,
    surfaces: Query<&MeshMaterial3d<WaterMaterial>, With<WaterSurface>>,
) {
    let Some(mut water) = water else { return };
    let f = turn.mix(*season, season_freeze);
    let mut stale: Vec<_> = surfaces
        .iter()
        .map(|m| m.0.id())
        .filter(|id| {
            water
                .get(*id)
                .is_some_and(|m| m.params.freeze != f || m.params.freeze_sea != 0.0)
        })
        .collect();
    stale.sort_unstable();
    stale.dedup();
    for id in stale {
        if let Some(mut m) = water.get_mut(id) {
            set_freeze(&mut m, f);
            m.params.freeze_sea = 0.0;
        }
    }
}

/// Tags every per-entity foliage part with its season index, and sets what the season tagged back
/// to 0 (the untagged look) when the season returns to summer: like the herd's motion word
/// (`hex_play::farm::pose`), a tag the season wrote is rewritten, never removed. Settled parts
/// draw instanced and carry the index in their record (`hex_play::play::chunks`). Untagged parts
/// are scanned on a season change and otherwise only as they appear. Runs after transform
/// propagation, so a new part's world position is the one its record will be built from.
#[allow(clippy::type_complexity)]
fn tag_foliage(
    mut commands: Commands,
    (season, turn): (Res<Season>, Res<SeasonTurn>),
    mut seen: Local<Option<(Season, Option<Season>)>>,
    kit: Option<Res<Assets<KitMaterial>>>,
    untagged: Query<
        (Entity, Ref<MeshMaterial3d<KitMaterial>>, &GlobalTransform),
        (Without<MeshTag>, Without<SeasonTagged>),
    >,
    mut tagged: Query<
        (&MeshMaterial3d<KitMaterial>, &GlobalTransform, &mut MeshTag),
        With<SeasonTagged>,
    >,
) {
    let Some(kit) = kit else { return };
    let s = *season;
    let key = Some((s, turn.from));
    let changed = *seen != key;
    *seen = key;
    if s != Season::Summer || turn.from.is_some() {
        for (e, m, t) in untagged.iter().filter(|(_, m, _)| changed || m.is_added()) {
            let Some(mat) = kit.get(&m.0) else { continue };
            let i = turn.kit_tag(mat.extension.params.flags, s, t.translation().xz());
            if i != SEASON_SUMMER {
                commands.entity(e).insert((MeshTag::new(i), SeasonTagged));
            }
        }
    }
    if !changed {
        return;
    }
    for (m, t, mut tag) in &mut tagged {
        let i = kit.get(&m.0).map_or(SEASON_SUMMER, |mat| {
            turn.kit_tag(mat.extension.params.flags, s, t.translation().xz())
        });
        if tag.value != i {
            tag.value = i;
        }
    }
}

/// Drives the season's visuals. `kit_hooks=` verification variants that set a hook the season
/// also drives (`freeze`, `autumn`) keep it: the season leaves that hook alone.
pub struct SeasonPlugin {
    pub hooks: KitHooks,
}

impl Plugin for SeasonPlugin {
    fn build(&self, app: &mut App) {
        let hooks = self.hooks;
        app.init_resource::<Season>()
            .init_resource::<SurfaceWeather>()
            .init_resource::<SeasonLook>()
            .init_resource::<SeasonTurn>()
            .init_resource::<SeasonClock>()
            .add_systems(
                Update,
                advance_season
                    .after(crate::hooks::advance_time_of_day)
                    .before(crate::hooks::apply_time_of_day),
            )
            .add_systems(Update, apply_season_snow)
            .add_systems(
                Update,
                apply_season_freeze.run_if(move || hooks != KitHooks::Freeze),
            )
            .add_systems(
                PostUpdate,
                tag_foliage
                    .run_if(move || hooks != KitHooks::Autumn)
                    .after(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spots() -> impl Iterator<Item = Vec2> {
        (-30..30).flat_map(|x| (-30..30).map(move |z| Vec2::new(x as f32 * 3.7, z as f32 * 2.9)))
    }

    #[test]
    fn summer_tags_nothing() {
        for p in spots() {
            for evergreen in [false, true] {
                assert_eq!(foliage_index(Season::Summer, evergreen, p), SEASON_SUMMER);
            }
        }
        assert_eq!(grass_index(Season::Summer), SEASON_SUMMER);
        assert_eq!(season_snow(Season::Summer, &SeasonLook::default()), 0.0);
        assert_eq!(season_freeze(Season::Summer), 0.0);
    }

    #[test]
    fn a_turn_eases_from_the_old_season_and_ends_at_rest() {
        let mut t = SeasonTurn::default();
        assert_eq!((t.left(), t.grass_tag(Season::Summer)), (0.0, 0));
        t.begin(Season::Summer, Season::Autumn);
        assert_eq!(t.left(), 1.0);
        assert_eq!(t.grass_tag(Season::Autumn), GRASS_AUTUMN);
        let mut last = t.left();
        let mut frames = 0;
        while t.from.is_some() {
            t = t.step(0.1);
            assert!(t.left() <= last && last - t.left() < 0.02, "no jump");
            last = t.left();
            frames += 1;
        }
        assert!((119..=122).contains(&frames), "{frames}");
        assert_eq!(t, SeasonTurn::default());
    }

    #[test]
    fn a_turn_carries_both_seasons_and_reverses_in_place() {
        let mut t = SeasonTurn::default();
        t.begin(Season::Autumn, Season::Winter);
        let tag = t.grass_tag(Season::Winter);
        assert_eq!(tag & 15, GRASS_WINTER);
        assert_eq!(tag >> TAG_BITS, GRASS_AUTUMN);
        const { assert!(SEASON_INDICES_FIT) };
        let look = SeasonLook::default();
        assert_eq!(t.mix(Season::Winter, |s| season_snow(s, &look)), 0.0);
        t = t.step(3.0);
        let left = t.left();
        t.begin(Season::Winter, Season::Autumn);
        assert_eq!(t.from, Some(Season::Winter));
        assert!(
            (t.left() - (1.0 - left)).abs() < 1e-5,
            "no jump turning back"
        );
        t.begin(Season::Autumn, Season::Autumn);
        assert_eq!(
            t.from,
            Some(Season::Winter),
            "the season in force is no change"
        );
    }

    const SEASON_INDICES_FIT: bool = {
        let mut i = 0;
        while i < crate::hooks::SEASON_INDICES.len() {
            assert!(crate::hooks::SEASON_INDICES[i] < 1 << TAG_BITS);
            i += 1;
        }
        true
    };

    #[test]
    fn the_season_clock_is_off_by_default_and_goes_round_the_year() {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        let mut app = App::new();
        app.add_plugins(TimePlugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(200),
            ))
            .init_resource::<Season>()
            .init_resource::<SeasonTurn>()
            .init_resource::<SeasonClock>()
            .add_systems(Update, advance_season);
        for _ in 0..2000 {
            app.update();
        }
        assert_eq!(*app.world().resource::<Season>(), Season::Summer);
        app.world_mut().resource_mut::<SeasonClock>().auto = true;
        app.world_mut().resource_mut::<SeasonClock>().length = SeasonLength::Min2;
        let mut seen = vec![Season::Summer];
        for _ in 0..2600 {
            app.update();
            let s = *app.world().resource::<Season>();
            if seen.last() != Some(&s) {
                seen.push(s);
            }
        }
        use Season::*;
        assert_eq!(seen, [Summer, Autumn, Winter, Spring, Summer]);
    }

    #[test]
    fn autumn_splits_deciduous_foliage_between_early_and_late_and_keeps_conifers_green() {
        let (mut early, mut late) = (0, 0);
        for p in spots() {
            match foliage_index(Season::Autumn, false, p) {
                i if i == SEASON_AUTUMN[0] => early += 1,
                i if i == SEASON_AUTUMN[1] => late += 1,
                i => panic!("autumn index {i} at {p}"),
            }
            assert_eq!(foliage_index(Season::Autumn, true, p), SEASON_SUMMER);
        }
        let n = (early + late) as f32;
        assert!(
            (0.3..0.7).contains(&(early as f32 / n)),
            "{early} early, {late} late"
        );
        assert_eq!(grass_index(Season::Autumn), GRASS_AUTUMN);
    }

    /// A settled part's instanced record and the entity it replaced sit at the same world point, up
    /// to the float error of composing their transforms differently: both get one index.
    #[test]
    fn the_index_follows_the_place_not_the_entity() {
        for p in spots() {
            let a = foliage_index(Season::Autumn, false, p);
            assert_eq!(foliage_index(Season::Autumn, false, p), a);
            let nudged = p + Vec2::new(2e-4, -2e-4);
            assert_eq!(foliage_index(Season::Autumn, false, nudged), a, "{p}");
        }
    }

    #[test]
    fn spring_and_winter_each_have_their_own_look() {
        for p in spots() {
            assert_eq!(foliage_index(Season::Spring, false, p), SEASON_SPRING);
            assert_eq!(foliage_index(Season::Spring, true, p), SEASON_SUMMER);
            assert_eq!(foliage_index(Season::Winter, false, p), SEASON_WINTER);
            assert_eq!(
                foliage_index(Season::Winter, true, p),
                SEASON_WINTER_EVERGREEN
            );
        }
        assert_eq!(grass_index(Season::Spring), SEASON_SPRING);
        assert_eq!(grass_index(Season::Winter), GRASS_WINTER);
    }

    /// Owner SQ3 O1: the grasses and crops take the straw index in autumn and the foliage index
    /// in the other seasons; summer stays untagged.
    #[test]
    fn straw_slots_turn_straw_in_autumn_only() {
        let straw = FLAG_FOLIAGE | FLAG_STRAW;
        for p in spots() {
            assert_eq!(kit_index(straw, Season::Autumn, p), SEASON_AUTUMN_STRAW);
            assert_eq!(kit_index(straw, Season::Summer, p), SEASON_SUMMER);
            assert_eq!(kit_index(straw, Season::Spring, p), SEASON_SPRING);
            assert_eq!(kit_index(straw, Season::Winter, p), SEASON_WINTER);
            assert_eq!(kit_index(FLAG_STRAW, Season::Autumn, p), SEASON_SUMMER);
            assert!(SEASON_AUTUMN.contains(&kit_index(FLAG_FOLIAGE, Season::Autumn, p)));
        }
    }

    /// Owner WLQ5 O1 and FLQ1 O1: the willows, grasses and crops are straw in autumn and winter, and follow the other leaves in spring and summer.
    #[test]
    fn straw_foliage_stays_straw_in_winter() {
        let willow = FLAG_FOLIAGE | FLAG_STRAW | FLAG_WINTER_STRAW;
        for p in spots() {
            assert_eq!(kit_index(willow, Season::Winter, p), SEASON_WINTER_STRAW);
            assert_eq!(kit_index(willow, Season::Autumn, p), SEASON_AUTUMN_STRAW);
            assert_eq!(kit_index(willow, Season::Spring, p), SEASON_SPRING);
            assert_eq!(kit_index(willow, Season::Summer, p), SEASON_SUMMER);
        }
    }

    /// Owner 2026-10-20: the hawthorn verge bush blossoms in spring and summer only.
    #[test]
    fn blossom_shows_in_spring_and_summer_and_hides_in_autumn_and_winter() {
        let shown = |s: Season| {
            spots()
                .map(|p| blossom_shown(foliage_index(s, false, p)))
                .collect::<Vec<_>>()
        };
        assert!(shown(Season::Spring).iter().all(|&b| b));
        assert!(shown(Season::Summer).iter().all(|&b| b));
        assert!(shown(Season::Autumn).iter().all(|&b| !b));
        assert!(shown(Season::Winter).iter().all(|&b| !b));
    }

    /// `hooks.wesl` `season_tint` has an arm for every index the CPU hands out, and none it never
    /// does; its `blossom_shown` names exactly the indices the CPU twin shows.
    #[test]
    fn the_shader_table_matches_the_cpu_indices() {
        let src = include_str!("hooks.wesl");
        let tint = &src[src.find("fn season_tint").unwrap()..src.find("fn blossom_shown").unwrap()];
        let mut arms: Vec<u32> = tint
            .split("case ")
            .skip(1)
            .map(|s| s.split('u').next().unwrap().parse().unwrap())
            .collect();
        arms.sort_unstable();
        let mut want = crate::hooks::SEASON_INDICES.to_vec();
        want.sort_unstable();
        assert_eq!(arms, want);
        let blossom = src.split("fn blossom_shown").nth(1).unwrap();
        let body = &blossom[..blossom.find('}').unwrap()];
        let shown: Vec<u32> = body
            .split("index == ")
            .skip(1)
            .map(|s| s.split('u').next().unwrap().parse().unwrap())
            .collect();
        for i in 0..=SEASON_WINTER_STRAW {
            assert_eq!(shown.contains(&i), blossom_shown(i), "index {i}");
        }
        use wgpu::naga;
        let module = naga::front::wgsl::parse_str(
            &src[src.find("fn season_tint").unwrap()..]
                .lines()
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap();
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap();
    }

    #[test]
    fn only_winter_lays_snow_and_freezes_the_rivers() {
        for s in Season::ALL {
            let winter = s == Season::Winter;
            assert_eq!(
                season_snow(s, &SeasonLook::default()) > 0.0,
                winter,
                "{s:?}"
            );
            assert_eq!(season_freeze(s), if winter { 1.0 } else { 0.0 }, "{s:?}");
            assert!((0.0..=1.0).contains(&season_snow(s, &SeasonLook::default())));
        }
        assert_eq!(
            season_snow(Season::Winter, &SeasonLook::default()),
            WINTER_SNOW
        );
    }
}

#[cfg(test)]
mod plugin_tests {
    use super::*;
    use crate::{
        ActiveScenario, Scenario,
        hooks::HooksPlugin,
        kit_material::{FLAG_BLOSSOM, KitExt},
        receivers::{KIT_WEATHER, ReceiverWeatherPlugin},
        water::TerrainMaterial,
    };
    use bevy::render::storage::ShaderBuffer;

    fn rig(hooks: KitHooks) -> App {
        use bevy::time::{TimePlugin, TimeUpdateStrategy};
        let mut app = App::new();
        app.add_plugins((TimePlugin, bevy::transform::TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_millis(16),
            ))
            .insert_resource(ActiveScenario(Scenario::Kit))
            .insert_resource(crate::RenderConfig {
                kit_hooks: hooks,
                ..default()
            })
            .init_resource::<Assets<KitMaterial>>()
            .init_resource::<Assets<WaterMaterial>>()
            .init_resource::<Assets<TerrainMaterial>>()
            .add_plugins((HooksPlugin { hooks }, ReceiverWeatherPlugin));
        app
    }

    fn kit(app: &mut App, flags: u32) -> Handle<KitMaterial> {
        let mut ext = KitExt::default();
        ext.params.flags = flags;
        app.world_mut()
            .resource_mut::<Assets<KitMaterial>>()
            .add(KitMaterial {
                base: default(),
                extension: ext,
            })
    }

    fn water(app: &mut App) -> Handle<WaterMaterial> {
        app.world_mut()
            .resource_mut::<Assets<WaterMaterial>>()
            .add(WaterMaterial {
                params: default(),
                noise: default(),
                shelters: default(),
                key: default(),
            })
    }

    fn surface_word(app: &App) -> [f32; 4] {
        app.world()
            .resource::<Assets<ShaderBuffer>>()
            .get(&KIT_WEATHER)
            .unwrap()
            .cast_slice::<[f32; 4]>()
            .unwrap()[1]
    }

    fn tag(app: &App, e: Entity) -> Option<u32> {
        app.world().get::<MeshTag>(e).map(|t| t.value)
    }

    struct World {
        leaf: Entity,
        pine: Entity,
        bark: Entity,
        animal: Entity,
        herd_word: Entity,
        river: Handle<WaterMaterial>,
        copy: Handle<WaterMaterial>,
    }

    fn world(app: &mut App) -> World {
        let leaf_m = kit(app, FLAG_FOLIAGE | FLAG_BLOSSOM);
        let pine_m = kit(app, FLAG_FOLIAGE | FLAG_EVERGREEN);
        let bark_m = kit(app, 0);
        let animal_m = kit(app, FLAG_FOLIAGE | FLAG_ANIMAL);
        let river = water(app);
        let copy = water(app);
        let at = |x: f32| Transform::from_xyz(x, 0.0, 3.0);
        let w = app.world_mut();
        World {
            leaf: w.spawn((MeshMaterial3d(leaf_m), at(1.0))).id(),
            pine: w.spawn((MeshMaterial3d(pine_m), at(2.0))).id(),
            bark: w.spawn((MeshMaterial3d(bark_m), at(3.0))).id(),
            animal: w.spawn((MeshMaterial3d(animal_m.clone()), at(4.0))).id(),
            herd_word: w
                .spawn((MeshMaterial3d(animal_m), at(5.0), MeshTag::new(0x1234)))
                .id(),
            river: {
                w.spawn((MeshMaterial3d(river.clone()), WaterSurface));
                river
            },
            copy,
        }
    }

    fn set(app: &mut App, s: Season) {
        *app.world_mut().resource_mut::<Season>() = s;
        app.update();
        app.update();
    }

    #[test]
    fn summer_writes_nothing() {
        let mut app = rig(KitHooks::None);
        let w = world(&mut app);
        app.update();
        app.update();
        for e in [w.leaf, w.pine, w.bark, w.animal] {
            assert_eq!(tag(&app, e), None);
        }
        assert_eq!(tag(&app, w.herd_word), Some(0x1234));
        assert_eq!(
            surface_word(&app),
            [0.0, 0.0, 1.0, 0.0],
            "no snow, the default tint"
        );
        let mats = app.world().resource::<Assets<WaterMaterial>>();
        for h in [&w.river, &w.copy] {
            let m = mats.get(h).unwrap();
            assert_eq!((m.params.freeze, m.key.freeze), (0.0, false));
        }
    }

    #[test]
    fn winter_tags_foliage_lays_snow_and_freezes_only_the_drawn_rivers_and_summer_undoes_it() {
        let mut app = rig(KitHooks::None);
        let w = world(&mut app);
        app.update();
        set(&mut app, Season::Winter);
        assert_eq!(tag(&app, w.leaf), Some(SEASON_WINTER));
        assert_eq!(tag(&app, w.pine), Some(SEASON_WINTER_EVERGREEN));
        assert_eq!(tag(&app, w.bark), None, "bark is not foliage");
        assert_eq!(
            tag(&app, w.animal),
            None,
            "an animal slot never takes a season"
        );
        assert_eq!(
            tag(&app, w.herd_word),
            Some(0x1234),
            "the herd's motion word stays"
        );
        assert_eq!(surface_word(&app), [WINTER_SNOW, 0.0, 1.0, 0.0]);
        let mats = app.world().resource::<Assets<WaterMaterial>>();
        let r = mats.get(&w.river).unwrap();
        assert_eq!(
            (r.params.freeze, r.params.freeze_sea, r.key.freeze),
            (1.0, 0.0, true),
            "the rivers freeze, the sea stays open"
        );
        let c = mats.get(&w.copy).unwrap();
        assert!(!c.key.freeze, "a material no surface draws keeps its key");

        set(&mut app, Season::Autumn);
        assert!(SEASON_AUTUMN.contains(&tag(&app, w.leaf).unwrap()));
        assert_eq!(
            tag(&app, w.pine).unwrap_or(0),
            0,
            "conifers are summer-green in autumn"
        );
        assert_eq!(
            surface_word(&app),
            [0.0, 0.0, 1.0, 0.0],
            "no snow, the default tint"
        );
        let r = app
            .world()
            .resource::<Assets<WaterMaterial>>()
            .get(&w.river)
            .unwrap()
            .clone();
        assert_eq!((r.params.freeze, r.key.freeze), (0.0, false));

        set(&mut app, Season::Summer);
        assert_eq!(
            tag(&app, w.leaf),
            Some(0),
            "summer sets the season's tags back to 0"
        );
        for e in [w.pine, w.bark, w.animal] {
            assert!(matches!(tag(&app, e), None | Some(0)), "{e:?}");
        }
        assert_eq!(tag(&app, w.herd_word), Some(0x1234));
    }

    /// The review dials move the winter snow, the grass press and the tint strength as uniforms:
    /// the kit buffer follows each change, summer still lays nothing, and out-of-range values clamp.
    #[test]
    fn the_season_look_dials_move_only_uniforms() {
        let mut app = rig(KitHooks::None);
        app.update();
        set(&mut app, Season::Winter);
        *app.world_mut().resource_mut::<SeasonLook>() =
            SeasonLook::default().with(Some(0.4), None, Some(1.5));
        app.update();
        assert_eq!(surface_word(&app), [0.4, 0.0, 1.5, 0.0]);
        let look = SeasonLook::default().with(Some(3.0), Some(-1.0), Some(f32::NAN));
        assert_eq!(
            (look.snow_cover, look.grass_press, look.tint),
            (1.0, 0.0, 1.0)
        );
        set(&mut app, Season::Summer);
        assert_eq!(
            surface_word(&app)[0],
            0.0,
            "summer lays no snow whatever the dial"
        );
    }

    /// A part that appears while a season holds (a new tile rising) takes the season on its first
    /// frame, without waiting for the next change.
    #[test]
    fn a_part_spawned_mid_season_takes_it() {
        let mut app = rig(KitHooks::None);
        app.update();
        set(&mut app, Season::Winter);
        let leaf_m = kit(&mut app, FLAG_FOLIAGE);
        let late = app
            .world_mut()
            .spawn((MeshMaterial3d(leaf_m), Transform::from_xyz(7.0, 0.0, 1.0)))
            .id();
        app.update();
        assert_eq!(tag(&app, late), Some(SEASON_WINTER));
    }

    #[test]
    fn precipitation_snow_adds_to_the_season_and_reaches_the_kit() {
        let mut app = rig(KitHooks::None);
        // Game time held: the clear sky's melt (`surface_weather::drive_surface`) waits.
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            std::time::Duration::ZERO,
        ));
        app.update();
        app.world_mut().resource_mut::<SurfaceWeather>().snow_accum = 0.25;
        app.update();
        assert_eq!(
            surface_word(&app)[0],
            0.25,
            "fallen snow alone lies in summer"
        );
        set(&mut app, Season::Winter);
        assert_eq!(surface_word(&app)[0], (WINTER_SNOW + 0.25).min(1.0));
        assert_eq!(
            app.world().resource::<SurfaceWeather>().snow_accum,
            0.25,
            "the season writes only season_snow"
        );
    }

    #[test]
    fn the_freeze_and_autumn_verification_hooks_keep_their_look() {
        let mut app = rig(KitHooks::Freeze);
        let w = world(&mut app);
        set(&mut app, Season::Spring);
        let r = app
            .world()
            .resource::<Assets<WaterMaterial>>()
            .get(&w.river)
            .unwrap()
            .clone();
        assert_eq!(
            (r.params.freeze, r.params.freeze_sea),
            (1.0, 1.0),
            "kit_hooks=freeze freezes the sea too, whatever the season"
        );
        let mut app = rig(KitHooks::Autumn);
        let w = world(&mut app);
        set(&mut app, Season::Winter);
        assert!(
            SEASON_AUTUMN.contains(&tag(&app, w.leaf).unwrap()),
            "kit_hooks=autumn owns the foliage tags"
        );
    }
}
