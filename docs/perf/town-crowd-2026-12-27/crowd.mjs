// Frame time of a town and its crowd in the 2,066-tile world (High, noon, uncapped, no GPU markers): `roads` is the
// saved world, `town` has 36 of its roads as town streets with nobody out (`--kit_ablate folk`), `people` adds the
// 200. Every launch holds each camera for a full diag window, and the arms rotate which goes first.
// Usage: node docs/perf/town-crowd-2026-12-27/crowd.mjs <out.json>   (repo root, release build made)
// Env: ROUNDS (3), TIER (high), SIZE (2560x1440), SAVE (the saved world's path)
import { spawn } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "../retime-2026-12-26/gpu-idle.mjs";

const HERE = "docs/perf/town-crowd-2026-12-27";
const SAVE = process.env.SAVE ?? "docs/perf/post-arc001-2026-10-16/local-world.hexworld";
const out = process.argv[2];
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const RING = 600;
const AP = 13.856406;
// The long street of cells (-21, 14) to (-21, 24): its middle, and the way it runs.
const at = (q, r) => [2 * AP * (q + r / 2), 24 * r];
const [mx, mz] = at(-21, 19);
const VIEWS = {
  overview: { cmd: "camera", pos: [-341.4, 90, 608.7], look_at: [-341.4, 0, 488.7] },
  street: { cmd: "camera", pos: [mx - 14, 9, mz - 24], look_at: [mx + 14, 0, mz + 24] },
};
const ARMS = {
  roads: ["--load", SAVE],
  town: ["--load", `${HERE}/town.hexworld`, "--kit_ablate", "folk"],
  people: ["--load", `${HERE}/town.hexworld`],
};
const names = Object.keys(ARMS);
const rows = [];
for (let round = 0; round < ROUNDS; round++)
  for (let i = 0; i < names.length; i++) {
    const arm = names[(i + round) % names.length];
    const tag = `r${round}-${arm}`;
    const script = [{ cmd: "set_time_of_day", hour: 12, auto: false }, { cmd: "wait", frames: 600 }];
    for (const [v, cam] of Object.entries(VIEWS))
      script.push(cam, { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: `crowd-${v}` });
    script.push({ cmd: "exit" });
    await writeFile("target/crowd-timing.json", JSON.stringify(script));
    const args = ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", process.env.TIER ?? "high",
      "--tier_warm", "off", "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off",
      "--size", process.env.SIZE ?? "2560x1440", "--diag", "--gpu_timing", "off", "--offscreen", "on",
      "--water_clock", "fixed", "--script", "target/crowd-timing.json", ...ARMS[arm]];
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
        const s = JSON.parse(await readFile(`target/shots/crowd-${view}.json`, "utf8"));
        const { mean, p50, p95, samples, visible_tris, passes } = s.diag;
        const people = s.play.folk?.people ?? 0;
        if (samples !== RING) throw new Error(`${tag} ${view}: ${samples} samples`);
        if (people !== (arm === "people" ? 200 : 0)) throw new Error(`${tag} ${view}: ${people} people`);
        return { round, arm, view, mean, p50, p95, visible_tris, passes, tiles: s.tiles, people };
      }));
    }, tag);
    if (remoteUser()) throw new Error(`${tag}: a remote user connected during the sample`);
    rows.push(...g.result.map((r) => ({ ...r, backup: [backup_before, backup()], load_before: g.load_before, load_after: g.load_after })));
    await writeFile(out, JSON.stringify(rows, null, 1));
    console.log(tag, g.result.map((r) => `${r.view} p50 ${r.p50} p95 ${r.p95}`).join("  "));
  }
const median = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
for (const view of Object.keys(VIEWS))
  for (const [a, b] of [["roads", "town"], ["town", "people"], ["roads", "people"]])
    for (const k of ["p50", "p95"]) {
      const of = (arm) => rows.filter((r) => r.arm === arm && r.view === view);
      const d = of(b).map((r, i) => r[k] - of(a)[i][k]);
      console.log(`${view} ${b} less ${a} ${k}: ${median(d).toFixed(2)} (${d.map((x) => x.toFixed(2)).join(", ")})`);
    }
