import assert from "node:assert/strict";
import { test } from "node:test";
import { refusedLine, walkHint } from "../src/walk-hint.ts";

const text = (h: ReturnType<typeof walkHint>) => h.keys.map(([k, l]) => `${k} ${l}`).join(" · ");

test("on foot the hint lists the walk keys, and E only with a train in reach", () => {
  const free = walkHint({ riding: null, boards: null }, false);
  assert.equal(free.line, "Click to look around");
  assert.equal(text(free), "WASD walk · Shift sprint · Space hop · P photo");
  const near = walkHint({ riding: null, boards: "train" }, true);
  assert.equal(near.line, "Mouse looks around");
  assert.equal(text(near), "E board the train · WASD walk · Shift sprint · Space hop · P photo");
  assert.deepEqual(walkHint(undefined, false), free, "before the first state");
});

test("riding, only the keys that act are listed", () => {
  assert.equal(text(walkHint({ riding: "train", boards: null }, true)), "E get off · P photo");
});

test("a refused getting off says why in place of the look line", () => {
  const h = walkHint({ riding: "train", boards: null }, true, refusedLine("viaduct"));
  assert.equal(h.line, "No getting off on a viaduct");
  assert.equal(text(h), "E get off · P photo");
  for (const r of ["tunnel", "bridge", "no_room"]) assert.ok(refusedLine(r), r);
  assert.equal(refusedLine("nothing_in_reach"), null, "E with no train near says nothing");
});
