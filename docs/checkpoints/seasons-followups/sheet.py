"""Owner review sheet for the seasons follow-ups (`sheet.jpg`, owner SQ11 O2 and SQ8 O2): each row
pairs a `before/` still (the base binary and checkout) with its `after/` still (`make
shots-seasons-followups`), same scripts, cameras and fixed clocks. Usage (repo root, needs Pillow):
python3 docs/checkpoints/seasons-followups/sheet.py
"""

from __future__ import annotations

import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
W, H, BAR = 640, 400, 22
ROWS: list[tuple[str, str]] = [
    ("play-summer-noon", "summer, play overview (must not change)"),
    ("play-autumn-noon", "autumn, play overview"),
    ("play-autumn-oak", "autumn, oak tile"),
    ("play-autumn-dusk", "autumn, play overview at 17:30"),
    ("kit-autumn-oaks", "autumn, hero oak"),
    ("kit-autumn-grove", "autumn, scatter oaks and a spruce"),
    ("kit-autumn-hedge", "autumn, hedges and the hedgerow oak"),
    ("kit-autumn-verge", "autumn, verge bushes"),
    ("kit-autumn-wheat", "autumn, wheat field (straw, SFQ3)"),
    ("kit-autumn-dunes", "autumn, marram (straw, SFQ3)"),
    ("kit-summer-wheat", "summer, wheat field (must not change)"),
    ("kit-autumn-oaks-dusk", "autumn, hero oak at 17:30"),
    ("play-winter-flowers", "winter, scattered meadow wildflowers"),
    ("play-winter-close", "winter, low camera over the road"),
    ("kit-winter-flowers", "winter, showcase wildflowers"),
    ("kit-winter-station", "winter, station flower boxes (SFQ4)"),
    ("kit-autumn-station", "autumn, station flower boxes"),
    ("kit-summer-flowers", "summer, showcase wildflowers (must not change)"),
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
            sheet.paste(
                cell(HERE / side / f"{name}.jpg", f"{side}: {label}"),
                (j * W, i * (H + BAR)),
            )
    sheet.save(HERE / "sheet.jpg", quality=86)
    print(f"wrote {HERE / 'sheet.jpg'} ({sheet.width}x{sheet.height})")


if __name__ == "__main__":
    main()
