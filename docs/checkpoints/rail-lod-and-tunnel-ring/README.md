# Rail track at a distance, and the dark ring in the road tunnel

Status: owner approved 2026-12-23 (RGQ1, RLQ1 and RLQ2, all O1, "o1 to all"), merged. Two fixes the owner asked for the same day (TJQ3 O1 and TJQ4 O1 of `../tunnel-arch-joints/`):

- **Rail track:** it no longer turns from brown to grey 150 m from the camera, where the game changes to LOD1.
- **Road tunnel:** the dark ring where the portal meets the bore is gone while the tunnel is complete.

Every pair in `before/` and `after/` has the same name, camera and fixed clocks. `make_shots.py` writes the scripts and says
how to run them, `measure.py` prints the track's colours and `make_sheets.py` builds the sheets.

## Look at these first

| Still | Shows |
|---|---|
| `rail-150m.jpg` | LOD0 beside LOD1 at 150 m, before and after, from a low and a high camera |
| `rail-150m-pieces.jpg` | The same for every other rail piece and the rail tunnel, low camera |
| `rail-400m.jpg` | LOD1 beside LOD2 at 400 m; the last row is the weakest result (RLF3) |
| `rail-play.jpg` | The line at the play lens from 60 to 410 m, and the rail tunnel up close |
| `ring-outside.jpg`, `ring-inside.jpg` | Both mouths of a complete road tunnel |
| `ring-long.jpg` | A longer road tunnel, under two cells of cover |
| `ring-lods.jpg` | LOD1 and LOD2 from close up, and the portal and bore at different LODs |
| `portal-unchanged.jpg` | A road portal alone, in an unfinished tunnel, and after its tunnel was opened again |

## Rail track

- **RLF1, the cause is geometry.** A sleeper stands 0.08 m over the ballast and the gap to the next is 0.44 m, so below about
  10 degrees the sleepers' sides hide all the ballast. LOD1 had only their tops, which let the ballast show. From a low
  camera the track changed by up to 60 of 255, from a high one by at most 7. A fault in the material or masks would show from
  above as well.
- **RL1, the fix.** LOD1 draws each sleeper's top and both long sides. LOD2 had no sleepers. It now has one for every four, as
  wide and tall as it takes to hide the same share of ballast. Where a budget has no room, a sleeper is two slopes meeting in a
  ridge: all of LOD2 on the 120 degree bend, 1 of 32 in LOD1 on the crossing and 13 of 40 on viaduct 3. LOD0 is unchanged.
- **RLF2, 150 m.** Largest change of any colour channel between the two LODs, of 255:

  | Piece | Low, before | Low, after | High, before | High, after |
  |---|---|---|---|---|
  | Straight | 60 | 0 | 7 | 0 |
  | Straight, diagonally | 39 | 1 | 5 | 0 |
  | Straight, from the side | 3 | 2 | 1 | 0 |
  | 60 degree bend | 22 | 1 | 3 | 0 |
  | 120 degree bend | 44 | 1 | 6 | 0 |
  | Junction | 56 | 0 | 7 | 0 |
  | Crossing | 51 | 0 | 7 | 0 |
  | River bridge | 60 | 0 | 7 | 0 |
  | Station | 59 | 0 | 7 | 0 |
  | Viaducts 1 and 2 | 60 | 0 | 7 | 0 |
  | Viaduct 3 | 59 | 7 | 7 | 1 |
  | Rail tunnel, track inside the bore | 21 | 0 | not taken | not taken |

- **RLF3, 400 m.** From a high camera the change fell from 15 to 20 down to 0 to 2. From a low camera looking along
  straight track it fell from 11 to 25 down to 0 to 9. Four low views did not improve:

  | Low camera, 400 m | Before | After |
  |---|---|---|
  | Straight, diagonally | 19 | 22 |
  | 120 degree bend | 14 | 24 |
  | 60 degree bend | 8 | 8 |
  | Straight, from the side | 8 | 9 |

  In the first two LOD2 is lighter than LOD1, though still darker than the old LOD2.
  Zoomed in from a high camera, LOD2's wide sleepers are plainly blocks and not real sleepers (`rail-400m.jpg`). At the play lens
  they cannot be told apart (`rail-play.jpg`).
- **RLF4, triangles,** LOD0 / LOD1 / LOD2. No budget was raised:

  | Piece | Before | After |
  |---|---|---|
  | `rail_straight_center` | 704 / 156 / 38 | 704 / 316 / 98 |
  | `rail_bend_60_center` | 1,456 / 504 / 152 | 1,456 / 600 / 188 |
  | `rail_bend_120_center` | 1,272 / 528 / 152 | 1,272 / 634 / 188 |
  | `rail_junction_center` | 2,720 / 1,104 / 235 | 2,720 / 1,320 / 319 |
  | `rail_road_crossing_center` | 1,640 / 732 / 186 | 1,640 / 820 / 234 |
  | `river_rail_bridge_center` | 842 / 262 / 64 | 842 / 384 / 124 |
  | `rail_tunnel_bore` | 1,454 / 462 / 110 | 1,454 / 622 / 170 |
  | `rail_viaduct_l1` | 3,214 / 1,284 / 360 | 3,214 / 1,444 / 420 |
  | `rail_viaduct_l2` | 3,460 / 1,462 / 420 | 3,460 / 1,622 / 480 |
  | `rail_viaduct_l3` | 3,838 / 1,822 / 458 | 3,838 / 1,918 / 518 |

  To make room, LOD1 of the bridge, the crossing, viaduct 3 and the 120 degree bend loses one cut along its rails and ballast.
- **RLF5, five thumbnails changed** (`rail_bend_120` r0, r2, r4 and r5, `rail_road_crossing` r1), by at most 19 of 255 and with
  15 pixels or fewer over 8 in each. The cause is the masks texture, which today's compressor settings encode a little
  differently from the same PNG. The new masks alone give the same five files, and the new models alone change none.
- **RLF6, a trap in the captures.** Temporal anti-aliasing keeps up to 74% of the old picture 20 frames after a change of LOD.
  The first stills showed a mix of two LODs. The rail stills and the stills of a forced LOD here wait 300 frames, those of the longer road tunnel 100.
  With LOD0 forced, a few hundred pixels at sleeper edges still differ between before and after. LOD0's triangles are the same, and
  the cause was not found.

## Road tunnel

- **RGF1, the cause.** The portal's barrel fades to dark and a flat dark lining follows it, so that a lone portal looks deep.
  Both stayed in place when the tunnel was complete. The rail portal already hides its own then.
- **RG1, the fix.** Both are now on slots the game hides while the tunnel is complete, and the bore's stone runs on through the
  portal to the back of the arch. It is drawn only at an end that meets a portal.
- **RGF2, nothing shows through.** The generator's ray check now includes that stone. No ray gets through at any LOD, for a lone
  and a complete tunnel, and nothing stands in the opening. A 0.2 m lip closes the step where the portal is still at LOD0 and the
  bore already at LOD1.
- **RGF3, other portals look the same.** Every triangle and texture coordinate of the portal is as before. In 15 stills of a lone
  portal, at every LOD, no pixel changes by more than 3 of 255, and in 12 of unfinished and reopened tunnels by more than 2.
- **RGF4, triangles.** The portal keeps 1,478 / 668 / 206. The bore goes from 984 / 230 / 114 to 1,256 / 362 / 150, inside its budget.
- **RGF5, the bore's stale provenance hid nothing.** Rebuilt from the old source, its maps are identical to the byte and its triangles
  the same. In this change its texture atlas is packed anew for the two added surfaces.
- **RGF6, longer tunnels.** With two cells of cover, each bore piece runs into its portal and the two meet cleanly in the middle, at
  every LOD. A unit test checks the direction for all six ways a tunnel can run.

`harbor`, `rail_buffer_stop`, `rail_station_platform` and `rail_station_shelter` were rebuilt only because they import the changed
scripts. Their triangles are identical. The harbor draws no track.

Stills cannot show flicker in motion.

## Questions for the owner (all answered O1, 2026-12-23)

- **RLQ1.** Does the track look right at both changes of LOD? Recommended: accept, from `rail-150m.jpg` and `rail-play.jpg`.
- **RLQ2.** Is the remaining change at 400 m acceptable (RLF3)? From a low camera two views still change colour, and from
  a high one the wide sleepers show as blocks. Both need a zoomed lens. Recommended: yes. More would need a larger LOD2 budget.
- **RGQ1.** Is the road tunnel's mouth right without the ring? Recommended: accept, from `ring-outside.jpg` and `ring-inside.jpg`.
