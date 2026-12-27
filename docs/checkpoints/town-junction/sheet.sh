#!/bin/bash
# The review sheet from render.py's stills: bash docs/checkpoints/town-junction/sheet.sh (from the repo root)
D=docs/checkpoints/town-junction; R=assets-source/refs/town_street
magick montage -font /System/Library/Fonts/Supplemental/Arial.ttf -label 'ref-1 (approved)' $R/ref-1.jpg -label 'junction with three shops' $D/tile.jpg \
  -label 'ref-2 (approved)' $R/ref-2.jpg -label 'junction, three shops, a street on one arm' $D/scene.jpg \
  -label 'ref-3 (approved), paving' $R/ref-3.jpg -label 'corner, forecourt and threshold' $D/corner-low.jpg \
  -label 'finished street (engine)' docs/checkpoints/town-street-play/town-play.jpg -label 'paving round a corner, from above' $D/corner-top.jpg \
  -label 'join to a town street' $D/seam-top.jpg -label 'along the pavement' $D/corner-side.jpg \
  -pointsize 26 -geometry 1000x640+8+8 -tile 2x5 -quality 86 $D/sheet.jpg
