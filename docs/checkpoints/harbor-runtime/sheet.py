"""The harbour runtime review sheet (owner HQ1, HQ3, HQ4): in-engine shots from MiniMac
(`harbor-rt.json`, --tilt off --clock fixed --water_clock fixed), captioned, in a 3-column grid.

    python3 docs/checkpoints/harbor-runtime/sheet.py [target/shots]

Given the run's shots folder, it first picks the perch pair whose dump shows the most birds
roosting and the sea frame whose sailing boat is nearest the breakwater, copies the picks and the
dumps here as JPEG and JSON, and writes picks.json.
"""
import json
import math
import pathlib
import sys

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).resolve().parent
# The breakwater's centre in the run's world (the harbour at (1, 0), rotation 0).
BREAKWATER = (31.54, 3.37)
CELLS = [
    ("harbor-rt-perch-bollards", "HQ1: birds on the quay bollards (starlings: no gull piece yet)"),
    ("harbor-rt-perch-ridge", "HQ1: birds on the store's ridge"),
    ("harbor-rt-berths", "HQ4 berths (sailing by anchor-prop-1, rowing at the jetty); HQ3 flat basin vs foamy sea"),
    ("harbor-rt-calm", "the sailing berth from the sea: swash and foam stay on the outer face"),
    ("harbor-rt-overview", "HQ4: overview, the berths and the open-sea boats"),
    ("harbor-rt-sea", "HQ4: overhead, the sailing boat nearest the breakwater"),
]
W, H, CAP, COLS = 640, 400, 26, 3


def pick(src):
    """Copies the chosen frames from the run's shots folder `src` and records why."""
    def dump(name):
        return json.loads((src / f"{name}.json").read_text())

    def roosting(d):
        return d["boids"]["roosting"]

    perch = max("ab", key=lambda k: roosting(dump(f"harbor-rt-perch-{k}")))
    sea = []
    for k in range(10):
        d = dump(f"harbor-rt-sea-{k}")
        boats = d["play"]["boats"]["list"]
        near = min(
            (math.dist(b["pos"], BREAKWATER) for b in boats if b["kind"] == "sailing" and b["state"] == "moving"),
            default=math.inf,
        )
        sea.append((near, k))
    near, k = min(sea)
    copies = {
        "harbor-rt-perch-bollards": f"harbor-rt-perch-bollards-{perch}",
        "harbor-rt-perch-ridge": f"harbor-rt-perch-ridge-{perch}",
        "harbor-rt-berths": "harbor-rt-berths",
        "harbor-rt-calm": "harbor-rt-calm",
        "harbor-rt-overview": "harbor-rt-overview",
        "harbor-rt-sea": f"harbor-rt-sea-{k}",
    }
    for out, name in copies.items():
        Image.open(src / f"{name}.png").convert("RGB").save(HERE / f"{out}.jpg", quality=88)
    for name in ["harbor-rt-state", f"harbor-rt-perch-{perch}", f"harbor-rt-sea-{k}"]:
        (HERE / f"{name}.json").write_text((src / f"{name}.json").read_text())
    picks = {
        "perch_pair": perch,
        "roosting": {x: roosting(dump(f"harbor-rt-perch-{x}")) for x in "ab"},
        "sea_frame": k,
        "sea_nearest_sailing_to_breakwater_m": {str(i): round(n, 2) for n, i in sorted(sea, key=lambda t: t[1])},
    }
    (HERE / "picks.json").write_text(json.dumps(picks, indent=2) + "\n")
    print(json.dumps(picks))


def main():
    if len(sys.argv) > 1:
        pick(pathlib.Path(sys.argv[1]))
    rows = (len(CELLS) + COLS - 1) // COLS
    sheet = Image.new("RGB", (COLS * W, rows * (H + CAP)), (24, 24, 24))
    d = ImageDraw.Draw(sheet)
    for i, (name, cap) in enumerate(CELLS):
        x, y = (i % COLS) * W, (i // COLS) * (H + CAP)
        im = Image.open(HERE / f"{name}.jpg").convert("RGB")
        im.thumbnail((W, H))
        sheet.paste(im, (x + (W - im.width) // 2, y + CAP + (H - im.height) // 2))
        d.text((x + 6, y + 6), cap, fill=(230, 230, 230))
    sheet.save(HERE / "sheet.jpg", quality=85)


main()
