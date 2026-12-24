"""The volcano's walker obstacle for `data/pieces.ron`'s `footprint_obstacles`: the outermost visible rock
along each 5-degree bearing from the pivot on the staged LOD0 (rays from above, 0.05 m apart), as convex
fans from the pivot in the tile frame (runtime x, z; Blender y = -z), as massif_granite's walk_parts.py.

Run (from the repo root, after make kit-build PIECE=volcano):
  "$BLENDER" -b --factory-startup --python-exit-code 1 -P docs/checkpoints/volcano/walk_parts.py -- \
      target/kit-stage/volcano/volcano.glb <out file>
"""

import math
import pathlib
import sys

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

GLB, OUT = sys.argv[sys.argv.index("--") + 1 :][:2]
N = 72

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=GLB)
obj = bpy.data.objects["volcano_lod0"]
me = obj.data
rock = [me.materials[p.material_index].name.split(".")[0] == "volcano_rock" for p in me.polygons]
bvh = BVHTree.FromPolygons([obj.matrix_world @ v.co for v in me.vertices], [list(p.vertices) for p in me.polygons])


def is_rock(x, z):
    hit = bvh.ray_cast(Vector((x, -z, 60.0)), Vector((0.0, 0.0, -1.0)))
    return hit[0] is not None and rock[hit[2]]


pts = []
for k in range(N):
    a = 2.0 * math.pi * k / N
    r = 38.0
    while not is_rock(r * math.cos(a), r * math.sin(a)):
        r -= 0.05
    pts.append((r * math.cos(a), r * math.sin(a)))


def cross(o, a, b):
    return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])


def convex(poly):
    m = len(poly)
    s = [cross(poly[i], poly[(i + 1) % m], poly[(i + 2) % m]) for i in range(m)]
    return all(v >= -1e-6 for v in s)


parts, done = [], 0
start = min(range(N), key=lambda k: math.hypot(*pts[k]))
while done < N:
    k = start + done
    chain = [pts[k % N], pts[(k + 1) % N]]
    j = 1
    while done + j < N and convex([(0.0, 0.0), *chain, pts[(k + j + 1) % N]]):
        chain.append(pts[(k + j + 1) % N])
        j += 1
    parts.append([(0.0, 0.0), *chain])
    done += j
star = 0.5 * abs(sum(pts[i][0] * pts[(i + 1) % N][1] - pts[(i + 1) % N][0] * pts[i][1] for i in range(N)))
radii = [math.hypot(*p) for p in pts]
rows = ["                [" + ", ".join(f"({x:.2f}, {z:.2f})" for x, z in p) + "]," for p in parts]
pathlib.Path(OUT).write_text("\n".join(rows) + "\n")
print(f"volcano walk parts: {len(parts)} convex fans, {star:.0f} m2, foot {min(radii):.2f} to {max(radii):.2f} m")
