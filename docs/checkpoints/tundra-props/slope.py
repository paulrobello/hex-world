"""The steepest even slope (m per m) each tundra prop can stand on before its open base shows. The scatter
seats a piece at the lowest ground under its centre and a hexagon of points 0.3 m out
(`scatter::layout::stand`), so on a slope s its base rim at a distance d downhill hangs s * (d - 0.26) below
that seat. Read from the staged GLBs' open edges, at scale 1. From the repo root, after kit-build:
python3 docs/checkpoints/tundra-props/slope.py"""
import json
import math
import pathlib
import struct

STAGE = pathlib.Path("target/kit-stage")
SEAT = 0.3 * math.cos(math.radians(30))  # the hexagon's least reach in any direction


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


for piece in ("boulder_frost_large", "boulder_frost_small", "scree_frost", "moss_cushion"):
    row = []
    for lod in range(3):
        edges: dict = {}
        for t in triangles(piece, lod):
            for a, b in zip(t, t[1:] + t[:1]):
                edges[frozenset((a, b))] = edges.get(frozenset((a, b)), 0) + 1
        # The base is the open edges that run nearly level, deep down; the others are the cut across a wall
        # just under ground, where its chamfer runs on unbroken.
        open_ = [sorted(e) for e, count in edges.items() if count == 1 and len(e) == 2]
        low = min(p[1] for e in open_ for p in e)
        rim = {p for e in open_ if abs(e[0][1] - e[1][1]) < 0.35 * math.dist(*e) and max(q[1] for q in e) < 0.45 * low for p in e}
        row.append(round(min(-p[1] / (math.hypot(p[0], p[2]) - SEAT) for p in rim if math.hypot(p[0], p[2]) > SEAT + 0.05), 2))
    print(f"{piece}: LOD0, 1, 2 stand on a slope up to {row}")
