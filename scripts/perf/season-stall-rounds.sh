#!/usr/bin/env bash
# Season warm-up cost (PRD §15 P5 Seasons, owner question Q1). Run from a repo checkout with a built
# `dist/` and `e2e/node_modules`, on a quiet host. Each session is one `e2e/season-stall.mjs` run with
# `season_warm` on or off, the arms alternating by round. Every session launches the test browser on
# a fresh temporary profile, so the browser's own shader disk cache starts empty. The macOS Metal
# shader cache is left alone: it lives per bundle id under DARWIN_USER_CACHE_DIR
# (`com.google.chrome.for.testing.helper`), shared by every Chrome for Testing install on the
# account, including other projects' gates. Each session records the 1-minute load before and
# after; one over PERF_LOAD_LIMIT (15) is flagged in its result, never averaged in.
# usage: bash scripts/perf/season-stall-rounds.sh <out dir> [rounds]
set -euo pipefail
ulimit -n 10240
OUT="${1:?out dir}"
ROUNDS="${2:-3}"
mkdir -p "$OUT"
for ((r = 1; r <= ROUNDS; r++)); do
  for arm in on off; do
    if ((r % 2 == 0)); then arm=$([ "$arm" = on ] && echo off || echo on); fi
    echo "$(date -u +%H:%M:%S) season_warm=$arm round $r (load $(sysctl -n vm.loadavg))"
    # The host is waited for here too: a long wait inside the session would use up its timeout.
    node e2e/perf-load.mjs
    # A session's own waits are bounded, but one has hung idle with its browser gone (2026-12-20,
    # MiniMac): the hard timeout keeps that to one lost session.
    SEASON_QUERY="season_warm=$arm" timeout -k 15 300 caffeinate -d -u node e2e/season-stall.mjs dist "$OUT/$arm-r$r.json" \
      > "$OUT/$arm-r$r.log" 2>&1 || echo "  failed (exit $?): see $OUT/$arm-r$r.log"
  done
done
echo "$(date -u +%H:%M:%S) done"
