// The browser's frame time of the swamp world and the same world as Meadow (High, noon, 4K, uncapped GPU Chromium),
// with the page's own limit of three frames in flight and with the limit off. A fresh browser per sample, order
// reversed each round, host-load guard.
// Usage: node docs/perf/swamp-meadow-gap-2026-12-26/web.mjs <dist> <out.json>   Env: ROUNDS (3), SIZE (3840x2160)
import { readFile, writeFile } from "node:fs/promises";
import { guarded } from "../../../e2e/perf-load.mjs";
import { UNCAPPED_ARGS, gpuArgs, launch } from "../../../e2e/lib/browser.mjs";
import { serveDist } from "../../../e2e/lib/harness.mjs";

const [dist, out] = process.argv.slice(2);
const [width, height] = (process.env.SIZE ?? "3840x2160").split("x").map(Number);
const all = JSON.parse(await readFile("docs/checkpoints/swamp/swamp.json", "utf8"));
const swamp = all.slice(0, all.findIndex((c) => c.cmd === "camera")).filter((c) => c.cmd !== "wait");
const meadow = swamp.map((c) => (c.cmd === "select_tile" && c.id.startsWith("swamp") ? { ...c, id: "meadow" } : c));
const ARMS = [["swamp", swamp, "3"], ["swamp-as-meadow", meadow, "3"], ["swamp", swamp, "off"], ["swamp-as-meadow", meadow, "off"]];
const { server, base } = await serveDist(dist);
const rows = [];
for (let round = 0; round < Number(process.env.ROUNDS ?? 3); round++)
  for (const [world, script, limit] of round % 2 ? [...ARMS].reverse() : ARMS) {
    const g = await guarded(async () => {
      const browser = await launch({ args: gpuArgs({ swiftshader: false, extra: UNCAPPED_ARGS }) });
      try {
        const page = await browser.newPage({ viewport: { width, height } });
        await page.goto(`${base}?scenario=play&tier=high&tier_warm=off&fps=off&seed=1&tilt=off&frame_latency=${limit}`);
        await page.waitForFunction(() => window.hexWorld?.ready() === true, null, { timeout: 120_000 });
        const cmd = (c) => page.evaluate((j) => window.hexWorld.cmd(j), JSON.stringify(c));
        for (const c of script) await cmd(c);
        await cmd({ cmd: "set_time_of_day", hour: 12, auto: false });
        await cmd({ cmd: "camera", pos: [142.56, 78, 92.0], look_at: [138.56, 0, 8.0] });
        await page.waitForFunction(() => Object.values(window.hexWorld.state().packs ?? {}).every((p) => p === "ready"), null, { timeout: 120_000 });
        await page.waitForTimeout(8_000);
        const from = await page.evaluate(() => window.hexWorld.diag().frames);
        await page.waitForFunction((n) => window.hexWorld.diag().frames > n + 660, from, { timeout: 60_000 });
        const { d, canvas, tiles } = await page.evaluate(() => {
          const c = document.querySelector("#hex-world");
          return { d: window.hexWorld.diag(), canvas: [c.width, c.height], tiles: window.hexWorld.state().tiles };
        });
        return { round, world, frame_latency: limit, canvas, tiles, p50: d.p50, mean: d.mean, p95: d.p95, kit_draws: d.kit_draws?.total };
      } finally { await browser.close(); }
    }, `r${round}-${world}-${limit}`);
    rows.push({ ...g.result, load_before: +g.load_before.toFixed(2), load_after: +g.load_after.toFixed(2) });
    console.log(JSON.stringify(rows.at(-1)));
    await writeFile(out, `[\n${rows.map((r) => JSON.stringify(r)).join(",\n")}\n]\n`);
  }
server.close();
