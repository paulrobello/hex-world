# town_junction_center: friction

- **A road that turns with the tile reaches further down the masks map.** The straight street's paving rows run up to
  v = 0.30, under its road at v = 0.36. The junction's slanted arms bring the kerb down to v = 0.27, so its paving rows
  stop at 0.255 (`_town_junction.write_masks`). Check a piece's planar UV0 range before sharing a masks row.
- **A curve that leaves a straight line at a tangent gives slivers.** Ears between the fan and the flags' line were under
  1 cm high. Triangulate a convex area round a middle point, and keep joints 12 mm from the kerb's own points.
- **A set's joints are missing along every cut.** Flags cut by an angled course met with no joint and read as one stone. A
  22 mm band that carries the set's own joint along the cut fixes it (`STRIP`, `seam_band`).
- **Search where a cut course lies.** Trying 800 shifts of the forecourt's course and keeping the one with the largest
  smallest stone removed the thin shards (smallest cut stone 0.089 m2).
