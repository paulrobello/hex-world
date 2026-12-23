// Reads the drive-car state dumps back: each shot is of the drive its name says, and at the wheel the
// walker stands under the eye. Run by `make shots-drive-car` after the captures:
// node docs/checkpoints/drive-car/check.mjs <out dir>
import { existsSync, readFileSync } from "node:fs";

const out = process.argv[2];
let failures = 0;
const check = (ok, what) => {
  if (!ok) failures++;
  console.log(`${ok ? "ok  " : "FAIL"} ${what}`);
};
const dump = (name) => JSON.parse(readFileSync(`${out}/${name}.json`, "utf8"));
const at = (name) => dump(name).walk;
/** The driver's state, once it is checked to be one. */
const wheel = (name) => {
  const w = at(name);
  check(w.riding === "car" && w.driving && Math.abs(w.eye[1] - w.feet[1] - 1.7) < 0.002, `${name}: at the wheel on ${w.tile}`);
  return { ...w.driving, tile: w.tile, refused: w.ride_refused };
};

check(at("drive-offer").riding === null && at("drive-offer").boards === "car", "drive-offer: E would take a car");
check(wheel("drive-in-car").speed === 0, "drive-in-car: at rest");
for (const p of ["red", "white", "yellow"]) check(at(`drive-paint-${p}`).car_paint === p, `drive-paint-${p}: painted ${p}`);
let d = wheel("drive-road-end");
check(d.limit === "road_end" && d.speed === 0, `drive-road-end: held by ${d.limit}`);
const turn = [...Array(6).keys()].map((i) => at(`drive-turn-${i}`));
check(turn.some((w) => w.driving.turning) && turn.some((w) => w.driving.reversing), "drive-turn: a three-point turn, backing once");
const swung = Math.abs(((at("drive-open").heading - at("drive-road-end").heading + 540) % 360) - 180);
check(Math.abs(swung - 180) < 5, `drive-open: facing the other way (${swung.toFixed(1)} degrees)`);
d = wheel("drive-open");
check(d.speed > 8 && d.tile === "road_straight", `drive-open: ${d.speed} m/s`);
d = wheel("drive-junction");
check(d.junctions[0]?.chosen === "right" && d.junctions[0].distance < 45, `drive-junction: ${JSON.stringify(d.junctions[0])}`);
const turning = at("drive-junction-turn").heading;
check(
  wheel("drive-junction-turn").tile === "road_junction" && turning > 155 && turning < 205,
  `drive-junction-turn: part way round the turn (heading ${turning}, from 150 to 210)`,
);
d = wheel("drive-stopping");
check(d.getting_out && d.brake === 1 && d.speed > 2, `drive-stopping: braking to let the driver out (${d.speed} m/s)`);
for (const name of ["drive-got-out", "drive-walked-away"]) {
  const w = at(name);
  check(w.riding === null && w.driving === null && w.ride_refused === null, `${name}: on foot on ${w.tile}`);
}

const ahead = (name) => {
  const s = dump(name);
  const h = (s.walk.heading * Math.PI) / 180;
  const [x, , z] = s.walk.eye;
  return s.play.car_list.filter((c) => {
    const [dx, dz] = [c.x - x, c.z - z];
    const [f, r] = [dx * Math.sin(h) - dz * Math.cos(h), dx * Math.cos(h) + dz * Math.sin(h)];
    return f > 2 && f < 30 && Math.abs(r) < 2;
  });
};
for (const name of ["drive-following", "drive-following-close"]) {
  const v = wheel(name).speed;
  check(v > 5 && ahead(name).length > 0, `${name}: ${v} m/s with a car ahead in the lane`);
}

d = wheel("drive-crossing-closed");
check(d.limit === "crossing" && d.speed === 0, `drive-crossing-closed: held by ${d.limit}`);
check(dump("drive-crossing-closed").play.closed_crossings.length === 1, "drive-crossing-closed: the crossing is closed");
d = wheel("drive-crossing-train");
const train = dump("drive-crossing-train").play.train_list[0];
check(d.limit === "crossing" && Math.abs(train.x - at("drive-crossing-train").feet[0]) < 14, `drive-crossing-train: the train's front is at x ${train.x}`);
check(wheel("drive-crossing-train-side").limit === "crossing", "drive-crossing-train-side: still held");
check(wheel("drive-crossing-refused").refused === "crossing", "drive-crossing-refused: no getting out on the crossing");
d = wheel("drive-crossing-over");
check(d.speed > 2 && d.tile === "rail_road_crossing", `drive-crossing-over: ${d.speed} m/s on ${d.tile}`);

check(wheel("drive-tunnel-mouth").tile === "road_tunnel_portal", "drive-tunnel-mouth: at the portal");
check(wheel("drive-tunnel-inside").in_tunnel, "drive-tunnel-inside: inside");
d = wheel("drive-tunnel-refused");
check(d.refused === "tunnel", `drive-tunnel-refused: ${d.refused}`);
check(!wheel("drive-tunnel-end").in_tunnel, "drive-tunnel-end: out");
for (const [name, hour] of [["drive-dusk", 18.4], ["drive-night", 22], ["drive-road-end-night", 22]]) {
  wheel(name);
  const t = dump(name).play.time_of_day;
  check(Math.abs(t.hour - hour) < 0.05, `${name}: ${t.hour} h`);
}
check(existsSync(`${out}/README.md`), "the README is beside the stills");
if (failures) {
  console.error(`drive-car: ${failures} checks failed`);
  process.exit(1);
}
