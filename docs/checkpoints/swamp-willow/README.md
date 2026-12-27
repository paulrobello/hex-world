# Swamp willows: evidence

Two weeping willows for the swamp (WLR1, WLQ1 to WLQ4, all O1, 2026-12-26). The owner approved them for merge the same day (WLR2, WLQ5 and WLQ6, all O1). `sheet.jpg` holds the stills (`make shots-swamp-willow`), and `pair.jpg` ref-2 beside the engine.

## The trees

- `tree_willow` is the old broad one, 8.7 m tall. `tree_willow_b` is the small lopsided one, 5.9 m tall. Both lean one way.
- Each has a trunk with moss at its foot, roots that dip under the ground, limbs that arch, and hanging cards of twigs with narrow leaves.
- Both use one 1024 px texture set, drawn in numpy with no Cycles bake. `tree_willow` owns it and `tree_willow_b` borrows it.

| Piece | LOD0 | LOD1 | LOD2 | GLB |
|---|---|---|---|---|
| `tree_willow` | 2,931 | 1,174 | 404 | 261 KB |
| `tree_willow_b` | 1,990 | 863 | 268 | 176 KB |

The shared textures are 1.27 MB as BC7 and 1.29 MB as ASTC. `tree_oak` has 2,532, 1,250 and 371 triangles.

- **They are props, not trees, in the manifest.** The tree wind leans a tree from its base, so the top would swing more than the tips of the curtains. The plant wind keeps the trunk still and moves the tips most. A prop may have 1,500 triangles, so the two have an exception of 3,000 (`WILLOW_LOD0_MAX`), the limit for trees.
- **No shader changed for the trees themselves.** Only the winter colour was added afterwards (Seasons, below). The leaves and the bark each bind the maps every kit prop binds.
- **Birds do not perch on them.** The limb tops are under leaves.

## Where they stand

Over 256 tiles of each kind there are 212 willows on `swamp_pool` (0.83 a tile) and 50 on `swamp` (0.20 a tile), so 0.51 a tile over both. Every planned one found room. 128 are the broad one and 134 the small one.

- **Room.** The willow is the last rule of both tiles, so no other prop moves. It tries many more places than other rules do, because its crown fits in few. The crown is a 12-sided outline, turned the way the tree leans. At rest it stays 0.25 m inside the tile. By the wind formula a gust moves the longest tips up to about 0.7 m in summer and 1.0 m in the worst weather, so they can cross the border and touch a raised neighbour's cliff for a moment. No still shows a willow beside a cliff. It keeps off the dead trees, except the outer fifth of their branches. It is not checked against logs, stumps, sedge or cattails, so curtains hang into the cattails at some pools.
- **Lean.** A tree leans at the nearest pool, up to about 17 degrees to either side. Its trunk stands on dry peat, 0.9 to 2.6 m from the water. All 212 on pool tiles hang over a pool. On the plain swamp the lean is random.
- **Leaves.** A test puts every leaf of every LOD of all 262 trees over the ground and the water. The test is on trees at rest, not in the wind.
- **Tests.** `willows_find_room_and_lean_over_the_pools`, `crowns_match_the_kit` and `rim_tufts_move_no_other_prop`. The last compares the other props with main.

## Seasons

- **Autumn is gold.** The oak's autumn colours turn these leaves orange or red. The willows take the autumn colour of the reeds and the sedge instead.
- **Winter is a dull straw** (WLQ5 O1), with snow on the upper leaves. The willows have a winter index of their own (`hooks::SEASON_WINTER_STRAW`). The reeds, the sedge and the wheat keep theirs. The three winter stills were taken again after this change, on `45a5e51`; the rest are from the review build.

## Wind

`wind-0` to `wind-3` are 40 frames apart. Between them the curtains change by 25 to 26 of 255 on average. The trunk itself stands still. The patches of shade on its foot change by 4 to 8 and those on the log by 3 to 5, against 1 to 2 on a sunlit bank. So the shadows move with the leaves.

The colour, depth, shadow and motion vector passes all take the sway from the same function (`foliage_wind::offset_at`, in `kit_vertex.wesl` and `kit_prepass.wesl`), as for the oaks. That is read from the code. No still shows motion vectors.

## Frame time

MiniMac, High tier, noon, uncapped, 600 frames a sample. Main (built at `d4a48c6`; up to `6942b88` only a comment changed in the game's code) and this branch with its final assets (`918c091`) took turns. The 1-minute load was 0.9 to 4.1. The GPU was idle before each run, nobody was screen sharing, and no Time Machine backup ran at the start or end of a batch. Median p50 in ms, lowest and highest in brackets, rows in `perf/`.

| View | Size | Pairs | Main | Willows | Median of the pairs' differences |
|---|---|---|---|---|---|
| 24-tile group, high play camera | 1440p | 4 | 9.91 (9.89 to 9.93) | 10.08 (10.07 to 10.09) | +0.17 |
| The same | 4K | 6 | 18.24 (18.20 to 18.25) | 18.48 (18.46 to 18.49) | +0.24 |
| At a pool, a willow close up (`over-water`) | 1440p | 4 | 7.78 (7.76 to 7.79) | 8.51 (8.46 to 8.52) | +0.73 |
| The same | 4K | 6 | 14.89 (14.88 to 14.91) | 16.50 (16.48 to 16.53) | +1.60 |

The cost grows with the pixels the leaves cover, as see-through leaves do.

## What falls short of the references

- **The curtains are heavier than ref-2's.** Up close the twigs still read as thick strands of leaves. The last build made the leaves uneven in spacing, angle and length, which broke up most of a regular herringbone. The references still have finer, looser twigs. Fewer leaves a card would look lighter, but the crown would thin out at 110 m and beyond.
- **The arches are angular.** A curtain bends over its limb in three or four straight pieces, and the outline of the crown shows it. The limbs have visible corners as well.
- **Limbs meet the trunk in hard lines.** They are separate tubes pushed into it. It shows on foot, beside the trunk.
- **The shaded side is dark.** No light comes through the leaves, so a willow seen against the sun is nearly black below (`broad-2`, `ref-angle-back`).
- **Little moss on the limbs.** Ref-3 has it along their tops. Here it is mostly at the foot.
- **Wind is not in the leaf test.** The leaves are over the ground and the water at rest. The wind moves them sideways, so near a steep mound a tip may touch it.
- **The tile thumbnails show no willow.** They are always drawn with world seed 0, and at that seed neither swamp tile gets one. `make thumbs` changed no file.
- **Leaves right at the camera go pale.** On foot under the crown, leaves within about a metre turn grey and blurred (`eye-under`, top right).
- **The renders in `assets-source/kit/*/renders/` show solid cards.** The kit's render tool ignores the leaf cut-out, for the oak and the sedge as well. Judge the leaves by the stills here.
