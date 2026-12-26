"""Contact sheet for the swamp's softer peat edge and rim (sheet.jpg): each view before (ba9d7b5's build) and after,
from the same camera, then native-size cuts of the 110 m views, enlarged. Run from the repo root:
python3 docs/checkpoints/swamp-blend/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

DOCS = pathlib.Path(__file__).resolve().parent
CUTS = [
    ("one-110", (630, 380, 970, 592), "one tile from 110 m, enlarged"),
    ("pool-110", (610, 380, 990, 618), "the pool tile from 110 m, enlarged"),
    ("group", (560, 200, 960, 450), "the group from 110 m, enlarged"),
    ("winter-one-110", (630, 380, 970, 592), "winter, one tile from 110 m, enlarged"),
]
VIEWS = [
    ("one-110", "one tile from the high play camera, 110 m"), ("one-50", "the same tile from 50 m"),
    ("one-top", "the same tile from above"), ("pool-110", "the pool tile from 110 m"),
    ("group", "a group, high play camera"), ("group-top", "the group from above"),
    ("rim-close", "the rim from 22 m"), ("swamp-seam", "between two swamp tiles"),
    ("meadow-seam", "the meadow border"), ("forest-seam", "the forest border"),
    ("desert-seam", "the desert border"), ("tundra-seam", "the tundra border"),
    ("eye-rim", "eye level, from the grass"), ("eye-peat", "eye level, from the peat"),
    ("eye-sun", "eye level, toward the noon sun"), ("eye-late", "eye level, toward the sun at 17:00"),
    ("eye-sun-wet", "rain, toward the noon sun"), ("wet-one-110", "rain, one tile from 110 m"),
    ("wet-group", "rain, group"), ("night-one-110", "night, one tile from 110 m"),
    ("night-group", "night, group"), ("autumn-one-110", "autumn, one tile from 110 m"),
    ("autumn-group", "autumn, group"), ("winter-one-110", "winter, one tile from 110 m"),
    ("winter-one-50", "winter, one tile from 50 m"), ("winter-group", "winter, group"),
]
W, H, PAD, LABEL, COLS = 800, 500, 12, 28, 4

cells = []
for name, box, label in [*CUTS, *((n, None, text) for n, text in VIEWS)]:
    for pre, tag in (("before-", "BEFORE: "), ("", "AFTER: ")):
        img = Image.open(DOCS / f"{pre}{name}.jpg").convert("RGB")
        if box:
            img = img.crop(box).resize((W, round(W * (box[3] - box[1]) / (box[2] - box[0]))), Image.LANCZOS)
        cells.append((img, tag + label))
rows = (len(cells) + COLS - 1) // COLS
sheet = Image.new("RGB", (COLS * (W + PAD) + PAD, rows * (H + LABEL + PAD) + PAD), (30, 30, 30))
draw = ImageDraw.Draw(sheet)
for i, (img, label) in enumerate(cells):
    img.thumbnail((W, H))
    x, y = PAD + (i % COLS) * (W + PAD), PAD + (i // COLS) * (H + LABEL + PAD)
    sheet.paste(img, (x + (W - img.width) // 2, y + LABEL + (H - img.height) // 2))
    draw.text((x + 4, y + 6), label, fill=(230, 230, 230))
sheet.save(DOCS / "sheet.jpg", quality=82)
