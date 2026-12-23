// Storm budget variants (owner PFQ4): GPU-timing `transparent` p95 per variant and arm, interleaved
// over rounds, one sample per (round, variant, arm) under the host-load guard. Variants differ by
// HEXW_SKY_TUNE (early,fine,bend,div; crates/hex-render/src/sky.rs SkyTune) on one binary, except
// `main`, which runs the BASE binary. Same flags, camera, seed and fixed clocks as
// e2e/perf-precip-native.mjs. Before every sample it also waits for any other tree's hex-app,
// hex-world, perf-precip, cargo or make process to end and for ~/scratch/plergs-hold to be absent.
// Usage: node variants.mjs <variant-bin> <base-bin> <save.hexworld> <out-dir>
// Env: VARIANTS (name:early,fine,bend,div:arm+arm ...; `main` is the base), ROUNDS (3).
import { spawn, execSync } from "node:child_process";
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { guarded } from "../../../e2e/perf-load.mjs";

const [vbin, bbin, save, output] = process.argv.slice(2).map((p) => resolve(p));
await mkdir(output, { recursive: true });
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const ARMS = {
  clear: [],
  rain: ["--rain", "1", "--wetness", "1"],
  storm: ["--storm", "1", "--wetness", "1"],
  c85: ["--clouds", "0.85"],
  c60: ["--clouds", "0.6"],
};
const spec = (process.env.VARIANTS ?? "").split(/\s+/).filter(Boolean).map((v) => {
  const [name, tune, arms] = v.split(":");
  return { name, tune, arms: arms.split("+") };
});
const CAMERA = { cmd: "camera", pos: [10, 12, 40], look_at: [0, 0, 0] };
const own = [vbin, bbin].map((b) => b.split("/target/")[0]);

// Another tree's perf-relevant processes (ours are children of this script and not yet running).
const busy = () => {
  if (existsSync(join(homedir(), "scratch/plergs-hold"))) return "plergs-hold";
  const out = execSync("pgrep -fl 'hex-app|hex-world|perf-precip|cargo|rustc|make ' || true").toString();
  const other = out.split("\n").filter((l) => l && !/npm exec|pgrep|node .*variants\.mjs/.test(l));
  return other.length ? other[0].slice(0, 100) : "";
};
const waitClear = async (tag) => {
  for (let i = 0; i < 360; i++) {
    const b = busy();
    if (!b) return;
    if (i % 6 === 0) console.log(`${tag}: waiting, busy: ${b}`);
    await new Promise((r) => setTimeout(r, 10_000));
  }
  throw new Error(`${tag}: host stayed busy`);
};

async function sample(v, arm, round) {
  const tag = `${v.name}-${arm}-r${round}`;
  const script = join(output, `${tag}-script.json`);
  const dump = join(output, `${tag}-state.json`);
  await writeFile(script, JSON.stringify([CAMERA, { cmd: "wait", frames: 900 }, { cmd: "exit" }]));
  const args = ["--scenario", "play", "--tier", "high", "--tier_warm", "off", "--tilt", "off", "--seed", "1",
    "--fps", "off", "--present", "immediate", "--size", "2560x1440", "--diag", "--gpu_timing", "on",
    "--offscreen", "on", "--clock", "fixed", "--water_clock", "fixed", "--load", save, "--script", script,
    "--dump-state", dump, ...ARMS[arm]];
  const bin = v.name === "main" ? bbin : vbin;
  const env = { ...process.env };
  if (v.name !== "main") env.HEXW_SKY_TUNE = v.tune;
  const cwd = bin.split("/target/")[0];
  await waitClear(tag);
  const g = await guarded(async () => {
    const code = await new Promise((accept, reject) => {
      const child = spawn(bin, args, { env, cwd, stdio: "ignore" });
      const deadline = setTimeout(() => child.kill("SIGKILL"), 300_000);
      child.once("error", reject);
      child.once("close", (c) => { clearTimeout(deadline); accept(c); });
    });
    if (code !== 0) throw new Error(`${tag}: exit ${code}`);
    const state = JSON.parse(await readFile(dump, "utf8"));
    const gpu = state.diag?.gpu;
    if (!gpu?.total) throw new Error(`${tag}: no GPU timing`);
    return { total: gpu.total, transparent: gpu.passes?.transparent, passes: gpu.passes, frames: gpu.frames,
      weather: state.play?.weather };
  }, tag);
  const row = { variant: v.name, tune: v.tune, arm, round, ...g.result, load_before: g.load_before,
    load_after: g.load_after, discarded: g.load_discarded, busy_after: busy() };
  console.log(`${tag}: load ${g.load_before.toFixed(2)} -> ${g.load_after.toFixed(2)}, total p95 ${row.total.p95}, transparent p95 ${row.transparent?.p95}`);
  return row;
}

const results = [];
const file = join(output, process.env.OUT ?? "variants.json");
for (let round = 0; round < ROUNDS; round++)
  for (const v of spec)
    for (const arm of v.arms) {
      results.push(await sample(v, arm, round));
      await writeFile(file, JSON.stringify(results, null, 1) + "\n");
    }
console.log(`DONE ${results.length} samples`);
