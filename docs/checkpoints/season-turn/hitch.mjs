// The frame hitch of a season change in the 2,066-tile world with the town (High, noon, capped at 60 Hz as in play):
// the worst frame in the second after each change, eased and at once, beside the worst frame with no change.
// Usage: node docs/checkpoints/season-turn/hitch.mjs <out.json>   (repo root, release build made)
import { spawn } from "node:child_process";
import { readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { gpuIdle } from "../../perf/retime-2026-12-26/gpu-idle.mjs";

const rows = [];
for (const [arm, extra] of [["none", null], ["turn", { turn: true }], ["cut", { turn: false }]]) {
  const script = [{ cmd: "set_time_of_day", hour: 12, auto: false }, { cmd: "camera", pos: [-341.4, 90, 608.7], look_at: [-341.4, 0, 488.7] },
    { cmd: "wait", frames: 1500 }];
  for (const season of ["autumn", "winter", "spring", "summer"]) {
    script.push(extra ? { cmd: "set_season", season, ...extra } : { cmd: "wait", frames: 1 });
    script.push({ cmd: "wait", frames: 150 }, { cmd: "dump_state", name: `hitch-${season}` }, { cmd: "wait", frames: 750 });
  }
  script.push({ cmd: "exit" });
  await writeFile("target/hitch.json", JSON.stringify(script));
  await gpuIdle(arm);
  const g = await guarded(async () => {
    const code = await new Promise((accept) => {
      const c = spawn("caffeinate", ["-d", "-u", "target/release/hex-world", "--scenario", "play", "--tier", "high", "--tier_warm", "off", "--tilt", "off",
        "--seed", "1", "--fps", "off", "--present", "immediate", "--frame_cap", "60", "--size", "2560x1440", "--diag", "--gpu_timing", "off", "--offscreen", "on",
        "--script", "target/hitch.json", "--load", "docs/perf/town-crowd-2026-12-27/town.hexworld"], { stdio: "ignore" });
      const t = setTimeout(() => c.kill("SIGKILL"), 240_000);
      c.once("close", (x) => { clearTimeout(t); accept(x); });
    });
    if (code !== 0) throw new Error(`${arm}: exit ${code}`);
    return Promise.all(["autumn", "winter", "spring", "summer"].map(async (season) => {
      const s = JSON.parse(await readFile(`target/shots/hitch-${season}.json`, "utf8"));
      return { arm, season, tiles: s.tiles, diag: s.diag, added: s.season.warm.switch_added, now: s.season.name };
    }));
  }, arm);
  for (const r of g.result) {
    const { mean, p50, p95, p99, max, samples } = r.diag;
    console.log(arm, r.season, "in force", r.now, "added", r.added, { mean, p50, p95, p99, max, samples });
    rows.push({ ...r, diag: { mean, p50, p95, p99, max, samples }, load_before: g.load_before, load_after: g.load_after });
  }
}
await writeFile(process.argv[2], JSON.stringify(rows, null, 1));
