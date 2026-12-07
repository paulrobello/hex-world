// The photo panel's Time of day controls: what the slider, the Auto switch and the speed send, how
// the hour reads, and when the slider follows the engine's clock without fighting a drag.
import assert from "node:assert/strict";
import { test } from "node:test";
import type { TimeOfDayState } from "../src/bridge.ts";
import schema from "../src/bridge-schema.json" with { type: "json" };
import {
  HOLD_MS,
  HOUR_MAX,
  HOUR_STEP,
  hourLabel,
  hourSlider,
  SPEEDS,
  sliderHour,
  type TodCommand,
  TodControl,
} from "../src/photo-tod-model.ts";

const cmd = "set_time_of_day";

function control() {
  const sent: TodCommand[] = [];
  return { c: new TodControl((p) => sent.push(p)), sent };
}

const clock = (hour: number, auto = true, speed: TimeOfDayState["speed"] = "min5"): TimeOfDayState => ({
  hour,
  auto,
  speed,
});

test("the controls match the bridge contract", () => {
  assert.deepEqual(SPEEDS.map((s) => s.value).sort(), [...schema.enums.day_speed].sort());
  assert.equal(SPEEDS[0]?.value, "off");
  for (const f of ["hour", "auto", "speed"]) {
    assert.ok(schema.commands.set_time_of_day.includes(f), `set_time_of_day lacks ${f}`);
    assert.ok(schema.state.time_of_day.includes(f), `time_of_day state lacks ${f}`);
  }
  assert.deepEqual(
    SPEEDS.map((s) => s.text),
    ["Off", "1 min", "5 min", "20 min"],
  );
});

test("slider sends set_time_of_day with the hour", () => {
  const { c, sent } = control();
  c.slide(18.5, 0);
  c.slide(HOUR_MAX, 10);
  assert.deepEqual(
    sent,
    [
      { cmd, hour: 18.5 },
      { cmd, hour: 0 },
    ],
    "the right end is midnight, sent as 0",
  );
});

test("auto toggle sends auto true and false, and nothing else", () => {
  const { c, sent } = control();
  c.engine(clock(12, false, "min1"));
  c.toggleAuto(true);
  c.toggleAuto(false);
  assert.deepEqual(sent, [
    { cmd, auto: true },
    { cmd, auto: false },
  ]);
});

test("turning Auto on while the day length is Off also picks a running speed", () => {
  const { c, sent } = control();
  c.engine(clock(12, false, "off"));
  c.toggleAuto(true);
  assert.deepEqual(sent, [{ cmd, auto: true, speed: "min5" }]);
});

test("turning Auto on keeps a day length the player already chose", () => {
  const { c, sent } = control();
  c.engine(clock(12, false, "min20"));
  c.toggleAuto(true);
  assert.deepEqual(sent, [{ cmd, auto: true }]);
});

test("speed select sends the chosen speed", () => {
  const { c, sent } = control();
  c.pickSpeed("min20");
  c.pickSpeed("off");
  assert.deepEqual(sent, [
    { cmd, speed: "min20" },
    { cmd, speed: "off" },
  ]);
});

test("label formats noon, midnight and 23:59, and hour 24 never displays", () => {
  assert.equal(hourLabel(12), "12:00");
  assert.equal(hourLabel(0), "00:00");
  assert.equal(hourLabel(24), "00:00");
  assert.equal(hourLabel(23.999), "23:59");
  assert.equal(hourLabel(23.99), "23:59");
  assert.equal(hourLabel(6.5), "06:30");
  assert.equal(hourLabel(7.3), "07:18", "float noise never drops a minute");
  assert.equal(hourLabel(25.25), "01:15", "hours wrap like the engine's");
  assert.equal(hourLabel(-1), "23:00");
  for (let v = 0; v <= HOUR_MAX; v += HOUR_STEP) assert.doesNotMatch(hourLabel(v), /^24/);
});

test("slider positions and hours map onto each other on the 0.1 step", () => {
  assert.equal(hourSlider(12), 12);
  assert.equal(hourSlider(13.46), 13.5);
  assert.equal(sliderHour(24), 0);
  assert.equal(sliderHour(6.1), 6.1);
  assert.ok(hourSlider(23.99) <= HOUR_MAX);
});

test("slider follows the engine hour while auto runs", () => {
  const { c } = control();
  assert.equal(c.follow(clock(12), 12, 0), null, "already shown");
  assert.equal(c.follow(clock(12.03), 12, 0), null, "inside half a step");
  assert.equal(c.follow(clock(12.4), 12, 0), 12.4);
  assert.equal(c.follow(clock(0.01), 24, 0), null, "the right end shows midnight already");
  assert.equal(c.follow(clock(23.98), 0, 0), null, "and so does the left end");
});

test("slider does not fight the user while they drag it, nor just after", () => {
  const { c } = control();
  c.grab();
  c.slide(6, 100);
  assert.equal(c.follow(clock(14), 6, 5000), null, "held while the pointer is down");
  c.release(5000);
  assert.equal(c.follow(clock(14), 6, 5000 + HOLD_MS - 1), null, "held until the command lands");
  assert.equal(c.follow(clock(6.2), 6, 5000 + HOLD_MS), 6.2, "then follows the engine again");
});

test("a keyboard step holds the slider until the engine catches up", () => {
  const { c } = control();
  c.slide(12.1, 1000);
  assert.equal(c.follow(clock(12), 12.1, 1000 + 16), null);
  assert.equal(c.follow(clock(12.1), 12.1, 1000 + HOLD_MS), null);
});

test("auto and speed follow the engine only when the engine's value changes", () => {
  const { c } = control();
  assert.deepEqual(c.engine(clock(12, false, "off")), { auto: false, speed: "off" }, "the first state applies");
  assert.deepEqual(c.engine(clock(12.5, false, "off")), {}, "unchanged: the local switch is left alone");
  assert.deepEqual(c.engine(clock(12.5, true, "off")), { auto: true });
  assert.deepEqual(c.engine(clock(12.5, true, "min1")), { speed: "min1" });
  c.reset();
  assert.deepEqual(c.engine(clock(12.5, true, "min1")), { auto: true, speed: "min1" }, "entering pulls again");
});
