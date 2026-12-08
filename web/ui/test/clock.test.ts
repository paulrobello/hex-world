// The play HUD's clock (owner 2026-12-08: the time of day is set from the main HUD, not only the
// photo panel): its icon by hour, its label, and that the bar's clock and the photo panel are two
// independent `TodControl`s over one engine clock, each sending the same `set_time_of_day` commands.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import type { TimeOfDayState } from "../src/bridge.ts";
import schema from "../src/bridge-schema.json" with { type: "json" };
import { dayIcon, hourLabel, type TodCommand, TodControl } from "../src/photo-tod-model.ts";

const clock = (hour: number, auto = false, speed: TimeOfDayState["speed"] = "off"): TimeOfDayState => ({
  hour,
  auto,
  speed,
});

test("the bar shows the sun from 06:00 until 18:00 and the moon otherwise", () => {
  for (const h of [6, 9.5, 12, 17.9]) assert.equal(dayIcon(h), "sun", `${h}`);
  for (const h of [0, 3, 5.99, 18, 21.5, 23.99, 24, -1]) assert.equal(dayIcon(h), "moon", `${h}`);
});

test("the bar label is the engine's own minute", () => {
  assert.equal(hourLabel(21.5), "21:30");
  assert.equal(hourLabel(0), "00:00");
});

test("the bar clock and the photo panel each follow the one engine clock", () => {
  const sent: TodCommand[] = [];
  const bar = new TodControl((c) => sent.push(c));
  const photo = new TodControl((c) => sent.push(c));
  bar.slide(21.5, 1000);
  assert.deepEqual(sent, [{ cmd: "set_time_of_day", hour: 21.5 }]);
  // The photo panel was not dragged, so it follows the engine at once; the bar holds its drag.
  assert.equal(photo.follow(clock(21.5), 12, 1010), 21.5);
  assert.equal(bar.follow(clock(12), 21.5, 1010), null);
  bar.toggleAuto(true);
  assert.deepEqual(sent.at(-1), { cmd: "set_time_of_day", auto: true, speed: "min5" });
  for (const c of sent)
    for (const f of Object.keys(c).filter((k) => k !== "cmd"))
      assert.ok(schema.commands.set_time_of_day.includes(f), `set_time_of_day lacks ${f}`);
});

test("the bar reuses the photo panel's Time of day fields rather than its own control logic", () => {
  const src = readFileSync(new URL("../src/clock.ts", import.meta.url), "utf8");
  assert.ok(src.includes("new TodPanel("));
  assert.ok(!src.includes("new TodControl("));
});
