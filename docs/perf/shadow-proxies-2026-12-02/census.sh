#!/usr/bin/env bash
# One census and shot run of docs/checkpoints/far-cascade-lod/world2066.json on the 2,066-tile save:
# play, High, grass off, tilt off, seed 1, 2560x1440, fixed clocks, offscreen, HEXW_KIT_QUEUE on.
# Load-guarded: the 1-minute load must be <= 15 before (waits up to 10 min) and after; a run over the
# limit afterwards is marked invalid in run.json.
# usage: census.sh <checkout> <out-dir> <label> [extra hex-world args, e.g. --shadow_proxy off]
set -uo pipefail
tree=$1 out=$2 label=$3
shift 3
load() { sysctl -n vm.loadavg | awk '{print $2}'; }
ok() { awk -v l="$1" 'BEGIN { exit !(l <= 15) }'; }
for _ in $(seq 1 60); do lb=$(load); ok "$lb" && break; sleep 10; done
ok "$lb" || { echo "$label: load $lb > 15 after 10 min"; exit 1; }
mkdir -p "$out/$label"
cd "$tree" || exit 1
rm -f target/shots/draws-*.png target/shots/draws-*.json
start=$(date +%s)
HEXW_KIT_QUEUE=1 caffeinate -d -u target/release/hex-world --scenario play --tier high --grass off --tilt off \
  --seed 1 --fps off --size 2560x1440 --clock fixed --water_clock fixed --offscreen on \
  --load docs/perf/post-arc001-2026-10-16/local-world.hexworld \
  --script docs/checkpoints/far-cascade-lod/world2066.json "$@" >"$out/$label/run.log" 2>&1
ec=$?
la=$(load)
cp target/shots/draws-*.png target/shots/draws-*.json "$out/$label/" 2>/dev/null
valid=true
ok "$la" || valid=false
printf '{"label":"%s","args":"%s","exit":%d,"seconds":%d,"load_before":%s,"load_after":%s,"valid":%s}\n' \
  "$label" "$*" "$ec" $(($(date +%s) - start)) "$lb" "$la" "$valid" >"$out/$label/run.json"
cat "$out/$label/run.json"
