#!/usr/bin/env python3
"""Storm budget variant stills: the sky-region look difference of every variant against main, and
the comparison sheets (owner PFQ4). Needs Pillow and numpy.

Layout: `stills/<variant>/<shot>.jpg` for every variant (`main` is the base binary), and
`stills/mask/<shot>.jpg`, the same shots with the sky layer drawn flat magenta (`HEXW_SKY_TUNE`
divisor -1), whose magenta pixels are the sky region. Writes `look-diff.json` (mean and max
absolute difference per channel value, 0 to 255, over the sky pixels), `sheet-<shot>.jpg` (every
variant at 1/2 size beside main) and `crop-<shot>.jpg` (a zoomed 320x200 crop of a cloud edge at
native resolution). Usage: python3 compare.py
"""

from __future__ import annotations

import json
import pathlib

import numpy as np
from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
STILLS = HERE / "stills"
SHOTS = ["sv-play-storm", "sv-horizon-storm", "sv-play-c85", "sv-horizon-c85", "sv-horizon-c60"]
LABEL, BAR = 14, 18


def load(path: pathlib.Path) -> np.ndarray:
    with Image.open(path) as im:
        return np.asarray(im.convert("RGB"), dtype=np.int16)


def sky_mask(shot: str) -> np.ndarray:
    m = load(STILLS / "mask" / f"{shot}.jpg")
    return (m[..., 0] > 140) & (m[..., 2] > 140) & (m[..., 1] < 110)


def variants() -> list[str]:
    names = sorted(p.name for p in STILLS.iterdir() if p.is_dir() and p.name not in ("main", "mask"))
    return ["main", *names]


def diff_table() -> dict:
    out: dict = {}
    for shot in SHOTS:
        mask = sky_mask(shot)
        main = load(STILLS / "main" / f"{shot}.jpg")
        out[shot] = {"sky_pixels": int(mask.sum()), "share": round(float(mask.mean()), 3)}
        for v in variants()[1:]:
            d = np.abs(load(STILLS / v / f"{shot}.jpg") - main).max(axis=2)[mask]
            out[shot][v] = {"mean": round(float(d.mean()), 2), "max": int(d.max())} if d.size else None
    return out


def crop_box(shot: str) -> tuple[int, int, int, int]:
    """The 320x200 window with the most cloud edge (largest sky gradient) among sky-heavy windows."""
    luma = load(STILLS / "main" / f"{shot}.jpg").mean(axis=2)
    mask = sky_mask(shot)
    gy, gx = np.gradient(luma)
    g = np.hypot(gx, gy) * mask
    best, box = -1.0, (0, 0, 320, 200)
    for y in range(0, luma.shape[0] - 200, 40):
        for x in range(0, luma.shape[1] - 320, 40):
            if mask[y : y + 200, x : x + 320].mean() < 0.9:
                continue
            s = g[y : y + 200, x : x + 320].sum()
            if s > best:
                best, box = s, (x, y, x + 320, y + 200)
    return box


def tile(im: Image.Image, label: str, size: tuple[int, int]) -> Image.Image:
    c = Image.new("RGB", (size[0], size[1] + BAR), (24, 24, 24))
    c.paste(im.resize(size, Image.LANCZOS if size[0] < im.width else Image.NEAREST), (0, BAR))
    ImageDraw.Draw(c).text((4, 3), label, fill=(232, 232, 232))
    return c


def sheets(table: dict) -> None:
    names = variants()
    for shot in SHOTS:
        box = crop_box(shot)
        cols = 3
        for kind in ("sheet", "crop"):
            tiles = []
            for v in names:
                im = Image.open(STILLS / v / f"{shot}.jpg").convert("RGB")
                d = table[shot].get(v)
                tag = f"{v}" + (f"  sky diff mean {d['mean']} max {d['max']}" if d else "")
                if kind == "crop":
                    tiles.append(tile(im.crop(box), tag, (640, 400)))
                else:
                    tiles.append(tile(im, tag, (im.width // 2, im.height // 2)))
            w, h = tiles[0].size
            rows = (len(tiles) + cols - 1) // cols
            page = Image.new("RGB", (w * cols, h * rows), (16, 16, 16))
            for i, t in enumerate(tiles):
                page.paste(t, ((i % cols) * w, (i // cols) * h))
            page.save(HERE / f"{kind}-{shot}.jpg", quality=86)
            print(f"wrote {kind}-{shot}.jpg {page.size}")


if __name__ == "__main__":
    t = diff_table()
    (HERE / "look-diff.json").write_text(json.dumps(t, indent=1) + "\n")
    sheets(t)
