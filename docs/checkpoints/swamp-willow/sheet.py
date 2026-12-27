"""Contact sheet of the willows' stills (sheet.jpg), and pair.jpg: ref-2 beside the engine from its angle. Run from the
repo root: python3 docs/checkpoints/swamp-willow/sheet.py"""
import pathlib

from PIL import Image, ImageDraw

DOCS = pathlib.Path(__file__).resolve().parent
REFS = pathlib.Path("assets-source/refs/swamp_willow")
VIEWS = [
    ("ref-1", "REFERENCE ref-1: the two trees"), ("before-ref-angle", "BEFORE: the pool without a willow"), ("ref-angle", "the broad willow at its pool"),
    ("broad-side", "the same, nearer the ground"), ("small", "the small willow, leaning over its pool"), ("ref-3", "REFERENCE ref-3: bark, moss and twigs"),
    ("eye-trunk", "on foot beside the trunk"), ("eye-under", "on foot under the crown, looking up"),
    ("eye-away", "on foot, from the bank behind"), ("over-water", "the curtains over the water"),
    ("over-water-low", "the same, low, with its reflection"),
    *((f"wind-{k}", f"wind, {k * 40} frames on") for k in range(4)), ("ref-angle-back", "the broad willow from its other side"),
    ("broad-2", "another broad willow"), ("plain-tile", "a broad willow on the swamp without pools"),
    ("lone-pool-50", "a lone pool tile from 50 m"), ("lone-pool-110", "the same from 110 m"),
    ("broad-50", "from 50 m"), ("broad-110", "from 110 m"),
    ("broad-180-lod1", "from 180 m, LOD1"), ("broad-440-lod2", "from 440 m, LOD2"),
    ("before-group", "BEFORE: a group, high play camera"), ("group", "AFTER: the same group"), ("raised", "a pool tile raised a level"),
    ("seam-swamp", "seam: swamp and swamp"), ("seam-meadow", "seam: meadow"),
    ("seam-forest", "seam: forest"), ("seam-desert", "seam: desert"),
    ("seam-tundra", "seam: tundra"), ("seam-road", "seam: road, pool tile"),
    ("seam-road-plain", "seam: road, plain tile"), ("rain-ref-angle", "rain"),
    ("rain-group", "rain, group"), ("night-ref-angle", "night"), ("night-group", "night, group"),
    *((f"{s}-{v}", f"{s}{t}") for s in ("spring", "summer", "autumn", "winter")
      for v, t in (("ref-angle", ""), ("broad-50", ", from 50 m"), ("group", ", group"))),
]
W, H, PAD, LABEL, COLS = 800, 500, 12, 28, 4


def still(name: str) -> Image.Image:
    p = REFS / f"{name}.jpg" if name.startswith("ref-") and name[4:].isdigit() else DOCS / f"{name}.jpg"
    return Image.open(p).convert("RGB")


rows = (len(VIEWS) + COLS - 1) // COLS
sheet = Image.new("RGB", (COLS * (W + PAD) + PAD, rows * (H + LABEL + PAD) + PAD), (30, 30, 30))
draw = ImageDraw.Draw(sheet)
for i, (name, label) in enumerate(VIEWS):
    img = still(name)
    img.thumbnail((W, H), Image.LANCZOS)
    x, y = PAD + (i % COLS) * (W + PAD), PAD + (i // COLS) * (H + LABEL + PAD)
    sheet.paste(img, (x + (W - img.width) // 2, y + LABEL + (H - img.height) // 2))
    draw.text((x + 4, y + 6), label, fill=(230, 230, 230))
sheet.save(DOCS / "sheet.jpg", quality=82)

ref, eng = still("ref-2"), still("ref-angle")
h = 1000
ref, eng = (i.resize((round(i.width * h / i.height), h), Image.LANCZOS) for i in (ref, eng))
pair = Image.new("RGB", (ref.width + eng.width + PAD, h), (30, 30, 30))
pair.paste(ref, (0, 0))
pair.paste(eng, (ref.width + PAD, 0))
pair.save(DOCS / "pair.jpg", quality=88)
