"""Numbers from the shots of make_shots.py (needs Pillow and numpy): the night colours of globe and lamp, the bands'
contrast down the post, and how much the post's pixels change between three frames of a slow camera turn, beside the
pavement's own change. The turn keeps the post on one pixel column, so it does not test shimmer: pan.py does.   python3 docs/checkpoints/town-beacon/measure.py <shots dir>"""
import colorsys
import math
import pathlib
import sys

import numpy as np
from PIL import Image

D = pathlib.Path(sys.argv[1])


def img(name):
    return np.asarray(Image.open(D / f"{name}.jpg").convert("RGB")).astype(float)


def tone(rgb):
    h, s, v = colorsys.rgb_to_hsv(*(np.asarray(rgb) / 255))
    return f"rgb {tuple(int(c) for c in rgb)} hue {h * 360:.0f} saturation {s:.2f} value {v:.2f}"


a = img("night-close")
print("night globe:", tone(a[45:135, 770:830].reshape(-1, 3).mean(0)))
print("night lamp: ", tone(a[95:125, 1575:1590].reshape(-1, 3).mean(0)))
for d in (60, 140, 160, 260, 390, 410):
    k = 1000 / (2 * math.tan(math.radians(22.5))) / d  # pixels a metre; the camera looks at the post 1.5 m up
    c = math.cos(math.radians(30))
    f = [img(f"far-{d}-{i}").mean(2) for i in range(3)]
    ys = np.arange(round(500 - 0.35 * k * c), round(500 + 0.95 * k * c) + 1)
    post = np.stack([g[ys, 799:802].mean(1) for g in f])
    flat = np.stack([g[ys, 799 + round(0.7 * k):802 + round(0.7 * k)].mean(1) for g in f])
    print(f"{d:3d} m: post {2 * 0.049 * k:.1f} px wide, band {0.345 * k * c:.1f} px high, down the post "
          f"{post[0].min():.0f}-{post[0].max():.0f}, frame to frame post {np.abs(np.diff(post, axis=0)).mean():.1f} "
          f"pavement {np.abs(np.diff(flat, axis=0)).mean():.1f} (of 255)")
