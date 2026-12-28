Town crossing handback (town_crossing_center). Nothing here is applied on the branch.

From the repo root: python3 docs/checkpoints/town-crossing/handback/apply.py
It edits:
  assets/kit/manifest.json                 manifest-piece.json, before town_town_edge
  crates/hex-play/tests/kit_gate.rs        town_crossing_follows_its_dip_and_ends_as_the_street
The tile (town_crossing: town_street with this centre and two town_beacon) is the orchestrator's. No tile names the piece
yet, and the gate then takes its lanes as edges 0 and 3, which is right.

data/pieces.ron: no entry. every_kit_piece_has_a_pieces_entry fails an entry for a centre; town_street_center has none.

THE PAINT SLOT. road_paint here is {"unique": true, "color": the street's, "roughness": 0.6, "masks": true}, with an albedo
map of the piece's own (1024 px, 320 px/m on the bars). The name stays, so data/pieces.ron car_ground and every other rule
that goes by the name hold. White texels are the street's paint, chips and cracks the asphalt set's texels. It fills
StandardMaterial's base colour slot, so no pipeline samples one texture more than a tileable slot does already.
The albedo costs 377,091 B in BC7, 376,820 B in ASTC and 679,942 B as the PNG fallback. The whole piece is 385,763 B of BC7
and 385,385 B of ASTC, of the 1,500,000 B a piece may take, and an 82,144 B GLB.

DIFFERENCES FROM THE STREET beyond the contract's list
  Paving between x = -4.659 and 4.759 holds other ranks than the street's, stretched up to 14 % along the road and 16 %
    across, so that joints fall on the dip's folds. The street's own joints miss them by 2 to 32 cm, which would cut slivers
    off the flags. Outside that stretch every rank is the street's.
  Two more sockets: anchor-prop-4 and anchor-prop-5, kind `beacon`, at the contract's beacon places. Nothing reads them yet.
  The kerb has stone joints within |x| <= 2.4 in LOD0; the street's kerb is plain, and so is this one beyond.

HEIGHT OF THE LANES x = -0.75 and x = 0.75, t = |z| in metres, y in the tile's frame, the same in every LOD
(lane-heights.json has it every 0.1 m; measure.py reads it off the GLB and holds it to this):
  t 0.00 to 1.50    0.110 - t / 150
  t 1.50 to 3.00    0.100 - (t - 1.5) / 75
  plus 0.005 on a bar: t in 0.25-0.75, 1.25-1.75, 2.25-2.75
  t 3.00 to 3.25    0.100, the kerb: a step up of 0.020 from the asphalt (0.080) at t = 3.00
  t 3.25 to 3.90    0.100 + (t - 3.25) / 6.5
  t 3.90 and out    0.200
It holds for |x| <= 1.9, the bars' 0.005 for |x| <= 1.5. Out to |x| = 2.4 the kerb rises to 0.20: y = min(0.20, 0.10 + 0.2 (|x| - 1.9) + (t - 3.25) / 6.5).

Runtime (dispatch.md, item 11)
  Car height and path          handled: the asphalt is _road.py's section. The bars' highest point is 0.1133 (t = 0.25), under
    the dashes' 0.115 and within RIDE_FLAT of ROAD_SURFACE_Y 0.11, so ride_max stays flat and no car lifts.
  Walker ground                handled: road_asphalt, road_paint, road_kerb and town_paving are ground (none is in not_ground).
    Measured steps: 0.020 at the dropped kerb, 0.120 at the full kerb, 0.005 at a bar, against MAX_STEP 0.4. The walk
    tests pass with the piece under the town street, but none of them walks over the bars yet: worth one with the tile.
  Collider                     a box as the street's; a centre does not block the walker.
  Grass and scatter            handled: the outline is the street's. The boids, scatter, walk, kit_scene, grass and folk tests of
    hex-play and hex-render pass with the piece under the town street (scratch_tile.py).
  Townspeople                  needs work: hex_play::folk holds everyone at one pavement height. Lanes over the road need the
    table above.
  Draws                        road_paint no longer has the plain colour slots' material, so it is not merged with road_kerb
    (play::coalesce): one draw more a view than town_street_center.
  Perches, sound               not applicable to a centre.
  Thumbnails                   needs work: with the tile, `make thumbs` on the MiniMac.

scratch_tile.py and make_shots.py (one folder up) are for scratch checkouts: they put the piece under the town street for the
engine's pictures.
