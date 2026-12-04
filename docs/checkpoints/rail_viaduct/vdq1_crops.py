"""VD-Q1 before/after crops (owner 2026-12-03: ferns from the coping joints, drip staining under the coping
and down the piers, after ref-4). Each image: the same in-engine still before the pass (left) and after it
(right), cropped to the coping or a pier. Stills from `make shots-piece` with viaduct-shots.json.
Usage: python3 docs/checkpoints/rail_viaduct/vdq1_crops.py <before dir> <after dir> [<prefix> <before label>
<after label>] (from the repo root; needs Pillow). vdq1-*.jpg: before the pass against its first version;
vdq1-soft-*.jpg (owner review 2026-12-03, softer drips): that first version against the soft pass.
vdq1-final-*.jpg (owner 2026-12-03, O1: no drip cards): the soft pass against the final build, whose stills
are the ones committed beside this script."""
import pathlib
import sys

from PIL import Image, ImageDraw

DOCS = pathlib.Path(__file__).resolve().parent
CROPS = [
    ("viaduct-l2-coping", (0, 280, 1600, 820), "coping and parapet, outer face (deck 2)"),
    ("viaduct-l2-pier", (0, 0, 1600, 700), "spandrel and piers under the string course (deck 2)"),
    ("viaduct-l3-pier", (0, 0, 1600, 760), "deck 3 piers"),
    ("viaduct-l2-deck", (350, 330, 1600, 1000), "deck close-up: coping ferns, rails clear"),
]


def main(before: pathlib.Path, after: pathlib.Path, prefix: str = "vdq1",
         before_label: str = "BEFORE", after_label: str = "AFTER VD-Q1: ferns and drip staining (pending owner review)") -> None:
    for name, box, label in CROPS:
        a = Image.open(before / f"{name}.jpg").convert("RGB").crop(box)
        b = Image.open(after / f"{name}.jpg").convert("RGB").crop(box)
        w, h = a.size
        out = Image.new("RGB", (2 * w + 12, h + 34), (24, 24, 24))
        out.paste(a, (0, 34))
        out.paste(b, (w + 12, 34))
        d = ImageDraw.Draw(out)
        d.text((8, 10), f"{before_label}: {label}", fill=(230, 230, 230))
        d.text((w + 20, 10), after_label, fill=(255, 193, 7))
        if w > 1000:
            out = out.resize((out.width * 2 // 3, out.height * 2 // 3), Image.LANCZOS)
        path = DOCS / f"{prefix}-{name.removeprefix('viaduct-')}.jpg"
        out.save(path, quality=88)
        print(f"wrote {path}")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]), *sys.argv[3:6])
