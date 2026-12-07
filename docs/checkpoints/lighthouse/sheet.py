"""lighthouse owner review sheet (SKILL.md "Owner checkpoints"): the approved references, the approved
windmill beside the lighthouse in one EEVEE scene (the owner's quality bar, same sun, same camera, real
scale), and the headless EEVEE stills with the masks bound (evidence only; still.py in this folder): the
tile as data/tiles/lighthouse.ron lays it (beach_base, the lighthouse, house_cottage_b), the tower, the
lantern and its lamp head, the yard through the gate, the back, and dusk with the night hook on.
In-engine shots are taken by the orchestrator (macdaddy high-load hold). 3 columns.
Usage: python3 docs/checkpoints/lighthouse/sheet.py <stills dir> (from the repo root; needs Pillow). The
PNG stills are converted to the eevee-*.jpg files here."""
import json
import pathlib
import sys

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parents[3]
DOCS = ROOT / "docs/checkpoints/lighthouse"
REFS = ROOT / "assets-source/refs/lighthouse"
W, H = 640, 400
STILLS = ["compare", "compare-close", "tile", "tower", "lantern", "door", "yard", "back", "tile-dusk",
          "lantern-dusk"]
CELLS = [
    (REFS / "ref-1.jpg", "reference ref-1 (approved 2026-10-20): tile, tower, cottage, wall"),
    (REFS / "ref-2.jpg", "reference ref-2 (approved): gallery on brackets, lantern, lens, cap"),
    (REFS / "ref-3.jpg", "reference ref-3 (approved): dusk, lit lens and beam (beam: hex_render::lighthouse)"),
    (DOCS / "eevee-compare.jpg", "EEVEE: approved windmill (right) vs lighthouse, same sun and camera"),
    (DOCS / "eevee-compare-close.jpg", "EEVEE: windmill cap vs lighthouse gallery and lantern, same distance"),
    (DOCS / "eevee-tile.jpg", "EEVEE + masks: the tile (beach_base, lighthouse, house_cottage_b)"),
    (DOCS / "eevee-tower.jpg", "EEVEE: smooth tower, red band, framed window with sill"),
    (DOCS / "eevee-lantern.jpg", "EEVEE: stepped corbels, railing, ladder, lens (lamp head: lighthouse_lamp)"),
    (DOCS / "eevee-door.jpg", "EEVEE shade side: door set back through the plinth, jambs, lintel, hood"),
    (DOCS / "eevee-yard.jpg", "EEVEE: gravel yard through the gate piers, cottage porch"),
    (DOCS / "eevee-back.jpg", "EEVEE: land side, wall arc and plinth behind the tower"),
    (DOCS / "eevee-tile-dusk.jpg", "EEVEE dusk: masks B x night x 4 on the glass slots"),
    (DOCS / "eevee-lantern-dusk.jpg", "EEVEE dusk: lit lens (lighthouse_lens_glass)"),
]


def cell(path: pathlib.Path, label: str) -> Image.Image:
    im = Image.open(path).convert("RGB")
    im.thumbnail((W, H))
    c = Image.new("RGB", (W, H + 26), (24, 24, 24))
    c.paste(im, ((W - im.width) // 2, 26 + (H - im.height) // 2))
    ImageDraw.Draw(c).text((8, 6), label, fill=(235, 235, 235))
    return c


if len(sys.argv) > 1:
    src = pathlib.Path(sys.argv[1])
    for name in STILLS:
        Image.open(src / f"eevee-{name}.png").convert("RGB").save(DOCS / f"eevee-{name}.jpg", quality=85)
comp = json.loads((ROOT / "assets-source/kit/lighthouse/compress-report.json").read_text())
b = comp["budgets"]
exp = json.loads((ROOT / "assets-source/kit/lighthouse/export-report.json").read_text())
tris = "/".join(str(exp["lodTris"][f"lighthouse_lod{i}"]) for i in range(3))
title = (f"lighthouse (P6 coast tile), revision 2 after the owner's visual-standard rejection: review sheet. "
         f"LOD {tris} tris (body + lamp part), GLB {b['glbBytes'] / 1000:.0f} KB, masks 1024 KTX2 "
         f"{b['ktxBytes']['bc7'] / 1e6:.2f} MB BC7 / {b['ktxBytes']['astc'] / 1e6:.2f} MB ASTC. Pending owner review.")
cells = [cell(p, label) for p, label in CELLS]
cols = 3
rows = (len(cells) + cols - 1) // cols
cw, ch = cells[0].size
sheet = Image.new("RGB", (cw * cols, ch * rows + 30), (24, 24, 24))
ImageDraw.Draw(sheet).text((8, 8), title, fill=(235, 235, 235))
for k, c in enumerate(cells):
    sheet.paste(c, ((k % cols) * cw, 30 + (k // cols) * ch))
sheet.save(DOCS / "sheet.jpg", quality=85)
print("wrote", DOCS / "sheet.jpg")
