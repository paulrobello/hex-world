"""Builds the before-and-after review sheets in this folder from two shot sets of make_shots.py's scripts:
python3 docs/checkpoints/flora-closeup/make_sheets.py <shots dir>, which holds before, after (kit.json), before-play,
after-play (play.json), before-winter, after-winter, before-autumn and after-autumn (kit-season.json with --season winter and
--season autumn), each a folder of fl-*.png."""
import pathlib
import sys

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).parent
SRC = pathlib.Path(sys.argv[1])
W, GAP = 640, 6
ALL = ("behind", "left", "ahead", "right")
SHEETS = {
    "black": [("", f"{p}-{s}") for p in ("wildflower_clump", "beach_dunegrass") for s in ALL]
    + [("", f"{p}-{s}") for p in ("wildflower_clump_b", "wildflower_clump_c", "beach_dunegrass_b", "beach_dunegrass_c",
                                  "wildflower_single", "wildflower_single_b", "wildflower_single_c", "wildflower_single_d",
                                  "wildflower_single_e") for s in ("behind", "ahead")]
    + [("", n) for n in ("wildflower_clump-far-ahead", "beach_dunegrass-far-ahead", "wildflower_clump-play", "beach_dunegrass-play")]
    + [(f"-{t}", n) for t in ("winter", "autumn") for n in ("wildflower_clump-behind", "beach_dunegrass-behind")],
    "wheat": [("-play", f"wheat-{k}") for k in (*range(6), "play")],
    "hedge": [("", f"hedge_{p}-0") for p in ("junction", "end", "bend", "run", "oak")]
    + [("-play", n) for n in ("hedge-bend-0", "hedge-bend-3", "hedge-end-0", "hedge-end-1", "hedge-end2-0", "hedge-end2-1")],
    "sapling": [("", f"sapling_spruce{v}-{s}") for v in ("", "_b", "_c") for s in ("behind", "left", "ahead")],
    "snow": [(f"-{t}", f"{p}-{s}") for t in ("winter", "autumn") for p, sides in (
        *((p, ("behind", "ahead")) for p in ("wildflower_clump", "wildflower_single", "beach_dunegrass", "beach_dunegrass_b",
                                             "beach_dunegrass_c")), ("hedge_run", ("side", "end")),
        *((p, ("behind", "ahead")) for p in ("sapling_spruce", "wheat_field"))) for s in sides],
}


def cell(when: str, kind: str, name: str) -> Image.Image:
    im = Image.open(SRC / f"{when}{kind}" / f"fl-{name}.png").convert("RGB")
    im = im.resize((W, round(im.height * W / im.width)), Image.LANCZOS)
    text = f"{when} {name}{kind.replace('-play', '').replace('-', ' ')}"
    d = ImageDraw.Draw(im)
    d.rectangle((0, 0, 10 + 6.2 * len(text), 16), fill=(0, 0, 0))
    d.text((4, 3), text, fill=(255, 255, 255))
    return im


for sheet, views in SHEETS.items():
    cells = [cell(when, *v) for v in views for when in ("before", "after")]
    h, rows = cells[0].height, -(-len(cells) // 4)
    out = Image.new("RGB", (4 * W + 3 * GAP, rows * h + (rows - 1) * GAP), "white")
    for k, im in enumerate(cells):
        out.paste(im, (k % 4 * (W + GAP), k // 4 * (h + GAP)))
    out.save(HERE / f"{sheet}.jpg", quality=80)
    print(sheet, out.size)
