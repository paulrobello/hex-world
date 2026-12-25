# Dwarf birch friction

1. **Dense leaf clusters on big cards read as a cabbage.** 25 leaves on a 0.27 m card gave good mips and
   the wrong plant. Eight larger leaves on a 0.16 m card, more cards and longer side twigs gave ref-3's open
   look at the same coverage (about 0.49 to 0.51 per tile, flat down the mips).
2. **Cards spaced evenly up each stem read as bottle brushes.** Side twigs that leave at 40 to 77 degrees
   and carry most of the leaves fixed it.
3. **An opaque inner mass in LOD0 shows.** It was tried against the flicker: from play height it reads as
   a dark cone inside the crown, so it was dropped. LOD1 and LOD2 keep theirs.
4. **A collider made with `convex_hull` from an object of the same name exported as `<id>_collider.001`.**
   Blender keeps the first datablock's name. Name the helper mesh something else.
5. **On the real clock, scripted frames are not consecutive.** A capture takes over a second, so the wind
   moves a long way between "consecutive" shots and the flicker number is mostly slow sway. `--clock fixed`
   steps 1/60 s a frame. Both runs are reported. Proposed skill text (pitfalls.md, Leaves): "Measure foliage
   flicker with `--clock fixed --water_clock fixed`; on the real clock each frame is over a second apart."
6. **A far core that samples a wide UV band reads deep mips.** The first LOD1 and LOD2 cores spread over the
   whole opaque leaf band, next to half-transparent tiles. They now sample a few texels of one flat green
   patch, as the desert shrub's do. At 420 m that made `birch_dwarf` slightly greener and changed
   `birch_dwarf_b` hardly at all: at that range the small one is only a pixel or two of colour.
7. **Fewer cards show the stems but flicker a little more.** 5 cards a stem instead of 7 moved the held 60 m
   figure from 0.089 to 0.095 (fixed clock) and the held 110 m figure from 0.119 to 0.135.
