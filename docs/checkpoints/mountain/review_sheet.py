"""The mountain's owner review sheet, one JPEG: the approved references (ref-1..3), the headless EEVEE
stills (`review_render.py`, copied here as `eevee-*.jpg`) and the in-engine shots
(`make shots-mountain`). The last two rows pair ref-2 with the snow before and after the owner's
MQ5 O2 widening; `before-*.jpg` are the stills and shots of the build before it (commit b727d29).

Run (from the repo root): python3 docs/checkpoints/mountain/review_sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
REFS = ROOT / "assets-source/refs/mountain"
TILES = [
    (REFS / "ref-1.jpg", "ref-1 (approved, PQ17 O1): granite, ridges, scree"),
    (REFS / "ref-2.jpg", "ref-2 (approved): the old-snow cap"),
    (REFS / "ref-3.jpg", "ref-3 (approved): low view"),
    (HERE / "eevee-ref2.jpg", "EEVEE: ref-2's view"),
    (HERE / "eevee-ref3.jpg", "EEVEE: ref-3's low view"),
    (HERE / "eevee-snow.jpg", "EEVEE: the snow cap"),
    (HERE / "mountain-play.jpg", "in engine: play camera"),
    (HERE / "mountain-high.jpg", "in engine: high camera"),
    (HERE / "mountain-low.jpg", "in engine: low camera (as ref-3)"),
    (HERE / "mountain-snow-closeup.jpg", "in engine: snow cap close-up"),
    (HERE / "mountain-scree-closeup.jpg", "in engine: scree close-up"),
    (HERE / "mountain-seam-low.jpg", "in engine: seam with Meadow"),
    (HERE / "mountain-scale-massif.jpg", "in engine: beside the massif"),
    (HERE / "mountain-walk-foot.jpg", "in engine: walk mode at the foot"),
    (HERE / "mountain-winter-low.jpg", "in engine: winter (cover over the cap)"),
    # MQ5 O2 (owner 2026-12-22): the snow widened toward ref-2, before beside after.
    (REFS / "ref-2.jpg", "ref-2 (approved): the snow to match (MQ5 O2)"),
    (HERE / "before-eevee-ref2.jpg", "BEFORE MQ5: EEVEE ref-2 view, snow 6.9%"),
    (HERE / "eevee-ref2.jpg", "AFTER MQ5: EEVEE ref-2 view, snow 23.1%"),
    (HERE / "before-mountain-snow-closeup.jpg", "BEFORE MQ5: in engine, snow close-up"),
    (HERE / "mountain-snow-closeup.jpg", "AFTER MQ5: in engine, snow close-up"),
    (HERE / "mountain-high.jpg", "AFTER MQ5: in engine, high camera"),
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
