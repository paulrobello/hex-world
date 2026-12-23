"""Owner review sheet for the storm frame budget (`sheet.jpg`, owner PFQ4 O1): each row pairs a
`before/` still (main's binary and checkout, `9358c02`) with its `after/` still (this branch),
same script (`storm-budget.json`), camera and fixed clocks. Usage (repo root, needs Pillow):
python3 docs/checkpoints/p5-storm-budget/sheet.py
"""

from __future__ import annotations

import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
W, H, BAR = 640, 400, 22
ROWS: list[tuple[str, str]] = [
    ("sb-play-storm", "play camera, storm 1.0"),
    ("sb-play-rain-1.0", "play camera, rain 1.0"),
    ("sb-horizon-storm", "horizon, storm 1.0"),
    ("sb-horizon-rain-1.0", "horizon, rain 1.0"),
    ("sb-perf-storm", "perf camera, storm 1.0"),
    ("sb-perf-rain-1.0", "perf camera, rain 1.0"),
    ("sb-walk-storm", "walk, storm 1.0"),
    ("sb-walk-rain-1.0", "walk, rain 1.0"),
]


def cell(path: pathlib.Path, label: str) -> Image.Image:
    c = Image.new("RGB", (W, H + BAR), (24, 24, 24))
    if path.exists():
        with Image.open(path) as im:
            im = im.convert("RGB")
            im.thumbnail((W, H))
            c.paste(im, ((W - im.width) // 2, BAR + (H - im.height) // 2))
    else:
        label += " (missing)"
    ImageDraw.Draw(c).text((6, 5), label, fill=(232, 232, 232))
    return c


def main() -> None:
    sheet = Image.new("RGB", (W * 2, (H + BAR) * len(ROWS)), (16, 16, 16))
    for i, (name, label) in enumerate(ROWS):
        for j, side in enumerate(("before", "after")):
            sheet.paste(cell(HERE / side / f"{name}.jpg", f"{side}: {label}"), (j * W, i * (H + BAR)))
    sheet.save(HERE / "sheet.jpg", quality=86)
    print(f"wrote {HERE / 'sheet.jpg'} ({sheet.width}x{sheet.height})")


if __name__ == "__main__":
    main()
