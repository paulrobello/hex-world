// Two builds' frame time on the 24-tile swamp group from the high play camera, launches alternating, uncapped, High,
// noon: docs/checkpoints/tundra/ab.mjs over docs/checkpoints/swamp/timing.mjs's world. Each arm runs in its own
// checkout, because a build reads assets/ from disk. A sample whose 1-minute load is over 15 before or after reruns.
// Usage: node docs/checkpoints/swamp-rim/ab.mjs <before-checkout> <after-checkout> <out.json>   Env: ROUNDS (4), SIZE (3840x2160),
// CAMERA ('[[x,y,z],[x,y,z]]', position and target; the high play camera)
import { execSync, spawn } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { guarded } from "../../../e2e/perf-load.mjs";

const [before, after, out] = process.argv.slice(2).map((p) => resolve(p));
const BIN = "target/release/hex-world";
const ROUNDS = Number(process.env.ROUNDS ?? 4);
const SIZE = process.env.SIZE ?? "3840x2160";
const [pos, look_at] = JSON.parse(process.env.CAMERA ?? "[[142.56,78,92],[138.56,0,8]]");
const RING = 600;
const shots = JSON.parse(await readFile("docs/checkpoints/swamp/swamp.json", "utf8"));
const script = resolve("target/ab.json");
await writeFile(script, JSON.stringify([...shots.slice(0, shots.findIndex((c) => c.cmd === "camera")),
  { cmd: "set_time_of_day", hour: 12, auto: false },
  { cmd: "camera", pos, look_at },
  { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: "ab" }, { cmd: "exit" }]));
const BUSY = ["cargo", "rustc", "Runner.Worker", "Blender", "trunk", "toktx", "ktx"];
const busy = () => BUSY.filter((n) => execSync(`pgrep -x ${n} || true`).toString().trim()).join(", ");
const rows = [];
for (let round = 0; round < ROUNDS; round++)
  for (const [arm, dir] of round % 2 ? [["after", after], ["before", before]] : [["before", before], ["after", after]]) {
    for (let i = 0; i < 60 && busy(); i++) await new Promise((r) => setTimeout(r, 10_000));
    if (busy()) throw new Error(`host busy: ${busy()}`);
    const r = await guarded(async () => {
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", ["-d", "-u", BIN, "--scenario", "play", "--tier", "high", "--tier_warm", "off",
          "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off", "--size", SIZE,
          "--diag", "--gpu_timing", "off", "--offscreen", "on", "--water_clock", "fixed", "--script", script], { cwd: dir, stdio: "ignore" });
        const deadline = setTimeout(() => child.kill("SIGKILL"), 120_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (code !== 0) throw new Error(`${arm}: exit ${code}`);
      const { diag } = JSON.parse(await readFile(`${dir}/target/shots/ab.json`, "utf8"));
      if (diag.samples !== RING) throw new Error(`${arm}: ${diag.samples} samples`);
      return { round, arm, size: SIZE, mean: diag.mean, p50: diag.p50, p95: diag.p95 };
    }, `r${round}-${arm}`);
    rows.push({ ...r.result, load_before: r.load_before, load_after: r.load_after });
    await writeFile(out, `${JSON.stringify(rows, null, 1)}\n`);
  }
for (const arm of ["before", "after"]) console.log(SIZE, arm, rows.filter((r) => r.arm === arm).map((r) => r.p50).join(" "));
