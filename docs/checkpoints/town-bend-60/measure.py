"""Checks the tile handback/town_bend_60.ron with the pieces' own GLBs, every LOD, and writes handback/measures.json. Fails
when the walking band is not clear, a building leaves the tile or comes near another, or an arm's end is not the
street's. Runtime frame: x, z in metres, arms at 0 and 60 degrees.

    blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/town-bend-60/measure.py [-- --stage]"""
import json
import math
import pathlib
import re
import sys

import bpy

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
STAGE = "--stage" in sys.argv
A = 16 * math.cos(math.radians(30))
RHO = 6 * math.tan(math.radians(30))
C = (6.0, RHO)
BAND, LANES, BODY, TOP, HEAD = (3.95, 5.15), (4.20, 4.90), 0.28, 0.20, 2.10
TURN = 5.25  # the inside lanes' centre, from both arms' axes
BEND = "town_bend_60_center"


def load(pid):
    """{lod: [((x, z, y) * 3, slot)]} of a piece."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    glb = ROOT / (f"target/kit-stage/{pid}/{pid}.glb" if STAGE and pid == BEND else f"assets/kit/p1/{pid}/{pid}.glb")
    bpy.ops.import_scene.gltf(filepath=str(glb))
    bpy.context.view_layer.update()
    out = {}
    for i in range(3):
        o = bpy.data.objects[f"{pid}_lod{i}"]
        v = [o.matrix_world @ x.co for x in o.data.vertices]
        out[i] = [(tuple((v[j].x, -v[j].y, v[j].z) for j in p.vertices), o.data.materials[p.material_index].name.split(".")[0])
                  for p in o.data.polygons]
    return out


def turn(p, deg):
    c, s = math.cos(math.radians(deg)), math.sin(math.radians(deg))
    return (p[0] * c - p[1] * s, p[0] * s + p[1] * c, *p[2:])


def border(p):
    return A - max(p[0] * math.cos(math.radians(60 * k)) + p[1] * math.sin(math.radians(60 * k)) for k in range(6))


def arms(p):
    """(along, off) each arm, the off side positive toward the other arm."""
    q = turn(p, -60)
    return (p[0], p[1]), (q[0], -q[1])


def inside(p):
    """On the inner side of the bend: between the arms, past the road."""
    (_, a), (_, b) = arms(p)
    return a > 0 and b > 0 and p[0] * math.cos(math.radians(30)) + p[1] * 0.5 > 5.5


def road(p):
    """Distance from the road's centre line, arms and arc; on the inside from the nearer arm's axis (the contract's)."""
    near = [math.hypot(max(6 - s, 0), d) for s, d in arms(p)]
    if inside(p):
        return min(abs(d) for _, d in arms(p))
    d = (p[0] - C[0], p[1] - C[1])
    if 150 <= math.degrees(math.atan2(d[1], d[0])) % 360 <= 270:
        near.append(abs(math.hypot(*d) - RHO))
    return min(near)


def hull(pts):
    pts = sorted({(round(p[0], 4), round(p[1], 4)) for p in pts})
    out = []
    for seq in (pts, pts[::-1]):
        h = []
        for p in seq:
            while len(h) > 1 and (h[-1][0] - h[-2][0]) * (p[1] - h[-2][1]) - (h[-1][1] - h[-2][1]) * (p[0] - h[-2][0]) <= 0:
                h.pop()
            h.append(p)
        out += h[:-1]
    return out


def apart(a, b):
    """The gap between two convex plans, at least."""
    best = -9.0
    for h, o in ((a, b), (b, a)):
        for p, q in zip(h, h[1:] + h[:1]):
            n = (q[1] - p[1], p[0] - q[0])
            best = max(best, min((v[0] - p[0]) * n[0] + (v[1] - p[1]) * n[1] for v in o) / math.hypot(*n))
    return best


def subdivide(tri, step=0.1):
    """Points over a triangle, so that a face crossing the band counts and not only its corners."""
    n = max(1, math.ceil(max(math.dist(tri[i], tri[i - 1]) for i in range(3)) / step))
    return [tuple((tri[0][k] * i + tri[1][k] * j + tri[2][k] * (n - i - j)) / n for k in range(3))
            for i in range(n + 1) for j in range(n + 1 - i)]


def lane_outside(d):
    """Along arm 0 in from 11.6, round the arc, out along arm 1."""
    r = RHO + d
    pts = [(11.6 - 5.6 * i / 200, -d) for i in range(200)]
    pts += [(C[0] + r * math.cos(math.radians(270 - 120 * i / 400)), C[1] + r * math.sin(math.radians(270 - 120 * i / 400))) for i in range(401)]
    return pts + [mirror(p) for p in pts[199::-1]]


def mirror(p):
    q = turn((p[0], p[1]), -30)
    return turn((q[0], -q[1]), 30)


def lane_inside(d):
    """In along arm 0 from 11.6, round the centre TURN from both axes, out along arm 1."""
    r, foot = TURN - d, TURN / math.tan(math.radians(30))
    pts = [(11.6 - (11.6 - foot) * i / 200, d) for i in range(200)]
    pts += [(foot + r * math.cos(math.radians(270 - 120 * i / 200)), TURN + r * math.sin(math.radians(270 - 120 * i / 200))) for i in range(201)]
    return pts + [mirror(p) for p in pts[199::-1]]


tile = (HERE / "handback/town_bend_60.ron").read_text()
heroes = [(m[1], float(m[2]), float(m[3]), float(m[4] or 0), float(m[5])) for m in re.finditer(
    r'\(piece: "(\w+)", at: \(([-\d.]+), ([-\d.]+)\),(?: y: ([\d.]+),)? yaw_deg: ([\d.]+)\)', tile)]
variants = {"town_house": ("town_house", "town_house_mirror"), "town_shop": ("town_shop", "town_shop_sage", "town_shop_cream"),
            "town_lamp": ("town_lamp",)}
mesh = {v: load(v) for vs in variants.values() for v in vs}
errors, out = [], {"buildings": [], "lamps": []}


def need(ok, *what):
    if not ok:
        errors.append(" ".join(map(str, what)))


# --- buildings and lamps ---------------------------------------------------------------------------------
plans, obstacles = [], []
for pid, x, z, y, yaw in heroes:
    pts, solid = [], []
    for v in variants[pid]:
        for tris in mesh[v].values():
            for t, _ in tris:
                w = [(*(a + b for a, b in zip(turn(p[:2], yaw), (x, z))), p[2] + y, p[0]) for p in t]
                pts += w
                if min(p[2] for p in w) < TOP + HEAD and max(p[2] for p in w) > TOP + 0.02:
                    solid += [p for p in subdivide([p[:3] for p in w]) if TOP + 0.02 < p[2] < TOP + HEAD]
    obstacles.append((pid, solid))
    band = [p for p in solid if BAND[0] < road(p) < BAND[1]]
    need(not band, pid, (x, z), "stands in the walking band at", band[:1])
    if pid == "town_lamp":
        off = [road(p) for p in solid]
        out["lamps"].append({"at": [x, z], "yaw_deg": yaw, "fromCentreLine": round(road((x, z)), 3),
                             "clearOfBand": round(BAND[0] - max(off), 3), "clearOfKerbBack": round(min(off) - 3.25, 3)})
        need(min(off) > 3.25, "lamp", (x, z), "over the kerb", min(off))
        continue
    plans.append(hull(pts))
    row = {"piece": pid, "at": [x, z], "yaw_deg": yaw, "border": round(min(map(border, pts)), 3),
           "roadToAnyPart": round(min(map(road, pts)), 3), "roadToWall": round(min(road(p) for p in pts if p[3] <= 0.0), 3)}
    out["buildings"].append(row)
    need(row["border"] > 0.05, pid, (x, z), "leaves the tile", row["border"])
    need(row["roadToAnyPart"] >= 5.30, pid, (x, z), "is over the pavement", row["roadToAnyPart"])
    need(row["roadToWall"] >= 5.65, pid, (x, z), "wall is near the road", row["roadToWall"])
out["buildingGaps"] = [round(apart(a, b), 3) for i, a in enumerate(plans) for b in plans[i + 1:]]
need(min(out["buildingGaps"]) > 1.0, "buildings are close", out["buildingGaps"])

# --- the lanes -------------------------------------------------------------------------------------------
bend, street, over = load(BEND), load("town_street_center"), load("town_town_edge")


def paved(lod, x, z):
    n = 0
    for t, slot in tops[lod]:
        (ax, az, _), (bx, bz, _), (cx, cz, _) = t
        d = (bx - ax) * (cz - az) - (bz - az) * (cx - ax)
        s = ((bx - x) * (cz - z) - (bz - z) * (cx - x)) / d
        u = ((cx - x) * (az - z) - (cz - z) * (ax - x)) / d
        n += min(s, u, 1 - s - u) >= -1e-6
    return n


tops = {lod: [(t, s) for t, s in tris if s == "town_paving" and all(abs(p[2] - TOP) < 1e-4 for p in t)
              and abs((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0])) > 1e-9]
        for lod, tris in bend.items()}
out["lanes"] = {"frame": "runtime tile frame, edge 0 along +x, edge 1 at 60 degrees (x toward z); angles x toward z",
                "outside": [], "inside": []}
for side, lane in (("outside", lane_outside), ("inside", lane_inside)):
    for d in LANES:
        path = lane(d)
        off = [road(p) for p in path]
        need(min(off) > BAND[0] and max(off) < BAND[1], side, d, "leaves the band", min(off), max(off))
        clear = min(math.dist(p, q[:2]) for p in path[::4] for _, solid in obstacles for q in solid) - BODY
        ring = [(p[0] + BODY * math.cos(math.radians(30 * k)), p[1] + BODY * math.sin(math.radians(30 * k))) for p in path[::8] for k in range(12)]
        for lod in range(3):
            missing = [p for p in ring if not paved(lod, *p)]
            need(not missing, side, d, "LOD", lod, "body off the paving at", missing[:1])
        need(clear > 0.05, side, d, "body touches something", clear)
        c, r = (C, RHO + d) if side == "outside" else ((TURN / math.tan(math.radians(30)), TURN), TURN - d)
        a = (c[0], -d if side == "outside" else d)
        out["lanes"][side].append({
            "lane": d, "segments": [{"line": [[11.6, round(a[1], 4)], [round(q, 4) for q in a]]},
                                    {"arc": {"centre": [round(q, 4) for q in c], "radius": round(r, 4), "fromDeg": 270, "toDeg": 150,
                                             "length": round(r * math.radians(120), 4)}},
                                    {"line": [[round(q, 4) for q in mirror(p)] for p in (a, (11.6, a[1]))]}],
            "fromCentreLineOrNearerAxis": [round(min(off), 3), round(max(off), 3)], "bodyClearOfObstacles": round(clear, 3)})


# --- the arm ends ----------------------------------------------------------------------------------------
def ends(tris, deg):
    out = []
    for t, slot in tris:
        if slot != "town_paving":
            continue
        for p in t:
            q = turn(p, deg)
            r = math.hypot(q[0] - 11.8, abs(q[1]) - 4.10)
            if q[0] > 11.8 + 1e-3 and abs(q[1]) < 5.31 and (q[0] > 13 - 1e-3 or r > 1.2 - 1e-3):
                out.append(q)
    return out


worst = 0.0
for lod in range(3):
    want = ends(street[lod], 0)
    for deg in (0, -60):
        own = ends(bend[lod], deg)
        for a, b in ((own, want), (want, own)):
            worst = max(worst, max(min(math.dist(p, q) for q in b) for p in a))
need(worst < 1e-4, "arm ends", worst)
out["armEndsOffTheStreetsM"] = round(worst, 7)
# The overlays of the two arms lie either side of the inner bisector.
gap = min(2 * abs(turn(p, -30)[1]) for tris in (over[0], bend[0]) for t, s in tris if s == "town_paving" for p in t
          if p[1] > 0 and p[0] > 11.79 and arms(p)[0][1] < 5.31)
need(gap > 2.6, "the arms' ends near the hex corner", gap)
out["innerEndsApartM"] = round(gap, 3)
out["errors"] = errors
(HERE / "handback/measures.json").write_text(json.dumps(out, indent=1) + "\n")
print("RESULT", json.dumps({k: v for k, v in out.items() if k != "lanes"}))
print("LANES", json.dumps([{k: v for k, v in r.items() if k != "segments"} for s in ("outside", "inside") for r in out["lanes"][s]]))
assert not errors, errors
