"""Flicker of the desert shrubs against a cactus and two stones in the same frames (shrub-motion.json).
Each piece's window is moved to follow its projected position, so what is left is the change of its own
pixels. Prints, per piece, the mean per-pixel deviation over the 16 frames divided by the window's
spatial deviation, and writes shrub-motion-measured.json and a strip of six frames. From the repo root:
python3 docs/checkpoints/desert/shrub_motion.py <dir of the frames>"""
import json
import math
import pathlib
import sys

import numpy as np
from PIL import Image

OUT = pathlib.Path(__file__).resolve().parent
SRC = pathlib.Path(sys.argv[1])
FOV = math.radians(45)  # PerspectiveProjection's default, vertical
PIECES = {  # world x, y (mid height), z and half width in metres
    "shrub_desert": ((132.45, 0.35, 26.97), 0.7),
    "shrub_desert_b": ((147.21, 0.5, 27.54), 0.7),
    "cactus_barrel": ((144.64, 0.4, 19.94), 0.7),
    "sandstone_small": ((144.83, 0.2, 24.75), 0.8),
    "sandstone_small_b": ((132.88, 0.2, 19.09), 0.8),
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
    for c in json.loads((OUT / "shrub-motion.json").read_text()):
        if c["cmd"] == "camera":
            cam = (c["pos"], c["look_at"])
        elif c["cmd"] == "screenshot":
            shots[c["name"]] = cam
    result = {}
    for dist in (60, 110):
        for mode in ("held", "drift"):
            strips = []
            for piece, (p, half) in PIECES.items():
                stack = []
                for k in range(16):
                    name = f"shrub-{mode}-{dist}-{k:02d}"
                    img = Image.open(next(SRC.glob(name + ".*"))).convert("RGB")
                    x, y, s = project(*shots[name], p, *img.size)
                    n = max(6, round(half * s))
                    box = (x - n, y - n, x + n, y + n)
                    stack.append(img.transform((2 * n, 2 * n), Image.Transform.EXTENT, box, Image.Resampling.BICUBIC))
                a = np.stack([np.asarray(i.convert("L"), float) for i in stack])
                result.setdefault(piece, {})[f"{mode}-{dist}m"] = round(float(a.std(0).mean() / a.mean(0).std()), 3)
                strips.append([i.resize((200, 200), Image.Resampling.NEAREST) for i in stack[:6]])
            sheet = Image.new("RGB", (1200, 200 * len(strips)))
            for j, row in enumerate(strips):
                for i, im in enumerate(row):
                    sheet.paste(im, (200 * i, 200 * j))
            sheet.save(OUT / f"shrub-{mode}-{dist}.jpg", quality=90)
    (OUT / "shrub-motion-measured.json").write_text(json.dumps(result, indent=1) + "\n")
    for piece, r in result.items():
        print(piece, r)


main()
