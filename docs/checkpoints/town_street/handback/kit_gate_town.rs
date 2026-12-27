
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
