# town_street_center, town_town_edge, town_lamp, paving set: friction

- **A band-limited noise reads as camouflage on stone.** One frequency band gives blotches of one size. Noise over
  several octaves with a falling amplitude reads as stone (`mat_paving.py` `pnoise`). 5 minutes. Proposed for
  `pitfalls.md`, "Tileable sets".
- **Splitting the longest edge fails on a thin strip.** The 0.15 m edging under a 20 m edge gave slivers with zero
  tangents. Give a strip its own columns first; `Tris.refine` only tops up the count. 5 minutes.
- **`world.color` does not light a Blender 5.2 render.** It is the viewport's colour; a new world renders with its
  Background node's grey. `lib/still.py` sets only `world.color`, so its sky colour has no effect either. Not changed here
  (a shared file): the fix is to set the Background node's colour.
- **`lib/still.py` draws a `tileUvScale` slot in world space.** The paving would show wrongly, so
  `docs/checkpoints/town_street/render.py` binds UV0 itself. A `tileUvScale` branch in `still.bind` would serve bark too.
- **`par-mux --cmd` takes the whole command as one string**: `par-mux --cmd "new-session -d -s x -- bash y.sh"`. 3 minutes.
- **A coverage test on the overlay's surface misses its border section.** Rays found the paving whole while LOD0 had extra
  vertices on the border, which `check_edge_profile` then refused. `_town_street.check_mesh` now checks the section and
  the thinnest triangle in the generator. 12 minutes. Proposed for `pitfalls.md`: after any refinement of an edge piece,
  assert its border points per LOD.
