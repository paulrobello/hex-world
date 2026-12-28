# town_crossing_center: friction

- **Wear cannot live in the masks.** `kit_material.wesl` multiplies only the ambient light by masks A, so chips drawn there
  fade in the sun, while `lib/still.py` multiplies the base colour by it and shows them. An alpha cutoff makes the slot
  foliage. What works is `unique` with the street's `color` on the same slot name: white texels are the plain paint.
- **A strip walk over two lines of points draws wrong upright faces where the top line dips.** Taking the next point by x or
  by the shorter diagonal put kerb faces above the dipped kerb in LOD1 and LOD2, though every vertex was right. A check on
  vertices, or straight down, cannot see it. `check_tops` samples every edge now, and so does the gate test.
- **A recess in a sloping plane has to follow the slope.** The kerb joints' floors lay 9 mm into the road at the edge's
  height, which tilted the asphalt beside them by up to 0.6 mm. `kit_gate`'s test of the road's section found it.
- **A strip walk joins a groove's floor to points metres away** unless the line beside it has points at the groove too.
  The long slivers had no area on the planar map and failed the export with non-unit tangents.
- **Upright faces on a planar map need some v of their own** when the material has a normal map, for the same reason.
- **The masks and the albedo share UV0.** The road's AO bake is 0 wherever no road lies, and the paving's walls darken
  their rows, so the bars and dashes had to be placed on free rows. `check_masks` reads the map under every paint face.
- **Asphalt texels under the paint do not line up with the world-space asphalt round it.** The set's broad pale patches
  gave the bars a visible outline. `write_albedo` levels them and keeps the grain. A thin dark outline remains within a
  metre, where the bar's 5 mm of height shows.
- **`exec` of a renderer that itself `exec`s another:** replace `__file__` once only, or the inner file loses its own path.
  It also takes over names such as `HERE`: this renderer read the bend's manifest entry, and `--stage` hid it. Render once
  from `assets/kit` before handing back.
- **par-mux send-keys wants the pane id** (`%N` from `list-panes -t '$N'`), not the session's name or id.

Proposed for the skill, `pitfalls.md`: the first two entries.
