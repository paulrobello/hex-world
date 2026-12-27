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
                if idx.chunks_exact(3).any(|t| {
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
