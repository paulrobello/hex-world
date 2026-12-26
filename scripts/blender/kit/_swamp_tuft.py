"""Standing tufts of tall dark grass for the rim where a swamp's grass gives way to peat (refs:
assets-source/refs/swamp ref-1). Scripted, no Cycles bake.

The blades are `_sedge_swamp`'s atlas, borrowed whole and darkened by the manifest's slot colour, so the piece
adds a mesh and no texture. Each card takes two of its three fans side by side, ten blades. A piece is one tall
tuft and two lower ones run together: near-upright cards through the middle, outer ones arching over, round a low
opaque body that is all there is at LOD2. It stays low in triangles, because about 60 stand round an open tile."""
from __future__ import annotations

import math
import pathlib
import random

from mathutils import Vector

import _desert as de
import _sedge_swamp as sw
from lib import materials, scene

ATLAS, TILE, FAN_H, STRIP = sw.ATLAS, sw.TILE, sw.FAN_H, sw.STRIP
SINK, UP = 0.07, Vector((0, 0, 1))
# Body rings (share of the radius, share of the height).
BODY, BODY_FAR, BODY_LOW = ((0.62, 0.0), (0.44, 0.22), (0.0, 0.40)), ((0.80, 0.0), (0.0, 0.80)), ((0.92, 0.0), (0.0, 0.92))
# Each tier of cards: (lean at the root and at the tip in degrees, length in heights, root distance and width in radii).
OUT, MIDDLE = ((8, 24), (34, 66), 1.04, 0.36, 1.15), ((1, 9), (8, 26), 1.12, 0.14, 1.15)


def _mesh(name: str, tufts: tuple, mat, *, body: tuple, sides: int, cards: tuple, rows: int, far: bool):
    """`tufts` are (x, y, radius, height), the first the tallest; `cards` is (outer, middle) for it and the others."""
    mesh, group = de.Mesh(), 0
    top = max(t[3] for t in tufts)
    for ti, (cx, cy, r, h) in enumerate(tufts):
        rng = random.Random(f"swamp_tuft:{ti}")
        c, phase, turn = Vector((cx, cy, 0)), rng.random(), rng.uniform(0, 6.28)

        def wind(z: float) -> float:
            return 0.0 if z <= 0 else min(1.0, (z / top) ** 1.4)

        def ring(k: float, j: int):
            a = turn + 2 * math.pi * k / sides
            f, z = body[j]
            d, v = Vector((math.cos(a), math.sin(a), 0)), j / (len(body) - 1)
            p = c + d * (f * r) + UP * (z * h if j else -SINK)
            u = ATLAS / 2 + 5 * math.cos(a) if far else ATLAS * (0.02 + 0.96 * k / sides)
            w = STRIP[0] + (14 + 32 * v if far else 6 + 46 * v)
            return p, (u / ATLAS, w / ATLAS), (d * (1 - 0.8 * v) + UP * 0.8).normalized(), (wind(p.z) * 0.6, phase)

        group += 1
        for j in range(len(body) - 1):
            for k in range(sides):
                if body[j + 1][0] == 0.0:
                    mesh.face([ring(k, j), ring(k + 1, j), ring(k + 0.5, j + 1)], 0, group)
                else:
                    mesh.face([ring(k, j), ring(k + 1, j), ring(k + 1, j + 1), ring(k, j + 1)], 0, group)
        for n, (lean0, lean1, length, start, width) in zip(cards[min(ti, 1)] if cards else (), (OUT, MIDDLE)):
            spin = rng.uniform(0, 6.28)
            for i in range(n):
                group += 1
                a = spin + 2 * math.pi * (i + rng.uniform(-0.22, 0.22)) / n
                out = Vector((math.cos(a), math.sin(a), 0))
                side = Vector((-out.y, out.x, 0))
                l0, l1 = math.radians(rng.uniform(*lean0)), math.radians(rng.uniform(*lean1))
                ln, w = (h + SINK) * length * rng.uniform(0.66, 1.12), r * width * rng.uniform(0.9, 1.1)
                tile, flip = rng.randrange(2), rng.choice((-1, 1))
                p, line = c + out * (start * r) - UP * SINK, []
                for j in range(rows + 1):
                    t = j / rows
                    pair = []
                    for s in (-0.5, 0.5):
                        q = p + side * (w * s * (0.62 + 0.38 * t))
                        dome = ((q - c) / r * 0.45 + UP).normalized()
                        pair.append((q, ((tile * TILE + 3 + (2 * TILE - 6) * (0.5 + s * flip)) / ATLAS,
                                         (0.5 + sw.CARD_V * t) / ATLAS), dome, (wind(q.z), phase)))
                    line.append(pair)
                    e = l0 + (l1 - l0) * (t + 0.5 / rows)
                    p = p + (out * math.sin(e) + UP * math.cos(e)) * (ln / rows)
                for lo, hi in zip(line, line[1:]):
                    mesh.face([lo[1], lo[0], hi[0], hi[1]], 0, group)
    return mesh.object(name, [mat])


LODS = ({"body": BODY, "sides": 5, "cards": ((8, 5), (6, 3)), "rows": 2, "far": False},
        {"body": BODY_FAR, "sides": 5, "cards": ((5, 2), (4, 1)), "rows": 1, "far": True},
        {"body": BODY_LOW, "sides": 5, "cards": (), "rows": 1, "far": True})


def build(piece: str, out: pathlib.Path, generator: str, tufts: tuple, collider_r: float) -> None:
    scene.reset_scene(piece)
    mat = materials.pbr_material(f"{piece}_blades", materials.srgb("#3a4420"), 0.80)
    lods = [_mesh(f"{piece}_lod{i}", tufts, mat, **c) for i, c in enumerate(LODS)]
    col = de.prism(f"{piece}_collider", collider_r, 0.0, max(t[3] for t in tufts), 8)
    maps, cov = sw.atlas()
    de.finish(piece, out, generator, lods, col, maps, sw.SIZES, {}, {**cov, "tufts": len(tufts)})
