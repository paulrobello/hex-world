"""The riverbank's stone clusters (river_stones, _b, _c): `_bank_props.stone_plan`'s stones in
`_water_stones`' granite, so the plan, the sizes and the box collider the walker and the boats steer by
are those of the faceted stones they replace (river_stones_c lays its four out anew, `layout`). The scatter lays +x along the bank's contour and stands
the pivot at the bank's height there: `ground_drop` measures how far the bank falls under each stone in
the worst case, and the stone's side runs on below that."""
import math
import random

import bmesh
import bpy
from mathutils import Matrix

import _bank_props
import _desert as de
import _water_stones as ws
from _river import profile_z
from lib import collider, scene

SLOT = "river_stone"
BAND = (-1.797, -0.912)  # hex-play scatter `bank_band`: the bank's height under the pivot
YAW_JITTER = 0.21  # hex-play scatter DRIFT_YAW_JITTER
SCALE = (0.85, 1.15)
SPARE = 0.04
DAMP = 0.06  # over the pivot: the ground there is higher uphill, so the damp foot shows toward the water
# (rings, segments) of a stone per LOD, and how many of the biggest stones LOD2 keeps
GRID = ((6, 14), (3, 8), (2, 6))
LOD2_KEEPS = {2: 2, 3: 2, 4: 3}


def ground_drop(x: float, y: float, half: float) -> float:
    """The most the bank falls below the pivot anywhere under a stone at (x, y), `half` its half width."""
    pivots = [d for d in (2.5 + 0.05 * i for i in range(60)) if BAND[0] <= profile_z(d) <= BAND[1]]
    low = 0.0
    for d in pivots:
        for s in SCALE:
            for jitter in (-YAW_JITTER, 0.0, YAW_JITTER):
                across = abs(x) * math.sin(abs(jitter)) + abs(y) + ws.RIM[0] * half
                low = min(low, (profile_z(max(d - across * s, 0.0)) - profile_z(d)) / s)
    return -low


def build(piece: str, generator: str, count: int, layout: tuple[tuple[float, float, float], ...] = ()) -> None:
    """`layout` puts the plan's stones, biggest first, at other (x, y), each turned by a further angle."""
    scene.reset_scene(piece)
    plan = _bank_props.stone_plan(piece, count)
    plan = [((x, y, at[2]), size, seed) for (x, y, _), (at, size, seed) in zip(layout, plan, strict=True)] if layout else plan
    turns = [turn for *_, turn in layout] or [0.0] * count
    lods = []
    drops = [ground_drop(at[0], at[1], max(size[:2])) + SPARE for at, size, _ in plan]
    for li, (rings, segs) in enumerate(GRID):
        mesh = de.Mesh()
        for i, (at, size, seed) in enumerate(plan[: LOD2_KEEPS[count] if li == 2 else count]):
            yaw = random.Random(seed + 1).uniform(0, 2 * math.pi) + turns[i]  # as `_bank_props.stone` turns it
            ws.add(mesh, ws.GRANITE[i % 3], at, (*size, ws.down(at[2], drops[i])), yaw, rings, segs, i)
        lods.append(ws.lod_object(piece, li, mesh, [SLOT]))
    # The old LOD1's box: the footprint in data/pieces.ron.
    bm = bmesh.new()
    for (at, size, seed), turn in zip(plan, turns):
        first = len(bm.verts)
        _bank_props.stone(bm, at, size, seed, 1)
        if turn:
            bmesh.ops.rotate(bm, cent=at, matrix=Matrix.Rotation(turn, 3, "Z"), verts=list(bm.verts)[first:])
    me = bpy.data.meshes.new(f"{piece}_plan")
    bm.to_mesh(me)
    bm.free()
    src = scene.link(bpy.data.objects.new(f"{piece}_plan", me))
    col = collider.collider_from(src, "box", f"{piece}_collider")
    bpy.data.objects.remove(src, do_unlink=True)
    ws.finish(piece, generator, lods, col, "box", {"stones": count, "groundDropM": [round(d, 3) for d in drops]},
              colour={SLOT: lambda p: ws.damp(p, DAMP)})
