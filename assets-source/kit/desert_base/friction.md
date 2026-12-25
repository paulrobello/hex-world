# desert_base friction log

The overlay's and the clay's entries are in their own folders.

1. **LOD2 rose through the overlay.** LOD2 had no points where the level border ends, so its triangles
   climbed from the last contour (2.9 m in) straight to the dunes and stood up to 18 mm over the
   overlay between desert tiles. The flat-colour preview showed it as small green and sand notches at
   corners, which I first took for the contour's own shape. Fix: a ring of points at the level border's
   end (`level_ring`). Found by the new gate `desert_edge_covers_the_base_rim`. Lost: one bake. Proposed
   `pitfalls.md` text, LODs: "A base an overlay lies on needs a vertex ring where its level band ends, in
   every LOD. A coarse LOD otherwise ramps from its last contour and comes up through the overlay."
2. **One tint field, three writers.** The base, the overlay and the runtime grass must agree on where the
   rim ends. The contours live in `_desert_ground.py` and again in `grass::SandRim`, held together by
   `sand_rim_matches_the_kit`. Change both files together.
3. **The dunes took three layouts.** Small ones looked like molehills from the play camera, and three
   medium ones made a ring of lumps that showed the hexagon grid across a group. Two long ones, nearly
   side by side, read as drifts. A numpy hillshade of a whole group under the runtime turns compared the
   layouts in seconds, with no bake. Lost: one bake round, 40 min. Proposed `pitfalls.md` text, Bases:
   "Judge a base's relief as a group, turned as the runtime turns it, before the first bake."
4. **Ripples bent into rings on the dunes.** `tile_frame` turns its UV with the surface normal about the
   world origin, so on curved ground a set with a direction bends more the farther it is from the origin.
   Fix: a tileable set can be `planar` in the manifest (UV = world x and z on any slope). Proposed
   `pitfalls.md` text, Materials: "A tileable set with a direction (ripples, furrows) needs `planar: true`
   on curved ground, or it bends into rings that change with the tile's place in the world."
5. **A stopped encoder left a folder that got committed.** Killing `kit-compress` mid-encode leaves
   `assets/kit/p1/materials/<set>.tmp-<pid>/`, which is not ignored, and `git add -A` took it. No gate
   noticed; `scripts/size/initial-download.mjs` lists it under "not counted". Proposed `pitfalls.md` text,
   Tools: "After stopping `kit-compress`, delete `*.tmp-<pid>` under `assets/kit/p1` before you commit."
6. **LOD1 rose through the overlay too.** Entry 1 put the ring in LOD2 only, and the gate then tested edge 0
   alone. Over edge 1, LOD1 stood 5.5 mm over the overlay at 3.5 m from the border and 15 mm at 3.6 m, where
   the overlay starts its dive; the gate, which samples every 0.1 m, saw 0.7 mm at 3.45 m. Fix: seven ring
   points a side in LOD1, and no lattice point within 0.42 of a spacing of the ring. LOD1 went from 1,310 to
   1,356 triangles; LOD0, LOD2 and the masks bake are unchanged. Measure a clearance on a dense grid, not only
   at the gate's samples. Folded into `pitfalls.md`, Biome bases.
