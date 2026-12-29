# ship_drifter friction

1. **A moving piece cannot take a world-space tileable set.** `kit_material.wesl` samples those from the world position, so
   planks would slide as the ship moves. Fix: shared trim rows in the piece's own atlas (`_ship.py` `ROWS`), painted in numpy.
   Proposed skill text (project.md, Textures): "A piece that moves takes no `tileable` slot without `tileUvScale`: the set
   is sampled in world space and slides over it. Use trim rows in its own atlas (`_ship.py`)."
2. **`_boat.finish` and `_boat.hull` do not fit a decked ship.** The first asserts the prop budget and writes masks only; the
   second builds an open boat. Fix: `_ship.py` imports `_boat.Mesh` and its helpers and brings its own loft, packer and
   bake. `_boat.py` is unchanged, so the boats are not stale.
3. **The rudder and propeller cut the keel bar, and no picture showed it.** `sweep_errors` turns each part through its
   travel and found both. Proposed skill text (project.md, Rotors): "Sweep every moving part against the still body in the
   generator; a clash under water shows in no review picture."
4. **The approval names the reference as `ref-1.jpg` under gate `references`.** `kit_gate` wants gate `reference` and a repo
   path, so `provenance_complete_and_hashes_match` refuses it. Only the owner's record can settle it: see the report.
