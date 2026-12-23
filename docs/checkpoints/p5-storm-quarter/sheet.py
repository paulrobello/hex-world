#!/usr/bin/env python3
"""Look differences and comparison sheets of the quarter-resolution storm clouds (owner SBQ3 O1).

Reads PNG frames of one script per tree from `<frames>/<size>/<tree>/` (`main`, `bilinear`: variant.py's
plain upsample, `new`) and writes beside this file: `sheet-<shot>.jpg` (the three whole frames),
`crop-<shot>-<size>.jpg` (a native-resolution crop of the busiest cloud edges, enlarged without
smoothing), `strip-pan.jpg` and `strip-drift.jpg` (consecutive frames of one crop, and what changes
between them beyond main's own change, eight times over) and `look-diff.json`. The sky is the rows the
clouds can reach (rays more than MIN_RAY_Y up). Needs Pillow and numpy.
Usage: python3 sheet.py <frames>
"""

from __future__ import annotations

import json
import math
import pathlib
import sys

import numpy as np
from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
FRAMES = pathlib.Path(sys.argv[1])
TREES = {
    "main": "main: full resolution",
    "bilinear": "quarter, plain bilinear",
    "new": "quarter, edge-aware (this branch)",
}
SIZES = ("2560x1440", "1280x800")
# The pitch of each camera (degrees): what puts the cloud rows in the frame.
PITCH = {"horizon": -11.0, "sky": math.degrees(math.atan2(25.0, 98.17))}
MIN_RAY_Y = 0.05
BAR = 22


def load(size: str, tree: str, shot: str) -> np.ndarray:
    with Image.open(FRAMES / size / tree / f"{shot}.png") as im:
        return np.asarray(im.convert("RGB"), dtype=np.int16)


def cloud_rows(cam: str, height: int) -> int:
    """Rows from the top of the frame, at its middle column, whose rays climb more than MIN_RAY_Y."""
    if cam not in PITCH:
        return 0
    t = math.tan(math.asin(MIN_RAY_Y) - math.radians(PITCH[cam]))
    return max(
        0, min(height, round(height * (0.5 - 0.5 * t / math.tan(math.radians(22.5)))))
    )


def tile(px: np.ndarray, label: str, scale: float) -> Image.Image:
    im = Image.fromarray(np.clip(px, 0, 255).astype(np.uint8))
    size = (round(im.width * scale), round(im.height * scale))
    im = im.resize(size, Image.NEAREST if scale >= 1 else Image.LANCZOS)
    page = Image.new("RGB", (im.width, im.height + BAR), (24, 24, 24))
    page.paste(im, (0, BAR))
    ImageDraw.Draw(page).text((6, 5), label, fill=(232, 232, 232))
    return page


def grid(tiles: list[Image.Image], cols: int, path: pathlib.Path) -> None:
    w, h = tiles[0].size
    page = Image.new(
        "RGB",
        (w * cols + 4 * (cols - 1), (h + 4) * -(-len(tiles) // cols) - 4),
        (200, 200, 200),
    )
    for i, t in enumerate(tiles):
        page.paste(t, ((i % cols) * (w + 4), (i // cols) * (h + 4)))
    page.save(path, quality=90)
    print(path.name, page.size)


def busiest(px: np.ndarray, rows: int, w: int, h: int) -> tuple[int, int]:
    """The top left of the w x h window with the most edge in the cloud rows."""
    gy, gx = np.gradient(px.mean(axis=2))
    g = np.hypot(gx, gy)
    spots = [
        (x, y)
        for y in range(0, max(1, rows - h + 1), 20)
        for x in range(0, px.shape[1] - w + 1, 40)
    ]
    return max(spots, key=lambda s: g[s[1] : s[1] + h, s[0] : s[0] + w].sum())


def stats(a: np.ndarray, b: np.ndarray) -> dict:
    d = np.abs(a - b).max(axis=2)
    return {
        "mean": round(float(d.mean()), 3),
        "max": int(d.max()),
        "over_16_pct": round(float((d > 16).mean() * 100), 3),
    }


def stills() -> dict:
    out: dict = {}
    for size in SIZES:
        for cam in ("horizon", "play", "sky"):
            for weather in ("clear", "storm", "c85", "c60"):
                shot = f"sq-{cam}-{weather}"
                px = {t: load(size, t, shot) for t in TREES}
                rows = cloud_rows(cam, px["main"].shape[0])
                row = {
                    "identical_to_main": bool((px["new"] == px["main"]).all()),
                    "cloud_rows": rows,
                }
                if rows and weather != "clear":
                    row |= {
                        t: stats(px[t][:rows], px["main"][:rows])
                        for t in ("bilinear", "new")
                    }
                elif not row["identical_to_main"]:
                    row["new"] = stats(px["new"], px["main"])
                out[f"{shot} {size}"] = row
                if weather == "clear":
                    continue
                if size == SIZES[0]:
                    grid(
                        [tile(px[t], f"{TREES[t]}  |  {shot}", 0.375) for t in TREES],
                        3,
                        HERE / f"sheet-{shot}.jpg",
                    )
                if rows:
                    w, h = 260, min(200, rows)
                    x, y = busiest(px["main"][:rows], rows, w, h)
                    grid(
                        [
                            tile(
                                px[t][y : y + h, x : x + w],
                                f"{TREES[t]}  |  {shot} {size}, 3x",
                                3,
                            )
                            for t in TREES
                        ],
                        3,
                        HERE / f"crop-{shot}-{size}.jpg",
                    )
    return out


def motion() -> dict:
    out: dict = {}
    for size in SIZES:
        for kind in ("pan", "drift"):
            shots = [f"sq-{kind}-{i:02d}" for i in range(8)]
            px = {t: [load(size, t, s) for s in shots] for t in TREES}
            rows = cloud_rows("horizon", px["main"][0].shape[0])
            x, y = busiest(px["main"][0][:rows], rows, 200, 120)
            tiles = []
            for t in ("bilinear", "new"):
                err = [px[t][i][:rows] - px["main"][i][:rows] for i in range(8)]
                step = [np.abs(err[i] - err[i - 1]).max(axis=2) for i in range(1, 8)]
                own = [
                    np.abs(px[t][i][:rows] - px[t][i - 1][:rows]).max(axis=2)
                    for i in range(1, 8)
                ]
                ref = [
                    np.abs(px["main"][i][:rows] - px["main"][i - 1][:rows]).max(axis=2)
                    for i in range(1, 8)
                ]
                out[f"{kind} {size} {t}"] = {
                    "frame_change_mean": round(float(np.mean(own)), 3),
                    "main_frame_change_mean": round(float(np.mean(ref)), 3),
                    "beyond_main_mean": round(float(np.mean(step)), 3),
                    "beyond_main_max": int(np.max(step)),
                    "beyond_main_over_8_pct": round(
                        float(np.mean([(s > 8).mean() for s in step]) * 100), 3
                    ),
                }
                if size == SIZES[1]:
                    tiles += [
                        tile(
                            np.repeat(step[i][y : y + 120, x : x + 200, None], 3, 2)
                            * 8,
                            f"{t}: change beyond main x8, {i}-{i + 1}",
                            2,
                        )
                        for i in range(4)
                    ]
            if size == SIZES[1]:
                pics = [
                    tile(px[t][i][y : y + 120, x : x + 200], f"{t}, frame {i}", 2)
                    for t in TREES
                    for i in range(4)
                ]
                grid(pics + tiles, 4, HERE / f"strip-{kind}.jpg")
    return out


if __name__ == "__main__":
    result = {"stills": stills(), "motion": motion()}
    for shot in ("sq-horizon-resized", "sq-export-2x"):
        for size in SIZES:
            a, b = load(size, "new", shot), load(size, "main", shot)
            result["stills"][f"{shot} {size}"] = {
                "new": stats(
                    a[: cloud_rows("horizon", len(a))],
                    b[: cloud_rows("horizon", len(b))],
                )
            }
    (HERE / "look-diff.json").write_text(json.dumps(result, indent=1) + "\n")
