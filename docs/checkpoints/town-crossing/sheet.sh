#!/bin/bash
# The review sheet from render.py's stills and the engine's shots: bash docs/checkpoints/town-crossing/sheet.sh (from the repo root)
D=docs/checkpoints/town-crossing; R=assets-source/refs/town_crossing
magick montage -font /System/Library/Fonts/Supplemental/Arial.ttf -label 'ref-1 (approved): layout' $R/ref-1.jpg -label 'crossing, plain posts for the beacons' $D/ref1.jpg \
  -label 'ref-2 (approved): paint and dropped kerb' $R/ref-2.jpg -label 'the same corner' $D/ref2.jpg \
  -label 'in the game' $D/play-scene.jpg -label 'in the game, paint and far kerb' $D/play-bars.jpg \
  -label 'finished town street (same renderer)' $D/scene-street.jpg -label 'crossing' $D/scene.jpg \
  -label 'dropped kerb from the road' $D/kerb-road.jpg -label 'whole tile from above' $D/top.jpg \
  -label 'in the game, from a car' $D/play-drive.jpg -label 'in the game, high view' $D/play-overview.jpg \
  -pointsize 26 -geometry 1000x640+8+8 -tile 2x6 -quality 86 $D/sheet.jpg
