"""Before and after sheets from the runs of make_shots.py: python3 docs/checkpoints/birds-close/sheets.py <out dir>,
where <out dir> holds {before,after}-{oak-1,oak-4,harbour-1}/ with the runs' PNG frames. "Before" is p8-boid-ao
(e449666). oak-1 has goldfinches on the oak, oak-4 starlings (the species order follows the seed)."""
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
W, H, CAP = 720, 540, 30
FULL = (0, 0, 1440, 1080)
MID = (240, 180, 1200, 900)
SHEETS = {
    "gull": ("harbour-1", [("gull-bollard-side", "side", MID), ("gull-bollard-other", "other side", MID), ("gull-bollard-rear", "from behind, to the side", MID),
                           ("gull-bollard-behind", "from behind", MID)]),
    "gull-legs": ("harbour-1", [("gull-feet-side", "feet on the bollard", FULL), ("gull-feet-front", "from the front", FULL),
                                ("gull-ridge-front", "on the store's ridge", MID), ("gull-ridge-feet-front", "feet on the ridge", FULL)]),
    "goldfinch": ("oak-1", [("oak-low-side", "side", MID), ("oak-low-other", "other side", MID), ("oak-low-rear", "from behind", MID), ("oak-top-front", "from the front", MID)]),
    "starling": ("oak-4", [("oak-low-side", "side", MID), ("oak-low-other", "other side", MID), ("oak-low-rear", "from behind", MID), ("oak-top-front", "from the front", MID)]),
}
# Gulls overhead just after the launch: (frame, crop x, y, width). The flock flies its own way in every run (frame
# times differ), so each side's crops are picked by eye for the frames behind the committed sheet.
FLIGHT = {
    "before": [("gull-launch-03", 1200, 220, 240), ("gull-launch-06", 1240, 90, 200), ("gull-launch-08", 1120, 380, 240), ("gull-launch-03", 800, 250, 240)],
    "after": [("gull-launch-00", 1160, 390, 280), ("gull-launch-00", 480, 300, 280), ("gull-launch-01", 1160, 290, 280), ("gull-launch-03", 960, 170, 280)],
}


def font(size):
    return ImageFont.load_default(size)


def cell(path, label, crop):
    im = Image.new("RGB", (W, H + CAP), (16, 16, 18))
    im.paste(Image.open(path).convert("RGB").crop(crop).resize((W, H), Image.Resampling.LANCZOS), (0, CAP))
    ImageDraw.Draw(im).text((8, 5), label, fill=(240, 240, 240), font=font(17))
    return im


def sheet(name, rows):
    out = Image.new("RGB", (W * len(rows[0]), (H + CAP) * len(rows)))
    for y, row in enumerate(rows):
        for x, im in enumerate(row):
            out.paste(im, (x * W, y * (H + CAP)))
    out.save(HERE / f"{name}.jpg", quality=88)
    print(name, out.size)


src = pathlib.Path(sys.argv[1])
for name, (run, views) in SHEETS.items():
    bird = name.split("-")[0]
    sheet(name, [[cell(src / f"{t}-{run}" / f"{v}.png", f"{t}: {bird}, {label}", crop) for v, label, crop in views] for t in ("before", "after")])
sheet("play-distance", [[cell(src / f"{t}-{run}" / f"{v}.png", f"{t}: {label}, normal play distance", FULL)
                         for run, v, label in (("oak-1", "oak-play", "goldfinches on the oak"), ("oak-4", "oak-play", "starlings on the oak"), ("harbour-1", "gull-play", "gulls on the bollards"))]
                        for t in ("before", "after")])
sheet("gull-flight", [[cell(src / f"{t}-harbour-1" / f"{f}.png", f"{t}: gull in flight, from below", (x, y, x + w, y + w * 3 // 4)) for f, x, y, w in FLIGHT[t]]
                      for t in ("before", "after")])
