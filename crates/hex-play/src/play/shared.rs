//! Shared scatter materials (owner A34 Q3, `docs/perf/shared-scatter/`).
//!
//! The `prop` and `tree` families of one pack that differ only in colour, roughness and the
//! content of their maps form a shared group: one merged mesh per LOD holding every member's
//! geometry, each vertex tagged with its member index (`ATTRIBUTE_KIT_MEMBER`), and one material.
//! Members whose maps have the same content share the first member's `KitMaterial`; members with
//! their own maps of one size and format share a `KitArrayMaterial`, whose arrays hold each
//! distinct map once. Colour and roughness move into COLOR_0 as slot coalescing does
//! ([`super::coalesce`]). `hex_render::kit_instances` draws a group's members in one draw in each
//! view where that costs fewer wasted vertices than the draws it saves.
//!
//! Only the instanced draws use the group: member families keep their own meshes, materials and
//! draws, which every view still uses where merging does not pay.
use std::{
    collections::{BTreeSet, HashMap},
    hash::{Hash, Hasher},
    sync::Arc,
};

use bevy::{
    asset::RenderAssetUsages,
    pbr::StandardMaterialKey,
    prelude::*,
    render::render_resource::{
        Extent3d, TextureUsages, TextureViewDescriptor, TextureViewDimension,
    },
};
use hex_render::{
    kit_arrays::{KitArrayCopies, KitArrayCopy, KitArrayMaterial, KitLayerTable, MAX_MEMBERS},
    kit_material::{
        ATTRIBUTE_KIT_MEMBER, FLAG_ANIMAL, FLAG_BLOSSOM, FLAG_SLOT_COLORS, FLAG_TILEABLE,
        FLAG_VERTEX_ROUGHNESS, FLAG_WET_BAND, FLAG_WET_SEABED,
    },
};

use super::KitMaterial;

/// A family's identity as `KitFamilies` interns it: (piece, drawn material, ordinal).
pub type FamilyKey = (String, AssetId<KitMaterial>, u32);

/// One built family, as grouping sees it.
#[derive(Clone, Debug)]
pub struct FamilyInfo {
    pub key: FamilyKey,
    pub material: Handle<KitMaterial>,
    pub meshes: [Option<Handle<Mesh>>; 3],
}

/// A shared group's material.
#[derive(Clone, Debug)]
pub enum SharedMaterial {
    Kit(Handle<KitMaterial>),
    Arrays(Handle<KitArrayMaterial>),
}

impl SharedMaterial {
    pub fn id(&self) -> bevy::asset::UntypedAssetId {
        match self {
            SharedMaterial::Kit(h) => h.id().untyped(),
            SharedMaterial::Arrays(h) => h.id().untyped(),
        }
    }
}

/// One shared group: its member families in member order, its merged meshes and material.
#[derive(Clone, Debug)]
pub struct SharedGroup {
    pub members: Vec<FamilyKey>,
    pub meshes: [Option<Handle<Mesh>>; 3],
    pub material: SharedMaterial,
    /// `StandardMaterialKey` bits of the group's material (the members').
    pub key: u64,
    /// The member pieces, joined by `+` (the draw census's piece name).
    pub label: Arc<str>,
    /// Bytes of texture data its arrays upload (GPU memory on top of the members' own maps).
    pub array_bytes: u64,
}

/// Slots whose shader reads their own material colour or animates per slot (as coalescing).
const EXCLUDED_FLAGS: u32 =
    FLAG_ANIMAL | FLAG_BLOSSOM | FLAG_WET_BAND | FLAG_WET_SEABED | FLAG_TILEABLE;

/// Whether the texture family builds texture arrays. Only the compressed families do (orchestrator
/// decision, 2026-10-27): with the PNG fallback's uncompressed RGBA8 maps the arrays would hold 908 MiB
/// of GPU memory on top of the members' own, against 304 MiB with BC7 or ASTC. On PNG, groups whose
/// members need arrays draw member by member as before; groups with byte-identical maps still share.
pub fn arrays_for(family: hex_assets::TextureFamily) -> bool {
    !matches!(family, hex_assets::TextureFamily::Png)
}

/// The piece stem of a variant family: `tree_forest_b` and `tree_forest` are `tree_forest`.
pub fn stem(id: &str) -> &str {
    let b = id.as_bytes();
    if b.len() > 2 && b[b.len() - 2] == b'_' && (b'b'..=b'e').contains(&b[b.len() - 1]) {
        &id[..id.len() - 2]
    } else {
        id
    }
}

/// The map channels a group shares: albedo, ORM, normal, masks.
const CHANNELS: usize = 4;

fn maps(m: &KitMaterial) -> [Option<&Handle<Image>>; CHANNELS] {
    [
        m.base.base_color_texture.as_ref(),
        m.base.metallic_roughness_texture.as_ref(),
        m.base.normal_map_texture.as_ref(),
        m.extension.masks.as_ref(),
    ]
}

/// Images keyed by content: two handles with equal pixels, layout and sampler sample alike.
#[derive(Default)]
struct Canon {
    by_hash: HashMap<u64, Vec<AssetId<Image>>>,
    of: HashMap<AssetId<Image>, AssetId<Image>>,
}

impl Canon {
    fn get(&mut self, images: &Assets<Image>, id: AssetId<Image>) -> AssetId<Image> {
        if let Some(c) = self.of.get(&id) {
            return *c;
        }
        let Some(img) = images.get(id) else {
            return id;
        };
        // Without main-world pixels there is nothing to compare: the image stands for itself.
        if img.data.is_none() {
            return id;
        }
        let mut h = std::collections::hash_map::DefaultHasher::new();
        img.data.hash(&mut h);
        format!("{:?}|{:?}", img.texture_descriptor, img.sampler).hash(&mut h);
        let hash = h.finish();
        let bucket = self.by_hash.entry(hash).or_default();
        let same = bucket.iter().copied().find(|&c| {
            images.get(c).is_some_and(|o| {
                o.data == img.data
                    && format!("{:?}|{:?}", o.texture_descriptor, o.sampler)
                        == format!("{:?}|{:?}", img.texture_descriptor, img.sampler)
            })
        });
        let c = same.unwrap_or_else(|| {
            bucket.push(id);
            id
        });
        self.of.insert(id, c);
        c
    }
}

/// The vertex layout a merge must agree on, without COLOR_0 (groups add it as needed).
fn layout_key(mesh: &Mesh) -> String {
    let mut attrs: Vec<String> = mesh
        .attributes()
        .filter(|(a, _)| a.id != Mesh::ATTRIBUTE_COLOR.id)
        .map(|(a, _)| format!("{:?}:{:?}", a.id, a.format))
        .collect();
    attrs.sort();
    format!(
        "{:?}|{}|{}",
        mesh.primitive_topology(),
        mesh.indices().is_some(),
        attrs.join(",")
    )
}

/// A family's material with colour, roughness and the coalescing flags taken out, and its maps
/// replaced by `maps`: equal strings draw alike.
fn material_key(m: &KitMaterial, maps: &str) -> String {
    let mut n = m.clone();
    let a = n.base.base_color.alpha();
    n.base.base_color = Color::LinearRgba(LinearRgba::new(1.0, 1.0, 1.0, a));
    if matches!(n.base.alpha_mode, AlphaMode::Opaque) {
        n.base.perceptual_roughness = 1.0;
    }
    n.extension.params.flags &= !(FLAG_SLOT_COLORS | FLAG_VERTEX_ROUGHNESS);
    n.base.base_color_texture = None;
    n.base.metallic_roughness_texture = None;
    n.base.occlusion_texture = None;
    n.base.normal_map_texture = None;
    n.extension.masks = None;
    format!("{n:?}|{maps}")
}

/// Why a family stays out of shared groups, or its (plain key, array key, canonical maps).
#[allow(clippy::type_complexity)]
fn keys(
    f: &FamilyInfo,
    materials: &Assets<KitMaterial>,
    meshes: &Assets<Mesh>,
    images: &Assets<Image>,
    canon: &mut Canon,
    with_arrays: bool,
) -> Option<(String, Option<String>, [Option<AssetId<Image>>; CHANNELS])> {
    let m = materials.get(&f.material)?;
    if m.extension.params.flags & EXCLUDED_FLAGS != 0
        || !matches!(m.base.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_))
        || m.base.emissive_texture.is_some()
        || m.base.occlusion_texture.as_ref().map(Handle::id)
            != m.base.metallic_roughness_texture.as_ref().map(Handle::id)
            && m.base.occlusion_texture.is_some()
    {
        return None;
    }
    let present = f.meshes.clone().map(|h| h.is_some());
    let lod_key = if present[1] {
        "chain".to_owned()
    } else {
        format!("{present:?}")
    };
    let mut layout = None;
    for h in f.meshes.iter().flatten() {
        let mesh = meshes.get(h)?;
        // COLOR_0 that is not a coalesced group's slot colour (the mouth fan's detail weight, wind
        // origins) is read as such by the shader: not merged.
        if mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some()
            && m.extension.params.flags & FLAG_SLOT_COLORS == 0
        {
            return None;
        }
        let k = layout_key(mesh);
        if layout.as_ref().is_some_and(|l| *l != k) {
            return None;
        }
        layout = Some(k);
    }
    let layout = layout?;
    let maps = maps(m);
    let canonical = maps.map(|h| h.map(|h| canon.get(images, h.id())));
    let plain = material_key(m, &format!("{canonical:?}"));
    // Arrays need the members to agree on each map's size, format, mips and sampler per channel; the
    // stem keeps a group to one variant family.
    let mut sig = String::new();
    let mut arrays = with_arrays;
    for h in maps {
        match h.and_then(|h| images.get(h)) {
            Some(img) => sig.push_str(&format!(
                "{:?}/{:?}/{}/{:?};",
                img.texture_descriptor.size,
                img.texture_descriptor.format,
                img.texture_descriptor.mip_level_count,
                img.sampler
            )),
            None if h.is_some() => arrays = false,
            None => sig.push_str("none;"),
        }
    }
    let array = arrays.then(|| format!("{}|{}", stem(&f.key.0), material_key(m, &sig)));
    Some((
        format!("{plain}|{lod_key}|{layout}"),
        array.map(|a| format!("{a}|{lod_key}|{layout}")),
        canonical,
    ))
}

/// The shared groups of the families `families` (one pack's `prop` and `tree` families, in family
/// order), adding their merged meshes, materials and arrays to the assets. `with_arrays` is
/// [`arrays_for`] the loaded texture family: without it only byte-identical-map groups form.
pub(super) fn build_groups(
    families: &[FamilyInfo],
    with_arrays: bool,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<KitMaterial>,
    arrays: &mut Assets<KitArrayMaterial>,
    images: &mut Assets<Image>,
    copies: &mut KitArrayCopies,
) -> Vec<SharedGroup> {
    let mut canon = Canon::default();
    let mut keyed: Vec<(
        &FamilyInfo,
        String,
        Option<String>,
        [Option<AssetId<Image>>; CHANNELS],
    )> = vec![];
    for f in families {
        if let Some((plain, array, canonical)) =
            keys(f, materials, meshes, images, &mut canon, with_arrays)
        {
            keyed.push((f, plain, array, canonical));
        }
    }
    // Plain groups first (equal maps, any stem), then array groups among the rest.
    let mut groups: Vec<Vec<usize>> = vec![];
    let mut taken = vec![false; keyed.len()];
    for pass in 0..2 {
        let mut by_key: Vec<(String, Vec<usize>)> = vec![];
        for (i, (_, plain, array, _)) in keyed.iter().enumerate() {
            if taken[i] {
                continue;
            }
            let Some(k) = (if pass == 0 {
                Some(plain)
            } else {
                array.as_ref()
            }) else {
                continue;
            };
            match by_key.iter_mut().find(|(kk, _)| kk == k) {
                Some((_, v)) => v.push(i),
                None => by_key.push((k.clone(), vec![i])),
            }
        }
        for (_, mut v) in by_key {
            v.truncate(MAX_MEMBERS);
            if v.len() < 2 {
                continue;
            }
            for &i in &v {
                taken[i] = true;
            }
            groups.push(v);
        }
    }
    let mut out = vec![];
    for g in groups {
        let members: Vec<&FamilyInfo> = g.iter().map(|&i| keyed[i].0).collect();
        let canonical: Vec<[Option<AssetId<Image>>; CHANNELS]> =
            g.iter().map(|&i| keyed[i].3).collect();
        if let Some(group) = build_group(
            &members, &canonical, meshes, materials, arrays, images, copies,
        ) {
            out.push(group);
        }
    }
    out
}

fn build_group(
    members: &[&FamilyInfo],
    canonical: &[[Option<AssetId<Image>>; CHANNELS]],
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<KitMaterial>,
    arrays: &mut Assets<KitArrayMaterial>,
    images: &mut Assets<Image>,
    copies: &mut KitArrayCopies,
) -> Option<SharedGroup> {
    let mats: Vec<KitMaterial> = members
        .iter()
        .map(|f| materials.get(&f.material).cloned())
        .collect::<Option<_>>()?;
    let opaque = matches!(mats[0].base.alpha_mode, AlphaMode::Opaque);
    let has = |m: &KitMaterial, flag: u32| m.extension.params.flags & flag != 0;
    let colour = |m: &KitMaterial| m.base.base_color.to_linear().to_f32_array();
    let rough = |m: &KitMaterial| m.base.perceptual_roughness.to_bits();
    let vary = opaque
        && (mats.iter().any(|m| has(m, FLAG_VERTEX_ROUGHNESS))
            || mats.iter().any(|m| rough(m) != rough(&mats[0])));
    let colours = vary
        || mats.iter().any(|m| has(m, FLAG_SLOT_COLORS))
        || mats.iter().any(|m| colour(m) != colour(&mats[0]));
    let mut merged: [Option<Handle<Mesh>>; 3] = [None, None, None];
    for (lod, slot) in merged.iter_mut().enumerate() {
        let mut out: Option<Mesh> = None;
        for (mi, (f, m)) in members.iter().zip(&mats).enumerate() {
            let Some(src) = f.meshes[lod].as_ref().and_then(|h| meshes.get(h)) else {
                continue;
            };
            let mut mesh = src.clone();
            let n = mesh.count_vertices();
            if colours {
                let c = m.base.base_color.to_linear();
                let r = m.base.perceptual_roughness;
                let own = mesh.attribute(Mesh::ATTRIBUTE_COLOR).cloned();
                let values: Vec<[f32; 4]> = match own {
                    // A coalesced family: its slot colours, its roughness in A when it varies.
                    Some(bevy::mesh::VertexAttributeValues::Float32x4(v)) => v
                        .into_iter()
                        .map(|[cr, cg, cb, ca]| {
                            let a = if !vary || has(m, FLAG_VERTEX_ROUGHNESS) {
                                ca
                            } else {
                                r
                            };
                            [cr, cg, cb, a]
                        })
                        .collect(),
                    Some(_) => return None,
                    None => vec![[c.red, c.green, c.blue, if vary { r } else { 1.0 }]; n],
                };
                mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, values);
            }
            mesh.insert_attribute(ATTRIBUTE_KIT_MEMBER, vec![mi as u32; n]);
            match out.as_mut() {
                None => out = Some(mesh),
                Some(o) => {
                    if let Err(e) = o.merge(&mesh) {
                        warn!("play: shared group merge failed: {e}");
                        return None;
                    }
                }
            }
        }
        *slot = out.map(|m| meshes.add(m));
    }
    let mut base = mats[0].clone();
    if colours {
        let a = base.base.base_color.alpha();
        base.base.base_color = Color::LinearRgba(LinearRgba::new(1.0, 1.0, 1.0, a));
        base.extension.params.flags |= FLAG_SLOT_COLORS;
    }
    if vary {
        base.base.perceptual_roughness = 1.0;
        base.extension.params.flags |= FLAG_VERTEX_ROUGHNESS;
    }
    let key = StandardMaterialKey::from(&base.base).bits();
    let mut label: Vec<&str> = members.iter().map(|f| f.key.0.as_str()).collect();
    label.dedup();
    let label: Arc<str> = Arc::from(label.join("+"));
    let same_maps = canonical.iter().all(|c| *c == canonical[0]);
    let mut array_bytes = 0u64;
    let material = if same_maps {
        SharedMaterial::Kit(materials.add(base))
    } else {
        let mut table = KitLayerTable::default();
        let mut layers: [Vec<AssetId<Image>>; CHANNELS] = Default::default();
        for (mi, c) in canonical.iter().enumerate() {
            for ch in 0..CHANNELS {
                if let Some(id) = c[ch] {
                    let l = match layers[ch].iter().position(|x| *x == id) {
                        Some(l) => l,
                        None => {
                            layers[ch].push(id);
                            layers[ch].len() - 1
                        }
                    };
                    table.layers[mi][ch] = l as u32;
                }
            }
        }
        array_bytes = layers
            .iter()
            .flatten()
            .filter_map(|id| images.get(*id).map(gpu_bytes))
            .sum();
        let [albedo, orm, normal, masks] = layers.map(|ids| array_image(&ids, images, copies));
        let arrays_mat = KitArrayMaterial {
            params: base.extension.params,
            base: base.base,
            albedo,
            orm,
            normal,
            masks,
            layers: table,
        };
        SharedMaterial::Arrays(arrays.add(arrays_mat))
    };
    Some(SharedGroup {
        members: members.iter().map(|f| f.key.clone()).collect(),
        meshes: merged,
        material,
        key,
        label,
        array_bytes,
    })
}

/// One `texture_2d_array` for `ids` in order (each image's whole mip chain as a layer), or `None`
/// for a channel no member has. It is created empty and filled on the GPU from the members'
/// uploaded maps (`hex_render::kit_arrays::KitArrayCopies`), so no texel is copied in the main world.
/// The GPU bytes of one image's mip chain, from its descriptor (the main world may hold no pixels).
fn gpu_bytes(img: &Image) -> u64 {
    let d = &img.texture_descriptor;
    let (bw, bh) = d.format.block_dimensions();
    let block = u64::from(d.format.block_copy_size(None).unwrap_or(4));
    (0..d.mip_level_count)
        .map(|m| {
            let s = d.size.mip_level_size(m, d.dimension);
            u64::from(s.width.div_ceil(bw)) * u64::from(s.height.div_ceil(bh)) * block
        })
        .sum::<u64>()
        * u64::from(d.size.depth_or_array_layers)
}

fn array_image(
    ids: &[AssetId<Image>],
    images: &mut Assets<Image>,
    copies: &mut KitArrayCopies,
) -> Option<Handle<Image>> {
    let mut img = images.get(*ids.first()?)?.clone();
    let size = img.texture_descriptor.size;
    img.texture_descriptor.size = Extent3d {
        width: size.width,
        height: size.height,
        depth_or_array_layers: ids.len() as u32,
    };
    img.texture_descriptor.usage |= TextureUsages::COPY_DST;
    img.data = None;
    img.copy_on_resize = false;
    img.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..default()
    });
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
    let h = images.add(img);
    copies.0.push(KitArrayCopy {
        array: h.id(),
        layers: ids.to_vec(),
    });
    Some(h)
}

/// The ids of a pack's pieces of kind `prop` and `tree` (shared grouping's candidates).
pub(super) fn candidates(manifest: &hex_assets::KitManifest, pack: &str) -> BTreeSet<String> {
    manifest
        .pack_pieces(pack)
        .filter(|p| {
            matches!(
                p.kind,
                hex_assets::PieceKind::Prop | hex_assets::PieceKind::Tree
            )
        })
        .map(|p| p.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    fn tri() -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 0.0, 1.0]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0, 0.0]; 3])
        .with_inserted_indices(Indices::U16(vec![0, 1, 2]))
    }

    fn image(value: u8) -> Image {
        Image::new_fill(
            Extent3d {
                width: 4,
                height: 4,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[value, value, value, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        )
    }

    /// Two variants of one stem, each with its own albedo map of one size and format, and two pieces
    /// whose masks maps are byte-identical. With arrays allowed the variants share a texture-array
    /// group; on the PNG family no array is built (the variants stay apart) while the identical-map
    /// pair still shares a `KitMaterial`.
    #[test]
    fn the_png_family_builds_no_texture_arrays() {
        assert!(arrays_for(hex_assets::TextureFamily::Bc7));
        assert!(arrays_for(hex_assets::TextureFamily::Astc));
        assert!(!arrays_for(hex_assets::TextureFamily::Png));
        for with_arrays in [true, false] {
            let mut meshes = Assets::<Mesh>::default();
            let mut materials = Assets::<KitMaterial>::default();
            let mut array_mats = Assets::<KitArrayMaterial>::default();
            let mut images = Assets::<Image>::default();
            let mut copies = KitArrayCopies::default();
            let mut families = vec![];
            let mut add = |id: &str, albedo: Option<u8>, masks: u8| {
                let mut m = KitMaterial::default();
                m.base.base_color_texture = albedo.map(|v| images.add(image(v)));
                m.extension.masks = Some(images.add(image(masks)));
                let h = materials.add(m);
                families.push(FamilyInfo {
                    key: (id.to_owned(), h.id(), 0),
                    material: h,
                    meshes: [
                        Some(meshes.add(tri())),
                        Some(meshes.add(tri())),
                        Some(meshes.add(tri())),
                    ],
                });
            };
            add("rock", Some(10), 1);
            add("rock_b", Some(20), 2);
            add("stones", None, 7);
            add("stones_b", None, 7);
            let groups = build_groups(
                &families,
                with_arrays,
                &mut meshes,
                &mut materials,
                &mut array_mats,
                &mut images,
                &mut copies,
            );
            let arrays = groups
                .iter()
                .filter(|g| matches!(g.material, SharedMaterial::Arrays(_)))
                .count();
            let plain: Vec<&str> = groups
                .iter()
                .filter(|g| matches!(g.material, SharedMaterial::Kit(_)))
                .map(|g| g.label.as_ref())
                .collect();
            assert_eq!(plain, ["stones+stones_b"], "with_arrays {with_arrays}");
            if with_arrays {
                assert_eq!(arrays, 1);
                assert!(!copies.0.is_empty() && !array_mats.is_empty());
            } else {
                assert_eq!(arrays, 0);
                assert!(copies.0.is_empty() && array_mats.is_empty());
            }
        }
    }

    #[test]
    fn stems_drop_the_variant_letter() {
        assert_eq!(stem("tree_forest_b"), "tree_forest");
        assert_eq!(stem("wildflower_single_e"), "wildflower_single");
        assert_eq!(stem("tree_forest"), "tree_forest");
        assert_eq!(stem("hedge_run_b"), "hedge_run");
        assert_eq!(stem("river_stones_a"), "river_stones_a");
    }
}
