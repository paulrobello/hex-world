"""Flicker of the swamp props against the tundra's birches and stones in the same frames (motion.json), measured
as docs/checkpoints/tundra-props/birch_motion.py does. Each piece's window follows its projected position, so
what is left is the change of its own pixels. The dead trees' branches have windows of their own, without the
trunk, whose solid middle would dilute the figure, and the bare litter has one, since every window holds some
of it. Prints, per piece, [the mean per-pixel deviation over the 16 frames divided by the window's spatial
deviation, that deviation in 8-bit levels], and writes motion-measured.json and strips of six frames.
From the repo root: python3 docs/checkpoints/swamp-props/motion.py <dir of the frames>"""
import json
import math
import pathlib
import sys

import numpy as np
from PIL import Image

OUT = pathlib.Path(__file__).resolve().parent
SRC = pathlib.Path(sys.argv[1])
FOV = math.radians(45)  # PerspectiveProjection's default, vertical
X, Z = 27.7128 * 8.5, 24.0
T = X - 27.7128  # the tundra props' cell, (7, 1)
PIECES = {  # world x, y (mid height), z and half width in metres
    "dead_tree": ((X - 4.2, 3.0, Z - 2.4), 3.0),
    "dead_tree left branch": ((X - 4.2 - 1.5, 3.8, Z - 2.4), 0.9),
    "dead_tree right branch": ((X - 4.2 + 1.1, 5.1, Z - 2.4 - 0.7), 0.8),
    "dead_tree_broken": ((X + 0.4, 1.4, Z - 2.2), 1.5),
    "stump_hollow": ((X + 3.6, 0.5, Z - 1.6), 0.9),
    "log_mossy": ((X - 3.4, 0.3, Z + 2.2), 1.6),
    "sedge_swamp": ((X + 0.3, 0.3, Z + 2.4), 0.8),
    "roots_bare": ((X + 2.9, 0.2, Z + 2.2), 0.7),
    "birch_dwarf": ((T + 0.6, 0.45, Z - 2.0), 1.0),
    "birch_dwarf_b": ((T + 3.3, 0.4, Z - 1.8), 0.65),
    "bare litter": ((X + 5.6, 0.0, Z + 3.4), 0.8),
    "boulder_frost_large": ((T - 3.6, 0.9, Z - 2.4), 1.7),
    "boulder_frost_small": ((T - 2.9, 0.4, Z + 2.2), 0.9),
}


def project(cam, at, p, w, h):
    f = np.subtract(at, cam)
    f = f / np.linalg.norm(f)
    r = np.cross(f, (0, 1, 0))
    r = r / np.linalg.norm(r)
    u = np.cross(r, f)
    d = np.subtract(p, cam)
    s = h / 2 / math.tan(FOV / 2) / (d @ f)
    return w / 2 + (d @ r) * s, h / 2 - (d @ u) * s, s


def main():
    shots, cam = {}, None
    for c in json.loads((OUT / "motion.json").read_text()):
        if c["cmd"] == "camera":
            cam = (c["pos"], c["look_at"])
        elif c["cmd"] == "screenshot":
            shots[c["name"]] = cam
    result = {}
    for dist in (60, 110, 170):
        for mode in ("held", "drift"):
            strips = []
            for piece, (p, half) in PIECES.items():
                stack = []
                for k in range(16):
                    name = f"swamp-{mode}-{dist}-{k:02d}"
                    img = Image.open(next(SRC.glob(name + ".*"))).convert("RGB")
                    x, y, s = project(*shots[name], p, *img.size)
                    n = max(6, round(half * s))
                    box = (x - n, y - n, x + n, y + n)
                    stack.append(img.transform((2 * n, 2 * n), Image.Transform.EXTENT, box, Image.Resampling.BICUBIC))
                a = np.stack([np.asarray(i.convert("L"), float) for i in stack])
                result.setdefault(piece, {})[f"{mode}-{dist}m"] = [round(float(a.std(0).mean() / a.mean(0).std()), 3), round(float(a.std(0).mean()), 2)]
                strips.append([i.resize((160, 160), Image.Resampling.NEAREST) for i in stack[:6]])
            sheet = Image.new("RGB", (960, 160 * len(strips)))
            for j, row in enumerate(strips):
                for i, im in enumerate(row):
                    sheet.paste(im, (160 * i, 160 * j))
            sheet.save(OUT / f"motion-{mode}-{dist}.jpg", quality=88)
    (OUT / "motion-measured.json").write_text(json.dumps(result, indent=1) + "\n")
    for piece, r in result.items():
        print(piece, r)


main()
