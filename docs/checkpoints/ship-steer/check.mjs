// Reads the ship-steer state dumps back: each shot is of the trip its name says. Run by
// `make shots-ship-steer` after the captures: node docs/checkpoints/ship-steer/check.mjs <out dir>
import { readFileSync } from "node:fs";

const out = process.argv[2];
let failures = 0;
const check = (ok, what) => {
  if (!ok) failures++;
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const dump = (name) => JSON.parse(readFileSync(`${out}/${name}.json`, "utf8"));
const at = (name) => dump(name).walk;
const aboard = (name) => {
  const w = at(name);
  check(w.riding === "boat" && w.boat?.kind === "ship", `${name}: aboard the ship on ${w.tile}`);
  return { ...w.boat, eye: w.eye, heading: w.heading, refused: w.ride_refused };
};
const offered = (name, kind) => {
  const w = at(name);
  check(w.riding === null && w.boards === "boat" && w.boards_boat === kind, `${name}: on foot, E takes the ${w.boards_boat}`);
};

offered("ship-offer", "ship");
offered("ship-turned-away", "sailing");
check(aboard("ship-aboard").speed === 0, "ship-aboard: at rest");
check(dump("ship-aboard").play.boats.ship === null, "ship-aboard: none left at anchor");
for (const n of ["ship-ahead", "ship-deck-down", "ship-aft", "ship-dusk", "ship-night", "ship-winter"]) check(aboard(n).speed === 5.4, `${n}: at full speed`);
check(aboard("ship-no-shore").refused === "no_shore_ship", "ship-no-shore: no going ashore at sea");
check(aboard("ship-turning").turn === -1, "ship-turning: helm hard over");
check(aboard("ship-astern").speed < 0, "ship-astern: going astern");
offered("ship-ashore", "ship");
aboard("ship-again");
offered("ship-beach-dusk", "ship");
offered("ship-beach-night", "ship");
check(dump("ship-anchor-bow").play.boats.ship !== null, "ship-anchor-bow: she lies at anchor");
aboard("ship-photo");
check(aboard("ship-photo-on").speed > 3, "ship-photo-on: steaming on");
check(at("ship-loaded").on === false, "ship-loaded: a load leaves her and walk mode");
offered("ship-winter-beach", "ship");
if (failures) {
  console.error(`ship-steer: ${failures} checks failed`);
  process.exit(1);
}
