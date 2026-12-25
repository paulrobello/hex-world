"""scree_frost: a low heap of flat angular frost-shattered stones, about 1.2 m across and 0.3 m tall
(assets-source/refs/tundra ref-3). Runtime scatter prop on boulder_frost_large's atlas: `_frost`.
make kit-build PIECE=scree_frost"""
import math
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from mathutils import Matrix, Vector

import _frost
from _frost import plane
from lib import materials, scene

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
PIECE, BURY = "scree_frost", 0.3
CHIPPED = (0, 2, 7, 10)  # the slabs that show most: broken edges here, plain chamfers on the rest
# (x, y, height of its top's middle before the scale in `slab`, half length, half width, thickness, yaw, lean toward its -y side, sides), degrees
SLABS = [
    (0.02, -0.40, 0.085, 0.27, 0.17, 0.0, 4, 7, 5), (-0.46, -0.14, 0.100, 0.20, 0.15, 0.0, -34, 13, 5),
    (0.37, -0.18, 0.115, 0.20, 0.17, 0.0, 48, 20, 6), (0.52, 0.12, 0.105, 0.19, 0.14, 0.0, 96, 24, 5),
    (-0.42, 0.24, 0.125, 0.21, 0.15, 0.0, -128, 9, 6), (0.14, 0.40, 0.120, 0.25, 0.15, 0.0, 170, 14, 5),
    (-0.17, -0.20, 0.190, 0.20, 0.13, 0.075, -22, 9, 5), (0.24, -0.03, 0.215, 0.19, 0.13, 0.08, 66, 6, 6),
    (-0.24, 0.10, 0.235, 0.20, 0.14, 0.085, -96, 12, 5), (0.16, 0.24, 0.250, 0.20, 0.13, 0.085, 128, 17, 5),
    (0.00, 0.01, 0.335, 0.25, 0.15, 0.095, -10, 14, 6),
    (-0.50, -0.46, 0.050, 0.07, 0.055, 0.0, 20, 24, 4), (0.44, -0.50, 0.060, 0.09, 0.06, 0.0, -30, 28, 4),
    (0.17, -0.25, 0.175, 0.065, 0.05, 0.06, 10, 30, 4), (0.05, -0.10, 0.165, 0.21, 0.15, 0.0, 24, 12, 5)]


def slab(i: int, spec: tuple):
    x, y, z, a, b, thick, yaw, lean, sides = spec
    z *= 0.82  # the heap was drawn at 0.38 m
    rng = random.Random(f"{PIECE}:{i}")
    planes = [plane(rng.uniform(0, 360), 90 - rng.uniform(0, 7), (0, 0, 0))]
    for k in range(sides):
        az = 360 * (k + rng.uniform(-0.24, 0.24)) / sides
        t = math.radians(az)
        r = a * b / math.hypot(b * math.cos(t), a * math.sin(t)) * rng.uniform(0.80, 1.12)
        planes.append(plane(az, rng.uniform(4, 20), (r * math.cos(t), r * math.sin(t), -0.03)))
    if thick:
        planes.append(plane(rng.uniform(0, 360), -90, (0, 0, -thick)))
    turn = Matrix.Rotation(math.radians(yaw), 4, "Z") @ Matrix.Rotation(math.radians(lean), 4, "X")
    s = _frost.solid(planes, -(BURY + z + 0.12) if not thick else -1.0)
    return _frost.moved(s, Matrix.Translation(Vector((x, y, z))) @ turn)


scene.reset_scene(PIECE)
mat = materials.pbr_material(f"{PIECE}_rock", materials.srgb("#8b8a88"), 0.82)
solids = [slab(i, s) for i, s in enumerate(SLABS)]
lods = []
for lod, (keep, worn) in enumerate(((range(len(SLABS)), 0.011), (range(11), 0.013), ((0, 1, 2, 3, 4, 5, 10), 0.0))):
    skin = _frost.Skin(PIECE)
    for i in keep:
        skin.add(solids[i], f"s{i}", worn if lod == 0 or i in CHIPPED else 0.0, lod == 0 and i in CHIPPED, clean=True)
    lods.append(skin.object(f"{PIECE}_lod{lod}", mat))
_frost.finish(PIECE, OUT, __file__, lods, BURY, stones=len(SLABS))
