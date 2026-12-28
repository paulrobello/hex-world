//! Settled kit parts draw through GPU instance records. Tile roots and scatter layout records
//! remain authoritative.
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::pbr::StandardMaterialKey;
use bevy::prelude::*;
use hex_core::{Axial, HEX_RADIUS, TileDef};
use hex_render::{
    chunks::chunk_center,
    kit_instances::{
        GpuKitInstance, KitChunk, KitGpuMeta, KitInstanceSet, KitInstanceSetData, KitShadowProxy,
        KitShadowProxyDraw, KitSlot, KitSlotDraw, lod_map, shadow_proxy,
    },
    kit_material::{FLAG_WIND_PLANT, FLAG_WIND_TREE},
    kit_runtime::KitRotor,
    lighthouse::LighthouseLamp,
    scene::{Lod, LodCover, lod_cover_range, lod_range},
    season::SeasonTurn,
    volcano::VolcanoLava,
    wind::Season,
};

use super::{
    KitMaterial, KitPart, PlayCatalog, PlaySpawned, PlayTile, PlayView, RisePart, SceneEntity,
    coalesce::CoalescedGroup, rise::PlayRises,
};

#[derive(Clone)]
struct Part {
    entity: Entity,
    parent: Entity,
    mesh: Handle<Mesh>,
    material: Handle<KitMaterial>,
    local: Transform,
    world: Transform,
    rise: Option<RisePart>,
    lod: u8,
    cover: Option<LodCover>,
    /// A soil wall or its top, tagged again when it is handed back so a tunnel can open it.
    wall: Option<super::tunnels::WallPart>,
}

struct Tile {
    cell: Axial,
    parts: Vec<Part>,
}

#[derive(Resource, Default)]
pub(super) struct PlayChunks {
    tiles: HashMap<Entity, Tile>,
    dirty: HashSet<Axial>,
    pending: bool,
    /// The (slot, LOD) draw entities of the current instance set.
    slot_entities: Vec<Entity>,
    /// Far-cascade shadow proxies per proxy-chunk centre, kept while their parts are unchanged.
    proxies: HashMap<Axial, ChunkProxy>,
    /// The shadow-proxy draw entities of the current instance set.
    proxy_entities: Vec<Entity>,
    /// Builds no proxies, as the process's `shadow_proxy=off` does (tests set it directly).
    proxies_off: bool,
}

/// The hexes per shadow-proxy chunk (`chunk_center`'s radius-7 super-hexes). A far cascade's
/// proxy draws are at least one run per chunk it reads, so the chunk is the draw unit: 169 hexes
/// drew fewer far-cascade draws than 19 or 331 on the 2,066-tile save
/// (`docs/perf/shadow-proxies-2026-12-02/`), and a placement re-merges one chunk.
const PROXY_CHUNK: u32 = 169;

/// The `StandardMaterialKey` bits a shadow draw's raster state reads (cull mode, depth bias): the
/// proxies group parts by them, so each part casts with the raster state its slot casts with.
const PROXY_GROUP_BITS: u64 = 0b11 | (0xFFFF_FFFF << 32);

/// One chunk's cached shadow proxies, one per group, and the signature of the parts they hold.
struct ChunkProxy {
    sig: u64,
    groups: Vec<ProxyGroup>,
}

struct ProxyGroup {
    key: u64,
    material: Handle<KitMaterial>,
    mesh: Handle<Mesh>,
    cells: Vec<(Axial, Range<u32>)>,
    bytes: u64,
}

/// One placement of a proxy-eligible slot.
struct ProxyPart {
    cell: Axial,
    key: u64,
    material: Handle<KitMaterial>,
    mesh: Handle<Mesh>,
    world: Transform,
}

/// Whether family `fid` drawn with `material` casts far shadows through the chunk proxies, and if so
/// its group bits and the mesh drawing its LOD2 range (`docs/superpowers/specs/2026-12-02-far-cascade-shadow-proxies-design.md`):
/// opaque, still (a proxy cannot sway, and the owner keeps foliage sway in every cascade), with a
/// LOD2-range mesh of indexed triangles.
fn proxy_source(
    families: &KitFamilies,
    fid: u32,
    material: &Handle<KitMaterial>,
    materials: &Assets<KitMaterial>,
    meshes: &Assets<Mesh>,
) -> Option<(u64, Handle<Mesh>)> {
    let m = materials.get(material)?;
    if !matches!(m.base.alpha_mode, AlphaMode::Opaque)
        || m.extension.params.flags & (FLAG_WIND_TREE | FLAG_WIND_PLANT) != 0
    {
        return None;
    }
    let meshes3 = families.meshes_of(fid);
    let lod = lod_map(std::array::from_fn(|l| meshes3[l].is_some()))[2]?;
    let mesh = meshes3[lod as usize].clone()?;
    let data = meshes.get(&mesh)?;
    let usable = data.primitive_topology() == PrimitiveTopology::TriangleList
        && data.indices().is_some()
        && matches!(
            data.attribute(Mesh::ATTRIBUTE_POSITION),
            Some(VertexAttributeValues::Float32x3(_))
        );
    usable.then(|| {
        (
            StandardMaterialKey::from(&m.base).bits() & PROXY_GROUP_BITS,
            mesh,
        )
    })
}

/// Merges `parts` (in cell order) into one world-space, positions-only triangle list: vertices weld
/// on their exact world-space bits (so no position moves), triangles that weld to a point or an
/// edge are dropped (they cover no texel), and each cell gets its index range.
#[allow(clippy::type_complexity)]
fn merge_proxy(
    parts: &[(Axial, &Mesh, &Transform)],
) -> (Vec<[f32; 3]>, Vec<u32>, Vec<(Axial, Range<u32>)>) {
    let (mut positions, mut indices) = (vec![], vec![]);
    let mut cells: Vec<(Axial, Range<u32>)> = vec![];
    let mut weld: HashMap<[u32; 3], u32> = HashMap::new();
    for &(cell, mesh, world) in parts {
        let start = indices.len() as u32;
        if let (Some(VertexAttributeValues::Float32x3(p)), Some(ix)) =
            (mesh.attribute(Mesh::ATTRIBUTE_POSITION), mesh.indices())
        {
            let mut remap = Vec::with_capacity(p.len());
            for v in p {
                let w = world.transform_point(Vec3::from(*v)).to_array();
                let at = *weld.entry(w.map(f32::to_bits)).or_insert_with(|| {
                    positions.push(w);
                    positions.len() as u32 - 1
                });
                remap.push(at);
            }
            let ix: Vec<usize> = ix.iter().collect();
            for [i, j, k] in ix.as_chunks::<3>().0 {
                let (Some(&a), Some(&b), Some(&c)) = (remap.get(*i), remap.get(*j), remap.get(*k))
                else {
                    continue;
                };
                if a != b && b != c && a != c {
                    indices.extend([a, b, c]);
                }
            }
        }
        let end = indices.len() as u32;
        match cells.last_mut() {
            Some((c, r)) if *c == cell => r.end = end,
            _ => cells.push((cell, start..end)),
        }
    }
    (positions, indices, cells)
}

/// The signature of a chunk's proxy parts: their cells, groups, meshes and world transforms.
fn proxy_signature(parts: &[ProxyPart]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::hash::DefaultHasher::new();
    for p in parts {
        (p.cell.q, p.cell.r, p.key, p.mesh.id(), p.material.id()).hash(&mut h);
        placement_bits(&p.world).hash(&mut h);
    }
    h.finish()
}

/// Merges one chunk's proxy parts into one mesh per group, in group order.
fn build_chunk_proxy(parts: &[ProxyPart], sig: u64, meshes: &mut Assets<Mesh>) -> ChunkProxy {
    let mut by_key: std::collections::BTreeMap<u64, Vec<&ProxyPart>> = Default::default();
    for p in parts {
        by_key.entry(p.key).or_default().push(p);
    }
    let mut groups = vec![];
    for (key, parts) in by_key {
        let (positions, indices, cells) = {
            let sources: Vec<(Axial, &Mesh, &Transform)> = parts
                .iter()
                .filter_map(|p| meshes.get(&p.mesh).map(|m| (p.cell, m, &p.world)))
                .collect();
            merge_proxy(&sources)
        };
        if indices.is_empty() {
            continue;
        }
        let bytes = positions.len() as u64 * 12 + indices.len() as u64 * 4;
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_indices(Indices::U32(indices));
        groups.push(ProxyGroup {
            key,
            material: parts[0].material.clone(),
            mesh: meshes.add(mesh),
            cells,
            bytes,
        });
    }
    ChunkProxy { sig, groups }
}

/// Maps every kit part mesh to its (family, LOD): a family is one piece body primitive across
/// the three LODs, identified by (piece, material, ordinal among that material's primitives in
/// the LOD), so a LOD that drops a slot leaves the other slots' families paired. Parts without
/// an entry stay on the per-entity path. The slots of a coalesced group
/// ([`super::coalesce`]) share one family that draws the group's merged meshes with its merged
/// material.
#[derive(Resource, Default)]
pub(super) struct KitFamilies {
    family_of: HashMap<AssetId<Mesh>, (u32, u8)>,
    meshes_of: HashMap<u32, [Option<Handle<Mesh>>; 3]>,
    piece_of: HashMap<u32, Arc<str>>,
    /// A coalesced family's merged material (the members' own materials are not drawn).
    material_of: HashMap<u32, Handle<KitMaterial>>,
}

impl KitFamilies {
    #[allow(clippy::type_complexity)]
    pub(super) fn build(
        pieces: &HashMap<String, Vec<KitPart>>,
        coalesced: &HashMap<String, Vec<CoalescedGroup>>,
    ) -> Self {
        let mut out = Self::default();
        let mut intern: HashMap<(String, AssetId<KitMaterial>, u32), u32> = HashMap::new();
        let mut next: u32 = 0;
        let mut ids: Vec<_> = pieces.keys().cloned().collect();
        ids.sort();
        for id in ids {
            let groups = coalesced.get(&id).map_or(&[][..], Vec::as_slice);
            let mut seen: HashMap<(AssetId<KitMaterial>, usize), u32> = HashMap::new();
            for part in &pieces[&id] {
                if part.rotor.is_some() {
                    continue;
                }
                // A coalesced slot: the group's family, numbered at its first member part.
                if let Some(g) = groups
                    .iter()
                    .find(|g| g.members.contains(&part.material.id()))
                {
                    let fid = *intern
                        .entry((id.clone(), g.material.id(), 0))
                        .or_insert_with(|| {
                            let fid = next;
                            next += 1;
                            out.meshes_of.insert(fid, g.meshes.clone());
                            out.piece_of.insert(fid, Arc::from(id.as_str()));
                            out.material_of.insert(fid, g.material.clone());
                            fid
                        });
                    out.family_of.insert(part.mesh.id(), (fid, part.lod as u8));
                    continue;
                }
                let n = seen.entry((part.material.id(), part.lod)).or_default();
                let ord = *n;
                *n += 1;
                let fid = *intern
                    .entry((id.clone(), part.material.id(), ord))
                    .or_insert_with(|| {
                        let fid = next;
                        next += 1;
                        out.meshes_of.insert(fid, [None, None, None]);
                        out.piece_of.insert(fid, Arc::from(id.as_str()));
                        fid
                    });
                out.family_of.insert(part.mesh.id(), (fid, part.lod as u8));
                out.meshes_of.get_mut(&fid).expect("inserted above")[part.lod] =
                    Some(part.mesh.clone());
            }
        }
        out
    }

    fn family_of(&self, mesh: AssetId<Mesh>) -> Option<(u32, u8)> {
        self.family_of.get(&mesh).copied()
    }

    /// How many families (instanced draw slots) the built kit has.
    pub(super) fn count(&self) -> usize {
        self.meshes_of.len()
    }

    /// The material family `family` draws with: a coalesced family's merged one, else `part`'s.
    fn material_of(&self, family: u32, part: &Handle<KitMaterial>) -> Handle<KitMaterial> {
        self.material_of
            .get(&family)
            .cloned()
            .unwrap_or_else(|| part.clone())
    }

    fn piece_of(&self, family: u32) -> Arc<str> {
        self.piece_of
            .get(&family)
            .cloned()
            .unwrap_or_else(|| Arc::from(""))
    }

    fn meshes_of(&self, family: u32) -> [Option<Handle<Mesh>>; 3] {
        self.meshes_of
            .get(&family)
            .cloned()
            .unwrap_or([None, None, None])
    }
}
/// How far from a footprint's ring cell `sync` redraws pieces: a field's boundaries read the
/// tiles up to two cells away (`boundary::within(_, 2)` there), which also covers the pair pieces
/// and buffer stops of the ring's neighbours.
const RING_REACH: i32 = 2;

/// Restore the original hierarchy before the normal tile sync starts a sink or replaces children.
/// A single tile change restores the tiles beside it, and the field tiles within two cells while
/// boundaries are drawn (`sync`'s `near_fields`); a footprint tile change restores every tile
/// within [`RING_REACH`] of its ring cells. A tunnel completed or broken restores all its cells,
/// however far from the change, so `tunnels::cut_walls` finds their walls.
#[allow(clippy::too_many_arguments)]
pub(super) fn restore(
    mut commands: Commands,
    view: Res<PlayView>,
    catalog: Res<PlayCatalog>,
    spawned: Option<ResMut<PlaySpawned>>,
    mut chunks: ResMut<PlayChunks>,
    parents: Query<(), With<Transform>>,
    no_bounds: Option<Res<super::NoBoundaries>>,
    mut tunnels: Local<Vec<hex_core::Tunnel>>,
) {
    let Some(mut spawned) = spawned else { return };
    let refresh = !spawned.refresh.is_empty() || spawned.rebuild || spawned.epoch != view.epoch;
    if !refresh && !view.is_changed() {
        return;
    }
    let want: HashMap<_, _> = view.tiles.iter().map(|t| (t.cell, t)).collect();
    let old: HashMap<_, _> = spawned.tiles.iter().map(|(c, (t, _))| (*c, t)).collect();
    let changed: BTreeSet<Axial> = old
        .keys()
        .chain(want.keys())
        .copied()
        .filter(|c| old.get(c) != want.get(c))
        .collect();
    // A footprint coming or going changes its ring cells too, as in `sync`.
    let mega = |t: Option<&&PlayTile>| {
        t.is_some_and(|t| catalog.0.get(&t.tile).is_some_and(TileDef::is_mega))
    };
    let rings: Vec<Axial> = changed
        .iter()
        .filter(|&&c| view.is_footprint(c) || mega(old.get(&c)))
        .flat_map(|&c| hex_core::footprint::members(c))
        .collect();
    let bored: HashSet<Axial> = tunnels
        .iter()
        .filter(|t| !view.tunnels.contains(t))
        .chain(view.tunnels.iter().filter(|t| !tunnels.contains(t)))
        .flat_map(|t| t.cover.iter().copied().chain([t.a, t.b]))
        .collect();
    tunnels.clone_from(&view.tunnels);
    let field_tile = |c: Axial| {
        no_bounds.is_none()
            && super::occupant_def(&view, &catalog.0, c)
                .is_some_and(|(def, ..)| hex_core::boundary::FIELD_TILES.contains(&def.id.as_str()))
    };
    let roots: Vec<_> = chunks
        .tiles
        .iter()
        .filter(|(root, tile)| {
            refresh
                || !parents.contains(**root)
                || bored.contains(&tile.cell)
                || changed.iter().any(|c| c.distance(tile.cell) <= 1)
                || rings.iter().any(|c| c.distance(tile.cell) <= RING_REACH)
                || (field_tile(tile.cell) && changed.iter().any(|c| c.distance(tile.cell) <= 2))
        })
        .map(|(root, _)| *root)
        .collect();
    for root in roots {
        let tile = chunks.tiles.remove(&root).expect("cached tile");
        chunks.dirty.insert(chunk_center(tile.cell, 19));
        for part in tile.parts {
            if !parents.contains(part.parent) {
                continue;
            }
            let mut e = commands.spawn((
                Mesh3d(part.mesh),
                MeshMaterial3d(part.material),
                part.local,
                Lod(part.lod),
                part.cover
                    .map_or_else(|| lod_range(part.lod as usize), lod_cover_range),
                SceneEntity,
                ChildOf(part.parent),
            ));
            if let Some(rise) = part.rise {
                e.insert(rise);
            }
            if let Some(cover) = part.cover {
                e.insert(cover);
            }
            if let Some(wall) = part.wall {
                e.insert(wall);
            }
            let restored = e.id();
            if let Some(ids) = spawned
                .bypass_change_detection()
                .pair_entities
                .get_mut(&tile.cell)
            {
                for id in ids.iter_mut().filter(|id| **id == part.entity) {
                    *id = restored;
                }
            }
        }
    }
}

/// Runs after rise posing, using local hierarchy transforms rather than last frame's globals.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn settle(
    mut commands: Commands,
    spawned: Option<Res<PlaySpawned>>,
    rises: Res<PlayRises>,
    mut chunks: ResMut<PlayChunks>,
    mut meshes: ResMut<Assets<Mesh>>,
    materials: Res<Assets<KitMaterial>>,
    families: Option<Res<KitFamilies>>,
    config: Res<hex_render::RenderConfig>,
    mut report: ResMut<super::scatter::ScatterReport>,
    parts: Query<
        (
            Entity,
            &Mesh3d,
            &MeshMaterial3d<KitMaterial>,
            &Transform,
            Option<&RisePart>,
            &Lod,
            Option<&LodCover>,
            Option<&super::tunnels::WallPart>,
            Option<&super::tunnels::WallCut>,
        ),
        // An instance has no visibility: a portal's back wall and open lining, which
        // `tunnels::portal_slots` hides and shows, stay entities.
        (
            Without<KitRotor>,
            Without<LighthouseLamp>,
            Without<super::tunnels::TunnelSlot>,
        ),
    >,
    hierarchy: Query<(&Transform, Option<&ChildOf>)>,
    children: Query<&Children>,
    rotors: Query<(), Or<(With<KitRotor>, With<LighthouseLamp>, With<VolcanoLava>)>>,
    (groups, scatter, mut late): (
        Query<(), Added<super::scatter::ScatterGroup>>,
        Option<Res<super::scatter::PlayScatter>>,
        Local<bool>,
    ),
    (herd, season): (
        Query<(), With<crate::farm::HerdAnimal>>,
        (Option<Res<Season>>, Option<Res<SeasonTurn>>),
    ),
) {
    let Some(spawned) = spawned else { return };
    if config.kit_hooks == hex_render::KitHooks::Autumn {
        return;
    }
    // Budgeted web scatter can arrive after the tile settled. Collect once at the end of the wave.
    *late |= !groups.is_empty();
    if *late && !scatter.is_some_and(|s| s.pending) {
        chunks.pending = true;
        *late = false;
    }
    if spawned.is_changed() || rises.is_changed() {
        chunks.pending = true;
    }
    // Continuous placements fast-forward earlier rises. Keep their meshes individual until the
    // wave ends so each chunk merges once rather than once per placement.
    let collect = chunks.pending && rises.rising().next().is_none();
    if !collect && chunks.dirty.is_empty() {
        if report.is_changed() {
            update_report(&chunks, &mut report);
        }
        return;
    }
    let mut candidates = vec![];
    if collect {
        chunks.pending = false;
        for (cell, (_, root)) in &spawned.tiles {
            if spawned.hidden.contains_key(cell) || !rises.settled_cell(*cell) {
                continue;
            }
            let Ok((transform, _)) = hierarchy.get(*root) else {
                continue;
            };
            let mut stack = vec![(*root, *transform)];
            while let Some((parent, world)) = stack.pop() {
                let Ok(descendants) = children.get(parent) else {
                    continue;
                };
                for entity in descendants.iter() {
                    // A wandering animal moves every frame: its parts stay on the per-entity path.
                    if herd.contains(entity) {
                        continue;
                    }
                    let Ok((local, _)) = hierarchy.get(entity) else {
                        continue;
                    };
                    let world = world * *local;
                    candidates.push((entity, parent, *root, *cell, world));
                    stack.push((entity, world));
                }
            }
        }
    }
    for (entity, parent, root, cell, world) in candidates {
        let Ok((_, mesh, material, local, rise, lod, cover, wall, cut)) = parts.get(entity) else {
            continue;
        };
        // One record draws every LOD of a part's family, so an LOD whose mesh a tunnel left whole
        // would bring back the others' uncut ones.
        if cut.is_some_and(super::tunnels::WallCut::is_open) {
            continue;
        }
        if children
            .get(entity)
            .is_ok_and(|cs| cs.iter().any(|e| rotors.contains(e)))
        {
            continue;
        }
        // Parts of a piece whose pack arrived without a full LOD family stay per-entity.
        let Some(families) = families.as_ref() else {
            continue;
        };
        if families.family_of(mesh.0.id()).is_none() {
            continue;
        }
        chunks
            .tiles
            .entry(root)
            .or_insert_with(|| Tile {
                cell,
                parts: vec![],
            })
            .parts
            .push(Part {
                entity,
                parent,
                mesh: mesh.0.clone(),
                material: material.0.clone(),
                local: *local,
                world,
                rise: rise.copied(),
                lod: lod.0,
                cover: cover.copied(),
                wall: wall.copied(),
            });
        chunks.dirty.insert(chunk_center(cell, 19));
        commands.entity(entity).try_despawn();
    }
    if !chunks.dirty.is_empty() {
        let families = families.as_ref().expect("families");
        let proxies = !chunks.proxies_off && shadow_proxy().threshold.is_some();
        rebuild(
            &mut commands,
            &mut chunks,
            &mut meshes,
            &materials,
            families,
            (
                proxies,
                (
                    season.0.map_or(Season::Summer, |s| *s),
                    season.1.map_or_else(SeasonTurn::default, |t| *t),
                ),
            ),
        );
    }
    update_report(&chunks, &mut report);
}

/// Rebuilds the whole instance set from the cached parts and respawns the draw-slot entities.
/// Settles are wave-batched, so this runs at most once per rise wave or tile change.
fn rebuild(
    commands: &mut Commands,
    chunks: &mut PlayChunks,
    meshes: &mut Assets<Mesh>,
    materials: &Assets<KitMaterial>,
    families: &KitFamilies,
    (proxies_on, season): (bool, (Season, SeasonTurn)),
) {
    chunks.dirty.clear();
    for e in chunks
        .slot_entities
        .drain(..)
        .chain(chunks.proxy_entities.drain(..))
    {
        commands.entity(e).try_despawn();
    }
    // One culling cell per tile (owner A2 Q3 O6: a close camera or a near cascade culls tile by
    // tile), ordered by cell so the set is deterministic, and slot instances ordered cell-major
    // so each cell owns a contiguous per-slot range.
    let mut grouped: Vec<(Axial, Vec<&Tile>)> = vec![];
    let mut chunk_of: HashMap<Axial, usize> = HashMap::new();
    for tile in chunks.tiles.values() {
        let centre = tile.cell;
        let ci = *chunk_of.entry(centre).or_insert_with(|| {
            grouped.push((centre, vec![]));
            grouped.len() - 1
        });
        grouped[ci].1.push(tile);
    }
    grouped.sort_by_key(|(centre, _)| (centre.q, centre.r));
    let mut slots: Vec<(u32, Handle<KitMaterial>, Vec<GpuKitInstance>)> = vec![];
    let mut slot_of: HashMap<(u32, AssetId<KitMaterial>), usize> = HashMap::new();
    // Per slot, its shadow-proxy source when it is eligible; the eligible placements per proxy
    // chunk, in cell order.
    let mut slot_proxy: Vec<Option<(u64, Handle<Mesh>)>> = vec![];
    let mut proxy_parts: std::collections::BTreeMap<(i32, i32), Vec<ProxyPart>> =
        Default::default();
    let mut per_chunk: Vec<(Vec3, Aabb, Aabb, Vec<Range<u32>>)> = vec![];
    let mut local_bounds: HashMap<AssetId<Mesh>, (Vec3, Vec3)> = HashMap::new();
    // One instance per placement: a family's three LOD parts share it, so the first LOD seen
    // represents it and its siblings are dropped (the LOD draw picks the mesh, not the record).
    // A placement is its parent plus its local transform: scatter puts every tree of a tile
    // under one group entity, so the parent alone would collapse them into one record.
    #[allow(clippy::type_complexity)]
    let mut seen: HashSet<(u32, AssetId<KitMaterial>, Entity, [u32; 10])> = HashSet::new();
    for (centre, tiles) in &grouped {
        let [x, z] = centre.to_world(HEX_RADIUS);
        let origin = Vec3::new(x, 0.0, z);
        let mut ranges = vec![0..0u32; slots.len()];
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let (mut origin_lo, mut origin_hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for tile in tiles {
            for part in &tile.parts {
                let Some((fid, lod)) = families.family_of(part.mesh.id()) else {
                    continue;
                };
                // A coalesced slot's parts share their group's family and merged material, so
                // one placement of the piece instances the group once.
                let material = families.material_of(fid, &part.material);
                if !seen.insert((fid, material.id(), part.parent, placement_bits(&part.local))) {
                    continue;
                }
                // The drawn mesh's bounds: a coalesced family draws its merged mesh.
                let drawn = families.meshes_of(fid)[lod as usize]
                    .clone()
                    .unwrap_or_else(|| part.mesh.clone());
                let (blo, bhi) = *local_bounds
                    .entry(drawn.id())
                    .or_insert_with(|| mesh_bounds(meshes.get(&drawn)));
                let (min, max) = bounds_of(&blo, &bhi, &part.world);
                lo = lo.min(min);
                hi = hi.max(max);
                origin_lo = origin_lo.min(part.world.translation);
                origin_hi = origin_hi.max(part.world.translation);
                let si = *slot_of.entry((fid, material.id())).or_insert_with(|| {
                    slots.push((fid, material.clone(), vec![]));
                    ranges.resize(slots.len(), 0..0);
                    slots.len() - 1
                });
                if si == slot_proxy.len() {
                    slot_proxy.push(
                        proxies_on
                            .then(|| proxy_source(families, fid, &material, materials, meshes))
                            .flatten(),
                    );
                }
                if let Some((key, mesh)) = &slot_proxy[si] {
                    let c = chunk_center(*centre, PROXY_CHUNK);
                    proxy_parts.entry((c.q, c.r)).or_default().push(ProxyPart {
                        cell: *centre,
                        key: *key,
                        material: material.clone(),
                        mesh: mesh.clone(),
                        world: part.world,
                    });
                }
                let start = slots[si].2.len() as u32;
                slots[si].2.push(GpuKitInstance {
                    rotation: part.world.rotation.to_array(),
                    // World space: kit_instances.wesl builds world_from_local from the record
                    // alone, with no chunk origin to add back.
                    translation: part.world.translation.to_array(),
                    tag: season_tag(materials, &material, season, part.world.translation),
                    scale: part.world.scale.to_array(),
                    _pad: 0,
                });
                if ranges[si].is_empty() {
                    ranges[si] = start..start + 1;
                } else {
                    ranges[si].end += 1;
                }
            }
        }
        per_chunk.push((
            origin,
            Aabb::from_min_max(lo, hi),
            Aabb::from_min_max(origin_lo, origin_hi),
            ranges,
        ));
    }
    // The ranges were accumulated as within-slot instance positions; the draw path indexes the
    // flat record array (slot-major), so lift them by each slot's offset, keeping only the slots
    // each cell holds (sparse, in slot order).
    let slot_count = slots.len();
    let mut offsets = vec![0u32; slot_count];
    let mut acc = 0u32;
    for (si, (_, _, instances)) in slots.iter().enumerate() {
        offsets[si] = acc;
        acc += instances.len() as u32;
    }
    #[allow(clippy::type_complexity)]
    let per_chunk: Vec<(Vec3, Aabb, Aabb, Vec<(u32, Range<u32>)>)> = per_chunk
        .into_iter()
        .map(|(centre, aabb, origins, ranges)| {
            let sparse = ranges
                .into_iter()
                .enumerate()
                .filter(|(_, r)| r.start < r.end)
                .map(|(si, r)| (si as u32, offsets[si] + r.start..offsets[si] + r.end))
                .collect();
            (centre, aabb, origins, sparse)
        })
        .collect();
    // Concatenate slot instances and derive the per-chunk ranges into the flat record buffer.
    let mut pieces: Vec<GpuKitInstance> = vec![];
    let mut out_slots: Vec<KitSlot> = vec![];
    let mut meta: Vec<KitGpuMeta> = vec![];
    for (fid, material, instances) in &slots {
        let meshes3 = families.meshes_of(*fid);
        let tri = |h: Option<&Handle<Mesh>>| {
            h.and_then(|h| meshes.get(h))
                .map_or(0, |m| m.indices().map_or(0, Indices::len) as u32)
        };
        let tris = [
            tri(meshes3[0].as_ref()),
            tri(meshes3[1].as_ref()),
            tri(meshes3[2].as_ref()),
        ];
        let mesh_ids = std::array::from_fn(|i| meshes3[i].as_ref().map(|h| h.id()));
        for h in &meshes3 {
            meta.push(gpu_meta(h.as_ref().and_then(|h| meshes.get(h))));
        }
        pieces.extend(instances.iter().copied());
        out_slots.push(KitSlot {
            mesh: mesh_ids,
            tris,
            material: material.id(),
            // The per-entity path's `StandardMaterialKey`: normal map, cull mode, depth bias.
            key: materials
                .get(material)
                .map_or(0, |m| StandardMaterialKey::from(&m.base).bits()),
            family: *fid,
            piece: families.piece_of(*fid),
        });
    }
    let mut out_chunks: Vec<KitChunk> = vec![];
    for (origin, aabb, origins, ranges) in per_chunk {
        out_chunks.push(KitChunk {
            centre: origin,
            aabb,
            origins,
            ranges,
        });
    }
    let _count = slots.iter().map(|(_, _, i)| i.len()).sum::<usize>();
    for (si, (fid, material, _)) in slots.iter().enumerate() {
        let meshes3 = families.meshes_of(*fid);
        for lod in 0..3u8 {
            if meshes3[lod as usize].is_none() {
                continue;
            }
            // The whole draw, and the band draw of the parts inside a LOD cross-fade band.
            for band in [false, true] {
                chunks.slot_entities.push(
                    commands
                        .spawn((
                            KitSlotDraw {
                                slot: si as u32,
                                lod,
                                band,
                            },
                            MeshMaterial3d(material.clone()),
                            Visibility::Inherited,
                            SceneEntity,
                        ))
                        .id(),
                );
            }
        }
    }
    // The far-cascade shadow proxies: a chunk whose eligible parts are unchanged keeps its meshes.
    let cell_index: HashMap<Axial, u32> = grouped
        .iter()
        .enumerate()
        .map(|(ci, (cell, _))| (*cell, ci as u32))
        .collect();
    let mut cached = std::mem::take(&mut chunks.proxies);
    let (mut proxies, mut proxy_bytes) = (vec![], 0u64);
    let (started, mut built) = (bevy::platform::time::Instant::now(), 0usize);
    for ((q, r), parts) in &proxy_parts {
        let centre = Axial::new(*q, *r);
        let sig = proxy_signature(parts);
        let chunk = match cached.remove(&centre) {
            Some(c) if c.sig == sig => c,
            _ => {
                built += 1;
                build_chunk_proxy(parts, sig, meshes)
            }
        };
        for g in &chunk.groups {
            proxy_bytes += g.bytes;
            proxies.push(KitShadowProxy {
                mesh: g.mesh.id(),
                material: g.material.id(),
                key: g.key,
                cells: g
                    .cells
                    .iter()
                    .filter_map(|(cell, r)| cell_index.get(cell).map(|ci| (*ci, r.clone())))
                    .collect(),
            });
            chunks.proxy_entities.push(
                commands
                    .spawn((
                        KitShadowProxyDraw {
                            proxy: proxies.len() as u32 - 1,
                        },
                        MeshMaterial3d(g.material.clone()),
                        Visibility::Inherited,
                        SceneEntity,
                    ))
                    .id(),
            );
        }
        chunks.proxies.insert(centre, chunk);
    }
    if built > 0 {
        info!(
            "shadow proxies: merged {built} of {} chunks in {:.1} ms ({} bytes)",
            proxy_parts.len(),
            started.elapsed().as_secs_f64() * 1000.0,
            proxy_bytes
        );
    }
    let mut set = KitInstanceSetData {
        pieces,
        slots: out_slots,
        chunks: out_chunks,
        meta,
        version: 0,
        by_slot: vec![],
        proxies,
        proxy_slots: slot_proxy.iter().map(Option::is_some).collect(),
        proxy_bytes,
    };
    set.index_slots();
    commands.insert_resource(KitInstanceSet(Arc::new(set)));
}

/// A settled record's season tag (`kit_material.wesl` reads it as the instance's season index):
/// the slot material's foliage index at the part's world position, 0 for every other slot.
fn season_tag(
    materials: &Assets<KitMaterial>,
    material: &Handle<KitMaterial>,
    (season, turn): (Season, SeasonTurn),
    at: Vec3,
) -> u32 {
    materials.get(material).map_or(0, |m| {
        turn.kit_tag(m.extension.params.flags, season, at.xz())
    })
}

/// The instance set with every record's season tag for `season`, sharing everything else with
/// `set`; `None` when no tag changes. A season change rewrites the records, never the slots, so the
/// draws, meshes and shadow proxies stay as they are.
pub(super) fn retag(
    set: &KitInstanceSetData,
    materials: &Assets<KitMaterial>,
    (season, turn): (Season, SeasonTurn),
) -> Option<KitInstanceSetData> {
    let flags: Vec<u32> = set
        .slots
        .iter()
        .map(|s| {
            materials
                .get(s.material)
                .map_or(0, |m| m.extension.params.flags)
        })
        .collect();
    let mut pieces = set.pieces.clone();
    let mut changed = false;
    for (si, list) in set.by_slot.iter().enumerate() {
        for (_, range) in list {
            for r in &mut pieces[range.start as usize..range.end as usize] {
                let t = Vec3::from_array(r.translation);
                let tag = turn.kit_tag(flags[si], season, t.xz());
                if r.tag != tag {
                    r.tag = tag;
                    changed = true;
                }
            }
        }
    }
    changed.then(|| KitInstanceSetData {
        pieces,
        ..set.clone()
    })
}

/// Rewrites the settled records' season tags when the season changes, and again when it has turned.
pub(super) fn retag_season(
    mut commands: Commands,
    season: Res<Season>,
    turn: Option<Res<SeasonTurn>>,
    mut seen: Local<Option<(Season, Option<Season>)>>,
    set: Option<Res<KitInstanceSet>>,
    materials: Res<Assets<KitMaterial>>,
) {
    let turn = turn.map_or_else(SeasonTurn::default, |t| *t);
    let key = Some((*season, turn.from));
    if *seen == key {
        return;
    }
    *seen = key;
    let Some(set) = set else { return };
    if let Some(next) = retag(&set.0, &materials, (*season, turn)) {
        commands.insert_resource(KitInstanceSet(Arc::new(next)));
    }
}

/// The exact bits of a part's local transform, identifying its placement under the parent.
fn placement_bits(t: &Transform) -> [u32; 10] {
    let (r, p, s) = (t.rotation.to_array(), t.translation, t.scale);
    [p.x, p.y, p.z, r[0], r[1], r[2], r[3], s.x, s.y, s.z].map(f32::to_bits)
}

/// A (slot, LOD) mesh's decompress metadata, mirroring the mesh uniform's `MeshMetadata`
/// (`Mesh::final_aabb` and `final_uv_ranges` are what the allocator uploads).
fn gpu_meta(mesh: Option<&Mesh>) -> KitGpuMeta {
    const ZERO: KitGpuMeta = KitGpuMeta {
        center: [0.0; 3],
        _pad0: 0,
        half: [0.0; 3],
        _pad1: 0,
        uv_a: [0.0; 4],
        uv_b: [0.0; 4],
        lod_range: [0.0; 4],
    };
    let Some(m) = mesh else {
        return ZERO;
    };
    let (center, half, _uv) = match (m.final_aabb, m.final_uv_ranges) {
        (Some(a), uv) => (
            [a.center().x, a.center().y, a.center().z],
            [a.half_size().x, a.half_size().y, a.half_size().z],
            uv,
        ),
        (None, uv) => ([0.0; 3], [0.0; 3], uv),
    };
    let uv = m.final_uv_ranges;
    let uv_a = match uv[0] {
        Some(b) => [b.min.x, b.min.y, b.max.x - b.min.x, b.max.y - b.min.y],
        None => [0.0, 0.0, 1.0, 1.0],
    };
    let uv_b = match uv[1] {
        Some(b) => [b.min.x, b.min.y, b.max.x - b.min.x, b.max.y - b.min.y],
        None => [0.0, 0.0, 1.0, 1.0],
    };
    KitGpuMeta {
        center,
        _pad0: 0,
        half,
        _pad1: 0,
        uv_a,
        uv_b,
        lod_range: [0.0; 4],
    }
}

/// A mesh's local position bounds (`None` mesh: origin).
fn mesh_bounds(mesh: Option<&Mesh>) -> (Vec3, Vec3) {
    let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
        mesh.and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION))
    else {
        return (Vec3::ZERO, Vec3::ZERO);
    };
    let (lo, hi) = p.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(lo, hi), v| (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v))),
    );
    (lo, hi)
}

/// The world-space bounds of `mesh_bounds` transformed by `t` (all eight corners).
fn bounds_of(lo: &Vec3, hi: &Vec3, t: &Transform) -> (Vec3, Vec3) {
    let (mut out_lo, mut out_hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for i in 0..8 {
        let s = Vec3::new(
            if i & 1 == 0 { -1.0 } else { 1.0 },
            if i & 2 == 0 { -1.0 } else { 1.0 },
            if i & 4 == 0 { -1.0 } else { 1.0 },
        );
        let corner = *lo + (Vec3::ONE + s) * 0.5 * (*hi - *lo);
        let p = t.transform_point(corner);
        out_lo = out_lo.min(p);
        out_hi = out_hi.max(p);
    }
    (out_lo, out_hi)
}

fn update_report(chunks: &PlayChunks, report: &mut super::scatter::ScatterReport) {
    if let Ok(mut value) = serde_json::from_str::<serde_json::Value>(&report.0) {
        let unbatched = value["unbatched_entities"]
            .as_u64()
            .or_else(|| value["entities"].as_u64())
            .unwrap_or(0);
        let instanced = chunks.tiles.values().flat_map(|t| &t.parts).count() as u64;
        let draws = chunks.slot_entities.len() as u64;
        value["unbatched_entities"] = unbatched.into();
        value["entities"] = (unbatched.saturating_sub(instanced) + draws).into();
        let json = value.to_string();
        if report.0 != json {
            report.0 = json;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::RiseRole;
    use super::*;

    fn app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.init_resource::<PlayChunks>()
            .init_resource::<PlayView>()
            .init_resource::<PlayCatalog>()
            .init_resource::<PlaySpawned>()
            .init_resource::<PlayRises>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<KitMaterial>>()
            .init_resource::<hex_render::RenderConfig>()
            .init_resource::<super::super::scatter::ScatterReport>();
        // One family per part, as in production: a family is one piece primitive across LODs,
        // and one placement of it instances once. Distinct meshes, one family each.
        let mut app_families = KitFamilies::default();
        let mut handles: Vec<Handle<Mesh>> = vec![];
        {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            for _ in 0..50 {
                handles.push(meshes.add(Cuboid::new(1.0, 2.0, 3.0)));
            }
        }
        for (i, h) in handles.iter().enumerate() {
            app_families.family_of.insert(h.id(), (i as u32, 0));
            app_families
                .meshes_of
                .insert(i as u32, [Some(h.clone()), None, None]);
        }
        app.insert_resource(app_families);
        let root = app
            .world_mut()
            .spawn((Transform::from_xyz(12.0, 0.0, 3.0), Visibility::Inherited))
            .id();
        let mut first = Entity::PLACEHOLDER;
        for (i, h) in handles.iter().enumerate() {
            let local = Transform::from_xyz(i as f32, 0.0, 0.0);
            let id = app
                .world_mut()
                .spawn((
                    Mesh3d(h.clone()),
                    MeshMaterial3d::<KitMaterial>(Handle::default()),
                    local,
                    Lod(0),
                    RisePart::new(Axial::ORIGIN, RiseRole::Edge, local),
                    ChildOf(root),
                ))
                .id();
            if i == 0 {
                first = id;
            }
        }
        let tile = PlayTile {
            cell: Axial::ORIGIN,
            tile: "meadow".into(),
            rotation: 0,
            level: 0,
        };
        app.world_mut()
            .resource_mut::<PlayView>()
            .tiles
            .push(tile.clone());
        app.world_mut()
            .resource_mut::<PlaySpawned>()
            .tiles
            .insert(Axial::ORIGIN, (tile, root));
        app.world_mut()
            .resource_mut::<PlaySpawned>()
            .pair_entities
            .insert(Axial::ORIGIN, vec![first]);
        app.world_mut()
            .resource_mut::<PlayRises>()
            .rest(Axial::ORIGIN);
        (app, root, first)
    }

    /// A complete tunnel hides its portals' back walls: they are never instanced, which would draw
    /// them whatever their visibility, and trains would run through a wall.
    #[test]
    fn a_portals_back_wall_stays_an_entity_that_can_be_hidden() {
        let (mut app, _, first) = app();
        app.world_mut()
            .entity_mut(first)
            .insert((super::super::tunnels::TunnelSlot::Back, Visibility::Hidden));
        app.add_systems(Update, settle);
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(first),
            Some(&Visibility::Hidden)
        );
        let chunks = app.world().resource::<PlayChunks>();
        let parts: Vec<_> = chunks.tiles.values().flat_map(|t| &t.parts).collect();
        assert_eq!(parts.len(), 49, "every other part is instanced");
        assert!(parts.iter().all(|p| p.entity != first));
    }

    #[test]
    fn scatter_arriving_after_settlement_is_instanced() {
        let (mut app, root, first) = app();
        let mesh = app.world().get::<Mesh3d>(first).unwrap().clone();
        app.add_systems(Update, settle);
        app.update();
        app.init_resource::<super::super::scatter::PlayScatter>();
        app.world_mut()
            .resource_mut::<super::super::scatter::PlayScatter>()
            .pending = true;
        let group = app
            .world_mut()
            .spawn((
                super::super::scatter::ScatterGroup,
                Transform::IDENTITY,
                ChildOf(root),
            ))
            .id();
        let late = app
            .world_mut()
            .spawn((
                mesh,
                MeshMaterial3d::<KitMaterial>::default(),
                Transform::IDENTITY,
                Lod(0),
                ChildOf(group),
            ))
            .id();
        app.update();
        assert!(app.world().entities().contains(late));
        app.world_mut()
            .resource_mut::<super::super::scatter::PlayScatter>()
            .pending = false;
        app.update();
        assert!(!app.world().entities().contains(late));
        assert_eq!(
            app.world().resource::<PlayChunks>().tiles[&root]
                .parts
                .len(),
            51
        );
    }

    #[test]
    fn settled_parts_instance_and_restore_before_removal_with_pair_ids_repaired() {
        let (mut app, root, old_pair) = app();
        app.add_systems(Update, settle);
        app.update();
        assert_eq!(
            app.world_mut().query::<&Mesh3d>().iter(app.world()).count(),
            0
        );
        let set = app.world().resource::<KitInstanceSet>().0.pieces.len();
        assert_eq!(set, 50);
        let chunks = app.world().resource::<PlayChunks>();
        assert_eq!(chunks.tiles[&root].parts.len(), 50);
        // A whole and a band draw per (slot, LOD).
        assert_eq!(chunks.slot_entities.len(), 100);
        app.world_mut().resource_mut::<PlayView>().tiles.clear();
        app.add_systems(First, restore);
        app.update();
        // Normal sync removes the root between restoration and settlement in production.
        let pair = app.world().resource::<PlaySpawned>().pair_entities[&Axial::ORIGIN][0];
        assert_ne!(pair, old_pair);
        assert!(app.world().entities().contains(root));
    }

    /// Settled records carry the season's foliage index and summer leaves every one 0; a season
    /// change rewrites the tags in a new set that shares the slots and proxies, and never touches
    /// a slot that is not foliage or is an animal's.
    #[test]
    fn settled_records_carry_the_season_and_a_change_retags_them_in_place() {
        use hex_render::kit_material::{FLAG_ANIMAL, FLAG_FOLIAGE};
        let (mut app, _, _) = app();
        let opaque = with_materials(&mut app);
        let mut materials = app.world_mut().resource_mut::<Assets<KitMaterial>>();
        let leaf = materials.add(KitMaterial {
            extension: hex_render::kit_material::KitExt {
                params: hex_render::kit_material::KitParams {
                    flags: FLAG_FOLIAGE,
                    ..default()
                },
                ..default()
            },
            ..default()
        });
        let animal = materials.add(KitMaterial {
            extension: hex_render::kit_material::KitExt {
                params: hex_render::kit_material::KitParams {
                    flags: FLAG_FOLIAGE | FLAG_ANIMAL,
                    ..default()
                },
                ..default()
            },
            ..default()
        });
        let parts: Vec<(Entity, Transform)> = app
            .world_mut()
            .query::<(Entity, &Transform, &Mesh3d)>()
            .iter(app.world())
            .map(|(e, t, _)| (e, *t))
            .collect();
        for (e, t) in parts {
            let m = match (t.translation.x as i32).rem_euclid(3) {
                0 => leaf.clone(),
                1 => animal.clone(),
                _ => opaque.clone(),
            };
            app.world_mut().entity_mut(e).insert(MeshMaterial3d(m));
        }
        app.insert_resource(Season::Summer);
        app.add_systems(Update, (retag_season, settle).chain());
        app.update();
        let summer = app.world().resource::<KitInstanceSet>().0.clone();
        assert!(
            summer.pieces.iter().all(|r| r.tag == 0),
            "summer tags nothing"
        );

        *app.world_mut().resource_mut::<Season>() = Season::Winter;
        app.update();
        let winter = app.world().resource::<KitInstanceSet>().0.clone();
        assert!(!Arc::ptr_eq(&summer, &winter));
        assert_eq!(winter.slots.len(), summer.slots.len());
        assert_eq!(winter.chunks.len(), summer.chunks.len());
        let mut leaves = 0;
        for (si, slot) in winter.slots.iter().enumerate() {
            for (_, r) in &winter.by_slot[si] {
                for rec in &winter.pieces[r.start as usize..r.end as usize] {
                    if slot.material == leaf.id() {
                        assert_eq!(rec.tag, hex_render::hooks::SEASON_WINTER);
                        leaves += 1;
                    } else {
                        assert_eq!(rec.tag, 0, "not foliage, or an animal: untouched");
                    }
                }
            }
        }
        assert!(leaves > 0);
        let records: Vec<_> = summer
            .pieces
            .iter()
            .zip(&winter.pieces)
            .map(|(a, b)| {
                (a.translation, a.rotation, a.scale) == (b.translation, b.rotation, b.scale)
            })
            .collect();
        assert!(records.iter().all(|&same| same), "only the tags move");

        *app.world_mut().resource_mut::<Season>() = Season::Summer;
        app.update();
        let back = app.world().resource::<KitInstanceSet>().0.clone();
        assert!(back.pieces.iter().all(|r| r.tag == 0));
        assert_eq!(
            retag(
                &back,
                app.world().resource::<Assets<KitMaterial>>(),
                (Season::Summer, SeasonTurn::default())
            )
            .map(|_| ()),
            None
        );
    }

    /// The test tile's 50 cuboid parts with a full LOD chain, even parts on an opaque still
    /// material and odd ones on a masked one; returns the opaque material.
    fn with_materials(app: &mut App) -> Handle<KitMaterial> {
        let mut materials = app.world_mut().resource_mut::<Assets<KitMaterial>>();
        let opaque = materials.add(KitMaterial::default());
        let masked = materials.add(KitMaterial {
            base: StandardMaterial {
                alpha_mode: AlphaMode::Mask(0.5),
                ..default()
            },
            ..default()
        });
        let mut families = app.world_mut().resource_mut::<KitFamilies>();
        for meshes in families.meshes_of.values_mut() {
            let h = meshes[0].clone();
            *meshes = [h.clone(), h.clone(), h];
        }
        let parts: Vec<(Entity, Transform)> = app
            .world_mut()
            .query::<(Entity, &Transform, &Mesh3d)>()
            .iter(app.world())
            .map(|(e, t, _)| (e, *t))
            .collect();
        for (e, t) in parts {
            let m = if (t.translation.x as i32) % 2 == 0 {
                opaque.clone()
            } else {
                masked.clone()
            };
            app.world_mut().entity_mut(e).insert(MeshMaterial3d(m));
        }
        opaque
    }

    /// The opaque, still slots' parts merge into one world-space, positions-only proxy for the
    /// tile's chunk, with the tile's cell's index range; the masked slots stay out of it.
    #[test]
    fn opaque_still_slots_merge_into_the_chunk_shadow_proxy() {
        let (mut app, _, _) = app();
        let opaque = with_materials(&mut app);
        app.add_systems(Update, settle);
        app.update();
        let set = app.world().resource::<KitInstanceSet>().0.clone();
        let eligible = set.proxy_slots.iter().filter(|&&p| p).count();
        assert_eq!((set.proxy_slots.len(), eligible), (50, 25));
        for (slot, &p) in set.slots.iter().zip(&set.proxy_slots) {
            assert_eq!(p, slot.material == opaque.id());
        }
        assert_eq!(set.proxies.len(), 1);
        let proxy = &set.proxies[0];
        // 25 cuboids of 12 triangles, each welded to its 8 corners.
        assert_eq!(proxy.cells, vec![(0, 0..25 * 36)]);
        assert_eq!(set.proxy_bytes, 25 * 8 * 12 + 25 * 36 * 4);
        assert_eq!(proxy.material, opaque.id());
        let meshes = app.world().resource::<Assets<Mesh>>();
        let mesh = meshes.get(proxy.mesh).expect("proxy mesh");
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions");
        };
        // The root sits at (12, 0, 3) and part i at x = i: the parts are in world space.
        let lo = p
            .iter()
            .fold(Vec3::splat(f32::MAX), |a, v| a.min(Vec3::from(*v)));
        let hi = p
            .iter()
            .fold(Vec3::splat(f32::MIN), |a, v| a.max(Vec3::from(*v)));
        assert_eq!(
            (lo, hi),
            (Vec3::new(11.5, -1.0, 1.5), Vec3::new(60.5, 1.0, 4.5))
        );
        assert_eq!(mesh.attributes().count(), 1, "positions only");
        let chunks = app.world().resource::<PlayChunks>();
        assert_eq!(chunks.proxy_entities.len(), 1);
    }

    /// With the proxies off, a rebuild merges and keeps no proxy and marks no slot eligible, so
    /// `shadow_proxy=off` costs neither memory nor merge time.
    #[test]
    fn proxies_off_builds_no_proxy() {
        let (mut app, _, _) = app();
        with_materials(&mut app);
        app.world_mut().resource_mut::<PlayChunks>().proxies_off = true;
        app.add_systems(Update, settle);
        app.update();
        let set = app.world().resource::<KitInstanceSet>().0.clone();
        assert!(!set.slots.is_empty());
        assert!(set.proxies.is_empty());
        assert_eq!(set.proxy_bytes, 0);
        assert!(set.proxy_slots.iter().all(|&p| !p));
        let chunks = app.world().resource::<PlayChunks>();
        assert!(chunks.proxies.is_empty() && chunks.proxy_entities.is_empty());
    }

    /// A rebuild keeps an unchanged chunk's proxy mesh and re-merges a chunk whose parts moved.
    #[test]
    fn rebuilds_reuse_unchanged_chunk_proxies() {
        let (mut app, _, _) = app();
        with_materials(&mut app);
        app.add_systems(Update, settle);
        app.update();
        let first = app.world().resource::<KitInstanceSet>().0.proxies[0].mesh;
        app.world_mut()
            .resource_mut::<PlayChunks>()
            .dirty
            .insert(Axial::ORIGIN);
        app.update();
        let set = app.world().resource::<KitInstanceSet>().0.clone();
        assert_eq!(set.proxies[0].mesh, first);
        assert_eq!(app.world().resource::<PlayChunks>().proxy_entities.len(), 1);
        {
            let mut chunks = app.world_mut().resource_mut::<PlayChunks>();
            let tile = chunks.tiles.values_mut().next().expect("a tile");
            tile.parts[0].world.translation.y += 1.0;
            chunks.dirty.insert(Axial::ORIGIN);
        }
        app.update();
        let moved = app.world().resource::<KitInstanceSet>().0.proxies[0].mesh;
        assert_ne!(moved, first);
    }

    /// Welding is exact (no position moves) and drops the triangles it collapses; each cell keeps
    /// its own index range.
    #[test]
    fn proxy_merge_welds_exactly_and_ranges_each_cell() {
        let mut quad = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        );
        quad.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 1.0],
                [0.0, 0.0, 1.0],
                [1.0, 0.0, 0.0],
            ],
        );
        // Two triangles sharing an edge through a duplicate vertex, and one collapsed triangle.
        quad.insert_indices(Indices::U16(vec![0, 1, 2, 0, 2, 3, 1, 4, 2]));
        let at = |x: f32| Transform::from_xyz(x, 0.0, 0.0);
        let (a, b) = (at(0.0), at(10.0));
        let (cell_a, cell_b) = (Axial::new(0, 0), Axial::new(1, 0));
        let (positions, indices, cells) = merge_proxy(&[
            (cell_a, &quad, &a),
            (cell_a, &quad, &a),
            (cell_b, &quad, &b),
        ]);
        assert_eq!(positions.len(), 8);
        assert_eq!(indices.len(), 18);
        assert_eq!(cells, vec![(cell_a, 0..12), (cell_b, 12..18)]);
        assert_eq!(positions[4], [10.0, 0.0, 0.0]);
    }

    #[test]
    fn settled_tiles_wait_for_the_rise_wave_and_settle_once() {
        let (mut app, root, _) = app();
        let other = Axial::new(1, 0);
        app.world_mut().resource_mut::<PlayRises>().begin(
            other,
            ("meadow", 0),
            &hex_core::RiseTimeline::default(),
            false,
            &mut vec![],
        );
        app.add_systems(Update, settle);
        for _ in 0..4 {
            app.update();
            assert!(
                !app.world().is_resource_added::<KitInstanceSet>()
                    && app
                        .world()
                        .get_resource::<KitInstanceSet>()
                        .is_none_or(|s| s.0.pieces.is_empty())
            );
        }
        app.world_mut().resource_mut::<PlayRises>().rest(other);
        app.update();
        let set = app.world().resource::<KitInstanceSet>().0.pieces.len();
        assert_eq!(set, 50);
        assert_eq!(
            app.world().resource::<PlayChunks>().tiles[&root]
                .parts
                .len(),
            50
        );
        for _ in 0..4 {
            app.update();
            assert_eq!(app.world().resource::<KitInstanceSet>().0.pieces.len(), 50);
        }
    }

    /// A LOD that drops a slot (the bakery's bread) leaves every other slot's primitives in one
    /// family across all three LODs, so only the dropped slot's family lacks LOD1 and LOD2.
    #[test]
    fn families_pair_each_material_across_lods_when_a_lod_drops_a_slot() {
        let mut meshes = Assets::<Mesh>::default();
        let mut mats = Assets::<KitMaterial>::default();
        let mat = |m: &mut Assets<KitMaterial>| {
            m.add(KitMaterial {
                base: StandardMaterial::default(),
                extension: Default::default(),
            })
        };
        let (walls, bread, roof) = (mat(&mut mats), mat(&mut mats), mat(&mut mats));
        let mut parts = vec![];
        for (lod, slots) in [
            (0, vec![&walls, &bread, &roof]),
            (1, vec![&walls, &roof]),
            (2, vec![&walls, &roof]),
        ] {
            for (m, slot) in slots.into_iter().zip(["walls", "bread", "roof"]) {
                parts.push(KitPart {
                    lod,
                    mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
                    material: m.clone(),
                    slot: slot.into(),
                    rotor: None,
                });
            }
        }
        let f = KitFamilies::build(
            &HashMap::from([("bakery".to_owned(), parts.clone())]),
            &HashMap::new(),
        );
        let lods_of = |m: &Handle<KitMaterial>| -> Vec<[bool; 3]> {
            let mut fams: Vec<u32> = parts
                .iter()
                .filter(|p| p.material == *m)
                .map(|p| f.family_of(p.mesh.id()).expect("family").0)
                .collect();
            fams.sort();
            fams.dedup();
            fams.iter()
                .map(|&id| f.meshes_of(id).map(|h| h.is_some()))
                .collect()
        };
        assert_eq!(lods_of(&walls), vec![[true; 3]]);
        assert_eq!(lods_of(&roof), vec![[true; 3]], "the roof stays one family");
        assert_eq!(lods_of(&bread), vec![[true, false, false]]);
    }

    /// A lighthouse lamp turns every frame: neither the lamp nor the body it hangs from is merged
    /// into the static chunk, while the tile's other parts are.
    #[test]
    fn a_lighthouse_lamp_and_its_body_stay_per_entity() {
        let (mut app, _, body) = app();
        let mesh = app.world().entity(body).get::<Mesh3d>().unwrap().0.clone();
        let lamp = app
            .world_mut()
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d::<KitMaterial>(Handle::default()),
                Transform::IDENTITY,
                Lod(0),
                LighthouseLamp {
                    base: Transform::IDENTITY,
                    phase: 0.0,
                    beam: true,
                },
                ChildOf(body),
            ))
            .id();
        app.add_systems(Update, settle);
        app.update();
        let merged: HashSet<Entity> = app
            .world()
            .resource::<PlayChunks>()
            .tiles
            .values()
            .flat_map(|t| t.parts.iter().map(|p| p.entity))
            .collect();
        assert_eq!(merged.len(), 49);
        assert!(!merged.contains(&body) && !merged.contains(&lamp));
        assert!(app.world().entity(lamp).contains::<Mesh3d>());
        assert!(app.world().entity(body).contains::<Mesh3d>());
    }

    /// A volcano's hidden lava, and the body it hangs from, stay out of the static chunk: an instance
    /// has no visibility, and a merged body would take its lava with it.
    #[test]
    fn the_volcano_lava_and_its_body_stay_per_entity() {
        let (mut app, _, body) = app();
        let mesh = app.world().entity(body).get::<Mesh3d>().unwrap().0.clone();
        let lava = app
            .world_mut()
            .spawn((
                Mesh3d(mesh),
                Transform::IDENTITY,
                Lod(0),
                VolcanoLava,
                Visibility::Hidden,
                ChildOf(body),
            ))
            .id();
        app.add_systems(Update, settle);
        app.update();
        let merged = app.world().resource::<PlayChunks>().tiles.values();
        assert_eq!(merged.map(|t| t.parts.len()).sum::<usize>(), 49);
        for e in [body, lava] {
            assert!(app.world().entity(e).contains::<Mesh3d>());
        }
    }

    #[test]
    fn unchanged_kit_does_not_restore_settled_parts() {
        let (mut app, root, _) = app();
        app.insert_resource(super::super::PlayKit::Ready(HashMap::new()));
        app.add_systems(First, restore);
        app.add_systems(Update, settle);
        app.update();
        app.world_mut()
            .resource_mut::<super::super::PlayKit>()
            .set_changed();
        app.update();
        assert_eq!(
            app.world().resource::<PlayChunks>().tiles[&root]
                .parts
                .len(),
            50
        );
        assert_eq!(app.world().resource::<KitInstanceSet>().0.pieces.len(), 50);
    }

    #[test]
    fn placements_sharing_a_parent_each_keep_one_record() {
        // Scatter spawns every tree of a tile under one group entity, each placement as one
        // part per LOD at the same local transform: four placements, four records. The tile sits
        // outside the origin chunk, so each record must still carry its world position.
        let cell = Axial::new(12, -3);
        let [cx, cz] = cell.to_world(HEX_RADIUS);
        let mut app = App::new();
        app.init_resource::<PlayChunks>()
            .init_resource::<PlayView>()
            .init_resource::<PlaySpawned>()
            .init_resource::<PlayRises>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<KitMaterial>>()
            .init_resource::<hex_render::RenderConfig>()
            .init_resource::<super::super::scatter::ScatterReport>();
        let lods: [Handle<Mesh>; 3] = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            std::array::from_fn(|_| meshes.add(Cuboid::new(1.0, 2.0, 3.0)))
        };
        let mut families = KitFamilies::default();
        for (lod, h) in lods.iter().enumerate() {
            families.family_of.insert(h.id(), (0, lod as u8));
        }
        families
            .meshes_of
            .insert(0, std::array::from_fn(|i| Some(lods[i].clone())));
        app.insert_resource(families);
        let root = app
            .world_mut()
            .spawn((Transform::from_xyz(cx, 0.0, cz), Visibility::Inherited))
            .id();
        let group = app
            .world_mut()
            .spawn((Transform::IDENTITY, Visibility::Inherited, ChildOf(root)))
            .id();
        for i in 0..4 {
            let local = Transform::from_xyz(i as f32 * 3.0, 0.0, 1.0);
            for (lod, h) in lods.iter().enumerate() {
                app.world_mut().spawn((
                    Mesh3d(h.clone()),
                    MeshMaterial3d::<KitMaterial>(Handle::default()),
                    local,
                    Lod(lod as u8),
                    RisePart::new(cell, RiseRole::Edge, local),
                    ChildOf(group),
                ));
            }
        }
        let tile = PlayTile {
            cell,
            tile: "forest".into(),
            rotation: 0,
            level: 0,
        };
        app.world_mut()
            .resource_mut::<PlayView>()
            .tiles
            .push(tile.clone());
        app.world_mut()
            .resource_mut::<PlaySpawned>()
            .tiles
            .insert(cell, (tile, root));
        app.world_mut().resource_mut::<PlayRises>().rest(cell);
        app.add_systems(Update, settle);
        app.update();
        let set = &app.world().resource::<KitInstanceSet>().0;
        assert_eq!(set.pieces.len(), 4);
        assert_eq!(set.chunks[0].ranges, vec![(0, 0..4)]);
        assert_eq!(set.by_slot, vec![vec![(0, 0..4)]]);
        assert_ne!(set.chunks[0].centre, Vec3::ZERO, "outside the origin chunk");
        let mut xs: Vec<[f32; 3]> = set.pieces.iter().map(|p| p.translation).collect();
        xs.sort_by(|a, b| a[0].total_cmp(&b[0]));
        for (i, t) in xs.iter().enumerate() {
            let want = Vec3::new(cx + i as f32 * 3.0, 0.0, cz + 1.0);
            assert!(
                Vec3::from(*t).distance(want) < 1e-3,
                "record {i} at {t:?}, want {want}"
            );
        }
    }

    #[test]
    fn running_rise_keeps_original_mesh_entities() {
        let (mut app, _, _) = app();
        app.world_mut()
            .resource_mut::<PlayRises>()
            .undrawn(Axial::ORIGIN);
        app.add_systems(Update, settle);
        app.update();
        assert_eq!(
            app.world_mut().query::<&Mesh3d>().iter(app.world()).count(),
            50
        );
        assert!(
            app.world()
                .resource::<PlayChunks>()
                .slot_entities
                .is_empty()
        );
    }

    /// The builtin catalog plus a Forest/Grass pair piece: a forest two cells from a massif's
    /// anchor, beside one of its ring cells, pairs with the massif's Grass outer sockets.
    fn pair_beside_ring_catalog() -> hex_core::TileCatalog {
        let base = hex_core::TileCatalog::builtin().unwrap();
        let mut file = base.sockets().file().clone();
        file.pair_edge_pieces.push(hex_core::PairEdgePiece {
            own: hex_core::SocketKind::Forest,
            neighbour: hex_core::SocketKind::Grass,
            piece: "forest_grass_edge".into(),
            per_base_edge: false,
            corners: hex_core::socket::PairCorners::Straight,
            pavement: false,
        });
        hex_core::TileCatalog::new(
            hex_core::SocketTable::new(file).unwrap(),
            base.tiles().to_vec(),
        )
        .unwrap()
    }

    /// The play view of `w`, without the massif anchored at `anchor` unless `massif`.
    fn view_of(w: &hex_core::World, anchor: Axial, massif: bool) -> PlayView {
        let mut v = PlayView {
            tiles: w
                .tiles()
                .iter()
                .filter(|(cell, _)| massif || **cell != anchor)
                .map(|(cell, t)| PlayTile {
                    cell: *cell,
                    tile: t.def.clone(),
                    rotation: t.rotation,
                    level: t.level,
                })
                .collect(),
            members: if massif {
                w.members().iter().map(|(m, a)| (*m, *a)).collect()
            } else {
                HashMap::new()
            },
            ..default()
        };
        v.index_tiles();
        v
    }

    /// A headless play app running the real restore, tile sync and settle, with every rise
    /// rested before settling, and a kit holding only the `forest_grass_edge` pair piece (every
    /// tile body draws placeholders, which never settle).
    fn sync_app(catalog: hex_core::TileCatalog) -> App {
        sync_app_with(catalog, &["forest_grass_edge"], false)
    }

    /// [`sync_app`] with a kit holding `pieces` (each its own meshes), drawing field boundaries
    /// when `boundaries`.
    fn sync_app_with(catalog: hex_core::TileCatalog, pieces: &[&str], boundaries: bool) -> App {
        fn rest_all(mut rises: ResMut<PlayRises>, spawned: Res<PlaySpawned>) {
            for c in spawned.tiles.keys() {
                rises.rest(*c);
            }
        }
        let mut app = App::new();
        app.insert_resource(hex_render::ActiveScenario(hex_render::Scenario::Play))
            .insert_resource(PlayCatalog(catalog))
            .insert_resource(super::super::ReducedMotion(true))
            .init_resource::<PlayChunks>()
            .init_resource::<PlayView>()
            .init_resource::<PlaySpawned>()
            .init_resource::<PlayRises>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<KitMaterial>>()
            .init_resource::<Assets<crate::water::WaterMaterial>>()
            .init_resource::<Assets<crate::water::TerrainMaterial>>()
            .init_resource::<hex_render::RenderConfig>()
            .init_resource::<super::super::scatter::ScatterReport>()
            .init_resource::<super::super::SlopeMeshes>()
            .init_resource::<super::super::NoBufferStops>()
            .add_message::<super::super::RiseMessage>();
        if !boundaries {
            app.init_resource::<super::super::NoBoundaries>();
        }
        let world = app.world_mut();
        let plain = world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
            let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
            super::super::PlainAssets::new(&mut meshes, &mut mats)
        });
        let material = world
            .resource_mut::<Assets<KitMaterial>>()
            .add(KitMaterial {
                base: StandardMaterial::default(),
                extension: Default::default(),
            });
        let kit: HashMap<String, Vec<KitPart>> = pieces
            .iter()
            .map(|piece| {
                let parts = (0..3)
                    .map(|lod| KitPart {
                        lod,
                        mesh: world
                            .resource_mut::<Assets<Mesh>>()
                            .add(Cuboid::new(1.0, 1.0, 1.0)),
                        material: material.clone(),
                        slot: "edge".into(),
                        rotor: None,
                    })
                    .collect();
                ((*piece).to_owned(), parts)
            })
            .collect();
        world.insert_resource(KitFamilies::build(&kit, &HashMap::new()));
        world.insert_resource(super::super::PlayKit::Ready(kit));
        world.insert_resource(plain);
        app.add_systems(
            Update,
            (restore, super::super::sync, rest_all, settle).chain(),
        );
        app
    }

    /// What `app` draws of the kit at `cell`: its live kit parts and its settled (cached) ones,
    /// each as (piece, LOD, placement), sorted.
    fn drawn_at(app: &mut App, cell: Axial) -> Vec<(Arc<str>, u8, [u32; 10])> {
        let root = app.world().resource::<PlaySpawned>().tiles[&cell].1;
        let mut q = app.world_mut().query_filtered::<
            (&Mesh3d, &Lod, &Transform, &ChildOf),
            With<MeshMaterial3d<KitMaterial>>,
        >();
        let mut drawn: Vec<(AssetId<Mesh>, u8, [u32; 10])> = q
            .iter(app.world())
            .filter(|(.., p)| p.parent() == root)
            .map(|(m, lod, t, _)| (m.0.id(), lod.0, placement_bits(t)))
            .collect();
        if let Some(t) = app.world().resource::<PlayChunks>().tiles.get(&root) {
            drawn.extend(
                t.parts
                    .iter()
                    .map(|p| (p.mesh.id(), p.lod, placement_bits(&p.local))),
            );
        }
        let families = app.world().resource::<KitFamilies>();
        let mut out: Vec<(Arc<str>, u8, [u32; 10])> = drawn
            .into_iter()
            .map(|(mesh, lod, t)| {
                let piece = families
                    .family_of(mesh)
                    .map_or_else(|| Arc::from(""), |(f, _)| families.piece_of(f));
                (piece, lod, t)
            })
            .collect();
        out.sort();
        out
    }

    fn show(app: &mut App, view: PlayView) {
        *app.world_mut().resource_mut::<PlayView>() = view;
        for _ in 0..3 {
            app.update();
        }
    }

    /// A tunnel completed over cover that settled long before still opens that cover's soil walls,
    /// in every cover cell and not only the one beside the last portal, and closes them again.
    #[test]
    fn a_tunnel_completed_over_settled_cover_opens_its_walls() {
        use super::super::tunnels::cut_walls;
        let at = |q| Axial::new(q, 0);
        let view = |tunnel: bool| {
            let tile = |q, tile: &str, rotation, level| PlayTile {
                cell: at(q),
                tile: tile.into(),
                rotation,
                level,
            };
            let mut tiles = vec![tile(0, "rail_tunnel_portal", 0, 0)];
            tiles.extend((1..5).map(|q| tile(q, "meadow", 0, 1)));
            if tunnel {
                tiles.push(tile(5, "rail_tunnel_portal", 3, 0));
            }
            let mut v = PlayView {
                tiles,
                tunnels: tunnel
                    .then(|| hex_core::Tunnel {
                        a: at(0),
                        b: at(5),
                        dir: 0,
                        cover: (1..5).map(at).collect(),
                        level: 0,
                        kind: hex_core::NetworkKind::Rail,
                    })
                    .into_iter()
                    .collect(),
                ..default()
            };
            v.index_tiles();
            v
        };
        let mut app = sync_app_with(
            hex_core::TileCatalog::builtin().unwrap(),
            &["meadow_base"],
            false,
        );
        app.add_systems(Update, cut_walls.after(super::super::sync).before(settle));
        let wall = super::super::slope_ground::column_mesh(8.0);
        let whole = wall.indices().unwrap().len();
        let handles: Vec<_> = {
            let super::super::PlayKit::Ready(kit) = app.world().resource::<super::super::PlayKit>()
            else {
                panic!("the kit is ready")
            };
            kit["meadow_base"].iter().map(|p| p.mesh.clone()).collect()
        };
        for h in &handles {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            meshes.insert(h.id(), wall.clone()).unwrap();
        }
        let mut kit = app.world_mut().resource_mut::<super::super::PlayKit>();
        let super::super::PlayKit::Ready(kit) = &mut *kit else {
            panic!("the kit is ready")
        };
        for part in kit.get_mut("meadow_base").unwrap() {
            part.slot = super::super::slope_ground::SKIRT_SLOT.into();
        }
        let material = kit["meadow_base"][0].material.clone();
        // The ground on top: LOD2 is one coarse triangle, which no bore opens. Settled, its record
        // would draw the other LODs whole as well.
        let ground = |half: f32| {
            let mut m = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            );
            m.insert_attribute(
                Mesh::ATTRIBUTE_POSITION,
                vec![[0.0, 0.0, -half], [0.0, 0.0, half], [1.0, 0.0, 0.0]],
            );
            m.insert_indices(Indices::U32(vec![0, 1, 2]));
            m
        };
        let caps: Vec<_> = [1.0, 1.0, 12.0]
            .into_iter()
            .enumerate()
            .map(|(lod, half)| KitPart {
                lod,
                mesh: app
                    .world_mut()
                    .resource_mut::<Assets<Mesh>>()
                    .add(ground(half)),
                material: material.clone(),
                slot: super::super::slope_ground::CAP_SLOT.into(),
                rotor: None,
            })
            .collect();
        let mut kit = app.world_mut().resource_mut::<super::super::PlayKit>();
        let super::super::PlayKit::Ready(kit) = &mut *kit else {
            panic!("the kit is ready")
        };
        kit.get_mut("meadow_base").unwrap().extend(caps);
        let families = KitFamilies::build(kit, &HashMap::new());
        app.insert_resource(families);
        let settled = |app: &App, q: i32| {
            let root = app.world().resource::<PlaySpawned>().tiles[&at(q)].1;
            let tiles = &app.world().resource::<PlayChunks>().tiles;
            tiles.get(&root).map_or(0, |t| t.parts.len())
        };
        let open = |app: &mut App, q: i32| {
            let root = app.world().resource::<PlaySpawned>().tiles[&at(q)].1;
            let mut parts = app.world_mut().query::<(&Mesh3d, &Lod, &ChildOf)>();
            let drawn: Vec<_> = parts
                .iter(app.world())
                .filter(|(.., p)| p.parent() == root)
                .map(|(m, ..)| m.0.clone())
                .collect();
            let meshes = app.world().resource::<Assets<Mesh>>();
            let cut = |h: &Handle<Mesh>| {
                let n = meshes.get(h).unwrap().indices().unwrap().len();
                n > 3 && n < whole
            };
            drawn.iter().filter(|h| cut(h)).count()
        };
        show(&mut app, view(false));
        assert_eq!((1..5).map(|q| open(&mut app, q)).sum::<usize>(), 0);
        for _ in 0..2 {
            show(&mut app, view(true));
            for q in 1..5 {
                assert_eq!(open(&mut app, q), 3, "cover {q}: every LOD's wall is open");
                assert_eq!(
                    settled(&app, q),
                    0,
                    "cover {q}: no opened part is instanced"
                );
            }
            show(&mut app, view(false));
            for q in 1..5 {
                assert_eq!(open(&mut app, q), 0, "cover {q}: closed again");
                assert_eq!(settled(&app, q), 6, "cover {q}: instanced again");
            }
        }
    }

    /// Placing and removing a massif changes the pair pieces of a forest two cells from its
    /// anchor (beside a ring cell). With those pieces already settled into instance records,
    /// restore must hand them back to the sync, so the forest then draws exactly what a fresh
    /// spawn of the same world draws: the edge pieces after the placement, none after removal.
    #[test]
    fn a_footprint_change_restores_settled_pair_pieces_beside_its_ring() {
        let c = pair_beside_ring_catalog();
        let anchor = Axial::new(2, 0);
        let forest = anchor.neighbor(0).neighbor(1);
        assert_eq!(anchor.distance(forest), 2);
        let mut w = hex_core::World::new(1);
        w.place(
            &c,
            anchor,
            "massif_granite",
            hex_core::Orientation::new(2, 0),
        )
        .unwrap();
        w.place(&c, forest, "forest", hex_core::Orientation::new(1, 0))
            .unwrap();
        let fresh = |massif: bool| {
            let mut app = sync_app(c.clone());
            show(&mut app, view_of(&w, anchor, massif));
            drawn_at(&mut app, forest)
        };
        let (with, without) = (fresh(true), fresh(false));
        assert!(!with.is_empty(), "the massif gives the forest edge pieces");
        assert!(without.is_empty());

        let mut app = sync_app(c.clone());
        show(&mut app, view_of(&w, anchor, false));
        show(&mut app, view_of(&w, anchor, true));
        let root = app.world().resource::<PlaySpawned>().tiles[&forest].1;
        assert!(
            !app.world().resource::<PlayChunks>().tiles[&root]
                .parts
                .is_empty(),
            "the edge pieces settled"
        );
        assert_eq!(drawn_at(&mut app, forest), with, "after placing");
        show(&mut app, view_of(&w, anchor, false));
        assert_eq!(drawn_at(&mut app, forest), without, "after removing");
        show(&mut app, view_of(&w, anchor, true));
        assert_eq!(drawn_at(&mut app, forest), with, "after placing again");
    }

    /// A meadow set down two cells from a farm moves the farm's boundaries (it changes the gate
    /// of the farm between them). With the farm's boundary pieces already settled into instance
    /// records, restore must hand them back to the sync, so the farm then draws exactly what a
    /// fresh spawn of the same world draws, before and after the meadow comes and goes.
    #[test]
    fn a_single_tile_change_restores_settled_boundaries_of_a_field_two_cells_away() {
        let farm = Axial::ORIGIN;
        let gate_farm = farm.neighbor(0);
        let meadow = Axial::new(2, -1);
        assert_eq!(farm.distance(meadow), 2);
        assert_eq!(gate_farm.distance(meadow), 1);
        let view = |with_meadow: bool| {
            let mut tiles: Vec<(Axial, &str, u8)> = vec![(farm, "farm", 0), (gate_farm, "farm", 1)];
            tiles.extend((1..6).map(|e| (farm.neighbor(e), "meadow", 0)));
            if with_meadow {
                tiles.push((meadow, "meadow", 0));
            }
            let mut v = PlayView {
                tiles: tiles
                    .into_iter()
                    .map(|(cell, tile, rotation)| PlayTile {
                        cell,
                        tile: tile.into(),
                        rotation,
                        level: 0,
                    })
                    .collect(),
                ..default()
            };
            v.index_tiles();
            v
        };
        let pieces: Vec<&str> = hex_core::boundary::PIECES
            .iter()
            .copied()
            .chain([hex_core::boundary::hedgerow_oak()])
            .collect();
        let catalog = hex_core::TileCatalog::builtin().unwrap();
        let fresh = |with_meadow: bool| {
            let mut app = sync_app_with(catalog.clone(), &pieces, true);
            show(&mut app, view(with_meadow));
            drawn_at(&mut app, farm)
        };
        let (with, without) = (fresh(true), fresh(false));
        assert!(!without.is_empty(), "the farm draws boundaries");
        assert_ne!(with, without, "the meadow moves the farm's boundaries");

        let mut app = sync_app_with(catalog.clone(), &pieces, true);
        show(&mut app, view(false));
        let root = app.world().resource::<PlaySpawned>().tiles[&farm].1;
        assert!(
            !app.world().resource::<PlayChunks>().tiles[&root]
                .parts
                .is_empty(),
            "the boundaries settled"
        );
        show(&mut app, view(true));
        assert_eq!(drawn_at(&mut app, farm), with, "after placing the meadow");
        show(&mut app, view(false));
        assert_eq!(drawn_at(&mut app, farm), without, "after removing it");
    }

    /// A single tile change still restores only the settled tiles beside it: a settled tile two
    /// cells away keeps its instance records.
    #[test]
    fn a_single_tile_change_does_not_restore_a_tile_two_cells_away() {
        let (mut app, root, _) = app();
        app.add_systems(First, restore);
        app.add_systems(Update, settle);
        app.update();
        let far = Axial::new(2, 0);
        assert_eq!(far.distance(Axial::ORIGIN), 2);
        app.world_mut()
            .resource_mut::<PlayView>()
            .tiles
            .push(PlayTile {
                cell: far,
                tile: "meadow".into(),
                rotation: 0,
                level: 0,
            });
        app.update();
        assert_eq!(
            app.world().resource::<PlayChunks>().tiles[&root]
                .parts
                .len(),
            50
        );
    }
}
