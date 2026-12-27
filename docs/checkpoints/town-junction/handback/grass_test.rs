
    /// The three arms of a town junction clear the same ground as a street's two ends.
    #[test]
    fn a_junctions_paved_seams_are_its_arms() {
        for arm in 0..6u8 {
            let turn = cos_sin_deg(60.0 * f32::from(arm));
            for (x, z, paved) in [
                (13.8, 5.2, true),
                (12.9, -5.25, true),
                (13.8, 5.4, false),
                (11.0, 5.0, false),
            ] {
                let p = turn * x + turn.perp() * z;
                assert_eq!(
                    on_paved_seam(0b01_0101, p),
                    paved && arm % 2 == 0,
                    "{arm} ({x}, {z})"
                );
            }
        }
    }
