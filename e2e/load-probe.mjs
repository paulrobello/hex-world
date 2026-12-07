// World-load responsiveness probe (card: the page froze for ~30 s while a world loaded). Builds a
// water world of PROBE_RADIUS (cached as a save under e2e/test-results/load-probe/), then in a fresh
// GPU Chromium page loads those bytes with hexWorld.load() and records, from the call until the world
// is fully drawn: every rAF interval, every `longtask`, and state() samples (tiles, rises, waiting
// packs, grass groups, engine frames). Reports worst frame, frames over 100 ms, time to fully loaded
// and the longest main-thread block, plus the delay before a pointer-move handler runs while it
// loads (a real mouse move every 40 ms: the HUD is DOM on the same main thread, so this is its hover
// and click latency). Local only, inside the host-load guard.
// usage: node e2e/load-probe.mjs <dist> <out.json>
//   PROBE_RADIUS (default 9), PROBE_MODE=fresh|replace (default fresh: load right after ready;
//   replace: build the world in the page first, then load the same bytes over it),
//   PROBE_TRACE=<file> (Chrome trace of the load), PROBE_PROFILE=<file> (V8 CPU profile of the load, summarised by e2e/profile-summary.mjs), PROBE_PACED=0 (uncapped), PROBE_KEYS (k=v&k=v).
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { guarded } from "./perf-load.mjs";
import { waterWorldScript } from "./water-world.mjs";
import { buildWorld } from "./build-world.mjs";
import { serveDist } from "./lib/harness.mjs";
import { DEVELOPER_FEATURES_ARG, UNCAPPED_ARGS, gpuArgs, launch, requireHardwareAdapter } from "./lib/browser.mjs";

const dist = process.argv[2] ?? "dist";
const OUT = process.argv[3] ?? "e2e/test-results/load-probe.json";
const RADIUS = Number(process.env.PROBE_RADIUS ?? 9);
const MODE = process.env.PROBE_MODE ?? "fresh";
const PACED = process.env.PROBE_PACED !== "0";
const TRACE = process.env.PROBE_TRACE ?? null;
// PROBE_SAVE=<file.hexworld>: load this save instead of the generated water world.
const SAVE = process.env.PROBE_SAVE ?? null;
// PROBE_MAX_FRAME_MS: exit non-zero when the worst frame of the load is over it (the local gate).
const MAX_FRAME = process.env.PROBE_MAX_FRAME_MS ? Number(process.env.PROBE_MAX_FRAME_MS) : null;
const PROFILE = process.env.PROBE_PROFILE ?? null;
const DIR = "e2e/test-results/load-probe";
const KEYS = { scenario: "play", tier: "high", fps: "off", seed: "1", tilt: "off", grass: "1",
  ...Object.fromEntries(new URLSearchParams(process.env.PROBE_KEYS ?? "")) };
const ARGS = gpuArgs({ swiftshader: false, extra: [...(PACED ? [] : UNCAPPED_ARGS), DEVELOPER_FEATURES_ARG] });
const world = waterWorldScript(RADIUS);
const CAMERA = { cmd: "camera", pos: [10, 12, 40], look_at: [0, 0, 0] };
const { server, base } = await serveDist(dist);
const round2 = (x) => Math.round(x * 100) / 100;

// Installed before any page script: a rAF sampler that, while `on`, records each frame's timestamp and
// a state() row, and a longtask observer.
const INIT = () => {
  const P = (window.__load = { on: false, raf: [], long: [], samples: [], cb: [], submit: [], input: [] });
  // Input round trip: the browser's timestamp of a pointer event against the time its handler ran.
  window.addEventListener("pointermove", (e) => { if (P.on) P.input.push(performance.now() - e.timeStamp); }, true);
  // Every real rAF callback (engine and probe) with its start and duration, and every GPU submit.
  const rawRaf = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (cb) => rawRaf((ts) => {
    const a = performance.now();
    try { cb(ts); } finally { if (P.on) P.cb.push([a, performance.now() - a]); }
  });
  if (window.GPUQueue) {
    const sub = GPUQueue.prototype.submit;
    GPUQueue.prototype.submit = function (b) { const a = performance.now(); const r = sub.call(this, b); if (P.on) P.submit.push([a, performance.now() - a]); return r; };
  }
  new PerformanceObserver((l) => { for (const e of l.getEntries()) P.long.push([e.startTime, e.duration]); })
    .observe({ type: "longtask", buffered: true });
  const tick = (now) => {
    if (P.on) {
      P.raf.push(now);
      const s = window.hexWorld?.state?.();
      if (s) P.samples.push([now, s.frames, s.play?.tiles?.length ?? 0, s.play?.rising?.length ?? 0,
        s.pack_waiting?.length ?? 0, s.grass?.groups ?? 0, s.queued ?? 0]);
    }
    requestAnimationFrame(tick);
  };
  requestAnimationFrame(tick);
};
const settle = (page, n = 120) => page.evaluate((n) => new Promise((r) => {
  let i = 0;
  const f = () => (++i > n ? r() : requestAnimationFrame(f));
  requestAnimationFrame(f);
}), n);

async function saveBytes() {
  if (SAVE) return new Uint8Array(await readFile(SAVE));
  const path = `${DIR}/r${RADIUS}.hexworld`;
  if (existsSync(path)) return new Uint8Array(await readFile(path));
  await mkdir(DIR, { recursive: true });
  const browser = await launch({ args: ARGS });
  try {
    const page = await browser.newPage({ viewport: { width: 2560, height: 1440 } });
    await page.goto(base + "?" + new URLSearchParams(KEYS));
    await page.waitForFunction(() => window.hexWorld?.ready(), null, { timeout: 180_000 });
    await buildWorld(page, [...world.script, CAMERA], world.tiles.length);
    await settle(page);
    const arr = await page.evaluate(() => Array.from(window.hexWorld.saveNow(null)));
    const bytes = new Uint8Array(arr);
    await writeFile(path, bytes);
    return bytes;
  } finally { await browser.close(); }
}

async function measure(bytes) {
  const browser = await launch({ args: ARGS });
  try {
    const page = await browser.newPage({ viewport: { width: 2560, height: 1440 } });
    await page.addInitScript(INIT);
    await page.goto(base + "?" + new URLSearchParams(KEYS));
    await page.waitForFunction(() => window.hexWorld?.ready(), null, { timeout: 180_000 });
    await requireHardwareAdapter(page);
    if (MODE === "replace") {
      await buildWorld(page, [...world.script, CAMERA], world.tiles.length);
      await settle(page);
      await page.evaluate(() => window.hexWorld.cmd({ cmd: "new_world" }));
    }
    await settle(page);
    let cdp;
    if (PROFILE) {
      cdp = await page.context().newCDPSession(page);
      await cdp.send("Profiler.enable");
      await cdp.send("Profiler.setSamplingInterval", { interval: 200 });
      await cdp.send("Profiler.start");
    } else if (TRACE) {
      cdp = await page.context().newCDPSession(page);
      await cdp.send("Tracing.start", { traceConfig: { includedCategories: ["devtools.timeline", "v8.execute", "toplevel", "blink"], recordMode: "recordContinuously" }, transferMode: "ReturnAsStream" });
    }
    let loading = true;
    // A pointer move every 40 ms while the world loads: the HUD is DOM on the same main thread, so
    // the delay before its handler runs is what a click or hover would feel.
    const mover = (async () => {
      for (let i = 0; loading; i++) {
        await page.mouse.move(200 + (i % 40) * 5, 200 + (i % 7) * 5).catch(() => {});
        await new Promise((ok) => setTimeout(ok, 40));
      }
    })();
    const res = await page.evaluate(async (arr) => {
      const P = window.__load;
      P.raf = []; P.long = []; P.samples = []; P.cb = []; P.submit = []; P.input = []; P.on = true;
      const t0 = performance.now();
      const r = window.hexWorld.load(new Uint8Array(arr));
      const tCall = performance.now() - t0;
      let stableSince = null, last = -1, done = null;
      const deadline = t0 + 240_000;
      while (r.ok && performance.now() < deadline) {
        await new Promise((ok) => setTimeout(ok, 100));
        const s = window.hexWorld.state();
        const g = s.grass?.groups ?? 0;
        const ready = s.play?.tiles?.length === r.tiles && !s.queued && !(s.play?.rising?.length) && !(s.pack_waiting?.length) && !(s.scatter?.waiting?.length) && Object.values(s.packs ?? {}).every((v) => v !== "loading");
        if (ready && g === last) {
          stableSince ??= performance.now();
          if (performance.now() - stableSince > 1500) { done = stableSince - t0; break; }
        } else stableSince = null;
        last = g;
      }
      P.on = false;
      return { r, tCall, done, input: P.input, raf: P.raf.map((x) => x - t0), long: P.long.map(([s, d]) => [s - t0, d]),
        cb: P.cb.map(([a, d]) => [a - t0, d]), submit: P.submit.map(([a, d]) => [a - t0, d]),
        samples: P.samples.map((s) => [s[0] - t0, ...s.slice(1)]) };
    }, Array.from(bytes));
    loading = false;
    await mover;
    if (cdp && PROFILE) {
      const { profile } = await cdp.send("Profiler.stop");
      await writeFile(PROFILE, JSON.stringify(profile));
    } else if (cdp) {
      const done = new Promise((ok) => cdp.once("Tracing.tracingComplete", ok));
      await cdp.send("Tracing.end");
      const { stream } = await done;
      let out = "";
      for (;;) { const c = await cdp.send("IO.read", { handle: stream }); out += c.data; if (c.eof) break; }
      await writeFile(TRACE, out);
    }
    const iv = res.raf.slice(1).map((x, i) => x - res.raf[i]);
    const s = [...iv].sort((a, b) => a - b);
    const inp = [...res.input].sort((a, b) => a - b);
    const tilesAt = res.samples.find((x) => x[2] === res.r.tiles)?.[0] ?? null;
    return { ok: res.r.ok, tiles: res.r.tiles, load_call_ms: round2(res.tCall),
      loaded_ms: res.done === null ? null : round2(res.done), tiles_in_state_ms: tilesAt === null ? null : round2(tilesAt),
      rafs: iv.length, worst_frame_ms: round2(s.at(-1) ?? 0), p50: round2(s[Math.floor(s.length / 2)] ?? 0),
      p95: round2(s[Math.floor(s.length * 0.95)] ?? 0),
      input_events: inp.length, input_delay_p95_ms: round2(inp[Math.floor(inp.length * 0.95)] ?? 0),
      input_delay_max_ms: round2(inp.at(-1) ?? 0), input_over_100: inp.filter((x) => x > 100).length,
      over_100: iv.filter((x) => x > 100).length, over_500: iv.filter((x) => x > 500).length,
      time_in_frames_over_100_ms: round2(iv.filter((x) => x > 100).reduce((a, b) => a + b, 0)),
      longtasks: res.long.length, longest_task_ms: round2(Math.max(0, ...res.long.map((l) => l[1]))),
      long_tasks: res.long.map(([a, d]) => [round2(a), round2(d)]),
      callbacks_over_30ms: res.cb.filter(([, d]) => d > 30).map(([a, d]) => [round2(a), round2(d)]),
      callbacks: res.cb.length, submits: res.submit.length,
      submit_starts_first_40: res.submit.slice(0, 40).map(([a, d]) => [round2(a), round2(d)]),
      worst_frames: iv.map((x, i) => [round2(x), round2(res.raf[i])]).sort((a, b) => b[0] - a[0]).slice(0, 12),
      timeline_1s: [...Array(Math.ceil((res.done ?? 60000) / 1000) + 1).keys()].map((k) => {
        const w = iv.filter((_, i) => Math.floor(res.raf[i] / 1000) === k);
        return [k, w.length, round2(Math.max(0, ...w))];
      }),
      samples: res.samples.filter((_, i) => i % 10 === 0).map((x) => x.map(round2)) };
  } finally { await browser.close(); }
}

const result = { date: new Date().toISOString(), radius: RADIUS, mode: MODE, paced: PACED, keys: KEYS, rows: [] };
try {
  const bytes = await saveBytes();
  result.save_bytes = bytes.length;
  result.world_tiles = world.tiles.length;
  const g = await guarded(() => measure(bytes).catch((e) => ({ error: String(e.message ?? e) })), `load r${RADIUS}`);
  const row = { ...g.result, load_before: g.load_before, load_after: g.load_after, load_discarded: g.load_discarded };
  result.rows.push(row);
  console.log(JSON.stringify({ ...row, worst_frames: undefined, timeline_1s: undefined, samples: undefined }));
} finally {
  await writeFile(OUT, JSON.stringify(result, null, 2) + "\n");
  server.close();
}
const row = result.rows[0];
if (!row || row.error || row.ok === false || row.loaded_ms === null) {
  console.error(`FAIL: load did not complete: ${row?.error ?? "not fully loaded in time"}`);
  process.exitCode = 1;
} else if (MAX_FRAME !== null && row.worst_frame_ms > MAX_FRAME) {
  console.error(`FAIL: worst frame ${row.worst_frame_ms} ms over PROBE_MAX_FRAME_MS ${MAX_FRAME}`);
  process.exitCode = 1;
}
