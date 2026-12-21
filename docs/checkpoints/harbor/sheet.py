"""The harbour review sheet: the approved reference, the textured EEVEE stills and the in-engine shots
(MiniMac, --tilt off), captioned, in a 4-column grid.

    python3 docs/checkpoints/harbor/sheet.py
"""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
CELLS = [
    (ROOT / "assets-source/refs/harbor/ref-1.jpg", "approved ref-1 (plan)"),
    (ROOT / "assets-source/refs/harbor/ref-2.jpg", "approved ref-2 (stone, timber)"),
    (HERE / "eevee-tile.jpg", "EEVEE: tile"),
    (HERE / "eevee-compare.jpg", "EEVEE: beside the lighthouse tile"),
    (HERE / "eevee-quay.jpg", "EEVEE: quay, steps, jetty"),
    (HERE / "eevee-breakwater.jpg", "EEVEE: breakwater head"),
    (HERE / "eevee-slipway.jpg", "EEVEE: slipway"),
    (HERE / "eevee-sea.jpg", "EEVEE: from the sea"),
    (HERE / "eevee-stone.jpg", "EEVEE: beside the approved stone well"),
    (HERE / "harbor-play.jpg", "engine: play distance, lighthouse beside"),
    (HERE / "harbor-seam-ocean.jpg", "engine: seam with ocean (boat in works: runtime gap, see report)"),
    (HERE / "harbor-seam-beach.jpg", "engine: seam with beach (edge 2)"),
    (HERE / "harbor-seam-meadow.jpg", "engine: seam with meadow"),
    (HERE / "harbor-close-sun.jpg", "engine: close, sun side"),
    (HERE / "harbor-close-shade.jpg", "engine: close, shade side (hull in basin: runtime gap)"),
    (HERE / "harbor-close-slipway.jpg", "engine: slipway close"),
    (HERE / "harbor-scale-lighthouse.jpg", "engine: scale with the lighthouse"),
    (HERE / "harbor-walk-eye.jpg", "engine: walk 1.7 m on the apron (sail: runtime gap)"),
    (HERE / "harbor-walk-breakwater.jpg", "engine: walk, on the breakwater walkway"),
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
