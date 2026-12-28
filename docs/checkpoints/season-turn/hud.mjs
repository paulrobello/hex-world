// The season fields in the weather popover, used with a real mouse on the built site, and pictures of them.
// Usage: node docs/checkpoints/season-turn/hud.mjs <dist> <out dir>   (repo root, GPU Chromium)
import { serveDist } from "../../../e2e/lib/harness.mjs";
import { animationsSettled, launch, waiter } from "../../../e2e/lib/browser.mjs";

const [dist, out] = process.argv.slice(2);
const { server, base } = await serveDist(dist);
const browser = await launch();
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
let failures = 0;
const fail = (m) => { console.error("FAIL:", m); failures++; };
const waitFor = waiter(() => page, { fail, ms: 25_000, log: true });
const season = () => page.evaluate(() => window.hexWorld.state().season);
/** A picture once the popover's fade is done, with every option inside its control and no callout over the menu. */
const shot = async (name) => {
  await animationsSettled(page);
  await page.waitForTimeout(400);
  const faults = await page.evaluate(() => [
    ...[...document.querySelectorAll(".seg")].filter((s) => s.offsetWidth && (s.scrollWidth > s.clientWidth
      || [...s.children].some((b) => b.scrollWidth > b.clientWidth || b.getBoundingClientRect().right > s.getBoundingClientRect().right)))
      .map((s) => `${s.getAttribute("aria-label")} overflows`),
    ...(document.querySelector(".callout.is-shown") ? ["a callout shows over the menu"] : []),
  ]);
  if (faults.length) fail(`${name}: ${faults.join(", ")}`);
  await page.screenshot({ path: `${out}/${name}.jpg`, type: "jpeg", quality: 90 });
};
page.on("pageerror", (e) => fail(String(e)));
try {
  await page.goto(`${base}?scenario=play&tilt=off&fps=off`);
  await page.waitForFunction(() => window.hexWorld?.ready(), null, { timeout: 90_000 });
  for (const [id, q, r] of [["forest", 0, 1], ["oak", 1, 0], ["house_cluster", 1, 1], ["meadow", 0, 2]])
    await page.evaluate(([id, q, r]) => { const h = window.hexWorld; h.cmd({ cmd: "select_tile", id }); h.cmd({ cmd: "place", q, r }); }, [id, q, r]);
  await page.waitForTimeout(6000);
  await page.click('[data-action="weather"]');
  const pop = page.getByRole("dialog", { name: "Weather and season" });
  await pop.getByRole("radio", { name: "Summer" }).waitFor();
  await waitFor(async () => { const s = await season(); return s.name === "summer" && s.auto === false; }, "summer, and Auto season off, by default");
  await shot("hud-summer");
  await pop.getByRole("radio", { name: "Autumn" }).click();
  await waitFor(async () => { const s = await season(); return s.name === "autumn" && s.turning > 0.2 && s.turning < 0.8; }, "autumn eases in");
  await waitFor(async () => (await season()).turning === 0, "autumn has turned");
  await pop.getByRole("switch", { name: "Auto season" }).click();
  await pop.getByRole("radio", { name: "2 min" }).click();
  await waitFor(async () => { const s = await season(); return s.auto === true && s.length === "min2"; }, "Auto season on, 2 minutes a season");
  await shot("hud-autumn-auto");
  await waiter(() => page, { fail, ms: 150_000, log: true })(async () => (await season()).name === "winter", "winter comes on its own");
  await waitFor(async () => (await season()).turning === 0, "winter has turned");
  await shot("hud-winter");
  const box = await pop.boundingBox();
  if (box.y + box.height > 900) fail(`the popover runs past the window: ${JSON.stringify(box)}`);
} finally {
  await browser.close();
  server.close();
}
console.log(failures ? `${failures} failed` : "all passed");
process.exit(failures ? 1 : 0);
