# Frost family friction (boulder_frost_large, boulder_frost_small, scree_frost, moss_cushion)

1. **The first boulder read as a cone.** Walls leaning in 10 to 17 degrees on every side taper a 2.2 m
   stone to a point. Walls at 6 to 10 degrees and one old top surface shared by the blocks a crack parts
   gave ref-3's block. Proposed skill text (pitfalls.md, new "Rocks"): "Keep a split boulder's walls within
   about 10 degrees of upright and let the blocks on both sides of a crack share one top plane, or it reads
   as separate cones."
2. **Daylight showed through the cracks.** Two convex blocks leave a clear slot between them. A dark block
   set back inside the crack (`fill`) closes it in LOD0 and LOD1. The first one was too short: the engine
   shot from the front still showed a square of ground through the top of the small boulder's crack.
3. **Flat slabs side by side read as cracked paving, not a heap.** Raising the middle course by a slab's
   thickness and varying the lean from 6 to 28 degrees fixed it.
4. **Lichen drawn as cosine lobes read as stars.** Lobe depth of a fifth of the radius is too much. A
   twentieth, more lobes and low noise on the rim read as a rosette.
5. **The moss was too yellow over green ground in engine** (measured (119, 114, 50) against ref-3's
   (91, 83, 32)). The palette was darkened by about a tenth.
6. **A near-zero edge folded an inset.** Two planes that almost share a corner left a 3 mm edge, and the
   chamfer could not fit on it. `_frost.Skin.add` now names the shortest edges when it gives up.
7. **A software preview saved queue turns.** The host load on macdaddy (over 200) and the shared turn on
   MiniMac made each engine look cost 5 to 20 minutes. A 90-line numpy rasteriser over the staged GLB and
   its atlas gave a lit, shadowed preview in 1 to 3 seconds and caught the first four entries' fixes before
   the queue. Proposed skill text (stages.md, after Build): "Preview a numpy-atlas piece on the CPU before
   queueing engine shots." The script was scratch and is not committed; say if it should move to
   `scripts/blender/`.
8. **A per-face median hid a halved texel density.** The large boulder passed the 256 px/m floor at 320
   while its area-weighted density above ground was 200: the buried 0.75 m of each wall set one scale for
   the whole face. Walls are now cut 0.12 m below ground and the deeper part is squeezed, so the visible
   rock is at 262. Proposed skill text (gates.md, Texel density): "The median is per face, so many small
   chamfers can hide a large blurred wall: also read the area-weighted density above ground."
9. **Points on a hull's edges leave slivers with zero tangents.** Cutting the walls put vertices on
   straight edges, and the convex hull kept them. The collider now leaves those points out.
