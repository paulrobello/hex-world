# Tunnel portals: closed arch joints

Status: owner approved 2026-12-23 (TJQ1 to TJQ5, all O1), merged. The joints between the arch stones of the road and rail tunnel portals let sky and
grass show through. They are now closed at every LOD. Up close in sun they read as dark recessed lines. In shade they are
faint (TJF5), and at a distance the texture alone draws them (TJ3).

Every pair in `before/` and `after/` has the same name, camera and fixed clocks. `make_shots.py` writes the scripts and
says how to run them. Both sets use a build from before car driving merged, so the engine lamp in the `ride-*` stills is
the old one. `after/rail-lone-*` and `after/rail-incomplete-*` came later, from the merged build, and have no before.
The `road-bore-*`, `road-overview*` and `road-settled-*` stills are kept only as after. Portal A of each tunnel has its face in shade (`shade`), portal B in sun (`sun`).

## Look at these first

| Still | Shows |
|---|---|
| `joints-close.jpg` | Before and after, zoomed on the joints from outside: both portals, sun and shade |
| `joints-inside.jpg` | The same from under the arch, from the engine seat and looking out of the road tunnel |
| `lod-handover.jpg` | LOD0 beside LOD1 at 150 m, where the game changes between them, at photo mode's longest lens |
| `lod-lower.jpg` | LOD1 and LOD2 from close up, nearer than the game ever draws them |
| `after/road-sun-front.jpg`, `after/rail-sun-front.jpg` | Each arch whole, in sun |
| `after/road-settled-shade-front.jpg`, `after/road-settled-bore-to-sun.jpg` | A road tunnel completed after its cover had settled |

## Choices

- **TJ1, a closed V groove at LOD0.** Each stone's ends slope inward and meet at the wall face, 15 mm wide at the front.
  A backing strip behind an open gap would also have closed it, but it adds a second surface close behind the first,
  which can flicker. Stones that overlap would have moved the approved stone edges.
- **TJ2, the groove uses the darkest stone already in the texture,** the deep end of the barrel. No map was baked again.
- **TJ3, at LOD1 and LOD2 the stones touch.** The groove is about a tenth of a pixel wide at 150 m with the play lens. The
  joints still show there, drawn by the mossy stone edges in the texture (`lod-lower.jpg`).
- **TJ4, the wall runs on behind the ring to the opening,** so a gap in the ring can no longer show the sky.
- **TJ5, the generator checks it.** `check_closed` in `_tunnel_portal.py` casts rays at the arch from outside, from the
  passage and from both train seats' heights, at every LOD, for a lone and a complete tunnel. One ray through fails the build,
  and so does any stone inside the opening.

## Findings

- **TJF1, the bright lines were mostly real gaps,** at every LOD and on both portals. The lines on the rail portal's jambs were
  also partly light on a 4 cm ledge. Rays that got through, of those cast:

  | Portal | LOD0 | LOD1 | LOD2 | Now, every LOD |
  |---|---|---|---|---|
  | Road | 23,819 of 194,417 | 22,212 of 176,295 | 94,322 of 170,400 | 0 |
  | Rail | 40,911 of 834,923 | 38,939 of 815,061 | 552,290 of 805,288 | 0 |

- **TJF2, larger holes nobody had reported.** The road portal had open wedges between ring and wall, and LOD2 of both portals
  had nothing between the ring's front and the lining, half a metre behind (`lod-lower.jpg`). Both are closed.
- **TJF3, triangles** stay inside the budgets:

  | Portal | LOD0 | LOD1 | LOD2 |
  |---|---|---|---|
  | Road | 1,474 to 1,478 | 668 to 668 | 185 to 206 |
  | Rail | 1,739 to 1,765 | 822 to 811 | 253 to 252 |

- **TJF4, the change of LOD at 150 m.** At the longest lens the ring's joints get fainter as LOD1 takes over. On the ring about
  as many pixels change as before (by more than 25 of 255: road 106 before and 99 after, rail 39 and 25). The largest single
  change went from 69 to 76 on the road portal and from 55 to 48 on the rail portal. The road portal's dark wedges no longer
  appear with it. At the play lens one pixel around the road portal changes that much, down from 15.
- **TJF5, the joints in shade** read as thin faint lines rather than dark ones, because the moss on the stone edges is lighter
  than unlit stone. The wall's own joints look the same there.
- **TJF6, a thin glint under the keystone** (`joints-inside.jpg`, second row) is light on stone, not a gap: rays through those
  pixels all hit stone. It was there before and has not changed. So is the pale line in the coping joint at the top of
  `after/road-shade-close.jpg`, apart from three pixels on the skyline itself.
- **TJF7, the road tunnel is right in the game.** Placed at once, and completed after its cover had settled: open from end to end and
  lit, with no back wall, soil wall, turf or flowers in the bore, seen from inside, at both mouths and from outside. An
  unfinished road tunnel (`after/road-incomplete-front.jpg`) and a rail portal on its own or in an unfinished tunnel
  (`after/rail-lone-front.jpg`, `after/rail-incomplete-front.jpg`) are closed at the back. Nothing needed changing in the code.
- **TJF8, portal against bore.** No faces overlap at the road tunnel's joint. The rail tunnel's has a sliver of about
  1 square centimetre in all, the same before this change, and no still shows speckle there. Stills cannot show flicker in motion.
- **TJF9, not from this change:** the rail track turns from brown to grey at the same 150 m
  (`lod-handover.jpg`, last two rows). It is the largest visible change of LOD in that view.

## Questions for the owner

- **TJQ1.** Do the closed joints look right? Recommended: accept them, from `joints-close.jpg` and `joints-inside.jpg`.
- **TJQ2.** Should LOD1 keep a real groove, so that the joints do not get fainter at 150 m? Recommended: no. It only shows at photo
  mode's longest lens. Each portal has 71 spare triangles at LOD1 if you want it.
- **TJQ3.** The road tunnel still has the dark ring about a metre long where portal meets bore (`after/road-sun-oblique.jpg`),
  asked as RT-Q2 on 2026-11-14. Recommended: hide it while the tunnel is complete, as recommended then. It is a separate change.
- **TJQ4.** Should the rail track's change of colour at 150 m (TJF9) be fixed? Recommended: yes, as its own piece of work.
