// Storm over clear sky, and the light-clustering pin, by frame time: docs/checkpoints/p5-storm-quarter/timing.mjs
// with three changes: odd rounds also reverse the weather order, FIRST numbers the first round so that a run
// can be split into batches, and each launch runs under caffeinate.
// Each tree runs its own binary from its own checkout (the shaders are read from its assets/).
// Usage: node storm.mjs <save.hexworld> <out.json> <name>=<checkout> [<name>=<checkout> ...]
// Env: ROUNDS (5), FIRST (0), VIEWS (river,horizon), ARMS (clear,rain,storm,c85,c60), GPU_TIMING (on). With
// GPU_TIMING=off the markers are out of the frame and a row holds the uncapped frame time instead, on
// the real clock: `--clock fixed` also fixes the frame delta `diag` reports, at 16.67 ms.
import { execSync, spawn } from "node:child_process";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "./gpu-idle.mjs";

const [save, out] = process.argv.slice(2, 4).map((p) => resolve(p));
const trees = process.argv.slice(4).map((a) => {
  const [name, dir] = a.split("=");
  return { name, dir: resolve(dir) };
});
const ROUNDS = Number(process.env.ROUNDS ?? 5);
const FIRST = Number(process.env.FIRST ?? 0);
const ARMS = {
  clear: [],
  rain: ["--rain", "1", "--wetness", "1"],
  storm: ["--storm", "1", "--wetness", "1"],
  c85: ["--clouds", "0.85"],
  c60: ["--clouds", "0.6"],
};
const VIEWS = {
  river: { cmd: "camera", pos: [10, 12, 40], look_at: [0, 0, 0] },
  horizon: { cmd: "camera", pos: [-484.97, 25, 168.0], look_at: [-435.89, 5.92, 253.01] },
};
const TIMED = process.env.GPU_TIMING !== "off";
const pick = (all, env) => (process.env[env] ?? Object.keys(all).join(",")).split(",");
const arms = pick(ARMS, "ARMS");
const views = pick(VIEWS, "VIEWS");
const tmp = await mkdtemp(join(tmpdir(), "stormq-"));

// Another process that would disturb a sample: a build, another game or a CI job. Exact names, because
// `pgrep -f cargo` also matches every process with `.cargo/bin` in its PATH. This script's own
// children have exited by the time it looks.
const BUSY = ["cargo", "rustc", "hex-world", "Runner.Worker", "Blender", "trunk"];
const busy = () => BUSY.filter((n) => execSync(`pgrep -x ${n} || true`).toString().trim()).join(", ");
async function quiet(tag) {
  for (let i = 0; i < 180; i++) {
    const b = busy();
    if (!b) return;
    if (i % 6 === 0) console.log(`${tag}: waiting, busy: ${b}`);
    await new Promise((r) => setTimeout(r, 10_000));
  }
  throw new Error(`${tag}: host stayed busy for 30 min`);
}

async function sample(round, view, tree, arm) {
  const tag = `r${round}-${view}-${tree.name}-${arm}`;
  const script = join(tmp, `${tag}.json`);
  const dump = join(tmp, `${tag}-state.json`);
  await writeFile(script, JSON.stringify([VIEWS[view], { cmd: "wait", frames: 900 }, { cmd: "exit" }]));
  const args = ["--scenario", "play", "--tier", "high", "--tier_warm", "off", "--tilt", "off", "--seed", "1",
    "--fps", "off", "--present", "immediate", "--size", "2560x1440", "--diag", "--gpu_timing", TIMED ? "on" : "off",
    "--offscreen", "on", ...(TIMED ? ["--clock", "fixed"] : ["--frame_cap", "off"]), "--water_clock", "fixed", "--load", save, "--script", script,
    "--dump-state", dump, ...ARMS[arm]];
  await quiet(tag);
  const gpu_before = await gpuIdle(tag);
  const backup_before = backup();
  const g = await guarded(async () => {
    const code = await new Promise((accept, reject) => {
      const child = spawn("caffeinate", ["-d", "-u", join(tree.dir, "target/release/hex-world"), ...args], { cwd: tree.dir, stdio: "ignore" });
      const deadline = setTimeout(() => child.kill("SIGKILL"), 300_000);
      child.once("error", reject);
      child.once("close", (c) => { clearTimeout(deadline); accept(c); });
    });
    if (code !== 0) throw new Error(`${tag}: exit ${code}`);
    const state = JSON.parse(await readFile(dump, "utf8"));
    const { mean, p50, p95, samples } = state.diag ?? {};
    if (!TIMED) return { frame_ms: { mean, p50, p95, samples }, cover: state.play?.weather?.cover };
    const gpu = state.diag?.gpu;
    if (!gpu?.total) throw new Error(`${tag}: no GPU timing`);
    return { frames: gpu.frames, trusted: gpu.trusted, total: gpu.total, passes: gpu.passes,
      cover: state.play?.weather?.cover };
  }, tag);
  if (remoteUser()) throw new Error(`${tag}: a remote user connected during the sample`);
  const r = g.result;
  console.log(`${tag}: load ${g.load_before.toFixed(2)} -> ${g.load_after.toFixed(2)}, ` + (TIMED
    ? `total p50 ${r.total.p50}, opaque ${r.passes.opaque.p50}, transparent ${r.passes.transparent.p50}`
    : `frame mean ${r.frame_ms.mean}, p50 ${r.frame_ms.p50}`));
  return { round, view, tree: tree.name, arm, ...g.result, load_before: g.load_before, load_after: g.load_after,
    discarded: g.load_discarded, gpu_before, backup: [backup_before, backup()] };
}

const rows = [];
for (let round = FIRST; round < FIRST + ROUNDS; round++)
  for (const view of views)
    for (const arm of round % 2 ? [...arms].reverse() : arms)
      // The trees alternate which goes first, so neither always follows the other.
      for (const tree of round % 2 ? [...trees].reverse() : trees) {
        rows.push(await sample(round, view, tree, arm));
        await writeFile(out, `${JSON.stringify(rows, null, 1)}\n`);
      }
console.log(`DONE ${rows.length} samples`);
