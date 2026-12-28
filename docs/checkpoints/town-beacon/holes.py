"""See-through check of town_beacon's GLB, every LOD: rays from eye level, the play camera and close up. The kit
draws front faces only, so a ray whose first hit is the back of a face looks through a hole. Exits 1 on any.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-beacon/holes.py"""
import math
import pathlib
import random

import bmesh
import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

GLB = pathlib.Path(__file__).resolve().parents[3] / "assets/kit/p1/town_beacon/town_beacon.glb"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(GLB))
bad = 0
for lod in range(3):
    bm = bmesh.new()
    bm.from_mesh(bpy.data.objects[f"town_beacon_lod{lod}"].data)
    bm.normal_update()
    tree = BVHTree.FromBMesh(bm)
    rng, holes, hits = random.Random(1), [], 0
    for _ in range(60000):
        a, d = rng.uniform(0, math.tau), rng.choice((0.5, 1.5, 4.0, 25.0))
        eye = Vector((d * math.cos(a), d * math.sin(a), rng.choice((0.4, 1.7, 2.2, 3.5, 2.6 + d))))
        to = Vector((rng.uniform(-0.16, 0.16), rng.uniform(-0.16, 0.16), rng.uniform(0.0, 2.6)))
        ray = (to - eye).normalized()
        hit, n, _, _ = tree.ray_cast(eye, ray)
        if hit is None or hit.z < 0:
            continue
        hits += 1
        if n.dot(ray) > 1e-4:
            holes.append(tuple(round(c, 3) for c in hit))
    bad += len(holes)
    print(f"HOLES lod{lod}: {len(holes)} of {hits} rays", holes[:5])
raise SystemExit(1 if bad else 0)
