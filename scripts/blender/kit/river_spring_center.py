"""river_spring_center: the dressing of the river_spring tile, on river_spring_base (which carries the
bed): a ring of lichen-grey granite around the spring pool at its bank and a few lily pads
(`_lily_pad.pad`) floating on the pool. The stream's bank stones and reed clumps, and the reeds on the pool's back
bank, are runtime scatter (owner, 2026-10-26: "scatter type items like rocks and reeds should not be
built into the tile"; `river_stones`, `river_reeds`); `placements` still draws them, unbuilt, so
the granite and lilies keep their seeded places. LODs: LOD0 the 12 granite stones and 5 lilies; LOD1 the
12 and 3 lilies; LOD2 the 5 biggest stones (the lilies, under a pixel at 400 m, were already left out
of LOD2). Every item is seated on the pinned bed (`_spring.bed_z`); the edge-0 stub metre and 1.5 m from
every hex edge stay clear. The stones are `_water_stones`' granite on the atlas river_stones owns. They
stand at fixed heights by still water, so COLOR_0 darkens each below the waterline and a little above
it (`_water_stones.damp`). The lily pads carry their own COLOR_0 over a plain colour slot and sample the
atlas's plain patch (snow and rain hooks only). Scripted route (PRD section 11.1)."""
import math
import pathlib
import random
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))

import bmesh
import numpy as np

from lib import collider, hexgeo, scene

import _desert as de
import _lily_pad
import _spring
import _water_stones as ws
from _river import WATER

PIECE = "river_spring_center"
GRANITE, LILY = "river_granite", "river_lily"
SLOTS = (GRANITE, LILY)
GRID = ((6, 14), (3, 8), (2, 6))  # (rings, segments) of a stone per LOD
EDGE_CLEAR = 1.5
NX, NY = _spring.NODE


def clear(x, y, radius):
    return hexgeo.dist_to_border(x, y) >= EDGE_CLEAR + radius


def placements():
    rnd = random.Random(PIECE)
    stones, granite, reeds, lilies = [], [], [], []
    # Stream bank stones at the waterline and reeds up the banks, as river_straight_center.
    for side in (-1, 1):
        for i in range(5):
            x = 4.2 + (11.6 - 4.2) * (i + 0.5 + 0.5 * (rnd.random() - 0.5)) / 5
            y = side * rnd.uniform(3.6, 4.5)
            size = (rnd.uniform(0.25, 0.5), rnd.uniform(0.2, 0.4), rnd.uniform(0.15, 0.28))
            if clear(x, y, size[0]):
                stones.append(((x, y, _spring.bed_z(x, y) + 0.03), size, rnd.randrange(1 << 30)))
        for i in range(3):
            x = 4.8 + (11.3 - 4.8) * (i + 0.3 + 0.4 * rnd.random()) / 3
            y = side * rnd.uniform(4.8, 5.6)
            if clear(x, y, 0.6):
                reeds.append(((x, y, _spring.bed_z(x, y)), rnd.randrange(1 << 30)))
    # Granite ring on the pool bank (waterline r = 5.5), round the back of the pool, clear of the outlet.
    n = 12
    for i in range(n):
        a = math.radians(62 + (298 - 62) * (i + 0.5 + 0.4 * (rnd.random() - 0.5)) / n)
        r = rnd.uniform(5.35, 5.95)
        x, y = NX + r * math.cos(a), NY + r * math.sin(a)
        size = (rnd.uniform(0.42, 0.75), rnd.uniform(0.35, 0.6), rnd.uniform(0.28, 0.45))
        granite.append(((x, y, _spring.bed_z(x, y) + 0.02), size, rnd.randrange(1 << 30)))
    # Reeds on part of the pool's back bank.
    for i in range(4):
        a = math.radians(150 + (250 - 150) * (i + 0.5) / 4 + rnd.uniform(-6, 6))
        r = rnd.uniform(6.3, 6.9)
        x, y = NX + r * math.cos(a), NY + r * math.sin(a)
        reeds.append(((x, y, _spring.bed_z(x, y)), rnd.randrange(1 << 30)))
    # Lily pads floating on the pool inside r < 4, kept apart.
    while len(lilies) < 5:
        a = rnd.uniform(0, 2 * math.pi)
        r = rnd.uniform(1.0, 3.4)
        rad = rnd.uniform(0.32, 0.52)
        x, y = NX + r * math.cos(a), NY + r * math.sin(a)
        if all(math.hypot(x - q[0][0], y - q[0][1]) > q[1] + rad + 0.4 for q in lilies):
            lilies.append(((x, y, WATER + 0.01), rad, rnd.uniform(0, 2 * math.pi)))
    for at, size, _seed in stones + granite:
        assert clear(at[0], at[1], size[0]), at
    stones.sort(key=lambda st: -st[1][0] * st[1][1])
    granite.sort(key=lambda st: -st[1][0] * st[1][1])
    return stones, granite, reeds, lilies


def ground_drop(x, y, half):
    """How far the bed falls below a stone's own spot anywhere under its rim."""
    ring = [2 * math.pi * k / 24 for k in range(24)]
    return _spring.bed_z(x, y) - min(_spring.bed_z(x + half * math.cos(a), y + half * math.sin(a)) for a in ring)


def build():
    scene.reset_scene(PIECE)
    _stones, granite, _reeds, lilies = placements()
    lods = []
    for li, (gr, ly) in enumerate(((granite, lilies), (granite, lilies[:3]), (granite[:5], []))):
        mesh = de.Mesh()
        for i, (at, size, seed) in enumerate(gr):
            foot = ws.down(at[2] - _spring.bed_z(*at[:2]), ground_drop(*at[:2], ws.RIM[0] * size[0]) + 0.04)
            ws.add(mesh, ws.GRANITE[i % 3], at, (*size, foot), math.pi * (seed % 2), *GRID[li], i)
        paint = ws.damp(np.array(mesh.verts), WATER + 0.14).tolist()
        for i, (at, rad, rot) in enumerate(ly):
            bm = bmesh.new()
            lay = _lily_pad.layer(bm)
            _lily_pad.pad(bm, at, rad, rot, li)
            bmesh.ops.triangulate(bm, faces=bm.faces)
            bm.normal_update()
            for f in bm.faces:
                mesh.face([(tuple(v.co), ws.PLAIN_UV, tuple(v.normal)) for v in f.verts], SLOTS.index(LILY), len(gr) + i)
                for v in f.verts:
                    k = mesh.vert(v.co, len(gr) + i)
                    paint += [None] * (k + 1 - len(paint))
                    paint[k] = tuple(v[lay])
            bm.free()
        o = ws.lod_object(PIECE, li, mesh, list(SLOTS) if ly else [GRANITE])
        col = o.data.color_attributes.new(_lily_pad.PAINT, "FLOAT_COLOR", "POINT")
        for c, rgba in zip(col.data, paint, strict=True):
            c.color = rgba
        o.data.color_attributes.active_color = col
        _lily_pad.level(o, LILY)
        lods.append(o)
    col = collider.collider_from(lods[2], "box", f"{PIECE}_collider")
    ws.finish(PIECE, __file__, lods, col, "box", {"granite": len(granite), "lilyPads": len(lilies)}, plain=(LILY,))
    _lily_pad.finish(pathlib.Path(sys.argv[sys.argv.index("--") + 1]) / f"{PIECE}.glb")


build()
