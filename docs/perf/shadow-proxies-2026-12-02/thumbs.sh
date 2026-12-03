#!/usr/bin/env bash
# The tile thumbnails of one checkout's release binary (what make thumbs captures, without its webp
# step), load-guarded like census.sh, copied to <out-dir>/<label>/.
# usage: thumbs.sh <checkout> <label> <out-dir> [extra hex-world args]   (python3 on PATH needs Pillow for
# check_frames.py)
set -uo pipefail
tree=$1 label=$2 out=$3
shift 3
load() { sysctl -n vm.loadavg | awk '{print $2}'; }
ok() { awk -v l="$1" 'BEGIN { exit !(l <= 15) }'; }
for _ in $(seq 1 60); do lb=$(load); ok "$lb" && break; sleep 10; done
ok "$lb" || { echo "$label: load $lb > 15 after 10 min"; exit 1; }
mkdir -p "$out/$label"
cd "$tree" || exit 1
rm -rf target/shots/thumbs
start=$(date +%s)
bash scripts/shots/run.sh target/release/hex-world --thumbs "$@" >"$out/$label/thumbs.log" 2>&1
ec=$?
la=$(load)
cp -R target/shots/thumbs "$out/$label/"
valid=true
ok "$la" || valid=false
printf '{"label":"%s","exit":%d,"seconds":%d,"load_before":%s,"load_after":%s,"valid":%s,"pngs":%d}\n' \
  "$label" "$ec" $(($(date +%s) - start)) "$lb" "$la" "$valid" "$(ls "$out/$label/thumbs"/*.png | wc -l)" >"$out/$label/run.json"
cat "$out/$label/run.json"
