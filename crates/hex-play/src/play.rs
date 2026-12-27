//! `scenario=play`: draws the game world that `hex-app` owns (PRD §4.1). This module holds no game
//! rules: `hex-app` writes [`PlayView`] and this module renders it.
//!
//! Placed tiles use kit pieces from `assets/kit/manifest.json` where the tile references them and
//! plain coloured placeholders otherwise (a biome prism, lane strips, blocks). A newly placed tile
//! plays its staged rise ([`rise`], PRD §4.4) and a removed one sinks. The slot ring, the ghost, its
//! edge glow and socket key marks, and the bulldoze outlines are the Legend in-world affordances
//! ([`affordances`], `design/ui/legend/in-world.md`).
use std::collections::{BTreeSet, HashMap, HashSet};

use bevy::{
    asset::RenderAssetUsages,
    gltf::{Gltf, GltfMesh, GltfNode},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::{renderer::RenderDevice, settings::WgpuFeatures},
};
use hex_assets::{parse_manifest, part_mesh_name, rotor_mesh_name, select_family};
use hex_core::{
    Axial, Biome, HEX_RADIUS, LEVEL_STEP, PairPieces, SocketKind, TileCatalog, TileDef, hex_prism,
    rail_end::{self, BUFFER_STOP, BufferStop},
};

pub mod affordances;
pub mod boundaries;
mod chunks;
mod coalesce;
pub mod ghost;
pub mod grass;
#[cfg(test)]
mod grass_bench;
pub mod grass_gpu;
pub mod packs;
mod plugins;
pub use plugins::PlayPlugin;
pub mod rise;
pub mod scatter;
pub mod slope_ground;
pub mod tunnels;

use packs::{PackRequests, PlayPacks};
use slope_ground::{GroundBuild, SlopeMeshes};

use rise::{PlayRises, PropKind, ReducedMotion, RiseMessage, RisePart, RiseRole};

use crate::water;
use hex_render::{
    ActiveScenario, Scenario, SceneEntity,
    config::RenderConfig,
    kit_material::{KitMaterial, build_material, slot_requests},
    kit_runtime::{KitRotor, MANIFEST, piece_rotation, rotor_phase},
    lighthouse::{LAMP_PART, LighthouseLamp, is_lighthouse},
    scene::{Lod, LodCover, lod_cover, lod_cover_range, lod_range},
    volcano::{self, VolcanoLava},
};

const APOTHEM: f32 = HEX_RADIUS * 0.866_025_4;

pub use hex_play_state::{
    PlayCatalog, PlayGhost, PlaySpawned, PlaySystems, PlayTile, PlayTileRoot, PlayView, PlayWaiting,
};
pub type KitPart = hex_play_state::KitPart<KitMaterial>;
pub type PlayKit = hex_play_state::PlayKit<KitMaterial>;

#[derive(Resource)]
pub struct PlainAssets {
    prism: Handle<Mesh>,
    strip: [Handle<Mesh>; 2],
    hub: Handle<Mesh>,
    pad: Handle<Mesh>,
    block: Handle<Mesh>,
    biome: [Handle<StandardMaterial>; 7],
    socket: [Handle<StandardMaterial>; 10],
    block_mat: Handle<StandardMaterial>,
}

fn biome_index(b: Biome) -> usize {
    match b {
        Biome::Grass => 0,
        Biome::Forest => 1,
        Biome::Beach => 2,
        Biome::Ocean => 3,
        Biome::Desert => 4,
        Biome::Tundra => 5,
        Biome::Swamp => 6,
    }
}

fn socket_index(k: SocketKind) -> usize {
    SocketKind::ALL.iter().position(|&s| s == k).unwrap_or(0)
}

fn prism_mesh(radius: f32, height: f32) -> Mesh {
    let p = hex_prism(radius, height);
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, p.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, p.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, p.uvs)
    .with_inserted_indices(Indices::U32(p.indices))
}

/// The massif piece's peak stands 34.57 m over the cap (its LOD0 top: form pass 3, the form
/// pass's rock in grass raised round it, owner A55 Q1 O1).
pub const MASSIF_PEAK: f32 = 34.57;

/// The snow-capped mountain's summit over its cap (its LOD0 top; P6, owner PQ17 O1).
pub const MOUNTAIN_PEAK: f32 = 61.48;

/// The highest point of the volcano's crater lip over its cap (its LOD0 top; P6). The lip's mean
/// height is `hex_render::volcano::LIP_HEIGHT`.
pub const VOLCANO_PEAK: f32 = 28.15;

/// The footprint (mega) tiles' peaks over their cap (m): each piece's LOD0 top, which pointer
/// picking, the orbit pivot and the boids' sky band stand on.
pub const MEGA_PEAKS: &[(&str, f32)] = &[
    ("massif_granite", MASSIF_PEAK),
    ("mountain", MOUNTAIN_PEAK),
    ("volcano", VOLCANO_PEAK),
];

/// The highest of [`MEGA_PEAKS`].
pub const MAX_MEGA_PEAK: f32 = MOUNTAIN_PEAK;

/// A footprint tile's peak over its level ([`MEGA_PEAKS`]), 0 for every other tile.
pub fn mega_peak(tile: &str) -> f32 {
    MEGA_PEAKS
        .iter()
        .find(|(t, _)| *t == tile)
        .map_or(0.0, |(_, h)| *h)
}

/// The single-tile landforms' tops over their cap (m): each piece's LOD0 top (spec 2026-11-13
/// D12), which pointer picking stands on (`hex-app` `GameState::top_of`). Each stays more than
/// 3 m under the boids' sky band at any level (D11), so no flock or peak lift needs it.
pub const LANDFORM_TOPS: &[(&str, f32)] = &[
    ("hill_meadow", 9.44),
    ("peak_granite", 17.68),
    ("crater", 1.67),
    ("crater_pool", 2.17),
];

/// A single tile's landform top over its level ([`LANDFORM_TOPS`]), 0 for every other tile.
pub fn landform_top(tile: &str) -> f32 {
    LANDFORM_TOPS
        .iter()
        .find(|(t, _)| *t == tile)
        .map_or(0.0, |(_, h)| *h)
}

/// Where each cell `def` covers sits from its anchor, in the tile root's frame: the anchor alone
/// for a single tile, the seven cells for a footprint tile. The ring is 60-degree symmetric, so the
/// set is the same at every rotation.
pub(crate) fn cell_offsets(def: &TileDef) -> Vec<Vec3> {
    let cells = if def.is_mega() {
        hex_core::footprint::members(Axial::ORIGIN).to_vec()
    } else {
        vec![Axial::ORIGIN]
    };
    cells
        .iter()
        .map(|c| {
            let [x, z] = c.to_world(HEX_RADIUS);
            Vec3::new(x, 0.0, z)
        })
        .collect()
}

fn lit(c: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: c,
        perceptual_roughness: 0.9,
        ..default()
    }
}

fn flat(c: Color) -> StandardMaterial {
    let alpha_mode = if c.alpha() < 1.0 {
        AlphaMode::Blend
    } else {
        AlphaMode::Opaque
    };
    StandardMaterial {
        base_color: c,
        unlit: true,
        alpha_mode,
        ..default()
    }
}

impl PlainAssets {
    fn new(meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>) -> Self {
        let mut m = |c: StandardMaterial| mats.add(c);
        Self {
            prism: meshes.add(prism_mesh(HEX_RADIUS * 0.985, LEVEL_STEP)),
            strip: [6.0, 8.0].map(|w| meshes.add(Cuboid::new(APOTHEM, 0.9, w))),
            hub: meshes.add(Cylinder::new(4.0, 0.9)),
            pad: meshes.add(Cuboid::new(11.0, 0.5, 11.0)),
            block: meshes.add(Cuboid::new(6.0, 5.0, 6.0)),
            biome: [
                Color::srgb(0.33, 0.52, 0.22),
                Color::srgb(0.17, 0.36, 0.15),
                Color::srgb(0.86, 0.79, 0.58),
                Color::srgb(0.10, 0.33, 0.58),
                Color::srgb(0.88, 0.76, 0.57),
                Color::srgb(0.50, 0.44, 0.25),
                Color::srgb(0.24, 0.24, 0.13),
            ]
            .map(|c| m(lit(c))),
            socket: [
                Color::srgb(0.45, 0.80, 0.32),
                Color::srgb(0.08, 0.38, 0.14),
                Color::srgb(0.16, 0.16, 0.18),
                Color::srgb(0.20, 0.55, 1.00),
                Color::srgb(0.96, 0.86, 0.56),
                Color::srgb(0.04, 0.18, 0.55),
                Color::srgb(0.60, 0.50, 0.84),
                Color::srgb(0.81, 0.58, 0.26),
                Color::srgb(0.71, 0.83, 0.88),
                Color::srgb(0.47, 0.42, 0.22),
            ]
            .map(|c| m(flat(c))),
            block_mat: m(lit(Color::srgb(0.80, 0.72, 0.60))),
        }
    }
}

/// `setup`'s play arm: plain assets, a fresh spawn record, and the start camera.
pub fn setup(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) -> Transform {
    commands.insert_resource(PlainAssets::new(meshes, materials));
    commands.insert_resource(chunks::PlayChunks::default());
    commands.insert_resource(PlaySpawned {
        rebuild: true,
        ..default()
    });
    commands.insert_resource(water::tiles::PlayWater::default());
    commands.insert_resource(affordances::Affordances::default());
    commands.insert_resource(PlayWaiting::default());
    commands.insert_resource(ghost::GhostMeshes::default());
    commands.insert_resource(rise::PlayDust::default());
    commands.insert_resource(SlopeMeshes::default());
    Transform::from_xyz(14.0, 95.0, 125.0).looking_at(Vec3::new(14.0, 0.0, 16.0), Vec3::Y)
}

/// Requests the core pack the first time the play scenario runs, then each frame the packs the
/// view and the selected tile need and, after the first interaction, the rest ([`packs`]).
#[allow(clippy::too_many_arguments)]
pub fn start_kit(
    mut commands: Commands,
    active: Res<ActiveScenario>,
    kit: Option<Res<PlayKit>>,
    packs: Option<ResMut<PlayPacks>>,
    requests: Option<Res<PackRequests>>,
    view: Res<PlayView>,
    catalog: Res<PlayCatalog>,
    (device, server): (Option<Res<RenderDevice>>, Res<AssetServer>),
) {
    if active.0 != Scenario::Play {
        return;
    }
    if let (Some(_), Some(mut packs)) = (&kit, packs) {
        let changed = view.is_changed();
        packs.update(&view, changed, &catalog.0, requests.as_deref(), &server);
        if changed {
            packs.refresh_waiting(&view, &catalog.0);
        }
        return;
    }
    let (None, Some(device)) = (kit, device) else {
        return;
    };
    let f = device.features();
    let family = select_family(
        f.contains(WgpuFeatures::TEXTURE_COMPRESSION_BC),
        f.contains(WgpuFeatures::TEXTURE_COMPRESSION_ASTC),
    );
    let manifest = match parse_manifest(MANIFEST) {
        Ok(m) => m,
        Err(e) => {
            warn!("play: {e}, drawing placeholders only");
            commands.insert_resource(PlayKit::Ready(HashMap::new()));
            return;
        }
    };
    let mut packs = PlayPacks::new(manifest, family);
    packs.request(hex_assets::CORE_PACK, &server);
    commands.insert_resource(packs);
    commands.insert_resource(PlayKit::Loading(HashMap::new()));
}

/// Builds the meshes and materials of every piece in the packs that finished loading (the slot
/// walk of `kit_scene::finish_kit`). Core's arrival draws the world; a later pack's pieces swap in
/// place on the tiles that draw them (`sync`).
#[allow(clippy::too_many_arguments)]
pub fn finish_kit(
    mut commands: Commands,
    mut kit: Option<ResMut<PlayKit>>,
    mut packs: Option<ResMut<PlayPacks>>,
    spawned: Option<ResMut<PlaySpawned>>,
    view: Res<PlayView>,
    catalog: Res<PlayCatalog>,
    server: Res<AssetServer>,
    (gltfs, gltf_meshes, gltf_nodes, mut materials, mut meshes): (
        Res<Assets<Gltf>>,
        Res<Assets<GltfMesh>>,
        Res<Assets<GltfNode>>,
        ResMut<Assets<KitMaterial>>,
        ResMut<Assets<Mesh>>,
    ),
    config: Res<RenderConfig>,
    mut coalesced: Local<coalesce::KitCoalesced>,
) {
    let (Some(kit), Some(packs)) = (kit.as_mut(), packs.as_deref_mut()) else {
        return;
    };
    let arrived = packs.poll(&server);
    if arrived.is_empty() {
        return;
    }
    // `PlayKit` is marked changed only on a frame a pack arrives: scatter's `sync` redraws every
    // tile and rewrites its report whenever it changes.
    let kit: &mut PlayKit = kit;
    packs.refresh_waiting(&view, &catalog.0);
    let (PlayKit::Loading(pieces) | PlayKit::Ready(pieces)) = &mut *kit;
    let mut built = HashSet::new();
    for pack in arrived {
        let ids: Vec<String> = packs
            .manifest
            .pack_pieces(pack)
            .map(|e| e.id.clone())
            .collect();
        for id in ids {
            let parts = build_piece(
                &id,
                packs,
                &server,
                (&gltfs, &gltf_meshes, &gltf_nodes, &mut materials),
                config.kit_hooks,
            );
            if parts.is_empty() {
                warn!("play: kit piece {id} failed to load, drawn as a placeholder");
                packs.mark_lost(&id);
                continue;
            }
            let (groups, left_out) = if hex_render::kit_instances::kit_ablate().coalesce {
                (vec![], vec![])
            } else {
                coalesce::coalesce_piece(&parts, &mut meshes, &mut materials)
            };
            for (m, why) in left_out {
                if why != coalesce::Excluded::Alone
                    && let Some(p) = parts.iter().find(|p| p.material.id() == m)
                {
                    coalesced.1.insert(format!("{id}/{}: {why:?}", p.slot));
                }
            }
            coalesced.0.insert(id.clone(), groups);
            pieces.insert(id.clone(), parts);
            built.insert(id);
        }
    }
    info!("play: kit pieces ready: {:?}", {
        let mut ids: Vec<_> = pieces.keys().collect();
        ids.sort();
        ids
    });
    let families = chunks::KitFamilies::build(pieces, &coalesced.0);
    let groups: Vec<_> = coalesced.0.values().flatten().collect();
    info!(
        "play: slot coalescing: {} instanced draw slots, {} without it ({} groups merge {} slots; {} groups use vertex roughness, {} more groups without it); left out: {:?}",
        families.count(),
        chunks::KitFamilies::build(pieces, &HashMap::new()).count(),
        groups.len(),
        groups.iter().map(|g| g.members.len()).sum::<usize>(),
        groups.iter().filter(|g| g.roughness_values > 1).count(),
        groups.iter().map(|g| g.roughness_values - 1).sum::<usize>(),
        coalesced.1
    );
    commands.insert_resource(families);
    let mut spawned = spawned;
    if packs.core_ready()
        && let PlayKit::Loading(pieces) = &mut *kit
    {
        let pieces = std::mem::take(pieces);
        *kit = PlayKit::Ready(pieces);
        if let Some(s) = spawned.as_deref_mut() {
            s.rebuild = true;
        }
    } else if matches!(kit, PlayKit::Ready(_))
        && let Some(s) = spawned.as_deref_mut()
    {
        s.refresh.extend(built);
    }
}

/// One loaded piece's parts by LOD, with a material per manifest slot, and each LOD's rotor (the
/// node lookup of `kit_scene::finish_kit`) after its body. A lighthouse's lamp part
/// (`<id>_lamp_lod<n>`) rides the rotor channel: it draws at its node under its LOD's body. So does
/// a volcano's lava (`volcano_lava_lod<n>`), whose material is the eruption's (`crate::volcano`): it
/// takes none here.
fn build_piece(
    id: &str,
    packs: &PlayPacks,
    server: &AssetServer,
    (gltfs, gltf_meshes, gltf_nodes, materials): (
        &Assets<Gltf>,
        &Assets<GltfMesh>,
        &Assets<GltfNode>,
        &mut Assets<KitMaterial>,
    ),
    hooks: hex_render::config::KitHooks,
) -> Vec<KitPart> {
    let (manifest, family) = (&packs.manifest, packs.family);
    let failed = |h: &Handle<Gltf>| {
        server.load_state(h).is_failed() || server.recursive_dependency_load_state(h).is_failed()
    };
    let (Some(g), Some(entry)) = (
        packs
            .glb(id)
            .filter(|h| !failed(h))
            .and_then(|h| gltfs.get(h)),
        manifest.pieces.iter().find(|e| e.id == id),
    ) else {
        return vec![];
    };
    let mut parts = vec![];
    let mut by_slot: HashMap<String, Option<Handle<KitMaterial>>> = HashMap::new();
    for lod in 0..3usize {
        let Some(gm) = g
            .named_meshes
            .get(format!("{id}_lod{lod}").as_str())
            .and_then(|mh| gltf_meshes.get(mh))
        else {
            continue;
        };
        let rotor = g
            .named_nodes
            .get(rotor_mesh_name(id, lod).as_str())
            .and_then(|h| gltf_nodes.get(h))
            .and_then(|node| {
                let rm = node.mesh.as_ref().and_then(|h| gltf_meshes.get(h))?;
                Some((rm, node.transform))
            });
        let runtime_part = if is_lighthouse(id) {
            Some(LAMP_PART)
        } else {
            (id == volcano::PIECE).then_some(volcano::LAVA_PART)
        };
        let lamp = runtime_part
            .and_then(|part| g.named_nodes.get(part_mesh_name(id, part, lod).as_str()))
            .and_then(|h| gltf_nodes.get(h))
            .and_then(|node| {
                let lm = node.mesh.as_ref().and_then(|h| gltf_meshes.get(h))?;
                Some((lm, node.transform))
            });
        let bodies = gm.primitives.iter().map(|prim| (prim, None));
        let rotors = rotor
            .into_iter()
            .chain(lamp)
            .flat_map(|(rm, t)| rm.primitives.iter().map(move |prim| (prim, Some(t))));
        for (prim, rotor) in bodies.chain(rotors) {
            let slot_name = prim
                .material
                .as_ref()
                .and_then(|mh| {
                    g.named_materials
                        .iter()
                        .find(|(_, v)| *v == mh)
                        .map(|(k, _)| k.to_string())
                })
                .unwrap_or_default();
            if id == volcano::PIECE && rotor.is_some() {
                parts.push(KitPart {
                    lod,
                    mesh: prim.mesh.clone(),
                    material: Handle::default(),
                    slot: slot_name,
                    rotor,
                });
                continue;
            }
            let Some(slot) = entry.slots.get(&slot_name) else {
                continue;
            };
            let mat = by_slot
                .entry(slot_name.clone())
                .or_insert_with(|| match slot_requests(manifest, entry, slot, family) {
                    Ok(r) => Some(materials.add(build_material(server, slot, &r, hooks))),
                    Err(e) => {
                        warn!("play: {e}, slot {slot_name} skipped");
                        None
                    }
                })
                .clone();
            if let Some(material) = mat {
                parts.push(KitPart {
                    lod,
                    mesh: prim.mesh.clone(),
                    material,
                    slot: slot_name,
                    rotor,
                });
            }
        }
    }
    parts
}

/// The LODs body part `part` of a piece (`parts`) draws through: its own, plus the LOD1 range
/// when the piece has no LOD1 mesh for its material slot ([`lod_cover`]).
pub(crate) fn part_cover(parts: &[KitPart], part: &KitPart) -> LodCover {
    let mut present = [false; 3];
    for q in parts
        .iter()
        .filter(|q| q.rotor.is_none() && q.slot == part.slot)
    {
        present[q.lod.min(2)] = true;
    }
    lod_cover(present, part.lod)
}

/// Whether a tile's centre is drawn from the kit: it has no centre piece (a river channel tile,
/// whose banks are runtime scatter, or a plain land tile), or `has` its centre piece.
pub(crate) fn centre_ready(def: &TileDef, has: impl Fn(&str) -> bool) -> bool {
    def.center.as_ref().is_none_or(|c| has(c.as_str()))
}

fn spawn_kit(
    p: &mut ChildSpawnerCommands,
    kit: &HashMap<String, Vec<KitPart>>,
    piece: &str,
    t: Transform,
    rise: Option<(Axial, RiseRole)>,
) -> bool {
    spawn_kit_parts(p, kit, piece, t, rise).is_some()
}

/// [`spawn_kit`], returning the spawned part entities (`None` when the piece is not in the kit).
///
/// A rotor part spawns as a child of its LOD's first body part, at its node transform, so it rides
/// the hero's placement and rise (scale and visibility) and [`hex_render::kit_runtime::spin_rotors`] turns
/// it in its parent's frame. Its phase comes from the cell and where its hub stands on the tile.
/// A lighthouse's rotor-channel parts are its lamp: they take a [`LighthouseLamp`] instead, which
/// `hex_render::lighthouse::spin_lamps` turns, and the first LOD0 one carries the beam. A volcano's
/// are its lava: they take a [`VolcanoLava`] and no material, hidden until
/// `crate::volcano::draw` dresses them.
fn spawn_kit_parts(
    p: &mut ChildSpawnerCommands,
    kit: &HashMap<String, Vec<KitPart>>,
    piece: &str,
    t: Transform,
    rise: Option<(Axial, RiseRole)>,
) -> Option<Vec<Entity>> {
    spawn_kit_parts_with(p, kit, piece, t, rise, &mut |part| part.mesh.clone())
}

/// [`spawn_kit_parts`] drawing each part with the mesh `mesh` gives it (a ramp's draped road).
fn spawn_kit_parts_with(
    p: &mut ChildSpawnerCommands,
    kit: &HashMap<String, Vec<KitPart>>,
    piece: &str,
    t: Transform,
    rise: Option<(Axial, RiseRole)>,
    mesh: &mut dyn FnMut(&KitPart) -> Handle<Mesh>,
) -> Option<Vec<Entity>> {
    let parts = kit.get(piece)?;
    let mut out = vec![];
    let mut bodies: [Option<Entity>; 3] = [None; 3];
    let lighthouse = is_lighthouse(piece);
    let mut beam = lighthouse;
    for part in parts {
        if let Some(rest) = part.rotor {
            let Some(body) = bodies.get(part.lod).copied().flatten() else {
                continue;
            };
            let [x, z] = rise.map_or([0.0; 2], |(cell, _)| cell.to_world(HEX_RADIUS));
            let hub = Vec3::new(x, 0.0, z) + (t * rest).translation;
            let mut e = p.commands_mut().spawn((
                Mesh3d(mesh(part)),
                rest,
                lod_range(part.lod),
                Lod(part.lod as u8),
                SceneEntity,
                ChildOf(body),
            ));
            if piece == volcano::PIECE {
                e.insert((
                    VolcanoLava,
                    Visibility::Hidden,
                    bevy::light::NotShadowCaster,
                ));
                out.push(e.id());
                continue;
            }
            e.insert(MeshMaterial3d(part.material.clone()));
            if lighthouse {
                e.insert(LighthouseLamp {
                    base: rest,
                    phase: rotor_phase(hub),
                    beam: part.lod == 0 && std::mem::take(&mut beam),
                });
            } else {
                e.insert(KitRotor {
                    base: rest,
                    phase: rotor_phase(hub),
                });
            }
            out.push(e.id());
            continue;
        }
        let cover = part_cover(parts, part);
        let mut e = p.spawn((
            Mesh3d(mesh(part)),
            MeshMaterial3d(part.material.clone()),
            t,
            lod_cover_range(cover),
            Lod(part.lod as u8),
            SceneEntity,
        ));
        if cover.first as usize != part.lod || cover.last as usize != part.lod {
            e.insert(cover);
        }
        if let Some((cell, role)) = rise {
            e.insert(RisePart::new(cell, role, t));
        }
        if let Some(wall) = tunnels::WallPart::of(&part.slot) {
            e.insert(wall);
        }
        if let Some(slot) = tunnels::TunnelSlot::of(&part.slot) {
            e.insert(slot);
            if !slot.shown(false) {
                e.insert(Visibility::Hidden);
            }
        }
        if let Some(b) = bodies.get_mut(part.lod) {
            b.get_or_insert(e.id());
        }
        out.push(e.id());
    }
    Some(out)
}

/// Leaves the buffer stops out of play: the thumbnail renderer (`--thumbs`) draws each tile alone,
/// every rail edge open, and its images must not show them (owner D2-Q4).
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct NoBufferStops;

/// Leaves the field boundaries out of play (`hex_core::boundary`): they span two tiles, so the
/// thumbnail renderer, which draws each tile alone, keeps them out of its images (as it does the
/// buffer stops and boats). A lone tile has no neighbour to fence anyway.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct NoBoundaries;

/// Leaves the waterfalls out of play (`water::tiles::without_falls`): no falling sheet and no
/// plunge pool. A fall spans two tiles, so the thumbnail renderer, which draws each tile alone,
/// keeps them out of its images, as it does the boundaries.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct NoFalls;

/// The fall-face piece of a waterfall `drop` levels high (rivers-at-levels Task 18). A drop is 1 to
/// [`hex_core::MAX_LEVEL`] (3).
pub const fn fall_face_piece(drop: u8) -> &'static str {
    match drop {
        0 | 1 => "waterfall_l1",
        2 => "waterfall_l2",
        _ => "waterfall_l3",
    }
}

/// A fall face's transform under its upper tile's root (rotated `rotation` steps): the piece is
/// authored on edge 0 at the seam, so it turns to the root-local edge of the fall's world `edge`.
/// The root carries the level.
pub fn fall_face_local(rotation: u8, edge: u8) -> Transform {
    Transform::from_rotation(piece_rotation((edge % 6 + 6 - rotation % 6) % 6))
}

/// What a drawn fall face was drawn for: its upper tile's root, the lower tile and the drop. Any
/// change (a level, a rotation, a replace on either side) draws it afresh.
#[derive(Clone, Debug, PartialEq)]
struct FaceDrawn {
    root: Entity,
    lower: PlayTile,
    drop: u8,
}

/// The fall faces drawn under their upper tiles' roots, by (upper cell, world edge).
#[derive(Default)]
pub struct FallFaces(HashMap<(Axial, u8), (FaceDrawn, Vec<Entity>)>);

/// Draws one fall face per waterfall in `falls` whose two tiles are drawn (`tiles`), under the
/// upper tile's root at the seam, and despawns every face whose fall is gone or whose lower tile
/// changed. A face whose upper root left the view is only forgotten: it sinks with that root. `force` redraws the faces under those upper cells (a root whose children a pack
/// refresh rebuilt, or the face pieces arriving). A face rises with its upper tile when that one
/// is `rising`, else with its lower tile when that one is, as a field boundary does.
fn respawn_fall_faces(
    commands: &mut Commands,
    faces: &mut FallFaces,
    tiles: &HashMap<Axial, (PlayTile, Entity)>,
    kit: &HashMap<String, Vec<KitPart>>,
    falls: &[hex_core::river::Waterfall],
    (force, rising): (&BTreeSet<Axial>, &BTreeSet<Axial>),
) {
    let want: HashMap<(Axial, u8), FaceDrawn> = falls
        .iter()
        .filter_map(|w| {
            let (_, root) = tiles.get(&w.upper)?;
            let (lower, _) = tiles.get(&w.lower)?;
            Some((
                (w.upper, w.edge),
                FaceDrawn {
                    root: *root,
                    lower: lower.clone(),
                    drop: w.drop,
                },
            ))
        })
        .collect();
    faces.0.retain(|(cell, edge), (drawn, es)| {
        // A root that left the view (bulldozed or replaced) sinks with its face and takes it down.
        if tiles.get(cell).map(|(_, root)| *root) != Some(drawn.root) {
            return false;
        }
        let keep = !force.contains(cell) && want.get(&(*cell, *edge)) == Some(drawn);
        if !keep {
            for e in es.drain(..) {
                commands.entity(e).try_despawn();
            }
        }
        keep
    });
    for ((cell, edge), drawn) in want {
        if faces.0.contains_key(&(cell, edge)) {
            continue;
        }
        let Some((upper, _)) = tiles.get(&cell) else {
            continue;
        };
        let rise = [cell, drawn.lower.cell]
            .into_iter()
            .find(|c| rising.contains(c))
            .map(|c| (c, RiseRole::Edge));
        let t = fall_face_local(upper.rotation, edge);
        let mut ids = vec![];
        commands.entity(drawn.root).with_children(|p| {
            ids = spawn_kit_parts(p, kit, fall_face_piece(drawn.drop), t, rise).unwrap_or_default();
        });
        faces.0.insert((cell, edge), (drawn, ids));
    }
}

/// A buffer stop's transform under its tile root ([`rail_end`]): at the cap height, its +X along
/// the stop's heading toward the edge.
pub(crate) fn buffer_stop_local(s: &BufferStop) -> Transform {
    Transform::from_xyz(s.pos[0], 0.0, s.pos[1]).with_rotation(Quat::from_rotation_y(-s.yaw()))
}

/// Re-draws the pair edge pieces of `cells` under their tile roots, and the buffer stops at their
/// open rail ends (owner D2). Each pair piece is authored for edge 0 and placed at its local edge;
/// the root already carries the tile's rotation. A tile new to the view rises its pieces with its
/// edges; a neighbour's update draws them at rest.
fn respawn_pairs(
    commands: &mut Commands,
    spawned: &mut PlaySpawned,
    kit: &HashMap<String, Vec<KitPart>>,
    (catalog, draw_stops, bounds): (&TileCatalog, bool, Option<u64>),
    cells: &BTreeSet<Axial>,
    rising: &BTreeSet<Axial>,
) {
    for &cell in cells {
        for e in spawned.pair_entities.remove(&cell).unwrap_or_default() {
            commands.entity(e).try_despawn();
        }
        let (Some((_, root)), Some(pieces)) = (spawned.tiles.get(&cell), spawned.pairs.get(cell))
        else {
            continue;
        };
        let rise = rising.contains(&cell).then_some((cell, RiseRole::Edge));
        let (stops, fences) = stops_and_fences(&spawned.tiles, catalog, cell, draw_stops, bounds);
        let mut ids = vec![];
        commands.entity(*root).with_children(|p| {
            for (e, piece) in pieces.iter().enumerate() {
                if let Some(piece) = piece {
                    let t = Transform::from_rotation(piece_rotation(e as u8));
                    ids.extend(
                        spawn_kit_parts(p, kit, piece.as_str(), t, rise).unwrap_or_default(),
                    );
                }
            }
            for s in &stops {
                ids.extend(
                    spawn_kit_parts(p, kit, BUFFER_STOP, buffer_stop_local(s), rise)
                        .unwrap_or_default(),
                );
            }
            for f in &fences {
                // A boundary rises with its own tile, or with the neighbour it stands on when that
                // one is the tile placed now (a meadow set down beside a farm).
                let rise = rise.or_else(|| {
                    f.cells
                        .iter()
                        .find(|c| rising.contains(c))
                        .map(|c| (*c, RiseRole::Edge))
                });
                ids.extend(
                    spawn_kit_parts(p, kit, f.piece, boundaries::transform(f), rise)
                        .unwrap_or_default(),
                );
            }
        });
        spawned.pair_entities.insert(cell, ids);
    }
}

/// The buffer stops at the open rail ends of the drawn tile at `cell` (with `draw_stops`) and the
/// field boundaries it owns (B2, from the world seed `bounds`, None when they are left out),
/// reading the drawn `tiles` with footprint ring cells resolved ([`covering`]).
fn stops_and_fences(
    tiles: &HashMap<Axial, (PlayTile, Entity)>,
    catalog: &TileCatalog,
    cell: Axial,
    draw_stops: bool,
    bounds: Option<u64>,
) -> (Vec<BufferStop>, Vec<hex_core::boundary::Placement>) {
    let tile_at = covering(|c: Axial| {
        tiles
            .get(&c)
            .and_then(|(t, _)| Some((catalog.get(&t.tile)?, t.rotation)))
    });
    let stops = tile_at(cell)
        .filter(|_| draw_stops)
        .map_or(vec![], |(def, rot)| {
            rail_end::open_stops(def, cell, rot, &tile_at)
        });
    let level = |c: Axial| tiles.get(&c).map_or(0, |(t, _)| t.level);
    let fences = bounds.map_or(vec![], |seed| {
        boundaries::placements(seed, cell, &tile_at, &level)
    });
    (stops, fences)
}

/// Child transform for something authored on edge 0, moved to local edge `e` at `along` metres
/// from the centre and height `y`.
pub(crate) fn on_edge(e: u8, along: f32, y: f32) -> Transform {
    let rot = piece_rotation(e);
    Transform::from_translation(rot * Vec3::new(along, y, 0.0)).with_rotation(rot)
}

/// A placed tile's root at rest: on its cell at its level (P4), turned to its rotation.
pub fn tile_rest(t: &PlayTile) -> Transform {
    let [x, z] = t.cell.to_world(HEX_RADIUS);
    Transform::from_xyz(x, f32::from(t.level) * LEVEL_STEP, z)
        .with_rotation(piece_rotation(t.rotation))
}

fn spawn_tile(
    commands: &mut Commands,
    plain: &PlainAssets,
    kit: &HashMap<String, Vec<KitPart>>,
    catalog: &TileCatalog,
    t: &PlayTile,
    ground: &mut GroundBuild,
) -> Entity {
    let def = catalog.get(&t.tile);
    let rest = tile_rest(t);
    commands
        .spawn((
            PlayTileRoot,
            rest,
            RisePart::new(t.cell, RiseRole::Root, rest),
            Visibility::default(),
            SceneEntity,
        ))
        .with_children(|p| match def {
            Some(def) => tile_children(p, plain, kit, catalog, def, (t.cell, t.level), ground),
            None => {
                p.spawn((
                    Mesh3d(plain.prism.clone()),
                    MeshMaterial3d(plain.block_mat.clone()),
                    Transform::from_xyz(0.0, -LEVEL_STEP, 0.0),
                    SceneEntity,
                ));
                spawn_column(p, kit, t.level, ground, &plain.block_mat, Vec3::ZERO);
            }
        })
        .id()
}

/// A raised tile's cliff column (P4) under the cell at `at` in the tile root's frame, down to the
/// level-0 floor: in `meadow_base`'s skirt soil once the core pack is in, else in `fallback`.
/// Nothing at level 0.
fn spawn_column(
    p: &mut ChildSpawnerCommands,
    kit: &HashMap<String, Vec<KitPart>>,
    level: u8,
    ground: &mut GroundBuild,
    fallback: &Handle<StandardMaterial>,
    at: Vec3,
) {
    if level == 0 {
        return;
    }
    let mesh = Mesh3d(ground.cache.column(level, ground.meshes));
    let t = Transform::from_translation(at);
    match slope_ground::slot_material(kit, slope_ground::SKIRT_SLOT) {
        Some(mat) => p.spawn((
            mesh,
            MeshMaterial3d(mat),
            t,
            SceneEntity,
            tunnels::WallPart::Side,
        )),
        None => p.spawn((
            mesh,
            MeshMaterial3d(fallback.clone()),
            t,
            SceneEntity,
            tunnels::WallPart::Side,
        )),
    };
}

/// A hero prop's growth (`data/pieces.ron` `rise`): trees scale up, buildings rise a floor at a
/// time (roof included). A hero with no entry (a tile may name a `data/pending-pieces.ron` piece
/// the manifest does not ship yet) rises as a two-floor building.
fn rise_kind(piece: &str) -> PropKind {
    match hex_core::piece::PieceTable::builtin()
        .get(piece)
        .map(|d| d.rise)
    {
        Some(hex_core::piece::Rise::Tree) => PropKind::Tree,
        Some(hex_core::piece::Rise::Building { floors }) => PropKind::Building { floors },
        None => PropKind::Building { floors: 2 },
    }
}

fn tile_children(
    p: &mut ChildSpawnerCommands,
    plain: &PlainAssets,
    kit: &HashMap<String, Vec<KitPart>>,
    catalog: &TileCatalog,
    def: &TileDef,
    (cell, level): (Axial, u8),
    ground: &mut GroundBuild,
) {
    let plain_mesh = |p: &mut ChildSpawnerCommands,
                      mesh: &Handle<Mesh>,
                      mat: &Handle<StandardMaterial>,
                      t: Transform,
                      role: Option<RiseRole>| {
        let mut e = p.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            t,
            SceneEntity,
        ));
        if let Some(role) = role {
            e.insert(RisePart::new(cell, role, t));
        }
    };
    let edge = Some((cell, RiseRole::Edge));
    let center_kit = centre_ready(def, |id| kit.contains_key(id));
    // A water tile's water surface comes from `water::tiles`, and so does its placeholder bed when
    // its base (the bed) is missing. While its centre is missing no river strips or hub are drawn
    // over the channel; road strips stay as the bridge deck.
    let water_bed = water::tiles::stand_in_bed(def, |id| kit.contains_key(id));
    let pending_water = !center_kit && water::tiles::water_kind(def, 0).is_some();
    // A sloped tile's base is its runtime ground in meadow's own cap and skirt materials; a raised
    // tile stands on a cliff column in the skirt's soil down to the level-0 floor (P4).
    let slot = |s: &str| slope_ground::slot_material(kit, s);
    let runtime = def.is_sloped() && !water_bed;
    let drawn_base = match (
        runtime,
        slot(slope_ground::CAP_SLOT),
        slot(slope_ground::SKIRT_SLOT),
    ) {
        (true, Some(cap_mat), Some(skirt_mat)) => {
            let (cap, skirt) = ground.cache.ground(def, ground.meshes);
            for (i, (mesh, mat)) in [(cap, cap_mat), (skirt, skirt_mat)].into_iter().enumerate() {
                let mut e = p.spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(mat),
                    Transform::IDENTITY,
                    SceneEntity,
                ));
                // The skirt (second) is a soil wall a tunnel may open.
                if i == 1 {
                    e.insert(tunnels::WallPart::Side);
                }
            }
            true
        }
        (true, ..) => false,
        (false, ..) => water_bed || spawn_kit(p, kit, def.base.as_str(), Transform::IDENTITY, None),
    };
    let offsets = cell_offsets(def);
    if !drawn_base {
        for &at in &offsets {
            plain_mesh(
                p,
                &plain.prism,
                &plain.biome[biome_index(def.biome)],
                Transform::from_translation(at - Vec3::Y * LEVEL_STEP),
                None,
            );
        }
    }
    for &at in &offsets {
        let fallback = &plain.biome[biome_index(def.biome)];
        spawn_column(p, kit, level, ground, fallback, at);
    }
    let draped = slope_ground::draped_pieces(def, catalog);
    let lanes: Vec<(u8, SocketKind)> = (0..6u8)
        .filter_map(|e| {
            let s = &def.edges[e as usize];
            (s.lane.is_some()
                && (s.kind == SocketKind::Road || (s.kind == SocketKind::River && !pending_water)))
                .then_some((e, s.kind))
        })
        .collect();
    // A ramp's centre and lane-edge pieces follow its field, each part draped once per shape.
    let mut kit_piece = |p: &mut ChildSpawnerCommands, piece: &str, k: u8, t: Transform| {
        if draped.contains(&piece) {
            let GroundBuild { cache, meshes } = &mut *ground;
            spawn_kit_parts_with(p, kit, piece, t, edge, &mut |part| {
                cache.draped(&part.mesh, def, k, meshes)
            })
            .is_some()
        } else {
            spawn_kit(p, kit, piece, t, edge)
        }
    };
    if center_kit {
        if let Some(center) = &def.center {
            kit_piece(p, center.as_str(), 0, Transform::IDENTITY);
        }
        let pieces = def.edge_pieces(catalog.sockets());
        for &(e, kind) in &lanes {
            let piece = pieces[e as usize].map(|k| k.as_str()).unwrap_or_default();
            if !kit_piece(p, piece, e, Transform::from_rotation(piece_rotation(e))) {
                let i = (kind == SocketKind::River) as usize;
                plain_mesh(
                    p,
                    &plain.strip[i],
                    &plain.socket[socket_index(kind)],
                    on_edge(e, APOTHEM / 2.0, 0.05),
                    Some(RiseRole::Edge),
                );
            }
        }
        for e in (0..6u8).filter(|&e| def.edges[e as usize].lane.is_none()) {
            if def.draws_edge_piece(e as usize)
                && let Some(piece) = pieces[e as usize]
            {
                kit_piece(
                    p,
                    piece.as_str(),
                    e,
                    Transform::from_rotation(piece_rotation(e)),
                );
            }
        }
    } else {
        // A pending centre: plain lane strips meeting at a hub, or a pad for a lane-less centre.
        for &(e, kind) in &lanes {
            let i = (kind == SocketKind::River) as usize;
            plain_mesh(
                p,
                &plain.strip[i],
                &plain.socket[socket_index(kind)],
                on_edge(e, APOTHEM / 2.0, 0.05),
                Some(RiseRole::Edge),
            );
        }
        if pending_water {
            // No hub in the channel: the road strips meet over the water.
        } else if let Some(&(_, kind)) = lanes.first() {
            plain_mesh(
                p,
                &plain.hub,
                &plain.socket[socket_index(kind)],
                Transform::from_xyz(0.0, 0.05, 0.0),
                Some(RiseRole::Edge),
            );
        } else if def.center.is_some() && def.biome == Biome::Grass {
            plain_mesh(
                p,
                &plain.pad,
                &plain.block_mat,
                Transform::from_xyz(0.0, 0.25, 0.0),
                Some(RiseRole::Edge),
            );
        }
    }
    let count = def.props.hero.len().min(u8::MAX as usize) as u8;
    let herd = crate::farm::herd_slots(def);
    for (i, (h, piece)) in def.hero_pieces(cell).enumerate() {
        let t = Transform::from_xyz(h.at[0], h.y, h.at[1])
            .with_rotation(Quat::from_rotation_y(-h.yaw_deg.to_radians()));
        let role = RiseRole::Prop {
            order: i.min(u8::MAX as usize) as u8,
            count,
            kind: rise_kind(piece),
        };
        if herd.contains(&i) && kit.contains_key(piece) {
            // A wandering animal (`farm`): a parent at its slot that `farm::pose` moves, its
            // parts under it at rest.
            p.spawn((
                crate::farm::HerdAnimal {
                    cell,
                    slot: i.min(u8::MAX as usize) as u8,
                },
                t,
                Visibility::default(),
                SceneEntity,
            ))
            .with_children(|c| {
                spawn_kit(c, kit, piece, Transform::IDENTITY, Some((cell, role)));
            });
            continue;
        }
        if !spawn_kit(p, kit, piece, t, Some((cell, role))) {
            plain_mesh(
                p,
                &plain.block,
                &plain.block_mat,
                t * Transform::from_xyz(0.0, 2.5, 0.0),
                Some(role),
            );
        }
    }
}

/// Play's water hooks (`water::tiles`): the water entities, the water clock, and the camera.
type WaterHooks<'w, 's> = (
    Option<ResMut<'w, water::tiles::PlayWater>>,
    Option<Res<'w, water::WaterClock>>,
    Query<'w, 's, Entity, (With<Camera3d>, Without<water::tiles::PlayWaterCamera>)>,
    ResMut<'w, Assets<Mesh>>,
    ResMut<'w, Assets<Image>>,
    ResMut<'w, Assets<water::WaterMaterial>>,
    ResMut<'w, Assets<water::TerrainMaterial>>,
);

/// Play's rise hooks: the rise state, reduced motion and the rise cue writer.
type RiseHooks<'w> = (
    ResMut<'w, PlayRises>,
    Res<'w, ReducedMotion>,
    MessageWriter<'w, RiseMessage>,
);

/// Spawns and despawns tile entities to match the view. Tiles wait for the core pack. A placed
/// tile that draws a piece from a pack still streaming is hidden, and so are its water entities,
/// until every such pack arrives (owner decision A10, 2026-10-14): the placement itself has
/// already registered in the game, and the empty slot shows the [`PlayWaiting`] outline. On
/// arrival its children are respawned with the kit look and it rises then (or appears at rest if
/// it was hidden by a rebuild). A piece outside the manifest, or one that failed to load, still
/// draws its placeholder, since its pack is ready. Water tiles also get their surfaces, cut faces
/// and placeholder beds (`water::tiles::sync`, which respawns a cell whose base piece arrived).
///
/// A tile new to the view (not on a rebuild) fast-forwards every running rise and starts its own;
/// a tile gone from it sinks with its released water entities. A rebuild (core arriving, a switch
/// into the scenario) draws every tile at rest.
#[allow(clippy::too_many_arguments)]
pub fn sync(
    mut commands: Commands,
    active: Res<ActiveScenario>,
    view: Res<PlayView>,
    spawned: Option<ResMut<PlaySpawned>>,
    plain: Option<Res<PlainAssets>>,
    kit: Option<Res<PlayKit>>,
    catalog: Res<PlayCatalog>,
    config: Res<RenderConfig>,
    (water, clock, cameras, mut meshes, mut images, mut water_mats, mut terrain_mats): WaterHooks,
    (mut rises, reduced, mut cues): RiseHooks,
    (packs, waiting_out, children, no_stops, no_bounds, slope, no_falls): (
        Option<Res<PlayPacks>>,
        Option<ResMut<PlayWaiting>>,
        Query<&Children>,
        Option<Res<NoBufferStops>>,
        Option<Res<NoBoundaries>>,
        Option<ResMut<SlopeMeshes>>,
        Option<Res<NoFalls>>,
    ),
    mut faces: Local<FallFaces>,
) {
    let (Scenario::Play, Some(mut spawned), Some(plain), Some(mut slope)) =
        (active.0, spawned, plain, slope)
    else {
        return;
    };
    let stops = no_stops.is_none();
    // The buffer stop piece built since the last sync: every rail tile draws its stops now.
    let stops_arrived = spawned.refresh.contains(BUFFER_STOP);
    // A boundary piece (or the hedgerow oak, in the forest pack) built since the last sync: every
    // field tile redraws its boundaries.
    let bounds_arrived = hex_core::boundary::PIECES
        .iter()
        .chain([&hex_core::boundary::hedgerow_oak()])
        .any(|p| spawned.refresh.contains(*p));
    let bounds = no_bounds.is_none().then_some(view.world_seed);
    // A fall-face piece built since the last sync: every face draws afresh with the kit look.
    let faces_arrived = (1..=3).any(|d| spawned.refresh.contains(fall_face_piece(d)));
    let waits = |t: &PlayTile| {
        packs.as_deref().is_some_and(|p| {
            catalog
                .0
                .get(&t.tile)
                .is_some_and(|def| p.tile_waiting(def, &catalog.0))
        })
    };
    // Hidden tiles whose packs have all arrived: drawn this frame even when no piece was built
    // (a piece that failed to load draws its placeholder).
    let arrived: Vec<Axial> = spawned
        .hidden
        .keys()
        .copied()
        .filter(|c| spawned.tiles.get(c).is_some_and(|(t, _)| !waits(t)))
        .collect();
    // The play camera and clock get what water needs as soon as the scenario is up (`setup` only
    // adds them for the look-dev scenarios), so the first water tile changes no pipeline.
    for cam in &cameras {
        water::tiles::prepare_camera(&mut commands.entity(cam), config.tier);
    }
    if clock.is_none() {
        commands.insert_resource(water::WaterClock {
            t: 0.0,
            fixed: config.water_fixed,
        });
    }
    if !spawned.bypass_change_detection().rebuild_for(view.epoch)
        && !view.is_changed()
        && spawned.refresh.is_empty()
        && arrived.is_empty()
    {
        return;
    }
    let Some(PlayKit::Ready(kit)) = kit.as_deref() else {
        return;
    };
    let waiting_cells: HashSet<Axial> = view
        .tiles
        .iter()
        .filter(|t| waits(t))
        .map(|t| t.cell)
        .collect();
    let rebuild = spawned.rebuild;
    if rebuild {
        for (_, (_, e)) in spawned.tiles.drain() {
            commands.entity(e).try_despawn();
        }
        rises.reset(view.tiles.iter().map(|t| t.cell), &mut commands);
        for &c in &waiting_cells {
            rises.undrawn(c);
        }
        spawned.rebuild = false;
        spawned.pairs = PairPieces::default();
        spawned.pair_entities.clear();
        spawned.refresh.clear();
        spawned.hidden.clear();
        faces.0.clear();
    }
    // Water entities of hidden tiles wait with them.
    let water_tiles: Vec<PlayTile> = view
        .tiles
        .iter()
        .filter(|t| !waiting_cells.contains(&t.cell))
        .cloned()
        .collect();
    // The fall faces stand at the seams the water draws sheets over, so they wait with it too.
    let falls = if no_falls.is_none() {
        water::tiles::waterfalls(&water_tiles, &catalog.0)
    } else {
        vec![]
    };
    let mut released: HashMap<Axial, Vec<Entity>> = HashMap::new();
    if let Some(mut water) = water {
        released = water::tiles::sync(
            &mut commands,
            &mut water,
            water::tiles::WaterAssets {
                meshes: &mut meshes,
                images: &mut images,
                water_mats: &mut water_mats,
                terrain_mats: &mut terrain_mats,
            },
            config.tier,
            &water_tiles,
            &catalog.0,
            |id| kit.contains_key(id),
            rebuild,
            no_falls.is_none(),
        )
        .into_iter()
        .collect();
    }
    let mut out = vec![];
    let want: HashMap<Axial, &PlayTile> = view.tiles.iter().map(|t| (t.cell, t)).collect();
    // Footprint tiles leaving the view: their ring cells change with their anchor.
    let gone_footprints: HashSet<Axial> = spawned
        .tiles
        .iter()
        .filter(|(c, (t, _))| want.get(c) != Some(&t))
        .filter(|(_, (t, _))| catalog.0.get(&t.tile).is_some_and(TileDef::is_mega))
        .map(|(c, _)| *c)
        .collect();
    let (mut changed, swapped_cells) = sync_spans::remove_tiles(
        &mut commands,
        &mut spawned,
        &view,
        &want,
        &mut released,
        &children,
        (&mut rises, reduced.0, &mut out),
    );
    let mut ground = GroundBuild {
        cache: &mut slope,
        meshes: &mut meshes,
    };
    let (refreshed, shown) = sync_spans::refresh_tiles(
        &mut commands,
        &mut spawned,
        &plain,
        kit,
        &catalog.0,
        arrived,
        &mut rises,
        reduced.0,
        &mut out,
        &mut ground,
    );
    let added: Vec<&PlayTile> = view
        .tiles
        .iter()
        .filter(|t| !spawned.tiles.contains_key(&t.cell))
        .collect();
    if !rebuild && !added.is_empty() {
        rises.fast_forward(&mut out);
    }
    let added_cells: BTreeSet<Axial> = added.iter().map(|t| t.cell).collect();
    for t in added {
        let swap = swapped_cells.contains(&t.cell);
        if !swap {
            rises.cancel_sink(t.cell, &mut commands);
        }
        let e = spawn_tile(&mut commands, &plain, kit, &catalog.0, t, &mut ground);
        spawned.tiles.insert(t.cell, (t.clone(), e));
        if waiting_cells.contains(&t.cell) {
            commands.entity(e).insert(Visibility::Hidden);
            spawned.hidden.insert(t.cell, !rebuild);
            rises.undrawn(t.cell);
            continue;
        }
        match catalog.0.get(&t.tile).filter(|_| !rebuild) {
            Some(def) => {
                rises.begin(t.cell, (&t.tile, t.level), &def.rise, reduced.0, &mut out);
                if swap {
                    rises.delay(t.cell, rise::SinkKind::Replace.seconds());
                }
            }
            None => rises.rest(t.cell),
        }
    }
    changed.extend(added_cells.iter().copied());
    let changed = with_rings(changed, |c| {
        gone_footprints.contains(&c) || view.is_footprint(c)
    });
    let at = |cell: Axial| occupant_def(&view, &catalog.0, cell);
    // A rail tile's buffer stops depend on its neighbours: an edit next to it re-draws them.
    let near: BTreeSet<Axial> = changed
        .iter()
        .flat_map(|c| (0..6).map(move |e| c.neighbor(e)))
        .collect();
    // A field tile's boundaries read the tiles up to two cells away (a farm's gate reads all its
    // edges): an edit within that radius redraws them.
    let field_tile = |c: &Axial| {
        at(*c).is_some_and(|(def, ..)| hex_core::boundary::FIELD_TILES.contains(&def.id.as_str()))
    };
    let near_fields: BTreeSet<Axial> = changed
        .iter()
        .flat_map(|c| hex_core::boundary::within(*c, 2))
        .filter(field_tile)
        .collect();
    let mut redraw = spawned.pairs.update(&catalog.0, changed, at);
    if bounds.is_some() {
        redraw.extend(near_fields);
        if bounds_arrived {
            redraw.extend(want.keys().copied().filter(field_tile));
        }
    }
    let rail_tile =
        |c: &Axial| at(*c).is_some_and(|(def, ..)| (0..6).any(|e| rail_end::rail_edge(def, e)));
    redraw.extend(near.into_iter().filter(rail_tile));
    if stops_arrived {
        redraw.extend(want.keys().copied().filter(rail_tile));
    }
    // A tile drawn afresh, or whose children a pack refresh rebuilt, has none of its pair pieces
    // yet, even where the resolution did not change; a pair piece whose pack just arrived swaps
    // from nothing to the kit in place.
    redraw.extend(added_cells.iter().copied());
    let mut redraw_faces = refreshed.clone();
    if faces_arrived {
        redraw_faces.extend(falls.iter().map(|w| w.upper));
    }
    redraw.extend(refreshed);
    let mut rising = if rebuild {
        BTreeSet::new()
    } else {
        added_cells
    };
    rising.extend(shown);
    respawn_pairs(
        &mut commands,
        &mut spawned,
        kit,
        (&catalog.0, stops, bounds),
        &redraw,
        &rising,
    );
    respawn_fall_faces(
        &mut commands,
        &mut faces,
        &spawned.tiles,
        kit,
        &falls,
        (&redraw_faces, &rising),
    );
    cues.write_batch(out);
    let mut now: Vec<Axial> = spawned.hidden.keys().copied().collect();
    now.sort_by_key(|c| (c.q, c.r));
    if let Some(mut w) = waiting_out
        && w.0 != now
    {
        w.0 = now;
    }
}

/// The tile covering `cell` in `view` as [`hex_core::pair_edge_pieces`] reads it: its definition,
/// rotation and the cell's ring direction from its anchor.
fn occupant_def<'a>(
    view: &'a PlayView,
    catalog: &'a TileCatalog,
    cell: Axial,
) -> Option<(&'a TileDef, u8, Option<u8>)> {
    let (t, ring) = view.occupant(cell)?;
    Some((catalog.get(&t.tile)?, t.rotation, ring))
}

/// `at` with a footprint tile's ring cells answering as that tile: a cell with no tile of its own
/// next to a footprint anchor is one of its members. Its sockets read as the anchor's base edges.
pub(crate) fn covering<'a>(
    at: impl Fn(Axial) -> Option<(&'a TileDef, u8)>,
) -> impl Fn(Axial) -> Option<(&'a TileDef, u8)> {
    move |cell| {
        at(cell).or_else(|| {
            (0..6)
                .filter_map(|d| at(cell.neighbor(d)))
                .find(|(def, _)| def.is_mega())
        })
    }
}

/// `changed` plus the ring cells of every footprint anchored in it (`footprint(cell)`), so the
/// pair pieces of the cells around a ring are re-evaluated when the footprint comes or goes.
fn with_rings(changed: BTreeSet<Axial>, footprint: impl Fn(Axial) -> bool) -> BTreeSet<Axial> {
    let rings: Vec<Axial> = changed
        .iter()
        .filter(|&&c| footprint(c))
        .flat_map(|&c| hex_core::footprint::members(c))
        .collect();
    let mut out = changed;
    out.extend(rings);
    out
}

mod sync_spans {
    use super::*;

    pub(super) fn remove_tiles(
        commands: &mut Commands,
        spawned: &mut PlaySpawned,
        view: &PlayView,
        want: &HashMap<Axial, &PlayTile>,
        released: &mut HashMap<Axial, Vec<Entity>>,
        children: &Query<&Children>,
        animation: (&mut PlayRises, bool, &mut Vec<RiseMessage>),
    ) -> (BTreeSet<Axial>, HashSet<Axial>) {
        let (rises, reduced, out) = animation;
        let mut gone = vec![];
        // A cell whose tile changed in place (a replace, or its undo or redo): the old tile sinks
        // without dust and the new one rises once it is down.
        let mut swapped = vec![];
        let mut changed: BTreeSet<Axial> = BTreeSet::new();
        spawned.tiles.retain(|cell, (t, e)| match want.get(cell) {
            Some(w) if *w == t => true,
            Some(_) => {
                swapped.push((*cell, (t.tile.clone(), t.level), *e));
                changed.insert(*cell);
                false
            }
            None => {
                gone.push((*cell, (t.tile.clone(), t.level), *e));
                false
            }
        });
        gone.sort_by_key(|(c, ..)| (c.q, c.r));
        changed.extend(gone.iter().map(|(c, ..)| *c));
        for c in &changed {
            spawned.hidden.remove(c);
        }
        for (cell, (tile, level), root) in gone {
            let mut entities = vec![root];
            entities.extend(released.remove(&cell).unwrap_or_default());
            let kind = if view.bulldozed == Some(cell) {
                rise::SinkKind::Bulldoze
            } else {
                rise::SinkKind::Undo
            };
            rises.remove(cell, (&tile, level), kind, entities, reduced, commands, out);
        }
        let swapped_cells: HashSet<Axial> = swapped.iter().map(|(c, ..)| *c).collect();
        for (cell, (tile, level), root) in swapped {
            let mut entities = vec![root];
            entities.extend(released.remove(&cell).unwrap_or_default());
            // The new tile's rise poses every part of this cell; the sinking tile's parts leave it.
            for &e in &entities {
                commands.entity(e).try_remove::<RisePart>();
                for d in children.iter_descendants(e) {
                    commands.entity(d).try_remove::<RisePart>();
                }
            }
            rises.remove(
                cell,
                (&tile, level),
                rise::SinkKind::Replace,
                entities,
                reduced,
                commands,
                out,
            );
        }
        for (_, es) in std::mem::take(released) {
            for e in es {
                commands.entity(e).try_despawn();
            }
        }
        (changed, swapped_cells)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn refresh_tiles(
        commands: &mut Commands,
        spawned: &mut PlaySpawned,
        plain: &PlainAssets,
        kit: &HashMap<String, Vec<KitPart>>,
        catalog: &TileCatalog,
        arrived: Vec<Axial>,
        rises: &mut PlayRises,
        reduced: bool,
        out: &mut Vec<RiseMessage>,
        ground: &mut GroundBuild,
    ) -> (BTreeSet<Axial>, BTreeSet<Axial>) {
        let refresh = std::mem::take(&mut spawned.refresh);
        let mut refreshed: BTreeSet<Axial> = BTreeSet::new();
        let mut shown: BTreeSet<Axial> = BTreeSet::new();
        for cell in arrived {
            let (Some(rise), Some((t, root))) =
                (spawned.hidden.remove(&cell), spawned.tiles.get(&cell))
            else {
                continue;
            };
            let Some(def) = catalog.get(&t.tile) else {
                continue;
            };
            commands
                .entity(*root)
                .insert(Visibility::Inherited)
                .despawn_children()
                .with_children(|p| {
                    tile_children(p, plain, kit, catalog, def, (cell, t.level), ground)
                });
            if rise {
                rises.begin(cell, (&t.tile, t.level), &def.rise, reduced, out);
            } else {
                rises.rest(cell);
            }
            refreshed.insert(cell);
            shown.insert(cell);
        }
        for (cell, (t, root)) in spawned.tiles.iter().filter(|_| !refresh.is_empty()) {
            if shown.contains(cell) || spawned.hidden.contains_key(cell) {
                continue;
            }
            let Some(def) = catalog.get(&t.tile) else {
                continue;
            };
            if packs::drawn_pieces(def, catalog)
                .iter()
                .any(|p| refresh.contains(*p))
            {
                commands
                    .entity(*root)
                    .despawn_children()
                    .with_children(|p| {
                        tile_children(p, plain, kit, catalog, def, (*cell, t.level), ground)
                    });
                refreshed.insert(*cell);
            }
            let pairs_arrived = spawned
                .pairs
                .get(*cell)
                .is_some_and(|ps| ps.iter().flatten().any(|p| refresh.contains(p.as_str())));
            if pairs_arrived {
                refreshed.insert(*cell);
            }
        }
        (refreshed, shown)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn a_new_view_epoch_redraws_every_tile_at_rest_once() {
        let mut s = PlaySpawned::default();
        assert!(!s.rebuild_for(0), "same epoch: tiles keep their rises");
        assert!(s.rebuild_for(1), "a replaced world redraws at rest");
        s.rebuild = false; // `sync` consumes the flag
        assert!(
            !s.rebuild_for(1),
            "once per epoch, so later placements rise"
        );
    }

    /// A frame on which no pack arrives leaves `PlayKit` unchanged, so scatter's `sync` (which
    /// redraws every tile and rewrites its report when the kit changes) stays idle.
    #[test]
    fn finish_kit_leaves_the_kit_unchanged_when_no_pack_arrives() {
        #[derive(Resource, Default)]
        struct Seen(Vec<bool>);
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Gltf>()
            .init_asset::<GltfMesh>()
            .init_asset::<GltfNode>()
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .init_asset::<KitMaterial>()
            .init_resource::<PlayView>()
            .init_resource::<PlayCatalog>()
            .init_resource::<RenderConfig>()
            .init_resource::<Seen>()
            .insert_resource(PlayKit::Ready(HashMap::new()))
            .insert_resource(PlayPacks::new(
                parse_manifest(MANIFEST).unwrap(),
                hex_assets::TextureFamily::Png,
            ))
            .add_systems(
                Update,
                (finish_kit, |kit: Res<PlayKit>, mut seen: ResMut<Seen>| {
                    seen.0.push(kit.is_changed())
                })
                    .chain(),
            );
        for _ in 0..3 {
            app.update();
        }
        assert_eq!(app.world().resource::<Seen>().0, vec![true, false, false]);
    }

    #[test]
    fn on_edge_points_at_the_edge_midpoint() {
        for e in 0..6u8 {
            let t = on_edge(e, APOTHEM, 0.0);
            let a = (60.0 * e as f32).to_radians();
            let want = Vec3::new(a.cos(), 0.0, a.sin()) * APOTHEM;
            assert!((t.translation - want).length() < 1e-3, "edge {e}");
        }
    }

    /// Houses rise a floor at a time: the cottage two steps (storey and roof), the two-storey
    /// three, the single-storey longhouse and the paddock fence one.
    #[test]
    fn houses_rise_by_their_floors() {
        let floors = |p| match rise_kind(p) {
            PropKind::Building { floors } => floors,
            PropKind::Tree => 0,
        };
        assert_eq!(floors("house_cottage"), 2);
        assert_eq!(floors("house_cottage_b"), 2);
        assert_eq!(floors("house_twostorey"), 3);
        assert_eq!(floors("house_twostorey_b"), 3);
        assert_eq!(floors("house_twostorey_c"), 3);
        assert_eq!(floors("house_longhouse"), 1);
        assert_eq!(floors("fence_paddock"), 1, "a low fence rises in one step");
        assert_eq!(rise_kind("tree_hero_oak"), PropKind::Tree);
    }

    /// A hero with no `data/pieces.ron` entry (a pending piece) rises as a two-floor building
    /// instead of panicking.
    #[test]
    fn a_hero_without_an_entry_rises_as_a_two_floor_building() {
        assert_eq!(
            rise_kind("pending_hero_not_in_the_kit"),
            PropKind::Building { floors: 2 }
        );
    }

    /// A hero's rotor (the windmill's sails) spawns under its LOD's body at its node transform with
    /// a [`KitRotor`] and no rise part of its own, so the rise moves it with the tower and
    /// `spin_rotors` alone writes its transform.
    #[test]
    fn a_hero_rotor_spawns_under_its_lod_body() {
        let rest = Transform::from_xyz(1.0, 9.0, 0.0);
        let part = |lod: usize, rotor: Option<Transform>| KitPart {
            lod,
            mesh: Handle::default(),
            material: Handle::default(),
            slot: "windmill_sail".into(),
            rotor,
        };
        let kit = HashMap::from([(
            "windmill".to_owned(),
            vec![
                part(0, None),
                part(0, Some(rest)),
                part(1, None),
                part(1, Some(rest)),
            ],
        )]);
        let cell = Axial::new(1, 0);
        let role = RiseRole::Prop {
            order: 0,
            count: 1,
            kind: PropKind::Building { floors: 2 },
        };
        let t = Transform::from_rotation(Quat::from_rotation_y(-120f32.to_radians()));
        let mut world = World::new();
        let root = world.spawn_empty().id();
        world.commands().entity(root).with_children(|p| {
            let ids = spawn_kit_parts(p, &kit, "windmill", t, Some((cell, role))).unwrap();
            assert_eq!(ids.len(), 4);
        });
        world.flush();
        let mut rotors = world.query::<(&KitRotor, &Transform, &ChildOf, Has<RisePart>)>();
        let found: Vec<_> = rotors
            .iter(&world)
            .map(|(r, tf, c, rises)| (*r, *tf, c.parent(), rises))
            .collect();
        assert_eq!(found.len(), 2, "one rotor per LOD");
        for (r, tf, parent, rises) in &found {
            assert_eq!((r.base, *tf), (rest, rest));
            assert!(!rises, "the rotor rides its body's rise");
            assert_ne!(*parent, root);
            let body = world.entity(*parent);
            assert!(body.contains::<RisePart>() && !body.contains::<KitRotor>());
        }
        assert_ne!(found[0].2, found[1].2, "each LOD's rotor has its own body");
        assert_eq!(found[0].0.phase, found[1].0.phase, "one hub, one phase");
    }

    /// A lighthouse's lamp (its rotor-channel part) spawns under its LOD's body with a
    /// [`LighthouseLamp`] and no [`KitRotor`], so `spin_lamps` alone turns it, and only the first
    /// LOD0 lamp carries the beam.
    #[test]
    fn a_lighthouse_lamp_spawns_under_its_lod_body_with_one_beam() {
        let rest = Transform::from_xyz(0.0, 14.0, 0.0);
        let part = |lod: usize, lamp: Option<Transform>| KitPart {
            lod,
            mesh: Handle::default(),
            material: Handle::default(),
            slot: "lighthouse_lens".into(),
            rotor: lamp,
        };
        let parts = vec![
            part(0, None),
            part(0, Some(rest)),
            part(0, Some(rest)),
            part(1, None),
            part(1, Some(rest)),
        ];
        let kit = HashMap::from([
            ("lighthouse".to_owned(), parts.clone()),
            ("windmill".to_owned(), parts),
        ]);
        let cell = Axial::new(2, -1);
        let role = RiseRole::Prop {
            order: 0,
            count: 1,
            kind: PropKind::Building { floors: 2 },
        };
        let mut world = World::new();
        let root = world.spawn_empty().id();
        world.commands().entity(root).with_children(|p| {
            let ids = spawn_kit_parts(
                p,
                &kit,
                "lighthouse",
                Transform::IDENTITY,
                Some((cell, role)),
            )
            .unwrap();
            assert_eq!(ids.len(), 5);
        });
        world.flush();
        let mut lamps = world.query::<(
            &LighthouseLamp,
            &Lod,
            &ChildOf,
            Has<KitRotor>,
            Has<RisePart>,
        )>();
        let found: Vec<_> = lamps
            .iter(&world)
            .map(|(l, lod, c, rotor, rises)| (*l, lod.0, c.parent(), rotor, rises))
            .collect();
        assert_eq!(found.len(), 3, "one lamp entity per lamp primitive");
        for (l, _, parent, rotor, rises) in &found {
            assert_eq!(l.base, rest);
            assert!(!rotor && !rises);
            assert!(world.entity(*parent).contains::<RisePart>());
        }
        let beams: Vec<_> = found.iter().filter(|f| f.0.beam).collect();
        assert_eq!(beams.len(), 1, "one beam per lighthouse");
        assert_eq!(beams[0].1, 0, "the beam hangs from LOD0");
        // A non-lighthouse piece keeps the rotor path.
        world.commands().entity(root).with_children(|p| {
            spawn_kit_parts(p, &kit, "windmill", Transform::IDENTITY, None).unwrap();
        });
        world.flush();
        assert_eq!(world.query::<&KitRotor>().iter(&world).count(), 3);
        assert_eq!(world.query::<&LighthouseLamp>().iter(&world).count(), 3);
    }

    /// The volcano's lava spawns under its LOD's body, tagged, hidden and casting no shadow, with no
    /// material and no [`KitRotor`]: the tile stands at rest until the eruption dresses it.
    #[test]
    fn the_volcano_lava_spawns_hidden_under_its_lod_body() {
        let part = |lod: usize, lava: Option<Transform>| KitPart {
            lod,
            mesh: Handle::default(),
            material: Handle::default(),
            slot: "volcano_rock".into(),
            rotor: lava,
        };
        let rest = Some(Transform::IDENTITY);
        let kit = HashMap::from([(
            volcano::PIECE.to_owned(),
            (0..3)
                .flat_map(|lod| [part(lod, None), part(lod, rest)])
                .collect(),
        )]);
        let mut world = World::new();
        let root = world.spawn_empty().id();
        world.commands().entity(root).with_children(|p| {
            spawn_kit_parts(p, &kit, volcano::PIECE, Transform::IDENTITY, None).unwrap();
        });
        world.flush();
        let mut lava = world.query_filtered::<(
            &Visibility,
            &Lod,
            &ChildOf,
            Has<KitRotor>,
            Has<MeshMaterial3d<KitMaterial>>,
            Has<bevy::light::NotShadowCaster>,
        ), With<VolcanoLava>>();
        let found: Vec<_> = lava
            .iter(&world)
            .map(|(v, lod, c, rotor, mat, still)| (*v, lod.0, c.parent(), rotor, mat, still))
            .collect();
        assert_eq!(found.len(), 3);
        for (v, lod, body, rotor, mat, no_shadow) in found {
            assert_eq!(v, Visibility::Hidden);
            assert!(!rotor && !mat && no_shadow);
            assert_eq!(world.entity(body).get::<Lod>().unwrap().0, lod);
        }
    }

    /// A slot with no LOD1 mesh (the windmill's iron straps) keeps its LOD0 part drawing through
    /// the LOD1 range, so it does not vanish past 150 m (owner A2 Q4); a slot with a full chain
    /// keeps each LOD's own range.
    #[test]
    fn a_slot_without_lod1_draws_its_lod0_through_the_lod1_range() {
        let part = |lod: usize, slot: &str| KitPart {
            lod,
            mesh: Handle::default(),
            material: Handle::default(),
            slot: slot.into(),
            rotor: None,
        };
        let parts = vec![
            part(0, "windmill_stone"),
            part(0, "windmill_iron"),
            part(1, "windmill_stone"),
            part(2, "windmill_stone"),
        ];
        let kit = HashMap::from([("windmill".to_owned(), parts)]);
        let mut world = World::new();
        let root = world.spawn_empty().id();
        world.commands().entity(root).with_children(|p| {
            spawn_kit_parts(p, &kit, "windmill", Transform::IDENTITY, None).unwrap();
        });
        world.flush();
        let mut q = world.query::<(
            &Lod,
            &bevy::camera::visibility::VisibilityRange,
            Option<&LodCover>,
        )>();
        let got: Vec<_> = q
            .iter(&world)
            .map(|(l, r, c)| (l.0, r.clone(), c.copied()))
            .collect();
        assert_eq!(got.len(), 4);
        let at = |d: f32| {
            got.iter()
                .filter(|(_, r, _)| r.is_visible_at_all(d))
                .count()
        };
        // Stone at LOD1 plus the iron's LOD0 between the bands, stone LOD2 alone past 405 m.
        assert_eq!(at(200.0), 2);
        assert_eq!(at(100.0), 2);
        assert_eq!(at(500.0), 1);
        let covered: Vec<_> = got
            .iter()
            .filter_map(|(l, _, c)| c.map(|c| (*l, c)))
            .collect();
        assert_eq!(covered, vec![(0, LodCover { first: 0, last: 1 })]);
    }

    /// A tile at level 2 stands 8 m up (P4): its root, which the rise poses from.
    #[test]
    fn root_sits_at_level() {
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut mats = Assets::<StandardMaterial>::default();
        let plain = PlainAssets::new(&mut meshes, &mut mats);
        let catalog = TileCatalog::builtin().unwrap();
        let t = PlayTile {
            cell: Axial::new(1, 0),
            tile: "meadow".into(),
            rotation: 0,
            level: 2,
        };
        let mut cache = SlopeMeshes::default();
        let mut ground = GroundBuild {
            cache: &mut cache,
            meshes: &mut meshes,
        };
        let root = spawn_tile(
            &mut world.commands(),
            &plain,
            &HashMap::new(),
            &catalog,
            &t,
            &mut ground,
        );
        world.flush();
        let tf = world.get::<Transform>(root).unwrap();
        assert_eq!(tf.translation.y, 8.0);
        assert_eq!(world.get::<RisePart>(root).unwrap().rest, *tf);
        let parts =
            |world: &World, root: Entity| world.get::<Children>(root).map_or(0, |c| c.len());
        // A raised tile stands on its cliff column, an unknown one too (prism and column).
        assert_eq!(parts(&world, root), 2, "the plain prism and the column");
        let unknown = PlayTile {
            tile: "no_such_tile".into(),
            ..t
        };
        let root = spawn_tile(
            &mut world.commands(),
            &plain,
            &HashMap::new(),
            &catalog,
            &unknown,
            &mut ground,
        );
        world.flush();
        assert_eq!(parts(&world, root), 2, "the block prism and the column");
    }

    /// The placed massif's root and its children, spawned with no kit (its pack not loaded yet).
    fn spawn_massif(level: u8) -> (World, PlainAssets, Handle<Mesh>, Entity) {
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut mats = Assets::<StandardMaterial>::default();
        let plain = PlainAssets::new(&mut meshes, &mut mats);
        let catalog = TileCatalog::builtin().unwrap();
        let t = PlayTile {
            cell: Axial::new(2, 0),
            tile: "massif_granite".into(),
            rotation: 0,
            level,
        };
        let mut cache = SlopeMeshes::default();
        let mut ground = GroundBuild {
            cache: &mut cache,
            meshes: &mut meshes,
        };
        let root = spawn_tile(
            &mut world.commands(),
            &plain,
            &HashMap::new(),
            &catalog,
            &t,
            &mut ground,
        );
        let column = cache.column(level.max(1), &mut meshes);
        world.flush();
        (world, plain, column, root)
    }

    /// The XZ centres (rounded to cm) of `root`'s children drawing `mesh`.
    fn centres_of(world: &World, root: Entity, mesh: &Handle<Mesh>) -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = world
            .get::<Children>(root)
            .unwrap()
            .iter()
            .filter(|&c| world.get::<Mesh3d>(c).is_some_and(|m| m.0 == *mesh))
            .map(|c| {
                let t = world.get::<Transform>(c).unwrap().translation;
                ((t.x * 100.0).round() as i32, (t.z * 100.0).round() as i32)
            })
            .collect();
        out.sort();
        out
    }

    /// The member offsets of a footprint from its anchor, in cm.
    fn member_offsets() -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = hex_core::footprint::members(Axial::ORIGIN)
            .iter()
            .map(|m| {
                let [x, z] = m.to_world(HEX_RADIUS);
                ((x * 100.0).round() as i32, (z * 100.0).round() as i32)
            })
            .collect();
        out.sort();
        out
    }

    /// Until its pack streams in, a massif's root draws a meadow prism on each of its seven cells
    /// and nothing else.
    #[test]
    fn an_unloaded_massif_draws_seven_prisms() {
        let (world, plain, _, root) = spawn_massif(0);
        assert_eq!(centres_of(&world, root, &plain.prism), member_offsets());
        assert_eq!(world.get::<Children>(root).unwrap().len(), 7);
    }

    /// A raised massif stands on a cliff column under each of its seven cells.
    #[test]
    fn raised_massif_columns_reach_the_floor() {
        let (world, _, column, root) = spawn_massif(2);
        assert_eq!(centres_of(&world, root, &column), member_offsets());
        let (world, _, column, root) = spawn_massif(0);
        assert!(centres_of(&world, root, &column).is_empty());
    }

    /// The placeholder meshes and materials (6 meshes, 16 materials) are all allocated up front:
    /// spawning every flat single tile or an unloaded massif adds none, so no later asset id
    /// shifts.
    #[test]
    fn spawning_tiles_allocates_no_placeholder_assets() {
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut mats = Assets::<StandardMaterial>::default();
        let plain = PlainAssets::new(&mut meshes, &mut mats);
        assert_eq!((meshes.len(), mats.len()), (6, 18));
        let catalog = TileCatalog::builtin().unwrap();
        let mut cache = SlopeMeshes::default();
        let mut spawn = |tile: &str, q: i32, meshes: &mut Assets<Mesh>| {
            let t = PlayTile {
                cell: Axial::new(q, 0),
                tile: tile.into(),
                rotation: 0,
                level: 0,
            };
            let mut ground = GroundBuild {
                cache: &mut cache,
                meshes,
            };
            spawn_tile(
                &mut world.commands(),
                &plain,
                &HashMap::new(),
                &catalog,
                &t,
                &mut ground,
            );
        };
        for (i, d) in catalog.tiles().iter().filter(|d| !d.is_mega()).enumerate() {
            if !d.is_sloped() {
                spawn(&d.id, i as i32 * 3, &mut meshes);
            }
        }
        assert_eq!((meshes.len(), mats.len()), (6, 18), "flat single tiles");
        spawn("massif_granite", 200, &mut meshes);
        assert_eq!((meshes.len(), mats.len()), (6, 18), "an unloaded massif");
    }

    /// The play view's pair pieces beside a massif's ring cell read the massif's outer socket,
    /// exactly as `World::facing` says, and placing the massif re-evaluates the cells around its
    /// ring, not just its anchor's neighbours (its own ring cells).
    #[test]
    fn a_pair_piece_beside_a_massif_member_pairs_as_world_facing_says() {
        use hex_core::{Orientation, socket::PairCorners};
        let base = TileCatalog::builtin().unwrap();
        let mut file = base.sockets().file().clone();
        file.pair_edge_pieces.push(hex_core::PairEdgePiece {
            own: SocketKind::Forest,
            neighbour: SocketKind::Grass,
            piece: "forest_grass_edge".into(),
            per_base_edge: false,
            corners: PairCorners::Straight,
            pavement: false,
        });
        let c = TileCatalog::new(
            hex_core::SocketTable::new(file).unwrap(),
            base.tiles().to_vec(),
        )
        .unwrap();
        let anchor = Axial::new(2, 0);
        let forest = anchor.neighbor(0).neighbor(1);
        let mut w = hex_core::World::new(1);
        w.place(&c, anchor, "massif_granite", Orientation::new(2, 0))
            .unwrap();
        w.place(&c, forest, "forest", Orientation::new(1, 0))
            .unwrap();
        let view_of = |w: &hex_core::World, massif: bool| {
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
        };
        let before = view_of(&w, false);
        let after = view_of(&w, true);
        let mut pairs = PairPieces::default();
        let cells: Vec<Axial> = before.tiles.iter().map(|t| t.cell).collect();
        pairs.update(&c, cells, |cell| occupant_def(&before, &c, cell));
        assert!(pairs.get(forest).unwrap().iter().all(Option::is_none));
        let changed = with_rings(BTreeSet::from([anchor]), |cell| after.is_footprint(cell));
        let redraw = pairs.update(&c, changed, |cell| occupant_def(&after, &c, cell));
        assert!(redraw.contains(&forest), "{redraw:?}");
        let got = pairs.get(forest).unwrap();
        let mut beside = 0;
        for e in 0..6u8 {
            let world = (e + 1) % 6;
            let want = w
                .facing(&c, forest.neighbor(world), hex_core::opposite_edge(world))
                .and_then(|f| {
                    c.sockets()
                        .pair_edge_piece(SocketKind::Forest, f.socket.kind, e, false, false)
                });
            assert_eq!(got[e as usize], want, "local edge {e}");
            beside += usize::from(want.is_some());
        }
        assert_eq!(beside, 2);
    }

    #[test]
    fn every_mvp_tile_resolves_and_biomes_index() {
        let c = PlayCatalog::default();
        assert_eq!(c.0.tiles().len(), 65);
        let biomes: std::collections::BTreeSet<_> =
            c.0.tiles().iter().map(|t| biome_index(t.biome)).collect();
        assert_eq!(biomes.len(), 7);
    }

    /// `MEGA_PEAKS` lists every footprint tile, each its piece's LOD0 top (its GLB) within 5 cm,
    /// and `MAX_MEGA_PEAK` is the highest.
    #[test]
    fn mega_peaks_are_the_lod0_tops() {
        let builtin = TileCatalog::builtin().unwrap();
        let mega: Vec<&str> = builtin
            .tiles()
            .iter()
            .filter(|t| t.is_mega())
            .map(|t| t.id.as_str())
            .collect();
        assert_eq!(MEGA_PEAKS.iter().map(|(t, _)| *t).collect::<Vec<_>>(), mega);
        for (id, h) in MEGA_PEAKS {
            let tris = crate::walk::tests::mesh_tris(id, "lod0").expect("footprint LOD0");
            let top = tris
                .iter()
                .flat_map(|(t, _)| t.iter().map(|p| p[1]))
                .fold(f32::MIN, f32::max);
            assert!(
                (top - h).abs() < 0.05,
                "{id}: LOD0 top {top}, MEGA_PEAKS {h}"
            );
        }
        let max = MEGA_PEAKS.iter().map(|(_, h)| *h).fold(0.0, f32::max);
        assert_eq!(MAX_MEGA_PEAK, max);
        assert_eq!(mega_peak("meadow"), 0.0);
    }

    /// `LANDFORM_TOPS` lists the scatter landforms, each its piece's LOD0 top (its GLB) within
    /// 5 cm, and each stays more than 3 m under the boids' sky band (spec 2026-11-13 D11, D12).
    #[test]
    fn landform_tops_are_the_lod0_tops_under_the_sky_band() {
        assert_eq!(
            LANDFORM_TOPS.iter().map(|(t, _)| *t).collect::<Vec<_>>(),
            scatter::LANDFORMS
        );
        for (id, h) in LANDFORM_TOPS {
            let tris = crate::walk::tests::mesh_tris(id, "lod0").expect("landform LOD0");
            let top = tris
                .iter()
                .flat_map(|(t, _)| t.iter().map(|p| p[1]))
                .fold(f32::MIN, f32::max);
            assert!(
                (top - h).abs() < 0.05,
                "{id}: LOD0 top {top}, LANDFORM_TOPS {h}"
            );
            assert!(*h < crate::boids::plan::SKY_LOW - 3.0, "{id}: top {h}");
        }
        assert_eq!(landform_top("meadow"), 0.0);
        assert_eq!(landform_top("massif_granite"), 0.0);
    }

    /// The builtin catalog with `meadow` turned into a footprint: a land tile, so a field beside
    /// its ring is fenced and a lookup that misses ring cells is seen. (No rail fixture: the
    /// catalog refuses a footprint whose centre edges carry a lane or whose tile carries networks,
    /// so a ring cell reads as no rail either way.)
    pub(crate) fn footprint_fixtures() -> TileCatalog {
        let builtin = TileCatalog::builtin().unwrap();
        let massif = builtin.get("massif_granite").unwrap();
        let mut meadow = builtin.get("meadow").unwrap().clone();
        meadow.footprint = massif.footprint.clone();
        meadow.look_period = massif.look_period;
        let mut tiles: Vec<TileDef> = builtin
            .tiles()
            .iter()
            .filter(|d| d.id != "meadow")
            .cloned()
            .collect();
        tiles.push(meadow);
        TileCatalog::new(builtin.sockets().clone(), tiles).unwrap()
    }

    fn drawn(tiles: &[(i32, i32, &str, u8)]) -> HashMap<Axial, (PlayTile, Entity)> {
        tiles
            .iter()
            .map(|&(q, r, id, rotation)| {
                let cell = Axial::new(q, r);
                let t = PlayTile {
                    cell,
                    tile: id.into(),
                    rotation,
                    level: 0,
                };
                (cell, (t, Entity::PLACEHOLDER))
            })
            .collect()
    }

    /// A drawn farm beside a land footprint's ring cell fences that edge (`covering`): its only
    /// land neighbour is the footprint meadow's ring cell (2, 0).
    #[test]
    fn pair_fences_read_a_ring_cell_as_its_footprint() {
        let c = footprint_fixtures();
        let tiles = drawn(&[(3, 0, "meadow", 0), (1, 0, "farm", 0)]);
        let (_, fences) = stops_and_fences(&tiles, &c, Axial::new(1, 0), false, Some(1));
        assert!(!fences.is_empty(), "no boundary toward the ring cell");
        assert!(
            fences.iter().all(|f| f.cells.contains(&Axial::new(2, 0))),
            "{fences:#?}"
        );
    }

    /// `covering` answers a ring cell with the anchor's base edges. That is the socket the ring
    /// shows outward only while every builtin footprint's outer sockets equal its base edges in
    /// that direction; a footprint with mixed outer sockets needs a ring-aware lookup.
    #[test]
    fn footprint_outer_sockets_equal_the_base_edges_covering_reads() {
        let c = TileCatalog::builtin().unwrap();
        let megas: Vec<&TileDef> = c.tiles().iter().filter(|d| d.is_mega()).collect();
        assert!(!megas.is_empty());
        for def in megas {
            for rotation in 0..6u8 {
                let mut outer = 0;
                for ring in 0..6u8 {
                    for w in 0..6u8 {
                        let Some(s) = def.socket_toward(rotation, Some(ring), w) else {
                            continue;
                        };
                        outer += 1;
                        assert_eq!(
                            s,
                            def.edge(w, rotation),
                            "{} r{rotation} ring {ring} edge {w}",
                            def.id
                        );
                    }
                }
                assert_eq!(outer, 18, "{} r{rotation}", def.id);
            }
        }
    }

    /// A kit with the three fall faces, one LOD0 part each.
    fn face_kit() -> HashMap<String, Vec<KitPart>> {
        (1..=3)
            .map(|d| {
                let piece = fall_face_piece(d);
                let part = KitPart {
                    lod: 0,
                    mesh: Handle::default(),
                    material: Handle::default(),
                    slot: format!("{piece}_rock"),
                    rotor: None,
                };
                (piece.to_owned(), vec![part])
            })
            .collect()
    }

    /// A river straight on (0, 0) at `level`, turned 3 steps (its lanes on world edges 3 and 0),
    /// and one at level 0 on its edge-0 neighbour: a fall of `level` over world edge 0.
    fn fall_pair(level: u8) -> (PlayTile, PlayTile) {
        let upper = PlayTile {
            cell: Axial::new(0, 0),
            tile: "river_straight".into(),
            rotation: 3,
            level,
        };
        let lower = PlayTile {
            cell: upper.cell.neighbor(0),
            rotation: 0,
            level: 0,
            ..upper.clone()
        };
        (upper, lower)
    }

    /// The fall faces drawn for `tiles` (each with its root) with the world's falls: (upper cell,
    /// world edge, the face's parent, its transform, the part's entity) per drawn part.
    fn draw_faces(
        world: &mut World,
        faces: &mut FallFaces,
        tiles: &[(PlayTile, Entity)],
    ) -> Vec<(Axial, u8, Entity, Transform, Entity)> {
        let catalog = TileCatalog::builtin().unwrap();
        let placed: Vec<PlayTile> = tiles.iter().map(|(t, _)| t.clone()).collect();
        let falls = water::tiles::waterfalls(&placed, &catalog);
        let drawn: HashMap<Axial, (PlayTile, Entity)> = tiles
            .iter()
            .map(|(t, e)| (t.cell, (t.clone(), *e)))
            .collect();
        respawn_fall_faces(
            &mut world.commands(),
            faces,
            &drawn,
            &face_kit(),
            &falls,
            (&BTreeSet::new(), &BTreeSet::new()),
        );
        world.flush();
        let mut out = vec![];
        for (&(cell, edge), (_, es)) in &faces.0 {
            for &e in es {
                let parent = world.get::<ChildOf>(e).unwrap().parent();
                out.push((cell, edge, parent, *world.get::<Transform>(e).unwrap(), e));
            }
        }
        out
    }

    /// A waterfall draws `waterfall_l<drop>` under the upper tile's root, turned from edge 0 to
    /// the root-local edge of the fall (world edge 0 on a tile turned 3 steps: local edge 3). An
    /// unchanged world keeps it; a new drop draws the taller face.
    #[test]
    fn a_fall_spawns_its_face_under_the_upper_root() {
        assert_eq!(
            (1..=3).map(fall_face_piece).collect::<Vec<_>>(),
            ["waterfall_l1", "waterfall_l2", "waterfall_l3"]
        );
        let mut world = World::new();
        let (upper, lower) = fall_pair(1);
        let (ru, rl) = (world.spawn_empty().id(), world.spawn_empty().id());
        let mut faces = FallFaces::default();
        let tiles = [(upper.clone(), ru), (lower.clone(), rl)];
        let got = draw_faces(&mut world, &mut faces, &tiles);
        assert_eq!(got.len(), 1, "one face per fall");
        let (cell, edge, parent, t, e) = got[0];
        assert_eq!((cell, edge, parent), (upper.cell, 0, ru));
        assert_eq!(t, Transform::from_rotation(piece_rotation(3)));
        assert_eq!(t, fall_face_local(3, 0));
        assert_eq!(faces.0[&(cell, edge)].0.drop, 1);
        let again = draw_faces(&mut world, &mut faces, &tiles);
        assert_eq!(again[0].4, e, "an unchanged fall keeps its face");
        let (upper2, _) = fall_pair(2);
        let ru2 = world.spawn_empty().id();
        let got = draw_faces(&mut world, &mut faces, &[(upper2, ru2), (lower, rl)]);
        assert_eq!(got.len(), 1);
        assert_eq!(
            got[0].2, ru2,
            "a raised upper tile's new root carries the face"
        );
        assert_eq!(faces.0[&(cell, edge)].0.drop, 2);
        assert_eq!(
            world.get::<ChildOf>(e).map(ChildOf::parent),
            Some(ru),
            "the old face sinks with the replaced root"
        );
    }

    /// Bulldozing the lower tile takes the face down at once; bulldozing the upper one leaves the
    /// face under its root, which sinks with it and takes it down. With no falls (`NoFalls`) none is drawn.
    #[test]
    fn bulldozing_either_tile_removes_the_face() {
        let mut world = World::new();
        let (upper, lower) = fall_pair(1);
        let (ru, rl) = (world.spawn_empty().id(), world.spawn_empty().id());
        let mut faces = FallFaces::default();
        let both = [(upper.clone(), ru), (lower.clone(), rl)];
        let e = draw_faces(&mut world, &mut faces, &both)[0].4;
        assert!(draw_faces(&mut world, &mut faces, &both[..1]).is_empty());
        assert!(world.get_entity(e).is_err(), "the lower tile bulldozed");
        assert!(faces.0.is_empty());
        let e = draw_faces(&mut world, &mut faces, &both)[0].4;
        assert!(draw_faces(&mut world, &mut faces, &both[1..]).is_empty());
        assert!(faces.0.is_empty());
        assert_eq!(
            world.get::<ChildOf>(e).map(ChildOf::parent),
            Some(ru),
            "the face sinks with the upper tile's root"
        );
        world.despawn(ru);
        assert!(world.get_entity(e).is_err(), "the upper tile bulldozed");
    }
}
