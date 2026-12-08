// Asserts the day/night capture (make shots-day-night) keeps the night readable (P5 spec: dim but
// never black). Each run's night frame must have a mean luma of at least NIGHT_FLOOR of the same
// run's dusk frame, read from the last attempt in its -shots.json (scripts/shots/piece.py records
// each frame's `luma`). Usage: node check.mjs <out dir>
import { readFileSync } from "node:fs";
import { join } from "node:path";

const NIGHT_FLOOR = 0.6;
const dir = process.argv[2] ?? "docs/checkpoints/day-night";
const pairs = [
  ["day-night-shots.json", "tod-dusk", "tod-night"],
  ["day-night-kit-shots.json", "kit-tod-dusk", "kit-tod-night"],
];
let ok = true;
for (const [report, dusk, night] of pairs) {
  const frames = JSON.parse(readFileSync(join(dir, report), "utf8")).attempts.at(-1).frames;
  const [d, n] = [frames[dusk]?.luma, frames[night]?.luma];
  const floor = d * NIGHT_FLOOR;
  const pass = Number.isFinite(d) && Number.isFinite(n) && n >= floor;
  ok &&= pass;
  console.log(`${pass ? "ok" : "FAIL"} ${night} luma ${n} vs floor ${floor?.toFixed(4)} (${NIGHT_FLOOR} of ${dusk} ${d})`);
}
process.exit(ok ? 0 : 1);
