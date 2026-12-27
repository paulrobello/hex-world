"""The town buildings review sheet: the approved references, the textured EEVEE stills and the in-engine shots
(MiniMac, --tilt off, town.json and town-night.json), captioned, in a 4-column grid. The shots place a house and
a shop on each side of the kit scenario's road tile, with no pavement yet.

    python3 docs/checkpoints/town-buildings/sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REFS = ROOT / "assets-source/refs/town_street"
CELLS = [
    (REFS / "ref-1.jpg", "approved ref-1 (street)"),
    ((REFS / "ref-1.jpg", (735, 190, 1180, 780)), "ref-1 crop: the house"),
    ((REFS / "ref-1.jpg", (1300, 250, 1610, 780)), "ref-1 crop: the shop"),
    (REFS / "ref-3.jpg", "approved ref-3 (shopfront)"),
    (HERE / "town_house-hero.jpg", "EEVEE: house"),
    (HERE / "town_house-back.jpg", "EEVEE: house, back (shade side)"),
    (HERE / "town_shop-hero.jpg", "EEVEE: shop"),
    (HERE / "town_shop-back.jpg", "EEVEE: shop, back (shade side)"),
    (HERE / "town-fronts.jpg", "engine: the pair from the road"),
    (HERE / "town-eye-house.jpg", "engine: 1.7 m eye, house"),
    (HERE / "town-eye-shop.jpg", "engine: 1.7 m eye, shop"),
    (HERE / "town-close-shopfront.jpg", "engine: 3 m, shopfront"),
    (HERE / "town-close-house.jpg", "engine: 5 m, house front"),
    (HERE / "town-play.jpg", "engine: play distance, approved houses behind"),
    (HERE / "town-scale.jpg", "engine: beside the approved bakery"),
    (HERE / "town-backs-sun.jpg", "engine: backs, sun side"),
    (HERE / "town-backs-shade.jpg", "engine: backs, shade side"),
    (HERE / "night/town-night.jpg", "engine: night, windows lit"),
]
W, H, CAP, COLS = 480, 300, 26, 4


def main():
    rows = (len(CELLS) + COLS - 1) // COLS
    sheet = Image.new("RGB", (COLS * W, rows * (H + CAP)), (24, 24, 24))
    d = ImageDraw.Draw(sheet)
    for i, (path, cap) in enumerate(CELLS):
        x, y = (i % COLS) * W, (i // COLS) * (H + CAP)
        path, box = path if isinstance(path, tuple) else (path, None)
        im = Image.open(path).convert("RGB")
        if box:
            k = im.width / 2400  # crops are given in the 2400 px original
            im = im.crop(tuple(round(v * k) for v in box))
        im.thumbnail((W, H))
        sheet.paste(im, (x + (W - im.width) // 2, y + CAP + (H - im.height) // 2))
        d.text((x + 6, y + 6), cap, fill=(230, 230, 230))
    sheet.save(HERE / "sheet.jpg", quality=85)


main()
