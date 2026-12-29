import assert from "node:assert/strict";
import { test } from "node:test";
import type { DrivingState, JunctionAhead, SteeredBoat, WalkState } from "../src/bridge.ts";
import { lostLine, refusedLine, walkHint } from "../src/walk-hint.ts";

const text = (h: ReturnType<typeof walkHint>) => h.keys.map(([k, l]) => `${k} ${l}`).join(" · ");
const at = (w: Partial<WalkState>) => ({
  riding: null,
  boards: null,
  driving: null,
  boards_boat: null,
  boat: null,
  ...w,
});
const CAR: DrivingState = {
  speed: 0,
  reversing: false,
  turning: false,
  throttle: 0,
  brake: 0,
  getting_out: false,
  limit: "none",
  road_end: null,
  in_tunnel: false,
  junctions: [],
  wish: null,
};
const drive = (d: Partial<DrivingState>, refused: string | null = null) =>
  walkHint(at({ riding: "car", driving: { ...CAR, ...d } }), true, refused);

test("on foot the hint lists the walk keys, and E only with something in reach", () => {
  const free = walkHint(at({}), false);
  assert.equal(free.line, "Click to look around");
  assert.equal(text(free), "WASD walk · Shift sprint · Space hop · P photo");
  const near = walkHint(at({ boards: "train" }), true);
  assert.equal(near.line, "Mouse looks around");
  assert.equal(text(near), "E board the train · WASD walk · Shift sprint · Space hop · P photo");
  assert.ok(text(walkHint(at({ boards: "car" }), true)).startsWith("E drive a car · WASD walk"));
  assert.deepEqual(walkHint(undefined, false), free, "before the first state");
});

test("riding, only the keys that act are listed", () => {
  assert.equal(text(walkHint(at({ riding: "train" }), true)), "E get off · P photo");
});

test("a refused getting off says why in place of the look line", () => {
  const h = walkHint(at({ riding: "train" }), true, refusedLine("viaduct", "train"));
  assert.equal(h.line, "No getting off on a viaduct");
  assert.equal(text(h), "E get off · P photo");
  for (const r of ["tunnel", "bridge", "no_room"]) assert.ok(refusedLine(r, "train"), r);
});

const J = { distance: 30, exits: ["left", "right"], chosen: "right", locked: false } satisfies JunctionAhead;

test("driving, the hint has the driving keys and the exits the car will take", () => {
  assert.equal(drive({}).line, "Mouse looks around");
  assert.equal(text(drive({})), "W go · S brake · A D pick exit · R turn round · C paint · E get out · P photo");
  assert.equal(drive({ junctions: [J] }).line, "Right at the next junction");
  assert.equal(drive({ wish: "left" }).line, "Left at the next junction");
  const near = { ...J, distance: 12, locked: true };
  assert.equal(drive({ junctions: [near] }).line, "Right at this junction");
  assert.equal(drive({ junctions: [near, { ...J, chosen: "straight" }] }).line, "Right here, then straight on");
  assert.equal(drive({ junctions: [near], wish: "left" }).line, "Right here, then left");
  const moved = { junctions: [{ ...J, distance: 29 }], speed: 8 };
  assert.deepEqual(drive({ junctions: [J] }), drive(moved), "no live numbers");
});

test("driving with the pointer free, the hint still says how to look round", () => {
  const free = (d: Partial<DrivingState>) => walkHint(at({ riding: "car", driving: { ...CAR, ...d } }), false).line;
  assert.equal(free({}), "Click to look around");
  assert.equal(free({ junctions: [J] }), "Right at the next junction · click to look around");
  assert.equal(free({ limit: "road_end", junctions: [J] }), "The road ends here, R turns round");
});

test("driving, the hint says what holds the car only where that helps", () => {
  const junctions = [J];
  assert.equal(drive({ limit: "crossing", junctions }).line, "Waiting for the level crossing");
  assert.equal(drive({ limit: "zebra" }).line, "Waiting for people to cross");
  assert.equal(drive({ limit: "leaving_crossing" }).line, "Clearing the level crossing");
  assert.equal(drive({ limit: "road_end" }).line, "The road ends here, R turns round");
  assert.equal(drive({ turning: true, limit: "road_end" }).line, "Turning round");
  assert.equal(drive({ getting_out: true, junctions }).line, "Stopping to let you out");
  for (const limit of ["none", "bend", "traffic"] as const)
    assert.equal(drive({ limit, junctions }).line, "Right at the next junction", limit);
  const no = refusedLine("no_room", "car");
  assert.equal(drive({ limit: "crossing" }, no).line, "No room to get out here");
});

test("in a boat the hint has the helm keys and what stops it", () => {
  const boat = (b: Partial<SteeredBoat>, refused: string | null = null) =>
    walkHint(
      at({ riding: "boat", boat: { kind: "rowing", speed: 1, ahead: 1, turn: 0, stop: null, ...b } }),
      true,
      refused,
    );
  assert.equal(text(boat({})), "W row · S back · A D turn · E go ashore · P photo");
  assert.ok(text(boat({ kind: "sailing" })).startsWith("W sail · "));
  assert.equal(boat({}).line, "Mouse looks around");
  assert.equal(boat({ stop: "bridge" }).line, "The bridge is too low for the boat");
  assert.equal(boat({ stop: "bridge", ahead: 0 }).line, "Mouse looks around");
  assert.equal(boat({ stop: "shore" }).line, "Mouse looks around");
  assert.equal(boat({ stop: "edge" }, refusedLine("no_shore", "boat")).line, "No shore in reach to step onto");
  assert.equal(text(boat({ kind: "ship" })), "W ahead · S astern · A D turn · H horn · E go ashore · P photo");
  assert.ok(refusedLine("no_shore_ship", "boat"));
  const near = (boards_boat: "rowing" | "sailing" | "ship") =>
    text(walkHint(at({ boards: "boat", boards_boat }), true));
  assert.ok(near("rowing").startsWith("E row a boat · WASD walk"));
  assert.ok(near("sailing").startsWith("E sail a boat · WASD walk"));
  assert.ok(near("ship").startsWith("E board the ship · WASD walk"));
});

test("refusals are worded for where the player is", () => {
  assert.equal(refusedLine("crossing", null), "No car here, too close to a crossing");
  assert.equal(refusedLine("crossing", "car"), "No getting out on a crossing");
  for (const r of ["road_busy", "forecourt", "loading"]) assert.ok(refusedLine(r, null), r);
  for (const r of ["turning", "tunnel", "bridge", "no_room"]) assert.ok(refusedLine(r, "car"), r);
  for (const r of ["moving", "no_room", "blocked", "crossing"]) assert.ok(refusedLine(`turn_${r}`, "car"), r);
  assert.equal(refusedLine("nothing_in_reach", null), null, "E with nothing near says nothing");
  for (const l of ["road_gone", "tunnel_gone", "train"] as const) assert.ok(lostLine(l), l);
});
