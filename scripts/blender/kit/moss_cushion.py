"""moss_cushion: a low rounded cushion of olive moss with rosettes of grey-green lichen, about 1 m across
and 0.3 m tall (assets-source/refs/tundra ref-3). Runtime scatter prop; it borrows boulder_frost_large's
atlas, whose top left holds the moss: `_frost`. make kit-build PIECE=moss_cushion"""
import math
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from mathutils import Vector

import _desert as de
import _frost
from _frost import ATLAS, GAP, MOSS, MOSS_Y
from lib import collider, materials, scene

OUT = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
PIECE, TALL, BURY = "moss_cushion", 0.30, 0.24
# Swells of the one cushion: (x, y, radius, height share).
SWELLS = [(0.02, 0.05, 0.40, 1.0), (-0.24, -0.12, 0.27, 0.62), (0.20, -0.20, 0.27, 0.66), (0.28, 0.13, 0.25, 0.70), (-0.18, 0.20, 0.27, 0.74)]


def surface(x: float, y: float) -> float:
    """Height of the cushion: the smooth maximum of its swells, falling through the ground outside them."""
    k, s = 9.0, 0.0
    for sx, sy, r, h in SWELLS:
        d = ((x - sx) ** 2 + (y - sy) ** 2) / (r * r)
        s += math.exp(k * (h * (1 - d) if d < 1 else 0.9 * h * (1 - d)))
    return TALL * 0.92 * math.log(s) / k


def spoke(th: float, arc: float, step: float = 0.004) -> Vector:
    """The point `arc` metres along the surface from the crown in direction th; below ground it drops steeply."""
    r, z, run = 0.0, surface(0, 0), 0.0
    while run < arc:
        r2 = r + step * 0.5
        z2 = max(surface(r2 * math.cos(th), r2 * math.sin(th)), -BURY)
        run += math.hypot(r2 - r, z2 - z)
        r, z = r2, z2
        if z <= -BURY:
            break
    return Vector((r * math.cos(th), r * math.sin(th), z))


def length(th: float, z: float) -> float:
    """Arc length from the crown down to height z."""
    lo, hi = 0.2, 1.2
    for _ in range(18):
        mid = (lo + hi) / 2
        lo, hi = (mid, hi) if spoke(th, mid).z > z + 1e-6 else (lo, mid)
    return lo


def normal(p: Vector) -> Vector:
    e = 0.012
    return Vector((surface(p.x - e, p.y) - surface(p.x + e, p.y), surface(p.x, p.y - e) - surface(p.x, p.y + e), 2 * e)).normalized()


def mesh(lod: int, cols: int, rings: int, mat):
    m = de.Mesh()
    ths = [2 * math.pi * j / cols for j in range(cols)]
    arcs, feet = [length(t, -0.03) for t in ths], [length(t, -BURY) for t in ths]
    half = MOSS / 2 - 8  # the buried skirt takes the last few pixels
    scale = min(_frost.PX, half / max(arcs))

    def at(i: int, j: int):
        th, a = ths[j % cols], arcs[j % cols] * min(i / (rings - 1), 1.0)
        p = spoke(th, feet[j % cols] if i == rings else a) if i else Vector((0, 0, surface(0, 0)))
        a += 6 / scale if i == rings else 0.0
        uv = ((GAP + MOSS / 2 + math.cos(th) * a * scale) / ATLAS, (MOSS_Y + MOSS / 2 + math.sin(th) * a * scale) / ATLAS)
        return p, uv, normal(p)

    for j in range(cols):
        m.face([at(0, 0), at(1, j), at(1, j + 1)])
        for i in range(1, rings):
            m.face([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)])
    return m.object(f"{PIECE}_lod{lod}", [mat])


scene.reset_scene(PIECE)
mat = materials.pbr_material(f"{PIECE}_moss", materials.srgb("#7a7228"), 0.9)
lods = [mesh(0, 30, 11, mat), mesh(1, 18, 7, mat), mesh(2, 9, 4, mat)]
col = collider.collider_from(lods[1], "hull", f"{PIECE}_collider")
maps, st = _frost.atlas()
de.finish(PIECE, OUT, __file__, lods, col, maps, _frost.SIZES, {}, {**st, "buryM": BURY})
