
/// A walker keeps to the paving round both sides of the wide town bend, from one arm to the other, out on to the street
/// or junction beyond, and up to every threshold.
#[test]
fn the_walker_goes_round_a_wide_town_bend_on_the_paving() {
    let c = Vec2::new(6.0, 10.392_305);
    for arm in [0u8, 2] {
        let turn = piece_rotation(arm);
        let next = Axial::ORIGIN.neighbor(arm);
        for (tile, rotation) in [
            ("town_street", arm),
            ("town_junction", 1),
            ("town_bend_120", 3 + arm),
        ] {
            let g = world(&[(0, 0, "town_bend_120", 0), (next.q, next.r, tile, rotation)]);
            let level = |p: Vec2, what: &str| {
                let y = g.ground(p).unwrap();
                assert!((y - 0.2).abs() < 0.01, "{tile} {arm} {what} {p}: {y}");
            };
            for d in [4.2, 4.9, -4.2, -4.9] {
                for i in 0..88 {
                    level((turn * Vec3::new(6.0 + 0.1 * i as f32, 0.0, d)).xz(), "arm");
                }
                for i in 0..=60 {
                    let u = Vec2::from_angle((210.0 + i as f32).to_radians());
                    level(c + u * (c.y + d), "arc");
                }
            }
            for deg in [215.0f32, 240.0, 265.0] {
                level(c + Vec2::from_angle(deg.to_radians()) * 15.95, "forecourt");
            }
            level(Vec2::from_angle(60f32.to_radians()) * 7.6, "forecourt");
        }
    }
}
