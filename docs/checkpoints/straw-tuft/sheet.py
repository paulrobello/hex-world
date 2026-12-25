"""Review sheet for the desert rim's straw tufts: the approved reference beside the in-engine views of
straw-tuft.json, each "before" from the same camera with the base commit's build. Run from the repo root:
python3 docs/checkpoints/straw-tuft/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
DOCS = ROOT / "docs/checkpoints/straw-tuft"
REF = ROOT / "assets-source/refs/desert/ref-1.jpg"
CELLS = [
    (REF, "ref-1 (approved): dry straw between the sand and the grass"),
    ("rim-close", "the meadow border of one desert tile, about 26 m from the camera"),
    ("before-one", "BEFORE: one tile from the play camera"),
    ("one", "AFTER: the same camera"),
    ("before-group", "BEFORE: a group from the play camera"),
    ("group", "AFTER: the same camera"),
    ("before-group-top", "BEFORE: the group from above"),
    ("group-top", "AFTER: the same camera"),
    ("before-meadow-seam", "BEFORE: the meadow border"),
    ("meadow-seam", "AFTER: the meadow border, a mostly bare stretch"),
    ("before-forest-seam", "BEFORE: the forest border"),
    ("forest-seam", "AFTER: the forest border"),
    ("seam-close", "the seam between two desert tiles: no tufts"),
    ("corner", "a group's corner: the tufts stop where the overlay starts"),
    ("neighbour-0-before", "a rim before a desert is placed beside it"),
    ("neighbour-1-placed", "a desert placed there: the shared edge is bare"),
    ("neighbour-2-removed", "undone: the same tufts are back"),
    ("eye-rim", "walk mode, eye level, from the grass"),
    ("eye-sand", "walk mode, eye level, from the sand"),
    ("autumn", "autumn"),
    ("winter", "winter"),
    ("night", "night, 10 PM"),
    ("before-far-180", "BEFORE: 180 m away (LOD1)"),
    ("far-180", "AFTER: 180 m away (LOD1)"),
    ("before-far-430", "BEFORE: 430 m away (LOD2)"),
    ("far-430", "AFTER: 430 m away (LOD2)"),
]
W, H, PAD, LABEL = 800, 500, 12, 28
rows = (len(CELLS) + 1) // 2
sheet = Image.new("RGB", (2 * (W + PAD) + PAD, rows * (H + LABEL + PAD) + PAD), (30, 30, 30))
draw = ImageDraw.Draw(sheet)
for i, (path, label) in enumerate(CELLS):
    img = Image.open(path if isinstance(path, pathlib.Path) else DOCS / f"{path}.jpg").convert("RGB")
    img.thumbnail((W, H))
    x, y = PAD + (i % 2) * (W + PAD), PAD + (i // 2) * (H + LABEL + PAD)
    sheet.paste(img, (x + (W - img.width) // 2, y + LABEL + (H - img.height) // 2))
    draw.text((x + 4, y + 6), label, fill=(230, 230, 230))
sheet.save(DOCS / "sheet.jpg", quality=85)
print("wrote", DOCS / "sheet.jpg")
