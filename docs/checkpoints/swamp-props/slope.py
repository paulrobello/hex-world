"""The steepest even slope (m per m) each swamp prop can stand on before daylight shows under it. The scatter
seats a piece at the lowest ground under its centre and a hexagon of points 0.3 m out
(`scatter::layout::stand`), so on a slope s the ground at a distance d downhill lies s * (d - 0.26) below that
seat. Two readings per piece, from the staged GLBs at scale 1:
- open: its open lower edges (a trunk's root skirt, a tube's cut end), which show the inside when they lift;
- rests: for each direction, the slope at which the piece's own underside leaves the ground at the last place it
  touches it on the downhill side. A log or a root that arches is judged on where it goes into the ground.
The sedge is judged on its solid body alone: its blades may hang.
The log has a limit along its length, read at its two ends.
The limit is the smaller. From the repo root, after kit-build: python3 docs/checkpoints/swamp-props/slope.py"""
import json
import math
import pathlib
import struct

STAGE = pathlib.Path("target/kit-stage")
SEAT = 0.3 * math.cos(math.radians(30))  # the hexagon's least reach in any direction
PIECES = ("dead_tree", "dead_tree_broken", "stump_hollow", "log_mossy", "sedge_swamp", "roots_bare")


def triangles(piece: str, lod: int) -> list:
    data = (STAGE / piece / f"{piece}.glb").read_bytes()
    n = struct.unpack_from("<I", data, 12)[0]
    j, base = json.loads(data[20:20 + n]), 28 + n

    def read(i: int, w: int, f: str) -> list:
        a = j["accessors"][i]
        v = j["bufferViews"][a["bufferView"]]
        at = base + v.get("byteOffset", 0) + a.get("byteOffset", 0)
        flat = struct.unpack_from(f"<{a['count'] * w}{f}", data, at)
        return [flat[k:k + w] for k in range(0, len(flat), w)]

    out = []
    for p in next(m for m in j["meshes"] if m["name"] == f"{piece}_lod{lod}")["primitives"]:
        pos = read(p["attributes"]["POSITION"], 3, "f")
        kind = {5123: "H", 5125: "I"}[j["accessors"][p["indices"]]["componentType"]]
        idx = [i[0] for i in read(p["indices"], 1, kind)]
        out += [[tuple(round(c, 4) for c in pos[i]) for i in idx[k:k + 3]] for k in range(0, len(idx), 3)]
    return out


def open_edges(tris: list, within: float) -> float:
    edges: dict = {}
    for t in tris:
        for a, b in zip(t, t[1:] + t[:1]):
            edges[frozenset((a, b))] = edges.get(frozenset((a, b)), 0) + 1
    ends = {p for e, count in edges.items() if count == 1 and len(e) == 2 for p in e}
    low = {p for p in ends if p[1] < 0 and math.hypot(p[0], p[2]) < within}
    return min((-p[1] / (math.hypot(p[0], p[2]) - SEAT) for p in low if math.hypot(p[0], p[2]) > SEAT + 0.05), default=9.0)


def rests(tris: list) -> float:
    """Over 24 downhill directions: the deepest the piece goes below ground beyond the seat, as a slope."""
    worst = 9.0
    pts = {p for t in tris for p in t if p[1] < 0}
    for k in range(24):
        d = (math.cos(2 * math.pi * k / 24), math.sin(2 * math.pi * k / 24))
        far = [(p[0] * d[0] + p[2] * d[1], -p[1]) for p in pts]
        far = [(x, y) for x, y in far if x > SEAT + 0.05]
        if far:
            worst = min(worst, max(y / (x - SEAT) for x, y in far))
    return worst


def log_ends(tris: list) -> list[float]:
    """The slope along a log at which the underside of its -x and +x end leaves the ground."""
    pts = {p for t in tris for p in t}
    out = []
    for sign in (-1, 1):
        tip = max(p[0] * sign for p in pts)
        x, y = min(((p[0] * sign, p[1]) for p in pts if p[0] * sign > tip - 0.45), key=lambda q: q[1])
        out.append(round(-y / (x - SEAT), 2))
    return out


for piece in PIECES:
    lods = [triangles(piece, i) for i in range(3)]
    sedge = piece == "sedge_swamp"
    rows = [(round(open_edges(t, 0.5 if sedge else 9.0), 2), 9.0 if sedge else round(rests(t), 2)) for t in lods]
    if piece == "log_mossy":
        ends = [log_ends(t) for t in lods]
        print(f"{piece}: limit {min(map(min, ends))} along its length  (-x end, +x end) per LOD {ends}")
        print(f"{piece}: across its length its middle lies below the seat, so it touches; rests {[r[1] for r in rows]}")
    else:
        print(f"{piece}: limit {min(map(min, rows))}  (open edges, rests) per LOD {rows}")
