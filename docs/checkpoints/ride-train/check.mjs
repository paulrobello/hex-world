// Reads the ride-train state dumps back: each shot is of the ride its name says (which vehicle, on
// what track, which refusal), and riding, the walker stands under the eye. Run by
// `make shots-ride-train` after the captures: node docs/checkpoints/ride-train/check.mjs <out dir>
import { readFileSync } from "node:fs";

const out = process.argv[2];
let failures = 0;
const check = (ok, what) => {
  if (!ok) failures++;
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const at = (name) => JSON.parse(readFileSync(`${out}/${name}.json`, "utf8")).walk;

// Vehicle ids are train id x 4 + place: 0 is train 0's engine, 6 the brake third at train 1's tail.
const ENGINE = 0;
const TAIL = 6;
const riding = {
  "ride-station": [ENGINE, /^rail_station$/],
  "ride-station-right": [ENGINE, /^rail_station$/],
  "ride-bend-3": [ENGINE, /^rail_bend_60$/],
  "ride-open": [ENGINE, /^rail_straight$/],
  "ride-open-right": [ENGINE, /^rail_straight$/],
  "ride-dusk": [ENGINE, /./],
  "ride-night": [ENGINE, /./],
  "ride-veranda-station": [TAIL, /^rail_station$/],
  "ride-veranda-platform": [TAIL, /^rail_station$/],
  "ride-veranda-open": [TAIL, /^rail_/],
  "ride-veranda-bend": [TAIL, /^rail_bend_60$/],
  "ride-boarded": [ENGINE, /^rail_straight$/],
  "ride-viaduct-engine": [ENGINE, /^rail_viaduct_l2$/],
  "ride-viaduct-right": [ENGINE, /^rail_viaduct_l2$/],
  "ride-viaduct-refused": [ENGINE, /^rail_viaduct_l2$/, "viaduct"],
  "ride-veranda-viaduct": [TAIL, /^rail_viaduct_l2$/],
  "ride-tunnel-mouth": [TAIL, /^rail_tunnel_portal$/],
  "ride-tunnel-veranda": [TAIL, /^meadow$/],
  "ride-tunnel-refused": [TAIL, /^meadow$/, "tunnel"],
  // A refusal is kept until the next boarding or getting off.
  "ride-tunnel-end": [TAIL, /./, "tunnel"],
  "ride-tunnel-engine-mouth": [ENGINE, /^rail_/],
  "ride-tunnel-engine-under": [ENGINE, /^rail_tunnel_portal$/],
  "ride-tunnel-engine": [ENGINE, /^meadow$/],
};
for (const [name, [vehicle, tile, refused = null]] of Object.entries(riding)) {
  const w = at(name);
  check(
    w.riding === "train" && w.vehicle === vehicle && w.train === Math.floor(vehicle / 4) && tile.test(w.tile ?? ""),
    `${name}: riding vehicle ${w.vehicle} on ${w.tile}`,
  );
  check(w.ride_refused === refused, `${name}: refusal ${w.ride_refused}`);
  check(Math.abs(w.eye[1] - w.feet[1] - 1.7) < 0.002, `${name}: the feet are under the eye`);
}
for (const [name, boards] of [["ride-platform", ENGINE], ["ride-boarding-moving", ENGINE], ["ride-line", TAIL]]) {
  const w = at(name);
  check(w.riding === null && w.boards === "train" && w.boards_vehicle === boards, `${name}: E would board vehicle ${w.boards_vehicle}`);
}
for (const [name, y] of [["ride-off-platform", 1.38], ["ride-off-hill", 8]]) {
  const w = at(name);
  check(w.riding === null && Math.abs(w.feet[1] - y) < 0.35, `${name}: on foot at ${w.feet[1]} m on ${w.tile}`);
}
// The look holds its angle to the engine end while the bend turns the vehicle.
const strip = [...Array(8).keys()].map((i) => at(`ride-bend-${i}`));
const turned = Math.abs(((strip[7].heading - strip[0].heading + 540) % 360) - 180);
check(turned > 30, `the bend turns the view ${turned.toFixed(1)} degrees over the strip`);
if (failures) {
  console.error(`ride-train: ${failures} checks failed`);
  process.exit(1);
}
