// Frame time of the swamp with its props against the same world with its swamp tiles as Meadow (High tier, noon).
// Marker-free: uncapped frames on the real clock, so a row is the whole frame's cost. Each launch holds
// every camera for a full diag window (600 frames); the two worlds alternate which goes first.
// Usage: node docs/checkpoints/swamp/timing.mjs <out.json>   (repo root, release build made)
// Env: ROUNDS (3), TIER (high), SIZE (2560x1440)
import { execSync, spawn } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";

const out = process.argv[2];
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const RING = 600;
const VIEWS = {
  group: { cmd: "camera", pos: [142.56, 78, 92.0], look_at: [138.56, 0, 8.0] },
  play: { cmd: "camera", pos: [144.56, 24, 32], look_at: [138.56, 0, 1] },
  pool: { cmd: "camera", pos: [141.56, 7.5, 14], look_at: [138.56, -0.2, 1] },
  low: { cmd: "camera", pos: [139.56, 1.7, 11.5], look_at: [137.56, -0.3, -3] },
};
const shots = JSON.parse(await readFile("docs/checkpoints/swamp/swamp.json", "utf8"));
const swamp = shots.slice(0, shots.findIndex((c) => c.cmd === "camera"));
const WORLDS = {
  meadow: swamp.map((c) => (c.cmd === "select_tile" && c.id.startsWith("swamp") ? { ...c, id: "meadow" } : c)),
  swamp,
};

const BUSY = ["cargo", "rustc", "Runner.Worker", "Blender", "trunk", "toktx", "ktx"];
const busy = () => BUSY.filter((n) => execSync(`pgrep -x ${n} || true`).toString().trim()).join(", ");
const rows = [];
for (let round = 0; round < ROUNDS; round++)
  for (const world of round % 2 ? ["swamp", "meadow"] : ["meadow", "swamp"]) {
    const tag = `r${round}-${world}`;
    const script = [...WORLDS[world], { cmd: "set_time_of_day", hour: 12, auto: false }];
    for (const [v, cam] of Object.entries(VIEWS)) script.push(cam, { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: `tt-${v}` });
    script.push({ cmd: "exit" });
    await writeFile("target/swamp-timing.json", JSON.stringify(script));
    const args = ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", process.env.TIER ?? "high",
      "--tier_warm", "off", "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off",
      "--size", process.env.SIZE ?? "2560x1440", "--diag", "--gpu_timing", "off", "--offscreen", "on",
      "--water_clock", "fixed", "--script", "target/swamp-timing.json"];
    if (busy()) throw new Error(`${tag}: host busy: ${busy()}`);
    const g = await guarded(async () => {
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", args, { stdio: "ignore" });
        const deadline = setTimeout(() => child.kill("SIGKILL"), 240_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (code !== 0) throw new Error(`${tag}: exit ${code}`);
      return Promise.all(Object.keys(VIEWS).map(async (view) => {
        const { diag, tiles } = JSON.parse(await readFile(`target/shots/tt-${view}.json`, "utf8"));
        const { mean, p50, p95, samples, visible_tris, materials } = diag;
        if (samples !== RING) throw new Error(`${tag} ${view}: ${samples} samples`);
        return { round, world, view, mean, p50, p95, visible_tris, materials, tiles };
      }));
    }, tag);
    rows.push(...g.result.map((r) => ({ ...r, load_before: g.load_before, load_after: g.load_after })));
    await writeFile(out, `${JSON.stringify(rows, null, 1)}\n`);
    console.log(`${tag}: load ${g.load_before.toFixed(2)} -> ${g.load_after.toFixed(2)}`);
  }
const med = (v) => [...v].sort((a, b) => a - b)[Math.floor(v.length / 2)];
for (const view of Object.keys(VIEWS)) {
  const get = (w, k) => rows.filter((r) => r.world === w && r.view === view).map((r) => r[k]);
  console.log(view, ["p50", "p95"].map((k) => `${k}: meadow ${med(get("meadow", k))} [${get("meadow", k)}], swamp ${med(get("swamp", k))} [${get("swamp", k)}]`).join(" | "));
}
