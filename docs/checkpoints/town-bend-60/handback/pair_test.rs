    /// The sharp town bend lists its trimmed stubs, and still carries its pavements over a paved seam on either arm.
    /// The country bend, with the same stubs, gets no pair piece.
    #[test]
    fn a_tile_with_its_own_edge_pieces_still_joins_pavements() {
        let c = catalog();
        for (tile, paved) in [("town_bend_60", true), ("road_bend_60", false)] {
            for arm in [0u8, 1] {
                let at = |cell: Axial| {
                    let (id, rot) = if cell == Axial::ORIGIN {
                        (tile, 0)
                    } else if cell == Axial::ORIGIN.neighbor(arm) {
                        ("town_street", arm)
                    } else {
                        return None;
                    };
                    Some((c.get(id)?, rot, None))
                };
                let pieces = pair_edge_pieces(&c, Axial::ORIGIN, at);
                for (e, p) in pieces.iter().enumerate() {
                    let want = (paved && e == usize::from(arm)).then_some("town_town_edge");
                    assert_eq!(p.as_ref().map(KitRef::as_str), want, "{tile} {arm} {e}");
                }
            }
        }
    }

