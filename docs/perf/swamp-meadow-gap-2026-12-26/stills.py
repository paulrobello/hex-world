"""Largest per-channel difference between the two builds' stills, against each build's own run-to-run difference.

usage: stills.py <dir from stills.sh> <out.json>
"""

import json
import sys
from itertools import product
from pathlib import Path

import numpy as np
from PIL import Image

root = Path(sys.argv[1])


def diff(a: str, b: str) -> dict[str, float]:
    x, y = (np.asarray(Image.open(root / f"{n}.png").convert("RGB")).astype(int) for n in (a, b))
    d = np.abs(x - y).max(2)
    return {"max": int(d.max()), "mean": round(float(d.mean()), 4), "pixels_over_8": int((d > 8).sum())}


out = {}
for world, size in product(("swamp", "meadow"), ("2160", "1440")):
    p = f"{world}-{size}"
    pairs = [diff(f"{p}-before-{i}", f"{p}-after-{j}") for i, j in product((1, 2), (1, 2))]
    out[p] = {"before_after_closest": min(pairs, key=lambda d: d["mean"]),
              "before_after_furthest": max(pairs, key=lambda d: d["mean"]),
              "before_twice": diff(f"{p}-before-1", f"{p}-before-2"), "after_twice": diff(f"{p}-after-1", f"{p}-after-2")}
    print(p, out[p])
Path(sys.argv[2]).write_text(json.dumps(out, indent=1) + "\n")
