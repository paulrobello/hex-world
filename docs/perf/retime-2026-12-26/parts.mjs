// Frame time of a ground's parts: named arms on one probe build (probe.patch), launches alternating (odd rounds
// reverse the order), uncapped, High, noon, no GPU markers, the high play camera. An arm is a world and the
// probe's switches, which act on the cells of the ground in question.
// Usage: node docs/perf/retime-2026-12-26/parts.mjs <arms.json> <out.json>   (repo root, probe build made)
// Env: ROUNDS (3), FIRST (0), SIZE (3840x2160)
import { execSync, spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { backup, gpuIdle, remoteUser } from "./gpu-idle.mjs";

const [armsFile, out] = process.argv.slice(2);
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const FIRST = Number(process.env.FIRST ?? 0);
const SIZE = process.env.SIZE ?? "3840x2160";
const RING = 600;
const arms = JSON.parse(await readFile(armsFile, "utf8"));
const build = async (kind) => {
  const s = JSON.parse(await readFile(`docs/checkpoints/${kind}/${kind}.json`, "utf8"));
  return s.slice(0, s.findIndex((c) => c.cmd === "camera"));
};
const worlds = { swamp: await build("swamp"), tundra: await build("tundra") };
/** The cells the script fills with the ground in question. */
const cells = (kind) => {
  let id;
  const at = new Map();
  for (const c of worlds[kind]) {
    if (c.cmd === "select_tile") id = c.id;
    else if (c.cmd === "place") at.set(`${c.q},${c.r}`, id);
  }
  return [...at].filter(([, t]) => t.startsWith(kind)).map(([c]) => c);
};
/** `swamp`, `tundra`, or `meadow:swamp`: that world with its ground's tiles as Meadow. */
const script = (world) => {
  const [as, kind] = world.includes(":") ? world.split(":") : [null, world];
  return worlds[kind].map((c) => (as && c.cmd === "select_tile" && c.id.startsWith(kind) ? { ...c, id: as } : c));
};
const BUSY = ["cargo", "rustc", "Runner.Worker", "Blender", "trunk", "toktx", "ktx"];
const busy = () => BUSY.filter((n) => execSync(`pgrep -x ${n} || true`).toString().trim()).join(", ");
await mkdir("target/shots", { recursive: true });
const rows = [];
for (let round = FIRST; round < FIRST + ROUNDS; round++)
  for (const { name, world, env = {} } of round % 2 ? [...arms].reverse() : arms) {
    for (let i = 0; i < 60 && busy(); i++) await new Promise((r) => setTimeout(r, 5_000));
    if (busy()) throw new Error(`host busy: ${busy()}`);
    const gpu_before = await gpuIdle(name);
    const backup_before = backup();
    await writeFile("target/parts.json", JSON.stringify([...script(world), { cmd: "set_time_of_day", hour: 12, auto: false },
      { cmd: "camera", pos: [142.56, 78, 92.0], look_at: [138.56, 0, 8.0] }, { cmd: "wait", frames: RING + 180 },
      { cmd: "dump_state", name: "parts" }, { cmd: "exit" }]));
    const vars = { ...process.env, HEXW_PROBE_CELLS: cells(world.split(":").at(-1)).join(";"), ...env };
    const g = await guarded(async () => {
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", "high",
          "--tier_warm", "off", "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off",
          "--size", SIZE, "--diag", "--gpu_timing", "off", "--offscreen", "on", "--water_clock", "fixed",
          "--script", "target/parts.json"], { stdio: "ignore", env: vars });
        const deadline = setTimeout(() => child.kill("SIGKILL"), 240_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (code !== 0) throw new Error(`${name}: exit ${code}`);
      const { diag: d } = JSON.parse(await readFile("target/shots/parts.json", "utf8"));
      if (d.samples !== RING) throw new Error(`${name}: ${d.samples} samples`);
      return { round, arm: name, world, env, size: SIZE, p50: d.p50, mean: d.mean, p95: d.p95, kit_draws: d.kit_draws?.total,
        pieces: Object.keys(d.kit_draws?.by_piece ?? {}).length };
    }, `r${round}-${name}`);
    if (remoteUser()) throw new Error(`${name}: a remote user connected during the sample`);
    const row = { ...g.result, gpu_before, backup: [backup_before, backup()], load_before: +g.load_before.toFixed(2), load_after: +g.load_after.toFixed(2) };
    rows.push(row);
    console.log(`r${round} ${name}: p50 ${row.p50} mean ${row.mean} p95 ${row.p95} kit ${row.kit_draws} pieces ${row.pieces} load ${row.load_before} -> ${row.load_after}`);
    await writeFile(out, `[\n${rows.map((r) => JSON.stringify(r)).join(",\n")}\n]\n`);
  }
for (const { name } of arms) console.log(name, rows.filter((r) => r.arm === name).map((r) => r.p50).join(" "));
