// docs/checkpoints/volcano-eruption/timing.mjs with the running eruption sampled in four windows, not one. Its
// `live` arm starts at 4 s and counts 600 frames, so on faster frames it stops earlier (7.6 s in, once 9.6 s) and
// hardly sees the lava. Here `live4` to `live16` start at 4, 8, 12 and 16 s; a row's `t` is where its window ended.
// Usage: node docs/perf/retime-2026-12-26/volcano-live.mjs <out.json>   (repo root, release build made)
// Env: ROUNDS (3), TIER (high), SIZE (2560x1440), VIEWS (tile,close; also play), HOUR (12)
import { execSync, spawn } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "./gpu-idle.mjs";

const out = process.argv[2];
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const HOUR = Number(process.env.HOUR ?? 12);
const DIR = "docs/checkpoints/volcano-eruption";
const RING = 600;
const VOLCANO = { q: 0, r: 3 };
const VIEWS = {
  tile: { cmd: "camera", pos: [55.569, 74, 210.0], look_at: [41.569, 34, 72.0] },
  close: { cmd: "camera", pos: [63.569, 44, 110.0], look_at: [41.569, 17, 72.0] },
  play: { cmd: "camera", pos: [41.569, 150, 242.0], look_at: [41.569, 18, 72.0] },
};
// Seconds into the eruption. `rest` is listed twice: the gap between the two is the run's own noise.
const ARMS = { rest: 99, live4: null, live8: null, live12: null, live16: null, rest2: 99 };
const views = (process.env.VIEWS ?? "tile,close").split(",");

const shots = JSON.parse(await readFile(`${DIR}/volcano-eruption.json`, "utf8"));
const world = shots.slice(0, shots.findIndex((c) => c.cmd === "set_time_of_day"));

const BUSY = ["cargo", "rustc", "Runner.Worker", "Blender", "trunk", "toktx", "ktx"];
const busy = () => BUSY.filter((n) => execSync(`pgrep -x ${n} || true`).toString().trim()).join(", ");
async function quiet(tag) {
  for (let i = 0; i < 90; i++) {
    const b = busy();
    if (!b) return;
    if (i % 6 === 0) console.log(`${tag}: waiting, busy: ${b}`);
    await new Promise((r) => setTimeout(r, 10_000));
  }
  throw new Error(`${tag}: host stayed busy for 15 min`);
}

const rows = [];
for (let round = 0; round < ROUNDS; round++) {
  const names = Object.keys(ARMS);
  const order = names.map((_, i) => names[(i + round) % names.length]);
  const script = [...world, { cmd: "set_time_of_day", hour: HOUR, auto: false }];
  for (const view of views) {
    script.push(VIEWS[view], { cmd: "wait", frames: 240 });
    for (const arm of order) {
      const at = ARMS[arm];
      if (at === null) script.push({ cmd: "erupt", ...VOLCANO, at: Number(arm.slice(4)), hold: false }, { cmd: "wait", frames: RING });
      else script.push({ cmd: "erupt", ...VOLCANO, at, hold: true }, { cmd: "wait", frames: RING + 60 });
      script.push({ cmd: "dump_state", name: `vt-${view}-${arm}` });
    }
  }
  script.push({ cmd: "exit" });
  await writeFile("target/volcano-timing.json", JSON.stringify(script));
  const args = ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", process.env.TIER ?? "high",
    "--tier_warm", "off", "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off",
    "--size", process.env.SIZE ?? "2560x1440", "--diag", "--gpu_timing", "off", "--offscreen", "on",
    "--water_clock", "fixed", "--script", "target/volcano-timing.json"];
  await quiet(`r${round}`);
  await gpuIdle(`r${round}`);
  const backup_before = backup();
  const g = await guarded(async () => {
    const code = await new Promise((accept, reject) => {
      const child = spawn("caffeinate", args, { stdio: "ignore" });
      const deadline = setTimeout(() => child.kill("SIGKILL"), 900_000);
      child.once("error", reject);
      child.once("close", (c) => { clearTimeout(deadline); accept(c); });
    });
    if (code !== 0) throw new Error(`r${round}: exit ${code}`);
    const got = [];
    for (const view of views)
      for (const arm of order) {
        const s = JSON.parse(await readFile(`target/shots/vt-${view}-${arm}.json`, "utf8"));
        const { mean, p50, p95, samples, adapter } = s.diag;
        const { phase, t, held } = s.play.volcanoes[0];
        if (samples !== RING) throw new Error(`${view} ${arm}: ${samples} samples`);
        if (s.play.volcanoes.length !== 1) throw new Error(`${view} ${arm}: not one volcano`);
        got.push({ round, view, arm, mean, p50, p95, phase, t, held, adapter });
      }
    return got;
  }, `r${round}`);
  if (remoteUser()) throw new Error(`r${round}: a remote user connected during the sample`);
  rows.push(...g.result.map((r) => ({ ...r, backup: [backup_before, backup()], load_before: g.load_before, load_after: g.load_after })));
  await writeFile(out, `${JSON.stringify(rows, null, 1)}\n`);
  console.log(`r${round}: load ${g.load_before.toFixed(2)} -> ${g.load_after.toFixed(2)}`);
}

const med = (v) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)];
console.log("view  arm    p50 over rest (median, range)   p95 over rest (median, range)");
for (const view of views)
  for (const arm of Object.keys(ARMS).filter((a) => a !== "rest")) {
    const cell = (k) => {
      const d = rows.filter((r) => r.view === view && r.arm === arm).map((r) =>
        r[k] - rows.find((b) => b.round === r.round && b.view === view && b.arm === "rest")[k]);
      return `${med(d).toFixed(2)} (${Math.min(...d).toFixed(2)} to ${Math.max(...d).toFixed(2)})`;
    };
    console.log(`${view.padEnd(5)} ${arm.padEnd(6)} ${cell("p50").padEnd(31)} ${cell("p95")}`);
  }
for (const view of views) console.log(`${view} at rest: p50 ${med(rows.filter((r) => r.view === view && r.arm === "rest").map((r) => r.p50))} ms`);
