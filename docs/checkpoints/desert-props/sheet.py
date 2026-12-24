"""Review sheet of the desert props (refs approved 2026-12-24): ref-3 beside a textured EEVEE still of the
family from the same angle, then in-engine shots (`--tilt off`) from kit.json, on a stand-in sand ground
(the kit meadow with the plaster set) until the desert base lands. From the repo root with the
handback applied and the pieces built and compressed:
  Blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/desert-props/still.py -- <family.png>
    (then to family.jpg here)
  make shots-piece SCRIPT=docs/checkpoints/desert-props/kit.json OUT=docs/checkpoints/desert-props
  python3 docs/checkpoints/desert-props/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CELLS = [
    (ROOT / "assets-source/refs/desert/ref-3.jpg", "ref-3 (approved): the seven pieces"),
    (HERE / "family.jpg", "EEVEE still, textured, the same angle"),
    (HERE / "dp-family.jpg", "in engine: the family"),
    (HERE / "dp-play.jpg", "in engine: play distance (about 44 m)"),
    (HERE / "dp-cacti-sun.jpg", "cacti, sun side"),
    (HERE / "dp-cacti-shade.jpg", "cacti, shade side"),
    (HERE / "dp-rocks-sun.jpg", "sandstones and shrub, sun side"),
    (HERE / "dp-rocks-shade.jpg", "sandstones and shrub, shade side"),
    (HERE / "dp-small-near.jpg", "barrel and prickly pear at 3-4 m"),
    (HERE / "dp-shrub.jpg", "shrub at 3 m, sun side"),
    (HERE / "dp-eye.jpg", "eye level, 1.7 m"),
]
W, H, PAD, LABEL = 900, 640, 12, 26
rows = (len(CELLS) + 1) // 2
sheet = Image.new("RGB", (2 * W + 3 * PAD, rows * (H + LABEL + PAD) + PAD), (28, 28, 28))
draw = ImageDraw.Draw(sheet)
for i, (path, label) in enumerate(CELLS):
    im = Image.open(path).convert("RGB")
    im.thumbnail((W, H), Image.LANCZOS)
    x, y = PAD + (i % 2) * (W + PAD), PAD + (i // 2) * (H + LABEL + PAD)
    draw.text((x, y + 6), label, fill=(230, 230, 230), font_size=16)
    sheet.paste(im, (x + (W - im.width) // 2, y + LABEL))
sheet.save(HERE / "sheet.jpg", quality=88)
