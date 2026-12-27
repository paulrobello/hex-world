Town variants handback (town_house_mirror, town_shop_sage, town_shop_cream). Nothing here is applied on the branch.

1. manifest-entries.json.txt   insert before "person_cap" in assets/kit/manifest.json (pack `town`, nine slots each,
                               sets `plaster` and `brick` only: no new texture set)
2. pieces-entries.ron.txt      insert after town_shop in data/pieces.ron
3. hero_variants in data/pieces.ron:
     town_house:   hero_variants: ["town_house_mirror"],
     town_shop:    hero_variants: ["town_shop_sage", "town_shop_cream"],
4. rust.patch                  git apply: the KINDS rows in crates/hex-play/src/walk/tests.rs become town_house* and
                               town_shop*. No kit_gate change is needed.

Order: land 1 to 4 together. `every_prop_piece_is_classified` and `ground_boxes_match_the_kit` pass with all four in.
With them in on a scratch copy: kit-provenance (all three), kit-check and cargo test --workspace all exit 0.
A mirrored house's collider is the original's own box, so its stack stands 5 cm outside it.
The tile at the origin (the thumbnail cell) draws town_house_mirror in its second house slot.
Which street cells draw a variant follows from the seeded pick (about one slot in three): street.json shows cells
(-1..2, 1). No existing test pins a town_street pick.
