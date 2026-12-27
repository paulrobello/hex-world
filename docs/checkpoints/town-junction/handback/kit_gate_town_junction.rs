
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
