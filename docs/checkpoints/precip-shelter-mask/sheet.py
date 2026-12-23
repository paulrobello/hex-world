#!/usr/bin/env python3
"""Contact sheets for the shelter mask: python3 sheet.py [<before-dir>] [<after-dir>]

`sheet-snow.jpg` and `sheet-rain.jpg`: one row per view, before the mask (left) and after it (right),
each frame at 640x400. Before frames default to `before/` beside this file, after frames to this folder.
"""

from __future__ import annotations

import pathlib
import sys

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).parent
VIEWS = ["station", "station-eaves", "viaduct-l1", "road-bridge", "road-bridge-low", "rail-bridge"]
W, H, LABEL = 640, 400, 22


def frame(d: pathlib.Path, view: str, arm: str) -> Image.Image:
    return Image.open(d / f"mask-{view}-{arm}.jpg").convert("RGB").resize((W, H), Image.LANCZOS)


def sheet(before: pathlib.Path, after: pathlib.Path, arm: str) -> pathlib.Path:
    out = Image.new("RGB", (2 * W, len(VIEWS) * (H + LABEL)), (18, 18, 18))
    draw = ImageDraw.Draw(out)
    for row, view in enumerate(VIEWS):
        y = row * (H + LABEL)
        for col, (d, tag) in enumerate(((before, "before (ef35a01)"), (after, "after (mask)"))):
            draw.text((col * W + 8, y + 5), f"{view} {arm}, {tag}", fill=(230, 230, 230))
            out.paste(frame(d, view, arm), (col * W, y + LABEL))
    path = HERE / f"sheet-{arm}.jpg"
    out.save(path, quality=85)
    return path


if __name__ == "__main__":
    before = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "before"
    after = pathlib.Path(sys.argv[2]) if len(sys.argv) > 2 else HERE
    for arm in ("snow", "rain"):
        print(sheet(before, after, arm))
