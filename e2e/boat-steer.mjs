// Steering a boat (PRD P8) on the built site in GPU Chromium, with the real keyboard: on
// docs/checkpoints/boats-play/boats.hexworld, E takes the rowing boat moored at its landing stage, W
// rows it, D turns it to starboard, its oars are heard, E puts the walker ashore, and the hint names
// each step. Then the sailing boat off the beach, turned through the wind: its sail is heard. Run: node e2e/boat-steer.mjs dist [out dir for stills]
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
  Array.from(readFileSync("docs/checkpoints/boats-play/boats.hexworld")),
);
check(loaded.ok, "the boats world loads");
await until("every pack is in", () => page.evaluate(() => Object.values(window.hexWorld.state().packs ?? {}).every((v) => v === "ready")), 180_000);
await page.mouse.click(640, 400);
await cmd({ cmd: "walk", on: true, pointer_lock: null });
await until("walk mode opens", async () => (await walk()).on);
await cmd({ cmd: "walk_to", x: 41.569, z: 28.2, heading: 0, pitch: -20 });
await until("at the landing stage E takes the rowing boat", async () => (await walk()).boards_boat === "rowing");
await until("the hint offers it", async () => /E\s*row a boat/.test(await hint()));
await shot("boat-hint-offer");
await page.keyboard.press("e");
await until("E takes it", async () => (await walk()).boat?.kind === "rowing");
await until("the hint lists the helm", async () => /W\s*row.*E\s*go ashore/s.test(await hint()));
await cmd({ cmd: "ride_look", yaw: 0, pitch: -4 });
const from = await walk();
await page.keyboard.down("w");
await until("W rows at full speed", async () => (await walk()).boat?.speed > 2.5);
await shot("boat-hint-aboard");
await until("the oars are heard", () =>
  page.evaluate(() => (window.hexWorld.audio?.state?.().boats?.recent ?? []).some((r) => r.boat === 2 ** 40 && r.event === "boatStroke")),
);
const straight = await walk();
check(from.eye[0] - straight.eye[0] > 3 && Math.abs(straight.heading - from.heading) < 1, "straight ahead, to the west");
await page.keyboard.down("d");
await until("D turns to starboard", async () => (await walk()).heading > from.heading + 20);
await page.keyboard.up("d");
await page.keyboard.up("w");
await until("let go, it comes to rest", async () => (await walk()).boat?.speed === 0);
await page.keyboard.press("e");
await until("E goes ashore", async () => (await walk()).riding === null && (await walk()).boat === null);
await until("and the boat lies there to be taken again", async () => (await walk()).boards === "boat");
// The sailing boat off the beach, turned round and round: its boom crosses the wind, and the sail is heard.
await cmd({ cmd: "walk_to", x: 157, z: 21, heading: 180, pitch: -10 });
await until("at the beach E takes a sailing boat", async () => (await walk()).boards_boat === "sailing");
await page.keyboard.press("e");
await until("E takes it", async () => (await walk()).boat?.kind === "sailing");
await page.keyboard.down("w");
await until("W sails", async () => (await walk()).boat?.speed > 2);
await page.keyboard.down("d");
await until("the sail is heard as the boom crosses", () =>
  page.evaluate(() =>
    (window.hexWorld.audio?.state?.().boats?.recent ?? []).some((r) => r.boat === 2 ** 40 && r.event === "sailFlap" && r.gain > 0),
  ),
);
await page.keyboard.up("d");
await page.keyboard.up("w");
check(errors.length === 0, `no console errors ${JSON.stringify(errors.slice(0, 3))}`);
await browser.close();
server.close();
if (failures) {
  console.error(`boat-steer: ${failures} checks failed`);
  process.exit(1);
}
