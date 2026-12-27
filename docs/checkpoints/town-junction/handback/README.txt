Town junction handback (town_junction_center, tile town_junction). Nothing here is applied on the branch.

Land it: python3 docs/checkpoints/town-junction/handback/apply.py from the repo root, then `make ui-schema`, then
`make thumbs` (the tile sits in AWAITING_THUMBNAILS until then). It edits:
  assets/kit/manifest.json                 manifest-piece.json, before town_town_edge
  data/tiles/town_junction.ron             the tile
  hex-core catalog.rs, world.rs, data_validator.rs; hex-app thumbs.rs; hex-play play.rs   registration and counts
  web/ui words.ts, audio-mix.ts, audio.test.ts   its name, and the town stinger
  hex-play kit_gate.rs, walk/tests.rs, play/grass.rs   the three new tests

data/pieces.ron: no entry. The file holds props, trees and heroes only, and every_kit_piece_has_a_pieces_entry fails an
entry for a centre ("entry for no manifest prop, tree or hero"). town_street_center has none either.

Grass and walker: no new boxes. `grass::paved_seams` lays its boxes (centre 12.828 out, 4.275 either side of the arm;
half 1.028 x 1.025) at every covered edge, so edges 0, 2 and 4 are served as edges 0 and 3 are. The centre piece itself is
ground for both. The tests in walk_test.rs and grass_test.rs hold that.

measures.json: every number of the placement, from measure.py on the pieces' GLBs.

Needs work in the engine: hex_play::folk::is_street wants paved edges 0 and 3, so nobody walks a junction yet. The
lanes to give it are in measures.json (`lanes`).
