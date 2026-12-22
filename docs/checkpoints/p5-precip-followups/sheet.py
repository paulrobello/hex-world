"""Owner review sheet for the P5 precipitation follow-ups (`sheet.jpg`, owner PQ-E O1 and PQ-F O1):
each row pairs a `before/` still (the pre-change binary and checkout) with its `after/` still
(`make shots-precip`'s follow-up run), same script, camera and fixed clocks. The sea crops are
2x zooms of one region. Usage (repo root, needs Pillow):
python3 docs/checkpoints/p5-precip-followups/sheet.py
"""

from __future__ import annotations

import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
W, H, BAR = 640, 400, 22
# (still, label, crop box in the 1280x800 frame or None for the whole frame)
ROWS: list[tuple[str, str, tuple[int, int, int, int] | None]] = [
    ("fu-play-clear", "play camera, clear (unchanged)", None),
    ("fu-play-fog-0.6", "play camera, fog 0.6", None),
    ("fu-play-fog-1.0", "play camera, fog 1.0", None),
    ("fu-play-storm", "play camera, storm 1.0", None),
    ("fu-play-rain-1.0", "play camera, rain 1.0 (fog unchanged)", None),
    ("fu-horizon-fog-0.6", "horizon, fog 0.6", None),
    ("fu-horizon-storm", "horizon, storm 1.0", None),
    ("fu-walk-fog-0.6", "walk, fog 0.6", None),
    ("fu-walk-storm", "walk, storm 1.0", None),
    ("fu-sea-play-rain", "sea from the play camera, rain 1.0", None),
    ("fu-sea-play-rain", "sea from the play camera, rain 1.0 (2x crop)", (400, 100, 720, 300)),
    ("fu-sea-close-rain", "sea from 6 m, rain 1.0", None),
    ("fu-river-rain", "river, rain 1.0 (rings unchanged)", None),
]


def cell(path: pathlib.Path, label: str, box: tuple[int, int, int, int] | None) -> Image.Image:
    c = Image.new("RGB", (W, H + BAR), (24, 24, 24))
    if path.exists():
        with Image.open(path) as im:
            im = im.convert("RGB")
            if box:
                im = im.crop(box)
            im = im.resize((W, H)) if box else im
            im.thumbnail((W, H))
            c.paste(im, ((W - im.width) // 2, BAR + (H - im.height) // 2))
    else:
        label += " (missing)"
    ImageDraw.Draw(c).text((6, 5), label, fill=(232, 232, 232))
    return c


def main() -> None:
    sheet = Image.new("RGB", (W * 2, (H + BAR) * len(ROWS)), (16, 16, 16))
    for i, (name, label, box) in enumerate(ROWS):
        for j, side in enumerate(("before", "after")):
            sheet.paste(cell(HERE / side / f"{name}.jpg", f"{side}: {label}", box), (j * W, i * (H + BAR)))
    sheet.save(HERE / "sheet.jpg", quality=86)
    print(f"wrote {HERE / 'sheet.jpg'} ({sheet.width}x{sheet.height})")


if __name__ == "__main__":
    main()
