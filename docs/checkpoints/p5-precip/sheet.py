"""Owner review sheet for P5 precipitation (`sheet.jpg`): the town under each weather, the horizon
under clear, fog and storm with the lightning pulse's brightest frame, then the close-ups, from the
JPEGs `make shots-precip` writes beside this file. The brightest `precip-flash-*` frame (mean luma
from `precip-lightning-shots.json`) stands for the pulse. Usage (repo root, needs Pillow):
python3 docs/checkpoints/p5-precip/sheet.py
"""

from __future__ import annotations

import json
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
W, H, BAR = 480, 300, 22


def brightest_flash() -> tuple[str, str]:
    """The lightning burst's brightest frame and a label giving its luma against the first."""
    frames = json.loads((HERE / "precip-lightning-shots.json").read_text())["attempts"][-1]["frames"]
    luma = {name: rec["luma"] for name, rec in frames.items()}
    first = min(luma)
    peak = max(luma, key=luma.get)
    return peak, f"storm, lightning pulse ({peak[-2:]}: luma {luma[peak]:.3f} vs {luma[first]:.3f})"


FLASH, FLASH_LABEL = brightest_flash()
ROWS: list[list[tuple[str | None, str]]] = [
    [("precip-clear", "clear, noon (baseline)"), ("precip-rain-0.6", "rain 0.6"),
     ("precip-rain-1.0", "rain 1.0"), ("precip-snow-0.6", "winter, snow 0.6, snow lying 0.6")],
    [("precip-horizon-clear", "horizon, clear"), ("precip-fog-0.6", "fog 0.6: no visible change on this world (README)"),
     ("precip-storm", "horizon, storm 1.0"), (FLASH, FLASH_LABEL)],
    [("precip-close-river-dry", "river, dry"), ("precip-close-river-rings", "river, rain 1.0"),
     ("precip-close-sea-dry", "sea, dry"), ("precip-close-sea-rings", "sea, rain 1.0")],
    [("precip-close-ground-dry", "road and meadow, dry"), ("precip-close-ground-wet", "road and meadow, rain 1.0, wet"),
     ("precip-close-ground-snow", "road and cars, winter snow (PQ-A)"), ("precip-close-roofs-snow", "houses, winter snow")],
    [("precip-close-river-ice-snow", "frozen river, winter snow"), ("precip-tunnel-dry", "tunnel mouth, dry"),
     ("precip-tunnel-rain", "tunnel mouth, rain 1.0"), ("precip-tunnel-inside-rain", "inside the bore, rain 1.0: dry")],
]


def cell(name: str | None, label: str) -> Image.Image:
    c = Image.new("RGB", (W, H + BAR), (24, 24, 24))
    if name is None:
        return c
    path = HERE / f"{name}.jpg"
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
    sheet = Image.new("RGB", (W * 4, (H + BAR) * len(ROWS)), (16, 16, 16))
    for y, row in enumerate(ROWS):
        for x, (name, label) in enumerate(row):
            sheet.paste(cell(name, label), (x * W, y * (H + BAR)))
    sheet.save(HERE / "sheet.jpg", quality=85)
    print(f"wrote {HERE / 'sheet.jpg'}")


if __name__ == "__main__":
    main()
