#!/bin/bash
# A 2 s Metal System Trace of each named tree under a clear sky at the storm timing camera, then pass-order.py.
# Usage: trace.sh <out-folder> <save> <name>=<checkout>...   (run from a checkout, one lock turn)
out=$1 save=$2; shift 2; mkdir -p "$out"
for a in "$@"; do
  n=${a%%=*} d=${a#*=} t=$out/${a%%=*}
  echo '[{"cmd":"camera","pos":[10,12,40],"look_at":[0,0,0]},{"cmd":"wait","frames":2400},{"cmd":"exit"}]' > "$t.json"
  (cd "$d" && exec caffeinate -d -u target/release/hex-world --scenario play --tier high --tier_warm off --tilt off --seed 1 \
    --fps off --present immediate --size 2560x1440 --diag --gpu_timing off --offscreen on --frame_cap off \
    --water_clock fixed --load "$save" --script "$t.json") > "$t.app.log" 2>&1 &
  sleep 25
  rm -rf "$t.trace"
  xcrun xctrace record --template 'Metal System Trace' --attach "$(pgrep -n -x hex-world)" --time-limit 2s --output "$t.trace" > "$t.txt" 2>&1
  wait
  for s in metal-gpu-intervals:xml metal-application-command-buffer-submissions:subs.xml; do
    xcrun xctrace export --input "$t.trace" --xpath "/trace-toc/run[@number=\"1\"]/data/table[@schema=\"${s%%:*}\"]" --output "$t.${s#*:}" >> "$t.txt" 2>&1
  done
  rm -rf "$t.trace"
  python3 "$(dirname "$0")/pass-order.py" "$t"
done
