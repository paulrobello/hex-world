"""Pixel difference of the old and new captures, beside the difference of two runs of the old build.
Usage: python3 compare.py <old png dir> <old again png dir> <new png dir> <crop out dir>"""

import json
import pathlib
import sys

import numpy as np
from PIL import Image

HERE = pathlib.Path(__file__).parent
old, again, new, out = (pathlib.Path(a) for a in sys.argv[1:5])


def load(path):
    return np.asarray(Image.open(path).convert("RGB")).astype(int)


def difference(a, b):
    """Largest and mean channel difference (0-255) and the share of pixels past 2 and past 8."""
    d = np.abs(a - b).max(axis=2)
    ys, xs = np.nonzero(d > 8)
    return {
        "max": int(d.max()),
        "mean": round(float(np.abs(a - b).mean()), 4),
        "pixelsOver2": int((d > 2).sum()),
        "pixelsOver8": int((d > 8).sum()),
        "boxOver8": [int(v) for v in (xs.min(), ys.min(), xs.max(), ys.max())] if len(xs) else None,
    }


report = {}
for path in sorted(old.glob("*.png")):
    name = path.stem
    a, b, c = load(path), load(again / path.name), load(new / path.name)
    report[name] = {"sameBuildTwice": difference(a, b), "oldToNew": difference(a, c)}
    pair = np.concatenate([a, c], axis=1).astype("uint8")
    Image.fromarray(pair).save(out / f"{name}.jpg", quality=88)
    print(name, json.dumps(report[name]))
(HERE / "pixels.json").write_text(json.dumps(report, indent=1) + "\n")
