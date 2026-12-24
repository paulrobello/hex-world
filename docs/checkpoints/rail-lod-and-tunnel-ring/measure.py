#!/usr/bin/env python3
"""The colour of the track on either side of each change of LOD, from the stills of make_shots.py.

For every piece, camera and handover it averages the pixels between the ends of the sleepers over the middle 24 m of
the piece (in linear light, as the eye blends them at a distance) and prints both LODs and the change between them, in
sRGB steps of 255.

Usage: python3 docs/checkpoints/rail-lod-and-tunnel-ring/measure.py <stills dir> [<stills dir> ...]"""

import json
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

HERE = Path(__file__).parent
A = 16 * math.sqrt(3) / 2
SPACING = 27.7128
HALF = 1.3  # half a sleeper's length (m)
Z = -24.0  # the line's row
STRAIGHT = [(x, 0.0) for x in np.linspace(-12, 12, 25)]


def bend(a, b):
    """The track's centreline (x, z) from world edge a to edge b (degrees from east toward south), without its last 2 m."""
    ta, tb = math.radians(60 * a), math.radians(60 * b)
    half, mid = (tb - ta) / 2, (ta + tb) / 2
    cx, cz, r = A / math.cos(half) * math.cos(mid), A / math.cos(half) * math.sin(mid), A * math.tan(half)
    t0, t1 = (math.atan2(A * math.sin(t) - cz, A * math.cos(t) - cx) for t in (ta, tb))
    d = (t1 - t0 + math.pi) % (2 * math.pi) - math.pi
    return [(cx + r * math.cos(t0 + d * f), cz + r * math.sin(t0 + d * f)) for f in np.linspace(2 / (r * abs(d)), 1 - 2 / (r * abs(d)), 25)]


# name: (column, level, centreline)
PIECES = {"bend60": (-2, 0, bend(0, 1)), "station": (-1, 0, STRAIGHT), "straight": (1, 0, STRAIGHT), "straight-diagonal": (1, 0, STRAIGHT),
          "straight-across": (1, 0, STRAIGHT), "crossing": (2, 0, [(x, 0.0) for x in np.linspace(6, 12, 13)]), "junction": (4, 0, STRAIGHT),
          "bridge": (6, 0, STRAIGHT), "bend120": (8, 0, bend(1, 3)), "viaduct1": (2, 1, STRAIGHT), "viaduct2": (6, 2, STRAIGHT),
          "viaduct3": (10, 3, STRAIGHT)}


def camera(name):
    script = "rail-viaduct" if name.startswith("viaduct") else "rail-line"
    cam = None
    for c in json.loads((HERE / f"{script}.json").read_text()):
        if c["cmd"] == "camera":
            cam = c
        elif c["cmd"] == "screenshot" and c["name"] == name:
            return np.array(cam["pos"]), np.array(cam["look_at"])
    raise KeyError(name)


def mask(name, piece, size):
    pos, at = camera(name)
    f = (at - pos) / np.linalg.norm(at - pos)
    r = np.cross(f, (0, 1, 0))
    r /= np.linalg.norm(r)
    u = np.cross(r, f)
    k = size[1] / 2 / math.tan(math.radians(7.5))
    q, level, line = PIECES[piece]
    img = Image.new("L", size)
    pts = [np.array((SPACING * (q - 0.5) + x, 4.0 * level + 0.3, Z + z)) for x, z in line]
    sides = []
    for i, p in enumerate(pts):
        d = pts[min(i + 1, len(pts) - 1)] - pts[max(i - 1, 0)]
        n = np.array((-d[2], 0, d[0])) / np.hypot(d[0], d[2]) * HALF
        sides.append([p + n, p - n])

    def px(p):
        v = p - pos
        return (size[0] / 2 + k * (v @ r) / (v @ f), size[1] / 2 - k * (v @ u) / (v @ f))

    draw = ImageDraw.Draw(img)
    for (a, b), (c, e) in zip(sides, sides[1:]):
        draw.polygon([px(a), px(c), px(e), px(b)], fill=255)
    return np.asarray(img) > 0


def mean(path, m):
    v = np.asarray(Image.open(path).convert("RGB"), np.float64)[m] / 255
    lin = np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4).mean(axis=0)
    return np.where(lin <= 0.0031308, lin * 12.92, 1.055 * lin ** (1 / 2.4) - 0.055) * 255


def main():
    for d in map(Path, sys.argv[1:]):
        print(f"\n{d.name}\n{'piece':18s} {'at':5s} {'camera':6s} {'nearer LOD':>16s} {'farther LOD':>16s} {'change R,G,B':>16s}  largest")
        for piece in PIECES:
            for metres, lo in ((150, 0), (400, 1)):
                for tag in ("low", "high"):
                    n = [f"{piece}-{metres}m-{tag}-lod{k}" for k in (lo, lo + 1)]
                    if not (d / f"{n[0]}.jpg").exists():
                        continue
                    m = mask(n[0], piece, Image.open(d / f"{n[0]}.jpg").size)
                    a, b = (mean(d / f"{x}.jpg", m) for x in n)
                    c = b - a
                    print(f"{piece:18s} {metres:<5d} {tag:6s} {a[0]:5.0f}{a[1]:5.0f}{a[2]:5.0f}  {b[0]:5.0f}{b[1]:5.0f}{b[2]:5.0f}  "
                          f"{c[0]:+5.0f}{c[1]:+5.0f}{c[2]:+5.0f}  {abs(c).max():5.0f}")


if __name__ == "__main__":
    main()
