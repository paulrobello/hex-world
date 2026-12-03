#!/usr/bin/env python3
"""Pixel diff of census shots against a base run (needs Pillow).

usage: shotdiff.py <out-dir> <base-label> <label>...   prints JSON: per label and shot, whether the PNGs
are byte-identical, the mean and max absolute RGB difference (0-255), the pixels that differ at all and
by more than 8 (luminance of the difference), and the bounding box of the change.
"""

import json
import sys
from pathlib import Path

from PIL import Image, ImageChops


def diff(a: Path, b: Path) -> dict:
    ia, ib = Image.open(a).convert("RGB"), Image.open(b).convert("RGB")
    d = ImageChops.difference(ia, ib)
    h = d.histogram()
    n = ia.width * ia.height
    chans = [h[c * 256 : (c + 1) * 256] for c in range(3)]
    mean = sum(i * k for ch in chans for i, k in enumerate(ch)) / (3 * n)
    peak = max((i for ch in chans for i, k in enumerate(ch) if k), default=0)
    g = d.convert("L").histogram()
    return {
        "identical": a.read_bytes() == b.read_bytes(),
        "mean": round(mean, 4),
        "max": peak,
        "pixels_changed": n - g[0],
        "pixels_over_8": sum(g[9:]),
        "pixels": n,
        "bbox": d.getbbox(),
    }


def main() -> None:
    out, base, labels = Path(sys.argv[1]), sys.argv[2], sys.argv[3:]
    result = {}
    for label in labels:
        result[label] = {
            shot.name: diff(out / base / shot.name, shot)
            for shot in sorted((out / label).glob("draws-*.png"))
        }
    print(json.dumps({"base": base, "diffs": result}, indent=1))


if __name__ == "__main__":
    main()
