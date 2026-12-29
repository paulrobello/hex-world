// Frame time with the birds before and after their close-range rework (High, noon, 1440p, uncapped, no GPU
// markers), arms alternating. Each arm runs in its own checkout, whose assets/ holds its birds.
// Usage: OLD=<checkout before> NEW=<checkout after> WORLD=<.hexworld> node docs/perf/birds-close-2026-12-29/time.mjs <out.json>
// (release builds made). Env: ROUNDS (4), CAM (JSON camera command)
import { spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "../retime-2026-12-26/gpu-idle.mjs";

const out = process.argv[2];
const ROUNDS = Number(process.env.ROUNDS ?? 4);
const RING = 600;
const ARMS = { old: process.env.OLD, new: process.env.NEW };
const names = Object.keys(ARMS);
const rows = [];
const birdCounts = ({ birds, bird_slots, fish, roosting }) => ({ birds, bird_slots, fish, roosting });
for (let round = 0; round < ROUNDS; round++)
  for (let i = 0; i < names.length; i++) {
    const arm = names[(i + round) % names.length];
    const cwd = ARMS[arm];
    const tag = `r${round}-${arm}`;
    await mkdir(`${cwd}/target/shots`, { recursive: true });
    const script = [{ cmd: "load", path: process.env.WORLD }, { cmd: "wait", frames: 900 },
      { cmd: "set_time_of_day", hour: 12, auto: false }, { cmd: "wait", frames: 300 },
      ...(process.env.CAM ? [JSON.parse(process.env.CAM)] : []),
      { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: "birds-time" }, { cmd: "exit" }];
    await writeFile(`${cwd}/target/birds-timing.json`, JSON.stringify(script));
    const args = ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", "high", "--tier_warm", "off",
      "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off", "--size", "2560x1440",
      "--diag", "--gpu_timing", "off", "--offscreen", "on", "--script", "target/birds-timing.json"];
    await gpuIdle(tag);
    const before = backup();
    const g = await guarded(async () => {
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", args, { cwd, stdio: "ignore" });
        const deadline = setTimeout(() => child.kill("SIGKILL"), 240_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (code !== 0) throw new Error(`${tag}: exit ${code}`);
      const s = JSON.parse(await readFile(`${cwd}/target/shots/birds-time.json`, "utf8"));
      const { mean, p50, p95, samples } = s.diag;
      if (samples !== RING) throw new Error(`${tag}: ${samples} samples`);
      return { round, arm, mean, p50, p95, boids: birdCounts(s.play.boids ?? s.boids) };
    }, tag);
    if (remoteUser()) throw new Error(`${tag}: a remote user connected during the sample`);
    rows.push({ ...g.result, backup: [before, backup()], load_before: g.load_before, load_after: g.load_after });
    await writeFile(out, JSON.stringify(rows, null, 1));
    console.log(tag, JSON.stringify(rows.at(-1)).slice(0, 700));
  }
const median = (a) => { const s = [...a].sort((x, y) => x - y), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
for (const k of ["mean", "p50", "p95"]) {
  const of = (arm) => rows.filter((r) => r.arm === arm).sort((x, y) => x.round - y.round);
  const d = of("new").map((r, i) => r[k] - of("old")[i][k]);
  console.log(`new less old ${k}: ${median(d).toFixed(2)} (${d.map((x) => x.toFixed(2)).join(", ")}); new ${median(of("new").map((r) => r[k])).toFixed(2)}`);
}
