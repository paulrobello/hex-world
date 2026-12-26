"""Review sheet of the swamp props (refs approved 2026-12-24): ref-3 first, then in-engine shots (`--tilt off`)
from kit.json. The ground is forest_base's litter, a stand-in until the swamp's lands. From the repo root with
the handback applied and the pieces built and compressed:
  make shots-piece SCRIPT=docs/checkpoints/swamp-props/kit.json OUT=docs/checkpoints/swamp-props ARGS="--clock fixed --water_clock fixed --tilt off"
  python3 docs/checkpoints/swamp-props/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CELLS = [  # (image, label, crop as shares of the frame or None)
    (ROOT / "assets-source/refs/swamp/ref-3.jpg", "ref-3 (approved); the owner set the trees at 6 m and 3 m", None),
    (HERE / "sp-family.jpg", "in engine: the family", None),
    (HERE / "sp-play-50.jpg", "play view, 50 m", None),
    (HERE / "sp-play-50.jpg", "play view, 50 m, cropped 3x", (0.33, 0.30, 0.6633, 0.6333)),
    (HERE / "sp-play-110.jpg", "play view, 110 m", None),
    (HERE / "sp-play-110.jpg", "play view, 110 m, cropped 5x", (0.41, 0.38, 0.61, 0.58)),
    (HERE / "sp-tree-sun.jpg", "dead_tree, sun side", None),
    (HERE / "sp-tree-shade.jpg", "dead_tree, shade side", None),
    (HERE / "sp-tree-foot.jpg", "dead_tree, roots and moss at 3 m", None),
    (HERE / "sp-eye.jpg", "eye level, 1.7 m", None),
    (HERE / "sp-broken-sun.jpg", "dead_tree_broken, sun side", None),
    (HERE / "sp-broken-shade.jpg", "dead_tree_broken, shade side", None),
    (HERE / "sp-stump-sun.jpg", "stump_hollow, sun side", None),
    (HERE / "sp-stump-shade.jpg", "stump_hollow, shade side", None),
    (HERE / "sp-log-sun.jpg", "log_mossy, sun side", None),
    (HERE / "sp-log-shade.jpg", "log_mossy, shade side", None),
    (HERE / "sp-sedge.jpg", "sedge_swamp at 2.5 m", None),
    (HERE / "sp-roots.jpg", "roots_bare at 2.3 m", None),
    (HERE / "sp-autumn.jpg", "autumn", None),
    (HERE / "sp-winter.jpg", "winter", None),
    (HERE / "sp-far-170.jpg", "past 150 m (170 m, LOD1), cropped 8x", (0.4375, 0.44, 0.5625, 0.565)),
    (HERE / "sp-far-420.jpg", "past 400 m (420 m, LOD2), cropped 16x", (0.46875, 0.47, 0.53125, 0.5325)),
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
