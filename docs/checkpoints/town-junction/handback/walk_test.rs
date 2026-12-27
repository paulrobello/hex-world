
/// A walker keeps to the paving from a town junction's arm, whichever it is, to the street or junction beyond, all
/// the way round a corner and up to the shop's threshold.
#[test]
fn the_walker_goes_round_a_town_junction_on_the_paving() {
    for arm in [0u8, 2, 4] {
        let turn = piece_rotation(arm);
        let next = Axial::ORIGIN.neighbor(arm);
        let at = |x: f32, z: f32| (turn * Vec3::new(x, 0.0, z)).xz();
        for (tile, rotation) in [("town_street", arm), ("town_junction", 1)] {
            let g = world(&[(0, 0, "town_junction", 0), (next.q, next.r, tile, rotation)]);
            for z in [4.2, 4.9, -4.2, -4.9] {
                for i in 0..100 {
                    let x = 4.0 + 0.13 * i as f32;
                    let y = g.ground(at(x, z)).unwrap();
                    assert!((y - 0.2).abs() < 0.01, "{tile} {arm} ({x}, {z}): {y}");
                }
            }
            for i in 0..=60 {
                for r in [2.295, 1.595] {
                    let a = (210.0 + i as f32).to_radians();
                    let y = g
                        .ground(at(3.75 + r * a.cos(), 6.495 + r * a.sin()))
                        .unwrap();
                    assert!((y - 0.2).abs() < 0.01, "{tile} {arm} bend {i} {r}: {y}");
                }
            }
            let y = g.ground(at(7.6 * 0.5, 7.6 * 0.866)).unwrap();
            assert!((y - 0.2).abs() < 0.01, "{tile} {arm} forecourt: {y}");
        }
        let road = world(&[
            (0, 0, "town_junction", 0),
            (next.q, next.r, "road_straight", arm),
        ]);
        assert!(road.ground(at(13.6, 4.5)).unwrap() < 0.1, "arm {arm}");
    }
}
