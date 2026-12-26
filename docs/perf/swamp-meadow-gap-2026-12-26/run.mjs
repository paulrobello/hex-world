// Frame time of named arms on one binary, launches alternating (each round reverses the order), uncapped, High,
// noon, no GPU markers unless GPU_TIMING=on. An arm is a world, a camera, a size and the probe variables of
// probe.patch, and optional `steps`: command lists run one after the other in the same process, each measured. A sample whose 1-minute load is over 15 before or after is discarded and run again.
// Usage: node docs/perf/swamp-meadow-gap-2026-12-26/run.mjs <binary> <arms.json> <out.json>   (repo root)
// Env: ROUNDS (3), FIRST (0, the first round's number), GPU_TIMING (off), LOG (a folder for each launch's output)
import { execSync, spawn } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { guarded } from "../../../e2e/perf-load.mjs";

const [bin, armsFile, out] = process.argv.slice(2);
const ROUNDS = Number(process.env.ROUNDS ?? 3);
const FIRST = Number(process.env.FIRST ?? 0);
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
  const out = new Map();
  for (const c of worlds[kind]) {
    if (c.cmd === "select_tile") id = c.id;
    else if (c.cmd === "place") out.set(`${c.q},${c.r}`, id);
  }
  return [...out].filter(([, t]) => t.startsWith(kind)).map(([c]) => c);
};
/** `swamp`, `tundra`, or `meadow:swamp`: that world with its ground's tiles as Meadow. */
const script = (world) => {
  const [as, kind] = world.includes(":") ? world.split(":") : [null, world];
  return worlds[kind].map((c) => (as && c.cmd === "select_tile" && c.id.startsWith(kind) ? { ...c, id: as } : c));
};
const CAM = { pos: [142.56, 78, 92.0], look_at: [138.56, 0, 8.0] };
const BUSY = ["cargo", "rustc", "Runner.Worker", "Blender", "trunk", "toktx", "ktx"];
const busy = () => BUSY.filter((n) => execSync(`pgrep -x ${n} || true`).toString().trim()).join(", ");
await mkdir("target/shots", { recursive: true });
if (process.env.LOG) await mkdir(process.env.LOG, { recursive: true });
/** TRACE=<folder>: a 2 s Metal System Trace of each launch, TRACE_AT (25) seconds in, as its GPU interval table. */
const trace = (name, round) => {
  const pid = execSync("pgrep -n -x hex-world").toString().trim();
  const t = `${process.env.TRACE}/r${round}-${name}`;
  spawn("bash", ["-c", `rm -rf ${t}.trace; xcrun xctrace record --template 'Metal System Trace' --attach ${pid} --time-limit 2s --output ${t}.trace > ${t}.txt 2>&1`], { stdio: "ignore" });
};
if (process.env.TRACE) await mkdir(process.env.TRACE, { recursive: true });
const rows = [];
for (let round = FIRST; round < FIRST + ROUNDS; round++)
  for (const arm of round % 2 ? [...arms].reverse() : arms) {
    const { name, world, size = "3840x2160", cam = CAM, empty = false, env = {}, args = [], extra = [], shot = false, steps = [] } = arm;
    for (let i = 0; i < 60 && busy(); i++) await new Promise((r) => setTimeout(r, 5_000));
    if (busy()) throw new Error(`host busy: ${busy()}`);
    await writeFile("target/gap.json", JSON.stringify([...script(world), ...extra,
      { cmd: "set_time_of_day", hour: 12, auto: false }, { cmd: "camera", ...cam }, { cmd: "wait", frames: RING + 180 },
      { cmd: "dump_state", name: "gap-0" },
      ...steps.flatMap((s, i) => [...s, { cmd: "wait", frames: RING + 180 }, { cmd: "dump_state", name: `gap-${i + 1}` }]), ...(shot ? [{ cmd: "screenshot", name: `gap-${name}` }] : []), { cmd: "exit" }]));
    const vars = { ...process.env, HEXW_PROBE_RING: "1", ...env };
    if (empty) vars.HEXW_PROBE_HIDE = cells(world.split(":").at(-1)).join(";");
    const g = await guarded(async () => {
      let log = "";
      const code = await new Promise((accept, reject) => {
        const child = spawn("caffeinate", ["-d", "-u", resolve(bin), "--scenario", "play", "--tier", "high", "--tier_warm", "off",
          "--tilt", "off", "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "off", "--size", size,
          "--diag", "--gpu_timing", process.env.GPU_TIMING ?? "off", "--offscreen", "on", "--water_clock", "fixed",
          "--script", "target/gap.json", ...args], { stdio: ["ignore", "pipe", "pipe"], env: vars });
        child.stdout.on("data", (d) => (log += d));
        child.stderr.on("data", (d) => (log += d));
        if (process.env.TRACE) setTimeout(() => trace(name, round), Number(process.env.TRACE_AT ?? 25) * 1000);
        const deadline = setTimeout(() => child.kill("SIGKILL"), 240_000);
        child.once("error", reject);
        child.once("close", (c) => { clearTimeout(deadline); accept(c); });
      });
      if (process.env.LOG) await writeFile(`${process.env.LOG}/r${round}-${name}.log`, log);
      if (code !== 0) throw new Error(`${name}: exit ${code}\n${log.slice(-2000)}`);
      return Promise.all([[], ...steps].map(async (_, step) => {
        const { diag: d } = JSON.parse(await readFile(`target/shots/gap-${step}.json`, "utf8"));
        if (d.samples !== RING) throw new Error(`${name}: ${d.samples} samples`);
        return { round, arm: steps.length ? `${name}#${step}` : name, world, empty, size, p50: d.p50, mean: d.mean, p95: d.p95,
          meshes_in_cascade_frames: d.probe?.frames_with_mesh_in_cascade,
          shadow_sets: d.passes.filter((p) => p.phase === "shadow").map((p) => p.multidraw_sets),
          kit_draws: d.kit_draws?.total, gpu: d.gpu?.enabled ? d.gpu.passes : undefined,
          ring: d.probe?.ring?.map((v) => Math.round(v * 100) / 100) };
      }));
    }, `r${round}-${name}`);
    for (const r of g.result) {
      const row = { ...r, load_before: +g.load_before.toFixed(2), load_after: +g.load_after.toFixed(2) };
      rows.push(row);
      console.log(`r${round} ${row.arm}: p50 ${row.p50} mean ${row.mean} p95 ${row.p95} sets ${row.shadow_sets} kit ${row.kit_draws} load ${row.load_before} -> ${row.load_after}`);
    }
    await writeFile(out, `[\n${rows.map((r) => JSON.stringify(r)).join(",\n")}\n]\n`);
  }
for (const name of new Set(rows.map((r) => r.arm))) console.log(name, rows.filter((r) => r.arm === name).map((r) => r.p50).join(" "));
