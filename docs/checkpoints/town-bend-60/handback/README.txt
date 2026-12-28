Sharp town bend handback (town_bend_60_center, tile town_bend_60). Nothing here is applied on the branch.

Land it: python3 docs/checkpoints/town-bend-60/handback/apply.py from the repo root, then `make ui-schema`, then
`make thumbs` (the tile sits in AWAITING_THUMBNAILS until then). It edits:
  assets/kit/manifest.json                 manifest-piece.json, before town_town_edge
  data/tiles/town_bend_60.ron              the tile
  hex-core catalog.rs, world.rs, data_validator.rs; hex-app thumbs.rs; hex-play play.rs   registration and counts
  hex-core world.rs `pair_edge_pieces`      a tile with Explicit edge pieces got no overlay at all, so town_town_edge was
                                           never drawn on this tile. It now gets one on its paved edges; pair_test.rs
  web/ui words.ts, audio-mix.ts, audio.test.ts   its name, and the town stinger
  hex-play kit_gate.rs, walk/tests.rs      the new tests

data/pieces.ron: no entry. The file holds props, trees and heroes only, and every_kit_piece_has_a_pieces_entry fails an
entry for a centre. town_junction_center has none either.

measures.json: every number of the placement and the exact lanes checked (`lanes`), from measure.py on the pieces'
GLBs. room.json: the options for the inside corner, measured before modelling.

Not here: hex_play::folk (strips of 60 and 300 degrees, the corner radii, the outer arc and the band test).
the_town_tiles_have_strips_and_country_roads_have_none fails from the moment the tile lands until that is in.
