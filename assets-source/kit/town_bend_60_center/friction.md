# town_bend_60_center: friction

- **Check the lanes before the paving at a sharp corner.** At a 60 degree corner a lane d from the arms' axes, turned on
  a radius R, passes d + R/2 from them. The contract's 1 m radius put people on the grass. `room.py` measured it before
  any modelling, and the coordinator chose a 0.35 m radius (docs/checkpoints/town-bend-60/options.png).
- **A search over many sections needs backtracking by section.** Drawing the ranks for six sections at once and
  rejecting the whole draw found nothing in 400,000 tries. Drawing each section until it fits found one at once.
- **`Tris.refine` can make slivers.** It splits the longest edge whatever comes of it, and the 22 mm joint bands broke
  under it. `_town_bend_sharp.refine` passes over a split that leaves a triangle under 20 mm high.
- **A point STRIP from a corner breaks `_town_junction.seam_band`.** Offset lines from sides 22 mm long cross. The band
  here is offset from the outline without such points and carries them on its outer side only.
- **A straight run and a wedge must take their shared point from one formula.** r sin(a) and r tan(a) at 2 degrees are
  5 mm apart in depth and 0.2 mm along the line, enough for a sliver.
- **A tile with `Explicit` edge pieces got no pair overlay.** `hex_core::pair_edge_pieces` returned nothing for it, so
  the pavements would have ended at every seam in the game while every Blender still showed them joined. Test a new tile
  through the engine's own lookup (the walker test found it), not only in a render that places the overlay by hand.
- **The kit gate's `turned(tris, k)` steps against the edges' order.** Edge k is `turned(.., 6 - k)`. A piece with a third
  of a turn's symmetry hides the mistake.
