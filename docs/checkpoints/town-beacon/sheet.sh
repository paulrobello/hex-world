#!/bin/bash
# The review sheet from make_shots.py's shots and render.py's stills: bash docs/checkpoints/town-beacon/sheet.sh (repo root)
D=docs/checkpoints/town-beacon; S=$D/shots; R=assets-source/refs/town_crossing; T=$(mktemp -d)
magick $R/ref-1.jpg -crop 420x640+250+470 +repage $T/r1.png
magick $R/ref-1.jpg -crop 420x640+1610+330 +repage $T/r1b.png
magick $R/ref-3.jpg -crop 900x1400+750+220 +repage $T/r3.png
magick $S/day-close.jpg -crop 640x1000+480+0 +repage $T/close.png
magick $S/night-close.jpg -crop 640x1000+480+0 +repage $T/nclose.png
magick $S/day-globe.jpg -crop 640x1000+480+0 +repage $T/globe.png
F=/System/Library/Fonts/Supplemental/Arial.ttf
magick montage -font $F -label 'ref-1 (approved): proportions' $T/r1.png -label 'ref-1, the other beacon' $T/r1b.png -label 'ref-3 (approved): paint and glass only' $T/r3.png \
  -label 'game, noon, sunny pavement' $T/close.png -label 'game, the globe at noon' $T/globe.png -label 'game, 9:30 PM' $T/nclose.png \
  -pointsize 22 -geometry 480x750+6+6 -tile 6x1 $T/top.png
magick montage -font $F -label 'game: beside the street lamp, noon' $S/day-lamp.jpg -label 'game: beside the street lamp, 9:30 PM' $S/night-lamp.jpg -label 'game: at dusk' $S/dusk-lamp.jpg \
  -label 'game: play camera from the sunny side' $S/day-play.jpg -label 'game: play camera at night' $S/night-play.jpg -label 'game: the shaded pavement' $S/day-shade.jpg \
  -label 'game: winter snow' $S/snow-lamp.jpg -label 'game: rain' $S/wet-lamp.jpg -label 'game: the foot' $S/day-foot.jpg \
  -pointsize 22 -geometry 976x610+6+6 -tile 3x3 $T/mid.png
magick montage -font $F -label 'Blender: street lamp, beacon, 1.7 m person' $D/still-scale.jpg -label 'Blender: the same with the night lights on' $D/still-scale-night.jpg -label 'Blender: the three levels of detail' $D/still-lods.jpg \
  -pointsize 22 -geometry 976x760+6+6 -tile 3x1 $T/low.png
magick -font $F -pointsize 22 -background white -gravity center label:'game: the same 4.4 m round the beacon at 60, 140 (LOD0), 160, 260, 390 (LOD1) and 410 m (LOD2), every pixel enlarged' $T/dl.png
magick $D/distance.png -resize 2900x $T/d.png
magick $T/top.png $T/mid.png $T/d.png $T/dl.png $T/low.png -background white -gravity center -append -quality 86 $D/sheet.jpg
rm -rf $T
