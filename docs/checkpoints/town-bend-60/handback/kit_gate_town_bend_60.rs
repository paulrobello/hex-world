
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
