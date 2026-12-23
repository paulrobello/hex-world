import assert from "node:assert/strict";
import { test } from "node:test";
import { CAR_PAINTS } from "../src/bridge.ts";
import { carPaintCommand, storedCarPaint } from "../src/car-paint.ts";

test("a stored paint is read back, anything else is ignored", () => {
  for (const p of CAR_PAINTS) assert.equal(storedCarPaint(p), p);
  for (const bad of [null, "", "tartan", "Blue"]) assert.equal(storedCarPaint(bad), null);
  assert.deepEqual(carPaintCommand("red"), { cmd: "set_car_paint", paint: "red" });
});
