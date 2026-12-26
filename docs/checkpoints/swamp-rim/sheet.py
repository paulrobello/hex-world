"""Contact sheet for the swamp's rim tufts, paler sedge and frozen pools (sheet.jpg), each "before" from the same
camera with the base commit's build, and pair.jpg, ref-1 beside the engine before and after from its angle. Run from
the repo root: python3 docs/checkpoints/swamp-rim/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
DOCS = ROOT / "docs/checkpoints/swamp-rim"
REF = ROOT / "assets-source/refs/swamp/ref-1.jpg"
VIEWS = [
    ("one-50", "one tile from the play camera, 50 m"), ("one-110", "the same tile from 110 m"),
    ("pool-50", "the pool tile from 50 m"), ("pool-110", "the pool tile from 110 m"),
    ("group", "a group, high play camera"), ("group-top", "the group from above"),
    ("rim-close", "the rim from 22 m"), ("sedge-26", "sedge and rim from 26 m"),
    ("meadow-seam", "the meadow border"), ("forest-seam", "the forest border"),
    ("desert-seam", "the desert border"), ("tundra-seam", "the tundra border"),
    ("swamp-seam", "between two swamp tiles: no tufts"), ("eye-rim", "eye level, from the grass"),
    ("eye-peat", "eye level, from the peat"), ("far-180", "180 m away (LOD1)"),
    ("autumn-close", "autumn, close"), ("autumn-group", "autumn, group"),
    ("winter-close", "winter, close"), ("winter-one-50", "winter, one tile from 50 m"),
    ("winter-pool-close", "frozen pools, close"), ("winter-pool-bank", "a frozen bank, closer"),
    ("winter-pool-play", "frozen pools, play camera"), ("winter-group", "winter, group"),
]
# Native-size cuts of the sedge at 50 and 110 m, enlarged: (view, box, label).
CUTS = [("pool-50", (640, 330, 960, 530), "sedge at 50 m, enlarged"), ("pool-110", (660, 420, 860, 545), "sedge at 110 m, enlarged")]
W, H, PAD, LABEL, COLS = 800, 500, 12, 28, 4

cells = []
for name, label in VIEWS:
    for pre, tag in (("before-", "BEFORE: "), ("", "AFTER: ")):
        cells.append((Image.open(DOCS / f"{pre}{name}.jpg").convert("RGB"), tag + label))
for name, box, label in CUTS:
    for pre, tag in (("before-", "BEFORE: "), ("", "AFTER: ")):
        cells.append((Image.open(DOCS / f"{pre}{name}.jpg").convert("RGB").crop(box).resize((W, H), Image.NEAREST), tag + label))
rows = (len(cells) + COLS - 1) // COLS
sheet = Image.new("RGB", (COLS * (W + PAD) + PAD, rows * (H + LABEL + PAD) + PAD), (30, 30, 30))
draw = ImageDraw.Draw(sheet)
for i, (img, label) in enumerate(cells):
    img.thumbnail((W, H))
    x, y = PAD + (i % COLS) * (W + PAD), PAD + (i // COLS) * (H + LABEL + PAD)
    sheet.paste(img, (x + (W - img.width) // 2, y + LABEL + (H - img.height) // 2))
    draw.text((x + 4, y + 6), label, fill=(230, 230, 230))
sheet.save(DOCS / "sheet.jpg", quality=82)

ph = 620
parts = [Image.open(REF).convert("RGB")] + [Image.open(DOCS / f"{p}ref-angle.jpg").convert("RGB").crop((250, 60, 1350, 880)) for p in ("before-", "")]
parts = [p.resize((round(p.width * ph / p.height), ph), Image.LANCZOS) for p in parts]
pair = Image.new("RGB", (sum(p.width for p in parts) + 2 * PAD, ph + LABEL), (30, 30, 30))
draw, x = ImageDraw.Draw(pair), 0
for p, label in zip(parts, ("ref-1 (approved)", "the engine before", "the engine after")):
    pair.paste(p, (x, LABEL))
    draw.text((x + 4, 8), label, fill=(230, 230, 230))
    x += p.width + PAD
pair.save(DOCS / "pair.jpg", quality=88)
