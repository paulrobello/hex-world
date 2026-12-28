// The Season fields: every option is one the engine parses, and the fields sit in the weather popover.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import schema from "../src/bridge-schema.json" with { type: "json" };
import { SEASON_LENGTHS, SEASONS } from "../src/season-model.ts";

const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), "utf8");

test("the season fields offer the four seasons in order and three lengths", () => {
  assert.deepEqual(
    SEASONS.map((s) => s.value),
    ["spring", "summer", "autumn", "winter"],
  );
  assert.equal(SEASON_LENGTHS.length, 3);
});

test("set_season carries the fields the panel sends", () => {
  for (const f of ["season", "turn", "auto", "length"]) assert.ok(schema.commands.set_season.includes(f), f);
  assert.ok(src("weather.ts").includes("new SeasonPanel("));
});
