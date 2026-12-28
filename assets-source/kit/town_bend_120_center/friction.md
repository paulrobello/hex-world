# town_bend_120_center: friction

- **The road's joints with its edge pieces are lines nobody may touch.** `joint_section_errors` fails any vertex within
  1 mm of the line 6 m along an arm, and that is just where the arc meets the arm. A rank of flags lies across each
  joint, joints and cuts keep 7 cm off it, and `Tris.refine` moves a split that would land on it.
- **A straight threshold against a curved pavement leaves no depth in the middle.** The outer buildings stand 0.35 m
  further back than the contract's least distance, so the forecourt's stones keep their size (smallest 0.047 m2).
- **Winding on the set is not winding on the ground.** `_town_street.Tris.area` signs a triangle by its UVs. A run whose
  kerb is hollow on the ground is straight on the set, so LOD2 laid a triangle across the road. `_town_bend_wide.Tris`
  takes the smaller of the two areas.
- **`_town_junction.seam_band` moves every point in the middle of a straight side**, also on the side without a band. The
  junction's front has none, so it never showed; a front divided into stones opened a 22 mm gap. Found by `check_closed`
  (every edge has two faces), which is worth having in `_town_street.py`.
- **Box projection stretches brick on a wall turned 25 or 35 degrees.** The stills showed stripes that the engine does
  not draw. `render.py` `on_walls` lays world-space sets along the wall as `kit_common.wesl` `tile_frame` does. Proposed
  for `scripts/blender/lib/still.py`, which has the same fault for any turned building.
- **`kit_gate`'s `turned(tris, k)` turns against the edges' order.** To put an edge-0 piece on edge k it needs `6 - k`,
  and `k` brings arm k onto edge 0. A piece that is the same turned a third round hides the mix-up; a bend does not.
