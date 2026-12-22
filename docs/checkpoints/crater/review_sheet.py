"""The crater's owner review sheet: the approved reference (ref-1) beside the in-engine play, bowl,
rim and floor shots (`make shots-crater`), one JPEG.

Run (from the repo root): python3 docs/checkpoints/crater/review_sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
TILES = [
    (ROOT / "assets-source/refs/crater/ref-1.jpg", "ref-1 (approved, PQ16)"),
    (HERE / "crater-play.jpg", "in engine: play camera"),
    (HERE / "crater-bowl.jpg", "in engine: into the bowl"),
    (HERE / "crater-rim-low.jpg", "in engine: over the rim"),
    (HERE / "crater-floor-ledges.jpg", "in engine: on the floor"),
    (HERE / "crater-raised-play.jpg", "in engine: level 1"),
]
W, H, PAD, LABEL = 800, 500, 12, 28
sheet = Image.new("RGB", (3 * W + 4 * PAD, 2 * (H + LABEL) + 3 * PAD), (24, 24, 24))
draw = ImageDraw.Draw(sheet)
for k, (path, label) in enumerate(TILES):
    im = Image.open(path).convert("RGB")
    s = max(W / im.width, H / im.height)
    im = im.resize((round(im.width * s), round(im.height * s)), Image.LANCZOS)
    left, top = (im.width - W) // 2, (im.height - H) // 2
    im = im.crop((left, top, left + W, top + H))
    x, y = PAD + (k % 3) * (W + PAD), PAD + (k // 3) * (H + LABEL + PAD)
    sheet.paste(im, (x, y + LABEL))
    draw.text((x + 4, y + 6), label, fill=(230, 230, 230))
out = HERE / "review-sheet.jpg"
sheet.save(out, quality=88)
print(out)
