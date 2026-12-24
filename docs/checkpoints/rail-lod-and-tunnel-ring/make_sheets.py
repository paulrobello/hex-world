#!/usr/bin/env python3
"""Builds the comparison sheets from the full stills of make_shots.py: before on the left, after on the right.

Usage: python3 docs/checkpoints/rail-lod-and-tunnel-ring/make_sheets.py <before dir> <after dir> [<sheet> ...]"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
W = 760
LOW, HIGH = (0.29, 0.30, 0.71, 0.72), (0.36, 0.33, 0.64, 0.61)
FAR_LOW, FAR_HIGH = (0.40, 0.42, 0.60, 0.62), (0.42, 0.42, 0.58, 0.58)
FULL = (0.0, 0.0, 1.0, 1.0)
CAMERA = {"low": "low camera", "high": "high camera"}


def lods(piece, label, metres, tag, crop):
    """One row: before at both LODs, after at both LODs."""
    a = 0 if metres == 150 else 1
    return [(side, f"{piece}-{metres}m-{tag}-lod{n}", crop, f"{label}, {CAMERA[tag]}, {side}, LOD{n}")
            for side in ("before", "after") for n in (a, a + 1)]


def pair(name, label, crop=FULL):
    return [(side, name, crop, f"{label}, {side}") for side in ("before", "after")]


GROUND = [("straight", "straight"), ("bend60", "60 degree bend"), ("bend120", "120 degree bend"), ("junction", "junction"),
          ("crossing", "level crossing"), ("bridge", "river bridge"), ("station", "station")]
SHEETS = {
    "rail-150m.jpg": (380, [lods(p, n, 150, t, c) for p, n in (GROUND[0], GROUND[3]) for t, c in (("low", LOW), ("high", HIGH))]),
    "rail-150m-pieces.jpg": (380, [lods(p, n, 150, "low", LOW) for p, n in [*GROUND[1:3], *GROUND[4:], ("viaduct1", "viaduct 1"),
                                                                           ("viaduct2", "viaduct 2"), ("viaduct3", "viaduct 3")]]
                             + [[(side, f"rail-sun-150m-tele-lod{n}", (0.38, 0.45, 0.62, 0.69), f"rail tunnel, low camera, {side}, LOD{n}")
                                 for side in ("before", "after") for n in (0, 1)]]),
    "rail-400m.jpg": (380, [lods(p, n, 400, t, c) for p, n in (GROUND[0], GROUND[3], GROUND[2]) for t, c in (("low", FAR_LOW), ("high", FAR_HIGH))]
                      + [lods("straight-diagonal", "straight, diagonally", 400, "low", FAR_LOW)]),
    "rail-play.jpg": (W, [pair(f"line-{m}m-game", f"play lens, {m} m", (0.2, 0.2, 0.9, 0.9)) for m in (60, 160, 250, 410)]
                      + [pair("rail-sun-front", "rail tunnel, up close")]),
    "ring-outside.jpg": (W, [pair(f"road-{s}-{v}", f"{t}, {n}") for s, t in (("sun", "mouth in sun"), ("shade", "mouth in shade"))
                             for v, n in (("oblique", "from the side"), ("ring-left", "close, left wall"))]),
    "ring-inside.jpg": (W, [pair(f"road-{s}-{v}", f"{t}, {n}") for s, t in (("sun", "mouth in sun"), ("shade", "mouth in shade"))
                            for v, n in (("ring-from-bore", "from inside the bore"), ("under", "under the arch"))]),
    "ring-lods.jpg": (W, [pair(f"road-{s}-lod{n}-oblique", f"{t}, LOD{n} forced, nearer than the game draws it") for s, t in
                          (("sun", "mouth in sun"), ("shade", "mouth in shade")) for n in (1, 2)]
                      + [pair("road-sun-142m-tele-game", "142 m, 15 degree lens: portal at LOD0, bore at LOD1", (0.3, 0.3, 0.7, 0.7))]),
    "ring-long.jpg": (W, [pair(f"road-long-{e}-lod0-{v}", f"longer tunnel, {t}, {n}") for e, t in (("a", "mouth in shade"), ("b", "mouth in sun"))
                          for v, n in (("oblique", "from the side"), ("from-bore", "from inside the bore"))]
                      + [pair("road-long-joint-lod0", "longer tunnel, where its two bore pieces meet")]),
    "portal-unchanged.jpg": (W, [pair("road-lone-lod0-front", "portal alone"), pair("road-incomplete-front", "unfinished tunnel"),
                                 pair("road-reopened-front", "finished, then its far portal removed")]),
}


def main():
    dirs = {"before": Path(sys.argv[1]), "after": Path(sys.argv[2])}
    font = ImageFont.load_default(15)
    for name, (width, rows) in SHEETS.items():
        if sys.argv[3:] and name not in sys.argv[3:]:
            continue
        cells = []
        for row in rows:
            for side, still, (x0, y0, x1, y1), label in row:
                im = Image.open(dirs[side] / f"{still}.jpg").convert("RGB")
                w, h = im.size
                im = im.crop((int(x0 * w), int(y0 * h), int(x1 * w), int(y1 * h)))
                cells.append((im.resize((width, round(width * im.height / im.width)), Image.Resampling.LANCZOS), label))
        cols = len(rows[0])
        hs = [max(c[0].height for c in cells[i:i + cols]) + 24 for i in range(0, len(cells), cols)]
        sheet = Image.new("RGB", (cols * (width + 6) - 6, sum(hs)), "white")
        draw = ImageDraw.Draw(sheet)
        for i, (im, label) in enumerate(cells):
            x, y = i % cols * (width + 6), sum(hs[:i // cols])
            sheet.paste(im, (x, y))
            draw.text((x + 4, y + im.height + 2), label, fill="black", font=font)
        sheet.save(HERE / name, quality=88)
        print(name, sheet.size)


if __name__ == "__main__":
    main()
