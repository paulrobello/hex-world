"""See-through check of the town variants (docs/checkpoints/town-buildings/holes.py, run on them): rays from eye level, the play camera's heights and close up,
toward points all over each LOD. The kit draws front faces only, so a ray that meets the back of a face
first goes on to the next front face; it looks through a hole when there is none, or when it is more than
0.3 m further on. Prints each LOD's holes by place and fails above LIMIT of LOD0's rays: what is left there
is the 3 cm of verge cap that stands over the tile courses, whose back is rightly not drawn. LOD1 and LOD2
draw from 150 and 400 m, where a brace without its sides is under a pixel deep. The shop's paler slates (`slate_light`) are left out:
they lie 5 mm over the course beneath, so only that edge can show.
  "$BLENDER" -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-variants/holes.py"""
import collections
import importlib
import math
import pathlib
import random
import sys

R = pathlib.Path(__file__).resolve().parents[3] / "scripts/blender"
sys.path[:0] = [str(R), str(R / "kit")]

import bmesh  # noqa: E402
from mathutils import Vector  # noqa: E402
from mathutils.bvhtree import BVHTree  # noqa: E402

import _town_buildings as t  # noqa: E402

LIMIT = 0.0005
bad = False
for piece in ("town_house_mirror", "town_shop_sage", "town_shop_cream"):
    mod = importlib.import_module(piece)
    for lod in range(3):
        m = mod.build(lod, t.Mesh(list(mod.LOOKS)), {k: k for k in mod.LOOKS})
        bmesh.ops.triangulate(m.bm, faces=m.bm.faces)
        pale = [f for f in m.bm.faces if m.slots[f.material_index] == "slate_light"]
        bmesh.ops.delete(m.bm, geom=pale, context="FACES")
        m.bm.normal_update()
        m.bm.faces.ensure_lookup_table()
        tree = BVHTree.FromBMesh(m.bm)
        rng = random.Random(1)
        tris = [([v.co.copy() for v in f.verts], f.calc_area()) for f in m.bm.faces]
        found, rays = collections.Counter(), 0
        for _ in range(400):
            a, d = rng.uniform(0, 2 * math.pi), rng.choice((2.0, 4.0, 9.0, 25.0))
            eye = Vector((-2.7 + (2.9 + d) * math.cos(a), (3.4 + d) * math.sin(a), rng.choice((0.9, 1.7, 1.7, 4.0, 6.0 + d))))
            for tri, _area in rng.choices(tris, k=500):
                u, v = sorted((rng.random(), rng.random()))
                p = tri[0] * u + tri[1] * (v - u) + tri[2] * (1 - v)
                ray = (p - eye).normalized()
                hit, n, i, _dist = tree.ray_cast(eye, ray)
                rays += 1
                if hit is None or n.dot(ray) <= 1e-4 or hit.z < -0.02:
                    continue
                q = hit
                while q is not None and n.dot(ray) > 1e-4:
                    q, n, _, _ = tree.ray_cast(q + ray * 1e-4, ray)
                if q is None or (q - hit).length > 0.3:
                    found[(m.slots[m.bm.faces[i].material_index], *(round(c * 5) / 5 for c in hit))] += 1
        n = sum(found.values())
        bad |= lod == 0 and n > LIMIT * rays
        print(f"HOLES {piece} lod{lod}: {n} of {rays} rays", dict(collections.Counter(k[0] for k in found.elements())), found.most_common(12))
if bad:
    raise SystemExit(1)
