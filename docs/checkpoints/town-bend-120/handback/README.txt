Wide town bend handback (town_bend_120_center, tile town_bend_120). Nothing here is applied on the branch.

Made for main at 585cafd (town sounds merged). From the repo root:
  python3 docs/checkpoints/town-bend-120/handback/apply.py
  (cd web/ui && node_modules/.bin/biome format --write src/audio-mix.ts test/audio.test.ts)   a line outgrows 120 columns
  make ui-schema
  make thumbs                               the tile sits in AWAITING_THUMBNAILS until then
It raises the tile and thumbnail counts by one tile instead of setting them, so it lands before or after town_bend_60's.
It edits:
  assets/kit/manifest.json                 manifest-piece.json, before town_town_edge
  data/tiles/town_bend_120.ron             the tile
  hex-core catalog.rs, world.rs, data_validator.rs; hex-app thumbs.rs; hex-play play.rs   registration and counts
  web/ui words.ts, audio-mix.ts, audio.test.ts   its name ("Town wide bend"), the town stinger and murmur
  hex-play kit_gate.rs, walk/tests.rs       the two new tests

BLOCKS LANDING: with the tile in the catalog, cargo test fails one existing test, folk::tests::
the_town_tiles_have_strips_and_country_roads_have_none (every paved tile must have strips). hex_play::folk needs the bend
first: see "Townspeople" below. Everything else passes on MiniMac with this handback applied to main at 585cafd: fmt, kit-check, lint,
ui-check and the rest of cargo test --workspace. The new gate test fails, as it should, with a front or the arc 0.1 m off.

data/pieces.ron: no entry, though the brief asks for one. every_kit_piece_has_a_pieces_entry fails an entry for a centre
("entry for no manifest prop, tree or hero"); town_street_center and town_junction_center have none either.

measures.json: every number of the placement, from measure.py on the pieces' GLBs. measure.py fails if one does not hold.

Runtime (dispatch.md, item 11)
  Cars, car height, sim path   handled: the road, its sockets and the path points are road_bend_120's.
  Walker and grass             handled: the centre is ground; grass::paved_seams serves every covered edge.
  Sound                        handled: apply.py adds the tile to the town stinger and the murmur, and the town-street one-shot goes by
    the id's `town_`. Footsteps follow people, so there are none here until folk walks the bend.
  Perches, colliders           not applicable to a centre; the buildings and lamps bring their own.
  Thumbnails                   needs work: `make thumbs` on the MiniMac.
  Townspeople                  needs work: hex_play::folk::strips_of takes arms 2 or 3 edges apart only. This tile's
    strips are [0, 2] (inside) and [2, 0] (outside, 4 apart), so nobody walks it. Both strips also need the road's own
    arc, not the junction's corner: centre (6, 10.392), radii 14.592 and 15.292 outside, 6.192 and 5.492 inside, from
    6 m along each arm. measures.json `lanes` lists each lane as line, arc, line.
