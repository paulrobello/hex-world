"""The crater pool shore's owner review sheet (owner CPQ5 b): ref-2 (approved PQ16) beside the new
low shore frames, then before and after pairs from the same cameras. The befores are
`docs/checkpoints/crater-pool/`'s frames (`make shots-crater-pool`, the same world and cameras); the
afters are `make shots-crater-pool-reeds`'. One JPEG.

Run (from the repo root): python3 docs/checkpoints/crater-pool-reeds/review_sheet.py
"""

import pathlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
BEFORE = ROOT / "docs/checkpoints/crater-pool"
TILES = [
    (
        ROOT / "assets-source/refs/crater/ref-2.jpg",
        "ref-2 (approved, PQ16): reeds and stones at the edge",
    ),
    (HERE / "crater-pool-reeds-shore-south.jpg", "after: low over the south shore"),
    (HERE / "crater-pool-reeds-shore-west.jpg", "after: low over the west shore"),
    (BEFORE / "crater-pool-close.jpg", "before: over the rim at the water"),
    (HERE / "crater-pool-reeds-close.jpg", "after: over the rim at the water"),
    (HERE / "crater-pool-reeds-ring.jpg", "after: the whole margin"),
    (BEFORE / "crater-pool-shore-low.jpg", "before: eye height at the shore"),
    (HERE / "crater-pool-reeds-shore-low.jpg", "after: eye height at the shore"),
    (HERE / "crater-pool-reeds-bowl.jpg", "after: into the bowl"),
    (BEFORE / "crater-pool-play.jpg", "before: play camera"),
    (HERE / "crater-pool-reeds-play.jpg", "after: play camera"),
    (HERE / "crater-pool-reeds-raised-play.jpg", "after: level-1 pool, play camera"),
]
W, H, PAD, LABEL = 800, 500, 12, 28
ROWS = (len(TILES) + 2) // 3
sheet = Image.new(
    "RGB", (3 * W + 4 * PAD, ROWS * (H + LABEL) + (ROWS + 1) * PAD), (24, 24, 24)
)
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
