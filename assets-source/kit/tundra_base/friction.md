# tundra_base friction log

Covers the whole tundra ground: the base, its overlays, the old snow and the `moss` set.

1. **Colour patches baked per tile showed the hexagons.** The first build carried the moss's large patches in
   COLOR_0. They had to die out before the level border band, so a group showed blank strips along every seam.
   Fix: the kit shader draws them in world space (`mottle` in `kit_common.wesl`, manifest `"mottle": true` on
   the set), so they run on across tiles and overlays. Proposed `pitfalls.md` text, Bases: "Patches larger
   than a texture tile belong in world space in the shader, not in COLOR_0: vertex colours must meet at every
   turn of the neighbour, so they fade out at the border and draw the hexagon."
2. **The level band drew the hexagons in winter.** Under full snow only relief shows, and the band beside
   each seam has none. Fix: `swell` tilts the shading normal by a low world-space wave on the same sets.
   Proposed `pitfalls.md` text, Bases: "Check a new base from directly above in winter with the contrast
   raised: snow hides colour, so any strip without relief shows."
3. **The set streaked on the hummocks.** `tile_frame` turns a set's UV with the slope, which stretched the
   moss into swirls on curved ground. Fix: `"planar": true`, as the desert's sand. The desert log proposed
   this for sets with a direction; the moss has none and needed it too. Proposed wording: "A tileable set on
   curved ground needs `planar: true`, whether or not it has a direction."
4. **Modelled snow outlines looked cut out.** Five meshes with painted edges read as paper shapes. Fix: a
   round sheet of the moss set, on which the shader draws snow up to a line broken by world-space noise
   (`old_snow`), so two pieces give a different outline at every place. Lost: one bake.
5. **The overlay gate tested one edge of six.** The tundra's relief differs under each edge. The base came
   up through the overlay at LOD1 and LOD2. Fix: `level_ring` in both, seven columns in the overlay's LOD2 (a
   coarse triangle at the corner ran from the level part to the dived end), and `overlay_covers_the_base_rim`
   now turns the base through all six. That also found the desert's LOD1 up to 0.7 mm over its overlay at
   3.45 m on edge 1, sand on sand; its check stopped at 3.4 m until the
   desert LOD1 took the same ring (`desert_base/friction.md`, entry 6).
6. **Shader colours were tuned without the GPU.** A numpy copy of the shader's hash noise over the real
   albedo gave the same patches in about a second, while the capture host was busy. Proposed `gates.md`
   text: "Tune a world-space noise in numpy first: the hash is integer maths and copies exactly."
7. **Quotes were lost through `ssh` and `par-mux send-keys`.** A command with nested quotes arrived mangled
   and sat unrun at the prompt. Fix: put the job in a script on the host and send its plain path, then read
   the queue to see that it arrived.
