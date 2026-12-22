// The Weather controls (P5, owner PQ9 O2+O3): the photo panel's Weather group and the HUD bar's
// weather popover send `set_weather` through `WeatherControl`, whose keys the engine's command
// accepts, and follow `play.weather` except a slider the user holds.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { WeatherState } from "../src/bridge.ts";
import schema from "../src/bridge-schema.json" with { type: "json" };
import {
  DIALS,
  dialLabel,
  dialValue,
  HOLD_MS,
  type WeatherCommand,
  WeatherControl,
  weatherIcon,
  weatherLabel,
} from "../src/weather-model.ts";

const clear: WeatherState = {
  cover: 0,
  rain: 0,
  snow: 0,
  fog: 0,
  storm: 0,
  lightning: true,
  wetness: 0,
  snow_lying: 0,
};

test("every key the panel sends is a set_weather field, and play.weather carries every dial", () => {
  const sent: WeatherCommand[] = [];
  const c = new WeatherControl((x) => sent.push(x));
  for (const d of DIALS) c.slide(d.key, 0.6, 0);
  c.toggleLightning(false);
  assert.deepEqual(sent, [
    { cmd: "set_weather", rain: 0.6 },
    { cmd: "set_weather", snow: 0.6 },
    { cmd: "set_weather", fog: 0.6 },
    { cmd: "set_weather", storm: 0.6 },
    { cmd: "set_weather", lightning: false },
  ]);
  for (const s of sent)
    for (const f of Object.keys(s).filter((k) => k !== "cmd"))
      assert.ok(schema.commands.set_weather.includes(f), `set_weather lacks ${f}`);
  for (const f of Object.keys(clear)) assert.ok(schema.state.weather.includes(f), `play.weather lacks ${f}`);
});

test("returning the last dial to 0 sends only that dial, never a cover the engine would remember", () => {
  // The engine puts back the cover the weather raised once every intensity is 0 (PQ-B); a cover in
  // the same command would become the remembered base instead, so the controls never send one.
  const sent: WeatherCommand[] = [];
  const c = new WeatherControl((x) => sent.push(x));
  c.slide("storm", 1, 0);
  c.slide("storm", 0, 10);
  assert.deepEqual(sent.at(-1), { cmd: "set_weather", storm: 0 });
  assert.ok(sent.every((s) => !("cover" in s)));
});

test("intensities snap to the step, clamp into 0..1 and read Off at zero", () => {
  assert.equal(dialValue(0.62), 0.6);
  assert.equal(dialValue(-1), 0);
  assert.equal(dialValue(3), 1);
  assert.equal(dialLabel(0), "Off");
  assert.equal(dialLabel(0.6), "60%");
});

test("a held slider ignores the engine until the hold ends; the others follow", () => {
  const c = new WeatherControl(() => {});
  const st = { ...clear, rain: 0.2, snow: 0.5 };
  c.grab("rain");
  c.slide("rain", 0.8, 100);
  assert.equal(c.follow("rain", st, 0.8, 120), null, "held while dragging");
  assert.equal(c.follow("snow", st, 0, 120), 0.5, "another dial follows");
  c.release(200);
  assert.equal(c.follow("rain", st, 0.8, 200 + HOLD_MS - 1), null, "held just after release");
  assert.equal(c.follow("rain", st, 0.8, 200 + HOLD_MS + 1), 0.2, "follows after the hold");
  assert.equal(c.follow("snow", st, 0.5, 0), null, "no move when already shown");
});

test("the bar button names the weather falling, the storm first", () => {
  assert.equal(weatherIcon(clear), "clear");
  assert.equal(weatherIcon(undefined), "clear");
  assert.equal(weatherIcon({ ...clear, rain: 0.4 }), "rain");
  assert.equal(weatherIcon({ ...clear, rain: 0.4, snow: 0.6 }), "snow");
  assert.equal(weatherIcon({ ...clear, fog: 1 }), "fog");
  assert.equal(weatherIcon({ ...clear, rain: 1, storm: 0.5 }), "storm");
  assert.equal(weatherLabel(clear), "Clear");
  assert.equal(weatherLabel({ ...clear, rain: 0.6, fog: 0.25 }), "Rain 60%, Fog 25%");
});

test("the photo panel and the bar share one WeatherPanel, and every weather icon is drawn", () => {
  const photo = readFileSync(new URL("../src/photo.ts", import.meta.url), "utf8");
  assert.ok(photo.includes("new WeatherPanel(") && photo.includes('"Weather"'));
  const hud = readFileSync(new URL("../src/hud.ts", import.meta.url), "utf8");
  assert.ok(hud.includes("new WeatherBar("));
  const icons = readFileSync(new URL("../src/icons.ts", import.meta.url), "utf8");
  for (const id of ["clear", "rain", "snow", "fog", "storm"]) assert.ok(icons.includes(`"wx-${id}"`), id);
});
