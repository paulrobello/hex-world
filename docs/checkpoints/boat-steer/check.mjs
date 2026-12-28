// Reads the boat-steer state dumps back: each shot is of the trip its name says, and aboard the walker
// stands under the eye. Run by `make shots-boat-steer` after the captures:
// node docs/checkpoints/boat-steer/check.mjs <out dir>
import { readFileSync } from "node:fs";

const out = process.argv[2];
let failures = 0;
const check = (ok, what) => {
  if (!ok) failures++;
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const at = (name) => JSON.parse(readFileSync(`${out}/${name}.json`, "utf8")).walk;
/** The boat's state with the eye and tile, once the walker is checked to be aboard. */
const aboard = (name, kind) => {
  const w = at(name);
  check(w.riding === "boat" && w.boat?.kind === kind && Math.abs(w.eye[1] - w.feet[1] - 1.7) < 0.002, `${name}: aboard a ${kind} boat on ${w.tile}`);
  return { ...w.boat, eye: w.eye, tile: w.tile, heading: w.heading, refused: w.ride_refused };
};
const offered = (name, kind) => {
  const w = at(name);
  check(w.riding === null && w.boat === null && w.boards === "boat" && w.boards_boat === kind, `${name}: on foot, E takes a ${kind} boat`);
};
const row = (name) => aboard(name, "rowing");
const sail = (name) => aboard(name, "sailing");

offered("boat-offer", "rowing");
check(row("boat-aboard").speed === 0, "boat-aboard: at rest");
check(row("boat-row").speed === 2.6, "boat-row: at full speed");
const swung = Math.abs(((row("boat-turned").heading - at("boat-row").heading + 540) % 360) - 180);
check(swung > 170, `boat-turned: facing the other way (${swung.toFixed(1)} degrees)`);
let b = row("boat-bridge");
check(b.stop === "bridge" && b.speed === 0, `boat-bridge: stopped by the ${b.stop}`);
offered("boat-ashore", "rowing");
row("boat-again");

offered("boat-bank", "rowing");
row("boat-bank-aboard");
check(row("boat-mouth").eye[0] > at("boat-bank-aboard").eye[0] + 10, "boat-mouth: down the river");
check(["river_mouth", "ocean"].includes(row("boat-sea").tile), `boat-sea: on ${at("boat-sea").tile}`);

offered("boat-beach", "sailing");
sail("boat-sail-aboard");
check(sail("boat-sail").speed === 4.8, "boat-sail: at full speed");
check(sail("boat-no-shore").refused === "no_shore", "boat-no-shore: no going ashore at sea");
for (const n of ["boat-sail-down", "boat-sail-aft", "boat-tack", "boat-sail-dusk", "boat-sail-night"]) check(sail(n).speed > 4, `${n}: sailing`);

check(row("boat-photo-back").ahead === 0, "boat-photo-back: photo mode let go of the helm");
check(row("boat-photo-on").speed > 1.5, "boat-photo-on: rowing on");
check(at("boat-loaded").on === false && at("boat-loaded").boat === null, "boat-loaded: a load leaves the boat and walk mode");
check(row("boat-winter").speed === 2.6, "boat-winter: rowing on the frozen river");
if (failures) {
  console.error(`boat-steer: ${failures} checks failed`);
  process.exit(1);
}
