"""Review sheet of the tundra props (refs approved 2026-12-24): ref-3 beside a textured EEVEE still of the
family, then in-engine shots (`--tilt off`) from kit.json. The ground is forest_base's litter, a stand-in
until the tundra's lands. From the repo root with the handback applied and the pieces built and compressed:
  Blender -b --factory-startup --python-exit-code 1 -P docs/checkpoints/tundra-props/still.py -- <family.png>
    (then to family.jpg here)
  make shots-piece SCRIPT=docs/checkpoints/tundra-props/kit.json OUT=docs/checkpoints/tundra-props ARGS="--tilt off"
  python3 docs/checkpoints/tundra-props/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CELLS = [  # (image, label, crop as shares of the frame or None)
    (ROOT / "assets-source/refs/tundra/ref-3.jpg", "ref-3 (approved): the six pieces", None),
    (HERE / "family.jpg", "EEVEE still, textured", None),
    (HERE / "tp-family.jpg", "in engine: the family", None),
    (HERE / "tp-play.jpg", "in engine: play distance (about 44 m)", None),
    (HERE / "tp-large-sun.jpg", "large boulder, sun side", None),
    (HERE / "tp-large-shade.jpg", "large boulder, shade side", None),
    (HERE / "tp-small-sun.jpg", "small boulder, sun side", None),
    (HERE / "tp-small-shade.jpg", "small boulder, shade side", None),
    (HERE / "tp-birch-sun.jpg", "dwarf birch at 3 m, sun side", None),
    (HERE / "tp-birch-shade.jpg", "dwarf birch, shade side", None),
    (HERE / "tp-birch-b.jpg", "dwarf birch b at 3 m", None),
    (HERE / "tp-eye.jpg", "eye level, 1.7 m", None),
    (HERE / "tp-scree.jpg", "scree", None),
    (HERE / "tp-moss.jpg", "moss cushion", None),
    (HERE / "tp-autumn.jpg", "autumn", None),
    (HERE / "tp-winter.jpg", "winter", None),
    (HERE / "tp-far-170.jpg", "past 150 m (170 m, LOD1), cropped 8x", (0.4375, 0.44, 0.5625, 0.565)),
    (HERE / "tp-far-420.jpg", "past 400 m (420 m, LOD2), cropped 16x", (0.46875, 0.47, 0.53125, 0.5325)),
]
W, H, PAD, LABEL = 900, 640, 12, 26


def main() -> None:
    rows = (len(CELLS) + 1) // 2
    sheet = Image.new("RGB", (2 * W + 3 * PAD, rows * (H + LABEL + PAD) + PAD), (28, 28, 28))
    draw = ImageDraw.Draw(sheet)
    for i, (path, label, crop) in enumerate(CELLS):
        im = Image.open(path).convert("RGB")
        if crop:
            im = im.crop([round(c * s) for c, s in zip(crop, (*im.size, *im.size))])
            im = im.resize((W, im.height * W // im.width), Image.Resampling.NEAREST)
        im.thumbnail((W, H), Image.Resampling.LANCZOS)
        x, y = PAD + (i % 2) * (W + PAD), PAD + (i // 2) * (H + LABEL + PAD)
        draw.text((x, y + 6), label, fill=(230, 230, 230), font_size=16)
        sheet.paste(im, (x + (W - im.width) // 2, y + LABEL))
    sheet.save(HERE / "sheet.jpg", quality=86)


main()
