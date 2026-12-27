#!/bin/bash
# Assembles six.py's stills.   bash docs/checkpoints/townsfolk/sheet_six.sh
set -euo pipefail
cd "$(dirname "$0")"
R=../../../assets-source/refs/townsfolk/ref-1.jpg
magick \( "$R" -crop 2200x1000+110+500 +repage -resize 2400x \) \( six-row.jpg -resize 2400x \) -append -quality 88 six-beside-ref-1.jpg
for v in front 34; do for i in 0 1 2 3 4 5; do magick "face-$i-$v.tmp.jpg" -gravity center -crop 400x480+0-20 +repage "f-$v-$i.tmp.png"; done; done
montage f-front-[0-5].tmp.png f-34-[0-5].tmp.png -tile 6x2 -geometry +2+2 -quality 90 six-faces-1p5m.jpg
for v in side front; do magick walk-$v-[0-5].tmp.jpg -append -resize 1800x -quality 86 "six-walk-$v.jpg"; done
magick lods-0.tmp.jpg -gravity center -crop 2400x740+0+0 +repage a.tmp.png
magick lods-1.tmp.jpg -gravity center -crop 2400x740+0+0 +repage b.tmp.png
magick a.tmp.png b.tmp.png -append -quality 88 six-lods.jpg
magick hem-0.tmp.jpg hem-1.tmp.jpg -append -resize 1800x -quality 88 hem-now-and-proposed.jpg
rm -f ./*.tmp.jpg ./*.tmp.png six-row.jpg
