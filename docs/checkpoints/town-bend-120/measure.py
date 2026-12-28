"""Checks the draft tile (handback/town_bend_120.ron) with the pieces' own GLBs, every LOD, in the tile frame: runtime
x, z in metres. Fails when the contract ("Bends") does not hold; writes handback/measures.json.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-bend-120/measure.py"""
import itertools
import json
import math
import pathlib
import re

import bpy
import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
A, RHO = 16 * math.cos(math.radians(30)), 6 * math.sqrt(3)
C = (6.0, RHO)
BAND, LANES, LANE_END = (3.95, 5.15), (4.20, 4.90), 11.6
BODY = 0.28  # hex_play::folk HALF_WIDTH
VARIANTS = {"town_shop": ("town_shop", "town_shop_sage", "town_shop_cream"), "town_house": ("town_house", "town_house_mirror"),
            "town_lamp": ("town_lamp",)}


def load(pid):
    """{LOD: ([(x, y, z)], [(material, triangle)])} of a piece, runtime frame."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(ROOT / f"assets/kit/p1/{pid}/{pid}.glb"))
    bpy.context.view_layer.update()
    out = {}
    for o in bpy.data.objects:
        if o.type == "MESH" and "_lod" in o.name:
            v = [(p.x, p.z, -p.y) for p in (o.matrix_world @ v.co for v in o.data.vertices)]
            names = [m.name.split(".")[0] for m in o.data.materials]
            o.data.calc_loop_triangles()
            out[int(o.name[-1])] = v, [(names[t.material_index], [v[i] for i in t.vertices]) for t in o.data.loop_triangles]
    return out


def turn(p, deg):
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    return p[0] * c - p[1] * s, p[0] * s + p[1] * c


def lateral(p):
    """(distance from the road's centre line, outside positive; length along the nearer arm, 0 on the arc)."""
    for arm in (0, 120):
        x, z = turn(p, -arm)
        if x >= 6:
            return (-z if arm == 0 else z), x
    return math.dist(p[:2], C) - RHO, 0.0


def on_road(q, s):
    """The point `q` outside the centre line, `s` along it from edge 0's border."""
    run, arc = A - 6, RHO * math.pi / 3
    if s <= run:
        return A - s, -q
    if s >= run + arc:
        return turn((s - run - arc + 6, q), 120)
    a = math.radians(270 - math.degrees((s - run) / RHO))
    return C[0] + (RHO + q) * math.cos(a), C[1] + (RHO + q) * math.sin(a)


def border(p):
    return A - max(p[0] * math.cos(math.radians(60 * k)) + p[1] * math.sin(math.radians(60 * k)) for k in range(6))


def hull(pts):
    pts = sorted(set(pts))

    def half(pts):
        o = []
        for q in pts:
            while len(o) > 1 and (o[-1][0] - o[-2][0]) * (q[1] - o[-2][1]) <= (o[-1][1] - o[-2][1]) * (q[0] - o[-2][0]):
                o.pop()
            o.append(q)
        return o[:-1]
    return half(pts) + half(pts[::-1])


def gap(a, b):
    """At least this far apart: the widest gap between two convex outlines square to one of their sides."""
    best = -math.inf
    for one, two in ((a, b), (b, a)):
        for p, q in zip(one, one[1:] + one[:1]):
            d = math.dist(p, q)
            n = ((q[1] - p[1]) / d, (p[0] - q[0]) / d)
            best = max(best, min((r[0] - p[0]) * n[0] + (r[1] - p[1]) * n[1] for r in two))
    return best


def low(values):
    return round(min(values), 3)


tile = (HERE / "handback/town_bend_120.ron").read_text()
heroes = [(m[1], float(m[2]), float(m[3]), float(m[4] or 0), float(m[5])) for m in re.finditer(
    r'\(piece: "(\w+)", at: \(([-\d.]+), ([-\d.]+)\),(?: y: ([\d.]+),)? yaw_deg: ([\d.]+)\)', tile)]
assert len(heroes) == 10
mesh = {pid: load(pid) for v in VARIANTS.values() for pid in v}
out, looks, failed = {"buildings": [], "lamps": []}, [], []


def need(ok, *what):
    if not ok:
        failed.append(what)


for pid, x, z, y0, yaw in heroes:
    placed = {v: [(*(a + b for a, b in zip(turn((s, t), yaw), (x, z))), y + y0, s) for pts, _ in mesh[v].values()
                  for s, y, t in pts] for v in VARIANTS[pid]}
    pts = [p for v in placed.values() for p in v]
    dist = [abs(lateral(p)[0]) for p in pts]
    if pid == "town_lamp":
        foot = [d for d, p in zip(dist, pts) if p[2] < 2.0]
        out["lamps"].append({"at": [x, z], "yaw_deg": yaw, "fromCentreLine": round(abs(lateral((x, z))[0]), 3),
                             "rangeBelow1.8m": [round(min(foot), 3), round(max(foot), 3)],
                             "clearOfBand": round(BAND[0] - max(foot), 3), "clearOfKerbBack": round(min(foot) - 3.25, 3)})
        need(max(foot) < BAND[0] and min(foot) > 3.25 and abs(abs(lateral((x, z))[0]) - 3.62) < 2e-3, "lamp", x, z)
        continue
    wall = [d for d, p in zip(dist, pts) if p[3] <= 0.0]
    row = {"piece": pid, "at": [x, z], "yaw_deg": yaw, "side": "outside" if lateral((x, z))[0] > 0 else "inside",
           "borderClearance": low(map(border, pts)), "nearestToCentreLine": low(dist), "wallToCentreLine": low(wall)}
    need(row["borderClearance"] > 0 and min(dist) >= 5.30 and min(wall) >= 5.65, row)
    out["buildings"].append(row)
    looks.append([hull([p[:2] for p in v]) for v in placed.values()])
out["buildingGaps"] = {f"{i}-{j}": low(gap(a, b) for a in looks[i] for b in looks[j])
                       for i, j in itertools.combinations(range(len(looks)), 2)}
need(min(out["buildingGaps"].values()) > 0.8, "buildings close", out["buildingGaps"])

# The paving: level and whole over the walking band from border to border, on this tile's own pieces.
centre, over, street = load("town_bend_120_center"), load("town_town_edge"), load("town_street_center")
length = 2 * (A - 6) + RHO * math.pi / 3
band = [on_road(side * q, s) for side in (1, -1) for q in np.linspace(*BAND, 13) for s in np.linspace(0.01, length - 0.01, 400)]
out["paving"] = {}
for lod in range(3):
    tris = [[(x, z, y) for x, y, z in t] for m, t in centre[lod][1] if m == "town_paving"]
    tris += [[(*turn((x, z), arm), y) for x, y, z in t] for arm in (0, 120) for _, t in over[lod][1]]
    count, off = np.zeros(len(band), int), 0.0
    px, pz = np.array(band).T
    for a, b, c in tris:
        d = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        if abs(d) < 1e-6:
            continue
        u = ((px - a[0]) * (c[1] - a[1]) - (pz - a[1]) * (c[0] - a[0])) / d
        v = ((b[0] - a[0]) * (pz - a[1]) - (b[1] - a[1]) * (px - a[0])) / d
        hit = (u > 0) & (v > 0) & (u + v < 1)
        count += hit
        if hit.any():
            off = max(off, *(abs(p[2] - 0.20) for p in (a, b, c)))
    bare = [i for i in range(len(band)) if count[i] != 1]
    need(not bare, "band", lod, len(bare), [band[i] for i in bare[:5]])

    def ends(pts):
        return [p for p in pts if p[0] > 11.801 and abs(p[2]) < 5.31
                and (p[0] > 12.999 or math.dist((p[0], abs(p[2])), (11.8, 4.10)) > 1.199)]
    want = ends([p for m, t in street[lod][1] if m == "town_paving" for p in t])
    worst = 0.0
    for arm in (0, 120):
        got = ends([(q[0], p[1], q[1]) for m, t in centre[lod][1] if m == "town_paving" for p in t for q in [turn((p[0], p[2]), -arm)]])
        worst = max(worst, *(min(math.dist(p, q) for q in b) for a, b in ((got, want), (want, got)) for p in a))
    need(worst < 1e-4 and off < 1e-4, "ends", lod, worst, off)
    out["paving"][f"lod{lod}"] = {"bandPoints": len(band), "bandPointsNotPavedOnce": len(bare), "offLevelM": round(off, 7),
                                  "armEndsOffTheStreetsM": round(worst, 7)}

out["lanes"] = {"frame": "tile; outside passes edges 3, 4 and 5, inside edge 1; each runs from edge 0 to edge 2", "lanes": []}
for side, d in itertools.product((1, -1), LANES):
    path = [on_road(side * d, s) for s in np.linspace(A - LANE_END, length - A + LANE_END, 800)]
    name = "outside" if side > 0 else "inside"
    r = RHO + side * d
    lamp = min(math.dist(p, (x, z)) for p in path for pid, x, z, *_ in heroes if pid == "town_lamp") - 0.18 - BODY
    need(lamp > 0, "lamp in lane", name, d)
    out["lanes"]["lanes"].append({
        "side": name, "lane": d, "bodyClearOfLamps": round(lamp, 3), "segments": [
            {"line": [[round(c, 3) for c in on_road(side * d, s)] for s in (A - LANE_END, A - 6)]},
            {"arc": {"centre": [6.0, round(RHO, 3)], "radius": round(r, 3), "fromDeg": 270, "toDeg": 210, "length": round(r * math.pi / 3, 3)}},
            {"line": [[round(c, 3) for c in on_road(side * d, s)] for s in (length - A + 6, length - A + LANE_END)]}]})
print(json.dumps(out, indent=1))
assert not failed, failed
(HERE / "handback/measures.json").write_text(json.dumps(out, indent=1) + "\n")
print("town bend: every measurement holds")
