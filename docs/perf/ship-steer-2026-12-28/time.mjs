// Frame time with the ship (P8 phase 2): the sea with her at anchor before and after she was added, and walk mode
// ashore against steering her, by day and at night with her lamps, smoke and wash (High, 1440p, uncapped, no GPU
// markers), arms rotating, on docs/checkpoints/ship-steer/bay.hexworld.
// Usage: OLD_TREE=<checkout before the change> node docs/perf/ship-steer-2026-12-28/time.mjs <out.json>
// (repo root; a release build made in both trees). Each arm runs in its own tree, since the game loads its
// shaders and kit from the working directory's assets/. Env: ROUNDS (3)
import { spawn } from "node:child_process";
import { join, resolve } from "node:path";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "../retime-2026-12-26/gpu-idle.mjs";

const out = process.argv[2];
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const RING = 600;
const NEW = process.cwd();
const OLD = resolve(process.env.OLD_TREE);
const WORLD = resolve("docs/checkpoints/ship-steer/bay.hexworld");
const SCRIPT = resolve("target/ship-timing.json");
const sea = [{ cmd: "camera", pos: [54, 14, 42], look_at: [28, -1, 16] }];
const walk = [{ cmd: "walk", on: true, pointer_lock: null }, { cmd: "wait", frames: 5 }];
const beach = [...walk, { cmd: "walk_to", x: 18.2, z: 10.6, heading: 120, pitch: -4 }];
const steam = [...beach, { cmd: "wait", frames: 40 }, { cmd: "ride", on: null }, { cmd: "wait", frames: 20 },
  { cmd: "helm", ahead: 1, turn: -0.5 }];
const ARMS = {
  "sea-old": { tree: OLD, setup: sea },
  "sea-new": { tree: NEW, setup: sea },
  ashore: { tree: NEW, setup: beach },
  steaming: { tree: NEW, setup: steam, riding: "boat" },
  "ashore-night": { tree: NEW, setup: beach, hour: 22 },
  "steaming-night": { tree: NEW, setup: steam, riding: "boat", hour: 22 },
};
const names = Object.keys(ARMS);
const rows = [];
await mkdir("target", { recursive: true });
for (let round = 0; round < ROUNDS; round++)
  for (let i = 0; i < names.length; i++) {
    const arm = names[(i + round) % names.length];
    const { tree, setup, riding, hour = 12 } = ARMS[arm];
    const tag = `r${round}-${arm}`;
    const script = [{ cmd: "load", path: WORLD }, { cmd: "wait", frames: 900 },
      { cmd: "set_time_of_day", hour, auto: false }, { cmd: "wait", frames: 300 }, ...setup,
      { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: "ship-time" }, { cmd: "exit" }];
    await writeFile(SCRIPT, JSON.stringify(script));
    const args = ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", "high", "--tier_warm", "off", "--tilt", "off",
      "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off", "--size", "2560x1440", "--diag",
      "--gpu_timing", "off", "--offscreen", "on", "--script", SCRIPT];
    await gpuIdle(tag);
    const before = backup();
    const g = await guarded(async () => {
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", args, { stdio: "ignore", cwd: tree });
        const deadline = setTimeout(() => child.kill("SIGKILL"), 240_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (code !== 0) throw new Error(`${tag}: exit ${code}`);
      const s = JSON.parse(await readFile(join(tree, "target/shots/ship-time.json"), "utf8"));
      const { mean, p50, p95, samples } = s.diag;
      if (samples !== RING) throw new Error(`${tag}: ${samples} samples`);
      const w = s.walk ?? s.play.walk;
      if (riding && w?.riding !== riding) throw new Error(`${tag}: riding ${w?.riding}`);
      return { round, arm, mean, p50, p95, boat: w?.boat ?? null, boats: s.play.boats.list.length };
    }, tag);
    if (remoteUser()) throw new Error(`${tag}: a remote user connected during the sample`);
    rows.push({ ...g.result, backup: [before, backup()], load_before: g.load_before, load_after: g.load_after });
    await writeFile(out, JSON.stringify(rows, null, 1));
    console.log(tag, JSON.stringify(rows.at(-1)));
  }
const median = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
for (const [a, b] of [["sea-old", "sea-new"], ["ashore", "steaming"], ["ashore-night", "steaming-night"]])
  for (const k of ["p50", "p95"]) {
    const of = (arm) => rows.filter((r) => r.arm === arm).sort((x, y) => x.round - y.round);
    const d = of(b).map((r, i) => r[k] - of(a)[i][k]);
    console.log(`${b} less ${a} ${k}: ${median(d).toFixed(2)} (${d.map((x) => x.toFixed(2)).join(", ")})`);
  }
