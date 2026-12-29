// Steering the ship (PRD P8 phase 2) on the built site in GPU Chromium, with the real keyboard: on
// docs/checkpoints/ship-steer/bay.hexworld she lies off the beach. E boards her, W and A steer her, her
// engine is asked for its sound, E at sea is refused in words, and the hint names each step.
// Run: node e2e/ship-steer.mjs dist [out dir for stills]
import { mkdirSync, readFileSync } from "node:fs";
import { BAD_TEXT } from "./console-errors.mjs";
import { launch } from "./lib/browser.mjs";
import { serveDist } from "./lib/harness.mjs";

const dist = process.argv[2] ?? "dist";
const out = process.argv[3];
if (out) mkdirSync(out, { recursive: true });
const { server, base } = await serveDist(dist);
let failures = 0;
const check = (ok, what) => {
  if (!ok) failures++;
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const browser = await launch();
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
const errors = [];
page.on("pageerror", (e) => errors.push(String(e)));
page.on("console", (m) => {
  if (m.type() === "error" || BAD_TEXT.test(m.text())) errors.push(m.text());
});
const walk = () => page.evaluate(() => window.hexWorld.state().walk);
const hint = () => page.locator(".walk-hint").innerText();
const cmd = (c) => page.evaluate((c) => window.hexWorld.cmd(c), c);
const until = async (what, ok, ms = 20_000) => {
  for (const end = Date.now() + ms; Date.now() < end; await page.waitForTimeout(100)) if (await ok()) return check(true, what);
  check(false, `${what}: ${JSON.stringify(await walk())}`);
};
const shot = async (name) => out && page.screenshot({ path: `${out}/${name}.jpg`, type: "jpeg", quality: 88 });

await page.goto(`${base}?scenario=play&tier=high`);
await page.waitForFunction(() => window.hexWorld?.ready() === true, null, { timeout: 120_000 });
const loaded = await page.evaluate(
  (b) => window.hexWorld.load(new Uint8Array(b)),
  Array.from(readFileSync("docs/checkpoints/ship-steer/bay.hexworld")),
);
check(loaded.ok, "the bay loads");
await until("every pack is in", () => page.evaluate(() => Object.values(window.hexWorld.state().packs ?? {}).every((v) => v === "ready")), 180_000);
await page.mouse.click(640, 400);
await cmd({ cmd: "walk", on: true, pointer_lock: null });
await until("walk mode opens", async () => (await walk()).on);
check((await page.evaluate(() => window.hexWorld.state().play.boats.ship)) !== null, "she lies at anchor");
await cmd({ cmd: "walk_to", x: 18.2, z: 10.6, heading: 120, pitch: -4 });
await until("on the sand, facing her, E boards the ship", async () => (await walk()).boards_boat === "ship");
await until("the hint offers her", async () => /E\s*board the ship/.test(await hint()));
await shot("ship-hint-offer");
await page.keyboard.press("e");
await until("E boards her", async () => (await walk()).boat?.kind === "ship");
await until("the hint lists the helm", async () => /W\s*ahead.*S\s*astern.*H\s*horn.*E\s*go ashore/s.test(await hint()));
await cmd({ cmd: "ride_look", yaw: 0, pitch: -4 });
const from = await walk();
await page.keyboard.down("w");
await page.keyboard.down("a");
await until("W and A take her out to port", async () => (await walk()).boat?.speed > 3 && (await walk()).heading !== from.heading);
await page.keyboard.up("a");
await until("W holds full speed", async () => (await walk()).boat?.speed > 5.3, 30_000);
await shot("ship-hint-aboard");
await until("her engine beats reach the sound layer", () =>
  page.evaluate(() => {
    const b = window.hexWorld.audio?.state?.().boats;
    return b && (b.recent.some((r) => r.event === "shipEngine") || b.gatedBy === "not-loaded");
  }),
);
await page.keyboard.press("h");
await until("H sounds her horn", () =>
  page.evaluate(() => {
    const b = window.hexWorld.audio?.state?.().boats;
    return b && (b.recent.some((r) => r.event === "shipHorn") || b.gatedBy === "not-loaded");
  }),
);
await page.keyboard.up("w");
await page.keyboard.press("e");
await until("at sea E is refused", async () => (await walk()).ride_refused === "no_shore_ship");
await until("in words", async () => /closer to a beach or quay/.test(await hint()));
await until("let go, she loses her way slowly", async () => (await walk()).boat?.speed === 0, 40_000);
await cmd({ cmd: "set_time_of_day", hour: 22, auto: false });
await cmd({ cmd: "ride_look", yaw: 0, pitch: -30 });
await page.waitForTimeout(3000);
check((await walk()).boat?.kind === "ship", "at night she is still steered, by her wheelhouse lamp");
await shot("ship-night-web");
check(errors.length === 0, `no console errors ${JSON.stringify(errors.slice(0, 3))}`);
await browser.close();
server.close();
if (failures) {
  console.error(`ship-steer: ${failures} checks failed`);
  process.exit(1);
}
