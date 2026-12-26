"""Review sheet for the swamp ground (P6, refs approved 2026-12-24): the approved references beside the
matching in-engine views from swamp.json. Run from the repo root after the shots:
python3 docs/checkpoints/swamp/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
DOCS = ROOT / "docs/checkpoints/swamp"
REFS = ROOT / "assets-source/refs/swamp"
CELLS = [
    (REFS / "ref-1.jpg", "ref-1 (approved): the ground"),
    (REFS / "ref-2.jpg", "ref-2 (approved): the rim goes between swamp tiles (a pool stays in its own tile, owner)"),
    (REFS / "ref-1.jpg", "ref-1 again, beside the same angle in the engine"),
    (DOCS / "swamp-ref-angle.jpg", "one swamp tile with pools, from ref-1's angle"),
    (DOCS / "swamp-one-pool.jpg", "one swamp tile with pools in meadow"),
    (DOCS / "swamp-pool-50.jpg", "the same tile from 50 m"),
    (DOCS / "swamp-pool-110.jpg", "the same tile from 110 m"),
    (DOCS / "swamp-group.jpg", "a mixed group beside meadow, forest, desert, tundra and road, play camera"),
    (DOCS / "swamp-one.jpg", "one swamp tile without pools in meadow"),
    (DOCS / "swamp-group-top.jpg", "the group from directly above"),
    (DOCS / "swamp-play.jpg", "play distance"),
    (DOCS / "swamp-pool-close.jpg", "a pool, close up"),
    (DOCS / "swamp-pool-low.jpg", "the pools, low"),
    (DOCS / "swamp-raised.jpg", "a pool tile raised one level beside one on the ground"),
    (DOCS / "swamp-seam-close.jpg", "swamp to swamp seam"),
    (DOCS / "swamp-meadow-seam.jpg", "swamp to meadow seam"),
    (DOCS / "swamp-forest-seam.jpg", "swamp to forest seam"),
    (DOCS / "swamp-desert-seam.jpg", "swamp to desert seam"),
    (DOCS / "swamp-tundra-seam.jpg", "swamp to tundra seam"),
    (DOCS / "swamp-road.jpg", "road tiles through the swamp"),
    (DOCS / "swamp-eye.jpg", "walk mode, at a pool"),
    (DOCS / "swamp-eye-rim.jpg", "walk mode, over the rim"),
    (DOCS / "swamp-wade.jpg", "walk mode, among the pools"),
    (DOCS / "swamp-autumn.jpg", "autumn"),
    (DOCS / "swamp-winter.jpg", "winter"),
    (DOCS / "swamp-winter-top.jpg", "winter from directly above"),
    (DOCS / "swamp-winter-pool.jpg", "a frozen pool"),
    (DOCS / "swamp-wet.jpg", "after rain"),
    (DOCS / "swamp-wet-pool.jpg", "after rain, close up"),
    (DOCS / "swamp-night.jpg", "night, 10 PM"),
    (DOCS / "swamp-lod1.jpg", "every tile forced to LOD1, play distance"),
    (DOCS / "swamp-lod2-far.jpg", "every tile forced to LOD2, from far"),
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

# ref-1 and the engine from its angle, cropped to the tile, side by side.
pair = Image.new("RGB", (1840, 561), (30, 30, 30))
pair.paste(Image.open(REFS / "ref-1.jpg").convert("RGB").crop((100, 150, 2300, 1500)).resize((915, 561)), (0, 0))
pair.paste(Image.open(DOCS / "swamp-ref-angle.jpg").convert("RGB").crop((380, 320, 1220, 835)).resize((915, 561)), (925, 0))
pair.save(DOCS / "pair.jpg", quality=88)
print("wrote", DOCS / "pair.jpg")
