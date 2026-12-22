# crater friction log

The landform family's entries (helper staleness, the LOD floor, the rim band, the review renderer)
are in `assets-source/kit/hill_meadow/friction.md`.

1. **`_massif` assumes ground that only rises.** `interior_points` and `vertex_normals` treat
   `rise <= 0.05` as the flat ring (flat spacing, no LOD2 interior, meadow shading normals), and
   `height` applies meadow hollows wherever `rise < 0.6`, so a bowl would have been meshed and
   shaded as flat meadow with hollows on its floor. Fix, without editing the approved helpers:
   `_crater` wraps both with `rise` read as its magnitude and applies the hollows only near the
   meadow plane on either side. Lost: 10 min. Proposed `pitfalls.md` text, Landforms: "`_massif`
   reads the sign of the rise: a landform below its level passes it `abs(rise)` (as `_crater`
   does) or its bowl is meshed as the flat ring."
2. **The skirt fixes the depth.** `geometry_base_cap` takes the LOD0's lowest vertex as the skirt
   bottom, so nothing may reach -4 m: the floor is held at -3.51 m and the rock volume is closed
   off above -3.88 m (`_crater.ZMIN`). ref-1's "about 4 m below the meadow" is 3.5 m here (CR1).
   Lost: 5 min. No skill change: `gates.md` states the skirt bottom.
3. **Steep mass sides grow horns.** The first flat-topped ledges had near-vertical sides in the
   mass heightfield; `rock_volume` dilates the mass in heightfield distance `(z - M) / |grad|`,
   which on a near-vertical side reaches metres up, so thin spikes rose off every block. Fix: the
   block's shoulder eases over 0.6 m (side slope about 4). Lost: one bake, 5 min. Proposed
   `pitfalls.md` text, Landforms: "Keep a `mass()` side slope under about 4: `rock_volume` dilates
   in heightfield distance, so a near-vertical side grows horns."
4. **Black ray misses in the rock bake.** The faceted slabs stood 0.225 m off the decimated LOD0,
   at the hill's cage (0.12 m, max ray 0.25 m), so the bake missed in patches. Fix: cage 0.2 m,
   max ray 0.4 m. Lost: one bake, 5 min. No skill change: `baking.md` covers cage sizing.
5. **Gravel aprons showed as shards.** The scree fans as a 0.5 m lens below the ledges meshed as
   small floating flakes on the slope. Fix: a 0.22 m lens (the class still needs a scree face per
   LOD). Lost: 5 min. No skill change.
6. **The play world's starter meadow.** The first in-engine script placed the crater on (0, 0),
   which the play scenario's starter meadow holds, so the place was refused silently and a later
   level-1 place made the following omitted-level places inherit level 1. Fix: the crater on
   (0, 2), every place with an explicit level. Lost: one capture, 5 min. Proposed text for the
   blender-asset skill's in-engine shots step: "The play scenario starts with a meadow on (0, 0):
   place on other cells, and give every `place` its `level`."
