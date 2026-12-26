# swamp_base friction log

Covers the whole swamp ground: both bases, the overlays, the pools and the `peat` set.

1. **There was no room for a second tileable set.** Peat and moss want a set each, but the kit pipeline
   already samples 16 textures, WebGPU's limit. Fix: the `peat` set packs the moss's clumps and tufts in its
   ORM's R and B, which a tileable set leaves unused, and the shader (`kit_common.wesl` `bog`) mixes the two
   grounds. Proposed `pitfalls.md` text, Materials: "A second ground in one slot can ride in the free ORM
   channels (R and B) of the first set: bind no new texture."
2. **Discs alone drew cartoon pools.** Two or three discs a pool read as circles from above. Fix: more and
   smaller discs a pool, with a wider blend between their beds, judged in the numpy preview. Proposed
   `gates.md` text: "Preview the ground in numpy, a dozen tiles turned as the runtime turns them, before the
   first bake: it settled the pool shapes, the patch sizes and the winter relief in minutes."
3. **The pool base passed the 4,000-triangle budget.** Rings along every shore cost about 900 triangles.
   Fix: a coarser lattice away from the shores.
4. **The bank's moss roll reached the level band.** It lifted the outer 3.4 m by 2.8 mm, enough for the
   overlay gate. The builder now asserts the band is level in every LOD.
5. **`rsync --delete` to the build host removed the kit it had just built.** Built outputs live in the same
   tree as the sources, so a one-way sync deletes them, and the next test run failed on missing files. Fix:
   pull the built pieces back before every sync. Proposed `dispatch.md` text: "Syncing sources to a build
   host with `--delete`? Pull `assets/kit` and `assets-source/kit` back first."
6. **A coarse LOD can let a slot past the overlay.** In LOD2 the base's `swamp_edge` slot reached past the
   overlay on one edge, because the coarse contour cut the corner the finer LODs followed. Fix: a finer
   contour step in LOD2 and a narrower band. Proposed `gates.md` text: "Run the overlay cover gate on every
   LOD: a coarse contour cuts corners and can show the rim in LOD2 alone."
7. **Triangle counts cost a build turn each.** Fix: count the lattice's triangles in Python before the
   build; the counter matches Blender exactly once it welds the same rings. Proposed `dispatch.md` text:
   "Count a ground base's triangles outside Blender first, for all three LODs, and submit only a count
   under budget."
8. **The shot script placed tiles that did not touch the world yet.** The game refuses those, and the
   stills then lacked nine tiles. Fix: `make_shots.py` orders the placements outward from the first tile.
   Proposed `gates.md` text: "Compare a shot run's `tiles` in the state file with the number the script
   places."
9. **A wait on a job's log finished on the previous run's log.** Fix: delete the log before submitting.
10. **Small water seen from above read as a hole.** Water mirrors 2% of the sky head-on, and the noon sky map
    is dimmer than sunlit ground, so a dark-bodied pool can only be darker than its bank. Fix: tea water
    mirrors far more of a soft sky from the maps already bound. Proposed `gates.md` text: "Judge small water at
    50 and 110 m beside sunlit ground, not close up: head-on it mirrors 2% of the sky and reads as a hole."
11. **The mirrored sky held the sun.** The environment map's bright texels broke into hard white flecks on
    the ripples. Fix: cap the sampled sky before adding it.
12. **A shared-shader edit moved every other surface.** Normalising the normal again, with a weight of 0 off
    the peat, changed thousands of pixels by 1 to 3 levels. Only a comparison against two runs of main showed
    it, because main also differs from itself. Fix: guard the new code with an `if`. Proposed `gates.md` text:
    "Compare a shared-shader change against two runs of main, and report main against main beside it."
13. **An even wet film read as dry dust.** Raising the reflectance of all the peat in rain laid one veil of
    blurred sky over it. Fix: smooth puddles in the hollows only, by a noise the ground already reads.
    Proposed `gates.md` text: "Judge wetness dry beside wet at full size: gloss is contrast, so an even film
    reads as dust."
14. **Props with several feet hang on mounds.** Bare roots and cattails touched the ground at the centre and
    hung at the edge. Tighter slope limits only thinned them out. Fix: seat such pieces a few centimetres
    deeper (`scatter::sunk`). Proposed `dispatch.md` text: "A piece with several feet needs 3 to 10 cm of
    stem or root below its origin, or a sink depth in its handback."
