// Local-only (GPU Chromium, never CI): the scatter checkpoint's 20-tile world on WebGPU with the device
// clamped to WebGPU's default 16 sampled textures per stage and post=full, so scattered spruces, rocks
// and wildflowers draw through the kit pipelines next to refracting water. Asserts every kit forward
// pipeline binds exactly 16 (with the view transmission texture), the per-tile scatter equals the
// native dump at the same seed (docs/checkpoints/scatter/scatter-10-world.json), and the overview
// camera's pass census stays within PRD §10's 500 draws; the forest-cluster camera's census is printed
// as a tracked value, not gated (owner A2 Q1, 2026-10-21). Then the mixed world with two farms
// (scatter-mixed-farms.json) on a fresh page: its every-tile overview within 500 draws, and the
// shared scatter groups' texture-array pipelines compiling under the clamp. Writes e2e/test-results/web-scatter-*.png,
// web-scatter-state.json (overview) and web-scatter-cluster-state.json.
// Usage: node e2e/scatter.mjs <dist> <docs/checkpoints/scatter>
import { chromium } from "playwright";
import { createServer } from "node:http";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { extname, join } from "node:path";
import { BAD_TEXT } from "./console-errors.mjs";
import { clampSampledTextures, countSampledTextures } from "./webgpu-probes.mjs";

const dist = process.argv[2] ?? "dist";
const docs = process.argv[3] ?? "docs/checkpoints/scatter";
const outDir = "e2e/test-results";
const CLAMP = 16;
const HIDE = { bc7: [], astc: ["texture-compression-bc"], png: ["texture-compression-bc", "texture-compression-astc"] }[process.env.FAMILY ?? "bc7"];
if (!HIDE) throw new Error(`FAMILY must be bc7, astc or png, not ${process.env.FAMILY}`);
const native = JSON.parse(await readFile(join(docs, "scatter-10-world.json"), "utf8"));
// The checkpoint's placements (its first and its rising forest), then a still of the world; the
// cluster still follows once the overview's state is read.
const placing = JSON.parse(await readFile(join(docs, "scatter.json"), "utf8"))
  .filter((c) => c.cmd === "select_tile" || c.cmd === "place");
const script = [
  ...placing,
  { cmd: "hover", q: 9, r: -9 },
  { cmd: "toggle", what: "photo" },
  { cmd: "photo", dof: "off", pause_agents: false },
  { cmd: "camera", pos: [20, 160, 150], look_at: [20, 0, -5] },
  { cmd: "wait", frames: 900 },
  { cmd: "screenshot", name: "web-scatter-overview" },
];
const cluster = [
  { cmd: "camera", pos: [46, 58, 48], look_at: [46, 0, -12] },
  { cmd: "wait", frames: 60 },
  { cmd: "screenshot", name: "web-scatter-cluster" },
];

const types = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".css": "text/css",
  ".ktx2": "image/ktx2", ".glb": "model/gltf-binary", ".png": "image/png", ".wgsl": "text/plain",
  ".jpg": "image/jpeg", ".woff2": "font/woff2" };
const server = createServer(async (req, res) => {
  let path = decodeURIComponent(new URL(req.url, "http://x").pathname);
  if (path.endsWith("/")) path += "index.html";
  try {
    const body = await readFile(join(dist, path));
    res.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" });
    res.end(body);
  } catch { res.writeHead(404); res.end(); }
}).listen(0);
const base = `http://127.0.0.1:${server.address().port}/`;
const gpuArgs = process.env.PW_GPU === "swiftshader"
  ? ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--enable-unsafe-webgpu"]
  : ["--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist", "--enable-unsafe-webgpu"];
let failed = 0;
const check = (ok, what, got) => { console.log(`${ok ? "ok  " : "FAIL"} ${what}: ${JSON.stringify(got)}`); if (!ok) failed++; };
const census = (state) => {
  const passes = state.diag?.passes ?? [];
  return { draws: passes.reduce((n, p) => n + p.multidraw_sets + p.batchable_bins + p.unbatchable + p.non_mesh, 0),
    mode: state.diag?.gpu_preprocessing_supported,
    passes: passes.map((p) => `${p.view}/${p.phase}:${p.multidraw_sets}+${p.batchable_bins}+${p.unbatchable}+${p.non_mesh}`) };
};

await mkdir(outDir, { recursive: true });
const browser = await chromium.launch({ channel: "chromium", headless: true, args: gpuArgs });
const errors = [];
// The kit-load log line of the shared scatter groups (count, texture arrays, their GPU MiB), printed at the end.
const sharedLog = [];
// A page in its own browser context (its own IndexedDB, so no autosaved world comes back), with the
// error listeners, the sampled-texture clamp and the probe.
const openPage = async () => {
  const p = await (await browser.newContext({ viewport: { width: 1280, height: 800 } })).newPage();
  p.on("pageerror", (e) => errors.push(String(e)));
  p.on("console", (m) => { if (/shared scatter groups/.test(m.text())) sharedLog.push(m.text().replace(/\s*\[.*/s, "")); });
  p.on("console", (m) => { if (m.type() === "error" || BAD_TEXT.test(m.text())) errors.push(m.text()); });
  await p.addInitScript(() => {
    if (!window.GPUAdapter) return;
    const rd = GPUAdapter.prototype.requestDevice;
    GPUAdapter.prototype.requestDevice = function (...a) {
      return rd.apply(this, a).then((dev) => {
        dev.addEventListener("uncapturederror", (e) => console.error("uncapturederror: " + e.error?.message));
        return dev;
      });
    };
  });
  // FAMILY=astc|png forces that texture family by hiding the adapter's compression features (as
  // e2e/initial-download.mjs does), so the shared groups' arrays are checked on each family.
  await p.addInitScript((hide) => {
    if (!window.GPUAdapter || hide.length === 0) return;
    const real = Object.getOwnPropertyDescriptor(GPUAdapter.prototype, "features");
    Object.defineProperty(GPUAdapter.prototype, "features", {
      get() { return new Set([...real.get.call(this)].filter((f) => !hide.some((h) => f.startsWith(h)))); },
    });
  }, HIDE);
  await p.addInitScript(clampSampledTextures, CLAMP);
  await p.addInitScript(countSampledTextures);
  return p;
};
let page = await openPage();
try {
  await page.goto(base + `?scenario=play&post=full&fps=off&seed=${native.seed}`);
  await page.waitForFunction(() => window.hexWorld?.ready() === true, null, { timeout: 120_000 });
  const run = async (cmds) => {
    for (const c of cmds) {
      if (c.cmd === "screenshot") {
        const url = await page.evaluate((n) => window.hexWorld.screenshot(n, 180_000), c.name);
        const file = join(outDir, `${c.name}.png`);
        await writeFile(file, Buffer.from(url.replace(/^data:image\/png;base64,/, ""), "base64"));
        console.log("wrote", file);
      } else {
        await page.evaluate((j) => window.hexWorld.cmd(j), JSON.stringify(c));
      }
    }
  };
  await run(script);
  const deadline = Date.now() + 180_000;
  let state;
  while (Date.now() < deadline) {
    state = await page.evaluate(() => window.hexWorld.state());
    const s = state.scatter;
    if (s && Object.values(state.packs ?? {}).every((v) => v === "ready") && s.waiting.length === 0 &&
      s.drawn >= native.scatter.drawn && state.diag?.passes?.length) break;
    await page.waitForTimeout(500);
  }
  await page.waitForTimeout(2_000);
  const { sampled, limit } = await page.evaluate(() => ({ sampled: window.__sampledTextures, limit: window.__deviceSampledLimit }));
  state = await page.evaluate(() => window.hexWorld.state());
  await writeFile(join(outDir, "web-scatter-state.json"), JSON.stringify(state));
  check(state.tiles === native.tiles, `${native.tiles} tiles, as natively`, state.tiles);
  check(Object.values(state.packs).every((v) => v === "ready"), "every pack ready", state.packs);
  check(JSON.stringify(state.scatter.tiles) === JSON.stringify(native.scatter.tiles),
    `every tile's planned, placed and drawn scatter equals the native dump at seed ${native.seed}`,
    { drawn: state.scatter.drawn, native: native.scatter.drawn, by: state.scatter.drawn_by_piece });
  check(limit === CLAMP && state.gpu?.maxSampledTexturesPerShaderStage === CLAMP, `device clamped to ${CLAMP}`, { limit, gpu: state.gpu });
  check(sampled?.max <= CLAMP, `no pipeline layout over ${CLAMP} sampled textures`, sampled?.max);
  // A shared scatter group's KitArrayMaterial (docs/perf/shared-scatter/) binds its texture arrays at
  // 110-117 in the material group, four sampled textures against KitMaterial's six.
  const arrays = (k) => k.pass === "forward-arrays" || k.pass === "prepass-arrays";
  const fwd = (sampled?.kit ?? []).filter((k) => k.pass === "forward" && k.ibl);
  check(fwd.some((k) => !arrays(k)) && fwd.filter((k) => !arrays(k)).every((k) => (HIDE.length ? k.sampled <= CLAMP : k.sampled === CLAMP) && k.transmission),
    // With BC hidden (FAMILY=astc or png) the kit forward pipelines measured 14 (bc7: 16); any count within the clamp passes.
    HIDE.length ? "kit forward pipelines bind within 16 with the transmission texture" : "kit forward pipelines bind exactly 16 with the transmission texture", fwd.filter((k) => !arrays(k)).map((k) => k.sampled));
  const overview = census(state);
  check(overview.draws <= 500, "overview camera: draws over every pass and cascade within 500 (PRD §10)", overview);
  await run(cluster);
  const near = await page.evaluate(() => window.hexWorld.state());
  await writeFile(join(outDir, "web-scatter-cluster-state.json"), JSON.stringify(near));
  const tracked = census(near);
  console.log(`track forest-cluster camera: ${tracked.draws} draws over every pass and cascade (tracked, not gated) ${JSON.stringify(tracked.passes)}`);
  // The mixed world with two farms (scatter-mixed-farms.json, make shots-scatter's gated world for
  // criterion 2 of the shared-scatter card), on a fresh page: its every-tile overview within 500.
  const farmsScript = JSON.parse(await readFile(join(docs, "scatter-mixed-farms.json"), "utf8"));
  const farmsNative = JSON.parse(await readFile(join(docs, "scatter-mixed-farms-world.json"), "utf8"));
  page = await openPage();
  await page.goto(base + `?scenario=play&post=full&fps=off&seed=${farmsNative.seed}`);
  await page.waitForFunction(() => window.hexWorld?.ready() === true, null, { timeout: 120_000 });
  const until = farmsScript.findIndex((c) => c.cmd === "dump_state");
  // One command a frame, as the native script runner takes them (a hover fits the ghost's rotation to its
  // neighbours on the next frame, and the place after it uses that rotation).
  await run(farmsScript.slice(0, until).filter((c) => c.cmd !== "wait").flatMap((c) => [c, { cmd: "wait", frames: 1 }]));
  const farmsDeadline = Date.now() + 180_000;
  let farms;
  while (Date.now() < farmsDeadline) {
    farms = await page.evaluate(() => window.hexWorld.state());
    if (Object.values(farms.packs ?? {}).every((v) => v === "ready") && farms.scatter?.waiting.length === 0 &&
      farms.scatter?.drawn >= farmsNative.scatter.drawn && farms.diag?.passes?.length) break;
    await page.waitForTimeout(500);
  }
  await page.evaluate((j) => window.hexWorld.cmd(j), JSON.stringify({ cmd: "wait", frames: 700 }));
  await page.waitForTimeout(15_000);
  farms = await page.evaluate(() => window.hexWorld.state());
  await writeFile(join(outDir, "web-scatter-mixed-farms-state.json"), JSON.stringify(farms));
  check(farms.tiles === farmsNative.tiles, `mixed farms: ${farmsNative.tiles} tiles, as natively`, farms.tiles);
  const farmsCensus = census(farms);
  // The PNG fallback builds no texture arrays (play::shared::arrays_for, GPU memory), so its array
  // groups draw per piece and its mixed-farms overview is tracked, not gated.
  const png = process.env.FAMILY === "png";
  if (png) console.log(`track mixed farms overview on the PNG family: ${farmsCensus.draws} draws (not gated; native BC7 ${census(farmsNative).draws})`);
  else check(farmsCensus.draws <= 500, `mixed farms overview: draws within 500 (native ${census(farmsNative).draws})`, farmsCensus);
  await run([{ cmd: "screenshot", name: "web-scatter-mixed-farms" }]);
  // The groups' texture-array pipelines, compiled by now (the probe files them as "forward-arrays").
  const late = await page.evaluate(() => window.__sampledTextures);
  const arrayFwd = (late?.kit ?? []).filter((k) => k.pass === "forward-arrays" && k.ibl);
  if (png) check(arrayFwd.length === 0 && late.max <= CLAMP, "PNG family: no texture-array pipelines (arrays are BC7/ASTC only)", { arrays: arrayFwd.map((k) => k.sampled), max: late?.max });
  else check(arrayFwd.length > 0 && arrayFwd.every((k) => k.sampled <= CLAMP && k.transmission) && late.max <= CLAMP,
    "shared scatter groups' texture-array forward pipelines compile within 16", { arrays: arrayFwd.map((k) => k.sampled), max: late?.max });
  check(errors.length === 0, "no console or uncaptured errors", errors.slice(0, 5));
} catch (e) {
  console.error("FAIL:", String(e));
  failed++;
} finally {
  await browser.close();
  server.close();
}
if (sharedLog.length) console.log(`track ${sharedLog.at(-1)}`);
console.log(failed ? `web-scatter: ${failed} check(s) failed` : "web-scatter OK");
process.exit(failed ? 1 : 0);
