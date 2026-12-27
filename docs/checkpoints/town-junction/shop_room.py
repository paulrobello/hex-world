"""Measures town_shop's compressed LOD0..2 and finds where it stands on a junction corner
(docs/kit/town-contract.md, "Junction"). Tile frame of one corner: arms at 0 and 120 degrees, bisector at 60.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-junction/shop_room.py"""
import math
import pathlib

import bpy

ROOT = pathlib.Path(__file__).resolve().parents[3]
A = 16 * math.cos(math.radians(30))
S, C = math.sin(math.radians(60)), math.cos(math.radians(60))
for pid in ("town_shop", "town_house"):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(ROOT / f"assets/kit/p1/{pid}/{pid}.glb"))
    bpy.context.view_layer.update()
    # Prop frame: s toward the street (runtime x), t across (runtime z), h up.
    lods = {o.name: [(p.x, -p.y, p.z) for p in (o.matrix_world @ v.co for v in o.data.vertices)]
            for o in bpy.data.objects if o.type == "MESH"}
    pts = [p for n, v in lods.items() if "collider" not in n for p in v]
    for n, v in sorted(lods.items()):
        print(n, [(round(min(p[i] for p in v), 3), round(max(p[i] for p in v), 3)) for i in range(3)])
    for lo, hi in ((-9, 0.25), (0.25, 2.5), (2.5, 9.9)):
        v = [p for p in pts if lo <= p[2] < hi]
        print(f"  heights {lo}..{hi}:", [(round(min(p[i] for p in v), 3), round(max(p[i] for p in v), 3)) for i in range(2)])
    step = sorted({(round(p[0], 3), round(p[1], 3), round(p[2], 3)) for p in lods[f"{pid}_lod0"] if p[0] > 0.02 and p[2] < 0.3})
    print("  in front of the wall, low:", step)
    # Front wall at radius r on the bisector: s = r - x. Border: hex apothem in every direction.
    def border(r):
        return min(A - max((r - s) * math.cos(math.radians(60 * k)) + t * math.sin(math.radians(60 * k)) for k in range(6))
                   for s, t, _ in pts)

    def axis(r, sel):
        return min((r - s) * S - abs(t) * C for s, t, h in pts if sel(s, h))
    r = 7.6
    while r < 8.8:
        print(f"  wall at {r:.2f}: border {border(r):+.3f}  arm axis: all {axis(r, lambda s, h: True):.3f}"
              f"  s<=0.02 {axis(r, lambda s, h: s <= 0.02):.3f}  low (h<2.5) {axis(r, lambda s, h: h < 2.5):.3f}")
        r += 0.1
