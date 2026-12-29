use bevy::math::{Quat, Vec2, Vec3};
use hex_core::{Axial, HEX_RADIUS, TileCatalog};

use super::*;
use crate::{boids::plan::canopy_perches, play::PlayTile};

const APOTHEM: f32 = HEX_RADIUS * 0.866_025_4;

fn glb(piece: &str) -> (gltf::Document, Vec<gltf::buffer::Data>) {
    let path = format!(
        "{}/../../assets/kit/p1/{piece}/{piece}.glb",
        env!("CARGO_MANIFEST_DIR")
    );
    let bytes = std::fs::read(path).unwrap();
    let plain = hex_assets::rewrite_glb(&bytes).unwrap();
    let (doc, buffers, _) = gltf::import_slice(&plain).unwrap();
    (doc, buffers)
}

/// The triangles of `mesh`, in its node's frame.
fn tris(doc: &gltf::Document, buffers: &[gltf::buffer::Data], mesh: &str) -> Vec<[Vec3; 3]> {
    let mesh = doc.meshes().find(|m| m.name() == Some(mesh)).unwrap();
    let mut out = vec![];
    for prim in mesh.primitives() {
        let rd = prim.reader(|b| Some(&buffers[b.index()]));
        let pos: Vec<Vec3> = rd.read_positions().unwrap().map(Vec3::from).collect();
        let idx: Vec<u32> = rd.read_indices().unwrap().into_u32().collect();
        out.extend(
            idx.as_chunks::<3>()
                .0
                .iter()
                .map(|t| [pos[t[0] as usize], pos[t[1] as usize], pos[t[2] as usize]]),
        );
    }
    out
}

/// The highest surface of `tris` over (x, z), barycentric in XZ.
fn top(tris: &[[Vec3; 3]], x: f32, z: f32) -> Option<f32> {
    tris.iter()
        .filter_map(|[a, b, c]| {
            let d = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
            if d.abs() < 1e-9 {
                return None;
            }
            let l1 = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / d;
            let l2 = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / d;
            let l3 = 1.0 - l1 - l2;
            (l1.min(l2).min(l3) >= -1e-5).then_some(l1 * a.y + l2 * b.y + l3 * c.y)
        })
        .reduce(f32::max)
}

#[test]
fn the_coast_frame_round_trips() {
    for (s, a) in [(0.0, 0.0), (5.0, -1.0), (9.1, 0.0), (-8.0, 12.0)] {
        let (s2, a2) = coast(local(s, a));
        assert!((s - s2).abs() < 1e-4 && (a - a2).abs() < 1e-4, "{s},{a}");
    }
    // Seaward is between the ocean edges 0 and 1 (-30 degrees in Blender XY, +30 in runtime XZ).
    let sea = local(1.0, 0.0) - local(0.0, 0.0);
    assert!((sea - Vec2::new(30f32.to_radians().cos(), 0.5)).length() < 1e-5);
    // At every rotation the frame turns with the tile.
    for rot in 0..6u8 {
        let p = local(7.0, -3.0);
        let (s, a) = tile_coast(rot, tile_offset(rot, p));
        assert!(
            (s - 7.0).abs() < 1e-4 && (a + 3.0).abs() < 1e-4,
            "rot {rot}"
        );
    }
}

/// The socket constants are the GLB's `anchor-prop-<n>` nodes (`_harbor.py` `add_socket`).
#[test]
fn sockets_match_the_glb() {
    let (doc, _) = glb(PIECE);
    for (name, (s, a)) in [
        ("anchor-prop-0", ANCHOR_PROP_0),
        ("anchor-prop-1", ANCHOR_PROP_1),
    ] {
        let node = doc.nodes().find(|n| n.name() == Some(name)).unwrap();
        let t = Vec3::from(node.transform().decomposed().0);
        let p = local(s, a);
        assert!(
            (Vec2::new(t.x, t.z) - p).length() < 1e-3,
            "{name}: GLB {t}, constant {p}"
        );
        assert!((t.y + 1.4).abs() < 1e-3, "{name} on the water at rest");
    }
}

/// A hull's waterline outline at a berth: a lens of `half_len` and `half_beam`, its centre
/// `off` along the bow (the sailing boat's hull runs 0.29 m forward of its origin).
fn outline(b: &Berth, half_len: f32, half_beam: f32, off: f32) -> Vec<(f32, f32)> {
    let h = b.heading_deg.to_radians();
    let (hs, ha) = (h.cos(), h.sin());
    let mut out = vec![];
    for i in -24..=24 {
        let u = i as f32 / 24.0;
        let t = off + half_len * u;
        let w = half_beam * (1.0 - u * u).max(0.0).sqrt();
        for j in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            out.push((b.at.0 + hs * t - ha * w * j, b.at.1 + ha * t + hs * w * j));
        }
    }
    out
}

/// Each berth's hull (boat_sail 6.13 m overall from -2.77 to 3.35 along the bow, 1.9 m beam;
/// boat_rowing 3.57 m by 1.41 m, export reports) keeps 0.2 m clear of every solid part of the
/// works, the sailing boat lies within 1 m of `anchor-prop-1`, and the rowing boat's offset from
/// `anchor-prop-0` (whose own pose overlaps the jetty) stays the measured 2.25 m.
#[test]
fn berths_are_clear_of_the_works() {
    for b in BERTHS {
        let (hl, hb, off) = if b.sailing {
            (3.06, 0.95, 0.29)
        } else {
            (1.79, 0.71, 0.0)
        };
        for (s, a) in outline(&b, hl, hb, off) {
            for k in 0..16 {
                let ang = k as f32 * std::f32::consts::TAU / 16.0;
                let (ps, pa) = (s + 0.2 * ang.cos(), a + 0.2 * ang.sin());
                assert!(!HarborWorks::solid(ps, pa), "{b:?}: hull at ({s}, {a})");
            }
        }
        let socket = if b.socket == 0 {
            ANCHOR_PROP_0
        } else {
            ANCHOR_PROP_1
        };
        let d = Vec2::new(b.at.0 - socket.0, b.at.1 - socket.1).length();
        if b.sailing {
            assert!(d < 1.0, "sailing berth {d} m from its socket");
        } else {
            assert!(
                (d - 2.25).abs() < 0.05,
                "rowing berth {d} m from its socket"
            );
        }
        assert!(calm(b.at.0, b.at.1) > 0.99, "{b:?} lies in the calm basin");
    }
    // anchor-prop-0's own pose (bow along the socket's yaw, -30 degrees in Blender: seaward) has
    // no room for either hull: the jetty end behind and the breakwater's inner face 1.4 m ahead.
    let at0 = Berth {
        sailing: false,
        at: ANCHOR_PROP_0,
        heading_deg: 0.0,
        socket: 0,
    };
    assert!(
        outline(&at0, 1.79, 0.71, 0.0)
            .iter()
            .any(|&(s, a)| HarborWorks::solid(s, a))
    );
}

/// The keep-out holds every solid part of the works with [`KEEP_MARGIN`] round it, and the basin.
#[test]
fn the_keep_out_covers_the_works_and_the_basin() {
    let mut n = 0;
    for i in -160..=160 {
        for j in -160..=160 {
            let (s, a) = (i as f32 * 0.1, j as f32 * 0.1);
            let near = (0..12).any(|k| {
                let ang = k as f32 * std::f32::consts::TAU / 12.0;
                let r = KEEP_MARGIN * 0.95;
                HarborWorks::solid(s + r * ang.cos(), a + r * ang.sin())
            });
            if HarborWorks::solid(s, a) || near {
                assert!(HarborWorks::keeps_out(s, a), "({s}, {a})");
                n += 1;
            }
        }
    }
    assert!(n > 1000);
    for b in BERTHS {
        assert!(
            HarborWorks::keeps_out(b.at.0, b.at.1),
            "the basin is not sailing water"
        );
    }
    // Open sea beyond the breakwater stays sailable.
    assert!(!HarborWorks::keeps_out(14.0, 2.0));
    assert!(!HarborWorks::keeps_out(9.0, 9.0));
}

/// The calm is 0 on every tile edge (neighbours' water agrees at the seams), 0 on the open sea
/// outside the breakwater, and full in the basin.
#[test]
fn calm_is_zero_on_every_edge_and_full_in_the_basin() {
    for e in 0..6 {
        let a = (60.0 * e as f32).to_radians();
        let (n, t) = (Vec2::new(a.cos(), a.sin()), Vec2::new(-a.sin(), a.cos()));
        for k in -40..=40 {
            let p = n * APOTHEM + t * (k as f32 * 0.2);
            let (s, a) = coast(p);
            assert_eq!(calm(s, a), 0.0, "edge {e} at {p}");
        }
    }
    assert_eq!(calm(14.0, 2.0), 0.0, "open sea outside the breakwater");
    assert_eq!(calm(9.0, 9.0), 0.0, "open sea past the mouth");
    for (s, a) in [(6.0, -3.0), (8.0, -1.5), (7.0, -6.0), (9.5, 0.5)] {
        assert_eq!(calm(s, a), 1.0, "basin ({s}, {a})");
    }
    for i in -160..=160 {
        for j in -160..=160 {
            let c = calm(i as f32 * 0.1, j as f32 * 0.1);
            assert!((0.0..=1.0).contains(&c));
        }
    }
}

/// The store constant is the tile's `house_cottage_b` placement in `data/tiles/harbor.ron`.
#[test]
fn the_store_is_the_tiles_cottage() {
    let c = TileCatalog::builtin().unwrap();
    let def = c.get(PIECE).unwrap();
    let h = def
        .props
        .hero
        .iter()
        .find(|h| h.piece.as_str() == STORE.piece)
        .unwrap();
    assert_eq!(
        (h.at[0], h.at[1], h.yaw_deg, h.y),
        (STORE.at.0, STORE.at.1, STORE.yaw_deg, STORE.y)
    );
    let works = def
        .props
        .hero
        .iter()
        .find(|h| h.piece.as_str() == PIECE)
        .unwrap();
    assert_eq!(
        (works.at, works.yaw_deg),
        ([0.0, 0.0], 0.0),
        "the works frame is the tile frame"
    );
}

/// Owner HQ1 O1: the bollards' perches sit on the bollard caps of the harbour's LOD0.
#[test]
fn bollard_perches_sit_on_the_bollards() {
    let (doc, buffers) = glb(PIECE);
    let t = tris(&doc, &buffers, "harbor_lod0");
    let p = perches();
    let n = QUAY_BOLLARDS.len() + BREAK_BOLLARDS.len();
    for q in &p[..n] {
        let y = top(&t, q.x, q.z).unwrap();
        assert!((y - q.y).abs() < 0.03, "bollard perch {q}: cap at {y}");
    }
}

/// Owner HQ1 O2: the ridge perches sit on the store's ridge, the cottage's LOD0 placed as the tile
/// places it (yaw 30, 0.3 m up on the apron).
#[test]
fn store_ridge_perches_sit_on_the_cottage_ridge() {
    let (doc, buffers) = glb(STORE.piece);
    let t = tris(&doc, &buffers, "house_cottage_b_lod0");
    let yaw = Quat::from_rotation_y(-STORE.yaw_deg.to_radians());
    let at = Vec3::new(STORE.at.0, STORE.y, STORE.at.1);
    let n = QUAY_BOLLARDS.len() + BREAK_BOLLARDS.len();
    let ridge = &perches()[n..];
    assert_eq!(ridge.len(), STORE_RIDGE_Z.len());
    for q in ridge {
        let l = yaw.inverse() * (*q - at);
        let y = top(&t, l.x, l.z).unwrap();
        assert!(
            (y - l.y).abs() < 0.03,
            "ridge perch {q} (piece {l}): roof at {y}"
        );
        assert!(l.z.abs() < 2.2, "between the stacks");
    }
}

/// The trap: the store's ridge is the harbour's, so the shared cottage has no perches of its own
/// and no other tile gains roosts from it; the harbour tile gets all 12 at every rotation.
#[test]
fn only_the_harbour_roosts_on_the_cottage() {
    assert!(canopy_perches(STORE.piece).is_empty());
    assert_eq!(canopy_perches(PIECE).len(), 12);
    let c = TileCatalog::builtin().unwrap();
    let all = |t: &str| t != "never";
    let mut tiles = vec![];
    for (k, def) in c.tiles().iter().enumerate() {
        tiles.push(PlayTile {
            cell: Axial::new(k as i32 * 3, 0),
            tile: def.id.clone(),
            rotation: 0,
            level: 0,
        });
    }
    // Leaving the cottage undrawn changes no tile's roosts: it carries none of its own anywhere.
    let all_roosts = crate::boids::plan::roosts(&tiles, &c, &all);
    let no_cottage = crate::boids::plan::roosts(&tiles, &c, &|p: &str| p != STORE.piece);
    assert_eq!(all_roosts, no_cottage);
    let harbour = tiles.iter().find(|t| t.tile == PIECE).unwrap().cell;
    assert_eq!(all_roosts.iter().filter(|r| r.cell == harbour).count(), 12);
    for rot in 0..6u8 {
        let t = [PlayTile {
            cell: Axial::new(2, -1),
            tile: PIECE.to_owned(),
            rotation: rot,
            level: 0,
        }];
        let r = crate::boids::plan::roosts(&t, &c, &all);
        assert_eq!(r.len(), 12, "rot {rot}");
        let centre = Vec2::from(t[0].cell.to_world(HEX_RADIUS));
        for (got, want) in r.iter().zip(perches()) {
            let off = tile_offset(rot, Vec2::new(want.x, want.z));
            let p = centre + off;
            assert!((Vec2::new(got.pos.x, got.pos.z) - p).length() < 1e-3);
            assert!((got.pos.y - want.y).abs() < 1e-4);
        }
    }
}

/// The perched gull's soles (owner BDQ2 O1, 2026-12-28) stand on every harbour perch, posed as
/// `boid_material.wesl` poses them: facing the sea, the pivot `perch_lift` over the perch point. No sole
/// point sinks into the bollard cap or the ridge, and each foot touches: the ridge falls away under the
/// toes and heel of a foot laid across it. The songbirds have no legs.
#[test]
fn gull_feet_stand_on_the_harbour_perches() {
    use crate::boids::{BIRDS, GULL};
    let verts = |id: &str| -> Vec<(Vec3, [f32; 2])> {
        let (doc, buffers) = glb(id);
        let name = format!("{id}_lod0");
        let mesh = doc.meshes().find(|m| m.name() == Some(&name)).unwrap();
        let prim = mesh.primitives().next().unwrap();
        let rd = prim.reader(|b| Some(&buffers[b.index()]));
        let uv = rd.read_tex_coords(1).unwrap().into_f32();
        rd.read_positions()
            .unwrap()
            .map(Vec3::from)
            .zip(uv)
            .collect()
    };
    let is_leg = |m: &[f32; 2]| m[0] > 0.5 && m[1] > 0.5;
    for b in BIRDS {
        assert!(!verts(b.id).iter().any(|(_, m)| is_leg(m)), "{}", b.id);
    }
    let gull = verts(GULL.id);
    // Only U > 0 is posed: a wing root at U 0 would stay behind when the wing folds and tear a notch.
    for (id, v) in BIRDS
        .iter()
        .map(|b| (b.id, verts(b.id)))
        .chain([(GULL.id, gull.clone())])
    {
        let low = v.iter().map(|(_, m)| m[0]).filter(|&u| u > 0.0);
        assert!(low.fold(1.0, f32::min) < 0.01, "{id}: wing root weight");
    }
    let sole: Vec<Vec3> = gull
        .iter()
        .filter(|(p, m)| is_leg(m) && p.y < -GULL.pivot_to_feet_m + 0.001)
        .map(|(p, _)| *p)
        .collect();
    assert!(sole.iter().any(|p| p.x > 0.0) && sole.iter().any(|p| p.x < 0.0));
    let (doc, buffers) = glb(PIECE);
    let mut roof = tris(&doc, &buffers, "harbor_lod0");
    let (doc, buffers) = glb(STORE.piece);
    let yaw = Quat::from_rotation_y(-STORE.yaw_deg.to_radians());
    let at = Vec3::new(STORE.at.0, STORE.y, STORE.at.1);
    roof.extend(
        tris(&doc, &buffers, "house_cottage_b_lod0")
            .iter()
            .map(|t| t.map(|p| at + yaw * p)),
    );
    let fwd = seaward();
    let right = Vec3::Y.cross(fwd);
    for q in perches() {
        for side in [-1.0, 1.0] {
            // The whole sole, not its corners: a ridge's crest runs under the middle of the foot.
            let foot: Vec<Vec3> = sole.iter().copied().filter(|p| p.x * side > 0.0).collect();
            let gaps: Vec<f32> = foot
                .iter()
                .flat_map(|a| foot.iter().map(move |b| (a, b)))
                .flat_map(|(a, b)| (0..=20).map(move |k| a.lerp(*b, k as f32 / 20.0)))
                .map(|p| {
                    let s = p * GULL.scale;
                    let w = q + right * s.x + fwd * s.z + Vec3::Y * (s.y + GULL.perch_lift());
                    w.y - top(&roof, w.x, w.z).unwrap()
                })
                .collect();
            let near = gaps.iter().copied().fold(f32::MAX, f32::min);
            assert!(
                (-0.001..0.008).contains(&near),
                "perch {q}: sole {near} over it"
            );
        }
    }
}
