"""desert_clay: a patch of cracked pale clay lying on the desert's level sand, about 3.5 m across (refs
desert/ref-1, ref-2; owner DSQ3 O1: on some tiles only). Runtime scatter, never baked into the base.

One slot of the `sand` set with COLOR_0 (`_desert_ground.add_color0`), so it needs no texture of its own: the
plates show the set's flat mean tinted to clay, the cracks between them are narrow dark strips, and the
outermost plates turn to the sand's own colour and detail and dip under it, so the patch has no edge."""
import math
import pathlib
import random
import sys

import bpy
import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
sys.path.insert(0, str(pathlib.Path(__file__).parent))
from lib import bake, budgets, collider, export, geom, materials, scene, uv

import _desert_ground

PIECE = "desert_clay"
RADIUS, LIFT, DIP = 1.75, 0.018, 0.02
MASK_SIZE = 64
CLAY = np.array([0.86, 0.66, 0.39])
CRACK = np.array([0.20, 0.13, 0.07])
out = pathlib.Path(sys.argv[sys.argv.index("--") + 1])
scene.reset_scene(PIECE)
_desert_ground.check_means()
rng = random.Random(PIECE)


def reach(x, y):
    """0 at the middle, 1 on the patch's wavy outline."""
    a = math.atan2(y, x)
    return math.hypot(x, y) / (RADIUS * (0.88 + 0.07 * math.sin(3 * a + 0.6) + 0.05 * math.sin(5 * a + 2.0)))


def clip(poly, m, n):
    """The part of a convex polygon on the near side of the line through m with normal n."""
    side = [(p[0] - m[0]) * n[0] + (p[1] - m[1]) * n[1] for p in poly]
    res = []
    for i, p in enumerate(poly):
        q, a, b = poly[(i + 1) % len(poly)], side[i], side[(i + 1) % len(poly)]
        if a <= 0:
            res.append(p)
        if a * b < 0:
            t = a / (a - b)
            res.append((p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])))
    return res


def cells(count, seed):
    """Voronoi plates over the patch: jittered sunflower seeds, each cell cut from a square."""
    r = random.Random(f"{PIECE}{seed}")
    pts = []
    for i in range(count):
        a, d = i * 2.399963, RADIUS * 1.02 * math.sqrt((i + 0.5) / count)
        j = 0.32 * RADIUS / math.sqrt(count)
        pts.append((d * math.cos(a) + r.uniform(-j, j), d * math.sin(a) + r.uniform(-j, j)))
    polys = []
    for i, p in enumerate(pts):
        poly = [(-3, -3), (3, -3), (3, 3), (-3, 3)]
        for k, q in enumerate(pts):
            if k != i:
                poly = clip(poly, ((p[0] + q[0]) / 2, (p[1] + q[1]) / 2), (q[0] - p[0], q[1] - p[1]))
        # Pull the outer cells' far corners in to the outline.
        poly = [c if reach(*c) <= 1 else tuple(v / reach(*c) for v in c) for c in poly]
        keep = [c for n, c in enumerate(poly) if math.dist(c, poly[n - 1]) > 0.05]
        if len(keep) >= 3:
            polys.append((p, keep))
    return polys


def height(x, y):
    return LIFT - (LIFT + DIP) * float(_desert_ground.smooth(0.86, 1.0, reach(x, y)))


PAINT = {}  # (x, y) to 4 decimals -> crack weight


def patch(name, count, seed, crack):
    """A plate per cell with a dark skirt strip round it out to the cell's own edge (`crack` m wide)."""
    verts, faces = [], []
    for c, poly in cells(count, seed):
        n, base = len(poly), len(verts)
        inner = []
        for p in poly:
            d = math.dist(p, c)
            k = max(0.0, 1.0 - crack / d) if crack else 1.0
            inner.append((c[0] + (p[0] - c[0]) * k, c[1] + (p[1] - c[1]) * k))
        rings = [(inner, 0.0)] + ([(inner, 0.6), (poly, 1.0)] if crack else [])
        verts.append((c[0], c[1], height(*c)))
        for ring, w in rings:
            for i, p in enumerate(ring):
                nudge = 0.994 if w == 0.6 else 1.0  # the dark ring lies a hair inside, on its own vertices
                x, y = c[0] + (p[0] - c[0]) * nudge, c[1] + (p[1] - c[1]) * nudge
                verts.append((x, y, height(x, y)))
                PAINT[(round(x, 4), round(y, 4))] = max(w, PAINT.get((round(x, 4), round(y, 4)), 0.0))
        for i in range(n):
            j = (i + 1) % n
            faces.append((base, base + 1 + i, base + 1 + j))
            if crack:
                a, b = base + 1 + n, base + 1 + 2 * n
                faces += [(a + i, b + i, b + j), (a + i, b + j, a + j)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    for p in mesh.polygons:
        p.use_smooth = True
        if p.normal.z < 0:
            p.flip()
    mesh.normals_split_custom_set_from_vertices([(0.0, 0.0, 1.0)] * len(verts))
    return scene.link(bpy.data.objects.new(name, mesh))


def color(x, y):
    res = np.empty((len(x), 4))
    for i, (px, py) in enumerate(zip(x, y)):
        s = float(_desert_ground.smooth(0.62, 0.97, reach(px, py)))
        w = min(PAINT.get((round(px, 4), round(py, 4)), 0.0), 1.0) * (1.0 - s)
        shade = 1.0 + 0.05 * math.sin(7.3 * px + 3.1 * py)
        clay = CLAY * shade + (CRACK - CLAY * shade) * (1.0 if w > 0.5 else w)
        c = clay + (_desert_ground.SAND_MEAN - clay) * s
        res[i] = [*(c / _desert_ground.SAND_MEAN / TINT), s]
    return res


TINT = np.array([1.1, 1.35, 2.3])  # manifest colour: clay is bluer than the sand's mean
root = scene.empty(PIECE)
mat = materials.pbr_material(PIECE, materials.srgb("#dcd0b4"), 0.95)
lods = []
for i, (count, crack) in enumerate(((38, 0.024), (20, 0.034), (15, 0.0))):
    o = patch(f"{PIECE}_lod{i}", count, 0 if i == 0 else i, crack)
    o.data.materials.append(mat)
    layer = o.data.uv_layers.new(name="UVMap")
    for loop in o.data.loops:
        co = o.data.vertices[loop.vertex_index].co
        layer.data[loop.index].uv = (0.5 + co.x / 4.0, 0.5 + co.y / 4.0)
    o.parent = root
    lods.append(o)
tris = [geom.tri_count(o) for o in lods]
print(f"{PIECE}: tris per LOD {tris}")
budgets.check(tris, "prop", PIECE)
collider.collider_from(lods[2], "hull", f"{PIECE}_collider").parent = root
bake.make_masks(MASK_SIZE, _desert_ground.SNOW_SAND, _desert_ground.WET_SAND, 0.0, None, str(out / f"{PIECE}.masks.png"))
export.export_glb(root, str(out / f"{PIECE}.glb"))
_desert_ground.add_color0(out / f"{PIECE}.glb", {PIECE: color})
export.write_export_report(str(out / "export-report.json"), root, PIECE, __file__)
bake.write_bake_report(str(out / "bake-report.json"), receiverSignature=bake.receiver_signature([lods[0]]),
                       device="none", samples=0, marginPx=0,
                       channels={"masks": {"size": MASK_SIZE, "colorspace": "linear"}},
                       texelDensityPxPerM=uv.measure_texel_density(lods[0], MASK_SIZE), skipped=True,
                       reason="analytic masks: a flat patch has no occlusion to bake")
