"""Review sheet for the desert ground (P6, refs approved 2026-12-24): the approved references beside the
matching in-engine views from desert.json. Run from the repo root after the shots:
python3 docs/checkpoints/desert/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
DOCS = ROOT / "docs/checkpoints/desert"
REFS = ROOT / "assets-source/refs/desert"
CELLS = [
    (REFS / "ref-1.jpg", "ref-1 (approved): the ground"),
    (DOCS / "desert-one.jpg", "one desert tile in meadow"),
    (REFS / "ref-2.jpg", "ref-2 (approved): the rim goes between desert tiles, stays outside"),
    (DOCS / "desert-group.jpg", "a group of deserts beside meadow, forest and road"),
    (DOCS / "desert-group-top.jpg", "the group from above"),
    (DOCS / "desert-seam-close.jpg", "desert to desert seam, close up"),
    (DOCS / "desert-seam-low.jpg", "the same seam, low"),
    (DOCS / "desert-meadow-seam.jpg", "desert to meadow seam"),
    (DOCS / "desert-forest-seam.jpg", "desert to forest seam"),
    (DOCS / "desert-road.jpg", "road tiles through the desert"),
    (DOCS / "desert-eye.jpg", "walk mode, on the sand"),
    (DOCS / "desert-eye-rim.jpg", "walk mode, over the rim"),
    (REFS / "ref-3.jpg", "ref-3 (approved): the scatter pieces"),
    (DOCS / "desert-props-play.jpg", "the props on the sand, play distance"),
    (DOCS / "desert-props-eye.jpg", "the props at eye level"),
    (DOCS / "desert-props-slope.jpg", "cactus and stones on a dune's flank"),
    (DOCS / "desert-props-slope-cactus.jpg", "a saguaro on a dune's crest"),
    (DOCS / "desert-sandstone-close.jpg", "the large sandstone, close up"),
    (DOCS / "desert-sandstone-close-back.jpg", "the same stone, the other side"),
    (DOCS / "desert-props-autumn.jpg", "the props in autumn"),
    (DOCS / "desert-props-winter.jpg", "the props in winter"),
    (DOCS / "desert-winter.jpg", "winter"),
    (DOCS / "desert-wet.jpg", "after rain"),
    (DOCS / "desert-night.jpg", "night, 10 PM"),
    (DOCS / "desert-lod2-far.jpg", "every tile forced to LOD2"),
]
W, H, PAD, LABEL = 800, 500, 12, 28
cols, rows = 2, (len(CELLS) + 1) // 2
sheet = Image.new("RGB", (cols * (W + PAD) + PAD, rows * (H + LABEL + PAD) + PAD), (30, 30, 30))
draw = ImageDraw.Draw(sheet)
for i, (path, label) in enumerate(CELLS):
    img = Image.open(path).convert("RGB")
    img.thumbnail((W, H))
    x, y = PAD + (i % cols) * (W + PAD), PAD + (i // cols) * (H + LABEL + PAD)
    sheet.paste(img, (x + (W - img.width) // 2, y + LABEL + (H - img.height) // 2))
    draw.text((x + 4, y + 6), label, fill=(230, 230, 230))
sheet.save(DOCS / "sheet.jpg", quality=85)
print("wrote", DOCS / "sheet.jpg")
