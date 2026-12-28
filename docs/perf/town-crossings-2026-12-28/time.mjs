// Frame time of the town crossings and the street bends (High, noon, uncapped, no GPU markers), arms rotating.
// `streets`/`crossings`: the 2,066-tile world with 36 town streets and its 200 people, and the same with every other
// street made a crossing. `road`/`bends`: the small town of docs/checkpoints/town-bends-play with its two bends as
// country road bends, and as town bends with their people; every other road is a town street in both.
// Usage: node docs/perf/town-crossings-2026-12-28/time.mjs <out.json>   (repo root, release build made). Env: ROUNDS (3)
import { spawn } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "../retime-2026-12-26/gpu-idle.mjs";

const out = process.argv[2];
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const RING = 600;
const AP = 13.856406;
const at = (q, r) => [2 * AP * (q + r / 2), 24 * r];
const cells = JSON.parse(await readFile("docs/perf/town-crowd-2026-12-27/world.json", "utf8")).filter((c) => c.cmd === "replace");
const swap = [{ cmd: "select_tile", id: "town_crossing" }, ...cells.filter((_, i) => i % 2 === 0)];
const small = JSON.parse(await readFile("docs/checkpoints/town-bends-play/town-bends.json", "utf8"));
const placed = small.slice(0, small.findIndex((c) => c.cmd === "wait" && c.frames === 900));
const plain = placed.map((c) => (c.id?.startsWith("town_bend") ? { ...c, id: c.id.replace("town", "road") } : c));
const [mx, mz] = at(-21, 19);
const shot = small.find((c, i) => c.cmd === "camera" && small[i + 2]?.name === "bends-play");
const close = small.find((c, i) => c.cmd === "camera" && small[i + 2]?.name === "wide-close");
const BIG = {
  overview: { cmd: "camera", pos: [-341.4, 90, 608.7], look_at: [-341.4, 0, 488.7] },
  street: { cmd: "camera", pos: [mx - 14, 9, mz - 24], look_at: [mx + 14, 0, mz + 24] },
};
const SMALL = { "bends-high": shot, "wide-close": close };
const LOAD = ["--load", "docs/perf/town-crowd-2026-12-27/town.hexworld"];
const ARMS = {
  streets: { args: LOAD, views: BIG, setup: [], people: 200 },
  crossings: { args: LOAD, views: BIG, setup: swap, people: 200 },
  road: { args: [], views: SMALL, setup: plain },
  bends: { args: [], views: SMALL, setup: placed },
};
const names = Object.keys(ARMS);
const rows = [];
for (let round = 0; round < ROUNDS; round++)
  for (let i = 0; i < names.length; i++) {
    const arm = names[(i + round) % names.length];
    const { args: own, views, setup, people: want } = ARMS[arm];
    const tag = `r${round}-${arm}`;
    const script = [{ cmd: "wait", frames: 60 }, ...setup, { cmd: "set_time_of_day", hour: 12, auto: false }, { cmd: "wait", frames: 1500 }];
    for (const [v, cam] of Object.entries(views))
      script.push(cam, { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: `cross-${v}` });
    script.push({ cmd: "exit" });
    await writeFile("target/cross-timing.json", JSON.stringify(script));
    const args = ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", "high", "--tier_warm", "off",
      "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off", "--size", "2560x1440",
      "--diag", "--gpu_timing", "off", "--offscreen", "on", "--water_clock", "fixed", "--script", "target/cross-timing.json", ...own];
    await gpuIdle(tag);
    const before = backup();
    const g = await guarded(async () => {
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", args, { stdio: "ignore" });
        const deadline = setTimeout(() => child.kill("SIGKILL"), 240_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (code !== 0) throw new Error(`${tag}: exit ${code}`);
      return Promise.all(Object.keys(views).map(async (view) => {
        const s = JSON.parse(await readFile(`target/shots/cross-${view}.json`, "utf8"));
        const { mean, p50, p95, samples, visible_tris } = s.diag;
        const people = s.play.folk?.people ?? 0;
        const zebras = s.play.zebras.length;
        if (samples !== RING) throw new Error(`${tag} ${view}: ${samples} samples`);
        if (want && people !== want) throw new Error(`${tag} ${view}: ${people} people`);
        if (zebras !== (arm === "crossings" ? 18 : 0)) throw new Error(`${tag} ${view}: ${zebras} crossings`);
        return { round, arm, view, mean, p50, p95, visible_tris, tiles: s.tiles, people, cars: s.play.cars };
      }));
    }, tag);
    if (remoteUser()) throw new Error(`${tag}: a remote user connected during the sample`);
    rows.push(...g.result.map((r) => ({ ...r, backup: [before, backup()], load_before: g.load_before, load_after: g.load_after })));
    await writeFile(out, JSON.stringify(rows, null, 1));
    console.log(tag, g.result.map((r) => `${r.view} p50 ${r.p50} p95 ${r.p95} people ${r.people} cars ${r.cars}`).join("  "));
  }
const median = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
for (const [a, b, views] of [["streets", "crossings", BIG], ["road", "bends", SMALL]])
  for (const view of Object.keys(views))
    for (const k of ["p50", "p95"]) {
      const of = (arm) => rows.filter((r) => r.arm === arm && r.view === view).sort((x, y) => x.round - y.round);
      const d = of(b).map((r, i) => r[k] - of(a)[i][k]);
      console.log(`${view} ${b} less ${a} ${k}: ${median(d).toFixed(2)} (${d.map((x) => x.toFixed(2)).join(", ")})`);
    }
