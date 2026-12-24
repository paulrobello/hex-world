"""The volcano's owner review sheet, one JPEG: the approved references beside the matching in-engine shots
(`make shots-volcano`) and the headless EEVEE stills (`review_render.py`, copied here as `eevee-*.jpg`).

Run (from the repo root): python3 docs/checkpoints/volcano/review_sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
REFS = ROOT / "assets-source/refs/volcano"
TILES = [
    (REFS / "ref-1.jpg", "ref-1 (approved, VQ1 O1): the tile at rest"),
    (HERE / "volcano-ref1.jpg", "in engine: ref-1's view"),
    (HERE / "eevee-ref1.jpg", "EEVEE: ref-1's view, no scatter"),
    (REFS / "ref-2.jpg", "ref-2 (approved): crater rock and crust detail only"),
    (HERE / "volcano-crater.jpg", "in engine: crater"),
    (HERE / "eevee-crater.jpg", "EEVEE: crater"),
    (HERE / "volcano-tongue.jpg", "in engine: lava tongue"),
    (HERE / "volcano-channel.jpg", "in engine: channel and tongue"),
    (HERE / "eevee-tongue.jpg", "EEVEE: lava tongue"),
    (HERE / "volcano-play.jpg", "in engine: play camera"),
    (HERE / "volcano-high.jpg", "in engine: high camera"),
    (HERE / "volcano-low.jpg", "in engine: low camera"),
    (HERE / "volcano-back.jpg", "in engine: the shaded side"),
    (HERE / "volcano-seam-low.jpg", "in engine: seam with Meadow"),
    (HERE / "volcano-walk-foot.jpg", "in engine: walk mode at the foot"),
    (HERE / "volcano-scale-houses.jpg", "in engine: beside a house cluster"),
    (HERE / "volcano-scale-mountain.jpg", "in engine: beside the granite mountain"),
    (HERE / "volcano-winter-low.jpg", "in engine: winter"),
    (HERE / "volcano-winter-crater.jpg", "in engine: winter, no snow in the crater"),
]
COLS, W, H, PAD, LABEL = 3, 800, 500, 12, 28
rows = (len(TILES) + COLS - 1) // COLS
sheet = Image.new("RGB", (COLS * W + (COLS + 1) * PAD, rows * (H + LABEL) + (rows + 1) * PAD), (24, 24, 24))
draw = ImageDraw.Draw(sheet)
for k, (path, label) in enumerate(TILES):
    im = Image.open(path).convert("RGB")
    s = max(W / im.width, H / im.height)
    im = im.resize((round(im.width * s), round(im.height * s)), Image.LANCZOS)
    left, top = (im.width - W) // 2, (im.height - H) // 2
    im = im.crop((left, top, left + W, top + H))
    x, y = PAD + (k % COLS) * (W + PAD), PAD + (k // COLS) * (H + LABEL + PAD)
    sheet.paste(im, (x, y + LABEL))
    draw.text((x + 4, y + 6), label, fill=(230, 230, 230))
out = HERE / "sheet.jpg"
sheet.save(out, quality=88)
print(out)
