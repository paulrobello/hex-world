# Desert LOD1 through its overlay

`desert_base`'s LOD1 rose through `desert_desert_edge` on edge 1, sand on sand. LOD1 now has a ring of points where the level border ends (`level_ring` in `scripts/blender/kit/desert_base.py`), as LOD2 already had. LOD1 went from 1,310 to 1,356 triangles. LOD0, LOD2 and the masks did not change.

## Clearance

Smallest height of `desert_desert_edge` over the base on edge 1, in mm, on a grid of 2 cm by 5 cm (`clearance.py`, `clearance-before.json`, `clearance-after.json`). The overlay lies 20 mm up and starts to dive 3.6 m from the border. A negative number means the base showed through.

| LOD | To 3.4 m, before | After | To 3.5 m, before | After | To 3.6 m, before | After |
|---|---|---|---|---|---|---|
| 0 | 19.7 | 19.7 | 19.6 | 19.6 | 19.4 | 19.4 |
| 1 | 4.1 | 20.0 | -5.5 | 19.8 | -15.1 | 16.7 |
| 2 | 8.3 | 8.3 | 6.9 | 6.9 | 5.7 | 5.7 |

The gate samples every 0.1 m, so its last row is at 3.45 m, where it saw 0.7 mm.

## Pixels

Old build on the left, new on the right, same cameras, 1600x1000 each, on the MiniMac with both clocks fixed. One binary drew both, and only `desert_base.glb` differed. Two runs of the old build matched to within 1 of 255. `pixels.json` has every number. The table gives the largest channel difference of 255 and how many of 1.6 million pixels differ by more than 8.

| View | LOD1 forced | LOD2 forced |
|---|---|---|
| `defect-close`, over the defect | 30, 6,724 pixels | 6, none |
| `seam-close` | 59, 38 pixels | 1, none |
| `seam-low` | 59, 13,788 pixels | 0, none |
| `group` | 25, 107 pixels | 0, none |
| `group-top` | 36, 50 pixels | 0, none |

At the automatic LOD, `far-200m` (tiles 145 to 275 m away) differs by at most 16, with 7 pixels over 8, and `far-450m` (470 to 573 m) by at most 5, with none.

**What is visible.** With LOD1 forced a few metres from the camera, some sand ripples beside the seam change slightly in brightness (`lod1-detail.jpg`: old, new, difference times 4; `defect-close`, `seam-low` and `seam-close` from the top). The game draws LOD1 only past 150 m, and there no difference shows by eye. The old defect was not visible as a line or notch either, because both surfaces are the same sand.

`defect-close` at LOD2 differs by up to 6 on two pixels although that mesh is the same. The cause was not looked for.

## Again

`make_shots.py` writes `shots.json`. Run it with `scripts/shots/piece.py --scenario play --clock fixed --water_clock fixed` from two folders whose `assets/` differ only in `desert_base`, the old one twice, then run `compare.py` on the PNGs.
