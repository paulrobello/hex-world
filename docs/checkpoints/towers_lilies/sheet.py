"""Builds towers.jpg, lilies.jpg and play.jpg, before (left) beside after (right), from two picture folders of
`shots.py`'s scripts: uv run --no-project --with pillow python docs/checkpoints/towers_lilies/sheet.py <before> <after>"""
import pathlib
import sys

from PIL import Image, ImageDraw

HERE = pathlib.Path(__file__).parent
before, after = map(pathlib.Path, sys.argv[1:3])
W, H = 960, 600
SHEETS = {
    "towers": [("lighthouse, 4 m from the wall", "lighthouse-sun"), ("lighthouse, close to the wall", "lighthouse-near"),
               ("windmill, 4 m from the wall", "windmill-sun"), ("windmill, close to the wall", "windmill-near"),
               ("second windmill, 4 m from the wall", "windmill_b-sun"), ("lighthouse, sun ahead", "lighthouse-shade"),
               ("windmill, sun to the side", "windmill-side")],
    "lilies": [("three pads, standing", "lily_cluster-walk"), ("with a flower, standing", "lily_cluster_b-walk"),
               ("with a bud, standing", "lily_cluster_c-walk"), ("from a boat", "lily_cluster_b-low")],
    "play": [("lighthouse, play camera", "lighthouse-play"), ("windmill, play camera", "windmill-play"),
             ("second windmill, play camera", "windmill_b-play"), ("windmill, play camera, sun ahead", "windmill-play-back"),
             ("lily pads, play camera", "lilies-play")],
}
for name, rows in SHEETS.items():
    s = Image.new("RGB", (2 * W, H * len(rows)))
    d = ImageDraw.Draw(s)
    for y, (title, shot) in enumerate(rows):
        for x, (tag, folder) in enumerate((("before", before), ("after", after))):
            s.paste(Image.open(folder / f"{shot}.jpg").convert("RGB").resize((W, H)), (x * W, y * H))
            d.rectangle((x * W, y * H, x * W + 400, y * H + 28), fill="black")
            d.text((x * W + 8, y * H + 5), f"{title}: {tag}", fill="white", font_size=17)
    s.save(HERE / f"{name}.jpg", quality=86)
