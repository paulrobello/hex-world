"""Builds sheet.jpg from the committed pictures: the reference, the four views from the wheel, and the ship from
outside, in engine where the engine picture exists and in EEVEE otherwise. Run from the repo root (needs Pillow)."""
import pathlib

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).parent
REF = HERE.parents[2] / "assets-source/refs/ships/ref-1.jpg"
W = 900
CELLS = [("Approved reference", REF, REF), ("Same angle", "ship-ref", "hero"),
         ("Wheel: ahead", "ship-wheel-ahead", "wheel-ahead"), ("Wheel: 30 degrees down", "ship-wheel-down", "wheel-down"),
         ("Wheel: port", "ship-wheel-port", "wheel-port"), ("Wheel: starboard", "ship-wheel-starboard", "wheel-starboard"),
         ("Wheel: ahead, walking view 60 degrees", "wheel-ahead", "wheel-ahead"),
         ("Wheel: 30 degrees down, 60 degrees", "wheel-down", "wheel-down"),
         ("Wheel: port, 60 degrees", "wheel-port", "wheel-port"),
         ("Wheel: starboard, 60 degrees", "wheel-starboard", "wheel-starboard"),
         ("Foredeck", "ship-deck", "deck"), ("Wheelhouse", "ship-house", "house"),
         ("Stern", "ship-stern", "stern"), ("Play distance", "ship-play", "side"),
         ("Middle LOD, forced close", "ship-lod1", "lod1"), ("Far LOD, forced close", "ship-lod2", "lod2")]
tiles = []
for label, a, b in CELLS:
    paths = [p if isinstance(p, pathlib.Path) else HERE / f"{p}.jpg" for p in (a, b)]
    src = next((p for p in paths if p.exists()), None)
    if src is None:
        continue
    im = Image.open(src).convert("RGB")
    im = im.resize((W, round(im.height * W / im.width)))
    kind = "" if src == REF else (", engine" if src.name.startswith("ship-") else ", Blender")
    ImageDraw.Draw(im).text((10, 8), label + kind, fill=(255, 255, 255), stroke_width=2, stroke_fill=(0, 0, 0), font_size=26)
    tiles.append(im)
rows = [tiles[i:i + 2] for i in range(0, len(tiles), 2)]
hs = [max(t.height for t in r) for r in rows]
out = Image.new("RGB", (2 * W, sum(hs)), (20, 20, 22))
y = 0
for r, h in zip(rows, hs):
    for i, t in enumerate(r):
        out.paste(t, (i * W, y))
    y += h
out.save(HERE / "sheet.jpg", quality=86)
print(out.size)
