//! Kit asset gate (PRD §11.2 step 7, R7). Every manifest piece is loaded through the `kit://`
//! meshopt rewrite and bevy_gltf, and through the `gltf` crate for exact geometry checks.
//! Runs in `make test` (CI) and `make kit-check`. Fixture manifest: tests/fixtures/kit.
//! Reads committed files only: CI has no Blender or KTX tools.
use ::bevy::{
    asset::{AssetPlugin, AssetServer, Assets, Handle, LoadState},
    gltf::{Gltf, GltfNode, GltfPlugin},
    mesh::MeshPlugin,
    prelude::*,
    world_serialization::WorldSerializationPlugin,
};
use hex_assets::*;
use hex_play::play::{PlayTile, fall_face_local, fall_face_piece, tile_rest};
use hex_play::water::tiles::{
    Coastline, LEDGE_STEP, Mouth, NOSE_OVER, SHELF_PATH, WATER_Y, coast_height, fall_tiers, layout,
    river_height, sheet_mesh,
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The §9.4 hook gate (`tests/hooks/mod.rs`), so `make kit-check` covers it.
mod hooks;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

struct Kit {
    /// Directory served as `kit://` (holds manifest.json).
    root: PathBuf,
    manifest: KitManifest,
    /// Real kit pieces need owner-approved references in provenance (R2, S5). The fixture has none.
    requires_refs: bool,
}

fn kits() -> Vec<Kit> {
    [
        (repo().join("crates/hex-render/tests/fixtures/kit"), false),
        (repo().join("assets/kit"), true),
    ]
    .into_iter()
    .map(|(root, requires_refs)| {
        let json = std::fs::read_to_string(root.join("manifest.json")).unwrap();
        let manifest = parse_manifest(&json).unwrap_or_else(|e| panic!("{}: {e}", root.display()));
        Kit {
            root,
            manifest,
            requires_refs,
        }
    })
    .collect()
}

fn fail(errors: Vec<String>) {
    assert!(errors.is_empty(), "kit gate:\n  {}", errors.join("\n  "));
}

/// The decoded (plain) glTF: document + buffers, via hex-assets' meshopt rewrite.
fn plain(
    kit: &Kit,
    p: &PieceEntry,
) -> Result<(gltf::Document, Vec<gltf::buffer::Data>, u64), String> {
    let path = kit.root.join(&p.glb);
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let out = rewrite_glb(&bytes).map_err(|e| format!("{}: {e}", p.id))?;
    let (doc, buffers, _) = gltf::import_slice(&out).map_err(|e| format!("{}: {e}", p.id))?;
    Ok((doc, buffers, bytes.len() as u64))
}

fn mesh_named<'a>(doc: &'a gltf::Document, name: &str) -> Option<gltf::Mesh<'a>> {
    doc.meshes().find(|m| m.name() == Some(name))
}

fn tris(m: &gltf::Mesh) -> usize {
    m.primitives()
        .map(|p| p.indices().map_or(0, |i| i.count()) / 3)
        .sum()
}

fn positions(m: &gltf::Mesh, buffers: &[gltf::buffer::Data]) -> Vec<([f32; 3], [f32; 3])> {
    let mut out = vec![];
    for prim in m.primitives() {
        let r = prim.reader(|b| Some(&buffers[b.index()]));
        let pos: Vec<[f32; 3]> = r.read_positions().map(|i| i.collect()).unwrap_or_default();
        let nrm: Vec<[f32; 3]> = r.read_normals().map(|i| i.collect()).unwrap_or_default();
        out.extend(pos.into_iter().zip(nrm));
    }
    out
}

/// Runtime frame: edge k's outward normal is at 60°·k in XZ (axial.rs: edge 0 = +x, edge 1 = +z).
fn dist_to_border(x: f32, z: f32) -> f32 {
    let m = (0..6)
        .map(|k| {
            let a = (60.0 * k as f32).to_radians();
            x * a.cos() + z * a.sin()
        })
        .fold(f32::MIN, f32::max);
    APOTHEM - m
}

/// Cap vertices on the hex border at y = 0 as (x, z), with split-normal duplicates removed.
fn border_ring(v: &[([f32; 3], [f32; 3])]) -> Vec<[f32; 2]> {
    border_ring_at(v, 0.0)
}

/// Heights a base's cap border ring may sit at, one per edge-socket bed profile that is flat
/// (docs/kit/water-contract.md §6): Grass and Forest at y = 0 (`meadow_base`), Ocean at the tile
/// base y = -LEVEL_STEP (`ocean_base`, the ocean bed is the column floor).
const BASE_RING_LEVELS: [f32; 2] = [0.0, -hex_core::LEVEL_STEP];

/// The y of a base's cap border ring: its up-facing border vertices must share one height, and
/// that height must be a contract level. No such vertices gives 0 (the ring check then fails).
fn base_ring_level(id: &str, v: &[([f32; 3], [f32; 3])]) -> Result<f32, String> {
    let ys: Vec<f32> = v
        .iter()
        .filter(|(p, n)| dist_to_border(p[0], p[2]).abs() < 1e-3 && n[1] > 0.5)
        .map(|(p, _)| p[1])
        .collect();
    let Some(&y) = ys.first() else {
        return Ok(0.0);
    };
    if ys.iter().any(|q| (q - y).abs() > 1e-3) {
        return Err(format!("{id}: base border ring is not flat"));
    }
    BASE_RING_LEVELS
        .into_iter()
        .find(|l| (l - y).abs() < 1e-3)
        .ok_or_else(|| format!("{id}: base border ring at y = {y} is not a contract level"))
}

/// Cap vertices on the hex border at y = `level` as (x, z), with split-normal duplicates removed.
fn border_ring_at(v: &[([f32; 3], [f32; 3])], level: f32) -> Vec<[f32; 2]> {
    let mut ring: Vec<[f32; 2]> = vec![];
    for (p, n) in v {
        if dist_to_border(p[0], p[2]).abs() < 1e-3
            && (p[1] - level).abs() < 1e-3
            && n[1] > 0.5
            && !ring.iter().any(|q| near(*q, [p[0], p[2]], RING_TOL))
        {
            ring.push([p[0], p[2]]);
        }
    }
    ring
}

/// Ring positions match within 1e-4 m (gates.md, Seam: border ring).
const RING_TOL: f32 = 1e-4;

fn near(a: [f32; 2], b: [f32; 2], tol: f32) -> bool {
    (a[0] - b[0]).abs() <= tol && (a[1] - b[1]).abs() <= tol
}

/// Same point set within `tol`, matched by nearest neighbour (no grid-rounding boundary cases).
fn same_points(a: &[[f32; 2]], b: &[[f32; 2]], tol: f32) -> bool {
    a.len() == b.len()
        && a.iter().all(|p| b.iter().any(|q| near(*p, *q, tol)))
        && b.iter().all(|q| a.iter().any(|p| near(*p, *q, tol)))
}

/// Border-ring errors given each LOD's ring. Every LOD shares LOD0's ring; for a base the ring
/// also has at least 24 vertices and maps onto itself under a 60° rotation.
fn ring_errors(id: &str, rings: &[Vec<[f32; 2]>], base: bool) -> Vec<String> {
    let mut e = vec![];
    let Some(ring) = rings.first() else {
        return e;
    };
    if rings.iter().any(|r| !same_points(r, ring, RING_TOL)) {
        e.push(format!("{id}: border ring differs across LODs"));
    }
    if base {
        if ring.len() < 24 {
            e.push(format!("{id}: border ring has {} vertices", ring.len()));
        }
        let (s, c) = 60f32.to_radians().sin_cos();
        let rot: Vec<[f32; 2]> = ring
            .iter()
            .map(|&[x, z]| [x * c - z * s, x * s + z * c])
            .collect();
        if !same_points(&rot, ring, RING_TOL) {
            e.push(format!(
                "{id}: border ring is not invariant under 60° rotation"
            ));
        }
    }
    e
}

/// Footprint bases (mega tiles, owner A52 2026-10-29): one ground mesh over a centre cell and its six
/// ring cells, kind `hero`, whose cap border is the footprint's 18-edge flower outline at the grass
/// level, so each outer edge meets a level-equal `meadow_base` the way two meadows meet. Kind `hero`
/// runs none of the single-hex ring checks, so `footprint_base_errors` carries all of them.
const FOOTPRINT_BASES: &[&str] = &["massif_granite", "mountain", "volcano"];

/// Runtime corner `i` of the cell centred at `c`, at 30° + 60°·i in XZ (hexgeo `corner`).
fn cell_corner(c: [f32; 2], i: usize) -> [f32; 2] {
    let a = (30.0 + 60.0 * (i % 6) as f32).to_radians();
    [
        c[0] + hex_core::HEX_RADIUS * a.cos(),
        c[1] + hex_core::HEX_RADIUS * a.sin(),
    ]
}

/// Centres of the footprint's members around the origin: the anchor, then `neighbor(0..6)`.
fn footprint_centres() -> [[f32; 2]; 7] {
    std::array::from_fn(|m| match m {
        0 => [0.0, 0.0],
        _ => hex_core::Axial::ORIGIN
            .neighbor(m as u8 - 1)
            .to_world(hex_core::HEX_RADIUS),
    })
}

/// The 18 outer edges as (start, end) in runtime XZ, in outer-index order (the mega-tile geometry
/// pin: outer edge `j` is ring cell `j / 3`'s local edge `(j / 3 + 5 + j % 3) % 6`). A cell's edge `k`
/// runs from its corner `k - 1` to its corner `k`.
fn flower_outline() -> [([f32; 2], [f32; 2]); 18] {
    let centres = footprint_centres();
    std::array::from_fn(|j| {
        let ring = j / 3;
        let edge = (ring + 5 + j % 3) % 6;
        let c = centres[1 + ring];
        (cell_corner(c, edge + 5), cell_corner(c, edge))
    })
}

/// The ring a footprint base must carry: `BORDER_SUBDIV` (16) points per outer edge, 1 m apart, the
/// points a `meadow_base` beside that edge has on it, so the seam has no T-junctions.
fn flower_lattice() -> Vec<[f32; 2]> {
    flower_outline()
        .iter()
        .flat_map(|&(a, b)| {
            (0..16).map(move |s| {
                let t = s as f32 / 16.0;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })
        })
        .collect()
}

/// Distance from `p` to the nearest outline segment.
fn outline_distance(p: [f32; 2]) -> f32 {
    flower_outline()
        .iter()
        .map(|&(a, b)| {
            let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
            let t =
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
            ((p[0] - a[0] - t * dx).powi(2) + (p[1] - a[1] - t * dz).powi(2)).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

/// Signed distance inside the footprint (positive inside): the most inside of its seven cells.
fn footprint_inside(p: [f32; 2]) -> f32 {
    footprint_centres()
        .iter()
        .map(|c| dist_to_border(p[0] - c[0], p[1] - c[1]))
        .fold(f32::MIN, f32::max)
}

/// A footprint base's seam errors from each LOD's vertices: every vertex inside the footprint; the
/// up-facing vertices on the outline (the cap ring) exactly `flower_lattice` within 1 mm, at `level`
/// (meadow_base's measured ring height), with +Y normals, the same in every LOD and invariant under
/// a 60° turn about the centre; and the skirt bottom at -LEVEL_STEP.
fn footprint_base_errors(id: &str, lods: &[Vec<([f32; 3], [f32; 3])>], level: f32) -> Vec<String> {
    let mut e = vec![];
    let lattice = flower_lattice();
    let mut rings = vec![];
    for (i, v) in lods.iter().enumerate() {
        if let Some((p, _)) = v
            .iter()
            .find(|(p, _)| footprint_inside([p[0], p[2]]) < -1e-3)
        {
            e.push(format!(
                "{id}: LOD{i} vertex {p:?} lies outside the footprint"
            ));
        }
        let mut ring: Vec<[f32; 2]> = vec![];
        for (p, n) in v {
            let q = [p[0], p[2]];
            if outline_distance(q) >= 1e-3 || n[1] <= 0.5 {
                continue;
            }
            if (p[1] - level).abs() > 1e-3 {
                e.push(format!(
                    "{id}: LOD{i} cap border vertex {p:?} is not at meadow_base's ring level {level}"
                ));
            }
            if n[1] < 0.999 {
                e.push(format!(
                    "{id}: LOD{i} cap border normal {n:?} at {p:?} is not +Y (seam shading)"
                ));
            }
            if !ring.iter().any(|r| near(*r, q, RING_TOL)) {
                ring.push(q);
            }
        }
        if !same_points(&ring, &lattice, 1e-3) {
            let missing = lattice
                .iter()
                .filter(|l| !ring.iter().any(|r| near(*r, **l, 1e-3)))
                .count();
            e.push(format!(
                "{id}: LOD{i} cap border has {} vertices, not the outline's {} lattice points ({missing} missing)",
                ring.len(),
                lattice.len()
            ));
        }
        let bottom = v.iter().map(|(p, _)| p[1]).fold(f32::MAX, f32::min);
        if (bottom + hex_core::LEVEL_STEP).abs() > 0.005 {
            e.push(format!(
                "{id}: LOD{i} skirt bottom {bottom} != -{}",
                hex_core::LEVEL_STEP
            ));
        }
        rings.push(ring);
    }
    e.extend(ring_errors(id, &rings, true));
    e
}

/// Lane-socket errors: a socket's world position must sit on the lane contract for its extras.
fn socket_errors(id: &str, name: &str, extras: &serde_json::Value, got: [f32; 3]) -> Vec<String> {
    let (Some(edge), Some(offset)) = (extras["edge"].as_u64(), extras["offset"].as_f64()) else {
        return vec![format!("{id}: {name} extras lack edge/offset: {extras}")];
    };
    let a = (60.0 * edge as f32).to_radians();
    // hexgeo.lane_frame: Blender tangent t = (-n_y, n_x) = (sin a, cos a), which is runtime
    // (sin a, -cos a) in XZ for the runtime edge normal (cos a, sin a).
    let want = [
        APOTHEM * a.cos() + a.sin() * offset as f32,
        0.0,
        APOTHEM * a.sin() - a.cos() * offset as f32,
    ];
    if (0..3).any(|i| (got[i] - want[i]).abs() > if i == 1 { 0.002 } else { 0.001 }) {
        return vec![format!("{id}: {name} at {got:?}, lane contract {want:?}")];
    }
    vec![]
}

/// One vertex of a tree LOD for the wind gate: runtime position, TEXCOORD_1 (None for a primitive
/// without it), and whether its slot is an alpha-cutoff leaf-card (fringe) slot.
type WindVert = ([f32; 3], Option<[f32; 2]>, bool);

fn wind_verts(p: &PieceEntry, m: &gltf::Mesh, buffers: &[gltf::buffer::Data]) -> Vec<WindVert> {
    let mut out = vec![];
    for prim in m.primitives() {
        let fringe = prim
            .material()
            .name()
            .and_then(|n| p.slots.get(n))
            .is_some_and(|s| s.alpha_cutoff.is_some());
        let r = prim.reader(|b| Some(&buffers[b.index()]));
        let pos: Vec<[f32; 3]> = r.read_positions().map(|i| i.collect()).unwrap_or_default();
        match r.read_tex_coords(1) {
            Some(uv) => out.extend(
                pos.into_iter()
                    .zip(uv.into_f32())
                    .map(|(p, w)| (p, Some(w), fringe)),
            ),
            None => out.extend(pos.into_iter().map(|p| (p, None, fringe))),
        }
    }
    out
}

/// One primitive of a LOD for the foliage wind gate: its slot name, the slot's `wind` amplitude
/// (None for a still slot) and its TEXCOORD_1 (None when the primitive has none).
type WindPrim = (String, Option<f32>, Option<Vec<[f32; 2]>>);

fn wind_prims(p: &PieceEntry, m: &gltf::Mesh, buffers: &[gltf::buffer::Data]) -> Vec<WindPrim> {
    m.primitives()
        .map(|prim| {
            let r = prim.reader(|b| Some(&buffers[b.index()]));
            let name = prim.material().name().unwrap_or_default().to_string();
            let amp = p.slots.get(&name).and_then(|s| s.wind);
            (
                name,
                amp,
                r.read_tex_coords(1).map(|uv| uv.into_f32().collect()),
            )
        })
        .collect()
}

/// Max wind amplitude (m per unit push) a slot may declare: past it the shader's bend reads as a
/// gale on the strongest gusts (push about 0.8).
const WIND_AMP_MAX: f32 = 1.0;

/// Foliage wind contract (`Slot::wind`, `foliage_wind.wesl`): a wind slot's amplitude is in
/// (0, WIND_AMP_MAX] and the same on every wind slot of the piece (its parts move together); every
/// primitive of a wind slot, in every LOD, carries TEXCOORD_1 with U and V in [0, 1], so
/// `kit-compress` and the LODs kept it; and LOD0's wind slots sway somewhere (U > 0).
fn wind_slot_errors(id: &str, lod: usize, prims: &[WindPrim]) -> Vec<String> {
    let mut e = vec![];
    let amps: Vec<f32> = prims.iter().filter_map(|(_, a, _)| *a).collect();
    if let Some(a) = amps.iter().find(|a| !(**a > 0.0 && **a <= WIND_AMP_MAX)) {
        e.push(format!(
            "{id}: wind amplitude {a} outside (0, {WIND_AMP_MAX}]"
        ));
    }
    if amps.windows(2).any(|w| w[0] != w[1]) {
        e.push(format!("{id}: wind slots differ in amplitude {amps:?}"));
    }
    let mut max_u = 0.0f32;
    for (slot, amp, uv) in prims {
        if amp.is_none() {
            continue;
        }
        let Some(uv) = uv else {
            e.push(format!(
                "{id}: {id}_lod{lod} wind slot {slot} has no TEXCOORD_1 (wind)"
            ));
            continue;
        };
        if uv
            .iter()
            .any(|w| w.iter().any(|x| !(0.0..=1.0).contains(x)))
        {
            e.push(format!("{id}: {id}_lod{lod} {slot} wind UV outside [0, 1]"));
        }
        max_u = uv.iter().fold(max_u, |m, w| m.max(w[0]));
    }
    if lod == 0 && !amps.is_empty() && max_u <= 0.0 {
        e.push(format!(
            "{id}: {id}_lod0 wind slots never sway (U = 0 everywhere)"
        ));
    }
    e
}

/// One primitive of a car LOD for the paint-mask gate: its material name and COLOR_0 (None when
/// the primitive has none).
type PaintPrim = (String, Option<Vec<[f32; 4]>>);

fn paint_prims(m: &gltf::Mesh, buffers: &[gltf::buffer::Data]) -> Vec<PaintPrim> {
    m.primitives()
        .map(|prim| {
            let r = prim.reader(|b| Some(&buffers[b.index()]));
            let name = prim.material().name().unwrap_or_default().to_string();
            (name, r.read_colors(0).map(|c| c.into_rgba_f32().collect()))
        })
        .collect()
}

/// Pieces painted at runtime through `CarMaterial` (PRD §6): the cars and the train's rolling stock
/// (`kit/_car.py`, `kit/_train.py`), each checked against the paint-mask contract below.
fn runtime_painted(id: &str) -> bool {
    id.starts_with("car_") || id.starts_with("train_")
}

/// Car runtime-recolour contract (PRD §6, `kit/_car.py`): COLOR_0 on every primitive of every LOD,
/// rgb in [0, 1] (the unpainted surface colour), A a binary paint mask (0 or 1). The `<id>_body`
/// slot carries paint, and the `<id>_glass` and `<id>_tyre` slots are never painted.
fn paint_mask_errors(id: &str, lod: &str, prims: &[PaintPrim]) -> Vec<String> {
    let mut e = vec![];
    for (slot, colors) in prims {
        let Some(c) = colors else {
            e.push(format!("{id}: {lod} {slot} has no COLOR_0 (paint mask)"));
            continue;
        };
        if c.iter().any(|v| v.iter().any(|x| !(0.0..=1.0).contains(x))) {
            e.push(format!("{id}: {lod} {slot} COLOR_0 outside [0, 1]"));
        }
        if c.iter().any(|v| v[3] > 1e-3 && v[3] < 1.0 - 1e-3) {
            e.push(format!("{id}: {lod} {slot} paint mask is not binary"));
        }
        let painted = c.iter().filter(|v| v[3] > 0.5).count();
        if slot.ends_with("_body") && painted == 0 {
            e.push(format!("{id}: {lod} {slot} has no painted vertex"));
        }
        if (slot.ends_with("_glass") || slot.ends_with("_tyre")) && painted > 0 {
            e.push(format!("{id}: {lod} {slot} has {painted} painted vertices"));
        }
    }
    e
}

/// Runtime height (the pivot is the trunk base at y = 0) below which wind U must stay near 0.
const WIND_BASE_Y: f32 = 0.5;
/// Max U in that band: the oak measures 0.04 (LOD0/1) and 0.015 (LOD2).
const WIND_BASE_MAX_U: f32 = 0.1;
/// Min median U on the alpha-cutoff fringe cards: the oak measures 0.91-0.92.
const WIND_FRINGE_MIN_MEDIAN_U: f32 = 0.5;

/// Tree wind contract (`project.md`, "Tree wind data"): TEXCOORD_1 on every primitive of every
/// LOD, both channels in [0, 1] (U = sway weight, V = phase), U = 0 on the lowest vertices, U near 0
/// on everything below WIND_BASE_Y (trunk base and roots barely move), and the leaf-card fringe
/// swaying strongly (median U at least WIND_FRINGE_MIN_MEDIAN_U).
fn wind_errors(id: &str, lod: &str, v: &[WindVert]) -> Vec<String> {
    if v.iter().any(|(_, w, _)| w.is_none()) {
        return vec![format!(
            "{id}: {lod} has a primitive without TEXCOORD_1 (wind)"
        )];
    }
    let mut e = vec![];
    let w: Vec<([f32; 3], [f32; 2], bool)> =
        v.iter().map(|(p, w, f)| (*p, w.unwrap(), *f)).collect();
    if let Some((_, bad, _)) = w
        .iter()
        .find(|(_, uv, _)| !uv.iter().all(|c| (0.0..=1.0).contains(c)))
    {
        e.push(format!("{id}: {lod} wind {bad:?} outside [0, 1]"));
    }
    let min_y = w.iter().map(|(p, _, _)| p[1]).fold(f32::INFINITY, f32::min);
    if let Some((_, uv, _)) = w
        .iter()
        .filter(|(p, _, _)| p[1] < min_y + 0.01)
        .find(|(_, uv, _)| uv[0] > 1e-3)
    {
        e.push(format!(
            "{id}: {lod} lowest trunk vertex has wind U {} (want 0)",
            uv[0]
        ));
    }
    if let Some((p, uv, _)) = w
        .iter()
        .filter(|(p, _, _)| p[1] < WIND_BASE_Y)
        .find(|(_, uv, _)| uv[0] > WIND_BASE_MAX_U)
    {
        e.push(format!(
            "{id}: {lod} wind U {} at {p:?}, below y {WIND_BASE_Y} m (trunk base, want <= {WIND_BASE_MAX_U})",
            uv[0]
        ));
    }
    let fringe: Vec<f32> = w
        .iter()
        .filter(|(_, _, f)| *f)
        .map(|(_, uv, _)| uv[0])
        .collect();
    let m = median(&fringe);
    if fringe.is_empty() || m < WIND_FRINGE_MIN_MEDIAN_U {
        e.push(format!(
            "{id}: {lod} leaf-card fringe median wind U {m} < {WIND_FRINGE_MIN_MEDIAN_U} ({} fringe vertices)",
            fringe.len()
        ));
    }
    e
}

/// Minimum median texel density per textured material (D2: trees and props ≥ 256 px/m).
const TEXEL_MIN_PX_PER_M: f32 = 256.0;

/// The granite boulders and outcrop (B1, owner A25 2026-10-27: "a unique bake per piece at about
/// 128 px/m"): 2.2 to 8 m across, so 256 px/m would need a 2048² albedo, far over the `piece` KTX2
/// class. Their floor sits a little under the ruling's 128 for the outcrop's packing (about 110).
const BOULDER_TEXEL_MIN_PX_PER_M: f32 = 100.0;
const BOULDER_PIECES: &[&str] = &[
    "boulder_granite",
    "boulder_granite_b",
    "boulder_granite_c",
    "boulder_granite_d",
    "outcrop_granite",
    "outcrop_granite_b",
];

/// The massif's unique rock and scree (owner A54 Q1 O1, 2026-10-29: a unique bake with this scoped
/// floor; docs/checkpoints/massif_granite/integration.md): about 3,800 m² of slab granite and 420 m²
/// of scree on one 2048² atlas measure 20.4 px/m; 256 px/m would need about 25,000² px.
const MASSIF_TEXEL_MIN_PX_PER_M: f32 = 20.0;

/// The mountain's unique rock and scree (P6, scoped as A54 pending the owner's ruling): about
/// 5,300 m² of 61 m granite and 340 m² of scree on one 2048² atlas measure a 17.8 px/m median at
/// LOD0 (17.2 at LOD1), the floor that rounded down to a multiple of 5 px/m
/// (docs/checkpoints/mountain/integration.md).
const MOUNTAIN_TEXEL_MIN_PX_PER_M: f32 = 15.0;

/// The volcano's unique rock and ash (P6, scoped as A54): about 4,300 m² of cone and crater and
/// 240 m² of ash on one 2048² atlas measure a 20.1 px/m median at LOD0, the massif's floor
/// (docs/checkpoints/volcano/integration.md).
const VOLCANO_TEXEL_MIN_PX_PER_M: f32 = 20.0;

/// The single-tile landforms' unique rock and scree (spec 2026-11-13 D8, scoped as A54): each piece's
/// measured LOD0 density on its 1024² atlas rounded down to a multiple of 5 px/m, never under the
/// massif's 20. hill_meadow's slabs measure 54.7 px/m, peak_granite's 18 m of granite 24.5 px/m,
/// crater's ledges 48.1 px/m, crater_pool's 42.3 px/m (its floor 2.7 m down, the same atlas over
/// more rock and the basin's scree).
const LANDFORM_TEXEL_MIN_PX_PER_M: &[(&str, f32)] = &[
    ("hill_meadow", 50.0),
    ("peak_granite", 20.0),
    ("crater", 45.0),
    ("crater_pool", 40.0),
];

/// The waterfall fall faces' unique granite (rivers-at-levels Task 18, scoped as A54 pending the
/// owner's ruling): a 14 m face 4, 8 or 12 m tall on one 1024² atlas at the piece's KTX budget.
/// Each floor is the piece's measured LOD0 median (106.1, 71.3 and 59.9 px/m), rounded down to a
/// multiple of 5 px/m.
const WATERFALL_TEXEL_MIN_PX_PER_M: &[(&str, f32)] = &[
    ("waterfall_l1", 100.0),
    ("waterfall_l2", 70.0),
    ("waterfall_l3", 55.0),
];

/// A piece's texel-density floor: `BOULDER_TEXEL_MIN_PX_PER_M` for the B1 set,
/// `MASSIF_TEXEL_MIN_PX_PER_M` for massif_granite, `MOUNTAIN_TEXEL_MIN_PX_PER_M` for the mountain,
/// `VOLCANO_TEXEL_MIN_PX_PER_M` for the volcano, `LANDFORM_TEXEL_MIN_PX_PER_M` for the
/// single-tile landforms, `WATERFALL_TEXEL_MIN_PX_PER_M` for the fall faces, else
/// `TEXEL_MIN_PX_PER_M`.
fn texel_min(id: &str) -> f32 {
    if BOULDER_PIECES.contains(&id) {
        BOULDER_TEXEL_MIN_PX_PER_M
    } else if let Some((_, floor)) = LANDFORM_TEXEL_MIN_PX_PER_M
        .iter()
        .chain(WATERFALL_TEXEL_MIN_PX_PER_M)
        .find(|(p, _)| *p == id)
    {
        *floor
    } else if id == "massif_granite" {
        MASSIF_TEXEL_MIN_PX_PER_M
    } else if id == "mountain" {
        MOUNTAIN_TEXEL_MIN_PX_PER_M
    } else if id == "volcano" {
        VOLCANO_TEXEL_MIN_PX_PER_M
    } else {
        TEXEL_MIN_PX_PER_M
    }
}

/// Pieces that ship no `<id>_lod2` at all (owner A25 2026-10-27: past 400 m only
/// boulder_granite_c, _d and outcrop_granite are drawn). Each still names its one slot in the bake
/// report's `lod2Drops` (`lod2_drop_errors`); the runtime ends a slot with no LOD2 mesh at 400 m
/// (`lod_cover`).
const LOD2_ABSENT: &[&str] = &["boulder_granite", "boulder_granite_b"];

/// Per-triangle texel density in px/m: sqrt(uv_area · px² / world_area). `px` is the texture width
/// times any UV0 scale (a tileable set's `tileUvScale`). Degenerate triangles are skipped.
fn face_densities(pos: &[[f32; 3]], uv: &[[f32; 2]], idx: &[u32], px: f32) -> Vec<f32> {
    let sub3 = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    idx.as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| i as usize);
            let (e1, e2) = (sub3(pos[b], pos[a]), sub3(pos[c], pos[a]));
            let cr = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let world = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
            let (u1, u2) = (
                [uv[b][0] - uv[a][0], uv[b][1] - uv[a][1]],
                [uv[c][0] - uv[a][0], uv[c][1] - uv[a][1]],
            );
            let uv_area = 0.5 * (u1[0] * u2[1] - u1[1] * u2[0]).abs();
            (world > 1e-9 && uv_area > 1e-12).then(|| (uv_area * px * px / world).sqrt())
        })
        .collect()
}

fn median(v: &[f32]) -> f32 {
    let mut s = v.to_vec();
    s.sort_by(f32::total_cmp);
    let n = s.len();
    if n == 0 {
        return 0.0;
    }
    if n % 2 == 1 {
        s[n / 2]
    } else {
        0.5 * (s[n / 2 - 1] + s[n / 2])
    }
}

/// Texel-density floor checked per material (owner ruling, hero oak look pass): one pooled median let
/// the many leaf cards hide low bark density.
fn texel_errors(id: &str, material: &str, densities: &[f32]) -> Vec<String> {
    let m = median(densities);
    let min = texel_min(id);
    if m < min {
        vec![format!(
            "{id}: {material} median texel density {m:.1} px/m < {min} (per material)"
        )]
    } else {
        vec![]
    }
}

/// PNG width from the IHDR chunk.
fn png_width(path: &Path) -> Result<f32, String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if b.len() < 24 || &b[12..16] != b"IHDR" {
        return Err(format!("{}: not a PNG", path.display()));
    }
    Ok(u32::from_be_bytes([b[16], b[17], b[18], b[19]]) as f32)
}

/// The texture width (times tileUvScale) a slot samples on UV0, or None for world-space tileable,
/// colour-only and masks-only slots, which have no UV0 texel density to check. A UV0 slot whose
/// albedo is missing is an error, never a silent skip.
fn uv0_texture_px(
    kit: &Kit,
    p: &PieceEntry,
    name: &str,
    slot: &Slot,
) -> Option<Result<f32, String>> {
    let stem = match (&slot.tileable, slot.tile_uv_scale) {
        (Some(set), Some(_)) => kit
            .manifest
            .materials
            .get(set)
            .and_then(|ts| ts.maps.get(&Channel::Albedo))
            .ok_or_else(|| {
                format!(
                    "{}: {name} maps tileable set {set} on UV0, but the set has no albedo",
                    p.id
                )
            }),
        (None, _) if slot.unique => p.maps.get(&Channel::Albedo).ok_or_else(|| {
            format!(
                "{}: unique slot {name} but the piece has no albedo map (texel density unchecked)",
                p.id
            )
        }),
        _ => return None,
    };
    Some(
        stem.and_then(|stem| {
            texture_width(kit, stem).map(|w| w * slot.tile_uv_scale.unwrap_or(1.0))
        }),
    )
}

/// The width a GPU samples: the BC7 KTX2's (both KTX2 families share it), or the PNG's where a kit
/// ships no KTX2 (scratch kits). A PNG fallback may be smaller than the KTX2 (kit-compress
/// `pngFallbackSize`, owner O1: road_tunnel_portal's 512² fallback albedo beside its 1024² KTX2).
fn texture_width(kit: &Kit, stem: &str) -> Result<f32, String> {
    let ktx = kit.root.join(map_file(stem, TextureFamily::Bc7));
    if !ktx.exists() {
        return png_width(&kit.root.join(map_file(stem, TextureFamily::Png)));
    }
    let bytes = std::fs::read(&ktx).map_err(|e| format!("{}: {e}", ktx.display()))?;
    ktx2_info(&bytes)
        .map(|i| i.width as f32)
        .ok_or_else(|| format!("{}: not KTX2", ktx.display()))
}

fn check_texel_density(
    kit: &Kit,
    p: &PieceEntry,
    lod0: &[&gltf::Mesh],
    buffers: &[gltf::buffer::Data],
) -> Vec<String> {
    let mut per: std::collections::BTreeMap<String, Vec<f32>> = Default::default();
    let mut e = vec![];
    for prim in lod0.iter().flat_map(|m| m.primitives()) {
        let Some(name) = prim.material().name() else {
            e.push(format!(
                "{}: a LOD0 primitive has no named material (no manifest slot)",
                p.id
            ));
            continue;
        };
        let Some(slot) = p.slots.get(name) else {
            continue; // check_geometry reports the missing slot
        };
        let px = match uv0_texture_px(kit, p, name, slot) {
            None => continue,
            Some(Err(err)) => {
                e.push(err);
                continue;
            }
            Some(Ok(px)) => px,
        };
        let r = prim.reader(|b| Some(&buffers[b.index()]));
        let pos: Vec<[f32; 3]> = r.read_positions().map(|i| i.collect()).unwrap_or_default();
        let uv: Vec<[f32; 2]> = r
            .read_tex_coords(0)
            .map(|t| t.into_f32().collect())
            .unwrap_or_default();
        let idx: Vec<u32> = r
            .read_indices()
            .map(|i| i.into_u32().collect())
            .unwrap_or_default();
        if uv.len() != pos.len() {
            e.push(format!(
                "{}: {name} has no TEXCOORD_0 for its texture",
                p.id
            ));
            continue;
        }
        per.entry(name.to_string())
            .or_default()
            .extend(face_densities(&pos, &uv, &idx, px));
    }
    for (name, d) in &per {
        e.extend(texel_errors(&p.id, name, d));
    }
    e
}

type Mat4 = [[f32; 4]; 4];

/// Column-major product a · b (glTF matrices are column-major).
fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut m = [[0.0; 4]; 4];
    for (c, col) in m.iter_mut().enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = (0..4).map(|k| a[k][r] * b[c][k]).sum();
        }
    }
    m
}

/// World matrix of every node, composing parents from each scene root down.
fn world_matrices(doc: &gltf::Document) -> Vec<Mat4> {
    const ID: Mat4 = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut world = vec![ID; doc.nodes().count()];
    fn walk(n: gltf::Node, parent: &Mat4, world: &mut [Mat4]) {
        let m = mul(parent, &n.transform().matrix());
        world[n.index()] = m;
        for c in n.children() {
            walk(c, &m, world);
        }
    }
    for s in doc.scenes() {
        for n in s.nodes() {
            walk(n, &ID, &mut world);
        }
    }
    world
}

/// The LOD meshes of a piece, by LOD index.
type LodMeshes<'a> = Vec<Option<gltf::Mesh<'a>>>;

/// The gate's geometry checks for one piece, in a fixed order: each `geometry_*` function below
/// is one check and appends to `e`, so the report for a piece is the same list it always was.
fn check_geometry(kit: &Kit, p: &PieceEntry) -> Vec<String> {
    let mut e = vec![];
    let (doc, buffers, glb_bytes) = match plain(kit, p) {
        Ok(x) => x,
        Err(err) => return vec![err],
    };
    geometry_file(p, &doc, glb_bytes, &mut e);
    let lods: LodMeshes = (0..3)
        .map(|i| mesh_named(&doc, &lod_mesh_name(&p.id, i)))
        .collect();
    let Some(lod0) = &lods[0] else {
        return vec![format!("{}: mesh {}_lod0 missing", p.id, p.id)];
    };
    let rotors: Vec<_> = (0..3)
        .map(|i| mesh_named(&doc, &rotor_mesh_name(&p.id, i)))
        .collect();
    e.extend(rotor_errors(&p.id, &rotors, &buffers));
    let parts = part_meshes(&doc, &p.id);
    e.extend(part_errors(&p.id, &parts));
    geometry_budget(kit, p, &lods, &rotors, &parts, &mut e);
    geometry_primitives(p, &lods, &rotors, &parts, &buffers, &mut e);
    let lod0_parts: Vec<_> = std::iter::once(lod0)
        .chain(&rotors[0])
        .chain(&parts[0])
        .collect();
    e.extend(check_texel_density(kit, p, &lod0_parts, &buffers));
    geometry_wind_and_paint(p, &lods, &buffers, &mut e);
    if !doc
        .nodes()
        .any(|n| n.name() == Some(&format!("{}_collider", p.id)))
    {
        e.push(format!("{}: node {}_collider missing (D14)", p.id, p.id));
    }
    let mouth = (p.kind == PieceKind::Base)
        .then(|| mouth_of_base(&p.id))
        .flatten();
    if let Some(m) = &mouth {
        e.extend(mouth_base_errors(kit, p, m, &lods, &buffers));
    }
    let coast = (p.kind == PieceKind::Base && mouth.is_none())
        .then(|| coast_of_base(&p.id))
        .flatten();
    if let Some(coast) = &coast {
        geometry_coast(p, coast, &lods, lod0, &buffers, &mut e);
    }
    let plain_base = p.kind == PieceKind::Base && coast.is_none() && mouth.is_none();
    let level = if plain_base {
        base_ring_level(&p.id, &positions(lod0, &buffers)).unwrap_or_else(|err| {
            e.push(err);
            0.0
        })
    } else {
        0.0
    };
    if p.kind.touches_border() && coast.is_none() && mouth.is_none() {
        geometry_border_rings(kit, p, &lods, level, &buffers, &mut e);
    }
    if plain_base {
        geometry_base_cap(p, lod0, level, &buffers, &mut e);
    }
    geometry_sockets(p, &doc, &mut e);
    if let Some(drop) = waterfall_drop(&p.id) {
        e.extend(waterfall_face_in_doc(&p.id, drop, &doc, &buffers));
    }
    e
}

/// The GLB file itself: its size, that it embeds no images and uses no quantization.
fn geometry_file(p: &PieceEntry, doc: &gltf::Document, glb_bytes: u64, e: &mut Vec<String>) {
    if glb_bytes > GLB_MAX_BYTES {
        e.push(format!("{}: GLB {glb_bytes} B > {GLB_MAX_BYTES}", p.id));
    }
    if doc.images().count() > 0 || doc.textures().count() > 0 {
        e.push(format!("{}: GLB embeds images (R6)", p.id));
    }
    if doc.extensions_used().any(|x| x == "KHR_mesh_quantization") {
        e.push(format!(
            "{}: KHR_mesh_quantization is unsupported by bevy_gltf (D7)",
            p.id
        ));
    }
}

/// Triangle budgets per LOD, rotors and parts counted in.
fn geometry_budget(
    kit: &Kit,
    p: &PieceEntry,
    lods: &LodMeshes,
    rotors: &LodMeshes,
    parts: &[Vec<gltf::Mesh>; 3],
    e: &mut Vec<String>,
) {
    let lod_tris = [0, 1, 2].map(|i| {
        lods[i].as_ref().map(|m| {
            tris(m) + rotors[i].as_ref().map_or(0, tris) + parts[i].iter().map(tris).sum::<usize>()
        })
    });
    e.extend(lod_budget_errors(
        &p.id,
        lod_tris,
        lod0_budget(p),
        lod2_max_ratio(kit, p),
    ));
}

/// Every primitive of every LOD, rotor and part: tangents, FLOAT attributes, a manifest slot for
/// its material, and finite positions.
fn geometry_primitives(
    p: &PieceEntry,
    lods: &LodMeshes,
    rotors: &LodMeshes,
    parts: &[Vec<gltf::Mesh>; 3],
    buffers: &[gltf::buffer::Data],
    e: &mut Vec<String>,
) {
    for m in lods
        .iter()
        .chain(rotors)
        .flatten()
        .chain(parts.iter().flatten())
    {
        for prim in m.primitives() {
            if prim.get(&gltf::Semantic::Tangents).is_none() {
                e.push(format!(
                    "{}: {:?} primitive without TANGENT",
                    p.id,
                    m.name()
                ));
            }
            for (sem, acc) in prim.attributes() {
                if acc.data_type() != gltf::accessor::DataType::F32 {
                    e.push(format!("{}: {sem:?} is not FLOAT (D7)", p.id));
                }
            }
            if let Some(name) = prim.material().name()
                && !p.slots.contains_key(name)
            {
                e.push(format!("{}: material {name} has no manifest slot", p.id));
            }
        }
        for (pos, _) in positions(m, buffers) {
            if !pos.iter().all(|c| c.is_finite()) {
                e.push(format!("{}: non-finite position", p.id));
                break;
            }
        }
    }
}

/// The wind attributes (trees and every slot) and the paint masks of runtime-painted pieces.
fn geometry_wind_and_paint(
    p: &PieceEntry,
    lods: &LodMeshes,
    buffers: &[gltf::buffer::Data],
    e: &mut Vec<String>,
) {
    if p.kind == PieceKind::Tree {
        for (i, m) in lods.iter().enumerate() {
            if let Some(m) = m {
                e.extend(wind_errors(
                    &p.id,
                    &format!("{}_lod{i}", p.id),
                    &wind_verts(p, m, buffers),
                ));
            }
        }
    }
    for (i, m) in lods.iter().enumerate() {
        if let Some(m) = m {
            e.extend(wind_slot_errors(&p.id, i, &wind_prims(p, m, buffers)));
        }
    }
    if runtime_painted(&p.id) {
        for (i, m) in lods.iter().enumerate() {
            if let Some(m) = m {
                e.extend(paint_mask_errors(
                    &p.id,
                    &format!("{}_lod{i}", p.id),
                    &paint_prims(m, buffers),
                ));
            }
        }
    }
}

/// A coast base: its border rings, its profile against the coastline, and its skirt bottom.
fn geometry_coast(
    p: &PieceEntry,
    coast: &Coastline,
    lods: &LodMeshes,
    lod0: &gltf::Mesh,
    buffers: &[gltf::buffer::Data],
    e: &mut Vec<String>,
) {
    let rings: Vec<_> = lods
        .iter()
        .flatten()
        .map(|m| border_ring_any(&positions(m, buffers)))
        .collect();
    let flat: Vec<Vec<[f32; 2]>> = rings
        .iter()
        .map(|r| r.iter().map(|(q, _)| [q[0], q[2]]).collect())
        .collect();
    e.extend(ring_errors(&p.id, &flat, false));
    for r in &rings {
        e.extend(coast_ring_errors(&p.id, coast, r).0);
    }
    for (i, m) in lods.iter().enumerate() {
        if let Some(m) = m {
            let (_, err) =
                coast_profile_errors(&format!("{}_lod{i}", p.id), coast, &triangles(m, buffers));
            e.extend(err);
        }
    }
    let min_y = positions(lod0, buffers)
        .iter()
        .map(|(p, _)| p[1])
        .fold(f32::MAX, f32::min);
    skirt_bottom_error(&p.id, min_y, e);
}

/// A skirt's lowest point sits one level step under the cap.
fn skirt_bottom_error(id: &str, min_y: f32, e: &mut Vec<String>) {
    if (min_y + hex_core::LEVEL_STEP).abs() > 0.005 {
        e.push(format!(
            "{id}: skirt bottom {min_y} != -{}",
            hex_core::LEVEL_STEP
        ));
    }
}

/// The border ring of every LOD at the base's level, and a lane-cut base's cut ring.
fn geometry_border_rings(
    kit: &Kit,
    p: &PieceEntry,
    lods: &LodMeshes,
    level: f32,
    buffers: &[gltf::buffer::Data],
    e: &mut Vec<String>,
) {
    let rings: Vec<_> = lods
        .iter()
        .flatten()
        .map(|m| border_ring_at(&positions(m, buffers), level))
        .collect();
    let cuts: BTreeMap<u64, f32> = lane_sockets(kit, p)
        .into_iter()
        .filter_map(|(k, (_, c))| Some((k, c? as f32)))
        .collect();
    let lane_cut = p.kind == PieceKind::Base && !cuts.is_empty();
    e.extend(ring_errors(
        &p.id,
        &rings,
        p.kind == PieceKind::Base && !lane_cut,
    ));
    if lane_cut && let Some(ring) = rings.first() {
        e.extend(cut_ring_errors(&p.id, ring, &cuts));
    }
}

/// A plain base's cap: border normals point up (seam shading) and the skirt bottom is a level down.
fn geometry_base_cap(
    p: &PieceEntry,
    lod0: &gltf::Mesh,
    level: f32,
    buffers: &[gltf::buffer::Data],
    e: &mut Vec<String>,
) {
    let v = positions(lod0, buffers);
    if let Some((p_bad, n_bad)) = v.iter().find(|(q, n)| {
        dist_to_border(q[0], q[2]).abs() < 1e-3
            && (q[1] - level).abs() < 1e-3
            && n[1] > 0.5
            && n[1] < 0.999
    }) {
        e.push(format!(
            "{}: cap border normal {n_bad:?} at {p_bad:?} is not +Y (seam shading)",
            p.id
        ));
    }
    let min_y = v.iter().map(|(p, _)| p[1]).fold(f32::MAX, f32::min);
    skirt_bottom_error(&p.id, min_y, e);
}

/// Every `socket-lane-*` node sits on its lane contract, at its world position.
fn geometry_sockets(p: &PieceEntry, doc: &gltf::Document, e: &mut Vec<String>) {
    let world = world_matrices(doc);
    for node in doc
        .nodes()
        .filter(|n| n.name().is_some_and(|s| s.starts_with("socket-lane-")))
    {
        let extras: serde_json::Value = node
            .extras()
            .as_ref()
            .and_then(|r| serde_json::from_str(r.get()).ok())
            .unwrap_or_default();
        let t = world[node.index()][3];
        e.extend(socket_errors(
            &p.id,
            node.name().unwrap(),
            &extras,
            [t[0], t[1], t[2]],
        ));
    }
}

/// The waterfall fall faces (rivers-at-levels spec §4; owner answers WF-Q1 to WF-Q4 in
/// assets-source/refs/waterfall/approval.json): `waterfall_l<drop>` for a drop of 1 to 3 levels, drawn
/// under the upper tile's root on its edge 0 at the seam, so every position below is in the upper
/// tile's frame.
const WATERFALL_PIECES: [(&str, u8); 3] = [
    (fall_face_piece(1), 1),
    (fall_face_piece(2), 2),
    (fall_face_piece(3), 3),
];

/// The drop in levels of a fall-face piece, `None` for every other piece.
fn waterfall_drop(id: &str) -> Option<u8> {
    WATERFALL_PIECES
        .iter()
        .find(|(p, _)| *p == id)
        .map(|&(_, d)| d)
}

/// Half the fall face's width (WF-Q4: 14 m, centred on the lane): the whole 13.66 m channel cut,
/// leaving about 1 m of the cliff column's soil at each corner.
const WATERFALL_HALF_W: f32 = 7.0;
/// The sheet's width at every lip, centred on the river lane (the same ruling).
const WATERFALL_SHEET_W: f64 = 8.0;
/// Largest distance (m) on each axis from a lip socket to its tier's place in the ruling.
const WATERFALL_LIP_AT_TOL: f32 = 0.03;

/// Tier `tier`'s lip in the upper tile's frame (controller ruling on WF-Q3, 2026-11-22: the
/// runtime's `fall_tiers`): on the upper water level at the seam, then a level lower and
/// `LEDGE_STEP` further out per tier, on the lane's centre line.
fn waterfall_lip(tier: u8) -> [f32; 3] {
    let (lip_drop, setout) = fall_tiers(tier + 1)[usize::from(tier)];
    [APOTHEM + setout, WATER_Y - lip_drop, 0.0]
}

/// Furthest the rock may stand out past the border plane into the lower tile: the last tier's lip
/// and up to 1 m of bank rock beyond it.
fn waterfall_reach_max(drop: u8) -> f32 {
    LEDGE_STEP * f32::from(drop.saturating_sub(1)) + 1.0
}
/// Largest gap (m) between neighbouring top or bottom ring vertices: the river seam profile's
/// spacing (`_river.OFFS`, 0.488 m; the contract allows at most 0.5 m).
const WATERFALL_RING_GAP: f32 = 0.5;
/// Largest gap (m) between neighbouring side-end vertices down the column plane.
const WATERFALL_SIDE_GAP: f32 = 1.0;
/// Every interior vertex stands at least this far out of the border plane, so the face never
/// z-fights the cliff column's soil skirt behind it.
const WATERFALL_PROUD_MIN: f32 = 0.01;
/// Largest distance (m) from a lip socket to the LOD0 surface.
const WATERFALL_LIP_TOL: f32 = 0.05;
/// Water contract (top and §2): 0.03 m where the water is shallower than 2.5 m, which on a river
/// is the whole channel below 1.0 m under the meadow (`_river.WET_Z`), and 0.10 m on the dry bank.
fn waterfall_ring_tol(y_rel: f32) -> f32 {
    if y_rel < -1.0 { 0.03 } else { 0.10 }
}

/// One LOD of a fall face as plain triangles, every primitive merged.
#[derive(Clone)]
struct FaceMesh {
    pos: Vec<[f32; 3]>,
    idx: Vec<u32>,
}

/// A lip socket (WF-Q3): its node name, world position and extras.
struct Lip {
    name: String,
    at: [f32; 3],
    extras: serde_json::Value,
}

/// A LOD mesh's primitives merged into one triangle list.
fn face_mesh(m: &gltf::Mesh, buffers: &[gltf::buffer::Data]) -> FaceMesh {
    let mut out = FaceMesh {
        pos: vec![],
        idx: vec![],
    };
    for prim in m.primitives() {
        let r = prim.reader(|b| Some(&buffers[b.index()]));
        let base = out.pos.len() as u32;
        out.pos.extend(r.read_positions().into_iter().flatten());
        out.idx.extend(
            r.read_indices()
                .into_iter()
                .flat_map(|i| i.into_u32())
                .map(|i| i + base),
        );
    }
    out
}

/// The vertices on a mesh's open boundary (edges used by one triangle), welded by position so split
/// normals and UV seams do not open it.
fn face_boundary(m: &FaceMesh) -> Vec<[f32; 3]> {
    let key = |p: [f32; 3]| p.map(|c| (c * 1e4).round() as i64);
    let mut id: BTreeMap<[i64; 3], usize> = BTreeMap::new();
    let mut pts: Vec<[f32; 3]> = vec![];
    let welded: Vec<usize> = m
        .pos
        .iter()
        .map(|&p| {
            *id.entry(key(p)).or_insert_with(|| {
                pts.push(p);
                pts.len() - 1
            })
        })
        .collect();
    let mut edges: BTreeMap<(usize, usize), u32> = BTreeMap::new();
    for t in m.idx.as_chunks::<3>().0 {
        let v = t.iter().map(|&i| welded[i as usize]).collect::<Vec<_>>();
        for (a, b) in [(v[0], v[1]), (v[1], v[2]), (v[2], v[0])] {
            if a != b {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
    }
    let on: BTreeSet<usize> = edges
        .iter()
        .filter(|(_, n)| **n == 1)
        .flat_map(|(&(a, b), _)| [a, b])
        .collect();
    on.into_iter().map(|i| pts[i]).collect()
}

/// Distance from p to triangle abc (closest point by Voronoi region, Ericson 5.1.5).
fn point_triangle_distance(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
    }
    fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }
    fn at(a: [f32; 3], d: [f32; 3], t: f32) -> [f32; 3] {
        [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t]
    }
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let q = if d1 <= 0.0 && d2 <= 0.0 {
        a
    } else {
        let bp = sub(p, b);
        let (d3, d4) = (dot(ab, bp), dot(ac, bp));
        let cp = sub(p, c);
        let (d5, d6) = (dot(ab, cp), dot(ac, cp));
        let (vc, vb, va) = (d1 * d4 - d3 * d2, d5 * d2 - d1 * d6, d3 * d6 - d5 * d4);
        if d3 >= 0.0 && d4 <= d3 {
            b
        } else if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
            at(a, ab, d1 / (d1 - d3))
        } else if d6 >= 0.0 && d5 <= d6 {
            c
        } else if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
            at(a, ac, d2 / (d2 - d6))
        } else if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
            at(b, sub(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6)))
        } else {
            let s = 1.0 / (va + vb + vc);
            at(at(a, ab, vb * s), ac, vc * s)
        }
    };
    dot(sub(p, q), sub(p, q)).sqrt()
}

/// Fall-face errors (plan Task 17) for `id`, a drop of `drop` levels, its LOD meshes and its lip
/// sockets, in the upper tile's frame:
/// - every perimeter vertex sits on the border plane x = APOTHEM, and on the upper channel profile
///   (water contract §2, `river_height`), on the lower tile's one `drop` levels down, or on a side
///   end at |z| = 7, within 0.03 m below 1 m under the meadow and 0.10 m above;
/// - the top and bottom rings cover the whole 14 m at the seam profile's spacing, and each side end
///   runs flush down the column plane from the upper meadow to the lower;
/// - the perimeter is the same in every LOD (a border piece is never decimated), every vertex stays
///   inside the 14 m face and out of the upper tile, and the interior stands proud of the column;
/// - one `socket-lip-<tier>` per tier (WF-Q3) where the controller's tier contract puts it
///   (`waterfall_lip`), 8 m wide, every lip under a ledge (tier 1 on) on the LOD0 face.
fn waterfall_face_errors(
    id: &str,
    drop: u8,
    lods: &[Option<FaceMesh>],
    lips: &[Lip],
) -> Vec<String> {
    let mut e = vec![];
    let fall = f32::from(drop) * hex_core::LEVEL_STEP;
    let reach = waterfall_reach_max(drop);
    let top = |z: f32| river_height(z.abs());
    let bot = |z: f32| river_height(z.abs()) - fall;
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|c| (a[c] - b[c]).abs() < 1e-4);
    let mut rings: Vec<(usize, Vec<[f32; 3]>)> = vec![];
    for (i, m) in lods.iter().enumerate() {
        let Some(m) = m else {
            e.push(format!("{id}: mesh {id}_lod{i} missing"));
            continue;
        };
        let lod = format!("{id}_lod{i}");
        let ring = face_boundary(m);
        let (mut top_z, mut bot_z) = (vec![], vec![]);
        let mut sides: [Vec<f32>; 2] = [vec![], vec![]];
        for &[x, y, z] in &ring {
            if (x - APOTHEM).abs() > 1e-3 {
                e.push(format!(
                    "{lod}: perimeter vertex ({x:.3}, {y:.3}, {z:.3}) is off the border plane x = {APOTHEM}"
                ));
                continue;
            }
            let side = (z.abs() - WATERFALL_HALF_W).abs() <= 1e-3;
            if side {
                sides[usize::from(z > 0.0)].push(y);
            }
            let tol = waterfall_ring_tol(top(z));
            let on_top = (y - top(z)).abs() <= tol;
            let on_bot = (y - bot(z)).abs() <= tol;
            if on_top {
                top_z.push(z);
            }
            if on_bot {
                bot_z.push(z);
            }
            if !(side || on_top || on_bot) {
                e.push(format!(
                    "{lod}: perimeter vertex ({x:.3}, {y:.3}, {z:.3}) is on neither the upper channel profile ({:.3}), the lower one ({:.3}) nor a side end",
                    top(z),
                    bot(z)
                ));
            }
        }
        for (what, mut zs) in [("top", top_z), ("bottom", bot_z)] {
            zs.sort_by(f32::total_cmp);
            let gap = zs.windows(2).map(|w| w[1] - w[0]).fold(0.0, f32::max);
            if zs.first().is_none_or(|&z| z > -WATERFALL_HALF_W + 1e-3)
                || zs.last().is_none_or(|&z| z < WATERFALL_HALF_W - 1e-3)
                || gap > WATERFALL_RING_GAP + 1e-3
            {
                e.push(format!(
                    "{lod}: {what} ring does not cover |z| <= {WATERFALL_HALF_W} at most {WATERFALL_RING_GAP} m apart ({} vertices, largest gap {gap:.3})",
                    zs.len()
                ));
            }
        }
        for (k, mut ys) in sides.into_iter().enumerate() {
            let z = if k == 1 {
                WATERFALL_HALF_W
            } else {
                -WATERFALL_HALF_W
            };
            ys.sort_by(f32::total_cmp);
            let gap = ys.windows(2).map(|w| w[1] - w[0]).fold(0.0, f32::max);
            if ys.first().is_none_or(|&y| y > bot(z) + 1e-3)
                || ys.last().is_none_or(|&y| y < top(z) - 1e-3)
                || gap > WATERFALL_SIDE_GAP + 1e-3
            {
                e.push(format!(
                    "{lod}: side end at z = {z} does not run flush down the column plane from {:.2} to {:.2} (largest gap {gap:.3})",
                    top(z),
                    bot(z)
                ));
            }
        }
        let (mut outside, mut flush) = (0, 0);
        for &p in &m.pos {
            let [x, y, z] = p;
            if x < APOTHEM - 1e-3
                || x > APOTHEM + reach
                || z.abs() > WATERFALL_HALF_W + 1e-3
                || y > top(z) + 0.10
                || y < bot(z) - 0.10
            {
                outside += 1;
            } else if x < APOTHEM + WATERFALL_PROUD_MIN && !ring.iter().any(|&q| near(p, q)) {
                flush += 1;
            }
        }
        if outside > 0 {
            e.push(format!(
                "{lod}: {outside} vertices outside the face (into the upper tile, over {reach} m out, past |z| = {WATERFALL_HALF_W}, above the upper channel or under the lower one)"
            ));
        }
        if flush > 0 {
            e.push(format!(
                "{lod}: {flush} interior vertices within {WATERFALL_PROUD_MIN} m of the column plane (z-fights the soil skirt)"
            ));
        }
        rings.push((i, ring));
    }
    if let Some((_, r0)) = rings.first() {
        for (i, r) in &rings[1..] {
            if r.len() != r0.len() || r0.iter().any(|&p| !r.iter().any(|&q| near(p, q))) {
                e.push(format!(
                    "{id}: LOD{i} perimeter differs from LOD0's ({} against {} vertices: a crack at the seam when the LOD switches)",
                    r.len(),
                    r0.len()
                ));
            }
        }
    }
    let mut lips: Vec<&Lip> = lips.iter().collect();
    lips.sort_by(|a, b| a.name.cmp(&b.name));
    let want: Vec<String> = (0..drop).map(|k| format!("socket-lip-{k}")).collect();
    let got: Vec<&str> = lips.iter().map(|l| l.name.as_str()).collect();
    if got != want {
        e.push(format!(
            "{id}: lip sockets {got:?}, want {want:?} (WF-Q3: one per tier)"
        ));
    }
    let lod0 = lods.first().and_then(Option::as_ref);
    for (k, l) in lips.iter().enumerate() {
        let x = &l.extras;
        let normal_out = x["normal"]
            .as_array()
            .is_some_and(|n| n.len() == 3 && n[0].as_f64().is_some_and(|v| v > 0.5));
        if x["kind"].as_str() != Some("lip")
            || x["tier"].as_u64() != Some(k as u64)
            || !x["width"]
                .as_f64()
                .is_some_and(|w| (w - WATERFALL_SHEET_W).abs() < 1e-3)
            || !normal_out
        {
            e.push(format!(
                "{id}: {} extras {x} lack kind \"lip\", tier {k}, a width of {WATERFALL_SHEET_W} m or an outward normal",
                l.name
            ));
        }
        let want = waterfall_lip(k as u8);
        if (0..3).any(|c| (l.at[c] - want[c]).abs() > WATERFALL_LIP_AT_TOL) {
            e.push(format!(
                "{id}: {} at {:?} is off the tier contract's {want:?} (more than {WATERFALL_LIP_AT_TOL} m)",
                l.name, l.at
            ));
        }
        // Tier 0's lip is the upper river's own surface at the seam, over the channel bed.
        if let Some(m) = lod0.filter(|_| k > 0) {
            let d = m
                .idx
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.pos[i as usize]);
                    point_triangle_distance(l.at, a, b, c)
                })
                .fold(f32::INFINITY, f32::min);
            if d > WATERFALL_LIP_TOL {
                e.push(format!(
                    "{id}: {} sits {d:.3} m off the LOD0 face (more than {WATERFALL_LIP_TOL})",
                    l.name
                ));
            }
        }
    }
    e
}

/// The fall-face checks of one GLB: its LOD meshes and its `socket-lip-*` nodes at their world
/// positions.
fn waterfall_face_in_doc(
    id: &str,
    drop: u8,
    doc: &gltf::Document,
    buffers: &[gltf::buffer::Data],
) -> Vec<String> {
    let lods: Vec<Option<FaceMesh>> = (0..3)
        .map(|i| mesh_named(doc, &lod_mesh_name(id, i)).map(|m| face_mesh(&m, buffers)))
        .collect();
    let world = world_matrices(doc);
    let lips: Vec<Lip> = doc
        .nodes()
        .filter(|n| n.name().is_some_and(|s| s.starts_with("socket-lip-")))
        .map(|n| {
            let t = world[n.index()][3];
            Lip {
                name: n.name().unwrap_or_default().to_string(),
                at: [t[0], t[1], t[2]],
                extras: n
                    .extras()
                    .as_ref()
                    .and_then(|r| serde_json::from_str(r.get()).ok())
                    .unwrap_or_default(),
            }
        })
        .collect();
    waterfall_face_errors(id, drop, &lods, &lips)
}

/// The fall-face check (plan Task 17) for one piece of the real kit: in the manifest as a prop, its
/// face on the channel and the column in every LOD, its lips, and the 4k / 50% / 15% LOD budgets.
fn check_waterfall_face(piece: &str, drop: u8) -> Vec<String> {
    let Some(kit) = kits().into_iter().find(|k| k.requires_refs) else {
        return vec!["no real kit".into()];
    };
    let Some(p) = kit.manifest.pieces.iter().find(|p| p.id == piece) else {
        return vec![format!(
            "{piece}: not in assets/kit/manifest.json (the fall face has not landed)"
        )];
    };
    let mut e = vec![];
    if p.kind != PieceKind::Prop {
        e.push(format!("{piece}: kind {:?}, want prop", p.kind));
    }
    match plain(&kit, p) {
        Err(err) => e.push(err),
        Ok((doc, buffers, _)) => {
            e.extend(waterfall_face_in_doc(piece, drop, &doc, &buffers));
            let lod_tris =
                [0, 1, 2].map(|i| mesh_named(&doc, &lod_mesh_name(piece, i)).map(|m| tris(&m)));
            e.extend(lod_budget_errors(
                piece,
                lod_tris,
                lod0_budget(p),
                LOD2_MAX_RATIO,
            ));
        }
    }
    e
}

/// Cross-section errors for one edge piece, given each LOD's (y, z) section at x = APOTHEM.
fn section_errors(id: &str, secs: &[Vec<(i64, i64)>]) -> Vec<String> {
    let Some(sec) = secs.first() else {
        return vec![];
    };
    let mut mirrored: Vec<_> = sec.iter().map(|&(y, z)| (y, -z)).collect();
    mirrored.sort();
    let mut e = vec![];
    if sec.is_empty() {
        e.push(format!("{id}: no vertices on the edge-0 border"));
    } else if sec != &mirrored {
        e.push(format!("{id}: edge cross-section is not mirror-symmetric"));
    }
    if secs.iter().any(|s| s != sec) {
        e.push(format!(
            "{id}: edge cross-section differs across LODs (LOD seam)"
        ));
    }
    e
}

/// Road edge pieces: the cross-section at the edge-0 border is mirror-symmetric about the lane
/// center (z = 0 for offset 0), so a 180°-rotated neighbour's section coincides, and it is the
/// same in every LOD, so neighbours at different LODs meet (Review Focus 2).
fn check_edge_profile(kit: &Kit, p: &PieceEntry) -> Vec<String> {
    if p.kind != PieceKind::Edge {
        return vec![];
    }
    let secs = lod_sections(kit, p, APOTHEM);
    section_errors(&p.id, &secs)
}

/// Each LOD's cross-section at runtime x = `x`: the (y, z) of every vertex on that plane, in 0.1 mm
/// units, sorted and deduplicated.
fn lod_sections(kit: &Kit, p: &PieceEntry, x: f32) -> Vec<Vec<(i64, i64)>> {
    lane_sections(kit, p, x, 0)
}

/// Like [`lod_sections`], after rotating the piece so its edge `lane` lands on edge 0 (the inverse
/// of the runtime placement rotation that takes edge 0 to edge `lane`).
fn lane_sections(kit: &Kit, p: &PieceEntry, x: f32, lane: u8) -> Vec<Vec<(i64, i64)>> {
    let Ok((doc, buffers, _)) = plain(kit, p) else {
        return vec![];
    };
    let (s, c) = (60.0 * lane as f32).to_radians().sin_cos();
    (0..3)
        .filter_map(|i| mesh_named(&doc, &format!("{}_lod{i}", p.id)))
        .map(|m| {
            let mut sec: Vec<(i64, i64)> = positions(&m, &buffers)
                .iter()
                .map(|(q, _)| [q[0] * c + q[2] * s, q[1], -q[0] * s + q[2] * c])
                .filter(|q| (q[0] - x).abs() < 1e-3)
                .map(|q| ((q[1] * 1e4).round() as i64, (q[2] * 1e4).round() as i64))
                .collect();
            sec.sort();
            sec.dedup();
            sec
        })
        .collect()
}

/// The lane edges of a centre piece: the edges with a lane on the tile (`data/tiles`) whose
/// `center` names it. A piece no tile names keeps the straight pair, edges 0 and 3.
fn center_lanes(id: &str) -> Vec<u8> {
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    catalog
        .tiles()
        .iter()
        .find(|t| t.center.as_ref().is_some_and(|c| c.as_str() == id))
        .map(|t| {
            (0..6u8)
                .filter(|&e| t.edges[e as usize].lane.is_some())
                .collect()
        })
        .unwrap_or_else(|| vec![0, 3])
}

/// Same section within one 0.1 mm unit per coordinate (absorbs the f32 lane rotation).
fn same_section(a: &[(i64, i64)], b: &[(i64, i64)]) -> bool {
    let near = |p: &(i64, i64), q: &(i64, i64)| (p.0 - q.0).abs() <= 1 && (p.1 - q.1).abs() <= 1;
    a.len() == b.len()
        && a.iter().all(|p| b.iter().any(|q| near(p, q)))
        && b.iter().all(|q| a.iter().any(|p| near(p, q)))
}

/// Road centre/edge joint. `center[i][j]` is LOD i's section at lane `lanes[j]`, rotated onto
/// edge 0, and `edge[i]` the edge piece's LOD i section at x = +6. Each lane meets an edge piece
/// rotated onto it, so every lane section must equal the edge section (for lane 3 this is the
/// x = -6 section mirrored, z -> -z).
fn joint_errors(
    id: &str,
    lanes: &[u8],
    center: &[Vec<Vec<(i64, i64)>>],
    edge: &[Vec<(i64, i64)>],
) -> Vec<String> {
    let mut e = vec![];
    if center.len() != edge.len() {
        e.push(format!(
            "{id}: LOD count {} differs from the edge piece's {}",
            center.len(),
            edge.len()
        ));
    }
    for (i, (secs, want)) in center.iter().zip(edge).enumerate() {
        for (lane, sec) in lanes.iter().zip(secs) {
            if !same_section(sec, want) {
                e.push(format!(
                    "{id}: LOD{i} section at lane {lane} differs from the edge piece's"
                ));
            }
        }
    }
    e
}

/// The edges a piece joins a network at, from its `socket-lane-*` nodes' `extras.edge`.
fn lane_socket_edges(kit: &Kit, p: &PieceEntry) -> BTreeSet<u64> {
    let Ok((doc, _, _)) = plain(kit, p) else {
        return BTreeSet::new();
    };
    doc.nodes()
        .filter(|n| n.name().is_some_and(|s| s.starts_with("socket-lane-")))
        .filter_map(|n| {
            let v: serde_json::Value = serde_json::from_str(n.extras().as_ref()?.get()).ok()?;
            v["edge"].as_u64()
        })
        .collect()
}

/// A piece's `socket-lane-*` extras by edge: (network kind, `cut` half-width). A base that
/// declares lanes with a `cut` is lane-cut (the river bases): its border ring leaves out each
/// lane's channel, and it owns the joint with the edge piece there.
fn lane_sockets(kit: &Kit, p: &PieceEntry) -> BTreeMap<u64, (String, Option<f64>)> {
    let Ok((doc, _, _)) = plain(kit, p) else {
        return BTreeMap::new();
    };
    doc.nodes()
        .filter(|n| n.name().is_some_and(|s| s.starts_with("socket-lane-")))
        .filter_map(|n| {
            let v: serde_json::Value = serde_json::from_str(n.extras().as_ref()?.get()).ok()?;
            let kind = v["kind"].as_str().unwrap_or("road").to_string();
            Some((v["edge"].as_u64()?, (kind, v["cut"].as_f64())))
        })
        .collect()
}

/// The network an edge piece carries (`road`, `river`), from its lane socket.
fn edge_kind(kit: &Kit, p: &PieceEntry) -> Option<String> {
    lane_sockets(kit, p).into_values().next().map(|(k, _)| k)
}

/// Where a centre meets an edge piece: the edge piece's inner end, its smallest runtime x on LOD0
/// (6 for the road stub, APOTHEM - 1 for the river mouth).
fn joint_x(kit: &Kit, edge: &PieceEntry) -> f32 {
    let Ok((doc, buffers, _)) = plain(kit, edge) else {
        return 6.0;
    };
    mesh_named(&doc, &format!("{}_lod0", edge.id))
        .map(|m| {
            positions(&m, &buffers)
                .iter()
                .map(|(q, _)| q[0])
                .fold(f32::MAX, f32::min)
        })
        .unwrap_or(6.0)
}

/// The tile whose `center` names `id`.
fn center_tile(id: &str) -> Option<hex_core::TileDef> {
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    catalog
        .tiles()
        .iter()
        .find(|t| t.center.as_ref().is_some_and(|c| c.as_str() == id))
        .cloned()
}

/// The network kind of each lane of the tile whose `center` names `id` (`road`, `river`).
fn tile_lane_kinds(id: &str) -> BTreeMap<u8, String> {
    center_tile(id)
        .map(|t| {
            (0..6u8)
                .filter(|&e| t.edges[e as usize].lane.is_some())
                .map(|e| (e, format!("{:?}", t.edges[e as usize].kind).to_lowercase()))
                .collect()
        })
        .unwrap_or_default()
}

/// LOD2 ceiling of a lane-cut base (gates.md, LOD floor for border pieces): its ring and one-row
/// skirt fix about 300 tris, and the river bend's arc needs 16 rows to stay inside the water
/// contract tolerance at LOD2 (owner, 2026-10-13).
const LANE_CUT_LOD2_MAX_RATIO: f32 = 0.20;

/// LOD0 ceiling of the river dressing props, whose reed clumps and cattails are modelled for close-up
/// and eye-level views: owner approval 2026-10-14, "Raise to 2,500". Every other prop keeps
/// `PieceKind::Prop`'s 1,500, and the LOD1/LOD2 ratio ceilings are unchanged.
/// Since 2026-10-26 every river bank's stones and reeds are runtime scatter (`river_stones`,
/// `river_reeds` and their variants, ordinary props under 1,500): the channel and mouth centres left
/// the kit, and river_spring_center keeps only its granite ring and lily pads, far under this
/// ceiling. The `reed_bed` water-surface scatter prop (B3, owner A26, 2026-10-27: "within the
/// approved 2,500-tri river-dressing budget") is a dense stand of about 70 common-reed stems.
const RIVER_DRESSING_LOD0_MAX: usize = 2_500;
const RIVER_DRESSING_PROPS: &[&str] = &["river_spring_center", "reed_bed"];

/// The rail portal with its open-tunnel slots (the stone lining to edge 0 and the turf ridge, drawn
/// only while the tunnel is complete; LOD0 1,739): requested 2026-11-15 for the open tunnels, owner
/// approval pending (docs/checkpoints/rail_tunnel_bore/integration.md).
const OPEN_PORTAL_LOD0_MAX: usize = 1_800;
const OPEN_PORTAL_PROPS: &[&str] = &["rail_tunnel_portal"];

/// The swamp's weeping willows: trees at a tree's ceiling, but props, because a tree leans from its base in the wind
/// (`foliage_wind.wesl`), which would swing a willow's top more than the tips of its curtains.
const WILLOW_LOD0_MAX: usize = 3_000;
const WILLOW_PROPS: &[&str] = &["tree_willow", "tree_willow_b"];

/// Townspeople (`docs/kit/town-contract.md` People): seen from 1.5 m at eye height, so a tree's ceiling.
const PERSON_LOD0_MAX: usize = 3_000;

/// The waterfall fall faces (rivers-at-levels spec §7, approved 2026-11-22: "Fall face LOD0 at most
/// 4k triangles, LOD1 50%, LOD2 15%"): props, since they sit on a cliff column rather than on a tile's
/// own border ring, with the kit-piece LOD0 ceiling.
const WATERFALL_LOD0_MAX: usize = 4_000;

/// A piece's LOD0 triangle ceiling: its kind's, `RIVER_DRESSING_LOD0_MAX` for a river dressing prop,
/// `OPEN_PORTAL_LOD0_MAX` for an open-tunnel portal, `WILLOW_LOD0_MAX` for a willow, or `WATERFALL_LOD0_MAX` for a fall face.
fn lod0_budget(p: &PieceEntry) -> usize {
    if p.kind == PieceKind::Prop && RIVER_DRESSING_PROPS.contains(&p.id.as_str()) {
        RIVER_DRESSING_LOD0_MAX
    } else if p.kind == PieceKind::Prop && OPEN_PORTAL_PROPS.contains(&p.id.as_str()) {
        OPEN_PORTAL_LOD0_MAX
    } else if p.kind == PieceKind::Prop && WILLOW_PROPS.contains(&p.id.as_str()) {
        WILLOW_LOD0_MAX
    } else if p.kind == PieceKind::Prop && p.id.starts_with("person_") {
        PERSON_LOD0_MAX
    } else if p.kind == PieceKind::Prop && waterfall_drop(&p.id).is_some() {
        WATERFALL_LOD0_MAX
    } else {
        p.kind.lod0_budget()
    }
}

/// LOD triangle budget errors. `lod_tris[i]` is LOD i's body plus its rotor (`None`: the LOD mesh is
/// missing).
fn lod_budget_errors(
    id: &str,
    lod_tris: [Option<usize>; 3],
    lod0_max: usize,
    lod2_max_ratio: f32,
) -> Vec<String> {
    let mut e = vec![];
    let Some(t0) = lod_tris[0] else {
        return vec![format!("{id}: mesh {id}_lod0 missing")];
    };
    if t0 > lod0_max {
        e.push(format!("{id}: LOD0 {t0} tris > {lod0_max}"));
    }
    for (i, max) in [(1, LOD1_MAX_RATIO), (2, lod2_max_ratio)] {
        match lod_tris[i] {
            None if i == 2 && LOD2_ABSENT.contains(&id) => {}
            None => e.push(format!("{id}: mesh {id}_lod{i} missing")),
            Some(_) if i == 2 && LOD2_ABSENT.contains(&id) => e.push(format!(
                "{id}: LOD2_ABSENT lists it, but it ships {id}_lod2: remove it from the list"
            )),
            Some(t) if t as f32 > max * t0 as f32 => {
                e.push(format!("{id}: LOD{i} {t} tris > {max} x LOD0 {t0}"))
            }
            _ => {}
        }
    }
    e
}

/// Largest distance (m) a rotor mesh's vertex centroid may sit off its local X axis: further off,
/// it wobbles as it turns.
const ROTOR_AXLE_TOL: f32 = 0.01;

/// A rotor is in every LOD or none, and each is centred on its local X axis.
fn rotor_errors(
    id: &str,
    rotors: &[Option<gltf::Mesh>],
    buffers: &[gltf::buffer::Data],
) -> Vec<String> {
    if rotors.iter().all(Option::is_none) {
        return vec![];
    }
    let mut e = vec![];
    for (i, r) in rotors.iter().enumerate() {
        match r {
            None => e.push(format!(
                "{id}: mesh {} missing (a rotor is in every LOD)",
                rotor_mesh_name(id, i)
            )),
            Some(m) => {
                let pos: Vec<[f32; 3]> =
                    positions(m, buffers).into_iter().map(|(p, _)| p).collect();
                let off = axle_offset(&pos);
                if off > ROTOR_AXLE_TOL {
                    e.push(format!(
                        "{id}: {} is {off:.3} m off its local X axis (> {ROTOR_AXLE_TOL})",
                        rotor_mesh_name(id, i)
                    ));
                }
            }
        }
    }
    e
}

/// Each LOD's animatable parts (`<id>_<part>_lod<n>`: a boat's oars and sails), by name.
fn part_meshes<'a>(doc: &'a gltf::Document, id: &str) -> [Vec<gltf::Mesh<'a>>; 3] {
    [0, 1, 2].map(|lod| {
        let mut v: Vec<_> = doc
            .meshes()
            .filter(|m| m.name().and_then(|n| part_of(id, lod, n)).is_some())
            .collect();
        v.sort_by_key(|m| m.name().map(str::to_owned));
        v
    })
}

/// A part is in every LOD or none (the runtime swaps a part with its LOD, as it does a rotor).
fn part_errors(id: &str, parts: &[Vec<gltf::Mesh>; 3]) -> Vec<String> {
    let names: Vec<BTreeSet<String>> = parts
        .iter()
        .enumerate()
        .map(|(lod, ms)| {
            ms.iter()
                .filter_map(|m| {
                    m.name()
                        .and_then(|n| part_of(id, lod, n))
                        .map(str::to_owned)
                })
                .collect()
        })
        .collect();
    let all: BTreeSet<&String> = names.iter().flatten().collect();
    let mut e = vec![];
    for part in all {
        for (lod, have) in names.iter().enumerate() {
            if !have.contains(part) {
                e.push(format!(
                    "{id}: mesh {} missing (a part is in every LOD)",
                    part_mesh_name(id, part, lod)
                ));
            }
        }
    }
    e
}

/// Distance of the vertex centroid from the X axis, in the YZ plane.
fn axle_offset(pos: &[[f32; 3]]) -> f32 {
    let n = pos.len().max(1) as f32;
    let (y, z) = pos
        .iter()
        .fold((0.0, 0.0), |(y, z), p| (y + p[1] / n, z + p[2] / n));
    y.hypot(z)
}

/// LOD2's ratio ceiling: `LANE_CUT_LOD2_MAX_RATIO` for a lane-cut base, `LOD2_MAX_RATIO` otherwise.
fn lod2_max_ratio(kit: &Kit, p: &PieceEntry) -> f32 {
    if p.kind == PieceKind::Base && !cut_lanes(kit, p).is_empty() {
        LANE_CUT_LOD2_MAX_RATIO
    } else if p.kind == PieceKind::Base
        && matches!(coast_of_base(&p.id), Some(Coastline::Arc { .. }))
    {
        COAST_ARC_LOD2_MAX_RATIO
    } else {
        LOD2_MAX_RATIO
    }
}

/// The lanes a lane-cut base cuts (its lane sockets with a `cut`).
fn cut_lanes(kit: &Kit, base: &PieceEntry) -> Vec<u8> {
    lane_sockets(kit, base)
        .into_iter()
        .filter(|(_, (_, cut))| cut.is_some())
        .map(|(k, _)| k as u8)
        .collect()
}

/// The lanes the base of the tile whose `center` names `id` cuts: the lane-cut base owns the
/// joint there, so the centre is not checked at those lanes.
fn base_cut_lanes(kit: &Kit, id: &str) -> BTreeSet<u8> {
    let Some(t) = center_tile(id) else {
        return BTreeSet::new();
    };
    kit.manifest
        .pieces
        .iter()
        .find(|p| p.id == t.base.as_str() && p.kind == PieceKind::Base)
        .map(|b| cut_lanes(kit, b).into_iter().collect())
        .unwrap_or_default()
}

/// The edge piece on each local edge of the tile whose `center` names `id`, as the tile places them
/// (`TileDef::edge_pieces`: the socket table's piece for the edge's kind, or the tile's own
/// `Explicit` list), or `None` when no tile names the piece.
fn tile_edge_pieces(id: &str) -> Option<[Option<String>; 6]> {
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    let t = catalog
        .tiles()
        .iter()
        .find(|t| t.center.as_ref().is_some_and(|c| c.as_str() == id))?;
    let pieces = t.edge_pieces(catalog.sockets());
    Some(std::array::from_fn(|e| {
        pieces[e].map(|k| k.as_str().to_string())
    }))
}

/// Edge pieces a tile lists in its own `Explicit` edge pieces (road_bend_60's trimmed stubs): they
/// meet only that tile's centre, so the every-piece-of-the-kind fallback leaves them out. A piece
/// some tile also gets by the socket table (the tunnel portal lists `road_straight_edge` by name)
/// is the kind's ordinary edge piece and stays in the fallback.
fn explicit_edge_pieces() -> BTreeSet<String> {
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    let pieces = |explicit: bool| -> BTreeSet<String> {
        catalog
            .tiles()
            .iter()
            .filter(|t| (t.edge_pieces != hex_core::EdgePieces::Derived) == explicit)
            .flat_map(|t| t.edge_pieces(catalog.sockets()))
            .flatten()
            .map(|k| k.as_str().to_string())
            .collect()
    };
    let derived = pieces(false);
    pieces(true).difference(&derived).cloned().collect()
}

/// One lane joint: `c`'s section at `edge`'s inner end (`joint_x`) on lane `k`, rotated onto edge
/// 0, must equal `edge`'s section there in every LOD.
fn joint_errors_against(kit: &Kit, c: &PieceEntry, k: u8, edge: &PieceEntry) -> Vec<String> {
    let mut e = vec![];
    let x = joint_x(kit, edge);
    let secs = lane_sections(kit, c, x, k);
    if secs.len() != 3 || secs.iter().any(Vec::is_empty) {
        e.push(format!(
            "{}: a LOD has no vertices at the lane {k} joint (x = {x})",
            c.id
        ));
    }
    let center: Vec<Vec<_>> = secs.into_iter().map(|s| vec![s]).collect();
    let id = format!("{} / {}", c.id, edge.id);
    e.extend(joint_errors(
        &id,
        &[k],
        &center,
        &lod_sections(kit, edge, x),
    ));
    e
}

/// A piece against the edge pieces it meets at each of `lanes` (`joint_errors_against`). Where the
/// tile that names a centre places an edge piece on the lane, the centre meets exactly that piece,
/// which must carry the lane's network kind. Elsewhere (a lane-cut base, a centre no tile names
/// yet, a lane the tile places nothing on) the piece meets every edge piece of the lane's kind
/// except the tile-specific ones (`explicit_edge_pieces`), so a rail lane meets none and a road
/// centre checked at a lane its tile lacks still fails. A lane's kind comes from the piece's own
/// lane socket, else from the tile that names it as `center`, else it is a road.
fn lane_joint_errors(kit: &Kit, c: &PieceEntry, lanes: &[u8]) -> Vec<String> {
    let declared = lane_sockets(kit, c);
    let tile = tile_lane_kinds(&c.id);
    let placed = tile_edge_pieces(&c.id);
    let explicit = explicit_edge_pieces();
    let mut e = vec![];
    for &k in lanes {
        let kind = declared
            .get(&(k as u64))
            .map(|(s, _)| s.clone())
            .or_else(|| tile.get(&k).cloned())
            .unwrap_or_else(|| "road".to_string());
        let edges: Vec<&PieceEntry> = match placed.as_ref().and_then(|p| p[k as usize].as_deref()) {
            Some(id) => {
                let Some(edge) = kit.manifest.pieces.iter().find(|p| p.id == id) else {
                    e.push(format!(
                        "{}: its tile places {id} on lane {k}, not in the manifest",
                        c.id
                    ));
                    continue;
                };
                if edge.kind != PieceKind::Edge || edge_kind(kit, edge).as_deref() != Some(&kind) {
                    e.push(format!(
                        "{}: its tile places {id} on lane {k}, not a {kind} edge piece",
                        c.id
                    ));
                    continue;
                }
                vec![edge]
            }
            None => kit
                .manifest
                .pieces
                .iter()
                .filter(|p| {
                    p.kind == PieceKind::Edge
                        && !explicit.contains(&p.id)
                        && edge_kind(kit, p).as_deref() == Some(&kind)
                })
                .collect(),
        };
        for edge in edges {
            e.extend(joint_errors_against(kit, c, k, edge));
        }
    }
    e
}

/// Runtime border-ring lattice (`hexgeo.border_ring(16)`): (point, edge, offset from the edge
/// midpoint along the edge).
fn lattice_ring() -> Vec<([f32; 2], u64, f32)> {
    let r = 16.0f32;
    let corner = |i: i32| {
        let a = (30.0 + 60.0 * i as f32).to_radians();
        [r * a.cos(), r * a.sin()]
    };
    let mut out = vec![];
    for k in 0..6 {
        let (a, b) = (corner(k - 1), corner(k));
        for s in 0..16 {
            let t = s as f32 / 16.0;
            out.push((
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
                k as u64,
                (t - 0.5) * r,
            ));
        }
    }
    out
}

/// A lane-cut base's ring: at least 24 vertices; every lattice vertex present except inside a cut
/// lane's channel (|offset| < cut); nothing else on the ring but the two bank-top points of each
/// cut (|offset| = cut).
fn cut_ring_errors(id: &str, ring: &[[f32; 2]], cuts: &BTreeMap<u64, f32>) -> Vec<String> {
    let mut e = vec![];
    if ring.len() < 24 {
        e.push(format!("{id}: border ring has {} vertices", ring.len()));
    }
    let lattice = lattice_ring();
    let cut = |k: u64, o: f32| cuts.get(&k).is_some_and(|&c| o.abs() < c - 1e-3);
    for (p, k, o) in &lattice {
        if !cut(*k, *o) && !ring.iter().any(|q| near(*p, *q, RING_TOL)) {
            e.push(format!("{id}: lattice ring vertex {p:?} missing"));
        }
    }
    let banks: Vec<[f32; 2]> = cuts
        .iter()
        .flat_map(|(&k, &c)| {
            let a = (60.0 * k as f32).to_radians();
            let m = [APOTHEM * a.cos(), APOTHEM * a.sin()];
            [-c, c].map(|o| [m[0] + a.sin() * o, m[1] - a.cos() * o])
        })
        .collect();
    for q in ring {
        if !lattice.iter().any(|(p, _, _)| near(*p, *q, RING_TOL))
            && !banks.iter().any(|b| near(*b, *q, RING_TOL))
        {
            e.push(format!(
                "{id}: ring vertex {q:?} is neither lattice nor bank top"
            ));
        }
    }
    e
}

/// The coastline (rotation 0) of the coast tile whose `base` names `id`: a coast base is the bed
/// itself, held to the engine's analytic profile (docs/kit/water-contract.md §3, §5).
fn coast_of_base(id: &str) -> Option<Coastline> {
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    catalog
        .tiles()
        .iter()
        .filter(|t| t.base.as_str() == id)
        .find_map(|t| Coastline::of(t, 0))
}

/// The mouth (rotation 0) of the river-mouth tile whose `base` names `id`: the base is the bed,
/// held to the engine's analytic mouth profile (water contract §3a).
fn mouth_of_base(id: &str) -> Option<Mouth> {
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    catalog
        .tiles()
        .iter()
        .filter(|t| t.base.as_str() == id)
        .find_map(|t| Mouth::of(t, 0))
}

/// Analytic mouth bed normal at runtime (x, z), by central differences.
fn mouth_normal(m: &Mouth, x: f32, z: f32) -> Vec3 {
    let e = 1e-3;
    let h = |x: f32, z: f32| m.height(Vec2::new(x, z));
    Vec3::new(
        -(h(x + e, z) - h(x - e, z)) / (2.0 * e),
        1.0,
        -(h(x, z + e) - h(x, z - e)) / (2.0 * e),
    )
    .normalize()
}

/// A river-mouth base (water contract §3a, §6): the ring identical across LODs; every lattice
/// vertex present except inside the River cut, and nothing else on the ring but the cut's bank
/// tops and beach-edge samples; every ring vertex on the mouth bed within 1 mm, with the analytic
/// normal off the River edge; every LOD's up-facing faces on the bed (0.03 m where the water is
/// under 2.5 m deep or the bed is below y = -1.0, 0.10 m elsewhere, upward only on the sea floor);
/// the skirt down to the base.
fn mouth_base_errors(
    kit: &Kit,
    p: &PieceEntry,
    m: &Mouth,
    lods: &[Option<gltf::Mesh>],
    buffers: &[gltf::buffer::Data],
) -> Vec<String> {
    let id = &p.id;
    let mut e = vec![];
    let rings: Vec<_> = lods
        .iter()
        .flatten()
        .map(|g| border_ring_any(&positions(g, buffers)))
        .collect();
    let flat: Vec<Vec<[f32; 2]>> = rings
        .iter()
        .map(|r| r.iter().map(|(q, _)| [q[0], q[2]]).collect())
        .collect();
    e.extend(ring_errors(id, &flat, false));
    let cuts: BTreeMap<u64, f32> = lane_sockets(kit, p)
        .into_iter()
        .filter_map(|(k, (_, c))| Some((k, c? as f32)))
        .collect();
    if cuts.is_empty() {
        e.push(format!("{id}: no cut lane socket on its River edge"));
    }
    let lattice = lattice_ring();
    let in_cut = |k: u64, o: f32| cuts.get(&k).is_some_and(|&c| o.abs() < c - 1e-3);
    let banks: Vec<[f32; 2]> = cuts
        .iter()
        .flat_map(|(&k, &c)| {
            let a = (60.0 * k as f32).to_radians();
            let mid = [APOTHEM * a.cos(), APOTHEM * a.sin()];
            [-c, c].map(|o| [mid[0] + a.sin() * o, mid[1] - a.cos() * o])
        })
        .collect();
    let edge_of = |q: [f32; 2]| {
        (0..6u64)
            .max_by(|&a, &b| {
                let d = |k: u64| {
                    let t = (60.0 * k as f32).to_radians();
                    q[0] * t.cos() + q[1] * t.sin()
                };
                d(a).total_cmp(&d(b))
            })
            .unwrap()
    };
    if let Some(ring) = rings.first() {
        for (q, k, o) in &lattice {
            if !in_cut(*k, *o) && !ring.iter().any(|(r, _)| near(*q, [r[0], r[2]], RING_TOL)) {
                e.push(format!("{id}: lattice ring vertex {q:?} missing"));
            }
        }
        for (q, n) in ring {
            let xz = Vec2::new(q[0], q[2]);
            let want = m.height(xz);
            if (q[1] - want).abs() > 1e-3 {
                e.push(format!(
                    "{id}: ring vertex {q:?} off the mouth bed ({want:.4})"
                ));
            }
            let flat = [q[0], q[2]];
            let k = edge_of(flat);
            if !cuts.contains_key(&k) {
                let a = mouth_normal(m, q[0], q[2]);
                if (Vec3::from(*n) - a).abs().max_element() > 1e-2 {
                    e.push(format!(
                        "{id}: ring normal {n:?} at {q:?} is not the bed normal {a} (seam shading)"
                    ));
                }
            }
            let lattice_pt = lattice.iter().any(|(l, _, _)| near(*l, flat, RING_TOL));
            let bank = banks.iter().any(|b| near(*b, flat, RING_TOL));
            let beach = m.coast.seaward(xz).abs() < 8.0 - 1e-3 && !cuts.contains_key(&k);
            if !lattice_pt && !bank && !beach {
                e.push(format!(
                    "{id}: ring vertex {q:?} is neither lattice, bank top nor on a beach edge"
                ));
            }
        }
    }
    for (i, g) in lods.iter().enumerate() {
        let Some(g) = g else { continue };
        let mut n_err = 0;
        for tri in triangles(g, buffers) {
            let [a, b, c] = tri.map(Vec3::from);
            if (b - a).cross(c - a).normalize_or_zero().y < 0.2 {
                continue;
            }
            const N: usize = 4;
            for u in 0..=N {
                for v in 0..=N - u {
                    let q = a + (b - a) * (u as f32 / N as f32) + (c - a) * (v as f32 / N as f32);
                    let xz = Vec2::new(q.x, q.z);
                    let want = m.height(xz);
                    let s = m.coast.seaward(xz);
                    let tol = if want < -1.0 && want > -3.9 {
                        COAST_TOL_NEAR
                    } else {
                        COAST_TOL_FAR
                    };
                    let err = q.y - want;
                    let below = s >= 8.0 && err < -1e-3;
                    if (err.abs() > tol || below) && n_err < 5 {
                        n_err += 1;
                        e.push(format!(
                            "{id}_lod{i}: bed at {q} (s = {s:.3}) is {err:.4} m off the mouth bed ({want:.4})"
                        ));
                    }
                }
            }
        }
    }
    if let Some(Some(g)) = lods.first() {
        let min_y = positions(g, buffers)
            .iter()
            .map(|(q, _)| q[1])
            .fold(f32::MAX, f32::min);
        if (min_y + hex_core::LEVEL_STEP).abs() > 0.005 {
            e.push(format!(
                "{id}: skirt bottom {min_y} != -{}",
                hex_core::LEVEL_STEP
            ));
        }
    }
    e
}

/// LOD2 ceiling of the coast-corner bases (headland, bay), the lane-cut ceiling extended: the
/// ring and one-row skirt fix about 256 tris, and the arc rows on the smoothstep drop (slope up to
/// 0.67 m/m) need about 300 more for the chord sag to stay inside the 0.03 m tolerance at LOD2
/// (`beach_outer_base` 562 / 3,148 = 17.9%, `beach_inner_base` 590 / 3,244 = 18.2%).
const COAST_ARC_LOD2_MAX_RATIO: f32 = 0.20;

/// The coast profile's tolerances (contract §3): 0.03 m where the water is under 2.5 m deep and on
/// the beach above it (s < 7.36), 0.10 m beyond, upward only on the ocean floor (s >= 8).
const COAST_SHALLOW_S: f32 = 7.36;
const COAST_TOL_NEAR: f32 = 0.03;
const COAST_TOL_FAR: f32 = 0.10;

/// Analytic bed normal at runtime (x, z): normalize(-h'(s) grad s, 1).
fn coast_normal(coast: &Coastline, x: f32, z: f32) -> Vec3 {
    let e = 1e-3;
    let s = |x: f32, z: f32| coast.seaward(Vec2::new(x, z));
    let g = Vec2::new(
        (s(x + e, z) - s(x - e, z)) / (2.0 * e),
        (s(x, z + e) - s(x, z - e)) / (2.0 * e),
    );
    let s0 = s(x, z);
    let dh = (coast_height(s0 + e) - coast_height(s0 - e)) / (2.0 * e);
    Vec3::new(-dh * g.x, 1.0, -dh * g.y).normalize()
}

/// Up-facing cap vertices on the hex border at any height (x, y, z) with their normals, split-normal
/// duplicates removed.
fn border_ring_any(v: &[([f32; 3], [f32; 3])]) -> Vec<([f32; 3], [f32; 3])> {
    let mut ring: Vec<([f32; 3], [f32; 3])> = vec![];
    for (p, n) in v {
        if dist_to_border(p[0], p[2]).abs() < 1e-3
            && n[1] > 0.5
            && !ring
                .iter()
                .any(|(q, _)| near([q[0], q[2]], [p[0], p[2]], RING_TOL))
        {
            ring.push((*p, *n));
        }
    }
    ring
}

/// A coast base's ring: every `border_ring(16)` lattice vertex present; any other vertex only on a
/// beach edge (|s| < 8), with both beach edges carrying the same s samples (so every legal beach
/// seam meets vertex for vertex); every vertex on the profile within 1 mm and its normal the
/// analytic bed normal (both tiles of a seam shade alike). Returns the extra s samples.
fn coast_ring_errors(
    id: &str,
    coast: &Coastline,
    ring: &[([f32; 3], [f32; 3])],
) -> (Vec<String>, Vec<f32>) {
    let mut e = vec![];
    let lattice = lattice_ring();
    for (p, _, _) in &lattice {
        if !ring.iter().any(|(q, _)| near(*p, [q[0], q[2]], RING_TOL)) {
            e.push(format!("{id}: lattice ring vertex {p:?} missing"));
        }
    }
    let mut extra: BTreeMap<u64, Vec<f32>> = BTreeMap::new();
    for (q, n) in ring {
        let s = coast.seaward(Vec2::new(q[0], q[2]));
        let want = coast_height(s);
        if (q[1] - want).abs() > 1e-3 {
            e.push(format!(
                "{id}: ring vertex {q:?} at s = {s:.3} off the coast profile ({want:.4})"
            ));
        }
        let a = coast_normal(coast, q[0], q[2]);
        if (Vec3::from(*n) - a).abs().max_element() > 1e-2 {
            e.push(format!(
                "{id}: ring normal {n:?} at {q:?} is not the bed normal {a} (seam shading)"
            ));
        }
        if lattice
            .iter()
            .any(|(p, _, _)| near(*p, [q[0], q[2]], RING_TOL))
        {
            continue;
        }
        if s.abs() >= 8.0 - 1e-3 {
            e.push(format!(
                "{id}: ring vertex {q:?} is neither lattice nor on a beach edge (s = {s:.3})"
            ));
            continue;
        }
        let k = (0..6u64)
            .max_by(|&a, &b| {
                let d = |k: u64| {
                    let t = (60.0 * k as f32).to_radians();
                    q[0] * t.cos() + q[2] * t.sin()
                };
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        extra.entry(k).or_default().push(s);
    }
    let mut sets: Vec<Vec<f32>> = extra.into_values().collect();
    for s in &mut sets {
        s.sort_by(f32::total_cmp);
    }
    let same = |a: &[f32], b: &[f32]| {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    };
    if sets.len() > 2 || sets.windows(2).any(|w| !same(&w[0], &w[1])) {
        e.push(format!(
            "{id}: beach edges carry different extra ring samples {sets:?}"
        ));
    }
    (e, sets.into_iter().next().unwrap_or_default())
}

/// Triangles of a mesh, runtime positions.
fn triangles(m: &gltf::Mesh, buffers: &[gltf::buffer::Data]) -> Vec<[[f32; 3]; 3]> {
    let mut out = vec![];
    for prim in m.primitives() {
        let r = prim.reader(|b| Some(&buffers[b.index()]));
        let pos: Vec<[f32; 3]> = r.read_positions().map(|i| i.collect()).unwrap_or_default();
        let Some(idx) = r.read_indices() else {
            continue;
        };
        let idx: Vec<u32> = idx.into_u32().collect();
        for t in idx.as_chunks::<3>().0 {
            out.push([0, 1, 2].map(|i| pos[t[i] as usize]));
        }
    }
    out
}

/// The coast profile error of one LOD's up-facing faces, sampled at vertices, edge midpoints and
/// interior points: (dry s < 0, wet 0 <= s < 7.36, deep s >= 7.36) maxima and the errors over the
/// contract tolerance.
fn coast_profile_errors(
    id: &str,
    coast: &Coastline,
    tris: &[[[f32; 3]; 3]],
) -> ([f32; 3], Vec<String>) {
    let mut max = [0f32; 3];
    let mut e = vec![];
    const N: usize = 4;
    for t in tris {
        let [a, b, c] = t.map(Vec3::from);
        if (b - a).cross(c - a).normalize_or_zero().y < 0.2 {
            continue;
        }
        for i in 0..=N {
            for j in 0..=N - i {
                let q = a + (b - a) * (i as f32 / N as f32) + (c - a) * (j as f32 / N as f32);
                let s = coast.seaward(Vec2::new(q.x, q.z));
                let want = coast_height(s);
                let err = (q.y - want).abs();
                let (k, tol) = if s < 0.0 {
                    (0, COAST_TOL_NEAR)
                } else if s < COAST_SHALLOW_S {
                    (1, COAST_TOL_NEAR)
                } else {
                    (2, COAST_TOL_FAR)
                };
                max[k] = max[k].max(err);
                let below = s >= 8.0 && q.y < want - 1e-3;
                if (err > tol || below) && e.len() < 5 {
                    e.push(format!(
                        "{id}: bed at {q} (s = {s:.3}) is {:.4} m off the coast profile ({want:.4})",
                        q.y - want
                    ));
                }
            }
        }
    }
    (max, e)
}

/// The lane edges a centre piece is checked at: the tile's (`center_lanes`), or, while no tile
/// names the piece yet (the P3 rail pieces ahead of their Rail socket), the edges its own
/// `socket-lane-*` nodes declare. A piece with neither keeps the straight pair, edges 0 and 3.
fn joint_lanes(kit: &Kit, c: &PieceEntry) -> Vec<u8> {
    let declared = lane_socket_edges(kit, c);
    if center_tile(&c.id).is_none() && !declared.is_empty() {
        declared.iter().map(|&k| k as u8).collect()
    } else {
        center_lanes(&c.id)
    }
}

/// Every centre piece against the edge pieces it meets (`lane_joint_errors`: the one its tile
/// places on the lane, else every edge piece of the lane's kind that no tile lists explicitly), at
/// each of its lane edges (`joint_lanes`: the tile that names it as `center`, else its declared
/// lane sockets) that the tile's base does not cut. A centre that declares `socket-lane-*` nodes (house_pad's
/// driveway) must declare exactly those lane edges. Every lane-cut base is checked at its cut lanes.
fn check_center_edge_joint(kit: &Kit) -> Vec<String> {
    let mut e = vec![];
    for c in &kit.manifest.pieces {
        if c.kind == PieceKind::Base {
            e.extend(lane_joint_errors(kit, c, &cut_lanes(kit, c)));
            continue;
        }
        if c.kind != PieceKind::Center {
            continue;
        }
        let owned = base_cut_lanes(kit, &c.id);
        let lanes: Vec<u8> = joint_lanes(kit, c)
            .into_iter()
            .filter(|k| !owned.contains(k))
            .collect();
        let declared = lane_socket_edges(kit, c);
        let want: BTreeSet<u64> = lanes.iter().map(|&k| k as u64).collect();
        if !declared.is_empty() && declared != want {
            e.push(format!(
                "{}: socket-lane edges {declared:?} differ from the tile's lane edges {want:?}",
                c.id
            ));
        }
        e.extend(lane_joint_errors(kit, c, &lanes));
    }
    e
}

fn piece_stems(p: &PieceEntry) -> Vec<(Channel, String)> {
    p.maps.iter().map(|(c, s)| (*c, s.clone())).collect()
}

fn tileable_sets(p: &PieceEntry) -> BTreeSet<String> {
    p.slots
        .values()
        .filter_map(|s| s.tileable.clone())
        .collect()
}

/// The piece's KTX2 budget class: `budgets.class` in the `compress-report.json` beside its
/// provenance (owner ruling 2026-10-13). The report's `ktxMax` must match this crate's value.
fn budget_class(p: &PieceEntry) -> Result<BudgetClass, String> {
    let path = repo()
        .join(&p.provenance)
        .with_file_name("compress-report.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: compress report {}: {e}", p.id, path.display()))?;
    let v: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: compress report: {e}", p.id))?;
    let name = v["budgets"]["class"].as_str().unwrap_or_default();
    let class = BudgetClass::parse(name).ok_or_else(|| {
        format!(
            "{}: unknown budget class {name:?} in {}",
            p.id,
            path.display()
        )
    })?;
    if v["budgets"]["ktxMax"].as_u64() != Some(class.ktx_max()) {
        return Err(format!(
            "{}: compress report ktxMax {} != {} for class {name} (re-run kit-compress)",
            p.id,
            v["budgets"]["ktxMax"],
            class.ktx_max()
        ));
    }
    class_allowed(&p.id, p.kind, class)?;
    Ok(class)
}

/// A piece cannot declare itself into a bigger budget: `hero` is for hero and tree pieces only,
/// and `tileable` belongs to material sets, never to a piece.
fn class_allowed(id: &str, kind: PieceKind, class: BudgetClass) -> Result<(), String> {
    match (class, kind) {
        (BudgetClass::Piece, _) | (BudgetClass::Hero, PieceKind::Hero | PieceKind::Tree) => Ok(()),
        (BudgetClass::Hero, _) => Err(format!(
            "{id}: budget class hero is only for hero or tree pieces, not {kind:?}"
        )),
        (BudgetClass::Tileable, _) => Err(format!(
            "{id}: budget class tileable is for material sets, not pieces"
        )),
    }
}

/// Repo-relative paths every piece's provenance must hash: the GLB and each of its own maps in
/// BC7, ASTC and PNG. Tileable-set maps belong to the set, not the piece.
fn required_derived(kit: &Kit, p: &PieceEntry) -> Vec<String> {
    let rel = |f: String| {
        kit.root
            .join(f)
            .strip_prefix(repo())
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let mut out = vec![rel(p.glb.clone())];
    for stem in p.maps.values() {
        for fam in [TextureFamily::Bc7, TextureFamily::Astc, TextureFamily::Png] {
            out.push(rel(map_file(stem, fam)));
        }
    }
    out
}

/// One map stem in every family: present, KTX2 header color space / mips / zstd, PNG fallback.
/// Returns the KTX2 bytes per family (BC7, ASTC).
fn check_stem(kit: &Kit, id: &str, ch: Channel, stem: &str, e: &mut Vec<String>) -> [u64; 2] {
    let mut bytes_by_family = [0u64; 2];
    for (fi, fam) in [TextureFamily::Bc7, TextureFamily::Astc]
        .into_iter()
        .enumerate()
    {
        let path = kit.root.join(map_file(stem, fam));
        let Ok(bytes) = std::fs::read(&path) else {
            e.push(format!("{id}: missing {}", path.display()));
            continue;
        };
        bytes_by_family[fi] = bytes.len() as u64;
        let Some(info) = ktx2_info(&bytes) else {
            e.push(format!("{id}: {} is not KTX2", path.display()));
            continue;
        };
        if ktx2_is_srgb(info.vk_format) != Some(ch.is_srgb()) {
            e.push(format!(
                "{id}: {} vkFormat {} wrong color space for {} (R6)",
                path.display(),
                info.vk_format,
                ch.as_str()
            ));
        }
        if info.levels != full_mip_count(info.width, info.height)
            || info.width.max(info.height) > 2048
        {
            e.push(format!(
                "{id}: {} has {} levels at {}x{}",
                path.display(),
                info.levels,
                info.width,
                info.height
            ));
        }
        if info.supercompression != SUPERCOMPRESSION_ZSTD {
            e.push(format!(
                "{id}: {} is not zstd-supercompressed",
                path.display()
            ));
        }
    }
    let png = kit.root.join(map_file(stem, TextureFamily::Png));
    if !png.exists() {
        e.push(format!("{id}: missing PNG fallback {}", png.display()));
    }
    bytes_by_family
}

/// Textures with an explicit per-family limit for the piece's own maps (tests inject small ones).
fn texture_errors(kit: &Kit, p: &PieceEntry, piece_max: u64) -> Vec<String> {
    let mut e = vec![];
    let mut piece = [0u64; 2];
    for (ch, stem) in piece_stems(p) {
        let b = check_stem(kit, &p.id, ch, &stem, &mut e);
        piece = [piece[0] + b[0], piece[1] + b[1]];
    }
    for (fam, bytes) in ["Bc7", "Astc"].iter().zip(piece) {
        if bytes > piece_max {
            e.push(format!("{}: {fam} maps {bytes} B > {piece_max} (D3)", p.id));
        }
    }
    let set_max = BudgetClass::Tileable.ktx_max();
    for set in tileable_sets(p) {
        let mut sum = [0u64; 2];
        for (ch, stem) in &kit.manifest.materials[&set].maps {
            let b = check_stem(kit, &p.id, *ch, stem, &mut e);
            sum = [sum[0] + b[0], sum[1] + b[1]];
        }
        for (fam, bytes) in ["Bc7", "Astc"].iter().zip(sum) {
            if bytes > set_max {
                e.push(format!(
                    "{}: tileable set {set} {fam} {bytes} B > {set_max} (D3)",
                    p.id
                ));
            }
        }
    }
    e.sort();
    e.dedup();
    e
}

/// Every tileable set in `manifest.materials`, whether or not a piece slot references it, checked
/// per family against `set_max`, so `kit-material-provenance` never stamps an unchecked set.
fn material_texture_errors(kit: &Kit, set_max: u64) -> Vec<String> {
    let mut e = vec![];
    for (set, ts) in &kit.manifest.materials {
        let id = format!("material {set}");
        let mut sum = [0u64; 2];
        for (ch, stem) in &ts.maps {
            let b = check_stem(kit, &id, *ch, stem, &mut e);
            sum = [sum[0] + b[0], sum[1] + b[1]];
        }
        for (fam, bytes) in ["Bc7", "Astc"].iter().zip(sum) {
            if bytes > set_max {
                e.push(format!(
                    "{id}: tileable set {set} {fam} {bytes} B > {set_max} (D3)"
                ));
            }
        }
    }
    e
}

fn check_textures(kit: &Kit, p: &PieceEntry) -> Vec<String> {
    match budget_class(p) {
        Ok(class) => texture_errors(kit, p, class.ktx_max()),
        Err(err) => vec![err],
    }
}

fn sha(path: &Path) -> Option<String> {
    let b = std::fs::read(path).ok()?;
    Some(
        Sha256::digest(&b)
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect(),
    )
}

/// Every recorded encode, PNG included, carries the channel's transfer (R6). The PNG file has no
/// color space of its own, so this record is what the runtime's `is_srgb` must follow.
fn encode_errors(id: &str, encodes: &serde_json::Value) -> Vec<String> {
    let mut e = vec![];
    for t in encodes.as_array().into_iter().flatten() {
        let (ch, fam) = (
            t["channel"].as_str().unwrap_or_default(),
            t["family"].as_str().unwrap_or_default(),
        );
        let Some(channel) = Channel::parse(ch) else {
            e.push(format!("{id}: encode with unknown channel {ch:?}"));
            continue;
        };
        let want = if channel.is_srgb() { "srgb" } else { "linear" };
        if t["transfer"] != want {
            e.push(format!(
                "{id}: {ch} {fam} transfer {} != {want} (R6)",
                t["transfer"]
            ));
        }
        if fam != "png"
            && t["vkFormat"]
                .as_u64()
                .and_then(|vk| ktx2_is_srgb(vk as u32))
                != Some(channel.is_srgb())
        {
            e.push(format!(
                "{id}: {ch} {fam} vkFormat {} wrong color space (R6)",
                t["vkFormat"]
            ));
        }
    }
    e
}

/// The `_*.py` helpers beside each file named by any line that starts, after indentation, with
/// `import _x` or `from _x import` (nested imports included, relative ones not),
/// followed transitively from `generator`: the gate's mirror of `lib.export.generator_deps`, so a
/// provenance cannot omit a helper the generator uses. `lib/` is outside this scope (ADR 0002).
fn scanned_generator_deps(generator: &Path) -> Result<BTreeSet<String>, String> {
    let (mut seen, mut todo) = (BTreeSet::new(), vec![generator.to_path_buf()]);
    while let Some(src) = todo.pop() {
        let text = std::fs::read_to_string(&src).map_err(|e| format!("{}: {e}", src.display()))?;
        for line in text.lines().map(str::trim_start) {
            let names: Vec<&str> = if let Some(rest) = line.strip_prefix("import ") {
                rest.split(',')
                    .filter_map(|n| n.split_whitespace().next())
                    .collect()
            } else if let Some(rest) = line.strip_prefix("from ") {
                rest.split_whitespace().next().into_iter().collect()
            } else {
                continue;
            };
            for name in names {
                let module = name.split('.').next().unwrap_or_default();
                let dep = src.with_file_name(format!("{module}.py"));
                if module.starts_with('_') && dep.is_file() && seen.insert(repo_rel(&dep)) {
                    todo.push(dep);
                }
            }
        }
    }
    Ok(seen)
}

/// Generator provenance, mandatory for every piece and set: `generator` {path, sha256}
/// and `generatorDeps` [{path, sha256}] are present, the files exist, and `generatorDeps` lists
/// exactly the helpers the generator imports. A generator or helper edited since provenance is
/// printed as a warning, not an error: owner ruling 2026-10-19, "full edits are allowed even if it
/// breaks hash" (the piece is rebuilt and re-provenanced on its next revision).
fn generator_errors(id: &str, v: &serde_json::Value) -> Vec<String> {
    let (e, stale) = generator_check(id, v);
    for s in stale {
        eprintln!("warning: {s}");
    }
    e
}

/// `generator_errors`' (errors, stale-hash warnings).
fn generator_check(id: &str, v: &serde_json::Value) -> (Vec<String>, Vec<String>) {
    let (Some(gen_rel), Some(gen_sha)) = (
        v["generator"]["path"].as_str(),
        v["generator"]["sha256"].as_str(),
    ) else {
        return (
            vec![format!("{id}: provenance lacks generator {{path, sha256}}")],
            vec![],
        );
    };
    let (mut e, mut stale) = (vec![], vec![]);
    match sha(&repo().join(gen_rel)) {
        None => e.push(format!("{id}: generator {gen_rel} missing")),
        Some(h) if h != gen_sha => stale.push(format!(
            "{id}: generator {gen_rel} changed since provenance (stale; rebuild)"
        )),
        _ => {}
    }
    let Some(deps) = v["generatorDeps"].as_array() else {
        e.push(format!("{id}: provenance lacks generatorDeps"));
        return (e, stale);
    };
    let mut listed = BTreeSet::new();
    for d in deps {
        let rel = d["path"].as_str().unwrap_or_default();
        listed.insert(repo_rel(&repo().join(rel)));
        match sha(&repo().join(rel)) {
            None => e.push(format!("{id}: generator dep {rel} missing")),
            Some(h) if h != d["sha256"].as_str().unwrap_or_default() => stale.push(format!(
                "{id}: generator dep {rel} changed since provenance (stale; rebuild)"
            )),
            _ => {}
        }
    }
    match scanned_generator_deps(&repo().join(gen_rel)) {
        Err(err) => e.push(format!("{id}: {err}")),
        Ok(want) => {
            for d in want.difference(&listed) {
                e.push(format!("{id}: {gen_rel} imports {d}, not in generatorDeps"));
            }
            for d in listed.difference(&want) {
                e.push(format!(
                    "{id}: generatorDeps lists {d}, which {gen_rel} does not import"
                ));
            }
        }
    }
    (e, stale)
}

/// `route` is scripted or interactive. An interactive piece references its high-poly `.blend` in
/// the local store by SHA-256 (R1), and that hash must be the one its committed bake report baked
/// from (`bake.blend.sha256`), which CI can check without the gitignored file.
fn route_errors(id: &str, v: &serde_json::Value) -> Vec<String> {
    match v["route"].as_str() {
        Some("scripted") => vec![],
        Some("interactive") => {
            let b = &v["blendRef"];
            let key = b["key"].as_str().unwrap_or_default();
            let digest = b["sha256"].as_str().unwrap_or_default();
            let mut e = vec![];
            if b["store"] != "local:assets-source/blend"
                || key.is_empty()
                || key.starts_with('/')
                || key.split('/').any(|c| c == "..")
                || digest.len() != 64
                || !digest.bytes().all(|c| c.is_ascii_hexdigit())
                || b["bytes"].as_u64().unwrap_or(0) == 0
            {
                e.push(format!(
                    "{id}: interactive route needs blendRef {{store: \"local:assets-source/blend\", key (store-relative), sha256, bytes}} (R1), got {b}"
                ));
            } else if v["bake"]["blend"]["sha256"].as_str() != Some(digest) {
                e.push(format!(
                    "{id}: blendRef.sha256 differs from the bake report's blend.sha256 (baked from another .blend)"
                ));
            }
            e
        }
        other => vec![format!(
            "{id}: route {other:?} is not scripted or interactive"
        )],
    }
}

/// The bake report embedded in provenance may say `skipped: true` only with a `reason` (pieces whose
/// masks are analytic by design). Without one it is a `HEXW_SKIP_BAKE=1` draft build.
fn skipped_bake_errors(id: &str, v: &serde_json::Value) -> Vec<String> {
    let reason = v["bake"]["reason"].as_str().unwrap_or_default().trim();
    if v["bake"]["skipped"] == true && reason.is_empty() {
        vec![format!(
            "{id}: bake report is skipped with no reason, a HEXW_SKIP_BAKE=1 draft; rebuild without it (make kit-build PIECE={id}) before kit-compress and kit-provenance"
        )]
    } else {
        vec![]
    }
}

fn check_provenance(kit: &Kit, p: &PieceEntry) -> Vec<String> {
    let path = repo().join(&p.provenance);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return vec![format!(
            "{}: provenance missing at {}",
            p.id,
            path.display()
        )];
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(err) => return vec![format!("{}: provenance JSON: {err}", p.id)],
    };
    let mut e = vec![];
    for key in [
        "pieceId",
        "route",
        "authoringAgent",
        "blender",
        "toolVersions",
        "bake",
        "lods",
        "collider",
        "sockets",
        "pivot",
        "compression",
        "derivedFiles",
        "license",
        "validation",
    ] {
        if v.get(key).is_none() {
            e.push(format!("{}: provenance lacks {key}", p.id));
        }
    }
    if v["pieceId"] != p.id.as_str() {
        e.push(format!("{}: provenance pieceId is {}", p.id, v["pieceId"]));
    }
    e.extend(generator_errors(&p.id, &v));
    e.extend(route_errors(&p.id, &v));
    e.extend(skipped_bake_errors(&p.id, &v));
    if !authored_by_allowed_model(&v) {
        e.push(format!(
            "{}: authoringAgent.model must be one of {AUTHORING_MODELS:?} (R3)",
            p.id
        ));
    }
    if v["validation"]["pass"] != true {
        e.push(format!("{}: validation.pass is not true", p.id));
    }
    e.extend(encode_errors(&p.id, &v["compression"]["textureEncodes"]));
    // The provenance must record the class the maps were actually compressed under. A provenance
    // check, so `make kit-provenance` (which skips them until it writes) never needs an early write.
    // The committed bake report beside it too: a skip-bake rebuild overwrites it even when the
    // shipped files (and so the provenance hashes) come out unchanged.
    let bake = path.with_file_name("bake-report.json");
    if let Some(r) = std::fs::read_to_string(&bake)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        let id = format!("{} ({})", p.id, repo_rel(&bake));
        e.extend(skipped_bake_errors(&id, &serde_json::json!({ "bake": r })));
    }
    let report = path.with_file_name("compress-report.json");
    if let Some(r) = std::fs::read_to_string(&report)
        .ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
        && v["compression"]["budgets"]["class"] != r["budgets"]["class"]
    {
        e.push(format!(
            "{}: provenance budget class {} != compress report {} (re-run kit-provenance)",
            p.id, v["compression"]["budgets"]["class"], r["budgets"]["class"]
        ));
    }
    let listed: BTreeSet<&str> = v["derivedFiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["path"].as_str())
        .collect();
    for want in required_derived(kit, p) {
        if !listed.contains(want.as_str()) {
            e.push(format!("{}: {want} not in provenance derivedFiles", p.id));
        }
    }
    for f in v["derivedFiles"].as_array().into_iter().flatten() {
        let rel = f["path"].as_str().unwrap_or_default();
        match sha(&repo().join(rel)) {
            None => e.push(format!("{}: derived file {rel} missing", p.id)),
            Some(h) if h != f["sha256"].as_str().unwrap_or_default() => {
                e.push(format!("{}: {rel} changed since provenance (stale)", p.id))
            }
            _ => {}
        }
    }
    let refs = v["references"].as_array().cloned().unwrap_or_default();
    if kit.requires_refs && refs.is_empty() {
        e.push(format!(
            "{}: provenance has no references (R2: run kit-provenance with REFS=)",
            p.id
        ));
    }
    for r in &refs {
        let rel = r["path"].as_str().unwrap_or_default();
        if sha(&repo().join(rel)).as_deref() != r["sha256"].as_str() {
            e.push(format!("{}: reference {rel} missing or changed", p.id));
        }
    }
    let approved: BTreeSet<&str> = v["approvals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["gate"] == "reference")
        .flat_map(|a| a["approved"].as_array().into_iter().flatten())
        .filter_map(|x| x.as_str())
        .collect();
    if !refs.is_empty()
        && !refs
            .iter()
            .any(|r| approved.contains(r["path"].as_str().unwrap_or_default()))
    {
        e.push(format!(
            "{}: no owner reference approval covers its references (R2, S5)",
            p.id
        ));
    }
    e
}

/// Provenance of one tileable set, written by `kit-provenance.mjs <set> --material` at
/// `assets-source/kit/materials/<set>/provenance.json`.
/// Assumes the single repo kit (`assets/kit`): the path ignores `Kit::root`, so a second kit or
/// the fixture listing a tileable set would be checked against the repo's set provenance.
fn material_provenance_path(set: &str) -> PathBuf {
    repo().join(format!("assets-source/kit/materials/{set}/provenance.json"))
}

/// R3: the models allowed to author kit assets (`AUTHORING_MODELS` in scripts/assets/kit-provenance.mjs).
const AUTHORING_MODELS: [&str; 2] = ["claude-opus-5-5", "claude-opus-5-6"];

fn authored_by_allowed_model(v: &serde_json::Value) -> bool {
    v["authoringAgent"]["model"]
        .as_str()
        .is_some_and(|m| AUTHORING_MODELS.contains(&m))
}

/// A set's provenance: present, complete, validated, transfers per channel (R6), and every map
/// stem in BC7, ASTC and PNG listed in `derivedFiles` with a hash that matches the shipped file.
/// The generator and its helpers are re-hashed as for pieces (`generator_errors`).
fn check_material_provenance(kit: &Kit, set: &str, path: &Path) -> Vec<String> {
    let id = format!("material {set}");
    let Ok(text) = std::fs::read_to_string(path) else {
        return vec![format!("{id}: provenance missing at {}", path.display())];
    };
    let v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(err) => return vec![format!("{id}: provenance JSON: {err}")],
    };
    let mut e = vec![];
    for key in [
        "setId",
        "generator",
        "authoringAgent",
        "blender",
        "toolVersions",
        "bake",
        "bakeReport",
        "compressReport",
        "compression",
        "derivedFiles",
        "license",
        "validation",
    ] {
        if v.get(key).is_none() {
            e.push(format!("{id}: provenance lacks {key}"));
        }
    }
    if v["setId"] != set {
        e.push(format!("{id}: provenance setId is {}", v["setId"]));
    }
    e.extend(generator_errors(&id, &v));
    if !authored_by_allowed_model(&v) {
        e.push(format!(
            "{id}: authoringAgent.model must be one of {AUTHORING_MODELS:?} (R3)"
        ));
    }
    if v["validation"]["pass"] != true {
        e.push(format!("{id}: validation.pass is not true"));
    }
    e.extend(encode_errors(&id, &v["compression"]["textureEncodes"]));
    let listed: BTreeSet<&str> = v["derivedFiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["path"].as_str())
        .collect();
    if let Some(ts) = kit.manifest.materials.get(set) {
        for stem in ts.maps.values() {
            for fam in [TextureFamily::Bc7, TextureFamily::Astc, TextureFamily::Png] {
                let want = repo_rel(&kit.root.join(map_file(stem, fam)));
                if !listed.contains(want.as_str()) {
                    e.push(format!("{id}: {want} not in provenance derivedFiles"));
                }
            }
        }
    }
    for f in v["derivedFiles"].as_array().into_iter().flatten() {
        let rel = f["path"].as_str().unwrap_or_default();
        match sha(&repo().join(rel)) {
            None => e.push(format!("{id}: derived file {rel} missing")),
            Some(h) if h != f["sha256"].as_str().unwrap_or_default() => {
                e.push(format!("{id}: {rel} changed since provenance (stale)"))
            }
            _ => {}
        }
    }
    e
}

/// Repo-relative path, or the absolute path for files outside the repo (scratch kits in tests).
fn repo_rel(p: &Path) -> String {
    p.strip_prefix(repo())
        .unwrap_or(p)
        .to_string_lossy()
        .into_owned()
}

/// Loads every piece through `kit://` (MeshoptGlbReader) and bevy_gltf, then checks names/extras.
fn check_bevy(kit: &Kit) -> Vec<String> {
    if kit.manifest.pieces.is_empty() {
        return vec![];
    }
    let mut app = App::new();
    hex_assets::bevy::register_kit_source(&mut app, kit.root.to_string_lossy().into_owned());
    app.add_plugins((
        TaskPoolPlugin::default(),
        AssetPlugin::default(),
        WorldSerializationPlugin,
        MeshPlugin,
        GltfPlugin::default(),
    ));
    app.finish();
    app.cleanup();
    let server = app.world().resource::<AssetServer>().clone();
    let handles: Vec<(String, Handle<Gltf>)> = kit
        .manifest
        .pieces
        .iter()
        .map(|p| (p.id.clone(), server.load(format!("kit://{}", p.glb))))
        .collect();
    let mut e = vec![];
    for _ in 0..10_000 {
        app.update();
        let states: Vec<_> = handles
            .iter()
            .map(|(_, h)| server.get_load_state(h.id()))
            .collect();
        if states
            .iter()
            .all(|s| matches!(s, Some(LoadState::Loaded) | Some(LoadState::Failed(_))))
        {
            break;
        }
    }
    let gltfs = app.world().resource::<Assets<Gltf>>();
    let nodes = app.world().resource::<Assets<GltfNode>>();
    for ((id, h), p) in handles.iter().zip(&kit.manifest.pieces) {
        match server.get_load_state(h.id()) {
            Some(LoadState::Failed(err)) => {
                e.push(format!("{id}: bevy_gltf load failed: {err}"));
                continue;
            }
            Some(LoadState::Loaded) => {}
            other => {
                e.push(format!("{id}: not loaded ({other:?})"));
                continue;
            }
        }
        let g = gltfs.get(h).unwrap();
        for want in [
            id.clone(),
            format!("{id}_lod0"),
            format!("{id}_lod1"),
            format!("{id}_lod2"),
            format!("{id}_collider"),
        ] {
            let absent = LOD2_ABSENT.contains(&id.as_str()) && want == format!("{id}_lod2");
            if !absent && !g.named_nodes.contains_key(want.as_str()) {
                e.push(format!("{id}: bevy node {want} missing"));
            }
        }
        for lod in 0..3 {
            if lod == 2 && LOD2_ABSENT.contains(&id.as_str()) {
                continue;
            }
            if !g.named_meshes.contains_key(lod_mesh_name(id, lod).as_str()) {
                e.push(format!(
                    "{id}: bevy mesh {id}_lod{lod} missing (runtime looks meshes up by name)"
                ));
            }
        }
        // A rotor (PRD §7.2): the runtime spins node `<id>_rotor_lod<n>` (its transform, then local
        // X) and draws its mesh, so each node must carry that mesh and say what it is.
        if (0..3).any(|lod| {
            g.named_nodes
                .contains_key(rotor_mesh_name(id, lod).as_str())
        }) {
            for lod in 0..3 {
                let name = rotor_mesh_name(id, lod);
                let Some(n) = g.named_nodes.get(name.as_str()).and_then(|h| nodes.get(h)) else {
                    e.push(format!(
                        "{id}: bevy node {name} missing (a rotor is in every LOD)"
                    ));
                    continue;
                };
                if n.mesh.is_none() || n.mesh.as_ref() != g.named_meshes.get(name.as_str()) {
                    e.push(format!("{id}: bevy node {name} does not carry mesh {name}"));
                }
                let kind = n
                    .extras
                    .as_ref()
                    .and_then(|x| serde_json::from_str::<serde_json::Value>(&x.value).ok())
                    .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_owned));
                if kind.as_deref() != Some("rotor") {
                    e.push(format!(
                        "{id}: {name} extras.kind is {kind:?}, not \"rotor\""
                    ));
                }
            }
        }
        for (name, nh) in &g.named_nodes {
            if name.starts_with("socket-lane-")
                || name.starts_with("socket-lip-")
                || name.starts_with("anchor-prop-")
                || name.starts_with("anchor-park-")
            {
                let ok = nodes
                    .get(nh)
                    .and_then(|n| n.extras.as_ref())
                    .and_then(|x| serde_json::from_str::<serde_json::Value>(&x.value).ok())
                    .is_some_and(|v| v.get("kind").is_some());
                if !ok {
                    e.push(format!("{id}: {name} has no extras.kind through bevy_gltf"));
                }
            }
        }
        if p.kind == PieceKind::Edge && !g.named_nodes.keys().any(|k| k.starts_with("socket-lane-"))
        {
            e.push(format!("{id}: edge piece without socket-lane-*"));
        }
    }
    e
}

#[test]
fn manifests_parse() {
    assert!(
        !kits()[0].manifest.pieces.is_empty(),
        "fixture manifest must hold the fixture piece"
    );
}

/// Streaming packs (PRD §10, §15 P2): the runtime manifest names a pack on every piece and set
/// (the parser's core default is for the gate fixtures only), core holds everything the start tile
/// draws, and a hero-class piece (full-detail maps) never loads before the first interaction.
#[test]
fn packs_declared_core_draws_the_start_tile_and_heroes_stream() {
    let mut e = vec![];
    let path = repo().join("assets/kit/manifest.json");
    let raw: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    for (id, s) in raw["materials"].as_object().unwrap() {
        if !s["pack"].is_string() {
            e.push(format!("material set {id}: no \"pack\""));
        }
    }
    for p in raw["pieces"].as_array().unwrap() {
        if !p["pack"].is_string() {
            e.push(format!("piece {}: no \"pack\"", p["id"]));
        }
    }
    let kit = kits().pop().unwrap();
    let m = &kit.manifest;
    let catalog = hex_core::TileCatalog::builtin().unwrap();
    let start = catalog.get(hex_core::START_TILE).unwrap();
    for r in start.kit_refs(catalog.sockets()) {
        // Scatter props are not drawn in play yet (play.rs spawns `props.hero` only).
        if start.props.scatter.iter().any(|s| s.piece.as_str() == r) {
            continue;
        }
        match m.piece_pack(r) {
            Some(CORE_PACK) | None => {}
            Some(k) => e.push(format!(
                "start tile {} draws {} from pack {k}; it must be core",
                start.id, r
            )),
        }
    }
    if m.packs().first() != Some(&CORE_PACK) {
        e.push(format!("no core pack: {:?}", m.packs()));
    }
    for p in &m.pieces {
        match budget_class(p) {
            Ok(BudgetClass::Hero) if p.pack() == CORE_PACK => e.push(format!(
                "{}: budget class hero in pack core; hero assets stream after the first interaction",
                p.id
            )),
            Ok(_) => {}
            Err(err) => e.push(err),
        }
    }
    fail(e);
}

#[test]
fn geometry_budgets_lods_sockets_border() {
    let mut e = vec![];
    for k in kits() {
        for p in &k.manifest.pieces {
            e.extend(check_geometry(&k, p));
            e.extend(check_edge_profile(&k, p));
        }
        e.extend(check_center_edge_joint(&k));
        e.extend(check_coast_seams(&k));
    }
    fail(e);
}

/// Plan Task 17: every fall face meets the upper channel, the lower bank and the column plane in
/// every LOD, carries one lip socket per tier and keeps the 4k / 50% / 15% LOD budgets.
#[test]
fn waterfall_faces_meet_the_channel_and_the_column() {
    fail(
        WATERFALL_PIECES
            .iter()
            .flat_map(|&(id, drop)| check_waterfall_face(id, drop))
            .collect(),
    );
}

/// Largest distance (m) between a fall face's lip socket, placed as play places the piece, and its
/// tier's lip on the runtime sheet.
const FACE_SHEET_TOL: f32 = 0.05;

/// Play draws each fall face where its water falls (Task 19): for every drop and several upper
/// rotations and fall edges, each lip socket of `waterfall_l<drop>`, under the upper tile's rest
/// transform and `fall_face_local`, lies within 5 cm of its tier's lip on `sheet_mesh` (at the
/// lane's centre: the top tier's lip row, and for a tier below a ledge its arc's top over the nose,
/// [`NOSE_OVER`] behind and above its lip).
#[test]
fn fall_face_lips_meet_the_runtime_sheet() {
    let Some(kit) = kits().into_iter().find(|k| k.requires_refs) else {
        panic!("no real kit");
    };
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    let mut e = vec![];
    for (piece, drop) in WATERFALL_PIECES {
        let p = kit.manifest.pieces.iter().find(|p| p.id == piece).unwrap();
        let (doc, _, _) = plain(&kit, p).unwrap();
        let world = world_matrices(&doc);
        let mut sockets: Vec<(String, Vec3)> = doc
            .nodes()
            .filter_map(|n| {
                let name = n.name()?.strip_prefix("socket-lip-")?.to_owned();
                let t = world[n.index()][3];
                Some((name, Vec3::new(t[0], t[1], t[2])))
            })
            .collect();
        sockets.sort_by(|a, b| a.0.cmp(&b.0));
        for (rotation, local) in [(0u8, 0u8), (2, 3), (5, 0), (1, 3)] {
            let edge = (local + rotation) % 6;
            let up = hex_core::Axial::new(1, -1);
            let upper = PlayTile {
                cell: up,
                tile: "river_straight".into(),
                rotation,
                level: drop,
            };
            let lower = PlayTile {
                cell: up.neighbor(edge),
                level: 0,
                ..upper.clone()
            };
            let lay = layout(&[upper.clone(), lower], &catalog, |_| true);
            let cw = &lay[&up];
            let Some(&fall) = cw.falls.iter().find(|f| f.upper && f.edge == edge) else {
                e.push(format!("{piece} r{rotation} edge {edge}: no fall"));
                continue;
            };
            let (pos, uv, _) = sheet_mesh(cw, fall);
            let [cx, cz] = up.to_world(hex_core::HEX_RADIUS);
            let centre: Vec<(Vec3, f32)> = pos
                .iter()
                .zip(&uv)
                .filter(|(_, u)| u[0].abs() < 1e-4)
                .map(|(p, u)| {
                    let below = u[1] - hex_play::water::SHEET_TAG;
                    (Vec3::new(p[0] + cx, p[1], p[2] + cz), below)
                })
                .collect();
            let top = centre[0].0;
            let Some(&(foot, _)) = centre
                .iter()
                .find(|(_, b)| (b - hex_core::LEVEL_STEP).abs() < 1e-4)
            else {
                e.push(format!("{piece} r{rotation} edge {edge}: no foot"));
                continue;
            };
            let out = (foot - top).with_y(0.0).normalize();
            let (back, up) = NOSE_OVER;
            let lips: Vec<Vec3> = std::iter::once(top)
                .chain(
                    centre
                        .iter()
                        .filter(|(_, b)| (b + up).abs() < 1e-4)
                        .map(|(p, _)| *p + out * back - Vec3::Y * up),
                )
                .collect();
            if lips.len() != sockets.len() {
                e.push(format!(
                    "{piece} r{rotation} edge {edge}: {} sheet lips, {} sockets",
                    lips.len(),
                    sockets.len()
                ));
                continue;
            }
            let at = tile_rest(&upper) * fall_face_local(rotation, edge);
            for ((name, s), want) in sockets.iter().zip(&lips) {
                let got = at.transform_point(*s);
                if got.distance(*want) > FACE_SHEET_TOL {
                    e.push(format!(
                        "{piece} r{rotation} edge {edge}: socket-lip-{name} at {got:?}, the sheet's lip at {want:?}"
                    ));
                }
            }
        }
    }
    fail(e);
}

/// F1 (in-engine review 2026-12-02, owner WF-Q8 2026-12-03): every tier above another breaks on
/// the ledge below, never on that ledge's lip edge to edge with the next sheet, and the next tier
/// comes out of that shelf's rock and runs over it as shelf water ([`SHELF_PATH`], [`NOSE_OVER`]):
/// its first row inside the rock, the rest at most [`SHELF_WATER`] above it, so no tier below a
/// ledge shows a top edge. Placed as play places it (the upper tile's
/// rest transform and `fall_face_local`), each foot vertex of `sheet_mesh` (one level under its
/// tier's lip) stands over the LOD0 rock of `waterfall_l<drop>`: at most [`SHELF_SINK_MAX`] under
/// the topmost near-level rock surface within a metre of it, and never above it, so the shelf hides
/// the foot.
#[test]
fn upper_tiers_land_on_the_ledge_shelf_below() {
    const SHELF_SINK_MAX: f32 = 0.4;
    const SHELF_WATER: f32 = 0.25;
    let Some(kit) = kits().into_iter().find(|k| k.requires_refs) else {
        panic!("no real kit");
    };
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    let mut e = vec![];
    let mut checked = 0;
    for (piece, drop) in WATERFALL_PIECES.into_iter().filter(|&(_, d)| d > 1) {
        let p = kit.manifest.pieces.iter().find(|p| p.id == piece).unwrap();
        let (doc, buffers, _) = plain(&kit, p).unwrap();
        let lod0 = face_mesh(
            &mesh_named(&doc, &lod_mesh_name(piece, 0)).expect("LOD0"),
            &buffers,
        );
        for (rotation, local) in [(0u8, 0u8), (2, 3)] {
            let edge = (local + rotation) % 6;
            let up = hex_core::Axial::new(1, -1);
            let upper = PlayTile {
                cell: up,
                tile: "river_straight".into(),
                rotation,
                level: drop,
            };
            let lower = PlayTile {
                cell: up.neighbor(edge),
                level: 0,
                ..upper.clone()
            };
            let at = tile_rest(&upper) * fall_face_local(rotation, edge);
            let rock: Vec<[Vec3; 3]> = lod0
                .idx
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| at.transform_point(Vec3::from(lod0.pos[i as usize]))))
                .filter(|[a, b, c]| (*b - *a).cross(*c - *a).normalize_or_zero().y.abs() > 0.3)
                .collect();
            let lay = layout(&[upper.clone(), lower], &catalog, |_| true);
            let cw = &lay[&up];
            let fall = *cw.falls.iter().find(|f| f.upper && f.edge == edge).unwrap();
            let (pos, uv, _) = sheet_mesh(cw, fall);
            let [cx, cz] = up.to_world(hex_core::HEX_RADIUS);
            let pool_y = WATER_Y;
            let rock_top = |p: Vec3| {
                rock.iter()
                    .filter_map(|&[a, b, c]| {
                        let d = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
                        let s = ((p.x - a.x) * (c.z - a.z) - (c.x - a.x) * (p.z - a.z)) / d;
                        let t = ((b.x - a.x) * (p.z - a.z) - (p.x - a.x) * (b.z - a.z)) / d;
                        (s >= -1e-5 && t >= -1e-5 && s + t <= 1.0 + 1e-5)
                            .then_some(a.y + s * (b.y - a.y) + t * (c.y - a.y))
                    })
                    .filter(|y| (y - p.y).abs() < 1.0)
                    .fold(None, |m: Option<f32>, y| Some(m.map_or(y, |m| m.max(y))))
            };
            let top_y = pos.iter().fold(f32::MIN, |m, q| m.max(q[1]));
            for (q, u) in pos.iter().zip(&uv) {
                let below = u[1] - hex_play::water::SHEET_TAG;
                let p = Vec3::new(q[0] + cx, q[1], q[2] + cz);
                if (below - hex_core::LEVEL_STEP).abs() < 1e-4 && q[1] > pool_y + 1.0 {
                    checked += 1;
                    match rock_top(p) {
                        None => e.push(format!(
                            "{piece} r{rotation}: no rock under the foot at {p}"
                        )),
                        Some(y) if p.y > y + 0.02 || p.y < y - SHELF_SINK_MAX => e.push(format!(
                            "{piece} r{rotation}: foot at {p}, the shelf at y {y:.3}"
                        )),
                        Some(_) => {}
                    }
                }
                // A tier below a ledge, over the sheet span: its first shelf row is buried in the
                // shelf rock, its other shelf rows and the top of its arc over the nose lie on the
                // shelf's water, within SHELF_WATER of the rock.
                let buried = (below + SHELF_PATH[0].1).abs() < 1e-4;
                let shelf = buried || below < -NOSE_OVER.1 + 1e-4;
                if q[1] > top_y - 1.0 || !shelf || u[0].abs() > 3.5 {
                    continue;
                }
                checked += 1;
                match rock_top(p) {
                    None => e.push(format!("{piece} r{rotation}: no rock under the shelf water at {p}")),
                    Some(y) if buried && p.y > y - 0.01 => e.push(format!(
                        "{piece} r{rotation}: shelf water's back row at {p} stands out of the rock at y {y:.3}"
                    )),
                    Some(y) if !buried && (p.y < y + 0.02 || p.y > y + SHELF_WATER) => e.push(format!(
                        "{piece} r{rotation}: shelf water at {p}, {:.3} m over the rock at y {y:.3}",
                        p.y - y
                    )),
                    Some(_) => {}
                }
            }
        }
    }
    assert!(checked > 0, "no tier landing or shelf water was checked");
    fail(e);
}

/// A synthetic fall face of `drop` levels: columns at the river seam's profile offsets and the
/// side ends, rows every 0.5 m down the column and one through each ledge's lip, the interior
/// bulging out of the border plane, each ledge's lip vertex out at its tier's set-out, and one lip
/// socket per tier where the tier contract puts it.
fn synthetic_face(drop: u8) -> (FaceMesh, Vec<Lip>) {
    let fall = f32::from(drop) * hex_core::LEVEL_STEP;
    let mut zs: Vec<f32> = (-14..=14).map(|i| 6.83 * i as f32 / 14.0).collect();
    zs.insert(0, -WATERFALL_HALF_W);
    zs.push(WATERFALL_HALF_W);
    let steps = (fall / 0.5) as u32;
    let ledge_d = |k: u8| river_height(0.0) - waterfall_lip(k)[1];
    let mut ds: Vec<f32> = (0..=steps)
        .map(|r| fall * r as f32 / steps as f32)
        .collect();
    ds.extend((1..drop).map(ledge_d));
    ds.sort_by(f32::total_cmp);
    let rows = ds.len() as u32 - 1;
    let mut pos = vec![];
    for (r, &d) in ds.iter().enumerate() {
        for &z in &zs {
            let edge = r == 0 || r as u32 == rows || z.abs() == WATERFALL_HALF_W;
            let ledge = (1..drop).find(|&k| z == 0.0 && (d - ledge_d(k)).abs() < 1e-6);
            let bulge = match ledge {
                _ if edge => 0.0,
                Some(k) => waterfall_lip(k)[0] - APOTHEM,
                None => 0.05 + 0.4 * (1.0 - (z / WATERFALL_HALF_W).powi(2)),
            };
            pos.push([APOTHEM + bulge, river_height(z.abs()) - d, z]);
        }
    }
    let n = zs.len() as u32;
    let mut idx = vec![];
    for r in 0..rows {
        for c in 0..n - 1 {
            let a = r * n + c;
            idx.extend([a, a + n, a + 1, a + 1, a + n, a + n + 1]);
        }
    }
    let lips = (0..drop)
        .map(|k| Lip {
            name: format!("socket-lip-{k}"),
            at: waterfall_lip(k),
            extras: serde_json::json!({"kind": "lip", "tier": k, "width": 8.0, "normal": [1.0, 0.0, 0.0]}),
        })
        .collect();
    (FaceMesh { pos, idx }, lips)
}

/// The fall-face gate passes the analytic face and catches a face 0.2 m off the channel, one stood
/// out of the column plane, a LOD whose perimeter moved, a missing lip and a lip off the tier
/// contract.
#[test]
fn gate_catches_a_waterfall_face_off_the_channel() {
    for drop in 1..=3 {
        let (m, lips) = synthetic_face(drop);
        let three = |m: &FaceMesh| vec![Some(m.clone()), Some(m.clone()), Some(m.clone())];
        let e = waterfall_face_errors("w", drop, &three(&m), &lips);
        assert!(e.is_empty(), "drop {drop}: the analytic face passes: {e:?}");
        let mut low = m.clone();
        low.pos.iter_mut().for_each(|p| p[1] -= 0.2);
        let e = waterfall_face_errors("w", drop, &three(&low), &lips);
        assert!(
            e.iter()
                .any(|m| m.contains("neither the upper channel profile")),
            "drop {drop}: {e:?}"
        );
        let mut out = m.clone();
        out.pos.iter_mut().for_each(|p| p[0] += 0.2);
        let e = waterfall_face_errors("w", drop, &three(&out), &lips);
        assert!(
            e.iter().any(|m| m.contains("off the border plane")),
            "{e:?}"
        );
        let mut moved = m.clone();
        moved.pos[0][1] -= 0.01;
        let e = waterfall_face_errors(
            "w",
            drop,
            &[Some(m.clone()), Some(moved), Some(m.clone())],
            &lips,
        );
        assert!(
            e.iter().any(|m| m.contains("LOD1 perimeter differs")),
            "{e:?}"
        );
        let e = waterfall_face_errors("w", drop, &three(&m), &lips[1..]);
        assert!(e.iter().any(|m| m.contains("lip sockets")), "{e:?}");
        let mut off = lips;
        off[usize::from(drop) - 1].at[0] += 0.1;
        let e = waterfall_face_errors("w", drop, &three(&m), &off);
        assert!(e.iter().any(|m| m.contains("tier contract")), "{e:?}");
    }
}

/// Every coast base carries the same extra beach-edge ring samples, so each legal beach seam
/// (straight, headland and bay in any pairing) meets vertex for vertex (contract §6).
fn check_coast_seams(kit: &Kit) -> Vec<String> {
    let mut seen: Vec<(String, Vec<f32>)> = vec![];
    for p in &kit.manifest.pieces {
        let Some(coast) = (p.kind == PieceKind::Base)
            .then(|| coast_of_base(&p.id))
            .flatten()
        else {
            continue;
        };
        let Ok((doc, buffers, _)) = plain(kit, p) else {
            continue;
        };
        let Some(m) = mesh_named(&doc, &format!("{}_lod0", p.id)) else {
            continue;
        };
        let ring = border_ring_any(&positions(&m, &buffers));
        seen.push((p.id.clone(), coast_ring_errors(&p.id, &coast, &ring).1));
    }
    let mut e = vec![];
    if let Some((first, s0)) = seen.first() {
        for (id, s) in &seen[1..] {
            if s.len() != s0.len() || s.iter().zip(s0).any(|(a, b)| (a - b).abs() > 1e-3) {
                e.push(format!(
                    "{id}: beach-edge ring samples {s:?} differ from {first}'s {s0:?}"
                ));
            }
        }
    }
    e
}

#[test]
fn coast_bases_are_held_to_the_coast_profile() {
    let catalog = hex_core::TileCatalog::builtin().unwrap();
    let beach = Coastline::of(catalog.get("beach").unwrap(), 0).unwrap();
    assert!(matches!(
        coast_of_base("beach_outer_base"),
        Some(Coastline::Arc {
            land_inside: true,
            ..
        })
    ));
    assert!(coast_of_base("meadow_base").is_none());
    // The river mouths' bases are held to the mouth bed (`mouth_base_errors`), and their beach
    // edges still join `check_coast_seams`.
    for id in ["river_mouth_base", "river_mouth_l_base"] {
        let m = mouth_of_base(id).unwrap_or_else(|| panic!("{id}: no mouth"));
        assert_eq!(Some(m.coast), coast_of_base(id), "{id}");
        assert!((m.height(Vec2::ZERO) - (-1.9773)).abs() < 2e-3, "{id}");
    }
    assert!(
        mouth_of_base("beach_base").is_none() && mouth_of_base("river_straight_base").is_none()
    );
    // A ring point on the profile passes; one 5 cm off, or with a +Y normal on the slope, fails.
    let s = |x: f32, z: f32| beach.seaward(Vec2::new(x, z));
    let mid = [
        APOTHEM * (120f32).to_radians().cos(),
        APOTHEM * (120f32).to_radians().sin(),
    ];
    let dir = Vec2::new(-(120f32).to_radians().sin(), (120f32).to_radians().cos());
    let at = |o: f32| {
        let p = Vec2::from(mid) + dir * o;
        let n = coast_normal(&beach, p.x, p.y);
        ([p.x, coast_height(s(p.x, p.y)), p.y], n.to_array())
    };
    let good: Vec<_> = (-4..=4).map(|i| at(i as f32 * 0.5)).collect();
    let errs = |r: &[([f32; 3], [f32; 3])]| coast_ring_errors("b", &beach, r).0;
    assert!(
        errs(&good)
            .iter()
            .all(|m| m.contains("lattice ring vertex")),
        "{:?}",
        errs(&good)
    );
    let mut raised = good.clone();
    raised[2].0[1] += 0.05;
    assert!(
        errs(&raised)
            .iter()
            .any(|m| m.contains("off the coast profile"))
    );
    let mut flat = good.clone();
    flat[2].1 = [0.0, 1.0, 0.0];
    assert!(errs(&flat).iter().any(|m| m.contains("bed normal")));
    // A face on the drop 5 cm off the profile fails; on the profile it passes.
    let tri = |dy: f32| {
        let q = |x: f32, z: f32| [x, coast_height(s(x, z)) + dy, z];
        // Seaward is +x (cos 30, sin 30); a small triangle around s = 5.5.
        let c = Vec2::new(30f32.to_radians().cos(), 30f32.to_radians().sin()) * 5.5;
        [q(c.x, c.y), q(c.x, c.y + 0.08), q(c.x + 0.08, c.y)]
    };
    let ok = coast_profile_errors("t", &beach, &[tri(0.0)]);
    assert!(ok.1.is_empty(), "{:?}", ok.1);
    let off = coast_profile_errors("t", &beach, &[tri(0.05)]);
    assert!(!off.1.is_empty() && off.0[1] > 0.04);
}

#[test]
fn ktx2_color_space_mips_and_budgets() {
    let mut e = vec![];
    for k in kits() {
        for p in &k.manifest.pieces {
            e.extend(check_textures(&k, p));
        }
        e.extend(material_texture_errors(&k, BudgetClass::Tileable.ktx_max()));
    }
    fail(e);
}

#[test]
fn provenance_complete_and_hashes_match() {
    let mut e = vec![];
    for k in kits() {
        for p in &k.manifest.pieces {
            e.extend(check_provenance(&k, p));
        }
    }
    fail(e);
}

/// Every tileable set a manifest lists has complete provenance whose hashes match the shipped files.
#[test]
fn material_provenance_complete_and_hashes_match() {
    let mut e = vec![];
    for k in kits() {
        for set in k.manifest.materials.keys() {
            e.extend(check_material_provenance(
                &k,
                set,
                &material_provenance_path(set),
            ));
        }
    }
    fail(e);
}

#[test]
fn bevy_gltf_reimport_names_and_extras() {
    let mut e = vec![];
    for k in kits() {
        e.extend(check_bevy(&k));
    }
    fail(e);
}

/// S33: the JS compress step and this gate use the same numbers (`scripts/assets/kit-lib.mjs`).
#[test]
fn budgets_match_kit_lib() {
    let js = std::fs::read_to_string(repo().join("scripts/assets/kit-lib.mjs")).unwrap();
    let object = |name: &str| -> String {
        let start = js
            .find(&format!("export const {name} = {{"))
            .unwrap_or_else(|| panic!("{name} not found in kit-lib.mjs"));
        let body = &js[start..];
        body[body.find('{').unwrap()..body.find(';').unwrap()].replace('_', "")
    };
    let num = |src: &str, key: &str| -> u64 {
        let at = src
            .find(&format!("{key}:"))
            .unwrap_or_else(|| panic!("{key} missing in {src}"));
        src[at + key.len() + 1..]
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap()
    };
    let budgets = object("KTX_BUDGETS");
    for (class, bytes) in KTX_BUDGETS {
        assert_eq!(
            num(&budgets, class.as_str()),
            bytes,
            "KTX_BUDGETS.{}",
            class.as_str()
        );
    }
    assert_eq!(
        budgets.matches(':').count(),
        KTX_BUDGETS.len(),
        "kit-lib.mjs KTX_BUDGETS has a class the gate lacks: {budgets}"
    );
    let glb = js
        .split("export const GLB_MAX = ")
        .nth(1)
        .unwrap()
        .replace('_', "");
    assert_eq!(num(&format!("x:{glb}"), "x"), GLB_MAX_BYTES);
    let vk = object("VK");
    let (bc7, astc) = vk.split_at(vk.find("astc").unwrap());
    assert_eq!(
        (num(bc7, "srgb"), num(bc7, "linear")),
        (VK_BC7_SRGB as u64, VK_BC7_UNORM as u64)
    );
    assert_eq!(
        (num(astc, "srgb"), num(astc, "linear")),
        (VK_ASTC_4X4_SRGB as u64, VK_ASTC_4X4_UNORM as u64)
    );
}

/// Generators size their LODs from `scripts/blender/lib/budgets.py`; it must carry the gate's numbers.
#[test]
fn budgets_match_blender_lib() {
    let py = std::fs::read_to_string(repo().join("scripts/blender/lib/budgets.py")).unwrap();
    let value = |name: &str| -> String {
        let line = py
            .lines()
            .find(|l| l.starts_with(&format!("{name} = ")))
            .unwrap_or_else(|| panic!("{name} not found in budgets.py"));
        line[name.len() + 3..].trim().to_string()
    };
    let float = |name: &str| value(name).parse::<f32>().unwrap();
    assert_eq!(float("LOD1_MAX_RATIO"), LOD1_MAX_RATIO);
    assert_eq!(float("LOD2_MAX_RATIO"), LOD2_MAX_RATIO);
    assert_eq!(float("LANE_CUT_LOD2_MAX_RATIO"), LANE_CUT_LOD2_MAX_RATIO);
    assert_eq!(float("COAST_ARC_LOD2_MAX_RATIO"), COAST_ARC_LOD2_MAX_RATIO);
    assert_eq!(
        value("RIVER_DRESSING_LOD0_MAX").parse::<usize>().unwrap(),
        RIVER_DRESSING_LOD0_MAX
    );
    assert_eq!(
        value("OPEN_PORTAL_LOD0_MAX").parse::<usize>().unwrap(),
        OPEN_PORTAL_LOD0_MAX
    );
    assert_eq!(value("OPEN_PORTAL_PROPS"), "(\"rail_tunnel_portal\",)");
    assert_eq!(OPEN_PORTAL_PROPS, ["rail_tunnel_portal"]);
    assert_eq!(
        value("WILLOW_LOD0_MAX").parse::<usize>().unwrap(),
        WILLOW_LOD0_MAX
    );
    assert_eq!(
        value("WILLOW_PROPS"),
        "(\"tree_willow\", \"tree_willow_b\")"
    );
    assert_eq!(WILLOW_PROPS, ["tree_willow", "tree_willow_b"]);
    assert_eq!(
        value("PERSON_LOD0_MAX").parse::<usize>().unwrap(),
        PERSON_LOD0_MAX
    );
    assert_eq!(
        value("WATERFALL_LOD0_MAX").parse::<usize>().unwrap(),
        WATERFALL_LOD0_MAX
    );
    assert_eq!(
        value("WATERFALL_PROPS"),
        "(\"waterfall_l1\", \"waterfall_l2\", \"waterfall_l3\")"
    );
    assert_eq!(
        WATERFALL_PIECES.map(|(id, _)| id),
        ["waterfall_l1", "waterfall_l2", "waterfall_l3"]
    );
    let lod0 = value("LOD0_MAX");
    for (name, kind) in [
        ("base", PieceKind::Base),
        ("edge", PieceKind::Edge),
        ("center", PieceKind::Center),
        ("hero", PieceKind::Hero),
        ("prop", PieceKind::Prop),
        ("tree", PieceKind::Tree),
    ] {
        let at = lod0
            .find(&format!("\"{name}\": "))
            .unwrap_or_else(|| panic!("LOD0_MAX lacks {name}: {lod0}"));
        let n: usize = lod0[at + name.len() + 4..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .unwrap();
        assert_eq!(n, kind.lod0_budget(), "LOD0_MAX[{name}]");
    }
    assert_eq!(
        lod0.matches(':').count(),
        6,
        "LOD0_MAX has a kind the gate lacks: {lod0}"
    );
    let start = py.find("RIVER_DRESSING_PROPS = (").unwrap();
    let props = &py[start..start + py[start..].find(')').unwrap()];
    let ids: Vec<&str> = props.split('"').skip(1).step_by(2).collect();
    assert_eq!(ids, RIVER_DRESSING_PROPS);
}

// Negative cases: the gate must catch these (Review Focus 3 and 4).
fn fixture() -> (Kit, PieceEntry) {
    let k = kits().remove(0);
    let p = k.manifest.pieces[0].clone();
    (k, p)
}

/// A scratch directory removed when the guard drops.
struct TempDir(PathBuf);

impl std::ops::Deref for TempDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp(tag: &str) -> TempDir {
    let dir = std::env::temp_dir().join(format!("kitgate-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    TempDir(dir)
}

#[test]
fn gate_catches_wrong_color_space() {
    let (k, p) = fixture();
    let stem = &p.maps[&Channel::Masks];
    let tmp = temp("color");
    std::fs::create_dir_all(tmp.join(Path::new(stem).parent().unwrap())).unwrap();
    for fam in [TextureFamily::Bc7, TextureFamily::Astc, TextureFamily::Png] {
        let mut b = std::fs::read(k.root.join(map_file(stem, fam))).unwrap();
        if fam == TextureFamily::Bc7 {
            b[12..16].copy_from_slice(&VK_BC7_SRGB.to_le_bytes());
        }
        std::fs::write(tmp.join(map_file(stem, fam)), b).unwrap();
    }
    let bad = Kit {
        root: tmp.to_path_buf(),
        manifest: k.manifest.clone(),
        requires_refs: false,
    };
    let e = check_textures(&bad, &p);
    assert!(
        e.iter().any(|m| m.contains("wrong color space for masks")),
        "{e:?}"
    );
}

#[test]
fn gate_catches_png_recorded_as_srgb() {
    let encodes = serde_json::json!([
        {"channel": "masks", "family": "png", "transfer": "srgb"},
        {"channel": "albedo", "family": "png", "transfer": "srgb"},
        {"channel": "normal", "family": "bc7", "transfer": "linear", "vkFormat": VK_BC7_SRGB}
    ]);
    let e = encode_errors("x", &encodes);
    assert_eq!(e.len(), 2, "{e:?}");
    assert!(e[0].contains("masks png transfer"), "{e:?}");
    assert!(e[1].contains("normal bc7 vkFormat"), "{e:?}");
}

#[test]
fn gate_catches_budget_overrun_and_stale_budget_class() {
    let (k, p) = fixture();
    let e = texture_errors(&k, &p, 100);
    assert!(
        e.iter()
            .any(|m| m.contains("Bc7 maps") && m.contains("> 100")),
        "{e:?}"
    );
    let tmp = temp("class");
    let src = repo()
        .join(&p.provenance)
        .with_file_name("compress-report.json");
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(src).unwrap()).unwrap();
    v["budgets"]["ktxMax"] = 1_000_000.into();
    std::fs::write(tmp.join("compress-report.json"), v.to_string()).unwrap();
    let mut q = p.clone();
    q.provenance = tmp.join("provenance.json").to_string_lossy().into_owned();
    assert!(
        budget_class(&q)
            .unwrap_err()
            .contains("ktxMax 1000000 != 1500000")
    );
    v["budgets"]["class"] = "huge".into();
    std::fs::write(tmp.join("compress-report.json"), v.to_string()).unwrap();
    assert!(
        budget_class(&q)
            .unwrap_err()
            .contains("unknown budget class")
    );
}

#[test]
fn gate_rejects_self_declared_budget_class() {
    let (k, p) = fixture();
    let tmp = temp("selfclass");
    let src = repo()
        .join(&p.provenance)
        .with_file_name("compress-report.json");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(src).unwrap()).unwrap();
    let mut q = p.clone();
    q.provenance = tmp.join("provenance.json").to_string_lossy().into_owned();
    let write = |class: BudgetClass| {
        let mut v = report.clone();
        v["budgets"]["class"] = class.as_str().into();
        v["budgets"]["ktxMax"] = class.ktx_max().into();
        std::fs::write(tmp.join("compress-report.json"), v.to_string()).unwrap();
    };
    write(BudgetClass::Hero);
    let err = budget_class(&q).unwrap_err();
    assert!(
        err.contains("hero is only for hero or tree pieces"),
        "{err}"
    );
    q.kind = PieceKind::Tree;
    assert_eq!(budget_class(&q), Ok(BudgetClass::Hero));
    write(BudgetClass::Tileable);
    let err = budget_class(&q).unwrap_err();
    assert!(err.contains("tileable is for material sets"), "{err}");
    // Report and provenance disagree: the maps were re-compressed after provenance was written.
    q.kind = PieceKind::Base;
    write(BudgetClass::Piece);
    let mut prov: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo().join(&p.provenance)).unwrap())
            .unwrap();
    prov["compression"]["budgets"]["class"] = "hero".into();
    std::fs::write(tmp.join("provenance.json"), prov.to_string()).unwrap();
    assert_eq!(
        budget_class(&q),
        Ok(BudgetClass::Piece),
        "a provenance check only"
    );
    let e = check_provenance(&k, &q);
    assert!(
        e.iter().any(|m| m.contains("provenance budget class")),
        "{e:?}"
    );
}

#[test]
fn gate_requires_every_derived_file_in_provenance() {
    let (k, mut p) = fixture();
    let dir = temp("derived");
    let tmp = dir.join("provenance.json");
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo().join(&p.provenance)).unwrap())
            .unwrap();
    v["derivedFiles"]
        .as_array_mut()
        .unwrap()
        .retain(|f| !f["path"].as_str().unwrap().ends_with(".bc7.ktx2"));
    std::fs::write(&tmp, v.to_string()).unwrap();
    p.provenance = tmp.to_string_lossy().into_owned();
    let e = check_provenance(&k, &p);
    assert!(
        e.iter()
            .any(|m| m.contains("fixture.masks.bc7.ktx2 not in provenance derivedFiles")),
        "{e:?}"
    );
}

/// The `border_ring(4)` hex: 24 points, corners at 30° + 60°·i, radius 16 (hexgeo).
fn hex_ring() -> Vec<[f32; 2]> {
    let corner = |i: usize| {
        let a = (30.0 + 60.0 * i as f32).to_radians();
        [16.0 * a.cos(), 16.0 * a.sin()]
    };
    (0..6)
        .flat_map(|k| {
            let (a, b) = (corner(k), corner(k + 1));
            (0..4).map(move |s| {
                let t = s as f32 / 4.0;
                [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
            })
        })
        .collect()
}

#[test]
fn ring_must_match_across_lods_and_rotate_onto_itself() {
    let ring = hex_ring();
    assert!(ring_errors("r", &[ring.clone(), ring.clone(), ring.clone()], true).is_empty());
    let mut moved = ring.clone();
    moved[5][0] += 3e-4;
    let e = ring_errors("r", &[ring.clone(), ring.clone(), moved.clone()], false);
    assert_eq!(e, vec!["r: border ring differs across LODs".to_string()]);
    let e = ring_errors("r", &[moved.clone(), moved.clone(), moved], true);
    assert!(
        e.iter()
            .any(|m| m.contains("not invariant under 60° rotation")),
        "{e:?}"
    );
    let e = ring_errors("r", &[ring[..12].to_vec()], true);
    assert!(
        e.iter().any(|m| m.contains("border ring has 12 vertices")),
        "{e:?}"
    );
}

#[test]
fn base_ring_level_must_be_flat_and_a_contract_level() {
    let at = |y: f32| -> Vec<([f32; 3], [f32; 3])> {
        hex_ring()
            .into_iter()
            .map(|[x, z]| ([x, y, z], [0.0, 1.0, 0.0]))
            .collect()
    };
    assert_eq!(base_ring_level("b", &at(0.0)), Ok(0.0));
    let ocean = at(-hex_core::LEVEL_STEP);
    assert_eq!(base_ring_level("b", &ocean), Ok(-hex_core::LEVEL_STEP));
    assert_eq!(border_ring_at(&ocean, -hex_core::LEVEL_STEP).len(), 24);
    assert!(border_ring(&ocean).is_empty());
    let e = base_ring_level("b", &at(-1.4)).unwrap_err();
    assert!(e.contains("not a contract level"), "{e}");
    let mut tilted = at(-hex_core::LEVEL_STEP);
    tilted[3].0[1] += 0.01;
    let e = base_ring_level("b", &tilted).unwrap_err();
    assert!(e.contains("not flat"), "{e}");
}

/// A synthetic footprint base: the given cap ring at `y` with +Y normals over a one-row skirt.
fn footprint_lod(ring: &[[f32; 2]], y: f32) -> Vec<([f32; 3], [f32; 3])> {
    let cap = ring.iter().map(|&[x, z]| ([x, y, z], [0.0, 1.0, 0.0]));
    let foot = ring
        .iter()
        .map(|&[x, z]| ([x, -hex_core::LEVEL_STEP, z], [1.0, 0.0, 0.0]));
    cap.chain(foot)
        .chain([([0.0, 30.0, 0.0], [0.0, 1.0, 0.0])])
        .collect()
}

#[test]
fn footprint_outline_check_catches_wrong_rings() {
    let lattice = flower_lattice();
    assert_eq!(lattice.len(), 18 * 16);
    // The outline closes: each outer edge starts where the one before it ends.
    let outline = flower_outline();
    for j in 0..18 {
        assert!(
            near(outline[j].1, outline[(j + 1) % 18].0, 1e-3),
            "outer edge {j} does not meet edge {}",
            (j + 1) % 18
        );
    }
    let good = footprint_lod(&lattice, 0.0);
    let e = footprint_base_errors("f", &[good.clone(), good.clone(), good.clone()], 0.0);
    assert!(e.is_empty(), "{e:?}");
    // A single-hex ring around the centre cell is not the outline.
    let e = footprint_base_errors("f", &[footprint_lod(&hex_ring(), 0.0)], 0.0);
    assert!(e.iter().any(|m| m.contains("lattice points")), "{e:?}");
    // Corners only would leave T-junctions against meadow_base's 16 points per edge.
    let corners: Vec<[f32; 2]> = outline.iter().map(|s| s.0).collect();
    let e = footprint_base_errors("f", &[footprint_lod(&corners, 0.0)], 0.0);
    assert!(e.iter().any(|m| m.contains("(270 missing)")), "{e:?}");
    // Off meadow_base's ring level.
    let e = footprint_base_errors("f", &[footprint_lod(&lattice, 0.02)], 0.0);
    assert!(
        e.iter()
            .any(|m| m.contains("not at meadow_base's ring level")),
        "{e:?}"
    );
    // A ring that differs between LODs.
    let mut moved = lattice.clone();
    moved[40][0] += 3e-4;
    let e = footprint_base_errors("f", &[good.clone(), footprint_lod(&moved, 0.0)], 0.0);
    assert!(
        e.iter()
            .any(|m| m.contains("border ring differs across LODs")),
        "{e:?}"
    );
    // A tilted border normal, a vertex past the outline and a short skirt.
    let mut tilted = good.clone();
    tilted[7].1 = [0.2, 0.98, 0.0];
    let e = footprint_base_errors("f", &[tilted], 0.0);
    assert!(e.iter().any(|m| m.contains("is not +Y")), "{e:?}");
    let mut outside = good.clone();
    outside.push(([60.0, 0.0, 0.0], [0.0, 1.0, 0.0]));
    let e = footprint_base_errors("f", &[outside], 0.0);
    assert!(
        e.iter().any(|m| m.contains("outside the footprint")),
        "{e:?}"
    );
    let short: Vec<_> = good
        .iter()
        .map(|&(p, n)| ([p[0], p[1].max(-3.0), p[2]], n))
        .collect();
    let e = footprint_base_errors("f", &[short], 0.0);
    assert!(e.iter().any(|m| m.contains("skirt bottom")), "{e:?}");
}

#[test]
fn footprint_base_border_is_the_flower_outline() {
    let kit = kits().pop().unwrap();
    let piece = |id: &str| kit.manifest.pieces.iter().find(|p| p.id == id);
    let lods_of = |p: &PieceEntry| -> Result<Vec<Vec<([f32; 3], [f32; 3])>>, String> {
        let (doc, buffers, _) = plain(&kit, p)?;
        (0..3)
            .map(|i| {
                let name = lod_mesh_name(&p.id, i);
                mesh_named(&doc, &name)
                    .map(|m| positions(&m, &buffers))
                    .ok_or_else(|| format!("{}: mesh {name} missing", p.id))
            })
            .collect()
    };
    let meadow = lods_of(piece("meadow_base").expect("meadow_base in the manifest")).unwrap();
    let level = base_ring_level("meadow_base", &meadow[0]).unwrap();
    let mut e = vec![];
    for id in FOOTPRINT_BASES {
        let Some(p) = piece(id) else {
            e.push(format!(
                "{id}: footprint base missing from assets/kit/manifest.json"
            ));
            continue;
        };
        if p.kind != PieceKind::Hero {
            e.push(format!(
                "{id}: a footprint base is kind hero, not {:?}",
                p.kind
            ));
        }
        match lods_of(p) {
            Ok(lods) => e.extend(footprint_base_errors(id, &lods, level)),
            Err(err) => e.push(err),
        }
    }
    fail(e);
}

#[test]
fn socket_must_sit_on_its_lane_contract() {
    let (edge, off) = (2u64, 1.5f32);
    let a = (60.0 * edge as f32).to_radians();
    let at = [
        APOTHEM * a.cos() + a.sin() * off,
        0.0,
        APOTHEM * a.sin() - a.cos() * off,
    ];
    let extras = serde_json::json!({"kind": "road", "edge": edge, "offset": off});
    assert!(socket_errors("s", "socket-lane-2", &extras, at).is_empty());
    let moved = [at[0], at[1], at[2] + 0.01];
    assert!(socket_errors("s", "socket-lane-2", &extras, moved)[0].contains("lane contract"));
    let mirrored = [
        APOTHEM * a.cos() - a.sin() * off,
        0.0,
        APOTHEM * a.sin() + a.cos() * off,
    ];
    assert!(!socket_errors("s", "socket-lane-2", &extras, mirrored).is_empty());
    assert!(socket_errors("s", "x", &serde_json::json!({}), at)[0].contains("extras lack"));
}

#[test]
fn world_transform_composes_parents() {
    let t = |x: f32, y: f32, z: f32| -> Mat4 {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [x, y, z, 1.0],
        ]
    };
    let (s, c) = 90f32.to_radians().sin_cos();
    let rot_y: Mat4 = [
        [c, 0.0, -s, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [s, 0.0, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let w = mul(&mul(&t(10.0, 0.0, 0.0), &rot_y), &t(1.0, 2.0, 0.0));
    let p = w[3];
    assert!(
        (p[0] - 10.0).abs() < 1e-5 && (p[1] - 2.0).abs() < 1e-5 && (p[2] + 1.0).abs() < 1e-5,
        "{p:?}"
    );
}

#[test]
fn gate_catches_missing_file_and_stale_provenance() {
    let (k, mut p) = fixture();
    p.glb = "p1/fixture/nope.glb".into();
    assert!(
        check_geometry(&k, &p)
            .iter()
            .any(|m| m.contains("nope.glb"))
    );
    let (_, mut p) = fixture();
    let dir = temp("prov");
    let tmp = dir.join("provenance.json");
    let text = std::fs::read_to_string(repo().join(&p.provenance)).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["derivedFiles"][0]["sha256"] = "00".into();
    std::fs::write(&tmp, v.to_string()).unwrap();
    p.provenance = tmp.to_string_lossy().into_owned();
    assert!(check_provenance(&k, &p).iter().any(|m| m.contains("stale")));
}

/// The generator and every `_*.py` helper it imports (transitively) are
/// recorded and re-hashed: editing either without a rebuild warns (owner ruling 2026-10-19), and a
/// provenance that omits an imported helper (or lists one no longer imported) fails the gate.
#[test]
fn gate_requires_current_generator_and_complete_deps() {
    let dir = temp("gendep");
    let (generator, helper, nested) = (
        dir.join("gen.py"),
        dir.join("_help.py"),
        dir.join("_deep.py"),
    );
    std::fs::write(
        &generator,
        "import bpy, math\nfrom _help import thing  # noqa\n",
    )
    .unwrap();
    std::fs::write(&helper, "def thing():\n    import _deep\n").unwrap();
    std::fs::write(&nested, "x = 1\n").unwrap();
    let rec =
        |p: &Path| serde_json::json!({"path": p.to_string_lossy(), "sha256": sha(p).unwrap()});
    let good = serde_json::json!({"generator": rec(&generator), "generatorDeps": [rec(&helper), rec(&nested)]});
    assert_eq!(generator_errors("g", &good), Vec::<String>::new());
    let has = |v: &serde_json::Value, want: &str| {
        let e = generator_errors("g", v);
        assert!(e.iter().any(|m| m.contains(want)), "want {want:?} in {e:?}");
    };
    // An edit since provenance warns and never fails (owner ruling 2026-10-19).
    let warns = |v: &serde_json::Value, want: &str| {
        let (e, stale) = generator_check("g", v);
        assert_eq!(e, Vec::<String>::new(), "a stale hash must not be an error");
        assert!(
            stale.iter().any(|m| m.contains(want)),
            "want {want:?} in {stale:?}"
        );
    };
    let mut v = good.clone();
    v["generator"]["sha256"] = "00".into();
    warns(&v, "gen.py changed since provenance (stale; rebuild)");
    let mut v = good.clone();
    v["generatorDeps"][1]["sha256"] = "00".into();
    warns(&v, "_deep.py changed since provenance");
    let mut v = good.clone();
    v.as_object_mut().unwrap().remove("generatorDeps");
    has(&v, "provenance lacks generatorDeps");
    let mut v = good.clone();
    v.as_object_mut().unwrap().remove("generator");
    has(&v, "provenance lacks generator {path, sha256}");
    let mut v = good.clone();
    v["generatorDeps"] = serde_json::json!([rec(&helper)]);
    has(&v, "_deep.py, not in generatorDeps");
    let extra = dir.join("_unused.py");
    std::fs::write(&extra, "y = 2\n").unwrap();
    let mut v = good.clone();
    v["generatorDeps"].as_array_mut().unwrap().push(rec(&extra));
    has(&v, "_unused.py, which");
    std::fs::remove_file(&extra).unwrap();
    has(&v, "_unused.py missing");
}

#[test]
fn interactive_route_requires_a_blend_ref_matching_the_bake() {
    let digest = "ab".repeat(32);
    let good = serde_json::json!({
        "route": "interactive",
        "blendRef": {"store": "local:assets-source/blend", "key": "t/t_high.blend", "sha256": digest, "bytes": 10},
        "bake": {"blend": {"sha256": digest}}
    });
    assert_eq!(route_errors("t", &good), Vec::<String>::new());
    let has = |v: &serde_json::Value, want: &str| {
        let e = route_errors("t", v);
        assert!(e.iter().any(|m| m.contains(want)), "want {want:?} in {e:?}");
    };
    let mut v = good.clone();
    v.as_object_mut().unwrap().remove("blendRef");
    has(&v, "interactive route needs blendRef");
    let mut v = good.clone();
    v["blendRef"]["key"] = "../../Users/x/t_high.blend".into();
    has(&v, "interactive route needs blendRef");
    let mut v = good.clone();
    v["bake"]["blend"]["sha256"] = "cd".repeat(32).into();
    has(&v, "differs from the bake report");
    let mut v = good.clone();
    v["route"] = "sculpted".into();
    has(&v, "is not scripted or interactive");
    assert!(route_errors("t", &serde_json::json!({"route": "scripted"})).is_empty());
}

/// A `HEXW_SKIP_BAKE=1` build writes `skipped: true` with no `reason` and is a draft, never a final
/// artifact. Pieces with no Cycles bake by design (analytic masks) say why in `reason` and pass.
#[test]
fn gate_rejects_a_skip_bake_draft() {
    let has = |v: &serde_json::Value, want: &str| {
        let e = skipped_bake_errors("t", v);
        assert!(e.iter().any(|m| m.contains(want)), "want {want:?} in {e:?}");
    };
    has(
        &serde_json::json!({"bake": {"skipped": true}}),
        "HEXW_SKIP_BAKE",
    );
    has(
        &serde_json::json!({"bake": {"skipped": true, "reason": " "}}),
        "HEXW_SKIP_BAKE",
    );
    for ok in [
        serde_json::json!({"bake": {"skipped": false}}),
        serde_json::json!({"bake": {"device": "CPU"}}),
        serde_json::json!({"bake": {"skipped": true, "reason": "analytic masks: no bake"}}),
    ] {
        assert_eq!(skipped_bake_errors("t", &ok), Vec::<String>::new(), "{ok}");
    }
    // Through the piece check: the fixture's provenance with its bake marked skipped fails.
    let (k, mut p) = fixture();
    let dir = temp("skipbake");
    let tmp = dir.join("provenance.json");
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(repo().join(&p.provenance)).unwrap())
            .unwrap();
    v["bake"]["skipped"] = true.into();
    std::fs::write(&tmp, v.to_string()).unwrap();
    p.provenance = tmp.to_string_lossy().into_owned();
    assert!(
        check_provenance(&k, &p)
            .iter()
            .any(|m| m.contains("HEXW_SKIP_BAKE")),
        "{:?}",
        check_provenance(&k, &p)
    );
    // A clean provenance beside a committed bake report from a later skip-bake rebuild fails too.
    v["bake"]["skipped"] = false.into();
    std::fs::write(&tmp, v.to_string()).unwrap();
    std::fs::write(
        dir.join("bake-report.json"),
        serde_json::json!({"skipped": true}).to_string(),
    )
    .unwrap();
    assert!(
        check_provenance(&k, &p)
            .iter()
            .any(|m| m.contains("bake-report.json") && m.contains("HEXW_SKIP_BAKE")),
        "{:?}",
        check_provenance(&k, &p)
    );
}

#[test]
fn gate_requires_approved_references_for_real_pieces() {
    let (mut k, mut p) = fixture();
    k.requires_refs = true;
    let dir = temp("refs");
    let tmp = dir.join("provenance.json");
    let text = std::fs::read_to_string(repo().join(&p.provenance)).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    std::fs::write(&tmp, v.to_string()).unwrap();
    p.provenance = tmp.to_string_lossy().into_owned();
    assert!(
        check_provenance(&k, &p)
            .iter()
            .any(|m| m.contains("no references"))
    );
    let refs: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo().join("assets-source/refs/meadow_base/refs.json")).unwrap(),
    )
    .unwrap();
    v["references"] = refs;
    std::fs::write(&tmp, v.to_string()).unwrap();
    assert!(
        check_provenance(&k, &p)
            .iter()
            .any(|m| m.contains("no owner reference approval"))
    );
    let approval: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo().join("assets-source/refs/meadow_base/approval.json"))
            .unwrap(),
    )
    .unwrap();
    v["approvals"] = serde_json::json!([approval]);
    std::fs::write(&tmp, v.to_string()).unwrap();
    assert_eq!(check_provenance(&k, &p), Vec::<String>::new());
}

/// Real pieces through the one joint check: house_pad at its single lane (declared by socket and
/// by its tile), the straight at 0 and 3, the wide bend at 0 and 2, and wrong edges failing.
#[test]
fn lane_socket_centre_is_checked_at_its_declared_edges() {
    let k = kits()
        .into_iter()
        .find(|k| k.manifest.pieces.iter().any(|p| p.id == "house_pad"))
        .expect("runtime kit holds house_pad");
    let piece = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    let pad = piece("house_pad");
    assert_eq!(lane_socket_edges(&k, pad), BTreeSet::from([0]));
    // The tile catalog (house_cluster) gives the pad the same single lane its sockets declare.
    assert_eq!(center_lanes("house_pad"), vec![0]);
    assert!(lane_joint_errors(&k, pad, &[0]).is_empty());
    // The pad has no road at edge 3, so the rotated joint check must fail there.
    let e = lane_joint_errors(&k, pad, &[3]);
    assert!(e.iter().any(|m| m.contains("lane 3")), "{e:?}");
    // The straight centre, turned so its x = -6 end faces edge 0, still meets the edge section.
    let straight = piece("road_straight_center");
    assert!(lane_joint_errors(&k, straight, &[0, 3]).is_empty());
    // A turning piece checked at the wrong edge fails: the wide bend's lanes are 0 and 2, not 1.
    let bend = piece("road_bend_120_center");
    assert!(lane_joint_errors(&k, bend, &center_lanes(&bend.id)).is_empty());
    let e = lane_joint_errors(&k, bend, &[0, 1]);
    assert!(e.iter().any(|m| m.contains("lane 1")), "{e:?}");
    assert!(check_center_edge_joint(&k).is_empty());
}

/// The centre piece's section at every lane, rotated onto edge 0, must equal the edge piece's
/// section at x = 6 (within 0.1 mm), for the straight pair and for turning pieces alike.
#[test]
fn center_sections_must_meet_the_edge_section() {
    let edge = vec![(0, -30_000), (0, 30_000), (800, 5)];
    let ok = vec![edge.clone(), edge.clone()];
    assert!(
        joint_errors(
            "c",
            &[0, 3],
            &[ok.clone(), ok.clone()],
            &[edge.clone(), edge.clone()]
        )
        .is_empty()
    );
    // f32 rotation noise of one 0.1 mm unit is absorbed.
    let noisy = vec![(0, -30_001), (1, 30_000), (800, 4)];
    assert!(
        joint_errors(
            "c",
            &[0, 2],
            &[vec![edge.clone(), noisy]],
            std::slice::from_ref(&edge)
        )
        .is_empty()
    );
    let moved = vec![(0, -30_000), (0, 30_000), (900, 5)];
    let e = joint_errors(
        "c",
        &[0, 3],
        &[ok.clone(), vec![moved, edge.clone()]],
        &[edge.clone(), edge.clone()],
    );
    assert!(
        e.iter().any(|m| m.contains("LOD1") && m.contains("lane 0")),
        "{e:?}"
    );
    // The straight -6 joint: a section that is not the mirrored edge section fails at lane 3.
    let mirror = vec![(0, -30_000), (0, 30_000), (800, -5)];
    let e = joint_errors(
        "c",
        &[0, 3],
        &[vec![edge.clone(), mirror]],
        std::slice::from_ref(&edge),
    );
    assert!(
        e.iter().any(|m| m.contains("LOD0") && m.contains("lane 3")),
        "{e:?}"
    );
    let e = joint_errors("c", &[0, 3], &[ok.clone(), ok], &[edge]);
    assert!(e.iter().any(|m| m.contains("LOD count")), "{e:?}");
}

/// A lane-cut base keeps every lattice ring vertex outside its cut lanes, and adds only the two
/// bank-top points of each cut.
#[test]
fn lane_cut_base_ring_leaves_out_only_its_lanes() {
    let cut = 6.83f32;
    let cuts = BTreeMap::from([(0u64, cut), (3u64, cut)]);
    let bank = |k: u64, o: f32| {
        let a = (60.0 * k as f32).to_radians();
        [
            APOTHEM * a.cos() + a.sin() * o,
            APOTHEM * a.sin() - a.cos() * o,
        ]
    };
    let mut ring: Vec<[f32; 2]> = lattice_ring()
        .into_iter()
        .filter(|(_, k, o)| !(cuts.contains_key(k) && o.abs() < cut))
        .map(|(p, _, _)| p)
        .collect();
    for k in [0, 3] {
        ring.push(bank(k, cut));
        ring.push(bank(k, -cut));
    }
    assert_eq!(cut_ring_errors("b", &ring, &cuts), Vec::<String>::new());
    // A lattice vertex missing outside the cut fails, and so does a stray vertex inside it.
    let e = cut_ring_errors("b", &ring[1..], &cuts);
    assert!(e.iter().any(|m| m.contains("missing")), "{e:?}");
    let mut stray = ring.clone();
    stray.push(bank(0, 2.5));
    let e = cut_ring_errors("b", &stray, &cuts);
    assert!(e.iter().any(|m| m.contains("neither lattice")), "{e:?}");
}

/// Only a lane-cut base gets the wider LOD2 ceiling; every other piece keeps 15%, and the river
/// bend base's LOD2 sits between the two (so the general ratio alone would fail it).
#[test]
fn lane_cut_bases_get_the_wider_lod2_ceiling() {
    let k = kits()
        .into_iter()
        .find(|k| k.manifest.pieces.iter().any(|p| p.id == "river_bend_base"))
        .expect("runtime kit holds river_bend_base");
    let piece = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    for id in ["river_bend_base", "river_straight_base"] {
        assert_eq!(
            lod2_max_ratio(&k, piece(id)),
            LANE_CUT_LOD2_MAX_RATIO,
            "{id}"
        );
    }
    for id in [
        "meadow_base",
        "river_edge",
        "road_straight_center",
        "river_stones",
    ] {
        assert_eq!(lod2_max_ratio(&k, piece(id)), LOD2_MAX_RATIO, "{id}");
    }
    let bend = piece("river_bend_base");
    let (doc, _, _) = plain(&k, bend).unwrap();
    let t = |i: usize| tris(&mesh_named(&doc, &format!("river_bend_base_lod{i}")).unwrap()) as f32;
    let ratio = t(2) / t(0);
    assert!(
        ratio > LOD2_MAX_RATIO && ratio <= LANE_CUT_LOD2_MAX_RATIO,
        "{ratio}"
    );
}

/// The 2,500-tri LOD0 ceiling reaches the river dressing props only: every listed id is a prop in
/// the runtime kit, other props keep 1,500 (but the open portals and the fall faces, scoped
/// separately) and other kinds keep their own.
#[test]
fn river_dressing_lod0_budget_is_scoped_to_its_props() {
    let k = kits()
        .into_iter()
        .find(|k| {
            k.manifest
                .pieces
                .iter()
                .any(|p| p.id == "river_spring_center")
        })
        .expect("runtime kit holds river_spring_center");
    let piece = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    for &id in RIVER_DRESSING_PROPS {
        assert_eq!(piece(id).kind, PieceKind::Prop, "{id}");
        assert_eq!(lod0_budget(piece(id)), RIVER_DRESSING_LOD0_MAX, "{id}");
    }
    for p in &k.manifest.pieces {
        let id = p.id.as_str();
        if !RIVER_DRESSING_PROPS.contains(&id)
            && !OPEN_PORTAL_PROPS.contains(&id)
            && !WILLOW_PROPS.contains(&id)
            && !id.starts_with("person_")
            && waterfall_drop(id).is_none()
        {
            assert_eq!(lod0_budget(p), p.kind.lod0_budget(), "{}", p.id);
        }
    }
    assert_eq!(
        lod0_budget(piece("rail_tunnel_portal")),
        OPEN_PORTAL_LOD0_MAX
    );
    assert_eq!(lod0_budget(piece("seabed_rock")), 1_500);
    assert_eq!(lod0_budget(piece("river_road_bridge_center")), 4_000);
    for (id, _) in WATERFALL_PIECES {
        assert_eq!(lod0_budget(piece(id)), WATERFALL_LOD0_MAX, "{id}");
    }
}

/// A rotor's triangles count toward its LOD (PRD §7.2): the windmill's LODs are its body plus its
/// rotor, so a LOD0 ceiling that the body alone meets fails once the rotor counts, and a rotor
/// that drags a coarse LOD over its ratio fails too.
#[test]
fn rotor_tris_count_toward_the_lod_budget() {
    let k = kits().pop().unwrap();
    let p = k
        .manifest
        .pieces
        .iter()
        .find(|p| p.id == "windmill")
        .expect("runtime kit holds the windmill");
    let (doc, buffers, _) = plain(&k, p).unwrap();
    let body = |i| tris(&mesh_named(&doc, &lod_mesh_name(&p.id, i)).unwrap());
    let rotors: Vec<_> = (0..3)
        .map(|i| mesh_named(&doc, &rotor_mesh_name(&p.id, i)))
        .collect();
    let rotor = |i: usize| tris(rotors[i].as_ref().unwrap());
    assert!(rotor(0) > 0 && rotor(1) > 0 && rotor(2) > 0);
    assert_eq!(rotor_errors(&p.id, &rotors, &buffers), Vec::<String>::new());
    let t = [0, 1, 2].map(|i| Some(body(i) + rotor(i)));
    assert_eq!(
        lod_budget_errors(&p.id, t, lod0_budget(p), LOD2_MAX_RATIO),
        Vec::<String>::new()
    );
    let e = lod_budget_errors(&p.id, t, body(0), LOD2_MAX_RATIO);
    assert!(e.iter().any(|m| m.contains("LOD0")), "{e:?}");
    let heavy = [t[0], t[1], Some(body(2) + t[0].unwrap())];
    let e = lod_budget_errors(&p.id, heavy, lod0_budget(p), LOD2_MAX_RATIO);
    assert!(e.iter().any(|m| m.contains("LOD2")), "{e:?}");
    // A rotor in only some LODs, or off its axle, fails.
    let partial = [rotors[0].clone(), None, rotors[2].clone()];
    assert!(
        rotor_errors(&p.id, &partial, &buffers)
            .iter()
            .any(|m| m.contains("windmill_rotor_lod1 missing"))
    );
    assert!(
        axle_offset(&[
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [3.0, 0.0, 2.0],
            [-1.0, 0.0, -2.0]
        ]) < 1e-6
    );
    assert!(axle_offset(&[[0.0, 1.0, 0.0], [0.0, -0.9, 0.0]]) > ROTOR_AXLE_TOL);
}

/// Only the pieces `LOD2_ABSENT` lists (owner A25) may ship without `<id>_lod2`, and a listed piece
/// that ships one fails, so the list cannot go stale.
#[test]
fn only_listed_pieces_ship_without_lod2() {
    let t = [Some(1_000), Some(400), None];
    assert_eq!(
        lod_budget_errors("boulder_granite", t, 1_500, LOD2_MAX_RATIO),
        Vec::<String>::new()
    );
    assert_eq!(
        lod_budget_errors("boulder_granite_c", t, 1_500, LOD2_MAX_RATIO),
        vec!["boulder_granite_c: mesh boulder_granite_c_lod2 missing".to_string()]
    );
    let e = lod_budget_errors(
        "boulder_granite",
        [Some(1_000), Some(400), Some(100)],
        1_500,
        LOD2_MAX_RATIO,
    );
    assert!(
        e.iter().any(|m| m.contains("LOD2_ABSENT lists it")),
        "{e:?}"
    );
    let k = kits().pop().unwrap();
    for id in LOD2_ABSENT {
        assert!(
            k.manifest.pieces.iter().any(|p| p.id == *id),
            "{id}: LOD2_ABSENT names a piece the kit does not hold"
        );
    }
}

/// An animatable part's triangles count toward its LOD like a rotor's (the rowing boat's oars, PRD
/// §7.2), so a LOD0 ceiling the hull alone meets fails once the oars count, and a part missing from
/// one LOD fails.
#[test]
fn part_tris_count_toward_the_lod_budget() {
    let k = kits().pop().unwrap();
    let p = k
        .manifest
        .pieces
        .iter()
        .find(|p| p.id == "boat_rowing")
        .expect("runtime kit holds boat_rowing");
    let (doc, _, _) = plain(&k, p).unwrap();
    let parts = part_meshes(&doc, &p.id);
    assert!(parts.iter().all(|v| v.len() == 2), "two oars in every LOD");
    assert_eq!(part_errors(&p.id, &parts), Vec::<String>::new());
    let body = |i| tris(&mesh_named(&doc, &lod_mesh_name(&p.id, i)).unwrap());
    let t = [0, 1, 2].map(|i| Some(body(i) + parts[i].iter().map(tris).sum::<usize>()));
    assert_eq!(
        lod_budget_errors(&p.id, t, lod0_budget(p), LOD2_MAX_RATIO),
        Vec::<String>::new()
    );
    let e = lod_budget_errors(&p.id, t, body(0), LOD2_MAX_RATIO);
    assert!(e.iter().any(|m| m.contains("LOD0")), "{e:?}");
    let partial = [parts[0].clone(), vec![], parts[2].clone()];
    assert!(
        part_errors(&p.id, &partial)
            .iter()
            .any(|m| m.contains("boat_rowing_oar_port_lod1 missing")),
    );
    assert_eq!(
        part_of("boat_rowing", 1, "boat_rowing_oar_port_lod1"),
        Some("oar_port")
    );
    assert_eq!(part_of("boat_rowing", 1, "boat_rowing_lod1"), None);
    assert_eq!(part_of("boat_rowing", 0, "boat_rowing_oar_port_lod1"), None);
    assert_eq!(part_of("windmill", 0, "windmill_rotor_lod0"), None);
}

/// Joints are scoped by network kind: the river pieces meet river_edge at its inner end, the road
/// centres meet only the road edge pieces, and `same_section` absorbs one 0.1 mm unit.
#[test]
fn joints_are_scoped_by_network_kind() {
    assert!(same_section(&[(0, 5), (10, 7)], &[(1, 4), (10, 8)]));
    assert!(!same_section(&[(0, 5)], &[(2, 5)]));
    let k = kits()
        .into_iter()
        .find(|k| k.manifest.pieces.iter().any(|p| p.id == "river_edge"))
        .expect("runtime kit holds river_edge");
    let piece = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    assert_eq!(edge_kind(&k, piece("river_edge")).as_deref(), Some("river"));
    assert_eq!(
        edge_kind(&k, piece("road_straight_edge")).as_deref(),
        Some("road")
    );
    assert!((joint_x(&k, piece("road_straight_edge")) - 6.0).abs() < 1e-4);
    assert!((joint_x(&k, piece("river_edge")) - (APOTHEM - 1.0)).abs() < 1e-3);
    assert_eq!(check_center_edge_joint(&k), Vec::<String>::new());
}

#[test]
fn center_lanes_come_from_the_tiles() {
    assert_eq!(center_lanes("road_straight_center"), vec![0, 3]);
    assert_eq!(center_lanes("road_bend_120_center"), vec![0, 2]);
    assert_eq!(center_lanes("road_bend_60_center"), vec![0, 1]);
    assert_eq!(center_lanes("rail_bend_120_center"), vec![0, 2]);
    assert_eq!(center_lanes("road_junction_center"), vec![0, 2, 4]);
    assert_eq!(center_lanes("not_a_piece"), vec![0, 3]);
}

/// A centre meets the edge pieces its tile places, not every edge piece of the lane's kind
/// (owner A7, 2026-10-25): road_bend_60 lists stubs trimmed at its inner bisector, which meet only
/// its centre, and the other road centres still meet road_straight_edge. The trimmed stubs are not
/// interchangeable (e0 is cut on -y, e1 on +y), and neither fits the straight's joint, so the old
/// every-piece rule would fail every road centre.
#[test]
fn joints_meet_the_edge_pieces_the_tile_places() {
    let k = kits()
        .into_iter()
        .find(|k| {
            k.manifest
                .pieces
                .iter()
                .any(|p| p.id == "road_bend_60_edge_e0")
        })
        .expect("runtime kit holds road_bend_60_edge_e0");
    let piece = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    let (e0, e1) = (piece("road_bend_60_edge_e0"), piece("road_bend_60_edge_e1"));
    let straight_edge = piece("road_straight_edge");
    let some = |s: &str| Some(s.to_string());
    assert_eq!(
        tile_edge_pieces("road_bend_60_center"),
        Some([some(&e0.id), some(&e1.id), None, None, None, None])
    );
    assert_eq!(
        tile_edge_pieces("road_straight_center").map(|p| p[3].clone()),
        Some(some("road_straight_edge"))
    );
    assert_eq!(tile_edge_pieces("not_a_piece"), None);
    assert_eq!(
        explicit_edge_pieces(),
        BTreeSet::from([e0.id.clone(), e1.id.clone()])
    );
    for edge in [e0, e1] {
        assert_eq!(edge_kind(&k, edge).as_deref(), Some("road"));
        assert!((joint_x(&k, edge) - 6.0).abs() < 1e-4, "{}", edge.id);
        assert!(check_edge_profile(&k, edge).is_empty(), "{}", edge.id);
    }
    let bend = piece("road_bend_60_center");
    assert!(lane_joint_errors(&k, bend, &[0, 1]).is_empty());
    assert!(joint_errors_against(&k, bend, 0, e0).is_empty());
    assert!(joint_errors_against(&k, bend, 1, e1).is_empty());
    // Swapped stubs, or the untrimmed one, do not fit the trimmed bend.
    assert!(!joint_errors_against(&k, bend, 0, e1).is_empty());
    assert!(!joint_errors_against(&k, bend, 1, e0).is_empty());
    assert!(!joint_errors_against(&k, bend, 0, straight_edge).is_empty());
    // Nor does a trimmed stub fit any other road centre.
    for id in [
        "road_straight_center",
        "road_bend_120_center",
        "road_junction_center",
    ] {
        let c = piece(id);
        let lanes = center_lanes(id);
        assert!(lane_joint_errors(&k, c, &lanes).is_empty(), "{id}");
        for edge in [e0, e1] {
            assert!(
                !joint_errors_against(&k, c, lanes[0], edge).is_empty(),
                "{id} / {}",
                edge.id
            );
        }
    }
    assert_eq!(check_center_edge_joint(&k), Vec::<String>::new());
}

/// A lane-socketed centre is checked at the edges its tile gives it, which must equal the edges its
/// own sockets declare. The rail bend was checked by its declared sockets while no tile named it
/// (the [0, 3] fallback would fail its lane-1 socket); the `rail_bend_60` tile now names it, and
/// the tile's lanes agree with the sockets. Tile-named centres keep the tile's lanes.
#[test]
fn untiled_lane_socket_centre_is_checked_at_its_declared_edges() {
    let k = kits()
        .into_iter()
        .find(|k| {
            k.manifest
                .pieces
                .iter()
                .any(|p| p.id == "rail_bend_60_center")
        })
        .expect("runtime kit holds rail_bend_60_center");
    let piece = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    let bend = piece("rail_bend_60_center");
    assert!(
        center_tile(&bend.id).is_some(),
        "the rail_bend_60 tile names it"
    );
    assert_eq!(center_lanes(&bend.id), vec![0, 1]);
    assert_eq!(lane_socket_edges(&k, bend), BTreeSet::from([0, 1]));
    assert_eq!(joint_lanes(&k, bend), vec![0, 1]);
    assert_eq!(
        joint_lanes(&k, piece("rail_junction_center")),
        vec![0, 1, 3]
    );
    assert_eq!(joint_lanes(&k, piece("rail_straight_center")), vec![0, 3]);
    // Tile-named centres: the tile decides, declared sockets or not.
    assert_eq!(joint_lanes(&k, piece("house_pad")), vec![0]);
    assert_eq!(joint_lanes(&k, piece("road_bend_60_center")), vec![0, 1]);
    assert_eq!(check_center_edge_joint(&k), Vec::<String>::new());
}

/// A centre with two network kinds (the rail-road level crossing: rail lanes 0 and 3, road lanes 1
/// and 4) is checked lane by lane against the edge pieces of each lane's own kind: its road lanes
/// meet `road_straight_edge` at the r = 6 joint in every LOD, and its rail lanes, with no rail edge
/// piece, are held by the generator's border-section check.
#[test]
fn mixed_kind_centre_checks_each_lane_against_its_own_kind() {
    let k = kits()
        .into_iter()
        .find(|k| {
            k.manifest
                .pieces
                .iter()
                .any(|p| p.id == "rail_road_crossing_center")
        })
        .expect("runtime kit holds rail_road_crossing_center");
    let piece = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    let x = piece("rail_road_crossing_center");
    let kinds: BTreeMap<u64, String> = lane_sockets(&k, x)
        .into_iter()
        .map(|(e, (kind, _))| (e, kind))
        .collect();
    let want: BTreeMap<u64, String> = [(0, "rail"), (1, "road"), (3, "rail"), (4, "road")]
        .into_iter()
        .map(|(e, s)| (e, s.to_string()))
        .collect();
    assert_eq!(kinds, want);
    assert_eq!(joint_lanes(&k, x), vec![0, 1, 3, 4]);
    let road = piece("road_straight_edge");
    let jx = joint_x(&k, road);
    for lane in [1u8, 4] {
        let secs = lane_sections(&k, x, jx, lane);
        assert_eq!(secs.len(), 3);
        assert!(secs.iter().all(|s| !s.is_empty()), "lane {lane}");
        let center: Vec<Vec<_>> = secs.into_iter().map(|s| vec![s]).collect();
        let edge = lod_sections(&k, road, jx);
        assert!(joint_errors(&x.id, &[lane], &center, &edge).is_empty());
    }
    assert!(lane_joint_errors(&k, x, &[0, 3]).is_empty());
    assert_eq!(check_center_edge_joint(&k), Vec::<String>::new());
}

#[test]
fn edge_section_must_be_symmetric_and_lod_invariant() {
    let sym = vec![(0, -30_000), (0, 30_000), (800, 0)];
    assert!(section_errors("e", &[sym.clone(), sym.clone(), sym.clone()]).is_empty());
    let skew = vec![(0, -30_000), (0, 31_000), (800, 0)];
    assert!(section_errors("e", &[skew])[0].contains("not mirror-symmetric"));
    let lod2 = vec![(0, -30_000), (0, 30_000)];
    assert!(section_errors("e", &[sym.clone(), sym, lod2])[0].contains("differs across LODs"));
    assert!(section_errors("e", &[vec![]])[0].contains("no vertices"));
}

/// The environment keyframes (day/night, P5) and the `lookdev.json` key that pins each pair's
/// hashes: noon is the look-dev HDRI bake, the others the generated skies (`make lookdev-ibl`).
const IBL_KEYFRAMES: &[(&str, &str)] = &[
    ("noon", "ibl"),
    ("dawn", "iblKeyframes"),
    ("dusk", "iblKeyframes"),
    ("night", "iblKeyframes"),
];

#[test]
fn ibl_cubemaps_are_valid() {
    let meta: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo().join("assets-source/lookdev/lookdev.json")).unwrap(),
    )
    .unwrap();
    let pairs = IBL_KEYFRAMES.iter().flat_map(|&(stem, key)| {
        [
            (format!("{stem}.specular.ktx2"), 256, key),
            (format!("{stem}.diffuse.ktx2"), 32, key),
        ]
    });
    for (name, size, key) in pairs {
        let name = name.as_str();
        let p = repo().join("assets/kit/p1/ibl").join(name);
        let b = std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        let i = ktx2_info(&b).expect("KTX2");
        assert_eq!(
            (i.vk_format, i.faces, i.width, i.height, i.supercompression),
            (VK_R16G16B16A16_SFLOAT, 6, size, size, 0),
            "{name}"
        );
        assert_eq!(
            sha(&p).as_deref(),
            meta[key]["files"][name].as_str(),
            "{name}: SHA-256 differs from assets-source/lookdev/lookdev.json {key} (re-run make lookdev-ibl)"
        );
        assert_eq!(
            i.levels,
            if name.contains("specular") {
                full_mip_count(i.width, i.height)
            } else {
                1
            }
        );
    }
}

/// A synthetic one-map tileable set in a scratch kit, with provenance that matches it.
fn scratch_material(tag: &str) -> (TempDir, Kit, serde_json::Value) {
    let dir = temp(tag);
    let json = r#"{ "version": 1, "pieces": [],
        "materials": { "ts": { "tileM": 2.0, "maps": { "albedo": "p1/materials/ts/ts.albedo" } } } }"#;
    std::fs::create_dir_all(dir.join("p1/materials/ts")).unwrap();
    let mut derived = vec![];
    let mut encodes = vec![];
    for (fam, family, vk) in [
        (TextureFamily::Bc7, "bc7", Some(VK_BC7_SRGB)),
        (TextureFamily::Astc, "astc", Some(VK_ASTC_4X4_SRGB)),
        (TextureFamily::Png, "png", None),
    ] {
        let path = dir.join(map_file("p1/materials/ts/ts.albedo", fam));
        std::fs::write(&path, format!("{family}-bytes")).unwrap();
        derived.push(serde_json::json!({"path": path.to_string_lossy(), "sha256": sha(&path)}));
        encodes.push(serde_json::json!({"channel": "albedo", "family": family, "transfer": "srgb", "vkFormat": vk}));
    }
    let generator = dir.join("mat_ts.py");
    std::fs::write(&generator, "import bpy\n").unwrap();
    let prov = serde_json::json!({
        "setId": "ts", "kind": "tileable", "route": "scripted",
        "generator": {"path": generator.to_string_lossy(), "sha256": sha(&generator)},
        "generatorDeps": [],
        "authoringAgent": {"harness": "claude-code", "model": "claude-opus-5-5"},
        "blender": "5.2.2", "toolVersions": {}, "bake": {"tileM": 2.0},
        "bakeReport": {"sha256": "cd"}, "compressReport": {"sha256": "ef"},
        "compression": {"budgets": {"class": "tileable"}, "textureEncodes": encodes},
        "derivedFiles": derived, "license": "MIT", "validation": {"pass": true}
    });
    let kit = Kit {
        root: dir.to_path_buf(),
        manifest: parse_manifest(json).unwrap(),
        requires_refs: true,
    };
    (dir, kit, prov)
}

#[test]
fn gate_catches_stale_or_incomplete_material_provenance() {
    let (dir, kit, good) = scratch_material("matprov");
    let path = dir.join("provenance.json");
    let check = |v: &serde_json::Value| {
        std::fs::write(&path, v.to_string()).unwrap();
        check_material_provenance(&kit, "ts", &path)
    };
    let has = |e: Vec<String>, want: &str| {
        assert!(e.iter().any(|m| m.contains(want)), "want {want:?} in {e:?}");
    };
    assert_eq!(check(&good), Vec::<String>::new());
    let mut v = good.clone();
    v["authoringAgent"]["model"] = "claude-opus-5-6".into();
    assert_eq!(check(&v), Vec::<String>::new());
    for bad in [
        serde_json::json!("claude-sonnet-5-5"),
        serde_json::Value::Null,
    ] {
        v["authoringAgent"]["model"] = bad;
        has(check(&v), "authoringAgent.model");
    }
    let mut v = good.clone();
    v["derivedFiles"][0]["sha256"] = "00".into();
    has(check(&v), "changed since provenance (stale)");
    let mut v = good.clone();
    v["derivedFiles"].as_array_mut().unwrap().remove(1);
    has(
        check(&v),
        "ts.albedo.astc.ktx2 not in provenance derivedFiles",
    );
    let mut v = good.clone();
    v["validation"]["pass"] = false.into();
    has(check(&v), "validation.pass is not true");
    let mut v = good.clone();
    v["setId"] = "other".into();
    has(check(&v), "provenance setId");
    let mut v = good.clone();
    v.as_object_mut().unwrap().remove("generator");
    has(check(&v), "provenance lacks generator");
    let mut v = good.clone();
    v["compression"]["textureEncodes"][2]["transfer"] = "linear".into();
    has(check(&v), "albedo png transfer");
    std::fs::remove_file(&path).unwrap();
    has(
        check_material_provenance(&kit, "ts", &path),
        "provenance missing",
    );
}

#[test]
fn gate_budget_checks_unreferenced_material_sets() {
    // The scratch kit lists set "ts" but has no pieces, so no slot references it.
    let (_dir, kit, _) = scratch_material("matbudget");
    assert!(kit.manifest.pieces.is_empty());
    let e = material_texture_errors(&kit, 1);
    assert!(
        e.iter()
            .any(|m| m.contains("tileable set ts Bc7") && m.contains("> 1")),
        "{e:?}"
    );
    assert!(e.iter().any(|m| m.contains("is not KTX2")), "{e:?}");
}

/// One LOD of a tree: (position, TEXCOORD_1, fringe) per vertex, None where a primitive lacks it.
fn tree_lod(min_u: f32) -> Vec<WindVert> {
    vec![
        ([0.0, -0.2, 0.0], Some([min_u, 0.3]), false),
        ([0.5, -0.2, 0.1], Some([0.0, 0.7]), false),
        ([0.3, 0.4, 0.0], Some([0.04, 0.1]), false),
        ([0.0, 6.0, 0.0], Some([0.6, 0.2]), false),
        ([3.0, 11.0, 1.0], Some([1.0, 0.95]), true),
        ([2.0, 9.0, 3.0], Some([0.8, 0.45]), true),
    ]
}

#[test]
fn car_paint_mask_contract() {
    let ok = || -> Vec<PaintPrim> {
        vec![
            (
                "c_body".into(),
                Some(vec![[1.0, 1.0, 1.0, 1.0], [0.1, 0.1, 0.1, 0.0]]),
            ),
            ("c_glass".into(), Some(vec![[0.1, 0.1, 0.2, 0.0]])),
            ("c_tyre".into(), Some(vec![[0.05, 0.05, 0.05, 0.0]])),
        ]
    };
    assert_eq!(
        paint_mask_errors("c", "c_lod0", &ok()),
        Vec::<String>::new()
    );
    let mut missing = ok();
    missing[1].1 = None;
    assert_eq!(
        paint_mask_errors("c", "c_lod1", &missing),
        vec!["c: c_lod1 c_glass has no COLOR_0 (paint mask)".to_string()]
    );
    let mut soft = ok();
    soft[0].1 = Some(vec![[1.0, 1.0, 1.0, 0.5]]);
    let e = paint_mask_errors("c", "c_lod0", &soft);
    assert!(e.iter().any(|m| m.contains("not binary")), "{e:?}");
    assert!(e.iter().any(|m| m.contains("no painted vertex")), "{e:?}");
    let mut painted_glass = ok();
    painted_glass[1].1 = Some(vec![[1.0, 1.0, 1.0, 1.0]]);
    let e = paint_mask_errors("c", "c_lod2", &painted_glass);
    assert!(
        e.iter().any(|m| m.contains("c_glass has 1 painted")),
        "{e:?}"
    );
}

/// The train's rolling stock is painted like the cars (one livery per train, `hex_play::trains`), so
/// the gate checks its paint masks: every primitive of every LOD of every `train_` piece carries a
/// binary COLOR_0 mask, the body slot is painted somewhere and glass and tyres never are.
#[test]
fn train_pieces_pass_the_paint_mask_contract() {
    assert!(runtime_painted("car_pickup") && runtime_painted("train_engine"));
    assert!(!runtime_painted("rail_straight_center") && !runtime_painted("house_cottage"));
    let k = kits()
        .into_iter()
        .find(|k| k.requires_refs)
        .expect("the runtime kit");
    let trains: Vec<_> = k
        .manifest
        .pieces
        .iter()
        .filter(|p| p.id.starts_with("train_"))
        .collect();
    assert!(trains.len() >= 2, "{} train pieces", trains.len());
    let mut e = vec![];
    for p in trains {
        assert!(runtime_painted(&p.id));
        let (doc, buffers, _) = plain(&k, p).unwrap();
        for i in 0..3 {
            let name = lod_mesh_name(&p.id, i);
            let m = mesh_named(&doc, &name).unwrap_or_else(|| panic!("{name} missing"));
            let prims = paint_prims(&m, &buffers);
            assert!(
                prims.iter().any(|(slot, c)| slot.ends_with("_body")
                    && c.as_ref().is_some_and(|c| c.iter().any(|v| v[3] > 0.5))),
                "{name}: no painted body vertex"
            );
            e.extend(paint_mask_errors(&p.id, &name, &prims));
        }
    }
    fail(e);
}

#[test]
fn tree_wind_uv_contract() {
    assert_eq!(
        wind_errors("t", "t_lod0", &tree_lod(0.0)),
        Vec::<String>::new()
    );
    let mut missing = tree_lod(0.0);
    missing[3].1 = None;
    assert_eq!(
        wind_errors("t", "t_lod1", &missing),
        vec!["t: t_lod1 has a primitive without TEXCOORD_1 (wind)".to_string()]
    );
    let mut out = tree_lod(0.0);
    out[4].1 = Some([1.2, 0.5]);
    let e = wind_errors("t", "t_lod0", &out);
    assert!(e.iter().any(|m| m.contains("outside [0, 1]")), "{e:?}");
    let e = wind_errors("t", "t_lod2", &tree_lod(0.3));
    assert!(
        e.iter()
            .any(|m| m.contains("lowest trunk vertex has wind U 0.3")),
        "{e:?}"
    );
    // A trunk base swaying: a vertex 0.4 m up with U 0.3.
    let mut base = tree_lod(0.0);
    base[2].1 = Some([0.3, 0.1]);
    let e = wind_errors("t", "t_lod0", &base);
    assert!(
        e.iter().any(|m| m.contains("below y 0.5 m (trunk base")),
        "{e:?}"
    );
    // A stiff canopy fringe, and a tree with no fringe cards at all.
    let mut stiff = tree_lod(0.0);
    stiff[4].1 = Some([0.1, 0.5]);
    stiff[5].1 = Some([0.2, 0.5]);
    let e = wind_errors("t", "t_lod0", &stiff);
    assert!(
        e.iter().any(|m| m.contains("fringe median wind U")),
        "{e:?}"
    );
    let bare: Vec<WindVert> = tree_lod(0.0)
        .into_iter()
        .map(|(p, w, _)| (p, w, false))
        .collect();
    let e = wind_errors("t", "t_lod0", &bare);
    assert!(e.iter().any(|m| m.contains("(0 fringe vertices)")), "{e:?}");
}

#[test]
fn wind_slots_carry_their_attribute() {
    let prim =
        |slot: &str, amp: Option<f32>, uv: Option<Vec<[f32; 2]>>| (slot.to_string(), amp, uv);
    let ok = [
        prim("reed", Some(0.5), Some(vec![[0.0, 0.3], [0.8, 0.3]])),
        prim("stone", Some(0.5), Some(vec![[0.0, 1.0]])),
        prim("lily", None, None),
    ];
    assert_eq!(wind_slot_errors("r", 0, &ok), Vec::<String>::new());
    let missing = [prim("reed", Some(0.5), None)];
    assert_eq!(
        wind_slot_errors("r", 1, &missing),
        vec!["r: r_lod1 wind slot reed has no TEXCOORD_1 (wind)".to_string()]
    );
    let out = [prim("reed", Some(0.5), Some(vec![[1.2, 0.0]]))];
    assert!(wind_slot_errors("r", 0, &out)[0].contains("outside [0, 1]"));
    let still = [prim("reed", Some(0.5), Some(vec![[0.0, 0.5]]))];
    assert!(wind_slot_errors("r", 0, &still)[0].contains("never sway"));
    assert!(wind_slot_errors("r", 2, &still).is_empty());
    let mixed = [
        prim("reed", Some(0.5), Some(vec![[0.5, 0.5]])),
        prim("stone", Some(0.4), Some(vec![[0.0, 0.5]])),
    ];
    assert!(wind_slot_errors("r", 0, &mixed)[0].contains("differ in amplitude"));
    let gale = [prim("reed", Some(2.0), Some(vec![[0.5, 0.5]]))];
    assert!(wind_slot_errors("r", 0, &gale)[0].contains("outside (0, 1]"));
}

/// Two 1 m² quads (four triangles) whose UV0 covers `uv_side`² each.
fn quads(uv_side: f32) -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>) {
    let pos = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
    ];
    let uv = vec![
        [0.0, 0.0],
        [uv_side, 0.0],
        [uv_side, uv_side],
        [0.0, uv_side],
    ];
    (pos, uv, vec![0, 1, 2, 0, 2, 3, 0, 1, 2, 0, 2, 3])
}

#[test]
fn texel_density_is_checked_per_material() {
    // 1/16 of a 1024 px texture over 1 m: 256 px/m on every face.
    let (pos, uv, idx) = quads(0.25);
    let d = face_densities(&pos, &uv, &idx, 1024.0);
    assert_eq!(d.len(), 4);
    assert!(d.iter().all(|x| (x - 256.0).abs() < 1e-3), "{d:?}");
    assert!(texel_errors("t", "t_leaves", &d).is_empty());
    // A tileable set on UV0 counts through its tileUvScale: same UVs at scale 0.5 halve the density.
    let low = face_densities(&pos, &uv, &idx, 0.5 * 1024.0);
    let e = texel_errors("t", "t_bark", &low);
    assert_eq!(
        e,
        vec!["t: t_bark median texel density 128.0 px/m < 256 (per material)".to_string()]
    );
    // The B1 boulders keep their own floor (owner A25), and only they do.
    assert!(texel_errors("outcrop_granite", "outcrop_granite_rock", &low).is_empty());
    let lower = face_densities(&pos, &uv, &idx, 0.375 * 1024.0);
    assert_eq!(
        texel_errors("boulder_granite", "boulder_granite_rock", &lower),
        vec![
            "boulder_granite: boulder_granite_rock median texel density 96.0 px/m < 100 (per material)"
                .to_string()
        ]
    );
    assert_eq!(median(&[3.0, 1.0, 2.0, 100.0]), 2.5);
    // A UV0 slot without an albedo to measure against is an error, not a skip.
    let (k, mut p) = fixture();
    p.maps.remove(&Channel::Albedo);
    let unique = Slot {
        unique: true,
        ..Default::default()
    };
    let err = uv0_texture_px(&k, &p, "fixture_x", &unique)
        .unwrap()
        .unwrap_err();
    assert!(
        err.contains("unique slot fixture_x but the piece has no albedo"),
        "{err}"
    );
    assert!(uv0_texture_px(&k, &p, "fixture_cap", &p.slots["fixture_cap"]).is_none());
}

/// Texel density is measured against the texture the GPU samples: road_tunnel_portal ships a 512²
/// PNG fallback albedo (owner O1) beside its 1024² KTX2, and its stone slot measures at 1024.
#[test]
fn density_reads_the_ktx2_width_not_a_smaller_png_fallback() {
    let kit = kits()
        .into_iter()
        .find(|k| k.root.ends_with("assets/kit"))
        .unwrap();
    let p = kit
        .manifest
        .pieces
        .iter()
        .find(|p| p.id == "road_tunnel_portal")
        .expect("road_tunnel_portal is in the kit");
    let stem = &p.maps[&Channel::Albedo];
    assert_eq!(
        png_width(&kit.root.join(map_file(stem, TextureFamily::Png))).unwrap(),
        512.0
    );
    let stone = &p.slots["road_tunnel_portal_stone"];
    assert_eq!(
        uv0_texture_px(&kit, p, "road_tunnel_portal_stone", stone)
            .unwrap()
            .unwrap(),
        1024.0
    );
}

/// A mesh's triangles in the runtime XZ plane: ([x, y, z] corners, slot name).
fn triangles_with_slot(
    m: &gltf::Mesh,
    buffers: &[gltf::buffer::Data],
) -> Vec<([[f32; 3]; 3], String)> {
    let mut out = vec![];
    for prim in m.primitives() {
        let name = prim.material().name().unwrap_or_default().to_string();
        let r = prim.reader(|b| Some(&buffers[b.index()]));
        let pos: Vec<[f32; 3]> = r.read_positions().map(|i| i.collect()).unwrap_or_default();
        let idx: Vec<u32> = r
            .read_indices()
            .map(|i| i.into_u32().collect())
            .unwrap_or_default();
        for &[a, b, c] in idx.as_chunks::<3>().0 {
            out.push((
                [pos[a as usize], pos[b as usize], pos[c as usize]],
                name.clone(),
            ));
        }
    }
    out
}

/// `tris` turned by `k` sixths about the tile's centre.
fn turned(tris: &[([[f32; 3]; 3], String)], k: usize) -> Vec<([[f32; 3]; 3], String)> {
    let (sin, cos) = (k as f32 * std::f32::consts::FRAC_PI_3).sin_cos();
    tris.iter()
        .map(|(t, name)| {
            let t = t.map(|[x, y, z]| [x * cos + z * sin, y, z * cos - x * sin]);
            (t, name.clone())
        })
        .collect()
}

/// Height and slot of the topmost upward triangle over runtime (x, z), if any.
fn surface_at(tris: &[([[f32; 3]; 3], String)], x: f32, z: f32) -> Option<(f32, &str)> {
    let mut best: Option<(f32, &str)> = None;
    for (t, name) in tris {
        let [a, b, c] = *t;
        let d = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]);
        if d.abs() < 1e-9 {
            continue; // vertical (skirt) or degenerate
        }
        let u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / d;
        let v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / d;
        if u < -1e-5 || v < -1e-5 || u + v > 1.0 + 1e-5 {
            continue;
        }
        let y = a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]);
        if best.is_none_or(|(h, _)| y > h) {
            best = Some((y, name.as_str()));
        }
    }
    best
}

/// forest_forest_edge_e<k> over forest_base (scripts/blender/kit/_forest_edge.py): variant k sits at
/// the base's local edge k, so over its slice core (inside both corner rays, before the inner dive at
/// 5.5 m) it must clear that wedge's cap, in the same LOD, wherever the cap shows its grass rim or
/// mossy band, and float no more than 3 cm over its litter floor (no hump). Each variant sees only
/// its own wedge: the cap is rotated by the runtime placement of edge k.
fn forest_edge_clearance(kit: &Kit, k: u8) -> Vec<String> {
    let id = format!("forest_forest_edge_e{k}");
    let find = |id: &str| kit.manifest.pieces.iter().find(|p| p.id == id);
    let (Some(edge), Some(base)) = (find(&id), find("forest_base")) else {
        return vec![format!("{id} or forest_base missing from the manifest")];
    };
    let (Ok((ed, eb, _)), Ok((bd, bb, _))) = (plain(kit, edge), plain(kit, base)) else {
        return vec![format!("{id} / forest_base: GLB did not load")];
    };
    let grass = |s: &str| s == "forest_base_rim" || s == "forest_base_edge";
    let tan30 = 30f32.to_radians().tan();
    let (s, c) = (60.0 * k as f32).to_radians().sin_cos();
    let mut e = vec![];
    for lod in 0..3 {
        let (Some(em), Some(bm)) = (
            mesh_named(&ed, &format!("{id}_lod{lod}")),
            mesh_named(&bd, &format!("forest_base_lod{lod}")),
        ) else {
            e.push(format!("{id} / forest_base: LOD{lod} mesh missing"));
            continue;
        };
        let (et, bt) = (triangles_with_slot(&em, &eb), triangles_with_slot(&bm, &bb));
        let (mut worst, mut float) = (f32::MAX, f32::MIN);
        for i in 0..55 {
            let x = APOTHEM - 0.05 - 0.1 * i as f32;
            for j in -90..=90 {
                let z = 0.1 * j as f32;
                if z.abs() > x * tan30 - 0.02 {
                    continue;
                }
                let Some((over, _)) = surface_at(&et, x, z) else {
                    e.push(format!("{id} LOD{lod}: hole at ({x}, {z})"));
                    continue;
                };
                let Some((h, slot)) = surface_at(&bt, x * c - z * s, x * s + z * c) else {
                    continue;
                };
                if grass(slot) {
                    worst = worst.min(over - h);
                } else {
                    float = float.max(over - h);
                }
            }
        }
        if worst == f32::MAX {
            e.push(format!("{id} LOD{lod}: no forest_base rim under the slice"));
        } else if worst < 0.002 {
            e.push(format!(
                "{id} LOD{lod}: {worst:.4} m over forest_base's rim (needs >= 0.002)"
            ));
        }
        if float > 0.03 {
            e.push(format!(
                "{id} LOD{lod}: floats {float:.4} m over forest_base's floor (hump; at most 0.03)"
            ));
        }
    }
    e
}

/// Each forest edge variant hides its own wedge's grass rim in every LOD with no hump over the
/// floor, and every variant has the same border section (the 17 edge-0 ring points at one height),
/// so a neighbour meets it whatever its own variant is.
#[test]
fn forest_edge_covers_the_base_rim() {
    let k = kits()
        .into_iter()
        .find(|k| {
            k.manifest
                .pieces
                .iter()
                .any(|p| p.id == "forest_forest_edge_e0")
        })
        .expect("runtime kit holds forest_forest_edge_e0");
    let mut e = vec![];
    let mut first: Option<Vec<(i64, i64)>> = None;
    for v in 0..6u8 {
        e.extend(forest_edge_clearance(&k, v));
        let id = format!("forest_forest_edge_e{v}");
        let p = k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
        assert_eq!(edge_kind(&k, p).as_deref(), Some("forest"), "{id}");
        for sec in lod_sections(&k, p, APOTHEM) {
            assert_eq!(sec.len(), 17, "{id} border section {sec:?}");
            assert!(sec.iter().all(|&(y, _)| y == sec[0].0), "{id} {sec:?}");
            let want = first.get_or_insert_with(|| sec.clone());
            assert!(
                same_section(&sec, want),
                "{id}: border section differs from e0's"
            );
        }
    }
    fail(e);
    assert_eq!(check_center_edge_joint(&k), Vec::<String>::new());
}

/// desert_desert_edge and its open-corner variants over desert_base (scripts/blender/kit/_desert_ground.py):
/// the base's outer band is level all round, so one overlay fits every edge. In every LOD it lies 2 to
/// 30 mm over that wedge, on each of the six edges, up to about its inner dive, with no hole; past the dive the base shows open sand,
/// never rim; and every variant has the same level border section, so any two meet across a seam.
/// Beside an open corner's ray it may sink up to 3.5 mm into the cap (`overlay_lod`).
#[test]
fn desert_edge_covers_the_base_rim() {
    // The overlay dives from 3.6 m in (`D_END - DIVE_RUN` in `_desert_ground.py`).
    overlay_covers_the_base_rim("desert_base", "desert", &["desert_base_sand"], "sand", 3.5);
}

/// The same contract for tundra_tundra_edge over tundra_base (`_tundra_ground.py`, a 3.15 m overlay).
#[test]
fn tundra_edge_covers_the_base_rim() {
    overlay_covers_the_base_rim("tundra_base", "tundra", &["tundra_base_moss"], "snow", 2.75);
}

/// The same contract for swamp_swamp_edge over both swamp bases (`_swamp_ground.py`, a 3.35 m overlay): two
/// tiles of either kind join under it.
#[test]
fn swamp_edge_covers_both_base_rims() {
    for base in ["swamp_base", "swamp_pool_base"] {
        overlay_covers_the_base_rim(base, "swamp", &["swamp_peat", "swamp_bed"], "marsh", 2.95);
    }
}

/// `ground`_`ground`_edge and its open-corner variants over base `base_id`, whose open floor is
/// the slots `floors`; `kind` is the overlay's lane kind and `reach` where its inner dive starts.
fn overlay_covers_the_base_rim(
    base_id: &str,
    ground: &str,
    floors: &[&str],
    kind: &str,
    reach: f32,
) {
    let k = kits().pop().unwrap();
    let find = |id: &str| k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
    let base = find(base_id);
    let (bd, bb, _) = plain(&k, base).unwrap();
    let tan30 = 30f32.to_radians().tan();
    let mut e = vec![];
    let mut first: Option<Vec<(i64, i64)>> = None;
    // Each variant with its open sides (previous edge at -z, next at +z).
    for (variant, open) in [
        ("", [false, false]),
        ("_t00", [true, true]),
        ("_t01", [true, false]),
        ("_t10", [false, true]),
    ] {
        let id = format!("{ground}_{ground}_edge{variant}");
        let p = find(&id);
        assert_eq!(edge_kind(&k, p).as_deref(), Some(kind), "{id}");
        let (ed, eb, _) = plain(&k, p).unwrap();
        for lod in 0..3 {
            let et = triangles_with_slot(&mesh_named(&ed, &format!("{id}_lod{lod}")).unwrap(), &eb);
            let bm = mesh_named(&bd, &format!("{base_id}_lod{lod}")).unwrap();
            // The overlay lies on all six edges, and the base's relief differs under each.
            let turned: Vec<_> = (0..6)
                .map(|k| turned(&triangles_with_slot(&bm, &bb), k))
                .collect();
            for (edge, i) in (0..6).flat_map(|k| (0..60).map(move |i| (k, i))) {
                let bt = &turned[edge];
                let x = APOTHEM - 0.05 - 0.1 * i as f32;
                for z in (-80..=80).map(|j| 0.1 * j as f32) {
                    if z.abs() > x * tan30 - 0.02 {
                        continue;
                    }
                    let Some((h, slot)) = surface_at(bt, x, z) else {
                        e.push(format!(
                            "{base_id} LOD{lod} edge {edge}: hole at ({x}, {z})"
                        ));
                        continue;
                    };
                    let depth = APOTHEM - x;
                    if depth > reach {
                        if !floors.contains(&slot) {
                            e.push(format!(
                                "{id} LOD{lod} edge {edge}: {slot} past the overlay at ({x}, {z})"
                            ));
                        }
                        continue;
                    }
                    // Beside an open corner's ray it sinks into the cap, both drawing one colour.
                    let ray = (x * tan30 - z.abs()) * 30f32.to_radians().cos();
                    let sinks = open[usize::from(z > 0.0)] && ray < 0.7;
                    let low = if sinks { -0.0035 } else { 0.002 };
                    match surface_at(&et, x, z) {
                        None => e.push(format!("{id} LOD{lod}: hole at ({x}, {z})")),
                        Some((over, _)) if !(low..=0.03).contains(&(over - h)) => e.push(format!(
                            "{id} LOD{lod} edge {edge}: {:.4} m over the base at ({x}, {z})",
                            over - h
                        )),
                        _ => {}
                    }
                }
            }
        }
        for sec in lod_sections(&k, p, APOTHEM) {
            assert!(sec.iter().all(|&(y, _)| y == sec[0].0), "{id} {sec:?}");
            let ends = |s: &[(i64, i64)]| vec![s[0], s[s.len() - 1]];
            let want = first.get_or_insert_with(|| ends(&sec));
            assert!(same_section(&ends(&sec), want), "{id}: border section");
        }
    }
    e.truncate(20);
    fail(e);
}

/// Townspeople's motion and clothing contract (`docs/kit/town-contract.md` People) on the shipped, compressed
/// GLBs: one primitive in every LOD with TEXCOORD_1, V a part code, U 0 on the body, each limb on its own
/// side and reaching weight 1, no triangle joining two limbs, and the pivots of the bake report's `person`
/// block in order. Once `hex_render::person::RIGS` has the piece, compare it with that block here too.
#[test]
fn person_pieces_carry_motion_data_in_every_lod() {
    let kit = kits().pop().unwrap();
    let mut e = vec![];
    for p in kit
        .manifest
        .pieces
        .iter()
        .filter(|p| p.id.starts_with("person_"))
    {
        let report = repo().join(format!("assets-source/kit/{}/bake-report.json", p.id));
        let report: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(report).unwrap()).unwrap();
        let y = |k: &str| report["person"][k].as_f64().unwrap();
        let order = ["ankleY", "kneeY", "hipY", "elbowY", "shoulderY", "height"];
        if !order.windows(2).all(|w| y(w[0]) < y(w[1])) {
            e.push(format!("{}: pivots out of order", p.id));
        }
        let (doc, buffers, _) = plain(&kit, p).unwrap();
        for lod in 0..3 {
            let mesh = format!("{}_lod{lod}", p.id);
            let Some(m) = mesh_named(&doc, &mesh) else {
                e.push(format!("{mesh} missing"));
                continue;
            };
            if m.primitives().count() != 1 {
                e.push(format!("{mesh}: more than one primitive"));
            }
            for prim in m.primitives() {
                let r = prim.reader(|b| Some(&buffers[b.index()]));
                let pos: Vec<[f32; 3]> = r.read_positions().unwrap().collect();
                let Some(uv) = r.read_tex_coords(1) else {
                    e.push(format!("{mesh}: no TEXCOORD_1 (motion)"));
                    continue;
                };
                let motion: Vec<[f32; 2]> = uv.into_f32().collect();
                let part: Vec<usize> = motion.iter().map(|m| (m[1] * 8.0) as usize).collect();
                let mut top = [0.0f32; 8];
                for ((q, [u, v]), &k) in pos.iter().zip(&motion).zip(&part) {
                    if k > 6 || (v - (k as f32 + 0.5) / 8.0).abs() > 1e-3 {
                        e.push(format!("{mesh}: V {v} is no part code"));
                        break;
                    }
                    let side_ok = !(2..=5).contains(&k) || (q[0] > 0.0) == k.is_multiple_of(2);
                    if (k == 0 && *u != 0.0) || !(0.0..=1.0).contains(u) || !side_ok {
                        e.push(format!("{mesh}: part {k} weight {u} at {q:?}"));
                        break;
                    }
                    top[k] = top[k].max(*u);
                }
                if !(2..=5).all(|k| top[k] == 1.0) {
                    e.push(format!("{mesh}: limb weights reach {top:?}"));
                }
                let idx: Vec<u32> = r.read_indices().unwrap().into_u32().collect();
                let limb = |i: u32| Some(part[i as usize]).filter(|k| (2..=5).contains(k));
                if idx.as_chunks::<3>().0.iter().any(|t| {
                    let l: Vec<usize> = t.iter().filter_map(|&i| limb(i)).collect();
                    l.windows(2).any(|w| w[0] != w[1])
                }) {
                    e.push(format!("{mesh}: a triangle joins two limbs"));
                }
            }
        }
    }
    fail(e);
}

/// Farm animal motion contract (`hex_render::animal`, `_animals.py` `Motion`) on the shipped,
/// compressed GLBs: every animal piece has a rig, its slots take `FLAG_ANIMAL` and never
/// `FLAG_FOLIAGE` (its `MeshTag` is the motion word, not a season index), and every primitive of
/// every LOD carries TEXCOORD_1 with all four leg codes (nearest bucket), the legs below the hip
/// pivot on their own side and end, and head weights up to 1 at the muzzle. So every LOD poses
/// the same way.
#[test]
fn animal_pieces_carry_motion_data_in_every_lod() {
    use hex_render::{
        animal,
        kit_material::{FLAG_ANIMAL, FLAG_FOLIAGE, params_for, slot_requests},
    };
    let kit = kits().pop().unwrap();
    let mut e = vec![];
    let mut seen = 0;
    for p in &kit.manifest.pieces {
        let Some(rig) = animal::rig(&p.id) else {
            assert!(
                !p.id.starts_with("animal_"),
                "{}: an animal without a rig",
                p.id
            );
            continue;
        };
        seen += 1;
        for (name, slot) in &p.slots {
            let r = slot_requests(&kit.manifest, p, slot, TextureFamily::Png).unwrap();
            let flags = params_for(&r, hex_render::KitHooks::None).flags;
            if flags & FLAG_ANIMAL == 0 || flags & FLAG_FOLIAGE != 0 {
                e.push(format!("{}: slot {name} flags {flags:#x}", p.id));
            }
        }
        let (doc, buffers, _) = plain(&kit, p).unwrap();
        for lod in 0..3 {
            let mesh = format!("{}_lod{lod}", p.id);
            let Some(m) = mesh_named(&doc, &mesh) else {
                e.push(format!("{mesh} missing"));
                continue;
            };
            let mut legs = [0usize; 4];
            let mut head_max = 0.0f32;
            for prim in m.primitives() {
                let r = prim.reader(|b| Some(&buffers[b.index()]));
                let pos: Vec<[f32; 3]> = r.read_positions().unwrap().collect();
                let Some(uv) = r.read_tex_coords(1) else {
                    e.push(format!("{mesh}: a primitive without TEXCOORD_1 (motion)"));
                    continue;
                };
                for (q, [u, v]) in pos.iter().zip(uv.into_f32()) {
                    if u > 0.0 {
                        let k = ((v * 4.0 - 0.5).round().max(0.0) as usize).min(3);
                        legs[k] += 1;
                        let (left, front) = (k.is_multiple_of(2), k < 2);
                        if q[1] >= rig.hip_y || (q[0] > 0.0) != left || (q[2] > 0.0) != front {
                            e.push(format!("{mesh}: leg {k} vertex at {q:?}"));
                            break;
                        }
                    } else {
                        head_max = head_max.max(v);
                    }
                }
            }
            if legs.contains(&0) {
                e.push(format!("{mesh}: leg vertices {legs:?}"));
            }
            if (head_max - 1.0).abs() > 1e-3 {
                e.push(format!("{mesh}: head weight max {head_max}"));
            }
        }
    }
    assert_eq!(seen, animal::RIGS.len());
    fail(e);
}

/// Paths cited in a provenance or approval record's strings that are not committed evidence: any
/// `target/` or `e2e/test-results/` path anywhere in the record, and, in the approval notes, a repo
/// path (one starting with a tracked top-level directory) that names no tracked file or directory.
/// Patterns (`<id>`, `{a,b}`, `*`) are not checked.
fn citation_errors(src: &str, v: &serde_json::Value, tracked: &BTreeSet<String>) -> Vec<String> {
    fn strings<'a>(v: &'a serde_json::Value, in_approvals: bool, out: &mut Vec<(&'a str, bool)>) {
        match v {
            serde_json::Value::String(s) => out.push((s, in_approvals)),
            serde_json::Value::Array(a) => a.iter().for_each(|x| strings(x, in_approvals, out)),
            serde_json::Value::Object(o) => o
                .iter()
                .for_each(|(k, x)| strings(x, in_approvals || k == "approvals", out)),
            _ => {}
        }
    }
    let tops: BTreeSet<&str> = tracked
        .iter()
        .filter_map(|f| f.split_once('/'))
        .map(|(t, _)| t)
        .collect();
    let is_tracked = |t: &str| {
        let dir = format!("{}/", t.trim_end_matches('/'));
        tracked.contains(t)
            || tracked
                .range(dir.clone()..)
                .next()
                .is_some_and(|f| f.starts_with(&dir))
    };
    let mut found = vec![];
    // An approval record on its own (approval.json, approvals.json) is all approval notes.
    let whole = v.get("approvals").is_none() && (v.is_array() || v.get("gate").is_some());
    strings(v, whole, &mut found);
    let mut e = vec![];
    for (s, in_approvals) in found {
        let tokens = s.split(|c: char| !(c.is_ascii_alphanumeric() || "_./*{}<>-".contains(c)));
        for t in tokens
            .map(|t| t.trim_end_matches('.'))
            .filter(|t| t.contains('/'))
        {
            if t.starts_with("target/") || t.starts_with("e2e/test-results/") {
                e.push(format!("{src}: cites {t}, which is never committed (cite the committed file or drop the claim)"));
            } else if in_approvals
                && !t.contains(['*', '{', '}', '<', '>'])
                && t.split_once('/').is_some_and(|(top, _)| tops.contains(top))
                && !is_tracked(t)
            {
                e.push(format!("{src}: cites {t}, which is not a committed file"));
            }
        }
    }
    e
}

/// The repo's tracked files (repo-relative, "/" separators), from git.
fn tracked_files() -> BTreeSet<String> {
    let out = std::process::Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(repo())
        .output()
        .expect("git ls-files (this check needs the tracked file list)");
    assert!(out.status.success(), "git ls-files failed");
    String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(String::from)
        .collect()
}

/// Every provenance, piece approvals.json and reference approval.json cites only committed
/// evidence (`citation_errors`). Reads the tracked file list from git.
#[test]
fn provenance_notes_cite_only_committed_files() {
    let tracked = tracked_files();
    let records: Vec<&String> = tracked
        .iter()
        .filter(|f| {
            let name = f.rsplit('/').next().unwrap_or_default();
            (f.starts_with("assets-source/kit/")
                && (name == "provenance.json" || name == "approvals.json"))
                || (f.starts_with("assets-source/refs/") && name == "approval.json")
                || (f.starts_with("crates/hex-render/tests/fixtures/kit/")
                    && name == "provenance.json")
        })
        .collect();
    assert!(records.len() > 100, "found only {} records", records.len());
    let mut e = vec![];
    for f in records {
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(repo().join(f)).unwrap()).unwrap();
        e.extend(citation_errors(f, &v, &tracked));
    }
    fail(e);
}

#[test]
fn citations_must_be_committed_files() {
    let tracked: BTreeSet<String> = [
        "docs/checkpoints/a/shot.jpg",
        "scripts/refs/contact-sheet.mjs",
        "assets-source/refs/x/ref-1.jpg",
    ]
    .map(String::from)
    .into();
    let errs = |s: &str| {
        citation_errors(
            "t",
            &serde_json::json!({"approvals": [{"notes": s}]}),
            &tracked,
        )
    };
    for ok in [
        "Approved from docs/checkpoints/a/shot.jpg and docs/checkpoints/a/.",
        "Reviewed in chat on a contact sheet (scripts/refs/contact-sheet.mjs).",
        "Review assets-source/kit/<id>/renders/ later.",
        "No paths at all, 1.5 m/s and a/b.",
    ] {
        assert_eq!(errs(ok), Vec::<String>::new(), "{ok}");
    }
    for (bad, want) in [
        (
            "Lossless at `target/shots/kit-tree.png`.",
            "target/shots/kit-tree.png",
        ),
        (
            "See e2e/test-results/web-kit.png",
            "e2e/test-results/web-kit.png",
        ),
        (
            "Reviewed from assets-source/refs/contact-sheet.png in chat.",
            "assets-source/refs/contact-sheet.png",
        ),
    ] {
        let e = errs(bad);
        assert!(e.iter().any(|m| m.contains(want)), "want {want:?} in {e:?}");
    }
    // A target/ path anywhere in the record fails, not only in approval notes.
    let e = citation_errors(
        "t",
        &serde_json::json!({"bake": {"evidence": "target/kit-stage/x.png"}}),
        &tracked,
    );
    assert!(
        e.iter().any(|m| m.contains("target/kit-stage/x.png")),
        "{e:?}"
    );
}

/// Folders under `assets/kit/p1/` and `assets-source/kit/` that hold no single piece, with why.
const NOT_PIECE_FOLDERS: &[(&str, &str)] = &[
    (
        "assets/kit/p1/ibl",
        "the image-based light keyframes, noon, dawn, dusk and night (crates/hex-render/src/lighting.rs)",
    ),
    ("assets/kit/p1/materials", "the tileable material sets"),
    (
        "assets/kit/p1/fixture_tile",
        "the fixture's probe tileable set (kit_src=fixture_tiled)",
    ),
    (
        "assets-source/kit/materials",
        "the tileable material sets' sources",
    ),
    (
        "assets-source/kit/forest_forest_edge",
        "family notes and shots of forest_forest_edge_e0 to _e5",
    ),
];

/// Tracked kit artifacts of a piece not in `ids`: a generator `scripts/blender/kit/<id>.py`, a
/// source folder `assets-source/kit/<id>/` or a runtime folder `assets/kit/p1/<id>/`. Helpers
/// (`_*.py`), material-set generators (`mat_*.py`) and `NOT_PIECE_FOLDERS` are exempt.
fn orphan_kit_artifacts(tracked: &BTreeSet<String>, ids: &BTreeSet<String>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for f in tracked {
        if let Some(name) = f.strip_prefix("scripts/blender/kit/") {
            if let Some(id) = name.strip_suffix(".py")
                && !id.contains('/')
                && !id.starts_with('_')
                && !id.starts_with("mat_")
                && !ids.contains(id)
            {
                out.insert(f.clone());
            }
            continue;
        }
        for root in ["assets/kit/p1/", "assets-source/kit/"] {
            if let Some((id, _)) = f.strip_prefix(root).and_then(|r| r.split_once('/')) {
                let dir = format!("{root}{id}");
                if !ids.contains(id) && !NOT_PIECE_FOLDERS.iter().any(|(d, _)| *d == dir) {
                    out.insert(format!("{dir}/"));
                }
            }
        }
    }
    out
}

/// A piece that leaves the manifest takes its generator, source folder and runtime folder with it
/// (the six river dressing centres stayed on disk after leaving it, 2026-10-26). Ids come from the
/// runtime kit and the gate fixture; tracked files only.
#[test]
fn no_kit_artifacts_outside_the_manifest() {
    let tracked = tracked_files();
    let ids: BTreeSet<String> = kits()
        .iter()
        .flat_map(|k| k.manifest.pieces.iter().map(|p| p.id.clone()))
        .collect();
    let orphans = orphan_kit_artifacts(&tracked, &ids);
    assert!(
        orphans.is_empty(),
        "kit artifacts of pieces not in assets/kit/manifest.json (delete them, or land the \
         manifest entry):\n  {}",
        orphans.into_iter().collect::<Vec<_>>().join("\n  ")
    );
    for (dir, why) in NOT_PIECE_FOLDERS {
        assert!(
            tracked.iter().any(|f| f.starts_with(&format!("{dir}/"))),
            "NOT_PIECE_FOLDERS lists {dir} ({why}), which holds no tracked file"
        );
    }
}

#[test]
fn orphan_kit_artifacts_names_each_kind() {
    let tracked: BTreeSet<String> = [
        "scripts/blender/kit/gone.py",
        "scripts/blender/kit/kept.py",
        "scripts/blender/kit/_helper.py",
        "scripts/blender/kit/mat_grass.py",
        "assets-source/kit/gone/provenance.json",
        "assets-source/kit/kept/provenance.json",
        "assets-source/kit/materials/grass/provenance.json",
        "assets/kit/p1/gone/gone.glb",
        "assets/kit/p1/gone/gone.masks.png",
        "assets/kit/p1/kept/kept.glb",
        "assets/kit/p1/ibl/noon.diffuse.ktx2",
        "assets/kit/p1/ibl/night.diffuse.ktx2",
    ]
    .map(String::from)
    .into();
    let ids: BTreeSet<String> = ["kept".to_string()].into();
    let want: BTreeSet<String> = [
        "scripts/blender/kit/gone.py",
        "assets-source/kit/gone/",
        "assets/kit/p1/gone/",
    ]
    .map(String::from)
    .into();
    assert_eq!(orphan_kit_artifacts(&tracked, &ids), want);
}

/// (piece, slot) pairs whose owner-approved LOD2 left the slot out before the LOD2 slot rule
/// (2026-10-25) and record no reason. Shrink only: a rebuild records its reason in the bake
/// report's `lod2Drops` and leaves this list (`lod_slot_errors`).
const LOD2_DROPS_BEFORE_RULE: &[(&str, &str)] = &[
    ("rail_junction_center", "rail_lever"),
    ("rail_road_crossing_center", "rail_crossing_gate"),
    ("house_pad", "house_pad_edging"),
    ("bakery_pad", "bakery_pad_edging"),
    ("house_cottage", "house_cottage_frame"),
    ("house_cottage", "house_cottage_timber"),
    ("house_twostorey", "house_twostorey_frame"),
    ("house_longhouse", "house_longhouse_frame"),
    ("house_longhouse", "house_longhouse_stone"),
    ("house_longhouse", "house_longhouse_timber"),
    ("house_twostorey_b", "house_twostorey_b_frame"),
    ("house_twostorey_b", "house_twostorey_b_stone"),
    ("house_twostorey_c", "house_twostorey_c_frame"),
    ("house_twostorey_c", "house_twostorey_c_pots"),
    ("house_twostorey_c", "house_twostorey_c_stone"),
    ("house_twostorey_c", "house_twostorey_c_timber"),
    ("house_cottage_b", "house_cottage_b_pots"),
    ("house_cottage_b", "house_cottage_b_timber"),
    ("well_stone", "well_stone_iron"),
    ("well_stone", "well_stone_rope"),
    ("well_stone_b", "well_stone_b_iron"),
    ("well_stone_b", "well_stone_b_rope"),
    ("windmill_b", "windmill_b_door"),
    ("windmill_b", "windmill_b_glass"),
    ("barn_red", "barn_red_stone"),
    ("barn_red_b", "barn_red_b_stone"),
    ("bakery_shop", "bakery_shop_display_glass"),
    ("bakery_shop", "bakery_shop_frame"),
    ("bakery_shop", "bakery_shop_stone"),
    ("bakery_shop_b", "bakery_shop_b_display_glass"),
    ("bakery_shop_b", "bakery_shop_b_frame"),
    ("bakery_shop_b", "bakery_shop_b_stone"),
    ("rail_station_platform", "rail_station_glass"),
    ("rail_station_platform", "rail_station_iron"),
    ("rail_station_shelter", "rail_station_timber"),
    ("boat_rowing", "boat_rowing_bronze"),
    ("boat_sail", "boat_sail_wicker"),
    ("river_spring_center", "river_lily"),
];

/// The slots (material names) of each LOD: the body, the rotor and any extra part meshes.
fn lod_slots(doc: &gltf::Document, id: &str) -> [BTreeSet<String>; 3] {
    [0, 1, 2].map(|lod| {
        let (body, rotor) = (format!("{id}_lod{lod}"), format!("{id}_rotor_lod{lod}"));
        doc.meshes()
            .filter(|m| {
                m.name()
                    .is_some_and(|n| n == body || n == rotor || part_of(id, lod, n).is_some())
            })
            .flat_map(|m| {
                m.primitives()
                    .filter_map(|p| p.material().name().map(str::to_owned))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// Owner A2 Q4 (2026-10-21): every piece has a middle LOD. Every LOD0 slot is drawn in LOD1 (the
/// runtime pairs LOD meshes per slot, so a slot LOD1 leaves out is not drawn from 150 to 400 m).
fn lod1_slot_errors(id: &str, slots: &[BTreeSet<String>; 3]) -> Vec<String> {
    slots[0]
        .difference(&slots[1])
        .map(|s| format!("{id}: LOD0 slot {s} has no LOD1 geometry (every slot has a middle LOD)"))
        .collect()
}

/// A slot leaves LOD2 only with a measured reason in provenance (`bake.lod2Drops[slot]`: the part's
/// size in pixels at 400 m, or the LOD2 ceiling it would break) or a `LOD2_DROPS_BEFORE_RULE`
/// entry, and a recorded reason names a LOD0 slot that LOD2 leaves out.
fn lod2_drop_errors(
    id: &str,
    slots: &[BTreeSet<String>; 3],
    lod2_drops: &serde_json::Value,
    before_rule: &[(&str, &str)],
) -> Vec<String> {
    let mut e = vec![];
    for s in slots[0].difference(&slots[2]) {
        let reason = lod2_drops[s.as_str()].as_str().unwrap_or_default().trim();
        if reason.is_empty() && !before_rule.contains(&(id, s.as_str())) {
            e.push(format!(
                "{id}: LOD0 slot {s} has no LOD2 geometry and provenance bake.lod2Drops gives no reason"
            ));
        }
    }
    if let Some(m) = lod2_drops.as_object() {
        for s in m.keys() {
            if !slots[0].contains(s) || slots[2].contains(s) {
                e.push(format!(
                    "{id}: bake.lod2Drops names {s}, which is not a LOD0 slot LOD2 leaves out"
                ));
            }
        }
    }
    e
}

/// Every manifest piece's slots per LOD, decoded through the `kit://` rewrite.
fn kit_lod_slots(e: &mut Vec<String>) -> Vec<(PieceEntry, [BTreeSet<String>; 3])> {
    let mut out = vec![];
    for k in kits() {
        for p in &k.manifest.pieces {
            match plain(&k, p) {
                Ok((doc, _, _)) => out.push((p.clone(), lod_slots(&doc, &p.id))),
                Err(err) => e.push(err),
            }
        }
    }
    out
}

#[test]
fn every_lod0_slot_is_drawn_in_lod1() {
    let mut e = vec![];
    for (p, slots) in kit_lod_slots(&mut e) {
        e.extend(lod1_slot_errors(&p.id, &slots));
    }
    fail(e);
}

/// Named for provenance so `make kit-provenance`, which runs the gate before writing provenance,
/// skips it (`--skip provenance`) like the other provenance checks.
#[test]
fn provenance_explains_every_slot_lod2_leaves_out() {
    let mut e = vec![];
    let mut dropped = BTreeSet::new();
    for (p, slots) in kit_lod_slots(&mut e) {
        let prov: serde_json::Value = std::fs::read_to_string(repo().join(&p.provenance))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        e.extend(lod2_drop_errors(
            &p.id,
            &slots,
            &prov["bake"]["lod2Drops"],
            LOD2_DROPS_BEFORE_RULE,
        ));
        for s in slots[0].difference(&slots[2]) {
            dropped.insert((p.id.clone(), s.clone()));
        }
    }
    for (id, s) in LOD2_DROPS_BEFORE_RULE {
        if !dropped.contains(&(id.to_string(), s.to_string())) {
            e.push(format!(
                "{id}: LOD2_DROPS_BEFORE_RULE lists {s}, which LOD2 now carries: remove it"
            ));
        }
    }
    fail(e);
}

#[test]
fn gate_catches_a_slot_missing_from_lod1_or_leaving_lod2_without_a_reason() {
    let set = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>();
    let slots = [set(&["a", "b", "c"]), set(&["a", "b"]), set(&["a"])];
    let e = lod1_slot_errors("p", &slots);
    assert!(e.iter().any(|m| m.contains("slot c has no LOD1")), "{e:?}");
    let none = serde_json::Value::Null;
    let e = lod2_drop_errors("p", &slots, &none, &[]);
    assert!(e.iter().any(|m| m.contains("slot b has no LOD2")), "{e:?}");
    assert!(e.iter().any(|m| m.contains("slot c has no LOD2")), "{e:?}");
    let full = [set(&["a", "b"]), set(&["a", "b"]), set(&["a"])];
    assert_eq!(lod1_slot_errors("p", &full), Vec::<String>::new());
    let why = serde_json::json!({"b": "under a pixel at 400 m: 0.05 m (0.16 px)"});
    assert_eq!(
        lod2_drop_errors("p", &full, &why, &[]),
        Vec::<String>::new()
    );
    assert_eq!(
        lod2_drop_errors("p", &full, &none, &[("p", "b")]),
        Vec::<String>::new()
    );
    let blank = serde_json::json!({"b": "  "});
    assert_eq!(lod2_drop_errors("p", &full, &blank, &[]).len(), 1);
    // A reason for a slot that LOD2 does carry is stale.
    let stale = serde_json::json!({"a": "gone"});
    let e = lod2_drop_errors("p", &full, &stale, &[("p", "b")]);
    assert!(e.iter().any(|m| m.contains("lod2Drops names a")), "{e:?}");
}

// ---------------------------------------------------------------------------------------------
// Matte foliage (card "Bushes render too shiny in play", 2026-10-27).

/// Floor on the median perceptual roughness of every foliage slot over its opaque texels. Leaves
/// at 0.50-0.64 caught the sun as a sheen in play; the matted verge bushes, hazel and bramble
/// measure a median of 0.80-0.81 (texels 0.72-0.85), the grass set 0.855.
const FOLIAGE_ROUGHNESS_MIN: f32 = 0.7;

/// (piece, slot) foliage slots allowed under [`FOLIAGE_ROUGHNESS_MIN`]. Shrink only: a slot that
/// now passes, or no longer exists, is an error (`foliage_roughness_errors`). When the rule landed
/// (2026-10-27) it held 21 slots; the owner's A35 O1 (2026-10-27, "go with O1 for foliage") matted
/// the oaks, dune grass and ferns and kept the holly glossy. Medians from `print_foliage_roughness`.
const GLOSSY_FOLIAGE_BEFORE_RULE: &[(&str, &str)] = &[
    // Holly, glossy by owner decision (A35 O1, 2026-10-27): a holly's leaves are glossy, and its
    // generator draws a "dark, glossy blue-green evergreen". 0.369.
    ("shrub_forest_b", "shrub_forest_b_leaves"),
];

/// Foliage slots (`hooks::is_foliage`) that are flower parts, not leaves: the matte rule does not
/// measure them (owner A35 O1, 2026-10-27: flowers are not leaves). The white water lily's petals
/// (`lily_cluster_b`) and the pink bud (`lily_cluster_c`) keep their roughness factor 0.6. Matched
/// by slot name, in every piece; a name no manifest piece draws as a foliage slot is stale
/// (`flower_slot_errors`).
const FOLIAGE_FLOWER_SLOTS: &[&str] = &["water_lily_petal", "water_lily_bud"];

/// One foliage slot's roughness as the runtime shades it, in one LOD (`None`: the same in every
/// LOD, a tileable set or a factor).
struct FoliageRoughness {
    piece: String,
    slot: String,
    lod: Option<usize>,
    /// Where the value comes from: `orm` (the piece's ORM G), `set <id>` or `factor`.
    source: String,
    /// Sorted ascending.
    values: Vec<f32>,
}

impl FoliageRoughness {
    fn quantile(&self, q: f32) -> f32 {
        let n = self.values.len();
        if n == 0 {
            return 0.0;
        }
        self.values[((n - 1) as f32 * q).round() as usize]
    }
}

/// Texel indices (row-major, deduplicated) whose centres lie inside any of `tris` (UV0) on a
/// `w` × `h` map.
fn texels_inside(tris: &[[[f32; 2]; 3]], w: u32, h: u32) -> Vec<usize> {
    let mut hit = vec![false; (w * h) as usize];
    for t in tris {
        let p = t.map(|v| [v[0] * w as f32, v[1] * h as f32]);
        let lo = |k: usize| p.iter().map(|v| v[k]).fold(f32::MAX, f32::min).max(0.0) as u32;
        let hi = |k: usize, n: u32| {
            (p.iter()
                .map(|v| v[k])
                .fold(f32::MIN, f32::max)
                .ceil()
                .max(0.0) as u32)
                .min(n)
        };
        let edge = |a: [f32; 2], b: [f32; 2], q: [f32; 2]| {
            (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])
        };
        let area = edge(p[0], p[1], p[2]);
        if area == 0.0 {
            continue;
        }
        for y in lo(1)..hi(1, h) {
            for x in lo(0)..hi(0, w) {
                let q = [x as f32 + 0.5, y as f32 + 0.5];
                let e = [
                    edge(p[1], p[2], q),
                    edge(p[2], p[0], q),
                    edge(p[0], p[1], q),
                ];
                if e.iter().all(|&v| v * area >= 0.0) {
                    hit[(y * w + x) as usize] = true;
                }
            }
        }
    }
    hit.iter()
        .enumerate()
        .filter_map(|(i, &b)| b.then_some(i))
        .collect()
}

/// The roughness each foliage slot of `p` is shaded with (`hooks::is_foliage`: alpha-tested, a
/// non-bark tree slot, or `"foliage": true`; not the [`FOLIAGE_FLOWER_SLOTS`]), read where the
/// runtime reads it
/// (`kit_material::build_material`): a unique slot with the piece's ORM takes ORM G (factor 1.0)
/// over the texels inside its UV0 triangles in each LOD that draws it, only those with albedo A
/// above its `alphaCutoff` when it has one; a tileable slot takes its set's ORM G (every texel); an
/// untextured slot takes its `roughness` factor (default 1.0).
fn foliage_roughness(kit: &hooks::Kit, p: &PieceEntry) -> Result<Vec<FoliageRoughness>, String> {
    let png = |stem: &str| hooks::decode_masks(&kit.root.join(map_file(stem, TextureFamily::Png)));
    let mut out = vec![];
    let foliage: Vec<(&String, &Slot)> = p
        .slots
        .iter()
        .filter(|(n, s)| {
            hex_render::hooks::is_foliage(p, s) && !FOLIAGE_FLOWER_SLOTS.contains(&n.as_str())
        })
        .collect();
    if foliage.is_empty() {
        return Ok(out);
    }
    let row = |slot: &str, lod, source: String, mut values: Vec<f32>| {
        values.sort_by(f32::total_cmp);
        FoliageRoughness {
            piece: p.id.clone(),
            slot: slot.to_string(),
            lod,
            source,
            values,
        }
    };
    let piece_maps = match (p.maps.get(&Channel::Orm), p.maps.get(&Channel::Albedo)) {
        (Some(o), Some(a)) if foliage.iter().any(|(_, s)| s.unique) => Some((png(o)?, png(a)?)),
        _ => None,
    };
    let lod_tris = (0..3)
        .map(|lod| hooks::slot_triangles(kit, p, lod))
        .collect::<Result<Vec<_>, _>>()?;
    for (name, slot) in foliage {
        if let (true, Some(((ow, oh, orm), (aw, ah, alb)))) = (slot.unique, &piece_maps) {
            for (lod, tris) in lod_tris.iter().enumerate() {
                let Some((_, t)) = tris.iter().find(|(n, _)| n == name) else {
                    if lod == 0 {
                        return Err(format!("{}: LOD0 does not draw {name}", p.id));
                    }
                    continue;
                };
                let values = texels_inside(t, *ow, *oh)
                    .into_iter()
                    .filter(|&i| {
                        let Some(cut) = slot.alpha_cutoff else {
                            return true;
                        };
                        let (x, y) = (i as u32 % ow, i as u32 / ow);
                        let ax = (((x as f32 + 0.5) / *ow as f32 * *aw as f32) as u32).min(aw - 1);
                        let ay = (((y as f32 + 0.5) / *oh as f32 * *ah as f32) as u32).min(ah - 1);
                        alb[((ay * aw + ax) * 4 + 3) as usize] as f32 / 255.0 > cut
                    })
                    .map(|i| orm[i * 4 + 1] as f32 / 255.0)
                    .collect();
                out.push(row(name, Some(lod), "orm".into(), values));
            }
        } else if let Some(set) = &slot.tileable {
            let stem = kit
                .manifest
                .materials
                .get(set)
                .and_then(|s| s.maps.get(&Channel::Orm))
                .ok_or_else(|| format!("{}: {name} set {set} has no ORM", p.id))?;
            let (_, _, orm) = png(stem)?;
            let values = orm
                .as_chunks::<4>()
                .0
                .iter()
                .map(|t| t[1] as f32 / 255.0)
                .collect();
            out.push(row(name, None, format!("set {set}"), values));
        } else {
            let values = vec![slot.roughness.unwrap_or(1.0)];
            out.push(row(name, None, "factor".into(), values));
        }
    }
    Ok(out)
}

/// Every measured foliage slot keeps its median roughness at or above [`FOLIAGE_ROUGHNESS_MIN`]
/// in every LOD unless `allow` lists it; a slot with no opaque texel cannot be measured; an `allow`
/// entry whose slot passes everywhere, or is not measured at all, is stale.
fn foliage_roughness_errors(rows: &[FoliageRoughness], allow: &[(&str, &str)]) -> Vec<String> {
    let mut e = vec![];
    let mut glossy = BTreeSet::new();
    for r in rows {
        let at = r.lod.map_or(String::new(), |l| format!(" lod{l}"));
        if r.values.is_empty() {
            e.push(format!(
                "{}{at}: {} has no opaque texel to measure roughness on",
                r.piece, r.slot
            ));
            continue;
        }
        let m = median(&r.values);
        if m >= FOLIAGE_ROUGHNESS_MIN {
            continue;
        }
        glossy.insert((r.piece.as_str(), r.slot.as_str()));
        if !allow.contains(&(r.piece.as_str(), r.slot.as_str())) {
            e.push(format!(
                "{}{at}: {} median roughness {m:.3} < {FOLIAGE_ROUGHNESS_MIN} ({}, p10 {:.3}, p90 {:.3}): foliage reads glossy in play",
                r.piece,
                r.slot,
                r.source,
                r.quantile(0.1),
                r.quantile(0.9)
            ));
        }
    }
    for (id, s) in allow {
        if !glossy.contains(&(*id, *s)) {
            e.push(format!(
                "{id}: GLOSSY_FOLIAGE_BEFORE_RULE lists {s}, which is not glossy foliage now: remove it"
            ));
        }
    }
    e
}

/// Every [`FOLIAGE_FLOWER_SLOTS`] entry must name a foliage slot some piece draws (`present`).
fn flower_slot_errors(present: &BTreeSet<String>, flowers: &[&str]) -> Vec<String> {
    flowers
        .iter()
        .filter(|f| !present.contains(**f))
        .map(|f| {
            format!(
                "FOLIAGE_FLOWER_SLOTS lists {f}, which no piece draws as a foliage slot: remove it"
            )
        })
        .collect()
}

/// The names of every foliage slot (`hooks::is_foliage`) in every manifest piece.
fn foliage_slot_names() -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for kit in hooks::kits() {
        for p in &kit.manifest.pieces {
            names.extend(
                p.slots
                    .iter()
                    .filter(|(_, s)| hex_render::hooks::is_foliage(p, s))
                    .map(|(n, _)| n.clone()),
            );
        }
    }
    names
}

fn all_foliage_roughness(e: &mut Vec<String>) -> Vec<FoliageRoughness> {
    let mut rows = vec![];
    for kit in hooks::kits() {
        for p in &kit.manifest.pieces {
            match foliage_roughness(&kit, p) {
                Ok(r) => rows.extend(r),
                Err(err) => e.push(err),
            }
        }
    }
    rows
}

#[test]
fn foliage_stays_matte() {
    let mut e = vec![];
    let rows = all_foliage_roughness(&mut e);
    e.extend(foliage_roughness_errors(&rows, GLOSSY_FOLIAGE_BEFORE_RULE));
    e.extend(flower_slot_errors(
        &foliage_slot_names(),
        FOLIAGE_FLOWER_SLOTS,
    ));
    fail(e);
}

#[test]
fn gate_catches_glossy_foliage_and_stale_allow_list() {
    let r = |piece: &str, slot: &str, values: &[f32]| FoliageRoughness {
        piece: piece.into(),
        slot: slot.into(),
        lod: Some(0),
        source: "orm".into(),
        values: values.to_vec(),
    };
    let rows = [
        r("bush", "bush_leaves", &[0.5, 0.55, 0.6, 0.9]),
        r("tree", "tree_leaves", &[0.75, 0.8, 0.85]),
        r("fern", "fern_foliage", &[]),
    ];
    let e = foliage_roughness_errors(&rows, &[]);
    assert!(
        e.iter()
            .any(|m| m.contains("bush lod0: bush_leaves median roughness 0.575")),
        "{e:?}"
    );
    assert!(
        e.iter()
            .any(|m| m.contains("fern_foliage has no opaque texel")),
        "{e:?}"
    );
    assert_eq!(e.len(), 2, "{e:?}");
    // A listed glossy slot passes; an entry for a matte or unknown slot is stale.
    let e = foliage_roughness_errors(&rows[..2], &[("bush", "bush_leaves")]);
    assert_eq!(e, Vec::<String>::new());
    let e = foliage_roughness_errors(
        &rows[..2],
        &[
            ("bush", "bush_leaves"),
            ("tree", "tree_leaves"),
            ("gone", "gone_leaves"),
        ],
    );
    assert!(e.iter().any(|m| m.contains("lists tree_leaves")), "{e:?}");
    assert!(e.iter().any(|m| m.contains("lists gone_leaves")), "{e:?}");
    assert_eq!(e.len(), 2, "{e:?}");
    // A flower exclusion must name a foliage slot that exists.
    let present = BTreeSet::from(["lily_petal".to_string()]);
    assert_eq!(
        flower_slot_errors(&present, &["lily_petal"]),
        Vec::<String>::new()
    );
    let e = flower_slot_errors(&present, &["lily_petal", "gone_bud"]);
    assert_eq!(e.len(), 1, "{e:?}");
    assert!(e[0].contains("lists gone_bud"), "{e:?}");
    // Only texel centres inside a triangle count, each once.
    let tri = [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]];
    assert_eq!(texels_inside(&[tri, tri], 2, 2), vec![0, 1, 2]);
}

/// The foliage roughness table for review, lowest median first: `cargo test -p hex-play --test
/// kit_gate print_foliage_roughness -- --ignored --nocapture`.
#[test]
#[ignore]
fn print_foliage_roughness() {
    let mut e = vec![];
    let mut rows = all_foliage_roughness(&mut e);
    rows.sort_by(|a, b| median(&a.values).total_cmp(&median(&b.values)));
    println!("piece | slot | lod | source | texels | p10 | median | p90");
    for r in &rows {
        println!(
            "{} | {} | {} | {} | {} | {:.3} | {:.3} | {:.3}",
            r.piece,
            r.slot,
            r.lod.map_or("-".into(), |l| l.to_string()),
            r.source,
            r.values.len(),
            r.quantile(0.1),
            median(&r.values),
            r.quantile(0.9)
        );
    }
    for err in e {
        println!("error: {err}");
    }
}

/// The kinds of manifest piece that carry a `data/pieces.ron` entry (ENH-001).
fn has_piece_entry(kind: PieceKind) -> bool {
    matches!(kind, PieceKind::Prop | PieceKind::Tree | PieceKind::Hero)
}

/// Every prop, tree and hero piece of `manifest` has an entry in `table`, and every entry names
/// one of them.
fn piece_table_errors(manifest: &KitManifest, table: &hex_core::piece::PieceTable) -> Vec<String> {
    let mut e = vec![];
    for p in manifest.pieces.iter().filter(|p| has_piece_entry(p.kind)) {
        if table.get(&p.id).is_none() {
            e.push(format!("{}: no data/pieces.ron entry", p.id));
        }
    }
    for def in &table.pieces {
        if !manifest
            .pieces
            .iter()
            .any(|p| p.id == def.id && has_piece_entry(p.kind))
        {
            e.push(format!(
                "{}: data/pieces.ron entry for no manifest prop, tree or hero",
                def.id
            ));
        }
    }
    e
}

/// The real kit's props, trees and heroes and `data/pieces.ron` list the same pieces (the
/// fixture kit has no runtime metadata).
#[test]
fn every_kit_piece_has_a_pieces_entry() {
    let kit = kits().into_iter().find(|k| k.requires_refs).unwrap();
    fail(piece_table_errors(
        &kit.manifest,
        hex_core::piece::PieceTable::builtin(),
    ));
}

/// A manifest piece without an entry fails the gate, and so does an entry without its piece.
#[test]
fn gate_catches_a_piece_without_a_pieces_entry() {
    let kit = kits().into_iter().find(|k| k.requires_refs).unwrap();
    let table = hex_core::piece::PieceTable::builtin();
    let mut manifest = kit.manifest.clone();
    let mut fake = manifest
        .pieces
        .iter()
        .find(|p| p.kind == PieceKind::Prop)
        .unwrap()
        .clone();
    fake.id = "fake_prop".into();
    manifest.pieces.push(fake);
    assert_eq!(
        piece_table_errors(&manifest, table),
        ["fake_prop: no data/pieces.ron entry"]
    );
    let first = manifest
        .pieces
        .iter()
        .position(|p| has_piece_entry(p.kind))
        .unwrap();
    let gone = manifest.pieces.remove(first).id;
    let errors = piece_table_errors(&manifest, table);
    assert!(
        errors.contains(&format!(
            "{gone}: data/pieces.ron entry for no manifest prop, tree or hero"
        )),
        "{errors:?}"
    );
}

/// Id fragments of a piece that shelters what stands under it from rain and snow (owner PQ4): a
/// bridge's deck, a viaduct's arches, a roofed shelter.
const SHELTER_WORDS: [&str; 3] = ["bridge", "viaduct", "shelter"];

/// Every bridge, viaduct and shelter piece of `manifest` has well-formed `ceilings` boxes in
/// `table`, and every `ceilings` row names a manifest piece. A piece that shelters but is named
/// otherwise needs the row too: the name is the gate's only way to find it.
fn ceiling_table_errors(
    manifest: &KitManifest,
    table: &hex_core::piece::PieceTable,
) -> Vec<String> {
    let mut e = vec![];
    for p in &manifest.pieces {
        if SHELTER_WORDS.iter().any(|w| p.id.contains(w)) && table.ceiling(&p.id).is_empty() {
            e.push(format!("{}: no data/pieces.ron ceilings boxes", p.id));
        }
    }
    for (i, row) in table.ceilings.iter().enumerate() {
        if !manifest.pieces.iter().any(|p| p.id == row.piece) {
            e.push(format!("{}: ceilings row for no manifest piece", row.piece));
        }
        if table.ceilings[..i].iter().any(|r| r.piece == row.piece) {
            e.push(format!("{}: two ceilings rows", row.piece));
        }
        for (k, b) in row.boxes.iter().enumerate() {
            let len = (b.b[0] - b.a[0]).hypot(b.b[1] - b.a[1]);
            if len < 0.1 || b.half <= 0.0 || b.ceiling <= b.floor || b.pitch < 0.0 {
                e.push(format!("{} box {k}: degenerate {b:?}", row.piece));
            }
        }
    }
    e
}

/// Every bridge, viaduct and station shelter of the real kit has a `data/pieces.ron` ceiling, so
/// rain and snow stop under it (owner PQ4). That the boxes match the geometry is
/// `walk::tests::ceilings_match_the_kit`.
#[test]
fn every_sheltering_piece_has_a_ceiling() {
    let kit = kits().into_iter().find(|k| k.requires_refs).unwrap();
    let table = hex_core::piece::PieceTable::builtin();
    assert!(
        kit.manifest
            .pieces
            .iter()
            .any(|p| p.id == "rail_station_shelter"),
        "the gate's names still match the kit"
    );
    fail(ceiling_table_errors(&kit.manifest, table));
}

/// A bridge, viaduct or shelter without a row fails the gate, and so does a row without its piece
/// and a degenerate box.
#[test]
fn gate_catches_a_sheltering_piece_without_a_ceiling() {
    let kit = kits().into_iter().find(|k| k.requires_refs).unwrap();
    let table = hex_core::piece::PieceTable::builtin();
    let mut manifest = kit.manifest.clone();
    let mut fake = manifest.pieces[0].clone();
    fake.id = "fake_river_bridge_center".into();
    manifest.pieces.push(fake);
    assert_eq!(
        ceiling_table_errors(&manifest, table),
        ["fake_river_bridge_center: no data/pieces.ron ceilings boxes"]
    );
    let gone = manifest
        .pieces
        .iter()
        .position(|p| p.id == "rail_station_shelter")
        .unwrap();
    manifest.pieces.remove(gone);
    let errors = ceiling_table_errors(&manifest, table);
    assert!(
        errors.contains(&"rail_station_shelter: ceilings row for no manifest piece".to_string()),
        "{errors:?}"
    );
    let mut bad = parsed_table();
    bad.ceilings[0].boxes[0].ceiling = bad.ceilings[0].boxes[0].floor;
    let errors = ceiling_table_errors(&kit.manifest, &bad);
    assert!(
        errors.iter().any(|m| m.contains("degenerate")),
        "{errors:?}"
    );
}

/// The builtin table with its first box re-parsed, so a test can break one field.
fn parsed_table() -> hex_core::piece::PieceTable {
    hex_core::piece::PieceTable::parse(include_str!("../../../data/pieces.ron")).unwrap()
}

/// VD-Q4: a piece may borrow one sibling's whole map set (kit-lib.mjs `sharedMapsFrom`; the three rail
/// viaducts share one bake). The borrower ships its GLB alone, its compress report names the owner, and
/// both bake reports carry the same receiver signature, so the borrowed maps fit its UVs.
#[test]
fn a_borrowed_map_set_is_one_bake_shipped_once() {
    let dir = |s: &str| {
        s.rsplit_once('/')
            .map_or(String::new(), |(d, _)| d.to_string())
    };
    let read = |p: PathBuf| -> serde_json::Value {
        let s = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        serde_json::from_str(&s).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
    };
    let src = repo().join("assets-source/kit");
    let mut errors = Vec::new();
    for kit in kits().into_iter().filter(|k| k.requires_refs) {
        let pieces = &kit.manifest.pieces;
        for p in pieces {
            let own = dir(&p.glb);
            let Some(first) = p.maps.values().next() else {
                continue;
            };
            if p.maps.values().all(|s| dir(s) == own) {
                continue;
            }
            let Some(owner) = pieces
                .iter()
                .find(|o| o.id != p.id && dir(&o.glb) == dir(first))
            else {
                errors.push(format!(
                    "{}: its maps sit in {}, which holds no piece",
                    p.id,
                    dir(first)
                ));
                continue;
            };
            if owner.maps != p.maps || owner.maps.values().any(|s| dir(s) != dir(&owner.glb)) {
                errors.push(format!(
                    "{}: borrows from {} but not exactly its own whole map set",
                    p.id, owner.id
                ));
            }
            let cmp = read(src.join(&p.id).join("compress-report.json"));
            if cmp["sharedMapsFrom"] != owner.id.as_str() {
                errors.push(format!(
                    "{}: compress report sharedMapsFrom {} (want {})",
                    p.id, cmp["sharedMapsFrom"], owner.id
                ));
            }
            let sig =
                |id: &str| read(src.join(id).join("bake-report.json"))["receiverSignature"].clone();
            if sig(&p.id).is_null() || sig(&p.id) != sig(&owner.id) {
                errors.push(format!(
                    "{}: bake receiver signature differs from {}'s, whose maps it borrows",
                    p.id, owner.id
                ));
            }
            for e in std::fs::read_dir(kit.root.join(&own)).unwrap() {
                let name = e.unwrap().file_name().to_string_lossy().into_owned();
                if name != format!("{}.glb", p.id) {
                    errors.push(format!(
                        "{}: {own}/{name} ships beside a borrowed map set",
                        p.id
                    ));
                }
            }
        }
    }
    fail(errors);
}

/// Water contract §3c: a tile's still pool is drawn by the engine over its base, so the base's
/// LOD0 basin is the engine's bed (`still_pools_height`) out to `STILL_SHORE_EXACT` past the
/// waterline, no LOD0 ground outside the water's surface disc dips under the waterline (an
/// undrawn puddle), and the bake report records the tile's pools.
#[test]
fn still_pool_bases_hold_the_engine_basin() {
    use hex_play::water::tiles::{
        STILL_SHORE_EXACT, STILL_SURFACE_PAST, still_pool_past, still_pools_height,
    };
    let kit = kits().pop().unwrap();
    let catalog = hex_core::TileCatalog::builtin().expect("builtin tile catalog");
    let mut e = vec![];
    let mut seen = 0;
    for def in catalog.tiles() {
        let Some(waterline) = def.pools.first().map(|p| p.waterline) else {
            continue;
        };
        seen += 1;
        let Some(p) = kit
            .manifest
            .pieces
            .iter()
            .find(|p| p.id == def.base.as_str())
        else {
            e.push(format!(
                "{}: base {} not in the manifest",
                def.id,
                def.base.as_str()
            ));
            continue;
        };
        let (doc, buffers, _) = match plain(&kit, p) {
            Ok(v) => v,
            Err(err) => {
                e.push(err);
                continue;
            }
        };
        let name = lod_mesh_name(&p.id, 0);
        let Some(m) = mesh_named(&doc, &name) else {
            e.push(format!("{}: mesh {name} missing", p.id));
            continue;
        };
        let (mut shore, mut worst, mut dip) = (0, 0.0f32, None::<[f32; 3]>);
        let ground: Vec<[f32; 3]> = m
            .primitives()
            .filter(|prim| {
                prim.material()
                    .name()
                    .is_some_and(|n| !n.ends_with("_rock") && !n.ends_with("_skirt"))
            })
            .flat_map(|prim| {
                prim.reader(|b| Some(&buffers[b.index()]))
                    .read_positions()
                    .map(|i| i.collect::<Vec<_>>())
                    .unwrap_or_default()
            })
            .collect();
        for v in ground {
            let p = Vec2::new(v[0], v[2]);
            let past = still_pool_past(&def.pools, p).unwrap();
            if past <= STILL_SHORE_EXACT {
                shore += 1;
                worst = worst.max((v[1] - still_pools_height(&def.pools, p)).abs());
            } else if past >= STILL_SURFACE_PAST
                && v[1] < waterline - 1e-3
                && dist_to_border(v[0], v[2]) > 0.05
                && dip.is_none_or(|d| v[1] < d[1])
            {
                dip = Some(v);
            }
        }
        if shore < 50 {
            e.push(format!("{}: only {shore} LOD0 vertices in the basin", p.id));
        }
        if worst > 0.03 {
            e.push(format!(
                "{}: LOD0 basin leaves the engine bed by {worst:.3} m",
                p.id
            ));
        }
        if let Some(v) = dip {
            e.push(format!(
                "{}: LOD0 ground at {v:?} under the waterline {waterline} outside the water",
                p.id
            ));
        }
        let report = repo().join(format!("assets-source/kit/{}/bake-report.json", p.id));
        match std::fs::read_to_string(&report)
            .map_err(|err| err.to_string())
            .and_then(|t| {
                serde_json::from_str::<serde_json::Value>(&t).map_err(|err| err.to_string())
            }) {
            Ok(r) => {
                // The crater pool's report holds one pool, the swamp's a list.
                let discs = match r["pools"].as_array() {
                    Some(list) => list.clone(),
                    None => {
                        let mut one = r["pool"].clone();
                        one["waterlineM"] = r["poolWaterlineM"].clone();
                        vec![one]
                    }
                };
                let num = |v: &serde_json::Value| v.as_f64().map_or(f32::NAN, |v| v as f32);
                let got: Vec<[f32; 5]> = discs
                    .iter()
                    .map(|d| {
                        let at = &d["centreRuntimeXZ"];
                        [
                            &d["waterlineM"],
                            &d["radiusM"],
                            &d["depthM"],
                            &at[0],
                            &at[1],
                        ]
                        .map(num)
                    })
                    .collect();
                let want: Vec<[f32; 5]> = def
                    .pools
                    .iter()
                    .map(|p| [p.waterline, p.radius, p.depth, p.at[0], p.at[1]])
                    .collect();
                let same = |g: &[f32; 5], w: &[f32; 5]| {
                    g.iter().zip(w).all(|(g, w)| (g - w).abs() <= 0.01)
                };
                if got.len() != want.len() || !got.iter().zip(&want).all(|(g, w)| same(g, w)) {
                    e.push(format!(
                        "{}: bake report pools {got:?} are not the tile's {want:?}",
                        p.id
                    ));
                }
            }
            Err(err) => e.push(format!("{}: {err}", report.display())),
        }
    }
    assert!(seen > 0, "no tile has a still pool");
    fail(e);
}

// ---------------------------------------------------------------------------------------------
// The volcano's lava part and vent (P6, docs/superpowers/specs/2026-12-23-volcano-design.md, "Contract
// between the piece and the eruption").

/// How far over that LOD's rock the lava surface lies (m), square to the rock triangle each lava
/// triangle covers, with 2 mm for float rounding.
const LAVA_CLEARANCE: (f32, f32) = (0.05, 0.10);
/// The tongues, and the lava on them, end within this of the pivot (m).
const LAVA_REACH_MAX: f32 = 35.0;
/// Longest step between LOD0's ribbon rows along the bed (m), so a flow front moves smoothly.
const LAVA_LOD0_STEP_MAX: f32 = 1.3;

/// A triangle's corners, each a position and its UV0.
type UvTri = [([f32; 3], [f32; 2]); 3];

fn uv_tris(
    m: &gltf::Mesh,
    buffers: &[gltf::buffer::Data],
    keep: impl Fn(&str) -> bool,
) -> Vec<UvTri> {
    let mut out = vec![];
    for prim in m
        .primitives()
        .filter(|p| keep(p.material().name().unwrap_or_default()))
    {
        let r = prim.reader(|b| Some(&buffers[b.index()]));
        let pos: Vec<[f32; 3]> = r.read_positions().unwrap().collect();
        let uv: Vec<[f32; 2]> = r.read_tex_coords(0).unwrap().into_f32().collect();
        let idx: Vec<u32> = r.read_indices().unwrap().into_u32().collect();
        out.extend(
            idx.as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| (pos[i as usize], uv[i as usize]))),
        );
    }
    out
}

/// The height of the highest triangle over (x, z), if any.
fn height_over(tris: &[[Vec3; 3]], x: f32, z: f32) -> Option<f32> {
    tris.iter()
        .filter_map(|[a, b, c]| {
            let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
            if d.abs() < 1e-9 {
                return None;
            }
            let l0 = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
            let l1 = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
            let l2 = 1.0 - l0 - l1;
            (l0 >= -1e-5 && l1 >= -1e-5 && l2 >= -1e-5).then_some(l0 * a.y + l1 * b.y + l2 * c.y)
        })
        .reduce(f32::max)
}

/// The lava contract's errors for one LOD: over the rock by `LAVA_CLEARANCE` everywhere, within
/// `LAVA_REACH_MAX`, UV0 in [0, 1], s (UV0.y) 0 at the vent's axis, 0.2 at the lip and 1 at the end of each
/// of the three channels (bearings 0, 120 and 240 degrees), rising evenly along each ribbon's centre
/// line (u = 0.5), in steps of at most `LAVA_LOD0_STEP_MAX` at LOD0.
fn lava_errors(lod: usize, lava: &[UvTri], rock: &[[Vec3; 3]]) -> Vec<String> {
    let mut e = vec![];
    let v3 = |p: [f32; 3]| Vec3::from(p);
    let (mut lo, mut hi, mut under) = (f32::MAX, f32::MIN, 0);
    for t in lava {
        let [a, b, c] = t.map(|(p, _)| v3(p));
        let (mid, n) = ((a + b + c) / 3.0, (b - a).cross(c - a).normalize());
        // The rock triangle it covers: the one whose centre is nearest under its own.
        let at = mid - n * 0.075;
        let below = rock
            .iter()
            .min_by(|x, y| {
                let d = |t: &[Vec3; 3]| ((t[0] + t[1] + t[2]) / 3.0).distance_squared(at);
                d(x).total_cmp(&d(y))
            })
            .unwrap();
        let up = (below[1] - below[0]).cross(below[2] - below[0]).normalize();
        for p in [a, b, c] {
            let d = (p - below[0]).dot(up);
            (lo, hi) = (lo.min(d), hi.max(d));
        }
        let near: Vec<[Vec3; 3]> = rock
            .iter()
            .filter(|r| {
                let x = |t: &[Vec3; 3], f: fn(f32, f32) -> f32| {
                    t[1..]
                        .iter()
                        .fold(t[0], |m, p| Vec3::new(f(m.x, p.x), 0.0, f(m.z, p.z)))
                };
                let (rl, rh, tl, th) = (
                    x(r, f32::min),
                    x(r, f32::max),
                    x(&[a, b, c], f32::min),
                    x(&[a, b, c], f32::max),
                );
                rl.x <= th.x && rh.x >= tl.x && rl.z <= th.z && rh.z >= tl.z
            })
            .copied()
            .collect();
        for i in 0..=4 {
            for j in 0..=4 - i {
                let (u, v) = (i as f32 / 4.0, j as f32 / 4.0);
                let p = a + (b - a) * u + (c - a) * v;
                under += usize::from(height_over(&near, p.x, p.z).is_some_and(|y| y > p.y));
            }
        }
    }
    if lo < LAVA_CLEARANCE.0 - 0.002 || hi > LAVA_CLEARANCE.1 + 0.002 {
        e.push(format!(
            "LOD{lod}: the lava lies {lo:.3} to {hi:.3} m off the rock, not {LAVA_CLEARANCE:?}"
        ));
    }
    if under > 0 {
        e.push(format!("LOD{lod}: {under} lava samples lie under the rock"));
    }
    let verts: Vec<(Vec3, [f32; 2])> = lava.iter().flatten().map(|(p, uv)| (v3(*p), *uv)).collect();
    let r = |p: Vec3| p.xz().length();
    let reach = verts.iter().map(|(p, _)| r(*p)).fold(0.0, f32::max);
    if reach > LAVA_REACH_MAX {
        e.push(format!("LOD{lod}: the lava reaches {reach:.2} m"));
    }
    if verts
        .iter()
        .any(|(_, uv)| uv.iter().any(|c| !(-1e-4..=1.0001).contains(c)))
    {
        e.push(format!("LOD{lod}: a lava UV leaves [0, 1]"));
    }
    if !verts
        .iter()
        .any(|(p, uv)| r(*p) < 0.1 && uv[1].abs() < 0.01)
    {
        e.push(format!("LOD{lod}: no vertex on the axis at s = 0"));
    }
    for k in 0..3 {
        let axis = Vec2::from_angle((120.0 * k as f32).to_radians());
        let mut line: Vec<(f32, Vec3)> = verts
            .iter()
            .filter(|(p, uv)| {
                (uv[0] - 0.5).abs() < 1e-3
                    && p.xz().normalize_or_zero().dot(axis) > 0.9
                    && r(*p) > 6.3
            })
            .map(|(p, uv)| (uv[1], *p))
            .collect();
        // A one-quad ribbon has no centre row: take the middle of its edges.
        if line.is_empty() {
            let edge = |u: f32| {
                let mut v: Vec<(f32, Vec3)> = verts
                    .iter()
                    .filter(|(p, uv)| {
                        (uv[0] - u).abs() < 1e-3
                            && p.xz().normalize_or_zero().dot(axis) > 0.9
                            && r(*p) > 6.3
                    })
                    .map(|(p, uv)| (uv[1], *p))
                    .collect();
                v.sort_by(|a, b| a.0.total_cmp(&b.0));
                v.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-4);
                v
            };
            line = edge(0.0)
                .into_iter()
                .zip(edge(1.0))
                .map(|((s, a), (_, b))| (s, (a + b) / 2.0))
                .collect();
        }
        line.sort_by(|a, b| a.0.total_cmp(&b.0));
        line.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-4);
        let (Some(first), Some(last)) = (line.first(), line.last()) else {
            e.push(format!("LOD{lod} channel {k}: no ribbon"));
            continue;
        };
        if (first.0 - 0.2).abs() > 0.01 || (r(first.1) - 6.5).abs() > 0.15 {
            e.push(format!(
                "LOD{lod} channel {k}: s {:.3} at {:.2} m, not 0.2 at the lip",
                first.0,
                r(first.1)
            ));
        }
        if (last.0 - 1.0).abs() > 0.001 {
            e.push(format!("LOD{lod} channel {k}: s ends at {:.3}", last.0));
        }
        let steps: Vec<f32> = line.windows(2).map(|w| w[1].1.distance(w[0].1)).collect();
        let whole: f32 = steps.iter().sum();
        // LOD2's few long chords cut the bed's curve, so evenness is read where the rows are close.
        if lod < 2 {
            for (w, d) in line.windows(2).zip(&steps) {
                let rate = (w[1].0 - w[0].0) / 0.8 / (d / whole);
                if !(0.7..=1.3).contains(&rate) {
                    e.push(format!(
                        "LOD{lod} channel {k}: s runs at {rate:.2} of its mean rate near s {:.2}",
                        w[0].0
                    ));
                }
            }
        }
        let longest = steps.iter().copied().fold(0.0, f32::max);
        if lod == 0 && longest > LAVA_LOD0_STEP_MAX {
            e.push(format!(
                "LOD0 channel {k}: a {longest:.2} m step along the ribbon"
            ));
        }
    }
    e
}

/// The volcano's rock triangles in LOD `lod`, and its lava's.
fn volcano_lod(lod: usize) -> (Vec<[Vec3; 3]>, Vec<UvTri>) {
    let k = kits().pop().unwrap();
    let p = k
        .manifest
        .pieces
        .iter()
        .find(|p| p.id == hex_render::volcano::PIECE)
        .expect("the runtime kit holds the volcano");
    let (doc, buffers, _) = plain(&k, p).unwrap();
    let name = part_mesh_name(&p.id, hex_render::volcano::LAVA_PART, lod);
    let node = doc
        .nodes()
        .find(|n| n.name() == Some(name.as_str()))
        .unwrap_or_else(|| panic!("{name} missing"));
    let (t, q, s) = node.transform().decomposed();
    assert!(
        Vec3::from(t).length() < 1e-4
            && Quat::from_array(q).angle_between(Quat::IDENTITY) < 1e-4
            && s == [1.0; 3],
        "{name} stands off the pivot"
    );
    let body = mesh_named(&doc, &lod_mesh_name(&p.id, lod)).unwrap();
    let rock = uv_tris(&body, &buffers, |m| m == "volcano_rock")
        .iter()
        .map(|t| t.map(|(p, _)| Vec3::from(p)))
        .collect();
    let lava = uv_tris(&mesh_named(&doc, &name).unwrap(), &buffers, |_| true);
    (rock, lava)
}

#[test]
fn volcano_lava_keeps_the_eruption_contract() {
    fail(
        (0..3)
            .flat_map(|lod| {
                let (rock, lava) = volcano_lod(lod);
                lava_errors(lod, &lava, &rock)
            })
            .collect(),
    );
}

/// The lava gate fails a part that touches the rock, floats off it, or runs its flow backwards.
#[test]
fn gate_catches_lava_off_its_contract() {
    let (rock, lava) = volcano_lod(1);
    assert_eq!(lava_errors(1, &lava, &rock), Vec::<String>::new());
    let moved = |dy: f32| -> Vec<UvTri> {
        lava.iter()
            .map(|t| t.map(|(p, uv)| ([p[0], p[1] + dy, p[2]], uv)))
            .collect()
    };
    for dy in [-0.1, 0.1] {
        let e = lava_errors(1, &moved(dy), &rock);
        assert!(e.iter().any(|m| m.contains("off the rock")), "{dy}: {e:?}");
    }
    let flipped: Vec<UvTri> = lava
        .iter()
        .map(|t| t.map(|(p, uv)| (p, [uv[0], 1.0 - uv[1]])))
        .collect();
    let e = lava_errors(1, &flipped, &rock);
    assert!(e.iter().any(|m| m.contains("s = 0")), "{e:?}");
}

/// `hex_render::volcano`'s vent constants are the GLB's: the mean height and radius of the lip's crest
/// between the three notches, and the mean height of the crater floor, on LOD0's rock.
#[test]
fn volcano_vent_constants_match_the_glb() {
    use hex_render::volcano::{CRATER_FLOOR, LIP_HEIGHT, LIP_RADIUS};
    let (rock, _) = volcano_lod(0);
    let near: Vec<[Vec3; 3]> = rock
        .iter()
        .filter(|t| t.iter().any(|p| p.xz().length() < 9.0))
        .copied()
        .collect();
    let at = |deg: f32, r: f32| {
        let d = Vec2::from_angle(deg.to_radians()) * r;
        height_over(&near, d.x, d.y).unwrap()
    };
    let (mut h, mut rad, mut n) = (0.0, 0.0, 0.0);
    for deg in (0..360)
        .step_by(4)
        .filter(|d| (28..=92).contains(&(d % 120)))
    {
        let (y, r) = (0..=60)
            .map(|i| 5.0 + 0.05 * i as f32)
            .map(|r| (at(deg as f32, r), r))
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        (h, rad, n) = (h + y, rad + r, n + 1.0);
    }
    let (mut floor, mut m) = (0.0, 0.0);
    for deg in (0..360).step_by(15) {
        for r in [0.5, 1.5, 2.5, 3.4] {
            (floor, m) = (floor + at(deg as f32, r), m + 1.0);
        }
    }
    let got = [h / n, rad / n, floor / m];
    for (name, got, want) in [
        ("LIP_HEIGHT", got[0], LIP_HEIGHT),
        ("LIP_RADIUS", got[1], LIP_RADIUS),
        ("CRATER_FLOOR", got[2], CRATER_FLOOR),
    ] {
        assert!((got - want).abs() < 0.1, "{name} {want}, the GLB's {got}");
    }
}

/// town_street_center and town_town_edge (docs/kit/town-contract.md, "Street"; `_town_street.py`): in every
/// LOD the two pieces' paving tops together cover each pavement up to the border once, level with the kerb,
/// with nothing of the meadow, the verge or the road above it, nothing outside it, and side walls that reach
/// under the meadow. The overlay turned half round is itself, so any two meet across the border.
#[test]
fn town_pavement_is_whole_and_clears_the_ground() {
    const TOP: f32 = 0.20;
    const KERB_BACK: f32 = 3.25;
    const SIDE: f32 = 5.30;
    let k = kits().pop().unwrap();
    let slot_tris = |id: &str, lod: usize| {
        let p = k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
        let (doc, b, _) = plain(&k, p).unwrap();
        triangles_with_slot(&mesh_named(&doc, &format!("{id}_lod{lod}")).unwrap(), &b)
    };
    let edge = k
        .manifest
        .pieces
        .iter()
        .find(|p| p.id == "town_town_edge")
        .unwrap();
    assert_eq!(edge_kind(&k, edge).as_deref(), Some("pavement"));
    let mut e = vec![];
    for lod in 0..3 {
        let center = slot_tris("town_street_center", lod);
        let over = slot_tris("town_town_edge", lod);
        let paving = |tris: &[([[f32; 3]; 3], String)]| {
            tris.iter()
                .filter(|(_, s)| s == "town_paving")
                .cloned()
                .collect::<Vec<_>>()
        };
        let parts = [paving(&center), paving(&over), turned(&paving(&over), 3)];
        let mut ground = slot_tris("meadow_base", lod);
        let stub = slot_tris("road_straight_edge", lod);
        ground.extend(turned(&stub, 3));
        ground.extend(stub);
        ground.extend(center.iter().filter(|(_, s)| s != "town_paving").cloned());
        let foot = parts
            .iter()
            .flatten()
            .flat_map(|(t, _)| t.iter().map(|p| p[1]))
            .fold(f32::MAX, f32::min);
        for i in -138..=138 {
            let x = 0.1 * i as f32 + 0.013;
            for j in 0..=60 {
                for side in [1.0, -1.0] {
                    let z = side * (0.1 * j as f32 + 0.021);
                    let on = z.abs() > KERB_BACK && z.abs() < SIDE;
                    let hits: Vec<f32> = parts
                        .iter()
                        .filter_map(|t| surface_at(t, x, z).map(|h| h.0))
                        .collect();
                    if hits.len() != usize::from(on) || hits.iter().any(|h| (h - TOP).abs() > 1e-4)
                    {
                        e.push(format!("LOD{lod}: paving at ({x}, {z}) is {hits:?}"));
                    }
                    if on
                        && let Some((h, slot)) = surface_at(&ground, x, z)
                        && h > TOP - 0.05
                    {
                        e.push(format!(
                            "LOD{lod}: {slot} at {h} under the paving at ({x}, {z})"
                        ));
                    }
                }
            }
            for z in [SIDE, -SIDE] {
                let h = surface_at(&ground, x, z).map_or(0.0, |h| h.0);
                if h < foot + 0.02 {
                    e.push(format!(
                        "LOD{lod}: the wall's foot {foot} shows over {h} at ({x}, {z})"
                    ));
                }
            }
        }
    }
    e.truncate(20);
    fail(e);
}

/// town_junction_center (docs/kit/town-contract.md, "Junction"; `_town_junction.py`) with town_town_edge on its
/// three arms: in every LOD the paving covers each corner's strips, forecourt and arm ends once, level with the
/// kerb, with nothing of the meadow, the verge or the road above it or showing between it and the kerb. Each arm's
/// end is town_street_center's, so the overlay fits, and the piece turned a third round is itself.
#[test]
fn town_junction_pavement_is_whole_and_ends_as_the_street() {
    const TOP: f32 = 0.20;
    const KERB_BACK: f32 = 3.25;
    const SIDE: f32 = 5.30;
    /// The front of the corner building's threshold, from the tile's centre.
    const FRONT: f32 = 7.75;
    /// The kerb's back round a corner: centre in the arm's frame, radius.
    const TURN: (Vec2, f32) = (Vec2::new(4.0, 6.928), 3.678);
    let k = kits().pop().unwrap();
    assert_eq!(center_lanes("town_junction_center"), vec![0, 2, 4]);
    let slot_tris = |id: &str, lod: usize| {
        let p = k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
        let (doc, b, _) = plain(&k, p).unwrap();
        triangles_with_slot(&mesh_named(&doc, &format!("{id}_lod{lod}")).unwrap(), &b)
    };
    type Tris = Vec<([[f32; 3]; 3], String)>;
    let paving = |tris: &Tris, on: bool| -> Tris {
        tris.iter()
            .filter(|(_, s)| (s == "town_paving") == on)
            .cloned()
            .collect()
    };
    // Triangles whose inside holds (x, z); those edge-on are walls.
    let over = |tris: &Tris, x: f32, z: f32| {
        tris.iter()
            .filter(|(t, _)| {
                let p = Vec2::new(x, z);
                let c = t.map(|[x, _, z]| Vec2::new(x, z));
                let area = (c[1] - c[0]).perp_dot(c[2] - c[0]);
                area.abs() > 1e-6
                    && (0..3).all(|i| (c[(i + 1) % 3] - c[i]).perp_dot(p - c[i]) / area > 1e-4)
            })
            .count()
    };
    // The outline of an arm's rounded ends, in the arm's frame.
    let ends = |tris: &Tris| -> Vec<Vec3> {
        tris.iter()
            .flat_map(|(t, _)| t.map(Vec3::from))
            .filter(|p| {
                let r = Vec2::new(p.x - 11.8, p.z.abs() - 4.10).length();
                p.x > 11.8 + 1e-3 && p.z.abs() < 5.31 && (p.x > 13.0 - 1e-3 || r > 1.2 - 1e-3)
            })
            .collect()
    };
    let apart = |a: &[Vec3], b: &[Vec3]| {
        a.iter()
            .map(|p| b.iter().map(|q| p.distance(*q)).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max)
    };
    let (sin, cos) = 60f32.to_radians().sin_cos();
    let mut e = vec![];
    for lod in 0..3 {
        let center = slot_tris("town_junction_center", lod);
        let pave = paving(&center, true);
        let street = ends(&paving(&slot_tris("town_street_center", lod), true));
        assert!(street.len() > 20);
        let points =
            |t: &Tris| -> Vec<Vec3> { t.iter().flat_map(|(t, _)| t.map(Vec3::from)).collect() };
        for arm in [0, 2, 4] {
            let own = ends(&turned(&pave, 6 - arm));
            let gap = apart(&own, &street).max(apart(&street, &own));
            if gap > 1e-4 {
                e.push(format!("LOD{lod}: arm {arm} ends {gap} m off the street's"));
            }
        }
        let gap = apart(&points(&turned(&pave, 2)), &points(&pave));
        if gap > 1e-4 {
            e.push(format!(
                "LOD{lod}: a third of a turn moves the paving {gap} m"
            ));
        }
        let mut whole = pave.clone();
        let edge = slot_tris("town_town_edge", lod);
        let stub = slot_tris("road_straight_edge", lod);
        let mut ground = slot_tris("meadow_base", lod);
        ground.extend(paving(&center, false));
        for arm in [0, 2, 4] {
            whole.extend(turned(&edge, arm));
            ground.extend(turned(&stub, arm));
        }
        let foot = pave
            .iter()
            .flat_map(|(t, _)| t.iter().map(|p| p[1]))
            .fold(f32::MAX, f32::min);
        for i in -138..=138 {
            for j in -138..=138 {
                let (x, z) = (0.1 * i as f32 + 0.013, 0.1 * j as f32 + 0.021);
                // Folded onto one side of one corner: `a` along the nearer arm, `d` from its axis.
                let turn = Vec2::new(x, z).to_angle().to_degrees().rem_euclid(120.0);
                let q = Vec2::from_angle(turn.min(120.0 - turn).to_radians())
                    * Vec2::new(x, z).length();
                let (a, d) = (q.x, q.y);
                let front = FRONT - (a * cos + d * sin);
                if a > APOTHEM - 0.02 {
                    continue;
                }
                let kerb = if a >= TURN.0.x {
                    d - KERB_BACK
                } else {
                    TURN.1 - q.distance(TURN.0)
                };
                let side = (SIDE - d).max(front);
                // The coarse kerb's chords cut the turn: there the road and the paving share the ground.
                let sag = if a < TURN.0.x + 0.05 {
                    [0.02, 0.03, 0.52][lod]
                } else {
                    0.01
                };
                let surface = surface_at(&whole, x, z).map(|h| h.0);
                let under = surface_at(&ground, x, z);
                if kerb > sag && side > 0.01 {
                    if surface.is_none_or(|h| (h - TOP).abs() > 1e-4) || over(&whole, x, z) > 1 {
                        e.push(format!("LOD{lod}: paving at ({x}, {z}) is {surface:?}"));
                    }
                    if let Some((h, slot)) = under
                        && h > TOP - 0.05
                    {
                        e.push(format!(
                            "LOD{lod}: {slot} at {h} under the paving at ({x}, {z})"
                        ));
                    }
                } else if kerb < -sag || side < -0.01 {
                    if surface.is_some() {
                        e.push(format!("LOD{lod}: paving outside its place at ({x}, {z})"));
                    }
                } else if kerb.abs() <= sag
                    && surface.is_none()
                    && under.is_none_or(|(_, s)| s != "road_kerb" && s != "road_asphalt")
                {
                    e.push(format!(
                        "LOD{lod}: {under:?} shows by the kerb at ({x}, {z})"
                    ));
                }
                if side.abs() < 0.15 && under.is_some_and(|(h, _)| h < foot + 0.02) {
                    e.push(format!(
                        "LOD{lod}: the wall's foot {foot} shows at ({x}, {z})"
                    ));
                }
            }
        }
    }
    e.truncate(20);
    fail(e);
}

/// town_bend_60_center (docs/kit/town-contract.md, "Bends"; `_town_bend_sharp.py`) with town_town_edge on its two
/// arms: in every LOD the paving covers both pavements, the forecourts outside the bend and the arm ends once, level
/// with the kerb, with nothing of the meadow, the verge or the road above it or showing between it and the kerb.
/// Each arm's end is town_street_center's, so the overlay fits, and the two arms' paving stays apart beyond the
/// inside corner, where the ground is meadow.
#[test]
fn town_bend_60_pavement_is_whole_and_ends_as_the_street() {
    const TOP: f32 = 0.20;
    const KERB_BACK: f32 = 3.25;
    const SIDE: f32 = 5.30;
    /// The road's arc: its centre is (6, RHO).
    const RHO: f32 = 3.464_101_6;
    let k = kits().pop().unwrap();
    assert_eq!(center_lanes("town_bend_60_center"), vec![0, 1]);
    let slot_tris = |id: &str, lod: usize| {
        let p = k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
        let (doc, b, _) = plain(&k, p).unwrap();
        triangles_with_slot(&mesh_named(&doc, &format!("{id}_lod{lod}")).unwrap(), &b)
    };
    type Tris = Vec<([[f32; 3]; 3], String)>;
    let paving = |tris: &Tris, on: bool| -> Tris {
        tris.iter()
            .filter(|(_, s)| (s == "town_paving") == on)
            .cloned()
            .collect()
    };
    // Triangles whose inside holds (x, z); those edge-on are walls.
    let over = |tris: &Tris, x: f32, z: f32| {
        tris.iter()
            .filter(|(t, _)| {
                let p = Vec2::new(x, z);
                let c = t.map(|[x, _, z]| Vec2::new(x, z));
                let area = (c[1] - c[0]).perp_dot(c[2] - c[0]);
                area.abs() > 1e-6
                    && (0..3).all(|i| (c[(i + 1) % 3] - c[i]).perp_dot(p - c[i]) / area > 1e-4)
            })
            .count()
    };
    // The outline of an arm's rounded ends, in the arm's frame.
    let ends = |tris: &Tris| -> Vec<Vec3> {
        tris.iter()
            .flat_map(|(t, _)| t.map(Vec3::from))
            .filter(|p| {
                let r = Vec2::new(p.x - 11.8, p.z.abs() - 4.10).length();
                p.x > 11.8 + 1e-3 && p.z.abs() < 5.31 && (p.x > 13.0 - 1e-3 || r > 1.2 - 1e-3)
            })
            .collect()
    };
    let apart = |a: &[Vec3], b: &[Vec3]| {
        a.iter()
            .map(|p| b.iter().map(|q| p.distance(*q)).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max)
    };
    let bisector = Vec2::from_angle(30f32.to_radians());
    let c = Vec2::new(6.0, RHO);
    let mut e = vec![];
    for lod in 0..3 {
        let center = slot_tris("town_bend_60_center", lod);
        let pave = paving(&center, true);
        let street = ends(&paving(&slot_tris("town_street_center", lod), true));
        assert!(street.len() > 20);
        for arm in [0, 1] {
            // `turned` steps against the edges' order.
            let own = ends(&turned(&pave, arm));
            let gap = apart(&own, &street).max(apart(&street, &own));
            if gap > 1e-4 {
                e.push(format!("LOD{lod}: arm {arm} ends {gap} m off the street's"));
            }
        }
        let mut whole = pave.clone();
        let edge = slot_tris("town_town_edge", lod);
        let mut ground = slot_tris("meadow_base", lod);
        ground.extend(paving(&center, false));
        for arm in [0, 1] {
            whole.extend(turned(&edge, 6 - arm));
            // The trimmed stubs' own ids: the full stub's verge would reach over the other arm's.
            let stub = slot_tris(&format!("road_bend_60_edge_e{arm}"), lod);
            ground.extend(turned(&stub, 6 - arm));
        }
        // Beyond the corner the two arms' paving never comes near the line between them.
        for (t, _) in &whole {
            for [x, _, z] in t {
                let p = Vec2::new(*x, *z);
                let off = p.perp_dot(bisector).abs();
                if p.x > 0.0 && p.dot(bisector) > 12.9 && off < 1.3 {
                    e.push(format!("LOD{lod}: paving {off} m from the bisector at {p}"));
                }
            }
        }
        let foot = pave
            .iter()
            .flat_map(|(t, _)| t.iter().map(|p| p[1]))
            .fold(f32::MAX, f32::min);
        // The coarse kerb's chords cut the turn: there the road and the paving share the ground.
        let sag = [0.02, 0.05, 0.43][lod];
        for i in -138..=138 {
            for j in -138..=138 {
                let (x, z) = (0.1 * i as f32 + 0.013, 0.1 * j as f32 + 0.021);
                let p = Vec2::new(x, z);
                // Folded onto arm 0's side of the bisector.
                let q = if p.perp_dot(bisector) > 0.0 {
                    p
                } else {
                    p.dot(bisector) * 2.0 * bisector - p
                };
                if q.x > APOTHEM - 0.02 {
                    continue;
                }
                let inside = q.y > 0.0 && q.x > 5.5;
                let r = q.distance(c);
                // How far (x, z) is behind the kerb, and in front of the pavement's back.
                let (kerb, side) = if inside {
                    let turn = RHO - KERB_BACK - r;
                    (if q.x < 6.0 { turn } else { q.y - KERB_BACK }, SIDE - q.y)
                } else {
                    let d = c - q;
                    // Outside, three straight fronts touch the arc behind the arms and the middle.
                    let front = (RHO + SIDE) - d.dot(bisector).max(d.y);
                    (
                        if q.x < 6.0 {
                            r - RHO - KERB_BACK
                        } else {
                            -q.y - KERB_BACK
                        },
                        front,
                    )
                };
                let sag = if q.x < 6.6 { sag } else { 0.01 };
                let surface = surface_at(&whole, x, z).map(|h| h.0);
                let under = surface_at(&ground, x, z);
                if kerb > sag && side > 0.01 {
                    if surface.is_none_or(|h| (h - TOP).abs() > 1e-4) || over(&whole, x, z) > 1 {
                        e.push(format!("LOD{lod}: paving at ({x}, {z}) is {surface:?}"));
                    }
                    if let Some((h, slot)) = under
                        && h > TOP - 0.05
                    {
                        e.push(format!(
                            "LOD{lod}: {slot} at {h} under the paving at ({x}, {z})"
                        ));
                    }
                } else if kerb < -sag || side < -0.01 {
                    if surface.is_some() {
                        e.push(format!("LOD{lod}: paving outside its place at ({x}, {z})"));
                    }
                } else if kerb.abs() <= sag
                    && surface.is_none()
                    && under.is_none_or(|(_, s)| s != "road_kerb" && s != "road_asphalt")
                {
                    e.push(format!(
                        "LOD{lod}: {under:?} shows by the kerb at ({x}, {z})"
                    ));
                }
                if side.abs() < 0.15 && kerb > sag && under.is_some_and(|(h, _)| h < foot + 0.02) {
                    e.push(format!(
                        "LOD{lod}: the wall's foot {foot} shows at ({x}, {z})"
                    ));
                }
            }
        }
    }
    e.truncate(20);
    fail(e);
}

/// town_bend_120_center (docs/kit/town-contract.md, "Bends"; `_town_bend_wide.py`) with town_town_edge on its two
/// arms: in every LOD the paving covers both strips, their forecourts and the arm ends once, level with the kerb, with
/// nothing of the meadow, the verge or the road above it or showing between it and the kerb, and the walking band is
/// paved throughout. Each arm's end is town_street_center's, so the overlay fits.
#[test]
fn town_bend_120_pavement_is_whole_and_ends_as_the_street() {
    const TOP: f32 = 0.20;
    const KERB_BACK: f32 = 3.25;
    const SIDE: f32 = 5.30;
    /// The road's arc: centre and radius.
    const TURN: (Vec2, f32) = (Vec2::new(6.0, 10.392_305), 10.392_305);
    /// The outer thresholds' fronts: from the arc's centre, degrees apart, half width of the row's two ends, and the
    /// angle to the arm of the line that closes each end.
    const FRONTS: (f32, f32, f32, f32) = (16.042_305, 25.0, 2.85, 18.0);
    /// The inner threshold's front, from the tile's centre.
    const INNER_FRONT: f32 = 7.75;
    let k = kits().pop().unwrap();
    assert_eq!(center_lanes("town_bend_120_center"), vec![0, 2]);
    let slot_tris = |id: &str, lod: usize| {
        let p = k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
        let (doc, b, _) = plain(&k, p).unwrap();
        triangles_with_slot(&mesh_named(&doc, &format!("{id}_lod{lod}")).unwrap(), &b)
    };
    type Tris = Vec<([[f32; 3]; 3], String)>;
    let paving = |tris: &Tris, on: bool| -> Tris {
        tris.iter()
            .filter(|(_, s)| (s == "town_paving") == on)
            .cloned()
            .collect()
    };
    // Triangles whose inside holds (x, z); those edge-on are walls.
    let over = |tris: &Tris, x: f32, z: f32| {
        tris.iter()
            .filter(|(t, _)| {
                let p = Vec2::new(x, z);
                let c = t.map(|[x, _, z]| Vec2::new(x, z));
                let area = (c[1] - c[0]).perp_dot(c[2] - c[0]);
                area.abs() > 1e-6
                    && (0..3).all(|i| (c[(i + 1) % 3] - c[i]).perp_dot(p - c[i]) / area > 1e-4)
            })
            .count()
    };
    // The outline of an arm's rounded ends, in the arm's frame.
    let ends = |tris: &Tris| -> Vec<Vec3> {
        tris.iter()
            .flat_map(|(t, _)| t.map(Vec3::from))
            .filter(|p| {
                let r = Vec2::new(p.x - 11.8, p.z.abs() - 4.10).length();
                p.x > 11.8 + 1e-3 && p.z.abs() < 5.31 && (p.x > 13.0 - 1e-3 || r > 1.2 - 1e-3)
            })
            .collect()
    };
    let apart = |a: &[Vec3], b: &[Vec3]| {
        a.iter()
            .map(|p| b.iter().map(|q| p.distance(*q)).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max)
    };
    let unit = |deg: f32| Vec2::from_angle(deg.to_radians());
    // Lines (outward normal, distance from the tile's centre) with the outer forecourts behind them.
    let mut fronts: Vec<(Vec2, f32)> = [-1.0, 0.0, 1.0]
        .map(|i| {
            let n = unit(240.0 + i * FRONTS.1);
            (n, TURN.0.dot(n) + FRONTS.0)
        })
        .to_vec();
    for (i, side) in [(0, -1.0), (2, 1.0)] {
        let (n, c) = fronts[i];
        let end = n * c + n.perp() * (TURN.0.dot(n.perp()) + side * FRONTS.2);
        let closing = unit(240.0 + side * (30.0 + FRONTS.3));
        fronts.push((closing, end.dot(closing)));
    }
    // Distance from the road's centre line, outside positive, and along the nearer arm (0 on the arc).
    let lateral = |p: Vec2| -> (f32, f32) {
        for (deg, out) in [(0.0, -1.0), (120.0, 1.0)] {
            let q = unit(-deg).rotate(p);
            if q.x >= TURN.0.x {
                return (out * q.y, q.x);
            }
        }
        (p.distance(TURN.0) - TURN.1, 0.0)
    };
    let mut e = vec![];
    for (lod, segments) in [16.0f32, 7.0, 2.0].into_iter().enumerate() {
        let center = slot_tris("town_bend_120_center", lod);
        let pave = paving(&center, true);
        let street = ends(&paving(&slot_tris("town_street_center", lod), true));
        assert!(street.len() > 20);
        for arm in [0, 2] {
            // `turned` goes against the edges' order.
            let own = ends(&turned(&pave, arm));
            let gap = apart(&own, &street).max(apart(&street, &own));
            if gap > 1e-4 {
                e.push(format!("LOD{lod}: arm {arm} ends {gap} m off the street's"));
            }
        }
        let mut whole = pave.clone();
        let edge = slot_tris("town_town_edge", lod);
        let stub = slot_tris("road_straight_edge", lod);
        let mut ground = slot_tris("meadow_base", lod);
        ground.extend(paving(&center, false));
        for arm in [0, 2] {
            whole.extend(turned(&edge, 6 - arm));
            ground.extend(turned(&stub, 6 - arm));
        }
        let foot = pave
            .iter()
            .flat_map(|(t, _)| t.iter().map(|p| p[1]))
            .fold(f32::MAX, f32::min);
        for i in -138..=138 {
            for j in -138..=138 {
                let (x, z) = (0.1 * i as f32 + 0.013, 0.1 * j as f32 + 0.021);
                let p = Vec2::new(x, z);
                let (q, a) = lateral(p);
                let d = q.abs();
                if a > APOTHEM - 0.02 {
                    continue;
                }
                let front = if q > 0.0 {
                    fronts
                        .iter()
                        .map(|(n, c)| c - p.dot(*n))
                        .fold(f32::MAX, f32::min)
                } else {
                    INNER_FRONT - p.dot(unit(60.0))
                };
                let kerb = d - KERB_BACK;
                let side = (SIDE - d).max(front);
                // The kerb's chords cut the turn: there the road and the paving share the ground.
                let sag = if a > 0.0 {
                    0.01
                } else {
                    (TURN.1 + q.signum() * KERB_BACK) * (1.0 - (30.0 / segments).to_radians().cos())
                        + 0.01
                };
                let surface = surface_at(&whole, x, z).map(|h| h.0);
                let under = surface_at(&ground, x, z);
                if (kerb > sag || (3.95..=5.15).contains(&d)) && side > 0.01 {
                    if surface.is_none_or(|h| (h - TOP).abs() > 1e-4) || over(&whole, x, z) > 1 {
                        e.push(format!("LOD{lod}: paving at ({x}, {z}) is {surface:?}"));
                    }
                    if let Some((h, slot)) = under
                        && h > TOP - 0.05
                    {
                        e.push(format!(
                            "LOD{lod}: {slot} at {h} under the paving at ({x}, {z})"
                        ));
                    }
                } else if kerb < -sag || side < -0.01 {
                    if surface.is_some() {
                        e.push(format!("LOD{lod}: paving outside its place at ({x}, {z})"));
                    }
                } else if kerb.abs() <= sag
                    && surface.is_none()
                    && under.is_none_or(|(_, s)| s != "road_kerb" && s != "road_asphalt")
                {
                    e.push(format!(
                        "LOD{lod}: {under:?} shows by the kerb at ({x}, {z})"
                    ));
                }
                if side.abs() < 0.15 && under.is_some_and(|(h, _)| h < foot + 0.02) {
                    e.push(format!(
                        "LOD{lod}: the wall's foot {foot} shows at ({x}, {z})"
                    ));
                }
            }
        }
    }
    e.truncate(20);
    fail(e);
}

/// town_crossing_center (docs/kit/town-contract.md, "Crossing"; `_town_crossing.py`) with town_town_edge on both ends:
/// in every LOD the paving covers each pavement once, on the contract's dip behind the dropped kerb and level
/// elsewhere, over the verge and the meadow. The kerb dips with it, the six bars lie 5 mm over the road, no dash is
/// left at x = 0, and the lanes over the road follow the profile the townspeople walk. The ends are the street's, and
/// the piece turned half round is itself.
#[test]
fn town_crossing_follows_its_dip_and_ends_as_the_street() {
    const TOP: f32 = 0.20;
    const KERB_BACK: f32 = 3.25;
    const SIDE: f32 = 5.30;
    let k = kits().pop().unwrap();
    assert_eq!(center_lanes("town_crossing_center"), vec![0, 3]);
    let slot_tris = |id: &str, lod: usize| {
        let p = k.manifest.pieces.iter().find(|p| p.id == id).unwrap();
        let (doc, b, _) = plain(&k, p).unwrap();
        triangles_with_slot(&mesh_named(&doc, &format!("{id}_lod{lod}")).unwrap(), &b)
    };
    type Tris = Vec<([[f32; 3]; 3], String)>;
    let with = |tris: &Tris, slot: &str| -> Tris {
        tris.iter().filter(|(_, s)| s == slot).cloned().collect()
    };
    let kerb = |x: f32| 0.10 + 0.10 * ((x.abs() - 1.9) / 0.5).clamp(0.0, 1.0);
    let dip = |x: f32, z: f32| (kerb(x) + 0.10 * (z.abs() - KERB_BACK) / 0.65).min(TOP);
    let crown = |z: f32| {
        let t = z.abs();
        if t < 1.5 {
            0.11 - 0.01 * t / 1.5
        } else {
            0.10 - 0.02 * (t - 1.5) / 1.5
        }
    };
    let bar = |x: f32, z: f32| {
        x.abs() < 1.5
            && [0.5, 1.5, 2.5]
                .iter()
                .any(|c: &f32| (z.abs() - c).abs() < 0.25)
    };
    let points =
        |tris: &Tris| -> Vec<Vec3> { tris.iter().flat_map(|(t, _)| t.map(Vec3::from)).collect() };
    let ends = |tris: &Tris| -> Vec<Vec3> {
        points(tris)
            .into_iter()
            .filter(|p| p.x.abs() > 11.8 - 1e-3)
            .collect()
    };
    let apart = |a: &[Vec3], b: &[Vec3]| {
        a.iter()
            .map(|p| b.iter().map(|q| p.distance(*q)).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max)
    };
    let mut e = vec![];
    for lod in 0..3 {
        let center = slot_tris("town_crossing_center", lod);
        let street = slot_tris("town_street_center", lod);
        let edge = slot_tris("town_town_edge", lod);
        let own = with(&center, "town_paving");
        // The outline of the ends: LOD0's walls and edging are cut in other places along the side.
        let rim = |t: &Tris| -> Vec<Vec3> {
            ends(&with(t, "town_paving"))
                .into_iter()
                .filter(|p| {
                    let r = Vec2::new(p.x.abs() - 11.8, p.z.abs() - 4.10).length();
                    p.x.abs() > 13.0 - 1e-3 || (p.z.abs() > 4.10 && r > 1.2 - 1e-3)
                })
                .collect()
        };
        let (a, b) = (rim(&center), rim(&street));
        assert!(a.len() > 20 && b.len() > 20);
        let gap = apart(&a, &b).max(apart(&b, &a));
        if gap > 1e-4 {
            e.push(format!("LOD{lod}: the ends are {gap} m off the street's"));
        }
        let gap = apart(&points(&center), &points(&turned(&center, 3)));
        if gap > 1e-3 {
            e.push(format!("LOD{lod}: {gap} m off itself turned half round"));
        }
        let parts = [own.clone(), edge.clone(), turned(&edge, 3)];
        let paint = with(&center, "road_paint");
        let bed: Tris = center
            .iter()
            .filter(|(_, s)| s != "town_paving" && s != "road_paint")
            .cloned()
            .collect();
        let stub = slot_tris("road_straight_edge", lod);
        let mut ground = slot_tris("meadow_base", lod);
        ground.extend(bed.iter().filter(|(_, s)| s == "road_verge").cloned());
        ground.extend(turned(&stub, 3));
        ground.extend(stub);
        for i in -138..=138 {
            for j in -60..=60 {
                let (x, z) = (0.1 * i as f32 + 0.013, 0.1 * j as f32 + 0.021);
                let on = z.abs() > KERB_BACK && z.abs() < SIDE;
                let hits: Vec<f32> = parts
                    .iter()
                    .filter_map(|t| surface_at(t, x, z).map(|h| h.0))
                    .collect();
                if hits.len() != usize::from(on)
                    || hits.iter().any(|h| (h - dip(x, z)).abs() > 1e-4)
                {
                    e.push(format!("LOD{lod}: paving at ({x}, {z}) is {hits:?}"));
                }
                if on
                    && let Some((h, slot)) = surface_at(&ground, x, z)
                    && h > dip(x, z) - 0.03
                {
                    e.push(format!(
                        "LOD{lod}: {slot} at {h} under the paving at ({x}, {z})"
                    ));
                }
                if x.abs() < 5.9 && z.abs() < 2.98 {
                    let h = surface_at(&bed, x, z).unwrap().0;
                    if (h - crown(z)).abs() > 1e-4 {
                        e.push(format!("LOD{lod}: the road at ({x}, {z}) is {h}"));
                    }
                    let h = surface_at(&paint, x, z).map(|h| h.0);
                    let want = bar(x, z).then(|| crown(z) + 0.005);
                    let same = match (h, want) {
                        (Some(h), Some(w)) => (h - w).abs() < 1e-4,
                        (None, None) => true,
                        _ => x.abs() > 4.0, // the dashes
                    };
                    if !same {
                        e.push(format!(
                            "LOD{lod}: paint at ({x}, {z}) is {h:?}, not {want:?}"
                        ));
                    }
                }
            }
            let x = 0.1 * i as f32 + 0.031; // off the kerb's joints
            for z in [3.12, -3.12] {
                if x.abs() < 5.9 {
                    let h = surface_at(&bed, x, z).unwrap().0;
                    // A joint of LOD0 is 32 mm wide and 14 mm deep.
                    if (h - kerb(x)).abs() > if lod == 0 { 0.0145 } else { 1e-4 } {
                        e.push(format!("LOD{lod}: the kerb at ({x}, {z}) is {h}"));
                    }
                }
            }
        }
        // No face of the kerb stands over its dipped top.
        for (t, _) in with(&center, "road_kerb") {
            let t = t.map(Vec3::from);
            for i in 0..3 {
                for s in 1..20 {
                    let p = t[i].lerp(t[(i + 1) % 3], 0.05 * s as f32);
                    if p.y > kerb(p.x) + 1e-4 {
                        e.push(format!("LOD{lod}: a kerb face reaches {p}"));
                    }
                }
            }
        }
        // The lanes over the road, from kerb lane to kerb lane.
        for (x, side) in [(-0.75, 1.0), (-0.75, -1.0), (0.75, 1.0), (0.75, -1.0)] {
            for j in 0..420 {
                let t = 0.01 * j as f32 + 0.005;
                let z = side * t;
                let want = if t < 3.0 {
                    crown(z) + if bar(x, z) { 0.005 } else { 0.0 }
                } else if t < KERB_BACK {
                    0.10
                } else {
                    dip(x, z)
                };
                let h = surface_at(&center, x, z).map_or(f32::MIN, |h| h.0);
                if (h - want).abs() > 1e-4 {
                    e.push(format!(
                        "LOD{lod}: the lane at ({x}, {z}) is {h}, not {want}"
                    ));
                }
            }
        }
    }
    e.truncate(20);
    fail(e);
}
