"""The README's figures, from the committed stills (before-*.jpg against *.jpg): how hard the peat's edge is, how much a
lone tile's outline follows its six sides, the glare toward the sun, and what changed where nothing should.
Run from the repo root: uv run --with pillow --with numpy python docs/checkpoints/swamp-blend/measure.py"""
import pathlib

import numpy as np
from PIL import Image

DOCS = pathlib.Path(__file__).resolve().parent


def still(name, mode="L"):
    return np.asarray(Image.open(DOCS / f"{name}.jpg").convert(mode)).astype(float)


def pair(name):
    return still(f"before-{name}"), still(name)


def steep(img):
    """The share of pixels where the brightness changes by over 8 of 255 a pixel."""
    gy, gx = np.gradient(img)
    return (np.hypot(gx, gy) > 8).mean()


def six_sides(name):
    """How far (px) the green's edge swings in and out six times round the tile, seen from above (about 11 px a metre)."""
    lin = (still(name, "RGB") / 255) ** 2.2
    green = lin[..., 1] - lin[..., 0]
    grass, r, edge = np.median(green[480:520, 1000:1040]), np.arange(60, 200), []
    for t in np.radians(np.arange(360)):
        y, x = np.round(500 + r * np.sin(t)).astype(int), np.round(800 + r * np.cos(t)).astype(int)
        swamp = np.where(green[y, x] <= 0.55 * grass)[0]
        edge.append(r[swamp[-1]] if len(swamp) else r[0])
    return abs(np.fft.rfft(np.array(edge, float))[6]) / 180


for view, (x0, y0, x1, y1) in (("group", (350, 550, 850, 720)), ("group", (560, 200, 960, 450)),
                               ("one-110", (700, 430, 890, 570)), ("pool-110", (650, 420, 860, 560))):
    b, a = (steep(i[y0:y1, x0:x1]) for i in pair(view))
    print(f"steep pixels, {view} {x0, y0, x1, y1}: {b:.3f} -> {a:.3f}")
print(f"six-fold swing, one-top: {six_sides('before-one-top'):.1f} -> {six_sides('one-top'):.1f} px")
for view in ("eye-sun", "eye-late", "eye-sun-wet"):
    b, a = ((i[420:] > 120).mean() for i in pair(view))
    print(f"ground over 120 of 255, {view}: {b:.4f} -> {a:.4f}")
for view, (x0, y0, x1, y1) in (("meadow-seam", (0, 350, 500, 1000)), ("forest-seam", (0, 0, 350, 850)),
                               ("desert-seam", (1050, 250, 1600, 1000)), ("tundra-seam", (1000, 150, 1600, 1000)),
                               ("winter-one-110", (0, 0, 1600, 1000)), ("winter-group", (0, 0, 1600, 1000))):
    b, a = pair(view)
    d = abs(b - a)[y0:y1, x0:x1]
    print(f"unchanged ground, {view}: largest difference {d.max():.0f}, share over 3 {(d > 3).mean():.4f}")
