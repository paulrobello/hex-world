// Asserts the day/night capture (make shots-day-night) keeps the night readable (P5 spec: dim but
// never black, and never hazed over: owner 2026-12-08). Read from the last attempt in each run's
// -shots.json (scripts/shots/piece.py records every frame's `luma` and `contrast`):
// - luma: each night frame's mean luma is at least NIGHT_FLOOR of the same run's dusk frame;
// - contrast: each night frame's local contrast (`piece.frame_contrast`, block luma deviation over
//   block mean, the void excluded) is at least CONTRAST_FLOOR of the same run's noon frame. Exposure
//   scales out of it, while fog over the frame flattens it: the rejected 2026-12-07 night stills
//   measure 0.45 (play patch) and 0.49 (kit showcase) of their noon frames.
// Usage: node check.mjs <out dir> [report ...]. With no reports it reads the rows' -shots.json in
// <out dir> (a missing one fails); given reports (e.g. `piece.py --measure` over committed stills)
// are merged and every pair whose night frame they hold is checked.
import { readFileSync } from "node:fs";
import { join } from "node:path";

const NIGHT_FLOOR = 0.6;
const CONTRAST_FLOOR = 0.6;
const dir = process.argv[2] ?? "docs/checkpoints/day-night";
// [report, noon, dusk, night]: dusk null skips the luma check (no dusk frame in that run).
const PAIRS = [
  ["day-night-shots.json", "tod-noon", "tod-dusk", "tod-night"],
  ["day-night-kit-shots.json", "kit-tod-noon", "kit-tod-dusk", "kit-tod-night"],
  ["day-night-shots.json", "tod-noon", null, "tod-handover"],
  ["day-night-edit-shots.json", "edit-tod-noon", null, "edit-tod-night"],
  // The hour the owner rejected (2026-12-08, `?tod=21.5`): edit mode stays clear and readable.
  ["day-night-edit-shots.json", "edit-tod-noon", null, "edit-tod-2130"],
];
const only = process.argv.slice(3);
let ok = true;
const line = (pass, text) => {
  ok &&= pass;
  console.log(`${pass ? "ok" : "FAIL"} ${text}`);
};
const merged = Object.assign({}, ...only.map(frames));
for (const [report, noon, dusk, night] of PAIRS) {
  if (only.length && !merged[night]) continue;
  const f = only.length ? merged : frames(join(dir, report));
  if (dusk) {
    const [d, n] = [f[dusk]?.luma, f[night]?.luma];
    const floor = d * NIGHT_FLOOR;
    line(
      Number.isFinite(d) && Number.isFinite(n) && n >= floor,
      `${night} luma ${n} vs floor ${floor?.toFixed(4)} (${NIGHT_FLOOR} of ${dusk} ${d})`,
    );
  }
  const [cd, cn] = [f[noon]?.contrast, f[night]?.contrast];
  const cfloor = cd * CONTRAST_FLOOR;
  line(
    Number.isFinite(cd) && Number.isFinite(cn) && cn >= cfloor,
    `${night} contrast ${cn} vs floor ${cfloor?.toFixed(4)} (${CONTRAST_FLOOR} of ${noon} ${cd}, ratio ${(cn / cd).toFixed(3)})`,
  );
}
process.exit(ok ? 0 : 1);

function frames(file) {
  return JSON.parse(readFileSync(file, "utf8")).attempts.at(-1).frames;
}
