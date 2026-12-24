# Sandstone family friction

1. **A stack of beds on even outlines reads as stacked plates.** The first stone had six beds, each a
   smooth ellipse with one flat face. What fixed it: beds of unequal height sharing one set of joint
   planes, tops that dip and roll, a lip whose wear varies along the edge, partings that die out part way
   round, and weighted normals with a 62 degree sharp angle. About 10 minutes, four drafts.
2. **V by ring stretches the grain on a worn shoulder.** Mapping every column's rings to fixed V values
   smeared the texture into vertical fur wherever the lip was worn deep. V is now each column's own
   share of its profile length. Proposed skill text (pitfalls.md, UVs): "Map a lofted wall's V by each
   column's own arc length, not one value a ring, when the profile varies along the loft."
3. **A 1024 px normal map with 1.4 px grain breaks the piece budget.** The maps came to 2.20 MB of
   1.50 MB BC7. A 512 px normal and 2.6 px grain gave 1.20 MB with no visible loss at 3 m. One queue
   turn lost.
4. **Rounded lips read as river-worn slabs, not sandstone.** A 62 degree sharp angle smoothed the lip into
   the face, and the parting kept a thin sliver where it died out, which drew as a dotted line in engine.
   Now the sharp angle is 38 degrees, the lip is mostly narrow with a few deep chips, and the parting's
   height closes with its depth. Caught only by zooming a crop of the engine shot against the reference.
