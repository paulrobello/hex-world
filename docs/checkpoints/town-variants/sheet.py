"""The town variants' review sheet: the approved references, each variant beside its original in the engine
(MiniMac, --tilt off; make_shots.py), and the shipped tile's street with the variants drawn in it.

    uv run --with pillow python docs/checkpoints/town-variants/sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
REFS = HERE.parents[2] / "assets-source/refs/town_street"
CELLS = [
    ((REFS / "ref-1.jpg", (735, 190, 1180, 780)), "ref-1 crop: the house"),
    ((REFS / "ref-1.jpg", (1300, 520, 1610, 780)), "ref-1 crop: sage shopfront"),
    (REFS / "ref-3.jpg", "approved ref-3 (shopfront)"),
    (HERE / "shops-row.jpg", "sage | original | cream"),
    (HERE / "shops-sage.jpg", "town_shop_sage, 4.6 m"),
    (HERE / "shops-cream.jpg", "town_shop_cream, 4.6 m"),
    (HERE / "shops-sage-eye.jpg", "sage beside the original, 1.7 m eye"),
    (HERE / "shops-cream-eye.jpg", "cream beside the original, 1.7 m eye"),
    (HERE / "houses-row.jpg", "original | town_house_mirror"),
    (HERE / "houses-mirror-eye.jpg", "town_house_mirror, 1.7 m eye"),
    (HERE / "houses-mirror-stack.jpg", "the mirrored stack between the two"),
    (HERE / "houses-backs.jpg", "houses, backs (shade side)"),
    (HERE / "shops-backs.jpg", "shops, backs (shade side)"),
    ((HERE / "shops-lod1.jpg", (690, 435, 910, 555)), "shops at 180 m (LOD1), enlarged"),
    (HERE / "shops-night.jpg", "shops, night"),
    (HERE / "houses-night.jpg", "houses, night"),
    (HERE / "street-play.jpg", "four town streets, play distance"),
    (HERE / "street-north.jpg", "the north side"),
    (HERE / "street-road.jpg", "from the road"),
    (HERE / "street-night.jpg", "the street at night"),
]
W, H, CAP, COLS = 600, 375, 26, 4


def main() -> None:
    rows = (len(CELLS) + COLS - 1) // COLS
    sheet = Image.new("RGB", (COLS * W, rows * (H + CAP)), (24, 24, 24))
    d = ImageDraw.Draw(sheet)
    for i, (path, cap) in enumerate(CELLS):
        x, y = (i % COLS) * W, (i // COLS) * (H + CAP)
        path, box = path if isinstance(path, tuple) else (path, None)
        im = Image.open(path).convert("RGB")
        if box:
            im = im.crop(box)  # in the source image's own pixels
            k = min(W / im.width, H / im.height)
            im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
        im.thumbnail((W - 8, H))
        sheet.paste(im, (x + (W - im.width) // 2, y + CAP + (H - im.height) // 2))
        d.text((x + 6, y + 6), cap, fill=(230, 230, 230))
    sheet.save(HERE / "sheet.jpg", quality=85)


main()
