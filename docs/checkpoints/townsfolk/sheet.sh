#!/bin/bash
# Side-by-side pictures of person_cap with the approved references, from the stills in this folder.
# bash docs/checkpoints/townsfolk/sheet.sh   (after still.py and handback/pose_check.py)
set -euo pipefail
cd "$(dirname "$0")"
R=../../../assets-source/refs/townsfolk
T=$(mktemp -d)
magick "$R/ref-1.jpg" -crop 400x910+130+525 +repage -resize x1100 "$T/a.png"
for v in front side back three-quarter; do magick "rest-$v.jpg" -crop 700x1330+100+30 +repage -resize x1100 "$T/$v.png"; done
magick "$T/a.png" "$T/front.png" "$T/three-quarter.png" "$T/back.png" +append -quality 88 compare-ref-1.jpg
magick "$R/ref-2.jpg" -crop 740x1300+830+240 +repage -resize x1100 "$T/w.png"
magick pose-side.jpg -crop 620x1000+0+0 +repage -resize x1100 "$T/p0.png"
magick pose-side.jpg -crop 500x1000+500+0 +repage -resize x1100 "$T/p1.png"
magick "$T/w.png" "$T/p0.png" "$T/p1.png" "$T/side.png" +append -quality 88 compare-ref-2.jpg
magick "$R/ref-1.jpg" -crop 230x250+200+530 +repage -resize x800 "$T/f1.png"
magick "$R/ref-2.jpg" -crop 260x250+1010+250 +repage -resize x800 "$T/f2.png"
magick face-1p5m.jpg -crop 300x330+810+225 +repage -resize x800 "$T/g1.png"
magick face-side-1p5m.jpg -crop 330x330+790+225 +repage -resize x800 "$T/g2.png"
magick "$T/f1.png" "$T/g1.png" "$T/f2.png" "$T/g2.png" +append -quality 88 compare-faces.jpg
magick pose-side.jpg pose-front.jpg pose-back.jpg pose-three.jpg -append -resize 1600x -quality 86 pose-sheet.jpg
rm -rf "$T"
