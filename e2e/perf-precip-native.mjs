// Precipitation GPU cost (P5, owner PQ11 O1: heavy rain may add up to 0.75 ms p95 at High), native
// release on the saved 2066-tile world, every run under the host-load guard. Each tier runs clear,
// rain 1.0 and snow 1.0 with the same camera, seed and fixed clocks, interleaved over ROUNDS, and
// reports the GPU-timing total and the `transparent` segment (where the blended particles draw) as
// the arm's delta over clear. On Metal the per-segment split is untrusted (`diag().gpu.trusted`
// false), so the total's delta is the reading; the segment is reported beside it.
// The camera stands 12 m up by the forest and river at the origin, so the particle box (60 m wide
// at High) around it fills the view. PRECIP_TIERS (default high,low), PRECIP_ROUNDS (default 3) and
// PRECIP_ARMS (default rain,snow; also snow_lying, fog 0.6 and storm 1.0 with lightning, owner PQ-E).
// Usage: node e2e/perf-precip-native.mjs <binary> <save.hexworld> <output-directory>
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { guarded, scrubPaths } from "./perf-load.mjs";

const [bin, save, output] = process.argv.slice(2).map((p) => resolve(p));
await mkdir(output, { recursive: true });
const TIERS = (process.env.PRECIP_TIERS ?? "high,low").split(",");
const ROUNDS = Number(process.env.PRECIP_ROUNDS ?? 3);
const ALL_ARMS = {
  clear: [],
  rain: ["--rain", "1", "--wetness", "1"],
  snow: ["--snow", "1"],
  // Snow already lying in full (`snow_lying=1`): every reader of the lying snow runs from the first
  // frame (the plain snow arm's 15 s lays about 8%), the worst case for the shelter mask.
  snow_lying: ["--snow", "1", "--snow_lying", "1"],
  fog: ["--fog", "0.6"],
  storm: ["--storm", "1", "--wetness", "1"],
};
// PRECIP_ARMS (default clear,rain,snow) picks the arms; clear always runs, as the baseline.
const ARMS = Object.fromEntries(["clear", ...(process.env.PRECIP_ARMS ?? "rain,snow").split(",")]
  .filter((a, i, all) => all.indexOf(a) === i)
  .map((a) => {
    if (!(a in ALL_ARMS)) throw new Error(`unknown arm ${a}`);
    return [a, ALL_ARMS[a]];
  }));

// PRECIP_CAMERA=sea: the play camera's pitch and distance over the sea (the sea rain rings,
// owner PQ-F), from docs/checkpoints/p5-precip/make_shots.py PLAY_SEA.
const CAMERAS = {
  river: { cmd: "camera", pos: [10, 12, 40], look_at: [0, 0, 0] },
  sea: { cmd: "camera", pos: [29.13, 95.13, -48.0], look_at: [138.56, 0.0, -48.0] },
};
// PRECIP_CAMERA=shelter with PRECIP_BUILD=docs/checkpoints/precip-shelter/shelter-perf-world.json builds the
// shelter world (the bridges, the viaducts and the station, owner PQ4) instead of loading the save, and looks
// from 14 m up beside the level-1 viaduct (cell (2, -3), world (13.9, -72)), so its three arches' boxes are in the particle box.
CAMERAS.shelter = { cmd: "camera", pos: [30.0, 14.0, -50.0], look_at: [13.9, 1.0, -72.0] };
const CAMERA = CAMERAS[process.env.PRECIP_CAMERA ?? "river"];
const BUILD = process.env.PRECIP_BUILD ? JSON.parse(await readFile(resolve(process.env.PRECIP_BUILD), "utf8")) : [];
if (!CAMERA) throw new Error(`unknown camera ${process.env.PRECIP_CAMERA}`);

async function run(tier, arm, round) {
  const tag = `${tier}-${arm}-${round}`;
  const script = join(output, `${tag}-script.json`);
  const dump = join(output, `${tag}-state.json`);
  await writeFile(script, JSON.stringify([
    ...BUILD,
    CAMERA,
    { cmd: "wait", frames: 900 }, { cmd: "exit" },
  ]));
  const args = ["--scenario", "play", "--tier", tier, "--tier_warm", "off", "--tilt", "off", "--seed", "1",
    "--fps", "off", "--present", "immediate", "--size", "2560x1440", "--diag", "--gpu_timing", "on",
    "--offscreen", "on", "--clock", "fixed", "--water_clock", "fixed", ...(BUILD.length ? [] : ["--load", save]), "--script", script,
    "--dump-state", dump, ...ARMS[arm]];
  const g = await guarded(async () => {
    const log = [];
    const code = await new Promise((accept, reject) => {
      const child = spawn(bin, args);
      child.stdout.on("data", (b) => log.push(b.toString()));
      child.stderr.on("data", (b) => log.push(b.toString()));
      const deadline = setTimeout(() => child.kill("SIGKILL"), 300_000);
      child.once("error", reject);
      child.once("close", (c) => { clearTimeout(deadline); accept(c); });
    });
    await writeFile(join(output, `${tag}.log`), log.join(""));
    if (code !== 0) throw new Error(`${tag}: native exited ${code}`);
    const state = JSON.parse(await readFile(dump, "utf8"));
    const gpu = state.diag?.gpu;
    if (!gpu?.total) throw new Error(`${tag}: no GPU timing (${JSON.stringify(gpu)?.slice(0, 300)})`);
    if (state.tier?.tier !== tier) throw new Error(`${tag}: tier ${state.tier?.tier}`);
    const w = state.play?.weather ?? {};
    return { tier, arm, round, tiles: state.play?.tiles?.length, weather: w, frames: gpu.frames ?? null,
      total: gpu.total, transparent: gpu.passes?.transparent ?? null, trusted: gpu.trusted ?? null, note: gpu.note ?? null };
  }, tag);
  console.log(`${tag}: load ${g.load_before.toFixed(2)} -> ${g.load_after.toFixed(2)}, total p50 ${g.result.total.p50} p95 ${g.result.total.p95}, transparent p50 ${g.result.transparent?.p50} p95 ${g.result.transparent?.p95}`);
  return { ...g.result, load_before: g.load_before, load_after: g.load_after, load_discarded: g.load_discarded };
}

const runs = [];
for (const tier of TIERS)
  for (let round = 0; round < ROUNDS; round++)
    for (const arm of Object.keys(ARMS)) runs.push(await run(tier, arm, round));

const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length;
const r2 = (x) => Math.round(x * 100) / 100;
const summary = {};
for (const tier of TIERS) {
  const of = (arm, key, stat) => mean(runs.filter((r) => r.tier === tier && r.arm === arm).map((r) => r[key]?.[stat] ?? NaN));
  summary[tier] = {};
  for (const arm of Object.keys(ARMS)) {
    summary[tier][arm] = { total_p50: r2(of(arm, "total", "p50")), total_p95: r2(of(arm, "total", "p95")),
      transparent_p50: r2(of(arm, "transparent", "p50")), transparent_p95: r2(of(arm, "transparent", "p95")) };
    if (arm !== "clear")
      summary[tier][arm].delta_vs_clear = {
        total_p50: r2(of(arm, "total", "p50") - of("clear", "total", "p50")),
        total_p95: r2(of(arm, "total", "p95") - of("clear", "total", "p95")),
        transparent_p95: r2(of(arm, "transparent", "p95") - of("clear", "transparent", "p95")),
      };
  }
}
const trusted = [...new Set(runs.map((r) => r.trusted))];
const out = { budget_ms_p95_high: 0.75, rounds: ROUNDS, camera: CAMERA, gpu_trusted: trusted, gpu_note: runs[0]?.note ?? null, summary, runs };
await writeFile(join(output, "precip-perf.json"), scrubPaths(JSON.stringify(out, null, 2) + "\n"));
console.log(JSON.stringify(summary, null, 2));
