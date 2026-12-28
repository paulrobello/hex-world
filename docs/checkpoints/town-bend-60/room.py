"""Room on the sharp town bend, measured before modelling (docs/kit/town-contract.md, "Bends"), from the pieces' own
GLBs. Blender frame, metres: arm 0 along +x, arm 1 turned -60 degrees, the inside between them. Writes
handback/room.json.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-bend-60/room.py"""
import json
import math
import pathlib

import bpy

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
A = 16 * math.cos(math.radians(30))
S, C30 = 0.5, math.cos(math.radians(30))
RHO = 6 * math.tan(math.radians(30))
C = (6.0, -RHO)  # the bend's arc centre
BACK, BAND, BODY = 5.30, (3.95, 5.15), 0.28


def verts(pid, lods=(0, 1, 2)):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(ROOT / f"assets/kit/p1/{pid}/{pid}.glb"))
    bpy.context.view_layer.update()
    return [tuple(o.matrix_world @ v.co) for i in lods for o in bpy.data.objects
            if o.type == "MESH" and o.name == f"{pid}_lod{i}" for v in o.data.vertices]


def turn(p, deg):
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    return p[0] * c - p[1] * s, p[0] * s + p[1] * c


def bis(p):
    """(along the inner bisector, across it)."""
    return p[0] * C30 - p[1] * S, p[0] * S + p[1] * C30


def border(p):
    return A - max(p[0] * math.cos(math.radians(60 * k)) + p[1] * math.sin(math.radians(60 * k)) for k in range(6))


def road(p):
    """Distance from the road's centre line: the two arms beyond the joints and the arc between."""
    best = []
    for q in (p, (lambda t: (t[0], -t[1]))(turn(p, 60))):
        best.append(math.hypot(max(6 - q[0], 0), q[1]))
    d = (p[0] - C[0], p[1] - C[1])
    if 90 <= math.degrees(math.atan2(d[1], d[0])) % 360 <= 210:
        best.append(abs(math.hypot(*d) - RHO))
    return min(best)


out = {}
# --- the shared hex corner: each arm's own end and overlay vertices, against the other arm's --------------
end = [p for p in verts("town_street_center") if p[0] > 9.18 and p[1] < -3.2 and p[2] > -0.33 and abs(p[1]) < 5.31]
over = [p for p in verts("town_town_edge") if p[1] < 0]
across = lambda a: min(bis(p)[1] for p in a if p[0] > 11.79)  # noqa: E731
# Each arm's paving lies wholly on its own side of the bisector, so twice the least distance to it is the gap.
out["cornerGap"] = {"endToEnd": round(2 * across(end), 3), "overlayToOverlay": round(2 * across(over), 3)}
# --- the road's kerb back on the inside ------------------------------------------------------------------
bed = [p for p in verts("road_bend_60_center") if abs(p[2] - 0.20) < 1e-4]
inner = [p for p in bed if math.dist(p[:2], C) < 0.3]
out["insideKerbBack"] = {"onBisector": round(min(bis(p)[0] for p in inner), 4), "contract": 6.5,
                         "radiusAboutC": [round(f(math.dist(p[:2], C) for p in inner), 4) for f in (min, max)]}
# --- lanes on the sharp inside ---------------------------------------------------------------------------
# On the bisector a point r from the tile's centre is r / 2 from both axes. An arc of radius R tangent to two lanes d from
# the axes turns about the point 2 (d + R) out and passes d + R / 2 from the axes.
def back_room(q, shape, size):
    """How far q is inside the pavement's back: the two lines, their corner as it is, rounded or cut square."""
    b, t = q[0], abs(q[1])
    d = BACK - (b * S - t * C30)
    if shape == "round":  # a fillet of radius `size`
        c = 2 * (BACK + size)
        if d < size and math.degrees(math.atan2(t, c - b)) < 60:
            return math.hypot(b - c, t) - size
    if shape == "cut":
        return max(d, size - b)
    return d


def extra(shape, size):
    if shape == "round":
        return size ** 2 * (1 / math.tan(math.radians(30)) - math.radians(60))
    return (size - 2 * BACK) ** 2 * math.tan(math.radians(30)) if shape == "cut" else 0.0


rows = []
for name, shift, r_shop, shape, size in (
        ("contract as written: radius 1.0, backs meet at 10.6", 0, 1.0, "", 0),
        ("O1 radius 0.35, backs meet at 10.6", 0, 0.35, "", 0),
        ("O2 radius 0.5, backs meet at 10.6", 0, 0.5, "", 0),
        ("O3 radius 1.0, the back's corner rounded, radius 0.6", 0, 1.0, "round", 0.6),
        ("O4 radius 1.0, the back's corner cut square at 11.3", 0, 1.0, "cut", 11.3),
        ("O5 radius 1.0, backs meet at 10.6, both lanes 0.38 nearer the kerb", 0.38, 1.0, "", 0)):
    depth = 4.9 - shift + r_shop
    row = {"option": name, "arcsStartAlongArm": round(depth / math.tan(math.radians(30)), 3)}
    for lane in (4.2, 4.9):
        r = depth - (lane - shift)
        pts = [(2 * depth - r * math.cos(math.radians(a / 4)), r * math.sin(math.radians(a / 4))) for a in range(-240, 241)]
        axis = [b * S - abs(t) * C30 for b, t in pts]
        ring = [(b + BODY * math.cos(math.radians(5 * k)), t + BODY * math.sin(math.radians(5 * k))) for b, t in pts for k in range(72)]
        row[f"lane{lane}"] = {"radius": round(r, 2), "fromNearerAxis": [round(min(axis), 3), round(max(axis), 3)],
                              "inBand": BAND[0] - 1e-9 <= min(axis) and max(axis) <= BAND[1] + 1e-9,
                              "bodyToBack": round(min(back_room(q, shape, size) for q in ring), 3),
                              "bodyToKerbBack": round(min(q[0] * S - abs(q[1]) * C30 for q in ring) - 3.25, 3)}
    row["extraPavingM2"] = round(extra(shape, size), 3)
    rows.append(row)
out["insideLanes"] = rows
# --- buildings outside the bend: where a front wall 5.65 from the centre line leaves the footprint in the tile ---
mesh = {}
for pid in ("town_shop", "town_house"):
    v = verts(pid)
    mesh[pid] = [(p[0], p[1], p[2]) for p in v]


def place(s, off):
    """Point and yaw of a front `off` from the centre line, `s` along it from the bend's middle toward arm 0."""
    half = RHO * math.radians(60)
    a = min(abs(s), half) / RHO
    th = 150 - math.degrees(a) * (1 if s > 0 else -1)
    r = RHO + off
    p = (C[0] + r * math.cos(math.radians(th)), C[1] + r * math.sin(math.radians(th)))
    if abs(s) > half:
        d = turn((1, 0), 0 if s > 0 else -60)
        p = (p[0] + d[0] * (abs(s) - half), p[1] + d[1] * (abs(s) - half))
    return p, th + 180


def world(pid, s, off=5.655):
    p, yaw = place(s, off)
    return [(*(a + b for a, b in zip(turn(q[:2], yaw), p)), q[2], q[0]) for q in mesh[pid]], p, yaw


fits = {}
for pid in mesh:
    ok = []
    for i in range(0, 60):
        s = 0.2 * i
        pts, _, _ = world(pid, s)
        if min(border(p) for p in pts) > 0.1 and min(road(p) for p in pts) >= 5.30:
            ok.append(round(s, 1))
    pts, p, yaw = world(pid, 0)
    fits[pid] = {"alongFromMiddle": [min(ok), max(ok)] if ok else None, "tries": len(ok),
                 "atMiddle": {"border": round(min(border(q) for q in pts), 3), "road": round(min(road(q) for q in pts), 3)}}
out["outsideFronts"] = fits


# A house in the middle and a shop towards each arm: gaps between their plans, and room to the border and the road.
def hull(pts):
    pts = sorted({(round(p[0], 4), round(p[1], 4)) for p in pts})
    side = []
    for seq in (pts, pts[::-1]):
        h = []
        for p in seq:
            while len(h) > 1 and (h[-1][0] - h[-2][0]) * (p[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (p[0] - h[-2][0]) <= 0:
                h.pop()
            h.append(p)
        side += h[:-1]
    return side


def apart(a, b):
    """Largest gap between two convex plans along any edge normal (a lower bound of their distance)."""
    best = -9.0
    for h, o in ((a, b), (b, a)):
        for p, q in zip(h, h[1:] + h[:1]):
            n = (q[1] - p[1], p[0] - q[0])
            k = math.hypot(*n)
            best = max(best, min((v[0] - p[0]) * n[0] + (v[1] - p[1]) * n[1] for v in o) / k)
    return best


rows3 = []
for s3 in (2.6, 2.8, 3.0, 3.2, 3.4):
    h = world("town_house", 0)[0]
    sides = [world("town_shop", k * s3)[0] for k in (1, -1)]
    rows3.append({"shopsAt": s3, "gapToHouse": [round(apart(hull(h), hull(x)), 3) for x in sides],
                  "border": round(min(border(p) for x in (h, *sides) for p in x), 3),
                  "road": round(min(road(p) for x in (h, *sides) for p in x), 3)})
out["threeBuildings"] = rows3
(HERE / "handback/room.json").write_text(json.dumps(out, indent=1) + "\n")
print(json.dumps(out, indent=1))
