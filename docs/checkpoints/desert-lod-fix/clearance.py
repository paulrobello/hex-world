"""Smallest height of desert_desert_edge over desert_base on each of the six edges, per LOD, on a grid of
2 cm (depth) by 5 cm. Dump the GLBs first with docs/checkpoints/hay-bale-seams/dump_glb.mjs.
Usage: python3 clearance.py <base.json> <edge.json> <out.json>"""

import json
import math
import sys

import numpy as np

APOTHEM = 16 * math.cos(math.radians(30))
TAN30 = math.tan(math.radians(30))
REACHES = (3.4, 3.5, 3.6)  # the overlay dives from 3.6 m


def up_faces(dump, lod):
    """(n, 3, 3) triangles of the LOD that face up."""
    mesh = next(v for k, v in dump.items() if k.endswith(f"_lod{lod}"))
    out = []
    for p in mesh:
        t = np.array(p["position"]).reshape(-1, 3)[np.array(p["indices"]).reshape(-1, 3)]
        n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
        out.append(t[n[:, 1] > 1e-9])
    return np.concatenate(out)


def turned(tris, k):
    """Edge k onto edge 0, as `turned` in crates/hex-play/tests/kit_gate.rs."""
    s, c = math.sin(math.radians(60 * k)), math.cos(math.radians(60 * k))
    x, y, z = np.moveaxis(tris, -1, 0)
    return np.stack([x * c + z * s, y, z * c - x * s], axis=-1)


def surface(tris, x, z):
    """Highest face over each point, NaN where there is none."""
    h = np.full(len(x), np.nan)
    for a, b, c in tris:
        d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2])
        u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d
        v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d
        w = 1 - u - v
        inside = (u > -1e-6) & (v > -1e-6) & (w > -1e-6)
        h[inside] = np.fmax(h[inside], (u * a[1] + v * b[1] + w * c[1])[inside])
    return h


base, edge = (json.load(open(p)) for p in sys.argv[1:3])
grid = [(d, z) for d in np.arange(0.02, 3.61, 0.02)
        for z in np.arange(0.03 - (APOTHEM - d) * TAN30, (APOTHEM - d) * TAN30 - 0.02, 0.05)]
depth, z = np.array(grid).T
report = {}
for lod in range(3):
    over = surface(up_faces(edge, lod), APOTHEM - depth, z)
    for k in range(6):
        gap = (over - surface(turned(up_faces(base, lod), k), APOTHEM - depth, z)) * 1000
        assert not np.isnan(gap).any(), (lod, k)
        report[f"LOD{lod} edge {k}"] = {f"minMmTo{r}": round(float(gap[depth <= r + 1e-6].min()), 1) for r in REACHES}
json.dump(report, open(sys.argv[3], "w"), indent=1)
print(json.dumps(report, indent=1))
