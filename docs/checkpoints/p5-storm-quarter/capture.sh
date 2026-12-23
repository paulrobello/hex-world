#!/usr/bin/env bash
# One tree's review frames as PNGs: bash capture.sh <checkout with a release binary> <frames dir> <tree name> <save>
# The scripts and the save are read from this checkout, the shaders from the tree's own assets/.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
tree=$(cd "$1" && pwd); out=$2; name=$3; save=$4
for size in 2560x1440 1280x800; do
  for script in storm-quarter storm-quarter-motion; do
    (cd "$tree" && rm -rf target/shots && mkdir -p target/shots && caffeinate -d -u target/release/hex-world \
      --scenario play --tier high --tilt off --seed 1 --fps off --clock fixed --water_clock fixed --size "$size" \
      --load "$save" --script "$here/$script.json" >"$out/$name-$size-$script.log" 2>&1)
    mkdir -p "$out/$size/$name"
    mv "$tree"/target/shots/*.png "$out/$size/$name/"
  done
done
