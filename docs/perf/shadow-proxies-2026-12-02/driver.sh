#!/usr/bin/env bash
# The 2026-12-03 MiniMac run, stage by stage: S holds main/ and branch/ (git archive trees with
# docs/perf/shadow-proxies-2026-12-02/ from the branch), tgt/ (the shared cargo target) and results/.
# usage: driver.sh <S> <stage>...   stages: build census thumbs web native sweep (2026-12-03 Phase 2),
#   census2 native2 (2026-12-03 O4: the branch's default against its own --shadow_proxy off)
set -uo pipefail
S=$1
shift
P=$S/branch/docs/perf/shadow-proxies-2026-12-02
R=$S/results
mkdir -p "$R"
export CARGO_TARGET_DIR=$S/tgt
ulimit -n 10240
log() { echo "[$(date -u +%FT%TZ) load $(sysctl -n vm.loadavg | awk '{print $2}')] $*" | tee -a "$R/driver.log"; }
for stage in "$@"; do
  log "stage $stage start"
  case $stage in
    build)
      for t in main branch; do
        # The trees share one target dir and cargo hashes path crates relative to the workspace, so
        # a tree whose (archive) mtimes are older than the other tree's build would count as fresh.
        find "$S/$t/crates" "$S/$t/assets/shaders" -type f -exec touch {} +
        (cd "$S/$t" && cargo build --release -p hex-app --bin hex-world && mkdir -p target/release &&
          cp "$CARGO_TARGET_DIR/release/hex-world" target/release/) >"$R/build-$t.log" 2>&1 || log "native build $t FAILED"
      done
      (cd "$S/branch/web/ui" && npm ci --no-audit --no-fund && cd "$S/branch" && make build-web) >"$R/build-web.log" 2>&1 || log "web build FAILED"
      (cd "$S/branch/e2e" && npm ci --no-audit --no-fund && npx playwright install chromium) >"$R/e2e-setup.log" 2>&1 || log "e2e setup FAILED"
      ;;
    census)
      for arm in "off --shadow_proxy off" "on" "off2 --shadow_proxy off" "t250 --shadow_proxy 250" "t150 --shadow_proxy 150"; do
        # shellcheck disable=SC2086
        bash "$P/census.sh" "$S/branch" "$R/census" $arm | tee -a "$R/driver.log"
      done
      bash "$P/census.sh" "$S/main" "$R/census" main | tee -a "$R/driver.log"
      python3 "$P/shotdiff.py" "$R/census" off off2 on t250 t150 main >"$R/census/shotdiff.json"
      ;;
    thumbs)
      bash "$P/thumbs.sh" "$S/main" main "$R/thumbs" | tee -a "$R/driver.log"
      bash "$P/thumbs.sh" "$S/branch" branch "$R/thumbs" | tee -a "$R/driver.log"
      (cd "$R/thumbs" && diff -rq main/thumbs branch/thumbs >diff.txt; echo "diff exit $?" >>diff.txt)
      log "thumbs: $(tail -1 "$R/thumbs/diff.txt"), $(grep -c differ "$R/thumbs/diff.txt") files differ"
      ;;
    web)
      (cd "$S/branch" && WORLDS=world2066 ROUNDS=5 WARMUP=1 caffeinate -d -u node e2e/perf-close-camera.mjs \
        "off=dist?shadow_proxy=off" "on=dist" "$R/web-off-on.json") >"$R/web-off-on.log" 2>&1 || log "web FAILED"
      ;;
    native)
      (cd "$S/branch" && WORLDS=world2066 ROUNDS=5 CCD_OFFSCREEN=1 caffeinate -d -u node e2e/perf-close-camera-native.mjs \
        "$S/main" "$S/branch" "$R/native-main-branch.json") >"$R/native.log" 2>&1 || log "native FAILED"
      ;;
    sweep)
      (cd "$S/branch" && WORLDS=world2066 ROUNDS=3 caffeinate -d -u node e2e/perf-close-camera.mjs \
        "off=dist?shadow_proxy=off" "t250=dist?shadow_proxy=250" "t150=dist?shadow_proxy=150" "$R/web-sweep.json") >"$R/web-sweep.log" 2>&1 || log "sweep FAILED"
      ;;
    census2)
      for arm in "off --shadow_proxy off" "on" "off2 --shadow_proxy off"; do
        # shellcheck disable=SC2086
        bash "$P/census.sh" "$S/branch" "$R/census" $arm | tee -a "$R/driver.log"
      done
      bash "$P/census.sh" "$S/main" "$R/census" main | tee -a "$R/driver.log"
      python3 "$P/shotdiff.py" "$R/census" off2 off on main >"$R/census/shotdiff.json"
      ;;
    native2)
      (cd "$S/branch" && WORLDS=world2066 ROUNDS=5 CCD_OFFSCREEN=1 CCD_ARGS_BEFORE="--shadow_proxy off" caffeinate -d -u \
        node e2e/perf-close-camera-native.mjs "$S/branch" "$S/branch" "$R/native-off-on.json") >"$R/native.log" 2>&1 || log "native FAILED"
      ;;
    *) log "unknown stage $stage" ;;
  esac
  log "stage $stage end"
done
