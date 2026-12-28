
/// A walker keeps to the paving on both sides of a sharp town bend, along the lanes people use, and on into the
/// street or junction beyond either arm. The ground between the arms, behind the inside corner, is meadow.
#[test]
fn the_walker_goes_round_a_sharp_town_bend_on_the_paving() {
    let c = Vec2::new(6.0, 3.464_101_6);
    let inner = Vec2::new(9.093_267, 5.25);
    let bisector = Vec2::from_angle(30f32.to_radians());
    let mirror = |p: Vec2| p.dot(bisector) * 2.0 * bisector - p;
    for arm in [0u8, 1] {
        let next = Axial::ORIGIN.neighbor(arm);
        for (tile, rotation) in [("town_street", arm), ("town_junction", (arm + 1) % 2)] {
            let g = world(&[(0, 0, "town_bend_60", 0), (next.q, next.r, tile, rotation)]);
            let paved = |p: Vec2| {
                let y = g.ground(p).unwrap();
                assert!((y - 0.2).abs() < 0.01, "{tile} {arm} {p}: {y}");
            };
            for d in [4.2, 4.9] {
                for i in 0..=100 {
                    // Along the arm the neighbour is on, over the seam.
                    for z in [-d, d] {
                        let from = if z < 0.0 { 6.0 } else { inner.x };
                        let p = Vec2::new(from + (17.0 - from) * 0.01 * i as f32, z);
                        paved(if arm == 0 { p } else { mirror(p) });
                    }
                    let a = Vec2::from_angle((270.0 - 1.2 * i as f32).to_radians());
                    paved(c + a * (3.464_101_6 + d));
                    paved(inner + a * (inner.y - d));
                }
            }
            assert!(g.ground(bisector * 12.0).unwrap() < 0.1, "{tile} {arm}");
        }
        let road = world(&[
            (0, 0, "town_bend_60", 0),
            (next.q, next.r, "road_straight", arm),
        ]);
        let end = Vec2::new(13.6, -4.5);
        let end = if arm == 0 { end } else { mirror(end) };
        assert!(road.ground(end).unwrap() < 0.1, "arm {arm}");
    }
}
