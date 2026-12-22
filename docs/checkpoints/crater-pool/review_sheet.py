"""The crater pool's owner review sheet: the approved reference (ref-2) beside the in-engine play,
close, rain and dry-crater shots (`make shots-crater-pool`), then a before and after row for the teal
bed (owner CPQ1 b: the dark `*-before.jpg` shots beside the current ones), one JPEG.

Run (from the repo root): python3 docs/checkpoints/crater-pool/review_sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
TILES = [
    (ROOT / "assets-source/refs/crater/ref-2.jpg", "ref-2 (approved, PQ16)"),
    (HERE / "crater-pool-play.jpg", "in engine: play camera, the dry crater east"),
    (HERE / "crater-pool-bowl.jpg", "in engine: into the bowl"),
    (HERE / "crater-pool-close.jpg", "in engine: over the rim at the water"),
    (HERE / "crater-pool-rain-close.jpg", "in engine: rain 0.6, river rain rings"),
    (HERE / "crater-pool-beside-dry.jpg", "in engine: beside the dry crater"),
    (HERE / "crater-pool-close-before.jpg", "before (dark bed): over the rim at the water"),
    (HERE / "crater-pool-close.jpg", "after (teal bed, CPQ1 b): over the rim at the water"),
    (HERE / "crater-pool-play-before.jpg", "before (dark bed): play camera"),
]
W, H, PAD, LABEL = 800, 500, 12, 28
ROWS = (len(TILES) + 2) // 3
sheet = Image.new("RGB", (3 * W + 4 * PAD, ROWS * (H + LABEL) + (ROWS + 1) * PAD), (24, 24, 24))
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
