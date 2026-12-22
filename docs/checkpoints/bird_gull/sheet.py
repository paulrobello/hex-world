"""The bird_gull owner review sheet: the approved references beside the textured EEVEE stills and the
in-engine shots (MiniMac, `gull.json`, the harbour world, --tilt off --clock fixed --water_clock fixed).

    python3 docs/checkpoints/bird_gull/sheet.py [<shots dir>]

Given the run's shots folder (`make shots-piece SCRIPT=docs/checkpoints/bird_gull/gull.json OUT=<dir>`),
it first copies the perch shots and the glide frame with the most gulls in flight here as JPEG, with
the dumps it chose from, and writes picks.json. The EEVEE stills are
assets-source/kit/bird_gull/renders/vs_*.jpg (scripts/blender/fauna_sheet.py).
"""
import json
import pathlib
import sys

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
REPO = HERE.parents[2]
REFS = REPO / "assets-source" / "refs" / "gull"
RENDERS = REPO / "assets-source" / "kit" / "bird_gull" / "renders"
PERCH = ["gl-perch-bollards", "gl-perch-bollard-close", "gl-perch-ridge", "gl-perch-ridge-close", "gl-glide-wide"]
W, H, CAP = 600, 375, 24


def pick(src):
    for name in PERCH:
        Image.open(src / f"{name}.jpg").convert("RGB").save(HERE / f"{name}.jpg", quality=88)
    flying = {}
    for k in range(6):
        d = json.loads((src / f"gl-glide-{k}.json").read_text())["boids"]
        flying[k] = d["gulls"] - d["gulls_roosting"]
    k = max(flying, key=lambda i: (flying[i], -i))
    Image.open(src / f"gl-glide-{k}.jpg").convert("RGB").save(HERE / "gl-glide.jpg", quality=88)
    for name in ["gl-perch-state", f"gl-glide-{k}"]:
        (HERE / f"{name}.json").write_text((src / f"{name}.json").read_text())
    perch = json.loads((src / "gl-perch-state.json").read_text())["boids"]
    picks = {"glide_frame": k, "gulls_flying_by_frame": flying,
             "at_perch_shots": {key: perch[key] for key in ("birds", "species", "gulls", "gulls_roosting", "roosts", "roosting")}}
    (HERE / "picks.json").write_text(json.dumps(picks, indent=2) + "\n")
    print(json.dumps(picks))


def cell(path, w=W, h=H):
    im = Image.open(path).convert("RGB")
    im.thumbnail((w, h))
    return im


def main():
    if len(sys.argv) > 1:
        pick(pathlib.Path(sys.argv[1]))
    rows = [
        [(REFS / "ref-1.jpg", "ref-1 (approved): glide"), (REFS / "ref-3.jpg", "ref-3 (approved): perched on a bollard"),
         (REFS / "ref-2.jpg", "ref-2 (approved): wing planform")],
        [(RENDERS / "vs_ref1_glide.jpg", "EEVEE: ref-1 | glide | flap"), (RENDERS / "vs_ref3_perch.jpg", "EEVEE: ref-3 | perched (sweep fold)"),
         (RENDERS / "play_distance.jpg", "EEVEE: play distance (64 px)")],
        [(HERE / "gl-glide.jpg", "in engine: gulls gliding after the 22 s launch, from above"),
         (HERE / "gl-perch-bollards.jpg", "in engine: gulls on the quay bollards"),
         (HERE / "gl-perch-bollard-close.jpg", "in engine: a gull on a bollard, close")],
        [(HERE / "gl-perch-ridge.jpg", "in engine: gulls on the store's ridge"),
         (HERE / "gl-perch-ridge-close.jpg", "in engine: the ridge, close"),
         (HERE / "gl-glide-wide.jpg", "in engine: the second gull flock over the sea while the first sits")],
    ]
    sheet = Image.new("RGB", (3 * W, len(rows) * (H + CAP)), (24, 24, 24))
    d = ImageDraw.Draw(sheet)
    for r, row in enumerate(rows):
        for c, (path, cap) in enumerate(row):
            x, y = c * W, r * (H + CAP)
            im = cell(path)
            sheet.paste(im, (x + (W - im.width) // 2, y + CAP + (H - im.height) // 2))
            d.text((x + 6, y + 6), cap, fill=(230, 230, 230))
    sheet.save(HERE / "sheet.jpg", quality=85)


main()
