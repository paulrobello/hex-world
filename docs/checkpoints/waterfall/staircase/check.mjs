// Asserts the waterfall staircase capture (make shots-waterfall-staircase): the overview camera,
// the whole mixed world plus the three-fall staircase in frame, stays inside the 500-draw overview
// budget (PRD §10; owner WF-Q7 O2, 2026-12-03). Draws are summed over every pass and cascade,
// as docs/checkpoints/scatter/check.mjs counts them. Usage: node check.mjs <out dir>
import { readFileSync } from "node:fs";
import { join } from "node:path";

const BUDGET = 500;
const dir = process.argv[2] ?? "docs/checkpoints/waterfall/staircase";
const dump = JSON.parse(readFileSync(join(dir, "waterfall-staircase-overview-state.json"), "utf8"));
const passes = dump.diag?.passes ?? [];
const draws = passes.reduce((n, p) => n + p.multidraw_sets + p.batchable_bins + p.unbatchable + p.non_mesh, 0);
const byPass = passes.map((p) => `${p.view}/${p.phase}:${p.multidraw_sets}+${p.batchable_bins}+${p.unbatchable}+${p.non_mesh}`);
const ok = passes.length > 0 && draws <= BUDGET;
console.log(`${ok ? "ok" : "FAIL"} waterfall staircase overview: ${draws} draws over every pass and cascade, budget ${BUDGET} ${JSON.stringify(byPass)}`);
process.exit(ok ? 0 : 1);
