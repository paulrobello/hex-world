"""Heights of the walking surface along the two crossing lanes (x = -0.75 and 0.75, |z| from 0 to 4.2), read off the
shipped GLB in every LOD, beside the formula handed back. Writes handback/lane-heights.json and fails if they part.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-crossing/measure.py -- [--stage]"""
import json
import pathlib
import sys

import bpy
from mathutils import Vector

ROOT = pathlib.Path(__file__).resolve().parents[3]
ID = "town_crossing_center"
STAGE = "--stage" in sys.argv
glb = ROOT / (f"target/kit-stage/{ID}/{ID}.glb" if STAGE else f"assets/kit/p1/{ID}/{ID}.glb")


def height(t):
    if t < 3.0:
        h = 0.110 - t / 150 if t < 1.5 else 0.100 - (t - 1.5) / 75
        return h + (0.005 if any(abs(t - c) < 0.25 for c in (0.5, 1.5, 2.5)) else 0.0)
    return 0.100 if t < 3.25 else min(0.200, 0.100 + (t - 3.25) / 6.5)


bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(glb))
bpy.context.view_layer.update()
rows, worst = [], 0.0
for lod in range(3):
    o = bpy.data.objects[f"{ID}_lod{lod}"]
    inv = o.matrix_world.inverted()
    for x in (-0.75, 0.75):
        for side in (1, -1):
            for i in range(421):
                t = 0.01 * i + (0.0005 if i < 420 else -0.0005)
                hit, at, *_ = o.ray_cast(inv @ Vector((x, -side * t, 5.0)), inv.to_3x3() @ Vector((0, 0, -1)))
                assert hit, (lod, x, side * t)
                h = (o.matrix_world @ at).z
                worst = max(worst, abs(h - height(t)))
                if lod == 0 and x < 0 and side == 1 and i % 10 == 0:
                    rows.append([round(0.01 * i, 2), round(h, 4)])
print("worst difference from the formula", worst)
assert worst < 2e-4, worst
(pathlib.Path(__file__).parent / "handback/lane-heights.json").write_text(json.dumps(
    {"lanes": "x = -0.75 and 0.75, both sides, all LODs", "columns": ["|z|", "y"], "worstOffFormulaM": round(worst, 6),
     "rows": rows}, indent=1) + "\n")
