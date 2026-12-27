//! Kit material (R6): StandardMaterial + `KitExt`. Tileable layers are sampled in world space in
//! `kit_material.wesl` so rotated/translated neighbours line up, except a slot with `tileUvScale`
//! (tree bark), whose set is sampled at UV0 scaled by StandardMaterial's `uv_transform`; `masks`
//! (raw UV0) carries the §9.4 hooks (R snow, G wetness, B night emissive) and baked AO in A, and a
//! foliage slot takes the per-instance seasonal tint (`crate::hooks`).
//!
//! Sampled-texture budget: a tileable set binds through StandardMaterial's own base-color,
//! normal-map and metallic-roughness slots (the shader samples them at world-space UVs), so the
//! extension adds only `masks`. WebGPU's default per-stage limit is 16: the forward pipeline uses
//! 15 with the IBL and 16 in a view with refracting water (its transmission texture).
use bevy::{
    image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    math::Affine2,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use hex_assets::{
    Blossom, Channel, KitManifest, PieceEntry, PieceKind, Slot, TextureFamily, map_file,
};

use crate::config::KitHooks;

pub const SHADER: &str = "shaders/kit_material.wesl";
/// Forward vertex stage: Bevy's mesh vertex plus the foliage wind (`foliage_wind.wesl`).
pub const VERTEX_SHADER: &str = "shaders/kit_vertex.wesl";
/// Writes the tileable slots' world-space tiled normal into the normal prepass (SSAO reads it);
/// other slots keep StandardMaterial's prepass. Shares `kit_common.wesl` with `SHADER`.
pub const PREPASS_SHADER: &str = "shaders/kit_prepass.wesl";
pub const FLAG_TILEABLE: u32 = 1;
pub const FLAG_MASKS: u32 = 2;
/// Foliage slot (`hooks::is_foliage`): the shader tints it by the instance's season index.
pub const FLAG_FOLIAGE: u32 = 4;
/// Coast-bed sand (`Slot::wet_band`): the live swash wet band of the look-dev's placeholder bed,
/// on the water surface's clock (`water::tick`).
pub const FLAG_WET_BAND: u32 = 8;
/// Sways as part of a tree (`Slot::wind` on a tree piece): leans from the trunk base by height and
/// flexes its branches by TEXCOORD_1 U (`foliage_wind.wesl`), in the vertex stage of every pass.
pub const FLAG_WIND_TREE: u32 = 16;
/// Sways as a plant (`Slot::wind` on any other piece): bends by TEXCOORD_1 U squared.
pub const FLAG_WIND_PLANT: u32 = 32;
/// The coast seabed under the wet band (`Slot::wet_band_seabed`, with [`FLAG_WET_BAND`]): above the
/// water at rest and in the shallow swash it takes the wet-sand look over its gravel.
pub const FLAG_WET_SEABED: u32 = 64;
/// Seasonal blossom (`Slot::blossom`): the unique ORM's A is 1 - blossom coverage, and a season
/// index that hides blossom shifts it to leaf by `KitParams::blossom` (`hooks.wesl`
/// `blossom_shown`).
pub const FLAG_BLOSSOM: u32 = 128;
/// A farm animal (`crate::animal`): its vertex stages pose the legs and head by the instance's
/// `MeshTag` motion word with the rig in `KitParams::animal_rig` and `animal_head`.
pub const FLAG_ANIMAL: u32 = 256;
/// The wet band's drying trail on a [`FLAG_WET_BAND`] slot: sand the swash just left stays soaked
/// and dries back. `water::tick` sets it while the water refracts (every tier but Low).
pub const FLAG_WET_TRAIL: u32 = 512;
/// A coalesced slot group (hex-play `play::coalesce`): COLOR_0 RGB is each vertex's own slot
/// colour (the material's base colour is white), the tint on the tileable path instead of the
/// mouth fan's detail-weighted tint.
pub const FLAG_SLOT_COLORS: u32 = 1024;
/// With [`FLAG_SLOT_COLORS`] on opaque slots of differing roughness: COLOR_0 A is each vertex's
/// slot roughness (the material's is 1).
pub const FLAG_VERTEX_ROUGHNESS: u32 = 2048;
/// An evergreen [`FLAG_FOLIAGE`] slot (`hooks::is_evergreen`): the season tagging keeps it green
/// through spring and autumn (`crate::season::foliage_index`), and in winter `kit_material.wesl`
/// dusts its needles with the lying snow over their green (owner Q5, 2026-12-20).
pub const FLAG_EVERGREEN: u32 = 4096;
/// A tunnel bore's interior slot ([`is_sheltered`]): the live surface (the weather's snow and rain
/// wetness, `kit_weather.surface`) is zero there, so a bore stays dry and snow-free. The static
/// `kit_hooks=snow|wet` verification values still apply.
pub const FLAG_SHELTERED: u32 = 8192;
/// A wildflower's [`FLAG_FOLIAGE`] slot (`hooks::is_wildflower`: the wildflower pieces and the
/// station's flower boxes): the lying snow dulls its petals and covers the clump whatever way its
/// cards face (`kit_material.wesl`, owner SQ8 O2 and SQ4 O1).
pub const FLAG_WILDFLOWER: u32 = 16384;
/// A grass or crop [`FLAG_FOLIAGE`] slot (`hooks::is_straw`: wheat, marram, reeds): autumn gives it
/// the straw index (`crate::season::kit_index`), and `kit_material.wesl` moves it 0.75 of the way
/// to its luminance before that tint, so the wheat stays gold (owner SQ3 O1).
pub const FLAG_STRAW: u32 = 32768;
/// A tileable set projected straight down (`TileSet::planar`): world x and z are its UV on any slope.
pub const FLAG_PLANAR: u32 = 65536;
/// A tileable set tinted by the world-space mottle (`TileSet::mottle`, `kit_common.wesl` `mottle`).
pub const FLAG_MOTTLE: u32 = 131072;
/// Old snow that turns back into its set's ground under lying snow (`Slot::old_snow`).
pub const FLAG_OLD_SNOW: u32 = 262144;
/// The swamp's peat under the shader's moss (`TileSet::bog`, `kit_common.wesl` `bog`).
pub const FLAG_BOG: u32 = 524288;
/// The dark grass outside the swamp's peat, which its moss spills over (`Slot::bog_rim`, `kit_common.wesl` `bog_spill`).
pub const FLAG_BOG_RIM: u32 = 1048576;
/// A [`FLAG_STRAW`] slot that stays straw in winter too (`hooks::is_winter_straw`: the willows). Only
/// `crate::season::kit_index` reads it.
pub const FLAG_WINTER_STRAW: u32 = 2097152;
/// A townsperson (`crate::person`): its vertex stages walk it by the instance's `MeshTag` person word with
/// the rig in `KitParams::animal_rig` and `animal_head`, and its two garments take the word's palette colours.
pub const FLAG_PERSON: u32 = 4194304;

/// The tunnel bore pieces: their interior slots and the road or rail surface they carry are
/// sheltered from the weather.
pub const BORE_PIECES: [&str; 2] = ["road_tunnel_bore", "rail_tunnel_bore"];
/// The one slot of a bore piece outside the bore: the turf ridge over the rail bore
/// (`scripts/blender/kit/rail_tunnel_bore.py`), which takes snow and rain like any meadow.
pub const BORE_EXTERIOR_SLOTS: [&str; 1] = ["rail_tunnel_bore_turf"];

/// Whether `slot` on piece `piece` lies inside a tunnel bore. The road and rail surface slots
/// (`road_asphalt`, `rail_ballast` and the others) are shared with open track, so the rule is per
/// (piece, slot): sheltered only on a bore piece.
pub fn is_sheltered(piece: &str, slot: &str) -> bool {
    BORE_PIECES.contains(&piece) && !BORE_EXTERIOR_SLOTS.contains(&slot)
}

pub type KitMaterial = ExtendedMaterial<StandardMaterial, KitExt>;

#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct KitParams {
    pub tile_inv_m: f32,
    pub flags: u32,
    pub snow: f32,
    pub wetness: f32,
    pub night: f32,
    /// Water time (s) of the wet band (`WaterClock`); 0 on other slots.
    pub water_time: f32,
    /// Swash amplitude (m) of the wet band (`water::WASH_AMP`); 0 on other slots.
    pub wash_amp: f32,
    /// Wind amplitude (m per unit wind push, `Slot::wind`); 0 on still slots.
    pub wind_amp: f32,
    /// Review-only drying-trail offset (`crate::water::WaterLook`): the wet band's soaked sheen
    /// darkens to x(0.8 - this). 0 (the shipped look) unless `--water_look trail=` is given.
    pub trail_delta: f32,
    /// Linear leaf - flower colour (`Slot::blossom`, A 1): out of season a texel shifts by its
    /// blossom coverage times this. 0 on other slots.
    pub blossom: Vec4,
    /// An animal slot's (hipY, front hip z, back hip z, swing rad) (`AnimalRig::uniforms`); 0 on
    /// other slots. A person slot's `PersonRig::uniforms` legs.
    pub animal_rig: Vec4,
    /// An animal slot's (neck pivot y, neck pivot z, head rad, bob rad); 0 on other slots. A person
    /// slot's arms.
    pub animal_head: Vec4,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct KitExt {
    #[uniform(100)]
    pub params: KitParams,
    #[texture(101)]
    #[sampler(102)]
    pub masks: Option<Handle<Image>>,
    #[storage(103, read_only, visibility(fragment))]
    pub weather: Handle<bevy::render::storage::ShaderBuffer>,
    /// The season's and weather's wind (`crate::wind::KIT_WIND`), shared by every kit material.
    #[storage(104, read_only, visibility(vertex))]
    pub wind: Handle<bevy::render::storage::ShaderBuffer>,
    /// The shelter boxes (`crate::shelter::SHELTERS`, `shelter.wesl`), shared by every kit
    /// material: the lying snow and the rain's wetness fade out under a roof.
    #[storage(105, read_only, visibility(fragment))]
    pub shelters: Handle<bevy::render::storage::ShaderBuffer>,
}

impl Default for KitExt {
    fn default() -> Self {
        Self {
            params: default(),
            masks: None,
            weather: crate::receivers::KIT_WEATHER,
            wind: crate::wind::KIT_WIND,
            shelters: crate::shelter::SHELTERS,
        }
    }
}

impl MaterialExtension for KitExt {
    fn vertex_shader() -> ShaderRef {
        VERTEX_SHADER.into()
    }

    /// The same shader as the prepass fragment: one module, so depth, normals, motion vectors
    /// and every shadow cascade displace each vertex with the forward pass's expressions.
    fn prepass_vertex_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        PREPASS_SHADER.into()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MapRequest {
    pub path: String,
    pub srgb: bool,
    pub repeat: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SlotRequests {
    pub masks: Option<MapRequest>,
    /// Tileable albedo, normal, orm and 1 / tile_m.
    pub tile: Option<([MapRequest; 3], f32)>,
    /// The tileable set is projected straight down (`TileSet::planar`).
    pub planar: bool,
    /// The tileable set takes the world-space mottle (`TileSet::mottle`).
    pub mottle: bool,
    /// The tileable set takes the swamp's world-space moss (`TileSet::bog`).
    pub bog: bool,
    /// Old snow on the set's ground (`Slot::old_snow`).
    pub old_snow: bool,
    /// The swamp's moss spills over the slot (`Slot::bog_rim`).
    pub bog_rim: bool,
    /// The tile is mapped on UV0 scaled by this factor, not in world space (`Slot::tile_uv_scale`).
    pub tile_uv_scale: Option<f32>,
    pub unique: Vec<(Channel, MapRequest)>,
    /// Takes the per-instance seasonal tint (`hooks::is_foliage`).
    pub foliage: bool,
    /// Evergreen foliage (`hooks::is_evergreen`).
    pub evergreen: bool,
    /// Wildflower foliage (`hooks::is_wildflower`).
    pub wildflower: bool,
    /// Grass or crop foliage that turns straw in autumn (`hooks::is_straw`).
    pub straw: bool,
    /// Straw foliage that stays straw in winter (`hooks::is_winter_straw`).
    pub winter_straw: bool,
    /// Takes the live wet band (`Slot::wet_band`).
    pub wet_band: bool,
    /// The band's seabed side (`Slot::wet_band_seabed`).
    pub wet_seabed: bool,
    /// Sways in the wind: (amplitude, tree profile) from `Slot::wind` and the piece kind.
    pub wind: Option<(f32, bool)>,
    /// Seasonal blossom: its leaf and flower colours (`Slot::blossom`).
    pub blossom: Option<Blossom>,
    /// A farm animal's rig (`crate::animal::rig` of the piece).
    pub animal: Option<crate::animal::AnimalRig>,
    /// A townsperson's rig (`crate::person::rig` of the piece).
    pub person: Option<crate::person::PersonRig>,
    /// Inside a tunnel bore ([`is_sheltered`]): no live weather on the surface.
    pub sheltered: bool,
}

fn req(stem: &str, ch: Channel, family: TextureFamily, repeat: bool) -> MapRequest {
    MapRequest {
        path: map_file(stem, family),
        srgb: ch.is_srgb(),
        repeat,
    }
}

/// Which files a material slot needs and how to load them. Color space comes from the channel,
/// never the file: PNG has no color-space field (Review Focus 3).
///
/// A tileable set occupies StandardMaterial's albedo, normal and ORM bindings, so a slot cannot
/// also take unique maps for those channels: that is an error, not a silent override. Nor can a
/// tileable slot alpha-test: the cutoff forces double-sided shading (the tiled normal has no
/// back-face flip) and the prepass would discard on the tile albedo sampled at UV0.
pub fn slot_requests(
    m: &KitManifest,
    p: &PieceEntry,
    slot: &Slot,
    family: TextureFamily,
) -> Result<SlotRequests, String> {
    let mut out = SlotRequests {
        foliage: crate::hooks::is_foliage(p, slot),
        evergreen: crate::hooks::is_foliage(p, slot) && crate::hooks::is_evergreen(p),
        wildflower: crate::hooks::is_foliage(p, slot)
            && p.slots
                .iter()
                .any(|(name, s)| std::ptr::eq(s, slot) && crate::hooks::is_wildflower(p, name)),
        straw: crate::hooks::is_foliage(p, slot) && crate::hooks::is_straw(p),
        winter_straw: crate::hooks::is_foliage(p, slot) && crate::hooks::is_winter_straw(p),
        wet_band: slot.wet_band,
        wet_seabed: slot.wet_band && slot.wet_band_seabed,
        wind: slot.wind.map(|a| (a, p.kind == PieceKind::Tree)),
        blossom: slot.blossom,
        animal: crate::animal::rig(&p.id).copied(),
        person: crate::person::rig(&p.id).copied(),
        sheltered: p
            .slots
            .iter()
            .any(|(name, s)| std::ptr::eq(s, slot) && is_sheltered(&p.id, name)),
        ..default()
    };
    if slot.masks {
        out.masks = p
            .maps
            .get(&Channel::Masks)
            .map(|s| req(s, Channel::Masks, family, false));
    }
    if let Some(set) = slot.tileable.as_ref().and_then(|id| m.materials.get(id)) {
        let get = |ch: Channel| req(&set.maps[&ch], ch, family, true);
        out.tile = Some((
            [
                get(Channel::Albedo),
                get(Channel::Normal),
                get(Channel::Orm),
            ],
            1.0 / set.tile_m,
        ));
        out.tile_uv_scale = slot.tile_uv_scale;
        out.planar = set.planar;
        out.mottle = set.mottle;
        out.bog = set.bog;
        out.old_snow = slot.old_snow;
        out.bog_rim = slot.bog_rim;
    }
    if slot.unique {
        for ch in [
            Channel::Albedo,
            Channel::Normal,
            Channel::Orm,
            Channel::Emissive,
        ] {
            if let Some(s) = p.maps.get(&ch) {
                out.unique.push((ch, req(s, ch, family, false)));
            }
        }
    }
    if out.blossom.is_some() && (!out.foliage || out.unique.iter().all(|(c, _)| *c != Channel::Orm))
    {
        return Err(format!(
            "{}: a blossom slot must be foliage with the piece's own ORM (its A is the blossom mask)",
            p.id
        ));
    }
    if out.tile.is_some() && slot.alpha_cutoff.is_some() {
        return Err(format!(
            "{}: slot uses tileable set {} with alphaCutoff; tileable slots must be opaque",
            p.id,
            slot.tileable.as_deref().unwrap_or_default()
        ));
    }
    if out.tile.is_some()
        && let Some((ch, _)) = out
            .unique
            .iter()
            .find(|(c, _)| matches!(c, Channel::Albedo | Channel::Normal | Channel::Orm))
    {
        return Err(format!(
            "{}: slot uses tileable set {} and a unique {} map; both need the same StandardMaterial binding",
            p.id,
            slot.tileable.as_deref().unwrap_or_default(),
            ch.as_str()
        ));
    }
    Ok(out)
}

pub fn params_for(r: &SlotRequests, hooks: KitHooks) -> KitParams {
    let mut flags = 0;
    if r.tile.is_some() && r.tile_uv_scale.is_none() {
        flags |= FLAG_TILEABLE;
        if r.planar {
            flags |= FLAG_PLANAR;
        }
        if r.mottle {
            flags |= FLAG_MOTTLE;
        }
        if r.bog {
            flags |= FLAG_BOG;
        }
        if r.old_snow {
            flags |= FLAG_OLD_SNOW;
        }
        if r.bog_rim {
            flags |= FLAG_BOG_RIM;
        }
    }
    if r.masks.is_some() {
        flags |= FLAG_MASKS;
    }
    if r.foliage {
        flags |= FLAG_FOLIAGE;
    }
    if r.evergreen {
        flags |= FLAG_EVERGREEN;
    }
    if r.wildflower {
        flags |= FLAG_WILDFLOWER;
    }
    if r.straw {
        flags |= FLAG_STRAW;
    }
    if r.winter_straw {
        flags |= FLAG_WINTER_STRAW;
    }
    if r.wet_band {
        flags |= FLAG_WET_BAND;
    }
    if r.wet_seabed {
        flags |= FLAG_WET_SEABED;
    }
    match r.wind {
        Some((_, true)) => flags |= FLAG_WIND_TREE,
        Some((_, false)) => flags |= FLAG_WIND_PLANT,
        None => {}
    }
    if r.blossom.is_some() {
        flags |= FLAG_BLOSSOM;
    }
    if r.animal.is_some() {
        flags |= FLAG_ANIMAL;
    }
    if r.person.is_some() {
        flags |= FLAG_PERSON;
    }
    if r.sheltered {
        flags |= FLAG_SHELTERED;
    }
    let (animal_rig, animal_head) = match (r.animal, r.person) {
        (Some(a), _) => a.uniforms(),
        (None, Some(p)) => p.uniforms(),
        (None, None) => (Vec4::ZERO, Vec4::ZERO),
    };
    let [snow, wetness, night] = crate::hooks::surface_hooks(hooks);
    KitParams {
        tile_inv_m: r.tile.as_ref().map_or(0.0, |t| t.1),
        flags,
        snow,
        wetness,
        night,
        wash_amp: if r.wet_band {
            crate::water::WASH_AMP
        } else {
            0.0
        },
        wind_amp: r.wind.map_or(0.0, |(a, _)| a),
        blossom: r.blossom.map_or(Vec4::ZERO, |b| {
            (Vec3::from(b.leaf) - Vec3::from(b.flower)).extend(1.0)
        }),
        animal_rig,
        animal_head,
        ..default()
    }
}

/// UV0 transform: a UV-mapped tileable set repeats `tile_uv_scale` times per UV unit. Bevy applies
/// `uv_transform` to every StandardMaterial texture (forward and prepass) but not to `in.uv`, so
/// the masks texture keeps sampling the piece atlas at raw UV0. No binding is added.
pub fn uv_transform_for(r: &SlotRequests) -> Affine2 {
    r.tile_uv_scale
        .map_or(Affine2::IDENTITY, |k| Affine2::from_scale(Vec2::splat(k)))
}

/// Loader settings for one map, for every family. Bevy 0.20 uses `is_srgb` for the PNG decode
/// AND to pick the KTX2 view format (`bevy_image` ktx2.rs maps the UNORM and SRGB BC7/ASTC
/// vkFormats alike, then chooses sRGB from `is_srgb`), so it must come from the channel always.
pub fn apply_settings(r: &MapRequest, s: &mut ImageLoaderSettings) {
    s.is_srgb = r.srgb;
    let mut d = ImageSamplerDescriptor::linear();
    d.anisotropy_clamp = 16;
    if r.repeat {
        d.address_mode_u = ImageAddressMode::Repeat;
        d.address_mode_v = ImageAddressMode::Repeat;
    }
    s.sampler = ImageSampler::Descriptor(d);
}

pub fn load_map(server: &AssetServer, r: &MapRequest) -> Handle<Image> {
    let settings = r.clone();
    server
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| apply_settings(&settings, s))
        .load(format!("kit://{}", r.path))
}

pub fn build_material(
    server: &AssetServer,
    slot: &Slot,
    r: &SlotRequests,
    hooks: KitHooks,
) -> KitMaterial {
    let mut base = StandardMaterial {
        perceptual_roughness: 1.0,
        metallic: 1.0, // multiplied by the ORM texture; tileable path overrides in the shader
        ..default()
    };
    for (ch, mr) in &r.unique {
        let h = load_map(server, mr);
        match ch {
            Channel::Albedo => base.base_color_texture = Some(h),
            Channel::Normal => base.normal_map_texture = Some(h),
            Channel::Orm => {
                base.metallic_roughness_texture = Some(h.clone());
                base.occlusion_texture = Some(h);
            }
            Channel::Emissive => {
                base.emissive_texture = Some(h);
                base.emissive = LinearRgba::WHITE;
            }
            Channel::Masks => {}
        }
    }
    if r.unique.iter().all(|(c, _)| *c != Channel::Orm) {
        base.metallic = 0.0;
        base.perceptual_roughness = slot.roughness.unwrap_or(1.0);
    }
    if let Some([cr, cg, cb]) = slot.color {
        base.base_color = Color::linear_rgb(cr, cg, cb);
    }
    if let Some(c) = slot.alpha_cutoff {
        base.alpha_mode = AlphaMode::Mask(c);
        base.double_sided = true;
        base.cull_mode = None;
    }
    // Tileable set: StandardMaterial's own bindings, sampled at world-space UVs by the shader, or
    // at UV0 scaled by `uv_transform` for a UV-mapped set (bark). The ORM goes in
    // metallic_roughness only; AO comes from masks.A, never ORM.R.
    if let Some(([a, n, o], _)) = &r.tile {
        base.base_color_texture = Some(load_map(server, a));
        base.normal_map_texture = Some(load_map(server, n));
        base.metallic_roughness_texture = Some(load_map(server, o));
        if r.tile_uv_scale.is_some() {
            // StandardMaterial multiplies these factors by the tile ORM's G and B.
            base.metallic = 1.0;
            base.perceptual_roughness = 1.0;
            base.uv_transform = uv_transform_for(r);
        }
    }
    KitMaterial {
        base,
        extension: KitExt {
            params: params_for(r, hooks),
            masks: r.masks.as_ref().map(|m| load_map(server, m)),
            weather: crate::receivers::KIT_WEATHER,
            wind: crate::wind::KIT_WIND,
            shelters: crate::shelter::SHELTERS,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hex_assets::{TextureFamily, parse_manifest};
    use hex_core::HEX_RADIUS;

    const M: &str = r#"{"version":1,
      "materials":{"grass":{"tileM":2.0,"maps":{"albedo":"s/g.albedo","normal":"s/g.normal","orm":"s/g.orm"}}},
      "pieces":[{"id":"b","kind":"base","glb":"b.glb","provenance":"p.json",
        "slots":{"b_cap":{"tileable":"grass","masks":true},"b_tree":{"unique":true}},
        "maps":{"masks":"b/b.masks","albedo":"b/b.albedo","normal":"b/b.normal","orm":"b/b.orm"}}]}"#;

    const FAMILIES: [TextureFamily; 3] =
        [TextureFamily::Png, TextureFamily::Bc7, TextureFamily::Astc];

    #[test]
    fn png_family_loads_linear_channels_linear() {
        let m = parse_manifest(M).unwrap();
        let p = &m.pieces[0];
        let cap = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Png).unwrap();
        assert!(!cap.masks.as_ref().unwrap().srgb);
        let (tile, inv) = cap.tile.unwrap();
        assert_eq!(inv, 0.5);
        assert!(tile[0].srgb && !tile[1].srgb && !tile[2].srgb); // albedo, normal, orm
        assert!(tile.iter().all(|r| r.repeat && r.path.ends_with(".png")));
        let tree = slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Png).unwrap();
        for (ch, r) in &tree.unique {
            assert_eq!(r.srgb, ch.is_srgb(), "{ch:?}");
            assert!(!r.repeat);
        }
    }

    /// Amendment 2 and review M1: what reaches Bevy's image loader, for every family. Bevy's
    /// default is sRGB and 0.20 applies `is_srgb` to KTX2 views too, so normal, ORM and masks
    /// must be forced linear through the settings whatever the file type.
    #[test]
    fn loader_settings_force_color_space_and_addressing_for_every_family() {
        let m = parse_manifest(M).unwrap();
        let p = &m.pieces[0];
        // Start every case from Bevy's default (sRGB), so a no-op would fail.
        assert!(
            ImageLoaderSettings::default().is_srgb,
            "Bevy's default changed; revisit amendment 2"
        );
        for family in FAMILIES {
            let cap = slot_requests(&m, p, &p.slots["b_cap"], family).unwrap();
            let tree = slot_requests(&m, p, &p.slots["b_tree"], family).unwrap();
            let mut all: Vec<(Channel, MapRequest)> = tree.unique.clone();
            all.push((Channel::Masks, cap.masks.clone().unwrap()));
            let [ta, tn, to] = cap.tile.clone().unwrap().0;
            all.extend([
                (Channel::Albedo, ta),
                (Channel::Normal, tn),
                (Channel::Orm, to),
            ]);
            let mut linear = 0;
            for (ch, r) in &all {
                assert!(
                    r.path.ends_with(hex_assets::family_suffix(family)),
                    "{family:?} {}",
                    r.path
                );
                let mut s = ImageLoaderSettings::default();
                apply_settings(r, &mut s);
                assert_eq!(s.is_srgb, ch.is_srgb(), "{family:?} {ch:?} {}", r.path);
                linear += usize::from(!s.is_srgb);
                let ImageSampler::Descriptor(d) = &s.sampler else {
                    panic!("{family:?} {ch:?}: sampler not set");
                };
                let want = if r.repeat {
                    ImageAddressMode::Repeat
                } else {
                    ImageAddressMode::ClampToEdge
                };
                assert_eq!(
                    (d.address_mode_u, d.address_mode_v),
                    (want, want),
                    "{family:?} {ch:?}"
                );
            }
            // Unique normal and ORM, masks, tile normal and ORM.
            assert_eq!(linear, 5, "{family:?}");
        }
    }

    #[test]
    fn tileable_and_unique_in_one_slot_is_an_error() {
        let both = M.replace(
            r#""b_tree":{"unique":true}"#,
            r#""b_tree":{"unique":true,"tileable":"grass"}"#,
        );
        let m = parse_manifest(&both).unwrap();
        let p = &m.pieces[0];
        let e = slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Bc7).unwrap_err();
        assert!(e.contains("grass") && e.contains("albedo"), "{e}");
        // A unique slot whose piece has only an emissive map does not collide with a tile set.
        let emissive_only = both
            .replace(
                r#","albedo":"b/b.albedo","normal":"b/b.normal","orm":"b/b.orm""#,
                "",
            )
            .replace(
                r#""maps":{"masks":"b/b.masks""#,
                r#""maps":{"masks":"b/b.masks","emissive":"b/b.em""#,
            );
        let m = parse_manifest(&emissive_only).unwrap();
        let p = &m.pieces[0];
        let r = slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Bc7).unwrap();
        assert!(r.tile.is_some() && r.unique.len() == 1);
    }

    #[test]
    fn tileable_with_alpha_cutoff_is_an_error() {
        let cut = M.replace(
            r#""b_cap":{"tileable":"grass","masks":true}"#,
            r#""b_cap":{"tileable":"grass","masks":true,"alphaCutoff":0.5}"#,
        );
        let m = parse_manifest(&cut).unwrap();
        let p = &m.pieces[0];
        let e = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap_err();
        assert!(e.contains("grass") && e.contains("alphaCutoff"), "{e}");
        // Alpha-tested unique slots (leaf cards) stay valid.
        let leaf = M.replace(
            r#""b_tree":{"unique":true}"#,
            r#""b_tree":{"unique":true,"alphaCutoff":0.5}"#,
        );
        let m = parse_manifest(&leaf).unwrap();
        let p = &m.pieces[0];
        assert!(slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Bc7).is_ok());
    }

    #[test]
    fn ktx_families_pick_suffix() {
        let m = parse_manifest(M).unwrap();
        let p = &m.pieces[0];
        let r = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Astc).unwrap();
        assert_eq!(r.masks.unwrap().path, "b/b.masks.astc.ktx2");
    }

    #[test]
    fn params_flags() {
        let m = parse_manifest(M).unwrap();
        let p = &m.pieces[0];
        let r = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap();
        assert_eq!(
            params_for(&r, KitHooks::None).flags,
            FLAG_TILEABLE | FLAG_MASKS
        );
        assert_eq!(params_for(&r, KitHooks::Snow).snow, 1.0);
    }

    /// Only a `planar` set is projected straight down, and the shader reads the same bit.
    #[test]
    fn planar_set_flag() {
        let flags = |json: &str| {
            let m = parse_manifest(json).unwrap();
            let p = &m.pieces[0];
            let r = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap();
            params_for(&r, KitHooks::None).flags
        };
        assert_eq!(flags(M) & FLAG_PLANAR, 0);
        let planar = M.replace(r#""tileM":2.0"#, r#""tileM":2.0,"planar":true"#);
        assert_eq!(flags(&planar) & FLAG_PLANAR, FLAG_PLANAR);
        let common = include_str!("kit_common.wesl");
        assert!(common.contains(&format!("const FLAG_PLANAR: u32 = {FLAG_PLANAR}u;")));
    }

    /// Only a `mottle` set and an `oldSnow` slot take their flags, and the shader reads the same bits.
    #[test]
    fn mottle_and_old_snow_flags() {
        let flags = |json: &str| {
            let m = parse_manifest(json).unwrap();
            let p = &m.pieces[0];
            let r = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap();
            params_for(&r, KitHooks::None).flags & (FLAG_MOTTLE | FLAG_OLD_SNOW)
        };
        assert_eq!(flags(M), 0);
        let mottle = M.replace(r#""tileM":2.0"#, r#""tileM":2.0,"mottle":true"#);
        assert_eq!(flags(&mottle), FLAG_MOTTLE);
        let m = parse_manifest(include_str!("../../../assets/kit/manifest.json")).unwrap();
        for p in &m.pieces {
            for (name, slot) in &p.slots {
                let r = slot_requests(&m, p, slot, TextureFamily::Bc7).unwrap();
                let on = params_for(&r, KitHooks::None).flags & FLAG_OLD_SNOW != 0;
                assert_eq!(on, p.id.starts_with("tundra_snow"), "{} {name}", p.id);
            }
        }
        let common = include_str!("kit_common.wesl");
        assert!(common.contains(&format!("const FLAG_MOTTLE: u32 = {FLAG_MOTTLE}u;")));
        assert!(common.contains(&format!("const FLAG_OLD_SNOW: u32 = {FLAG_OLD_SNOW}u;")));
    }

    /// Only the peat set takes the swamp's moss; the shader reads the same bit, and fades the set to the colour its
    /// generator gives the grass there and to the grass set's mean roughness.
    #[test]
    fn bog_flag_and_its_rim() {
        let m = parse_manifest(include_str!("../../../assets/kit/manifest.json")).unwrap();
        let mut seen = 0;
        for p in &m.pieces {
            for (name, slot) in &p.slots {
                let r = slot_requests(&m, p, slot, TextureFamily::Bc7).unwrap();
                let on = params_for(&r, KitHooks::None).flags & FLAG_BOG != 0;
                assert_eq!(
                    on,
                    slot.tileable.as_deref() == Some("peat"),
                    "{} {name}",
                    p.id
                );
                assert!(
                    !on || r.planar,
                    "{} {name}: the noise reads the planar UV",
                    p.id
                );
                seen += usize::from(on);
            }
        }
        assert!(seen >= 3, "{seen}");
        let common = include_str!("kit_common.wesl");
        assert!(common.contains(&format!("const FLAG_BOG: u32 = {FLAG_BOG}u;")));
        let py = include_str!("../../../scripts/blender/kit/_swamp_ground.py");
        assert!(py.contains("RIM_DARK = np.array([0.088, 0.182, 0.028])"));
        assert!(common.contains("const BOG_RIM: vec3<f32> = vec3(0.088, 0.182, 0.028);"));
    }

    /// The dark grass outside the peat, and nothing else, takes the moss's spill, and the shader's edge rests on the
    /// generator's distances and on the grid the tiles stand on.
    #[test]
    fn bog_rim_flag_and_its_distances() {
        let m = parse_manifest(include_str!("../../../assets/kit/manifest.json")).unwrap();
        let mut seen = 0;
        for p in &m.pieces {
            for (name, slot) in &p.slots {
                let r = slot_requests(&m, p, slot, TextureFamily::Bc7).unwrap();
                let on = params_for(&r, KitHooks::None).flags & FLAG_BOG_RIM != 0;
                let rim = ["swamp_edge", "swamp_swamp_edge_grass"].contains(&name.as_str());
                assert_eq!(on, rim, "{} {name}", p.id);
                seen += usize::from(on);
            }
        }
        assert_eq!(seen, 5);
        let common = include_str!("kit_common.wesl");
        assert!(common.contains(&format!("const FLAG_BOG_RIM: u32 = {FLAG_BOG_RIM}u;")));
        let py = include_str!("../../../scripts/blender/kit/_swamp_ground.py");
        assert!(py.contains("RIM, BAND, FADE, WOBBLE = 0.80, 0.45, 1.45, 0.75"));
        let across = HEX_RADIUS * 3f32.sqrt();
        for line in [
            format!("const BOG_CHANGE: f32 = {:.4};", across / 2.0 - 0.80 - 0.45),
            "const BOG_BAND: f32 = 0.45;".into(),
            "const BOG_FADE: f32 = 1.45;".into(),
            format!(
                "const BOG_GRID: vec2<f32> = vec2({across:.4}, {:.1});",
                HEX_RADIUS * 3.0
            ),
        ] {
            assert!(common.contains(&line), "{line}");
        }
    }

    /// A `wetBand` slot takes the live band with the swash amplitude and its tint's wetness; every
    /// other slot leaves it off, so the band never reaches a slot that is not coast sand.
    #[test]
    fn wet_band_slot_flags_and_params() {
        let band = M.replace(
            r#""b_cap":{"tileable":"grass","masks":true}"#,
            r#""b_cap":{"tileable":"grass","masks":true,"wetBand":true}"#,
        );
        let m = parse_manifest(&band).unwrap();
        let p = &m.pieces[0];
        let k = params_for(
            &slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap(),
            KitHooks::None,
        );
        assert_eq!(k.flags, FLAG_TILEABLE | FLAG_MASKS | FLAG_WET_BAND);
        assert_eq!((k.wash_amp, k.water_time), (crate::water::WASH_AMP, 0.0));
        let tree = params_for(
            &slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Bc7).unwrap(),
            KitHooks::None,
        );
        assert_eq!(tree.flags & FLAG_WET_BAND, 0);
        assert_eq!(tree.wash_amp, 0.0);
        let common = include_str!("kit_common.wesl");
        assert!(common.contains(&format!("const FLAG_WET_BAND: u32 = {FLAG_WET_BAND}u;")));
        assert!(common.contains(&format!("const FLAG_WET_SEABED: u32 = {FLAG_WET_SEABED}u;")));
        assert!(common.contains(&format!("const FLAG_EVERGREEN: u32 = {FLAG_EVERGREEN}u;")));

        // The seabed side takes the band and the seabed flag; `wetBandSeabed` alone does nothing.
        let flags = |slot: &str| {
            let m = parse_manifest(&M.replace(
                r#""b_cap":{"tileable":"grass","masks":true}"#,
                &format!(r#""b_cap":{{"tileable":"grass","masks":true,{slot}}}"#),
            ))
            .unwrap();
            let p = &m.pieces[0];
            params_for(
                &slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap(),
                KitHooks::None,
            )
            .flags
                & (FLAG_WET_BAND | FLAG_WET_SEABED)
        };
        assert_eq!(
            flags(r#""wetBand":true,"wetBandSeabed":true"#),
            FLAG_WET_BAND | FLAG_WET_SEABED
        );
        assert_eq!(flags(r#""wetBandSeabed":true"#), 0);
    }

    /// Every coast seabed under a wet-band sand slot carries the band's seabed side, so the
    /// retreating swash never bares a hard sand-to-gravel line (owner report 2026-10-19).
    #[test]
    fn coast_seabeds_take_the_wet_band_seabed_side() {
        let m = parse_manifest(crate::kit_runtime::MANIFEST).unwrap();
        let mut checked = 0;
        for p in m
            .pieces
            .iter()
            .filter(|p| p.slots.values().any(|s| s.wet_band))
        {
            let bed = p
                .slots
                .get("beach_seabed")
                .unwrap_or_else(|| panic!("{}: wet band without a beach_seabed slot", p.id));
            assert!(
                bed.wet_band && bed.wet_band_seabed,
                "{}: beach_seabed lacks wetBand + wetBandSeabed",
                p.id
            );
            checked += 1;
        }
        assert!(checked >= 5, "only {checked} coast pieces");
    }

    /// `kit_normal_basis` (kit_common.wesl) must be transpose(inverse(m)). Its adjugate vectors are
    /// the inverse's rows, so packing them as columns is already the answer; an extra transpose
    /// (2026-10-17 to 10-19) lit every tile not at 0 or 180 degrees as if mirrored about Y.
    #[test]
    fn kit_normal_basis_is_the_inverse_transpose() {
        use bevy::math::{Mat3, Vec3};
        let common = include_str!("kit_common.wesl");
        let body = &common[common.find("fn kit_normal_basis").unwrap()..];
        let body = &body[..body.find("\n}").unwrap()];
        assert!(
            body.contains("return mat3x3(r0 / det, cross(c, a) / det, cross(a, b) / det);")
                && !body.contains("transpose("),
            "kit_normal_basis changed; update the CPU mirror below:\n{body}"
        );
        let basis = |m: Mat3| {
            let (a, b, c) = (m.x_axis, m.y_axis, m.z_axis);
            let r0 = b.cross(c);
            let det = a.dot(r0);
            Mat3::from_cols(r0 / det, c.cross(a) / det, a.cross(b) / det)
        };
        for deg in [60.0_f32, 120.0, 240.0, 300.0] {
            let m = Mat3::from_rotation_y(deg.to_radians())
                * Mat3::from_diagonal(Vec3::new(1.2, 0.8, 1.5));
            let want = m.inverse().transpose();
            let got = basis(m);
            for (g, w) in got.to_cols_array().iter().zip(want.to_cols_array()) {
                assert!((g - w).abs() < 1e-5, "yaw {deg}: {got:?} != {want:?}");
            }
            let n = (got * Vec3::X).normalize();
            assert!(
                n.dot(Mat3::from_rotation_y(deg.to_radians()) * Vec3::X) > 0.99,
                "yaw {deg}: normal not rotated with the piece"
            );
        }
    }

    /// Tree bark: a tileable set on UV0 (uv_transform scale) keeps masks on raw UV0 and must not
    /// take the world-space path (a vertical cylinder has no usable world-space tile frame).
    #[test]
    fn uv_mapped_tileable_slot_skips_world_space_and_scales_uv0() {
        let bark = M.replace(
            r#""b_cap":{"tileable":"grass","masks":true}"#,
            r#""b_cap":{"tileable":"grass","masks":true,"tileUvScale":16.0}"#,
        );
        let m = parse_manifest(&bark).unwrap();
        let p = &m.pieces[0];
        let r = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap();
        assert_eq!(r.tile_uv_scale, Some(16.0));
        assert!(r.tile.is_some() && r.masks.is_some());
        assert_eq!(params_for(&r, KitHooks::None).flags, FLAG_MASKS);
        assert_eq!(uv_transform_for(&r), Affine2::from_scale(Vec2::splat(16.0)));
        let world = slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Bc7).unwrap();
        assert_eq!(uv_transform_for(&world), Affine2::IDENTITY);
    }

    /// A `wind` slot sways with its amplitude: the tree profile on a tree piece, the plant profile
    /// elsewhere; every other slot stays still. The flags match kit_common.wesl.
    #[test]
    fn wind_slot_flags_follow_the_piece_kind() {
        let windy = M.replace(
            r#""b_tree":{"unique":true}"#,
            r#""b_tree":{"unique":true,"wind":0.4}"#,
        );
        let m = parse_manifest(&windy).unwrap();
        let p = &m.pieces[0];
        let k = params_for(
            &slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Bc7).unwrap(),
            KitHooks::None,
        );
        assert_eq!(
            (k.flags & (FLAG_WIND_TREE | FLAG_WIND_PLANT), k.wind_amp),
            (FLAG_WIND_PLANT, 0.4)
        );
        let cap = params_for(
            &slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Bc7).unwrap(),
            KitHooks::None,
        );
        assert_eq!(
            (cap.flags & (FLAG_WIND_TREE | FLAG_WIND_PLANT), cap.wind_amp),
            (0, 0.0)
        );
        let tree = windy.replace(r#""kind":"base""#, r#""kind":"tree""#);
        let m = parse_manifest(&tree).unwrap();
        let p = &m.pieces[0];
        let r = slot_requests(&m, p, &p.slots["b_tree"], TextureFamily::Bc7).unwrap();
        assert_eq!(
            params_for(&r, KitHooks::None).flags & (FLAG_WIND_TREE | FLAG_WIND_PLANT),
            FLAG_WIND_TREE
        );
        let common = include_str!("kit_common.wesl");
        for (name, v) in [
            ("FLAG_WIND_TREE", FLAG_WIND_TREE),
            ("FLAG_WIND_PLANT", FLAG_WIND_PLANT),
            ("FLAG_BLOSSOM", FLAG_BLOSSOM),
        ] {
            assert!(
                common.contains(&format!("const {name}: u32 = {v}u;")),
                "{name}"
            );
        }
    }

    #[test]
    fn bore_interior_slots_are_sheltered_and_the_turf_ridge_is_not() {
        for (piece, slot) in [
            ("road_tunnel_bore", "road_tunnel_bore_stone"),
            ("road_tunnel_bore", "road_asphalt"),
            ("road_tunnel_bore", "road_verge"),
            ("road_tunnel_bore", "road_kerb"),
            ("road_tunnel_bore", "road_paint"),
            ("rail_tunnel_bore", "rail_tunnel_bore_stone"),
            ("rail_tunnel_bore", "rail_tunnel_bore_glass"),
            ("rail_tunnel_bore", "rail_tunnel_bore_iron"),
            ("rail_tunnel_bore", "rail_ballast"),
            ("rail_tunnel_bore", "rail_sleeper"),
            ("rail_tunnel_bore", "rail_steel"),
            ("rail_tunnel_bore", "rail_head"),
        ] {
            assert!(is_sheltered(piece, slot), "{piece} {slot}");
        }
        assert!(
            !is_sheltered("rail_tunnel_bore", "rail_tunnel_bore_turf"),
            "the turf is the exterior ridge"
        );
        for (piece, slot) in [
            ("road_straight", "road_asphalt"),
            ("rail_straight", "rail_ballast"),
            ("base_meadow", "base_grass"),
        ] {
            assert!(!is_sheltered(piece, slot), "open {piece} {slot}");
        }
        let m = parse_manifest(&M.replace(r#""id":"b""#, r#""id":"road_tunnel_bore""#)).unwrap();
        let p = &m.pieces[0];
        let r = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Png).unwrap();
        assert!(r.sheltered, "a bore's surface slot is sheltered");
        assert_ne!(params_for(&r, KitHooks::None).flags & FLAG_SHELTERED, 0);
        let m = parse_manifest(M).unwrap();
        let p = &m.pieces[0];
        let r = slot_requests(&m, p, &p.slots["b_cap"], TextureFamily::Png).unwrap();
        assert_eq!(params_for(&r, KitHooks::None).flags & FLAG_SHELTERED, 0);
        const { assert!(FLAG_SHELTERED & FLAG_EVERGREEN == 0) };
        let common = include_str!("kit_common.wesl");
        assert!(common.contains(&format!("const FLAG_SHELTERED: u32 = {FLAG_SHELTERED}u;")));
    }

    /// A wildflower's foliage slot takes FLAG_WILDFLOWER, its variants too, and so does the station's
    /// flower-box slot (owner SQ4 O1); a wildflower's non-foliage slot and other foliage do not. The
    /// wheat, marram and reeds take FLAG_STRAW (owner SQ3 O1), leafy plants do not.
    #[test]
    fn wildflower_foliage_slots_take_the_wildflower_flag() {
        // `id`'s foliage slot named `leaf` (alpha-tested, beside the opaque non-foliage `b_cap`).
        let flags_of = |id: &str, leaf: &str, slot: &str| {
            let json = M
                .replace(r#""id":"b""#, &format!(r#""id":"{id}""#))
                .replace(r#""kind":"base""#, r#""kind":"prop""#)
                .replace(
                    r#""b_tree":{"unique":true}"#,
                    &format!(r#""{leaf}":{{"unique":true,"alphaCutoff":0.5}}"#),
                );
            let m = parse_manifest(&json).unwrap();
            let p = &m.pieces[0];
            let r = slot_requests(&m, p, &p.slots[slot], TextureFamily::Png).unwrap();
            params_for(&r, KitHooks::None).flags
        };
        let flags = |id: &str, slot: &str| flags_of(id, "b_tree", slot);
        for id in [
            "wildflower_clump",
            "wildflower_clump_c",
            "wildflower_single_e",
        ] {
            assert_ne!(flags(id, "b_tree") & FLAG_WILDFLOWER, 0, "{id}");
            assert_eq!(flags(id, "b_cap") & FLAG_WILDFLOWER, 0, "{id} cap");
        }
        for id in ["bush_verge", "wildflowers", "rail_station_platform"] {
            assert_eq!(flags(id, "b_tree") & FLAG_WILDFLOWER, 0, "{id}");
        }
        // The station's flower boxes (owner SQ4 O1): that one slot, not the platform's others.
        let station = |slot: &str| flags_of("rail_station_platform", "rail_station_flowers", slot);
        assert_ne!(station("rail_station_flowers") & FLAG_WILDFLOWER, 0);
        assert_eq!(station("b_cap") & FLAG_WILDFLOWER, 0, "the platform itself");
        // The grasses and crops turn straw (owner SQ3 O1), and so do the willows' yellow leaves; other leafy
        // plants and flowers do not.
        for id in [
            "wheat_field",
            "beach_dunegrass_b",
            "river_reeds",
            "reed_bed",
            "tree_willow",
            "tree_willow_b",
        ] {
            assert_ne!(flags(id, "b_tree") & FLAG_STRAW, 0, "{id}");
            assert_eq!(flags(id, "b_cap") & FLAG_STRAW, 0, "{id} cap");
            // Only the willows stay straw in winter (owner WLQ5 O1).
            let winter = flags(id, "b_tree") & FLAG_WINTER_STRAW != 0;
            assert_eq!(winter, id.starts_with("tree_willow"), "{id} in winter");
        }
        for id in ["tree_oak", "hedge_run", "fern_clump", "wildflower_clump"] {
            assert_eq!(flags(id, "b_tree") & FLAG_STRAW, 0, "{id}");
        }
        const {
            assert!(
                (FLAG_WILDFLOWER | FLAG_STRAW)
                    & (FLAG_SHELTERED | FLAG_EVERGREEN | FLAG_VERTEX_ROUGHNESS | FLAG_ANIMAL)
                    == 0
                    && FLAG_WILDFLOWER & FLAG_STRAW == 0
            )
        };
        let common = include_str!("kit_common.wesl");
        assert!(common.contains(&format!("const FLAG_WILDFLOWER: u32 = {FLAG_WILDFLOWER}u;")));
        assert!(common.contains(&format!("const FLAG_STRAW: u32 = {FLAG_STRAW}u;")));
    }

    /// The WGSL struct is nine scalars (36 bytes, padded to 48), then the blossom, the two animal
    /// rig vec4s (16-byte aligned from offset 48): the Rust side must stay 96 bytes.
    #[test]
    fn params_are_96_bytes() {
        assert_eq!(KitParams::min_size().get(), 96);
    }
}
