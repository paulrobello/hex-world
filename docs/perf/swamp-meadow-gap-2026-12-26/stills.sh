#!/bin/bash
# Stills of the swamp and Meadow worlds from two builds, two runs each, on fixed clocks: stills.sh <before-bin> <after-bin> <out-dir>
# An explicit --offscreen on is the mode the change touches. Run from a checkout that has the kit (repo root).
set -e
mkdir -p "$3" target/shots
for size in 3840x2160 2560x1440; do for world in swamp meadow; do
  node -e '
    const [world, out] = process.argv.slice(1);
    const s = JSON.parse(require("fs").readFileSync("docs/checkpoints/swamp/swamp.json", "utf8"));
    const w = s.slice(0, s.findIndex((c) => c.cmd === "camera")).map((c) => world === "meadow" && c.cmd === "select_tile" && c.id.startsWith("swamp") ? { ...c, id: "meadow" } : c);
    require("fs").writeFileSync(out, JSON.stringify([...w, { cmd: "set_time_of_day", hour: 12, auto: false },
      { cmd: "camera", pos: [142.56, 78, 92.0], look_at: [138.56, 0, 8.0] }, { cmd: "wait", frames: 300 },
      { cmd: "screenshot", name: "gap-still" }, { cmd: "exit" }]));' "$world" target/gap-still.json
  for arm in before after; do bin=$1; [ $arm = after ] && bin=$2
    for run in 1 2; do
      rm -f target/shots/gap-still.png
      caffeinate -d -u "$bin" --scenario play --tier high --tier_warm off --tilt off --seed 1 --fps off --frame_cap off \
        --size $size --offscreen on --clock fixed --water_clock fixed --script target/gap-still.json > /dev/null 2>&1
      mv target/shots/gap-still.png "$3/$world-${size#*x}-$arm-$run.png"
    done
  done
done; done
