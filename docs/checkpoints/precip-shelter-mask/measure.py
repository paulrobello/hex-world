#!/usr/bin/env python3
"""Pixel check for the shelter mask (owner PSQ1 O1): python3 measure.py <before-dir> <after-dir>

For each region pair below (crop boxes in the 1280x800 frames, picked on the clear frames: `sheltered`
lies under the roof, deck or arch, `open` is the same surface in the open beside it):
- snow: mean luminance (Rec. 709, 0..255) of the sheltered and the open crop in the snow frame, and
  their ratio. Lying snow under the roof makes the ratio near 1 (as white as the open ground); the
  mask brings the sheltered crop back toward its clear-frame luminance.
- rain: the rain frame's mean absolute Laplacian (high-frequency energy: rings, streak glints) in
  each crop over the clear frame's, so the ring energy under the deck is compared with the open water.
- wet: the sheltered crop's rain-frame luminance over its clear-frame luminance (1 is dry).
- change: both builds run on fixed clocks, so the mean absolute difference (0..255) between the
  before and the after frame shows where the mask acted: near 0 on open ground (JPEG noise), large
  under the shelter. In rain this isolates the rings and the wetness from the weather's own light.
Prints two markdown tables; writes nothing.
"""

from __future__ import annotations

import pathlib
import sys

from PIL import Image, ImageChops, ImageFilter, ImageStat

# (view, surface, sheltered box, open box): (left, top, right, bottom) in 1280x800 pixels.
REGIONS = [
    ("station-eaves", "platform", (980, 500, 1180, 640), (380, 560, 560, 760)),
    ("viaduct-l1", "ground under the arch", (540, 530, 820, 600), (60, 720, 400, 790)),
    ("road-bridge-low", "water under the deck", (420, 400, 860, 470), (300, 620, 980, 790)),
    ("road-bridge", "water under the deck", (340, 500, 700, 600), (300, 680, 900, 790)),
    ("rail-bridge", "water under the deck", (340, 520, 700, 620), (300, 700, 700, 790)),
]


def lum(img: Image.Image, box: tuple[int, int, int, int]) -> float:
    return ImageStat.Stat(img.crop(box).convert("L")).mean[0]


def energy(img: Image.Image, box: tuple[int, int, int, int]) -> float:
    lap = img.crop(box).convert("L").filter(ImageFilter.Kernel((3, 3), [0, 1, 0, 1, -4, 1, 0, 1, 0], 1, 128))
    return sum(abs(v - 128) * n for v, n in enumerate(lap.histogram())) / (lap.width * lap.height)


def change(a: Image.Image, b: Image.Image, box: tuple[int, int, int, int]) -> float:
    return ImageStat.Stat(ImageChops.difference(a.crop(box).convert("L"), b.crop(box).convert("L"))).mean[0]


def frame(d: pathlib.Path, view: str, arm: str) -> Image.Image:
    for ext in ("png", "jpg"):
        p = d / f"mask-{view}-{arm}.{ext}"
        if p.exists():
            return Image.open(p)
    raise FileNotFoundError(d / f"mask-{view}-{arm}")


def main(dirs: list[str]) -> int:
    print("| Build | View | Surface | Snow L sheltered / open (ratio) | Clear L sheltered | Rain energy x clear, sheltered / open | Rain L / clear L, sheltered |")
    print("|---|---|---|---|---|---|---|")
    for label, d in zip(("before", "after"), map(pathlib.Path, dirs)):
        for view, surface, shel, opn in REGIONS:
            clear, rain, snow = (frame(d, view, a) for a in ("clear", "rain", "snow"))
            s_in, s_out = lum(snow, shel), lum(snow, opn)
            c_in = lum(clear, shel)
            e_in = energy(rain, shel) / max(energy(clear, shel), 1e-6)
            e_out = energy(rain, opn) / max(energy(clear, opn), 1e-6)
            wet = lum(rain, shel) / max(c_in, 1e-6)
            print(f"| {label} | {view} | {surface} | {s_in:.1f} / {s_out:.1f} ({s_in / max(s_out, 1e-6):.2f}) | {c_in:.1f} | {e_in:.2f} / {e_out:.2f} | {wet:.2f} |")
    before, after = map(pathlib.Path, dirs)
    print("\n| View | Arm | Before to after change, sheltered | Before to after change, open |")
    print("|---|---|---|---|")
    for view, _, shel, opn in REGIONS:
        for arm in ("clear", "rain", "snow"):
            a, b = frame(before, view, arm), frame(after, view, arm)
            print(f"| {view} | {arm} | {change(a, b, shel):.1f} | {change(a, b, opn):.1f} |")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:3]))
