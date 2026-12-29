"""Measures the hull outlines in hull.json from the staged LOD0 mesh: the waterline is the cut of the hull faces at
z = 0, the rail is the cap's outer edge. Run from the repo root after `make kit-build PIECE=ship_drifter`:

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/ship_drifter/handback/outline.py
"""
import json
import math
import pathlib

import bpy

HERE = pathlib.Path(__file__).resolve().parent
GLB = HERE.parents[3] / "target/kit-stage/ship_drifter/ship_drifter.glb"
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=str(GLB))
bpy.context.view_layer.update()
o = bpy.data.objects["ship_drifter_lod0"]
co = [o.matrix_world @ v.co for v in o.data.vertices]
water, rail = set(), {}
for p in o.data.polygons:
    name = o.data.materials[p.material_index].name
    pts = [co[v] for v in p.vertices]
    if name.endswith(("_hull", "_red")):
        for a, b in zip(pts, pts[1:] + pts[:1]):
            if (a.z < 0) != (b.z < 0):
                c = a.lerp(b, -a.z / (b.z - a.z))
                water.add((round(c.x, 3), round(abs(c.y), 3)))
    if name.endswith("_planks"):
        for c in pts:
            if c.z > 1.3 and abs(c.x) <= 8.1:
                rail[round(c.x, 2)] = max(rail.get(round(c.x, 2), 0), round(abs(c.y), 3))


def hull2(points):
    """Upper convex chain (x, half breadth) of the points, bow to stern."""
    out = []
    for p in sorted(points):
        while len(out) > 1 and (out[-1][0] - out[-2][0]) * (p[1] - out[-2][1]) >= (out[-1][1] - out[-2][1]) * (p[0] - out[-2][0]):
            out.pop()
        out.append(p)
    return [list(p) for p in reversed(out)]


def half(line, x):
    s = sorted(line)
    for (a, b), (c, d) in zip(s, s[1:]):
        if a <= x <= c:
            return b + (d - b) * (x - a) / max(c - a, 1e-9)
    return -1.0


# The convex chain keeps the rudder stock and the keel's own cuts, which lie inside it, out of the line.
xs = sorted(x for x, y in water if y > 0.1)
stern = min(xs)
wl = hull2([w for w in water if w[0] >= stern])
rl = hull2(list(rail.items()))
best = max((hl * hb, hl, hb, off) for off in [k * 0.05 - 1.0 for k in range(31)] for hl in [4 + k * 0.05 for k in range(75)]
           for hb in [1.2 + k * 0.05 for k in range(22)]
           if all(half(wl, off + hl * math.cos(math.pi * k / 60)) - 0.05 >= hb * math.sin(math.pi * k / 60) for k in range(1, 60)))
f = HERE / "hull.json"
doc = json.loads(f.read_text())
doc["outline"] = {"railHalf": rl, "waterlineHalf": wl,
                  "note": "[x, half breadth] from bow to stern, measured on the LOD0 mesh (outline.py); the other side is its mirror. "
                          "Steer by railHalf against quays and ships, by waterlineHalf against shores. This file is the authority: "
                          "geometry.outline in the bake and export reports leaves out the counter's lean at the waterline."
                          " The waterline is the convex outline: at the hollow bow it is up to 0.13 m a side wider than the hull."}
doc["suggestedWaterClipEllipse"] = {"halfLength": round(best[1], 2), "halfBeam": round(best[2], 2), "offset": round(best[3], 2),
                                    "note": "inside the measured waterline by 5 cm. Not needed for looks in still water: the deck is closed and 0.81 m up."}
f.write_text(json.dumps(doc, indent=1) + "\n")
print("OUTLINE", json.dumps(doc["outline"]["waterlineHalf"]), json.dumps(rl), doc["suggestedWaterClipEllipse"])
