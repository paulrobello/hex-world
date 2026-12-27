"""Measures the draft tile (handback/town_junction.ron) with the pieces' own GLBs, every LOD, in the tile frame:
runtime x, z in metres. Writes handback/measures.json.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-junction/measure.py"""
import json
import math
import pathlib
import re

import bpy

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
A = 16 * math.cos(math.radians(30))
BAND, LANES = (3.95, 5.15), (4.20, 4.90)
BEND = 7.5  # the lanes' common arc centre, from the tile's centre on the corner's bisector
BODY = 0.28  # hex_play::folk HALF_WIDTH


def verts(pid):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(ROOT / f"assets/kit/p1/{pid}/{pid}.glb"))
    bpy.context.view_layer.update()
    return [(p.x, p.z, -p.y) for o in bpy.data.objects if o.type == "MESH" and "_lod" in o.name
            for p in (o.matrix_world @ v.co for v in o.data.vertices)]


def turn(p, deg):
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    return p[0] * c - p[1] * s, p[0] * s + p[1] * c


def arms(p):
    """Distance from the axis of each of the two arms beside the corner p is in, nearer first."""
    out = []
    for k in range(3):
        x, z = turn(p, -120 * k)
        if x > 0:
            out.append(abs(z))
    return sorted(out)


def border(p):
    return A - max(p[0] * math.cos(math.radians(60 * k)) + p[1] * math.sin(math.radians(60 * k)) for k in range(6))


tile = (HERE / "handback/town_junction.ron").read_text()
heroes = [(m[1], float(m[2]), float(m[3]), float(m[5])) for m in re.finditer(
    r'\(piece: "(\w+)", at: \(([-\d.]+), ([-\d.]+)\),(?: y: ([\d.]+),)? yaw_deg: ([\d.]+)\)', tile)]
mesh = {pid: verts(pid) for pid in ("town_shop", "town_lamp")}
out = {"shops": [], "lamps": []}
for pid, x, z, yaw in heroes:
    pts = [(*(a + b for a, b in zip(turn((s, t), yaw), (x, z))), y, s) for s, y, t in mesh[pid]]
    if pid == "town_shop":
        corner = round((yaw + 180) % 360)
        sides = {"threshold": [], "wall": [], "all": []}
        for px, pz, y, s in pts:
            q = turn((px, pz), -(corner - 60))  # the corner between the arms at 0 and 120 degrees
            d = (q[1], q[0] * math.sin(math.radians(60)) + q[1] * 0.5)
            sides["all"].append(d)
            sides["threshold" if s > 0.3 and y < 0.25 else "wall" if s <= 0.03 else "all"].append(d)
        out["shops"].append({
            "at": [x, z], "yaw_deg": yaw, "borderClearance": round(min(border(p) for p in pts), 3),
            **{f"{n}FromPavements": [round(min(d[i] for d in v) - 5.30, 3) for i in (0, 1)] for n, v in sides.items()}})
    else:
        base = [p for p in pts if p[2] < 1.8]
        out["lamps"].append({"at": [x, z], "yaw_deg": yaw, "fromAxis": round(arms((x, z))[0], 3),
                             "axisRangeBelow1.8m": [round(f(arms(p)[0] for p in base), 3) for f in (min, max)],
                             "clearOfBand": round(BAND[0] - max(arms(p)[0] for p in base), 3),
                             "clearOfKerbBack": round(min(arms(p)[0] for p in base) - 3.25, 3)})

# The lanes round the corner between edges 0 and 2 (its bisector points at edge 1).
S, C = math.sin(math.radians(60)), math.cos(math.radians(60))
centre = (BEND * C, BEND * S)
FAN_C, FAN_R = (4.0, 3 + (4 - 3 / math.tan(math.radians(60))) * math.tan(math.radians(60))), 0
FAN_R = FAN_C[1] - 3.25
lanes = []
for d in LANES:
    r = BEND * S - d
    start, a = (11.6, d), (BEND * C, d)
    mirror = lambda p: (p[0] * -C + p[1] * S, p[0] * S + p[1] * C)  # noqa: E731
    path = [(start[0] + (a[0] - start[0]) * i / 200, d) for i in range(200)]
    path += [(centre[0] + r * math.cos(math.radians(270 - 60 * i / 200)), centre[1] + r * math.sin(math.radians(270 - 60 * i / 200))) for i in range(201)]
    path += [mirror(p) for p in path[:200]]
    near = [arms(p)[0] for p in path]
    assert BAND[0] <= min(near) and max(near) <= BAND[1], (d, min(near), max(near))
    kerb = min((p[1] - 3.25) if p[0] >= 4 and arms(p)[0] == p[1] else FAN_R - math.dist(p, FAN_C) for p in path[:301])
    front = min(7.75 - (p[0] * C + p[1] * S) for p in path if abs(p[0] * S - p[1] * C) < 2.82)
    lanes.append({"lane": d, "segments": [
        {"line": [[round(c, 3) for c in p] for p in (start, a)]},
        {"arc": {"centre": [round(c, 3) for c in centre], "radius": round(r, 3), "fromDeg": 270, "toDeg": 210,
                 "length": round(r * math.pi / 3, 3)}},
        {"line": [[round(c, 3) for c in mirror(p)] for p in (a, start)]}],
        "nearerAxisRange": [round(min(near), 3), round(max(near), 3)],
        "bodyClearOfKerbBack": round(kerb - BODY, 3), "bodyClearOfThreshold": round(front - BODY, 3),
        "bodyClearOfLamps": round(min(math.dist(p, tuple(l["at"])) for p in path for l in out["lamps"]) - 0.18 - BODY, 3)})
out["lanes"] = {"frame": "corner between edges 0 and 2; turn by 120 and 240 degrees (x toward z) for the others",
                "lanes": lanes}
(HERE / "handback/measures.json").write_text(json.dumps(out, indent=1) + "\n")
print(json.dumps(out))
