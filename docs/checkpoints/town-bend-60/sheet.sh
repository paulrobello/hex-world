#!/bin/bash
# The review sheet from render.py's stills: bash docs/checkpoints/town-bend-60/sheet.sh (from the repo root)
D=docs/checkpoints/town-bend-60; R=assets-source/refs/town_street
magick montage -font /System/Library/Fonts/Supplemental/Arial.ttf -label 'ref-1 (approved)' $R/ref-1.jpg -label 'sharp bend: a house, two shops, five lamps' $D/tile.jpg \
  -label 'ref-2 (approved)' $R/ref-2.jpg -label 'sharp bend between a town street and a junction' $D/scene.jpg \
  -label 'ref-3 (approved), paving' $R/ref-3.jpg -label 'forecourt corner, 1.7 m eye height' $D/forecourt.jpg \
  -label 'the whole tile from above' $D/top.jpg -label 'paving outside the bend' $D/outer-top.jpg \
  -label 'inside corner from above' $D/inner-top.jpg -label 'inside corner at eye height' $D/inner-eye.jpg \
  -label 'across the road at eye height' $D/street-eye.jpg -label 'along the pavement' $D/pavement-eye.jpg \
  -label 'join to a town street' $D/seam-street-top.jpg -label 'join to a town junction' $D/seam-junction-top.jpg \
  -pointsize 26 -geometry 1000x640+8+8 -tile 2x7 -quality 86 $D/sheet.jpg
