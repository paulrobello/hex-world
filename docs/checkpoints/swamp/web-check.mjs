// Local-only (GPU Chromium, never CI): both swamp tiles in summer and winter in the web build, with the device
// clamped to WebGPU's default 16 sampled textures per stage. `make web-smoke` places no swamp tile. Reports console
// and uncaptured GPU errors and the largest sampled-texture count, and writes e2e/test-results/web-swamp-*.png.
// Usage, from the repo root after make build-web: node docs/checkpoints/swamp/web-check.mjs [dist]
import { mkdir, writeFile } from "node:fs/promises";
import { BAD_TEXT } from "../../../e2e/console-errors.mjs";
import { launch } from "../../../e2e/lib/browser.mjs";
import { serveDist } from "../../../e2e/lib/harness.mjs";
import { clampSampledTextures, countSampledTextures } from "../../../e2e/webgpu-probes.mjs";

const CLAMP = 16;
const TILES = [["swamp_pool", 1, 0], ["swamp", 2, 0], ["swamp_pool", 1, 1], ["swamp", 0, 1]];
const { server, base } = await serveDist(process.argv[2] ?? "dist");
let failed = 0;
const check = (ok, what, got) => { console.log(`${ok ? "ok  " : "FAIL"} ${what}: ${JSON.stringify(got)}`); if (!ok) failed++; };
await mkdir("e2e/test-results", { recursive: true });
const browser = await launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => { if (m.type() === "error" || BAD_TEXT.test(m.text())) errors.push(m.text()); });
await page.addInitScript(() => {
  if (!window.GPUAdapter) return;
  const rd = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = function (...a) {
    return rd.apply(this, a).then((dev) => {
      dev.addEventListener("uncapturederror", (e) => console.error("uncapturederror: " + e.error?.message));
      return dev;
    });
  };
});
await page.addInitScript(clampSampledTextures, CLAMP);
await page.addInitScript(countSampledTextures);
const cmd = (c) => page.evaluate((j) => window.hexWorld.cmd(j), JSON.stringify(c));
const state = () => page.evaluate(() => window.hexWorld.state());
try {
  await page.goto(`${base}?scenario=play&post=full&fps=off&seed=1`);
  await page.waitForFunction(() => window.hexWorld?.ready() === true, null, { timeout: 120_000 });
  const before = (await state()).tiles;
  for (const [id, q, r] of TILES) {
    await cmd({ cmd: "select_tile", id });
    await cmd({ cmd: "place", q, r });
  }
  await cmd({ cmd: "camera", pos: [44, 30, 46], look_at: [38, 0, 10] });
  await page.waitForFunction(() => {
    const p = window.hexWorld.state().packs ?? {};
    return p.swamp === "ready" && p.water === "ready";
  }, null, { timeout: 120_000 });
  for (const season of ["summer", "winter"]) {
    await cmd({ cmd: "set_season", season });
    await page.waitForTimeout(12_000);
    const url = await page.evaluate((n) => window.hexWorld.screenshot(n, 180_000), `web-swamp-${season}`);
    await writeFile(`e2e/test-results/web-swamp-${season}.png`, Buffer.from(url.replace(/^data:image\/png;base64,/, ""), "base64"));
    const { sampled, limit } = await page.evaluate(() => ({ sampled: window.__sampledTextures, limit: window.__deviceSampledLimit }));
    check(limit === CLAMP, `${season}: device clamped`, limit);
    check(sampled?.max > 0 && sampled.max <= CLAMP, `${season}: most sampled textures in a stage`, sampled?.max);
  }
  check((await state()).tiles === before + TILES.length, "every tile placed", (await state()).tiles);
  check(errors.length === 0, "no console or uncaptured errors", errors.slice(0, 5));
} catch (e) {
  console.error("FAIL:", String(e));
  failed++;
} finally {
  await browser.close();
  server.close();
}
console.log(failed ? `web-swamp: ${failed} check(s) failed` : "web-swamp OK");
process.exit(failed ? 1 : 0);
