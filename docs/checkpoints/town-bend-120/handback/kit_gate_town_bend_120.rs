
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
