// Asserts the scatter checkpoint's state dumps (make shots-scatter): every pack landed before the
// shots, each pine forest, oak tile, meadow and straight road scatters its planned count (the density per 100 m²
// of cap times 665 m²) and draws all of it, the river straight draws 0 to 4 bank props (owner 2026-10-26),
// nothing else scatters, only the oak tiles roost (12
// each), the rising forest scatters, bulldoze takes its scatter and undo brings back the same
// counts, and the 20-tile world's overview camera stays inside the 500-draw budget (owner A2 Q1,
// 2026-10-21: close cameras are tracked, not gated). The mixed world (scatter-mixed.json: the
// beach-dressing mouth world's rivers, mouths, beaches and ocean plus forest, oak, meadow and road,
// 34 tiles drawing all 57 scatter pieces) is owner A24 Q5's 500-draw case: its overview camera,
// every tile in frame, is gated at 500 draws (scatter-gate card criterion 2, 2026-10-27). History:
// 548 on 2026-10-26, 452 after the per-cell cascade skip, 464 with B3's lily pads and reed beds,
// 487 with B1's boulders and outcrop and the two tiles owner A30 Q4 added so every piece draws, 485
// after the owner's seven-fold cut of their densities (2026-10-27, every piece still drawing), and
// 389 with shared scatter materials (owner A34 Q3, docs/perf/shared-scatter/: the variant families
// draw as one where merging pays, 485 with `--kit_ablate shared`). The same world with two farms
// (scatter-mixed-farms.json) is gated at 500 too (shared-scatter card criterion 2). Scatter
// (mesh, material) pairs are tracked, not gated (A24 Q5, replacing A2 Q2's 60 per LOD and 180 in all).
import { readFileSync } from "node:fs";
import { join } from "node:path";

const dir = process.argv[2] ?? "docs/checkpoints/scatter";
const read = (name) => JSON.parse(readFileSync(join(dir, `${name}.json`), "utf8"));
let failed = 0;
const check = (ok, what, got) => {
  console.log(`${ok ? "ok  " : "FAIL"} ${what}: ${JSON.stringify(got)}`);
  if (!ok) failed++;
};
const CAP = 1.5 * Math.sqrt(3) * 16 * 16;
const DENSITY = {
  forest: { tree_forest: 3.0, rock_small: 0.2, boulder_granite: 0.06, outcrop_granite: 0.03 },
  oak: { rock_small: 0.5, wildflower_clump: 0.9, boulder_granite: 0.045 },
  meadow: { wildflower_clump: 4.0, rock_small: 0.3, boulder_granite: 0.06, outcrop_granite: 0.03 },
  road_straight: { wildflower_single: 3.0 },
};
// Capped tiles: a seeded 0 to cap of their placed pieces (scatter.rs RIVER_MAX), each drawn.
const CAPPED = { river_straight: 4 };
const key = (t) => `${t.q},${t.r}`;

const placed = read("scatter-01-placed");
const s = placed.scatter;
check(placed.tiles === 19, "19 tiles placed (refused placements would be missing)", placed.tiles);
check(Object.values(placed.packs).every((v) => v === "ready"), "every pack ready", placed.packs);
check((placed.pack_waiting ?? []).length === 0 && s.waiting.length === 0, "no tile waits on a pack or its ground", { packs: placed.pack_waiting, scatter: s.waiting });
const scattering = placed.play.tiles.filter((t) => t.tile in DENSITY || (t.tile in CAPPED && s.tiles.some((x) => key(x) === key(t)))).map(key).sort();
check(JSON.stringify(s.tiles.map(key).sort()) === JSON.stringify(scattering), "exactly the pine forests, oak tiles, meadows, straight roads and river straights with bank props scatter", s.tiles.map((t) => `${t.tile}@${key(t)}`));
for (const t of s.tiles.filter((x) => x.tile in CAPPED)) {
  const n = Object.values(t.placed).reduce((a, b) => a + b, 0);
  const ok = n <= CAPPED[t.tile] && Object.keys(t.placed).every((p) => t.planned[p] === t.placed[p] && t.placed[p] === t.drawn[p]);
  check(ok, `${t.tile}@${key(t)} draws 0 to ${CAPPED[t.tile]} bank props, planned = placed = drawn`, [n, t.placed, t.drawn]);
}
for (const t of s.tiles.filter((x) => x.tile in DENSITY)) {
  for (const [piece, d] of Object.entries(DENSITY[t.tile])) {
    const want = (d * CAP) / 100;
    const ok = t.planned[piece] === t.placed[piece] && t.placed[piece] === t.drawn[piece] && Math.abs(t.placed[piece] - want) < 1;
    check(ok, `${t.tile}@${key(t)} ${piece} planned = placed = drawn ≈ ${want.toFixed(2)}`, [t.planned[piece], t.placed[piece], t.drawn[piece]]);
  }
}
const oaks = s.tiles.filter((t) => t.tile === "oak").length;
check(oaks === 2 && placed.boids.roosts === 12 * oaks, `12 roosts on each of ${oaks} oak tiles, none on the pine forests`, placed.boids.roosts);

const rising = read("scatter-06-rise-props");
const r = rising.play.rising.find((x) => x.q === 1 && x.r === 2);
check(r?.stage === "props", "the new forest is in its props stage at the rise shot", rising.play.rising);
const risingRow = rising.scatter.tiles.find((t) => t.q === 1 && t.r === 2);
check(risingRow?.drawn.tree_forest === 20, "the rising forest draws its spruces", risingRow);

const gone = read("scatter-08-bulldozed").scatter.tiles.find((t) => t.q === 1 && t.r === 2);
check(gone === undefined, "bulldoze takes the forest's scatter", gone);
const back = read("scatter-09-undo").scatter.tiles.find((t) => t.q === 1 && t.r === 2);
check(JSON.stringify(back) === JSON.stringify(risingRow), "undo brings back the same scatter", back);

const world = read("scatter-10-world");
check(world.tiles === 20, "the 20-tile world", world.tiles);
const census = (dump) => {
  const passes = dump.diag?.passes ?? [];
  const draws = passes.reduce((n, p) => n + p.multidraw_sets + p.batchable_bins + p.unbatchable + p.non_mesh, 0);
  return { passes, draws, by_pass: passes.map((p) => `${p.view}/${p.phase}:${p.multidraw_sets}+${p.batchable_bins}+${p.unbatchable}+${p.non_mesh}`) };
};
const overview = census(world);
check(overview.passes.length > 0 && overview.draws <= 500, "overview camera: draw calls over every pass and cascade within 500 (PRD §10)", { draws: overview.draws, passes: overview.by_pass });
// The close cameras are dumped after the overview, once the pass census is sampled (it is not
// during the first 600-frame window), at the scatter-02 and scatter-03 still cameras.
for (const name of ["scatter-10-forest-cluster", "scatter-10-meadow"]) {
  const c = census(read(name));
  console.log(`track ${name.replace("scatter-10-", "")} camera: ${c.draws} draws over every pass and cascade (tracked, not gated) ${JSON.stringify(c.by_pass)}`);
}
const trackPairs = (name, dump) =>
  console.log(`track ${name}: ${dump.scatter.mesh_material_pairs} scatter (mesh, material) pairs over all LODs, ${JSON.stringify(dump.scatter.mesh_material_pairs_by_lod)} per LOD (tracked, not gated)`);
trackPairs("20-tile world", world);
const reduced = read("scatter-11-reduced");
const cut = reduced.scatter.tiles.find((t) => t.q === 1 && t.r === 2);
check(reduced.play.reduced_motion === true && reduced.play.rising.length === 0, "reduced motion: the undone forest is at rest at once", { reduced: reduced.play.reduced_motion, rising: reduced.play.rising });
check(JSON.stringify(cut) === JSON.stringify(risingRow) && cut.drawn.tree_forest === cut.planned.tree_forest, "reduced motion: its scatter is drawn in full straight away", cut);
// scatter-stream.json, run with HEXW_PACK_HOLD_FRAMES=120: the streamed packs are held, so the new
// forest waits on its ground (forest_base) and the start meadow's cap is bare until props lands.
const held = read("scatter-stream-1-held").scatter;
const heldMeadow = held.tiles.find((t) => t.q === 0 && t.r === 0);
check(held.waiting.some((t) => t.q === 1 && t.r === 0) && !held.tiles.some((t) => t.q === 1 && t.r === 0), "held: the forest shows its placeholder, its scatter waits on the forest pack", held.waiting);
check(heldMeadow && heldMeadow.drawn.wildflower_clump === 0 && heldMeadow.planned.wildflower_clump > 0, "held: the meadow's flowers wait on the props pack", heldMeadow);
const landed = read("scatter-stream-2-landed");
const landedRows = landed.scatter.tiles;
check(Object.values(landed.packs).every((v) => v === "ready") && landed.scatter.waiting.length === 0 && landedRows.length === 2 &&
  landedRows.every((t) => Object.keys(t.planned).every((p) => t.drawn[p] === t.planned[p])), "landed: both tiles draw their whole scatter", landedRows);
check(JSON.stringify(landedRows.find((t) => t.q === 0 && t.r === 0).planned) === JSON.stringify(heldMeadow.planned), "landed: the meadow's layout did not change when its pieces arrived", heldMeadow.planned);
// scatter-mixed.json: the mixed river, beach and ocean world (owner A24 Q5). Every scatter piece
// and variant draws: the forest at 1,-3 keeps log_fallen_c and the beach at -4,1 beach_driftwood
// (owner A30 Q4, 2026-10-27; their seed-1 layouts pick those variants). Its overview camera (every
// tile in frame) is gated at 500 draws; the same world from the 20-tile world's overview pose (a
// corner cropped) is tracked beside it, the difference being whether the farthest shadow cascade
// takes the scatter.
const PIECES = [
  ...["beach_driftwood", "beach_dunegrass", "beach_pebbles", "tree_forest", "tree_oak", "fern_clump", "log_fallen", "rock_small",
    "wildflower_clump", "bush_verge", "river_stones", "shrub_forest", "sapling_spruce"].flatMap((p) => [p, `${p}_b`, `${p}_c`]),
  ..."abcde".split("").map((v) => (v === "a" ? "wildflower_single" : `wildflower_single_${v}`)),
  "river_reeds", "river_reeds_b", "seabed_rock", "seabed_pebbles",
  // Water props (owner A26, 2026-10-27): at seed 1 the bend at -3,2 keeps lily_cluster, the spring
  // at -4,3 lily_cluster_c, and the bend at 0,3 lily_cluster_b and reed_bed.
  "lily_cluster", "lily_cluster_b", "lily_cluster_c", "reed_bed",
  "boulder_granite", "boulder_granite_b", "boulder_granite_c", "boulder_granite_d", "outcrop_granite",
];
const mixed = read("scatter-mixed-world");
const mixedTiles = [...new Set(mixed.play.tiles.map((t) => t.tile))].sort();
check(mixed.tiles === 34, "the 34-tile mixed world (refused placements would be missing)", mixed.tiles);
check(["beach", "forest", "meadow", "oak", "ocean", "river_straight", "road_straight"].every((t) => mixedTiles.includes(t)), "river, beach, ocean, forest, oak, meadow and road tiles", mixedTiles);
check(Object.values(mixed.packs).every((v) => v === "ready") && mixed.scatter.waiting.length === 0, "mixed: every pack ready, no tile waits", mixed.packs);
const missing = PIECES.filter((p) => !(mixed.scatter.drawn_by_piece[p] > 0));
check(missing.length === 0, `mixed: all ${PIECES.length} scatter pieces draw (bank props, beach dressing, seabed, land scatter)`, missing.length ? { missing } : mixed.scatter.drawn_by_piece);
const mixedOverview = census(mixed);
check(mixedOverview.passes.length > 0, "mixed overview camera: the pass census is sampled", mixedOverview.passes.length);
const budget = (draws) => (draws <= 500 ? "within the 500 budget" : `OVER the 500 budget by ${draws - 500}`);
check(mixedOverview.draws <= 500, "mixed overview camera (every tile in frame): draw calls over every pass and cascade within 500 (PRD §10)", { draws: mixedOverview.draws, passes: mixedOverview.by_pass });
// scatter-mixed-farms.json (make_mixed_farms.py): the mixed world with two farms, so the water,
// coast and farm scatter, B1's boulders, B2's walls and hedges and B3's water props share one
// overview. Gated at 500 draws (owner A34 Q3, shared-scatter card criterion 2).
const farms = read("scatter-mixed-farms-world");
const farmsTiles = farms.play.tiles.filter((t) => t.tile === "farm").length;
check(farms.tiles === mixed.tiles + 2 && farmsTiles >= 2, `the mixed world plus two farms (${mixed.tiles + 2} tiles)`, { tiles: farms.tiles, farms: farmsTiles });
check(Object.values(farms.packs).every((v) => v === "ready") && farms.scatter.waiting.length === 0, "mixed farms: every pack ready, no tile waits", farms.packs);
// B2's boundaries draw once the kit has them (the manifest names the pieces).
const farmPieces = Object.keys(farms.diag?.kit_draws?.by_piece ?? {}).join("+");
const kitHasB2 = /"wall_run"/.test(readFileSync(join(dir, "../../../assets/kit/manifest.json"), "utf8"));
if (kitHasB2) {
  check(/(^|\+)(wall|hedge)_/.test(farmPieces), "mixed farms: field boundaries draw (B2; at seed 1 these two farms take walls only)", farmPieces.match(/(wall|hedge)_[a-z_]+/g));
} else {
  console.log("track mixed farms: the kit has no B2 walls or hedges yet");
}
const farmsOverview = census(farms);
check(farmsOverview.passes.length > 0 && farmsOverview.draws <= 500, "mixed farms overview camera (every tile in frame): draw calls over every pass and cascade within 500 (PRD §10)", { draws: farmsOverview.draws, passes: farmsOverview.by_pass });
const mixed20 = census(read("scatter-mixed-20tile-camera"));
console.log(`track mixed world from the 20-tile overview pose: ${mixed20.draws} draws, ${budget(mixed20.draws)} ${JSON.stringify(mixed20.by_pass)}`);
trackPairs("mixed world", mixed);
const sum = (rows, fam) => rows.reduce((n, t) => n + Object.entries(t.drawn).filter(([p]) => p.startsWith(fam)).reduce((a, [, v]) => a + v, 0), 0);
for (const [what, rows] of [
  ["river family tiles", mixed.scatter.tiles.filter((t) => t.tile.startsWith("river_") && !t.tile.startsWith("river_mouth"))],
  ["river mouths", mixed.scatter.tiles.filter((t) => t.tile.startsWith("river_mouth"))],
]) {
  console.log(`track mixed ${what}: ${sum(rows, "river_reeds")} reed props, ${sum(rows, "river_stones")} stone clusters on ${rows.length} tiles`);
}
console.log(`scatter: ${world.scatter.drawn} instances (${JSON.stringify(world.scatter.drawn_by_piece)}), ${world.scatter.entities} entities`);

if (failed) {
  console.error(`${failed} check(s) failed`);
  process.exit(1);
}
