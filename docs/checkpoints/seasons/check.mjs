// Asserts the seasons capture (make shots-seasons) changed season without compiling a pipeline
// (P5: a runtime season switch must not stall play the way the pre-1c3d42f tier change did). Read
// from the runs' state dumps (`state().season`, crates/hex-app/src/control.rs `season_json`):
// - before the water world's first change, the season warm-up holds the water's other freeze
//   variant (`season.warm.current`), so the run measures a warmed switch, not a cold one (the
//   play patch has no water, so it has nothing to warm and its switches must add nothing anyway);
// - every season dump reports `season.warm.switch_added` 0: the change into that season created no
//   render pipeline over the 60 frames after it (tier::warm `SWITCH_WINDOW`). Each run starts in
//   summer, so its first `set_season summer` changes nothing: that dump must report no switch yet
//   (`switches` 0, `switch_added` null) instead;
// - winter lays the season's snow (`season.season_snow` > 0) and every other season lays none.
// Usage: node check.mjs <out dir>.
import { readFileSync } from "node:fs";
import { join } from "node:path";

const dir = process.argv[2] ?? "docs/checkpoints/seasons";
let ok = true;
const line = (pass, text) => {
  ok &&= pass;
  console.log(`${pass ? "ok" : "FAIL"} ${text}`);
};
const season = (name) => JSON.parse(readFileSync(join(dir, `${name}.json`), "utf8")).season;

{
  const s = season("season-water-warm-before");
  line(s?.warm?.current === true, `season-water-warm-before: warm.current ${s?.warm?.current} (runs ${s?.warm?.runs})`);
}
const dumps = [
  ...["summer", "spring", "autumn", "winter"].map((n) => [`season-${n}-state`, n]),
  ...["summer", "winter"].map((n) => [`season-water-${n}-state`, n]),
];
for (const [name, want] of dumps) {
  const s = season(name);
  line(s?.name === want, `${name}: season ${s?.name}`);
  if (want === "summer")
    line(s?.warm?.switches === 0 && s?.warm?.switch_added === null,
      `${name}: no switch from the starting summer (switches ${s?.warm?.switches}, switch_added ${s?.warm?.switch_added})`);
  else line(s?.warm?.switch_added === 0, `${name}: switch_added ${s?.warm?.switch_added}`);
  const snowy = (s?.season_snow ?? 0) > 0;
  line(snowy === (want === "winter"), `${name}: season_snow ${s?.season_snow}`);
}
process.exit(ok ? 0 : 1);
