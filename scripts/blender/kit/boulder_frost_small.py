"""boulder_frost_small: the frost-split granite in two blocks, about 1.4 m across and 0.8 m tall
(assets-source/refs/tundra ref-3). Runtime scatter prop on boulder_frost_large's atlas: `_frost`.
make kit-build PIECE=boulder_frost_small"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from mathutils import Matrix

import _frost
from _frost import cut, fill, plane

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])

before, after = cut(-0.08, 6, 3, 0.045, 0.115, 0.8)
LEFT = [before, plane(196, 60, (-0.20, 0.1, 0.80)), plane(-98, 9, (-0.3, -0.46, 0.15)), plane(-146, 9, (-0.58, -0.32, 0.15)),
        plane(168, 14, (-0.70, 0.05, 0.15)), plane(108, 12, (-0.3, 0.46, 0.15)), plane(192, 36, (-0.60, 0, 0.44)),
        plane(96, 46, (-0.2, 0.40, 0.64))]
RIGHT = [after, plane(-8, 60, (0.10, 0.1, 0.78)), plane(-80, 10, (0.25, -0.48, 0.15)), plane(-34, 10, (0.60, -0.26, 0.15)),
         plane(26, 13, (0.68, 0.2, 0.15)), plane(82, 11, (0.2, 0.47, 0.15)), plane(6, 34, (0.58, 0, 0.42)),
         plane(88, 48, (0.2, 0.33, 0.62))]
_frost.boulder(
    "boulder_frost_small", OUT, __file__, bury=0.4, worn=0.013, dark=0.08, fills=[fill(-0.09, 0.10, 0.30, 0.65)],
    blocks=[(LEFT, Matrix.Rotation(0.02, 4, "X")), (RIGHT, Matrix.Translation((0, -0.03, 0)) @ Matrix.Rotation(-0.03, 4, "X"))])
