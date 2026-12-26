// Frame time of the desert against the same world with its desert tiles as Meadow (High tier, noon).
// Marker-free: uncapped frames on the real clock, so a row is the whole frame's cost. Each launch holds
// every camera for a full diag window (600 frames); the two worlds alternate which goes first.
// docs/checkpoints/desert/timing.mjs with a GPU-idle check before each launch.
// Usage: node docs/perf/retime-2026-12-26/desert.mjs <out.json>   (repo root, release build made)
// Env: ROUNDS (3), TIER (high), SIZE (2560x1440)
import { execSync, spawn } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "./gpu-idle.mjs";

const out = process.argv[2];
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const RING = 600;
const VIEWS = {
  group: { cmd: "camera", pos: [120.85, 78, 86.0], look_at: [116.85, 0, 10.0] },
  props: { cmd: "camera", pos: [147, 22, 34], look_at: [139.5, 0, -1] },
  low: { cmd: "camera", pos: [132.71, 2.4, 20], look_at: [118.71, 0.3, -4] },
};
const shots = JSON.parse(await readFile("docs/checkpoints/desert/desert.json", "utf8"));
const desert = shots.slice(0, shots.findIndex((c) => c.cmd === "camera"));
const WORLDS = {
  meadow: desert.map((c) => (c.cmd === "select_tile" && c.id === "desert" ? { ...c, id: "meadow" } : c)),
  desert,
};

const BUSY = ["cargo", "rustc", "Runner.Worker", "Blender", "trunk", "toktx", "ktx"];
const busy = () => BUSY.filter((n) => execSync(`pgrep -x ${n} || true`).toString().trim()).join(", ");
const rows = [];
for (let round = 0; round < ROUNDS; round++)
  for (const world of round % 2 ? ["desert", "meadow"] : ["meadow", "desert"]) {
    const tag = `r${round}-${world}`;
    const script = [...WORLDS[world], { cmd: "set_time_of_day", hour: 12, auto: false }];
    for (const [v, cam] of Object.entries(VIEWS)) script.push(cam, { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: `dt-${v}` });
    script.push({ cmd: "exit" });
    await writeFile("target/desert-timing.json", JSON.stringify(script));
    const args = ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", process.env.TIER ?? "high",
      "--tier_warm", "off", "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off",
      "--size", process.env.SIZE ?? "2560x1440", "--diag", "--gpu_timing", "off", "--offscreen", "on",
      "--water_clock", "fixed", "--script", "target/desert-timing.json"];
    if (busy()) throw new Error(`${tag}: host busy: ${busy()}`);
    await gpuIdle(tag);
    const backup_before = backup();
    const g = await guarded(async () => {
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", args, { stdio: "ignore" });
        const deadline = setTimeout(() => child.kill("SIGKILL"), 240_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (code !== 0) throw new Error(`${tag}: exit ${code}`);
      return Promise.all(Object.keys(VIEWS).map(async (view) => {
        const { diag, tiles } = JSON.parse(await readFile(`target/shots/dt-${view}.json`, "utf8"));
        const { mean, p50, p95, samples, visible_tris, materials } = diag;
        if (samples !== RING) throw new Error(`${tag} ${view}: ${samples} samples`);
        return { round, world, view, mean, p50, p95, visible_tris, materials, tiles };
      }));
    }, tag);
    if (remoteUser()) throw new Error(`${tag}: a remote user connected during the sample`);
    rows.push(...g.result.map((r) => ({ ...r, backup: [backup_before, backup()], load_before: g.load_before, load_after: g.load_after })));
    await writeFile(out, `${JSON.stringify(rows, null, 1)}\n`);
    console.log(`${tag}: load ${g.load_before.toFixed(2)} -> ${g.load_after.toFixed(2)}`);
  }
const med = (v) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)];
for (const view of Object.keys(VIEWS)) {
  const get = (w, k) => rows.filter((r) => r.world === w && r.view === view).map((r) => r[k]);
  console.log(view, ["p50", "p95"].map((k) => `${k}: meadow ${med(get("meadow", k))} [${get("meadow", k)}], desert ${med(get("desert", k))} [${get("desert", k)}]`).join(" | "));
}
