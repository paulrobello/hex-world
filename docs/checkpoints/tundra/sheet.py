"""Review sheet for the tundra ground (P6, refs approved 2026-12-24): the approved references beside the
matching in-engine views from tundra.json. Run from the repo root after the shots:
python3 docs/checkpoints/tundra/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
DOCS = ROOT / "docs/checkpoints/tundra"
REFS = ROOT / "assets-source/refs/tundra"
CELLS = [
    (REFS / "ref-1.jpg", "ref-1 (approved): the ground"),
    (DOCS / "tundra-one.jpg", "one tundra tile in meadow"),
    (REFS / "ref-2.jpg", "ref-2 (approved): the rim goes between tundra tiles, stays outside"),
    (DOCS / "tundra-group.jpg", "a group beside meadow, forest, desert and road, play camera"),
    (DOCS / "tundra-group-top.jpg", "the group from directly above"),
    (DOCS / "tundra-seam-close.jpg", "tundra to tundra seam, close up"),
    (DOCS / "tundra-seam-low.jpg", "the same seam, low"),
    (DOCS / "tundra-meadow-seam.jpg", "tundra to meadow seam"),
    (DOCS / "tundra-forest-seam.jpg", "tundra to forest seam"),
    (DOCS / "tundra-desert-seam.jpg", "tundra to desert seam"),
    (DOCS / "tundra-road.jpg", "road tiles through the tundra"),
    (DOCS / "tundra-snow-close.jpg", "old snow in a hollow, summer"),
    (DOCS / "tundra-snow-edge.jpg", "its melted edge"),
    (DOCS / "tundra-eye.jpg", "walk mode, on the moss"),
    (DOCS / "tundra-eye-rim.jpg", "walk mode, over the rim"),
    (REFS / "ref-3.jpg", "ref-3 (approved): the scatter pieces"),
    (DOCS / "tundra-props-play.jpg", "the props, play distance"),
    (DOCS / "tundra-props-close.jpg", "the props, close up"),
    (DOCS / "tundra-props-eye.jpg", "the props at eye level"),
    (DOCS / "tundra-birch.jpg", "dwarf birch, summer"),
    (DOCS / "tundra-winter-birch.jpg", "the same birch in winter: it keeps its leaves"),
    (DOCS / "tundra-winter-props.jpg", "the props in winter, play distance"),
    (DOCS / "tundra-autumn.jpg", "autumn"),
    (DOCS / "tundra-winter.jpg", "winter"),
    (DOCS / "tundra-winter-top.jpg", "winter from directly above: no outline of the old snow"),
    (DOCS / "tundra-wet.jpg", "after rain"),
    (DOCS / "tundra-night.jpg", "night, 10 PM"),
    (DOCS / "tundra-lod2-far.jpg", "every tile forced to LOD2, from far"),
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
