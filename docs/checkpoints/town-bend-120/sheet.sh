#!/bin/bash
# The review sheet from render.py's stills: bash docs/checkpoints/town-bend-120/sheet.sh (from the repo root)
D=docs/checkpoints/town-bend-120; R=assets-source/refs/town_street
magick montage -font /System/Library/Fonts/Supplemental/Arial.ttf -label 'ref-1 (approved)' $R/ref-1.jpg -label 'wide bend: a house, three shops' $D/tile.jpg \
  -label 'ref-2 (approved)' $R/ref-2.jpg -label 'between a town junction and a town street' $D/scene.jpg \
  -label 'ref-3 (approved), paving' $R/ref-3.jpg -label 'along the outside, at street level' $D/outside-walk.jpg \
  -label 'finished junction (same renderer)' docs/checkpoints/town-junction/tile.jpg -label 'whole tile from above' $D/top.jpg \
  -label 'join to a town street' $D/seam-street-top.jpg -label 'join to a town junction' $D/seam-junction-top.jpg \
  -label 'join to a town street, eye level' $D/seam-street.jpg -label 'inside shop, eye level' $D/inside-eye.jpg \
  -pointsize 26 -geometry 1000x640+8+8 -tile 2x6 -quality 86 $D/sheet.jpg
