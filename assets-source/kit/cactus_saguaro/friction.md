# Cactus family friction

1. **An alpha-tested card's back looks black in an EEVEE still.** The engine shades a card's back with the
   front normal (`kit_material.wesl`); Blender flips it. The first stills showed dark spines and a
   nearly black shrub that were fine in engine. Fix: `docs/checkpoints/desert-props/still.py` multiplies
   the normal by -1 on back faces. About 5 minutes. Proposed skill text (pitfalls.md, Look-dev): "In an
   EEVEE still, flip an alpha-tested slot's normal back on back faces (Geometry > Backfacing), or every
   card turned away from the camera reads black; the engine does not flip it."
2. **Spines that must vanish by LOD1 meet `every_lod0_slot_is_drawn_in_lod1`.** A slot cannot leave at
   LOD1. The fins keep every fourth rib there and leave at LOD2 with a `lod2Drops` reason; their
   coverage is 0.14, so the mips drop them well before 150 m. No gate change.
3. **An arm folded over at its tip** (first `cactus_saguaro_b` draft): the elbow ended above the arm's
   own top. `arm_path` now asserts 0.1 m of straight run above the elbow. 2 minutes.
4. **The first greens were too blue.** Measured against ref-3, the lit skin was hue 88 against 72. The
   palette moved to hue 73 in the EEVEE still.
