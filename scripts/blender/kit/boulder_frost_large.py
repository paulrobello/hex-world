"""boulder_frost_large: grey granite split by frost into three angular blocks, about 3.4 m across and 2.2 m
tall (assets-source/refs/tundra ref-3). Runtime scatter prop, scripted, no Cycles bake: `_frost`. It owns
the frost atlas. make kit-build PIECE=boulder_frost_large"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from mathutils import Matrix

import _frost
from _frost import cut, fill, plane

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

one_l, one_m = cut(-0.46, -7, -4, 0.035, 0.085, 1.8)
two_m, two_r = cut(0.52, 8, 4, 0.05, 0.17, 2.0)
TOP = plane(214, 65, (0.42, 0.72, 2.14))  # one old surface, climbing to the back right, that the first crack splits
BACK = [plane(88, 9, (0, 1.06, 0.4)), plane(94, 46, (0, 0.96, 1.62))]
LEFT = [one_l, TOP, plane(-96, 7, (-0.8, -1.04, 0.4)), plane(-142, 8, (-1.30, -0.74, 0.4)), plane(176, 12, (-1.66, 0, 0.4)),
        plane(130, 10, (-1.24, 0.80, 0.4)), *BACK, plane(192, 38, (-1.50, 0, 0.98))]
MIDDLE = [one_m, two_m, TOP, plane(-84, 6, (0, -1.10, 0.4)), plane(-80, 40, (0, -0.94, 1.52)), *BACK]
RIGHT = [two_r, plane(-14, 64, (0.72, 0.4, 2.08)), plane(-80, 7, (0.9, -0.98, 0.4)), plane(-38, 9, (1.45, -0.62, 0.4)),
         plane(16, 11, (1.68, 0.2, 0.4)), plane(64, 10, (1.16, 0.92, 0.4)), plane(-2, 33, (1.52, 0, 1.34)),
         plane(92, 48, (0, 0.9, 1.70))]
# The ledge of ref-3's right block: a lower slab still in place under the piece that fell away above it.
LEDGE = [two_r, plane(-64, 57, (0.90, -0.92, 1.00)), plane(-83, 6, (0.9, -1.10, 0.4)), plane(-40, 8, (1.36, -0.82, 0.4)),
         plane(24, 12, (1.36, 0.0, 0.4)), plane(100, 5, (1.0, 0.1, 0.4), "hidden")]
_frost.boulder(
    "boulder_frost_large", OUT, __file__, bury=0.75, worn=0.026, dark=0.16,
    fills=[fill(-0.52, 0.12, 0.72, 1.05), fill(0.60, 0.14, 0.62, 1.45)],
    blocks=[(LEFT, Matrix.Rotation(0.02, 4, "X")), (MIDDLE, Matrix.Translation((0, -0.05, 0.0))),
            (RIGHT, Matrix.Translation((0.0, 0.05, 0)) @ Matrix.Rotation(-0.03, 4, "X")),
            (LEDGE, Matrix.Translation((0.0, 0.03, 0)))])
