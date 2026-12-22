"""The crater's walker measures from its staged LOD0, for `data/pieces.ron`'s `footprint_obstacles`
(the `glb_visible.json` input of docs/checkpoints/hill_meadow/walk_parts.py): a top-down 0.1 m
z-buffer of the LOD0 triangles, the slot on top in each cell, and each visible rock island's convex
hull (runtime x, z: Blender x, -y). Also prints the LOD0's top and lowest point and the cap's lowest
point, for `LANDFORM_TOPS` and the walker test.

Run (from the repo root, after make kit-build PIECE=<piece>):
  "$BLENDER" -b --factory-startup --python-exit-code 1 -P docs/checkpoints/crater/walk_measure.py -- \
      <stage dir>/<piece>.glb <piece> <out json> [split]
`split` (crater_pool) cuts an island whose hull would bridge two ledges (`split` below).
"""
import json
import pathlib
import sys

import bpy
import numpy as np

GLB, PIECE, OUT = sys.argv[sys.argv.index("--") + 1:][:3]
CELL = 0.1
HALF = 16.0

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=GLB)
tris, slots = [], []
for o in bpy.data.objects:
    if o.type != "MESH" or "lod0" not in o.name:
        continue
    me = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    me.calc_loop_triangles()
    mw = o.matrix_world
    co = np.array([(mw @ v.co)[:] for v in me.vertices])
    for t in me.loop_triangles:
        tris.append(co[list(t.vertices)])
        slots.append(me.materials[t.material_index].name.split(".")[0])
tris = np.array(tris)
print(f"{PIECE}: {len(tris)} LOD0 tris, slots {sorted(set(slots))}")
names = sorted(set(slots))
sid = np.array([names.index(s) for s in slots])

n = int(2 * HALF / CELL)
zbuf = np.full((n, n), -1e9)
top = np.full((n, n), -1, int)
for (a, b, c), s in zip(tris, sid):
    lo = np.floor((np.minimum(np.minimum(a, b), c)[:2] + HALF) / CELL).astype(int).clip(0, n - 1)
    hi = np.ceil((np.maximum(np.maximum(a, b), c)[:2] + HALF) / CELL).astype(int).clip(0, n - 1)
    xs = (np.arange(lo[0], hi[0] + 1) + 0.5) * CELL - HALF
    ys = (np.arange(lo[1], hi[1] + 1) + 0.5) * CELL - HALF
    X, Y = np.meshgrid(xs, ys, indexing="ij")
    d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
    if abs(d) < 1e-12:
        continue
    l1 = ((b[1] - c[1]) * (X - c[0]) + (c[0] - b[0]) * (Y - c[1])) / d
    l2 = ((c[1] - a[1]) * (X - c[0]) + (a[0] - c[0]) * (Y - c[1])) / d
    l3 = 1 - l1 - l2
    inside = (l1 >= -1e-6) & (l2 >= -1e-6) & (l3 >= -1e-6)
    z = l1 * a[2] + l2 * b[2] + l3 * c[2]
    sub_z = zbuf[lo[0]:hi[0] + 1, lo[1]:hi[1] + 1]
    sub_t = top[lo[0]:hi[0] + 1, lo[1]:hi[1] + 1]
    win = inside & (z > sub_z)
    sub_z[win] = z[win]
    sub_t[win] = s

rock = top == names.index(f"{PIECE}_rock")
# Connected rock islands (4-neighbour flood fill).
lab = np.zeros_like(top)
islands = []
k = 0
for i, j in zip(*np.nonzero(rock)):
    if lab[i, j]:
        continue
    k += 1
    stack, cells = [(i, j)], []
    lab[i, j] = k
    while stack:
        p, q = stack.pop()
        cells.append((p, q))
        for dp, dq in ((1, 0), (-1, 0), (0, 1), (0, -1)):
            u, v = p + dp, q + dq
            if 0 <= u < n and 0 <= v < n and rock[u, v] and not lab[u, v]:
                lab[u, v] = k
                stack.append((u, v))
    islands.append(cells)


def hull(points):
    pts = sorted(set(points))
    if len(pts) < 3:
        return pts

    def cr(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
    lower, upper = [], []
    for p in pts:
        while len(lower) >= 2 and cr(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(pts):
        while len(upper) >= 2 and cr(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


def corners_of(cells):
    corners = []
    for p, q in cells:
        x0, y0 = p * CELL - HALF, q * CELL - HALF
        for dx in (0.0, CELL):
            for dy in (0.0, CELL):
                # runtime (x, z) = (blender x, -blender y)
                corners.append((round(x0 + dx, 3), round(-(y0 + dy), 3)))
    return corners


def hull_area(h):
    return 0.5 * abs(sum(h[i][0] * h[(i + 1) % len(h)][1] - h[(i + 1) % len(h)][0] * h[i][1] for i in range(len(h))))


def split(cells):
    """With `split` as the fourth argument (crater_pool, whose pool sits between two ledges a hull
    would join): an island whose hull covers over SPLIT times its cells is cut in two across its
    long axis, recursively, so a hull never spans the gap between two blocks."""
    if len(sys.argv[sys.argv.index("--") + 1:]) < 4 or len(cells) < 60:
        return [cells]
    if hull_area(hull(corners_of(cells))) <= SPLIT * len(cells) * CELL * CELL:
        return [cells]
    pts = np.array(cells, float)
    c = pts - pts.mean(axis=0)
    axis = np.linalg.eigh(c.T @ c)[1][:, -1]
    t = c @ axis
    cut = np.median(t)
    return [part for side in (t <= cut, t > cut) for part in split([cells[i] for i in np.nonzero(side)[0]])]


SPLIT = 1.3
out = []
for whole in islands:
    for cells in split(whole):
        m2 = len(cells) * CELL * CELL
        if m2 < 0.3:
            continue
        out.append({"m2": round(m2, 2), "hull": hull(corners_of(cells))})
out.sort(key=lambda i: -i["m2"])
cap = top == names.index(f"{PIECE}_cap")
res = {
    "piece": PIECE,
    "rockM2": round(float(rock.sum()) * CELL * CELL, 1),
    "visibleRockIslands": out,
    "lod0TopM": round(float(tris[:, :, 2].max()), 3),
    "lod0LowM": round(float(tris[:, :, 2].min()), 3),
    "capLowM": round(float(zbuf[cap].min()), 3),
    "slotsM2": {s: round(float((top == i).sum()) * CELL * CELL, 1) for i, s in enumerate(names)},
}
pathlib.Path(OUT).write_text(json.dumps(res, indent=1) + "\n")
print(json.dumps({k: v for k, v in res.items() if k != "visibleRockIslands"}))
print(f"{PIECE}: {len(out)} rock islands over 0.3 m2: " + ", ".join(str(i['m2']) for i in out))
