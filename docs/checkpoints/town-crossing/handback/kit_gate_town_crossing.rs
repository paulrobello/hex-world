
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
