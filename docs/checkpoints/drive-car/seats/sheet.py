#!/usr/bin/env python3
"""Lays the seat stills out: a row per spot in spots.txt, looking ahead, right, back and left, and keeps
each spot's view ahead at full size. Usage: sheet.py <captures> <out dir>"""

import shutil
import sys
from pathlib import Path

from PIL import Image, ImageDraw

src, out = Path(sys.argv[1]), Path(sys.argv[2])
spots = [line.split() for line in (out / "spots.txt").read_text().splitlines() if line.strip()]
W, H, BAR = 640, 400, 26
sheet = Image.new("RGB", (4 * W, len(spots) * (H + BAR)), (20, 20, 20))
draw = ImageDraw.Draw(sheet)
for row, (name, at) in enumerate(spots):
    y = row * (H + BAR)
    draw.text((8, y + 6), f"{name}   x,y,z {at}   ahead, right, back, left", fill=(235, 235, 235), font_size=15)
    for col, yaw in enumerate((0, 90, 180, 270)):
        im = Image.open(src / name / f"seat-{yaw:03d}.jpg").resize((W, H), Image.LANCZOS)
        sheet.paste(im, (col * W, y + BAR))
    shutil.copy(src / name / "seat-000.jpg", out / f"{name}-000.jpg")
sheet.save(out / "comparison.jpg", quality=88)
print(f"wrote {out / 'comparison.jpg'}")
