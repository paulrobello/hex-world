#!/bin/bash
# Shoots the driver's view from each seat spot tried (HEXW_DRIVE_SEAT overrides the seat) and lays them
# out in comparison.jpg: a row per spot, looking ahead, right, back and left. Needs a release build and a
# booked load-sensitive window. Usage, from the repo root: bash docs/checkpoints/drive-car/seats/seats.sh
set -euo pipefail
here=docs/checkpoints/drive-car/seats
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
while read -r name at; do
  mkdir -p "$tmp/$name"
  HEXW_DRIVE_SEAT=$at python3 scripts/shots/piece.py --script "$here/seat.json" --out "$tmp/$name" \
    -- --scenario play --clock fixed --water_clock fixed
done <"$here/spots.txt"
python3 "$here/sheet.py" "$tmp" "$here"
