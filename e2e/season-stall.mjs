// Season warm-up cost (PRD §15 P5 Seasons, owner question Q1): GPU Chromium on the play scenario at
// High with the start meadow plus a river, a beach and the sea, recording every animation frame from
// READY. With `season_warm` on, play compiles the water's other freeze variant once it is idle
// (`hex_play::tier::warm::season_warm`); the run reports that warm-up's frames (`state().season.warm`
// active), its longest frame and its time in frames over 25 ms, and the same figures for a fixed
// window of SETTLE_WINDOW frames after the tiles settle, so an arm with `season_warm=off` is the
// baseline over the same window. Each stage is logged with its time; a browser that disconnects
// ends the run with the stage it was in. It then changes
// to winter and back and reports each change's longest frame over the next 2 s and `switch_added`.
// Each run's browser profile is fresh, so its shader disk cache is cold; the shared macOS Metal
// shader cache is not touched (scripts/perf/season-stall-rounds.sh).
// usage: node e2e/season-stall.mjs <dist> <out.json>   SEASON_QUERY=<extra query keys>
import { writeFile } from "node:fs/promises";
import { loadavg } from "node:os";
import { HOST, waitForGpu } from "./perf-load.mjs";
import { serveDist } from "./lib/harness.mjs";
import { gpuArgs, launch } from "./lib/browser.mjs";

const dist = process.argv[2] ?? "dist";
const OUT = process.argv[3] ?? "target/season-stall.json";
const QUERY = process.env.SEASON_QUERY ? `&${process.env.SEASON_QUERY}` : "";
const SLOW_MS = 25;
// Frames recorded after the tiles settle, in both arms: the warm-up starts 60 idle frames in and
// runs about 35 (`hex_play::tier::warm`), well inside it.
const SETTLE_WINDOW = 300;
let stage = "start";
const t0 = Date.now();
const mark = (s) => {
  stage = s;
  console.log(`${((Date.now() - t0) / 1000).toFixed(1)}s ${s}`);
};

const RECORDER = () => {
  const rec = { t: [], warm: [], on: true };
  window.__seasonRec = rec;
  const step = () => {
    if (!rec.on) return;
    rec.t.push(performance.now());
    rec.warm.push(!!window.hexWorld?.state()?.season?.warm?.active);
    requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
};

const r1 = (v) => Math.round(v * 10) / 10;
function span(t, from, to) {
  const iv = [];
  for (let k = 1; k < t.length; k++) if (t[k] > from && t[k] <= to) iv.push(t[k] - t[k - 1]);
  return { frames: iv.length, longest_frame_ms: r1(Math.max(0, ...iv)), slow_ms: r1(iv.filter((x) => x > SLOW_MS).reduce((a, x) => a + x, 0)) };
}

const { server, base } = await serveDist(dist);
const gpu_before = await waitForGpu("the session");
const load_before = loadavg()[0];
const backup_before = HOST.backup();
const browser = await launch({ args: gpuArgs({ swiftshader: false }) });
const onGone = () => {
  console.log(`browser disconnected during: ${stage}`);
  process.exit(4);
};
browser.on("disconnected", onGone);
const result = { query: QUERY, load_before: +load_before.toFixed(2), gpu_before };
try {
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 }, deviceScaleFactor: 1 });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
  await page.goto(`${base}?scenario=play&tilt=off&fps=off&tier=high&tier_warm=off${QUERY}`);
  mark("goto done");
  await page.waitForFunction(() => window.hexWorld?.ready(), null, { timeout: 180_000, polling: "raf" });
  mark("ready");
  result.ready_ms = Math.round(await page.evaluate(() => performance.now()));
  await page.evaluate(RECORDER);
  await page.evaluate(() => {
    const h = window.hexWorld;
    h.selectTile("river_straight"); h.placeTile(-1, 0);
    h.selectTile("river_bend"); h.placeTile(-1, 1);
    h.selectTile("beach"); h.placeTile(1, 0);
    h.selectTile("ocean"); h.placeTile(2, 0);
  });
  await page.waitForFunction(() => {
    const s = window.hexWorld.state();
    return s.tiles >= 5 && s.queued === 0 && s.play?.rising.length === 0;
  }, null, { timeout: 120_000, polling: 250 });
  const settled = await page.evaluate(() => performance.now());
  mark("settled");
  await page.waitForFunction((n) => window.__seasonRec.t.length >= n, (await page.evaluate(() => window.__seasonRec.t.length)) + SETTLE_WINDOW,
    { timeout: 60_000, polling: 100 });
  mark("settle window recorded");
  result.warm_finished = await page.evaluate(() => {
    const w = window.hexWorld.state().season?.warm;
    return !!w && w.runs > 0 && !w.active;
  });
  const rec = await page.evaluate(() => { const r = window.__seasonRec; r.on = false; return r; });
  const { t, warm } = rec;
  const first = warm.indexOf(true);
  const last = warm.lastIndexOf(true);
  result.warm = await page.evaluate(() => window.hexWorld.state().season?.warm ?? null);
  result.warm_episode = first < 0 ? null : { ...span(t, t[first] - 1, t[last] + 2000), active_frames: last - first + 1 };
  result.after_settle = span(t, settled, t[t.length - 1]);
  // A change to winter and back: each one's longest frame over the next 2 s.
  result.switches = [];
  for (const season of ["winter", "summer"]) {
    mark(`switch ${season}`);
    await page.evaluate(RECORDER);
    const at = await page.evaluate((s) => { window.hexWorld.cmd({ cmd: "set_season", season: s }); return performance.now(); }, season);
    await page.waitForTimeout(2500);
    const r = await page.evaluate(() => { const x = window.__seasonRec; x.on = false; return x; });
    const w = await page.evaluate(() => window.hexWorld.state().season?.warm ?? null);
    result.switches.push({ season, ...span(r.t, at, at + 2000), switch_added: w?.switch_added ?? null });
  }
  result.errors = errors;
  mark("done");
} finally {
  browser.off("disconnected", onGone);
  await browser.close();
  server.close();
}
result.load_after = +loadavg()[0].toFixed(2);
result.backup_ran = backup_before ?? HOST.backup();
await writeFile(OUT, JSON.stringify(result, null, 2) + "\n");
console.log(JSON.stringify(result));
