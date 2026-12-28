"""Draws handback/room.json's options for the sharp inside corner from above, one plan each, to options.png.

    python3 docs/checkpoints/town-bend-60/plan.py"""
import json
import math
import pathlib

from PIL import Image, ImageDraw, ImageFont

HERE = pathlib.Path(__file__).resolve().parent
ROWS = json.loads((HERE / "handback/room.json").read_text())["insideLanes"]
BREAKS = {"co": "body off the paving, lane outside the 5.15 band", "O1": "breaks: radius at least 1 m", "O2": "breaks: radius at least 1 m",
          "O3": "breaks: backs meet at 10.6, 5.15 band", "O4": "breaks: backs meet at 10.6, 5.15 band",
          "O5": "breaks: 3.95 band; not checked against the lamps"}
BACKS = {"O3": ("round", 0.6), "O4": ("cut", 11.3)}
W, H, K = 620, 560, 82  # pixels, pixels a metre
S, C, T = 0.5, math.cos(math.radians(30)), math.tan(math.radians(30))
FONT = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", 17)
sheet = Image.new("RGB", (3 * W, 2 * H), "white")
for n, row in enumerate(ROWS):
    img = Image.new("RGB", (W, H), (112, 150, 84))
    d = ImageDraw.Draw(img)

    def px(b, t):
        return (W / 2 + t * K, H - 30 - (b - 6.3) * K)

    def edge(dist, far=14.0):  # the two lines `dist` from the arms' axes, meeting on the bisector
        return [(far, -(far - 2 * dist) * T), (2 * dist, 0.0), (far, (far - 2 * dist) * T)]

    def region(line, fill):
        d.polygon([px(*p) for p in [(5.0, -9.0), (14.0, -9.0), *line, (14.0, 9.0), (5.0, 9.0)]], fill=fill)
    back = edge(5.30)
    kind, size = BACKS.get(row["option"][:2], ("", 0))
    if kind == "cut":
        half = (size - 10.6) * T
        back = [back[0], (size, -half), (size, half), back[2]]
    elif kind == "round":
        mid = 2 * (5.30 + size)
        back = [back[0], *((mid - size * math.cos(math.radians(a)), size * math.sin(math.radians(a))) for a in range(-60, 61, 4)), back[2]]
    region(back, (190, 187, 180))
    fc = 4 * math.sqrt(3)  # the road's kerb: concentric arcs about the bend's centre
    for r, dist, fill in ((0.2141, 3.25, (225, 222, 212)), (0.4641, 3.0, (70, 70, 74))):
        arc = [(fc - r * math.cos(math.radians(a)), r * math.sin(math.radians(a))) for a in range(-60, 61, 4)]
        region([edge(dist)[0], *arc, edge(dist)[2]], fill)
    for dist in (3.95, 5.15):
        d.line([px(*p) for p in edge(dist)], fill=(60, 110, 200), width=2)
    depth = row["arcsStartAlongArm"] * T
    for lane in ("lane4.2", "lane4.9"):
        r = row[lane]["radius"]
        out = [(14.0, (14.0 - 2 * (depth - r)) * T)]
        path = [(2 * depth - r * math.cos(math.radians(a)), r * math.sin(math.radians(a))) for a in range(-60, 61, 3)]
        full = [(b, -t) for b, t in out] + path + out
        ok = row[lane]["bodyToBack"] >= 0  # the whole body on the paving
        d.line([px(*p) for p in full], fill=(20, 130, 40) if ok else (215, 60, 30), width=4)
        x, y = px(2 * depth - r, 0)
        d.ellipse([x - 0.28 * K, y - 0.28 * K, x + 0.28 * K, y + 0.28 * K], outline=(20, 20, 20), width=2)
    d.rectangle([0, 0, W, 72], fill="white")
    d.text((8, 4), row["option"], fill="black", font=FONT)
    d.text((8, 26), f"4.9 lane: {row['lane4.9']['fromNearerAxis'][1]} m from axis, body to back {row['lane4.9']['bodyToBack']} m", fill="black", font=FONT)
    d.text((8, 48), BREAKS[row["option"][:2]], fill=(170, 30, 10), font=FONT)
    sheet.paste(img, (n % 3 * W, n // 3 * H))
sheet.save(HERE / "options.png")
