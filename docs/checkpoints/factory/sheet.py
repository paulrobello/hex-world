"""The factory review sheet: the approved references, the textured EEVEE stills and the in-engine shots
(MiniMac, --tilt off, docs/checkpoints/factory/factory-play.json), captioned, in a 4-column grid.

    python3 docs/checkpoints/factory/sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
REFS = ROOT / "assets-source/refs/factory"
CELLS = [
    (REFS / "ref-1.jpg", "approved ref-1 (tile)"),
    (REFS / "ref-2.jpg", "approved ref-2 (brick, windows, chimney)"),
    (REFS / "ref-3.jpg", "approved ref-3 (high camera)"),
    (HERE / "eevee-works-hero.jpg", "EEVEE: works and stack, framed on its 25 m bounds"),
    (HERE / "eevee-works-back.jpg", "EEVEE: works and stack, back (shade side)"),
    (HERE / "eevee-yard-hero.jpg", "EEVEE: yard alone, gate and setts (stack is the works')"),
    (HERE / "eevee-yard-back.jpg", "EEVEE: yard alone, back"),
    (HERE / "factory-play.jpg", "engine: play distance, road and bakery beside"),
    (HERE / "factory-high.jpg", "engine: high camera (ref-3)"),
    (HERE / "factory-seam-road.jpg", "engine: seam with road_straight (edge 3)"),
    (HERE / "factory-seam-bakery.jpg", "engine: seam with the bakery (edge 0)"),
    (HERE / "factory-seam-meadow.jpg", "engine: seam with meadow (north, shade side)"),
    (HERE / "factory-close-front.jpg", "engine: close, front (sun side)"),
    (HERE / "factory-close-back.jpg", "engine: close, back (shade side)"),
    (HERE / "factory-close-west.jpg", "engine: close, west gable (shade)"),
    (HERE / "factory-close-yard.jpg", "engine: close, yard and cart doors"),
    (HERE / "factory-close-stack.jpg", "engine: close, stack out of the works"),
    (HERE / "factory-chimney-sky.jpg", "engine: chimney against the sky (walk eye)"),
    (HERE / "factory-scale-bakery.jpg", "engine: scale beside the approved bakery"),
    (HERE / "factory-walk-front.jpg", "engine: walk 1.7 m against the front wall"),
    (HERE / "factory-walk-gate.jpg", "engine: walk 1.7 m at the open gate"),
    (HERE / "factory-walk-yard.jpg", "engine: walk in the yard (feet on the setts)"),
    (HERE / "factory-walk-chimney.jpg", "engine: walk in the yard, the stack rising"),
]
W, H, CAP, COLS = 480, 300, 26, 4


def main():
    rows = (len(CELLS) + COLS - 1) // COLS
    sheet = Image.new("RGB", (COLS * W, rows * (H + CAP)), (24, 24, 24))
    d = ImageDraw.Draw(sheet)
    for i, (path, cap) in enumerate(CELLS):
        x, y = (i % COLS) * W, (i // COLS) * (H + CAP)
        im = Image.open(path).convert("RGB")
        im.thumbnail((W, H))
        sheet.paste(im, (x + (W - im.width) // 2, y + CAP + (H - im.height) // 2))
        d.text((x + 6, y + 6), cap, fill=(230, 230, 230))
    sheet.save(HERE / "sheet.jpg", quality=85)


main()
