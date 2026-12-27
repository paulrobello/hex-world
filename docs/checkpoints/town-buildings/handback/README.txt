Town buildings handback (town_house, town_shop). Nothing here is applied on the branch.

1. manifest-entries.json.txt   append to "pieces" in assets/kit/manifest.json
2. pieces-entries.ron.txt      append after tree_willow_b in data/pieces.ron
3. rust.patch                  git apply: the `town` pack in hex_assets::PACKS (last, so it streams after the
                               others), the pack order test, and the KINDS rows for the walk test. The street
                               agent's pieces need the same PACKS change: land it once.
4. walk::tests::every_prop_piece_is_classified fails ("listed but never placed") until data/tiles places both
   pieces. That is the test working: land the town tile in the same commit.

Placement on the street tile (runtime x, z): north side at [x, -5.7] yaw 90, south side at [x, 5.7] yaw 270.
The house is 6.8 m wide and the shop 5.4 m, each centred on its x, so -2.7 and 3.4 (north), 2.7 and -3.4 (south)
put them side by side with no overlap: 12.2 m, against about 12 m of frontage in the spec.
