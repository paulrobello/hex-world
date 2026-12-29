# Owner queue, 2026-12-20: frame budget decision

> **Review pages removed (2026-12-27, owner: "cleanup any old artifacts").** The published pages of every answered section below were deleted, so their links no longer open. Still published: the towns pages. The evidence itself is in `docs/checkpoints/`.

Two items for Paul. Each names a recommended option.

- **PQ1. Frame budget at High 1440p (card 01a27662d957, blocked-on human, tag `approval`).** The authorized reference run (Apple M4 Max, hardware Chromium 2560×1440 DPR1, High, 2,066 tiles, grass + moving clouds, host load 10.05–10.12, `target/m4-now.gMDyWDf4/result.json`) reads **16.9 / 17.1 / 12.7 ms p95 sky/close/overview** — 0.3/0.5 ms over the PRD §10 budget of 16.6 ms p95. MiniMac M6 sits further over (about 20–23 ms even clear; MiniMac is a perf host, not the desktop target). About ten reduction experiments on the card were each rejected as insufficient or quality-changing. Options:
  - **O1 (recommended):** accept the reference result as shipped, close the card, reword PRD §10 to the measured numbers. The miss is 2–3% on the reference desktop hardware and the moving-cloud increment itself is +0.5–0.85 ms, inside the card's few-percent estimate.
  - **O2:** authorize a named quality cut to close the 0.3–0.5 ms on the reference (measured candidates: SSAO off −2.0/−1.7 ms close/overview, normal prepass off −0.85 ms, post-stack reduction per `docs/perf/low-camera/`). The owner visual standard gate applies; you pick the cut.
  - **O3:** keep the card open for further engineering rounds.
  - **ANSWER (owner, 2026-12-20): O1 accepted.** PRD §10 now records the reference result, and card 01a27662d957 is closed.
- **PQ2. Cloud card owner review (01a262fd3f48, criteria 1–2 checked today).** The integrated build is verified on 8094 (version 251786808e, shader bytes match). Review at `?scenario=play&tier=high&tod=12&clouds=0.65` (clear is the default). Criterion 3 rides on PQ1; criterion 4 is this review. If PQ1 O1 is accepted, both cards close together.
  - **ANSWER (owner, 2026-12-20): approved** in 8094. Card 01a262fd3f48 is closed.
- **PQ3. Season and weather wind (card 01a13d755d, branch `worktree-agent-aa8fee5b3504efa0c`, not merged).** Season (Spring/Summer/Autumn/Winter, default Summer) and cloud cover now set the wind's direction, gust pace, strength and gust size, easing over about 6 s of game time. Summer under a clear sky is unchanged by construction. The tuning below is the agent's own and needs your call. At clear sky, the direction turn is Spring +0.25 rad, Autumn −0.30 rad and Winter −0.60 rad. Pace, strength and gust are Spring 1.10/1.05/1.10, Autumn 1.20/1.10/1.20 and Winter 1.25/1.15/1.05, with Summer at 1.0 for all three. Full cloud cover adds up to +0.15 rad, ×1.25 pace, ×1.10 strength and ×1.15 gust, and the push is capped at 1.5× summer. **Ordering against PQ2:** once this merges, cloudy scenes pose grass and foliage differently, including the `?clouds=0.65` review start. So it stays unmerged until you have reviewed the cloud look (PQ2) and seen in-engine wind shots from the next GPU window. Options: **O1 (recommended):** accept the table as a starting point and tune by eye from the shots. **O2:** give target values now.
  - **ANSWER (owner, 2026-12-20): O1 accepted.** The table ships as a starting point, to be tuned by eye later.

Filed by the hex-world /dbl session (claude-4086@macdaddy).

## Birds reworked for close range (2026-12-28)

Page https://artifacts.pardev.net/a/01a2c0c8eb4e70e09431327a04e87923. Card `01a2be3f7e0c`. **Answered by the owner on 2026-12-29: "all approved, merge with recomendations", taken as O1 for all.**

- **BCR1.** The gull, goldfinch and starling as reworked, the perched gull on pink legs. O1 approve and merge once the checks pass (recommended) / O2 change something.
- **BCQ1.** The starling's rust breast meets the blue head in a slope, not a hard step. O1 keep the slope (recommended) / O2 bring back the step.
- **BCQ2.** The gull's bill is slimmer at the face. O1 keep (recommended) / O2 the heavier bill.

## Birds, fish, people and tunnels up close (2026-12-28)

Page https://artifacts.pardev.net/a/01a2c04127e577a387f3a191d9980d0c. Card `01a2be3f7e0c`. **Answered by the owner on 2026-12-28: "all approved", taken as O1 for all.**

- **BDR1.** Birds and fish lit by their own shape (they looked see-through on High). O1 approve and merge once the checks pass (recommended) / O2 change something.
- **BDQ1.** Rework the gull, goldfinch and starling for close range: notches, ribbed shading, blocky bodies. O1 rework (recommended) / O2 leave.
- **BDQ2.** Legs (GLQ2 chose none, 2026-12-22). O1 perched gull only (recommended) / O2 all three birds / O3 none.

## Oars and bank stones (2026-12-28)

Page https://artifacts.pardev.net/a/01a2c0181ce97619b2e5c9995b403e16. Card `01a2bffc0338`. **Answered by the owner on 2026-12-28: "all approved", taken as O1 for all.**

- **OAR1.** Rowing boats bring their oars in past bank stones, and turn tighter at a river's end beside one. O1 approve (recommended) / O2 change something.

## Steering the ship (2026-12-28)

Page https://artifacts.pardev.net/a/01a2bf854998745ba9074cca333baf57. Card `01a2be3f7aaf`. **Answered by the owner on 2026-12-28: "approved both, engine sounds approved", taken as O1 for all.**

- **SHQ1.** Merge? O1 once every check passes and the frame rate is measured (recommended) / O2 change something first.
- **SHQ2.** The wheelhouse is nearly black by day with the sun ahead. O1 leave it (recommended) / O2 brighter inside.
- **SHQ3.** Going ashore. O1 straight onto the sand (recommended) / O2 row in with a small boat.
- **SHQ4.** A horn. O1 on H while steering, its sound approved by ear (recommended) / O2 none.
- **SHQ5.** Where she is. O1 off a beach (recommended) / O2 called with E from any beach.
- **SHS1.** Engine beats `ship-engine-2` and `-3`. O1 approve both / O2 keep one / O3 new ones.
- **HNS1.** Horn takes `ship-horn-1` and `-2` (page https://artifacts.pardev.net/a/01a2bfec709d73eaac7c81ffad38046c). O1 both / O2 one / O3 new ones. **Answered 2026-12-28: "both horn takes approved" (O1).**

## River, spring, beach and seabed stones (2026-12-28)

Page https://artifacts.pardev.net/a/01a2bf8547b6746793b66b2c7f8ca569. Card `01a2be3f7e0c`. **Answered by the owner on 2026-12-28: "approved both, engine sounds approved", taken as O1 for all.**

- **STR1.** River and spring stones. O1 approve (recommended) / O2 change something.
- **STR2.** Beach pebbles. O1 approve (recommended) / O2 change something.
- **STR3.** Seabed stones. O1 approve (recommended) / O2 change something.
- **STQ1.** The two biggest stones of `river_stones_c` overlap. O1 move them apart (recommended) / O2 leave them.

## Plants, towers and lily pads up close (2026-12-28)

Pages https://artifacts.pardev.net/a/01a2bf57b06774ccba91e682f4ff3ab8 (plants) and https://artifacts.pardev.net/a/01a2bf6bfe51706babad601d57eb207c (towers and lily pads). Card `01a2be3f7e0c`. **Answered by the owner on 2026-12-28: "All approved with recommendations.", taken as O1 for all.**

- **FLR1.** Wildflowers and dune grass without black patches. O1 approve (recommended) / O2 change something.
- **FLR2.** Wheat rows end in loose stalks. O1 approve (recommended) / O2 change something.
- **FLR3.** Leaves over the hedges' open ends. O1 approve (recommended) / O2 change something.
- **FLR4.** No tube round the spruce saplings' trunks. O1 approve (recommended) / O2 change something.
- **FLQ1.** Wheat and dune grass turn salmon pink in winter. O1 the willows' dull straw, with the reeds and sedge checked too (recommended) / O2 leave them pink.
- **TLR1.** Lighthouse and windmills with plastered walls. O1 approve (recommended) / O2 change something.
- **TLQ1.** How worn the walls look. O1 keep it light (recommended) / O2 more stains and visible stone joints.
- **TLR2.** Round, dished lily pads. O1 approve (recommended) / O2 change something.

## Rowing and sailing (2026-12-28)

Page https://artifacts.pardev.net/a/01a2beca883275f3b00de1f824c68e41. Card `01a2be3f78c4`. **Answered by the owner on 2026-12-28: "approved all Implementing all recommendations.", taken as O1 for all.**

- **BTR1.** The boats as shown. O1 approve and merge (recommended) / O2 change something.
- **BTQ1.** The sailing boat going up rivers. O1 leave it free (recommended) / O2 keep it to the sea.
- **BTQ2.** Bridges. O1 boats come right up to the arch (recommended) / O2 they stop about 10 m short.
- **BTQ3.** Winter ice. O1 boats go on (recommended) / O2 boats stop on frozen rivers.

## The steam drifter (2026-12-28)

Page https://artifacts.pardev.net/a/01a2bea135a274c2ac2e9d370df1dbb2. Card `01a2be3f7aaf`. **Answered by the owner on 2026-12-28: "approved all Implementing all recommendations.", taken as O1 for all.**

- **SDR1.** The model. O1 approve (recommended) / O2 change something.
- **SDQ1.** The mast straight ahead of the wheel. O1 keep it (recommended) / O2 move the wheel.
- **SDQ2.** Light in the wheelhouse. O1 a small lamp for dusk and night and slightly lighter inside paint (recommended) / O2 leave it.

## Close-up check (2026-12-28)

Page https://artifacts.pardev.net/a/01a2be63e45c70c7be89d94b0411c79f. Card `01a2be3f7e0c`. **Answered by the owner on 2026-12-28: "approved all Implementing all recommendations.", taken as O1 for all.**

- **CUR1.** Texture fix on river banks and hillsides. O1 approve the look (recommended) / O2 leave it.
- **CUQ1.** Black patches in wildflowers and dune grass. O1 fix (recommended) / O2 leave.
- **CUQ2.** River, spring and seabed stones. O1 rebuild to match the granite rocks (recommended) / O2 leave.
- **CUQ3.** Lily pads. O1 redo (recommended) / O2 leave.
- **CUQ4.** Lighthouse and windmills. O1 add surface texture, same shape (recommended) / O2 leave.
- **CUQ5.** Wheat row ends. O1 fix (recommended) / O2 leave.
- **CUQ6.** Hedge junctions, one spruce sapling, beach pebbles. O1 fix all three (recommended) / O2 leave.
- **CUQ7.** Cars and trains. O1 later, as their own project (recommended) / O2 now.

## P5 precipitation (card 01a2962f7557)

Design draft: `docs/superpowers/specs/2026-12-20-p5-precipitation-design.md`. Plan: `docs/superpowers/plans/2026-12-20-p5-precipitation.md`. Nothing is implemented. Clear stays the default and leaves every thumbnail unchanged whatever you pick. Each item names a recommended option.

- **PQ4. Approve the precipitation design and its scope.**
  - Rain and snow are GPU particles drawn around the camera.
  - Wetness and snow build up and dry or melt over game time. One snow level is shared with the seasons card, and winter cover never melts away.
  - Rain rings show on the water.
  - Grass gets buried by snow and darkens when wet.
  - Weather fog and storms are included, controlled by script and URL only.

  Rain is kept out of tunnels. Bridges, viaducts and the station shelter would still have rain falling under them, because sheltering those needs per-piece ceiling data. Options:
  - **O1 (recommended):** approve as drafted and file the bridge, viaduct and shelter undersides as a follow-up card.
  - **O2:** approve, and include the undersides in this milestone. This adds a `data/pieces.ron` field and a gate.
  - **O3:** revise first. Name what to change.
  - **ANSWER (owner, 2026-12-21): O1 approved as drafted; the bridge, viaduct and shelter undersides become a follow-up card.**
- **PQ5. Weather fog distance.** Today fog exists only at the horizon at dawn and dusk, starting 1,500 m past where you look. You rejected fog that covered the island on 2026-12-08. Options:
  - **O1 (recommended):** weather fog keeps the horizon model and never starts nearer than 1,500 m past the view point. Fog and rain thicken and grey the horizon at any hour, and the island stays clear.
  - **O2:** allow a light haze inside editing range in heavy fog only, starting at 400 m past the view point and capped at 30% opacity.
  - **O3:** no weather fog in this milestone. Rain and snow only.
  - **ANSWER (owner, 2026-12-21): O1, horizon model only, never nearer than 1,500 m.**
- **PQ6. Lightning in storms.** Lightning is drawn as one soft sky and ambient pulse (about 60 ms rise, 300 ms fade) at least 8 s apart, which keeps it far under the WCAG limit of three flashes per second. It never strobes and never double-flickers. Options:
  - **O1 (recommended):** opt-in, off by default, even in storms. Turned on by `set_weather` `lightning` (and a Settings switch later if you want one, PQ9). It is always off under reduced motion.
  - **O2:** on by default in storms, still at most one pulse per 8 s and off under reduced motion.
  - **O3:** no lightning. Storms are dark sky, heavy rain and strong wind only.
  - **ANSWER (owner, 2026-12-21): O2, lightning on by default in storms, at most one pulse per 8 s, off under reduced motion.**
- **PQ7. Rain and thunder audio.** Land ambience uses occasional one-shots because generated loop beds sounded like fan noise to you. Options:
  - **O1 (recommended):** generate one-shot rain patter variants whose rate and gain follow rain intensity, plus 3 or 4 distant thunder one-shots that follow each lightning pulse after a delay. Nothing ships until you approve each by ear.
  - **O2:** a quiet rain bed loop, auditioned against the fan-noise concern, plus the thunder one-shots.
  - **O3:** no weather audio in this milestone.
  - **ANSWER (owner, 2026-12-21): O1, one-shot rain patter and distant thunder one-shots, each approved by ear.**
- **PQ8. Falling particles under reduced motion.** Options:
  - **O1 (recommended):** keep a reduced field (a quarter of the particles, fall speed halved) so the weather still reads. Lightning is off.
  - **O2:** no particles under reduced motion. Wet, snowy surfaces and fog still show. This matches the waterfall mist, which is hidden under reduced motion.
  - **ANSWER (owner, 2026-12-21): O1, a quarter of the particles at half fall speed under reduced motion; lightning off.**
- **PQ9. Player controls for weather.** Today only scripts and URL keys (`?clouds=`, `?season=`, and the new `?rain=`, `?snow=`, `?fog=`, `?storm=`) set weather. Options:
  - **O1 (recommended):** no player UI in this milestone. Weather stays an evidence and review control, and UI is designed once seasons and weather are both approved.
  - **O2:** add a Weather group to the photo panel (cover, rain, snow, fog, storm), next to its Time of day fields.
  - **O3:** add a weather button to the HUD bar like the clock.
  - **ANSWER (owner, 2026-12-21): O2 and O3, a Weather group in the photo panel and a weather button on the HUD bar.**
- **PQ10. Saving weather with the world.** Season and clouds are session state today and are not saved. Options:
  - **O1 (recommended):** keep weather session state. No save-format change. A loaded world starts clear and dry.
  - **O2:** save the intensities and the accumulated wetness and snow. This needs a new `.hexworld` format version, a fixture and a migration.
  - **ANSWER (owner, 2026-12-21): O1, weather stays session state.**
- **PQ11. Frame cost while it rains.** The accepted reference reads 16.9 / 17.1 / 12.7 ms p95 (sky, close, overview) against the 16.6 ms target. The design estimate for heavy High rain is +0.3 to 0.6 ms on the reference. This is an estimate and will be measured. Clear must measure equal to main in every case. Options:
  - **O1 (recommended):** active weather may add up to 0.75 ms p95 at High on the reference, measured paired against clear. Above that, the per-tier particle counts drop until it fits.
  - **O2:** active weather must fit the 16.6 ms target outright. Expect fewer particles at High than drafted.
  - **O3:** no fixed rule. Decide from the measured numbers at review.
  - **ANSWER (owner, 2026-12-21): O1, up to 0.75 ms p95 at High over clear; above that particle counts drop.**
- **PQ12. Default look of the review start.** This is the starting point for the first in-engine review, tuned by eye afterwards. Options:
  - **O1 (recommended):** review URLs `?rain=0.6` (steady rain) and `?snow=0.5` (steady snowfall). Wetness reaches about 90% after one minute of steady rain, and snow covers up-facing faces in about three minutes. Snow is a soft, slightly blue white (the existing hook colour).
  - **O2:** heavier defaults (rain 0.9, snow 0.8) to judge the worst case first.
  - **O3:** give target values now.
  - **ANSWER (owner, 2026-12-21): O1, review starts ?rain=0.6 and ?snow=0.5.**

## P6 references: harbour and factory (2026-12-20)

Higgsfield references for the first two P6 families. Nothing is modelled. Modelling starts only after you approve the references, and the controller writes each `assets-source/refs/<id>/approval.json`.

- Sheet (all six images): `docs/checkpoints/refs-p6-harbor-factory/refs-sheet.jpg`.
- Sources: `assets-source/refs/harbor/`, `assets-source/refs/factory/` (each with `refs.json`, its prompts and hashes). Prompts are the new arms in `scripts/refs/higgsfield-refs.sh`.
- Boats stay runtime agents, and crates, pots and barrels stay runtime scatter, so the references draw the basin, quay and yard empty. Chimney smoke would be a runtime effect.

- **PQ13. Harbour references.** **Answered 2026-12-20: O1, all approved.** ref-1 is the coast tile (a curved granite breakwater round a basin, a jetty, a slipway, a whitewashed store). ref-2 is the quay, jetty and slipway close-up. ref-3 is the same tile from the high camera. Options:
  - **O1 (recommended):** approve all three. The tile follows ref-1, with ref-2 for the stonework and timber detail.
  - **O2:** approve with changes (say what).
  - **O3:** re-roll.
- ANSWER (owner, 2026-12-21: "all approved"): PQ17 O1, all three mountain references approved (ref-2 snow cap baked in the masks, ref-1 rock and ridges).
- **PQ14. Factory references.** **Answered 2026-12-20: O1, all approved.** A Victorian red-brick works with a sawtooth slate roof, arched iron windows, cart doors and a 25 m chimney, on a sett yard behind a brick wall, with a road stub on one edge. ref-1 is the tile, ref-2 the front close-up, and ref-3 the high camera. Options:
  - **O1 (recommended):** approve all three. The tile follows ref-1, with ref-2 for the brick, window and chimney detail.
  - **O2:** approve with changes (say what).
  - **O3:** re-roll.
- **PQ15. Which P6 families come next for references.** Desert, tundra and swamp each need a new ground biome and socket decisions first. The volcano needs its eruption moment designed. Towns with pedestrians need rigged characters. Options:
  - **O1 (recommended):** next references are the craters and a mountain tile, which reuse the approved granite and massif looks. Then a short design note for the three biomes before any of their references.
  - **O2:** the volcano design and references next.
  - **O3:** name the order.
  - **ANSWER (owner, 2026-12-21): O1, craters and a mountain tile next, then a design note for desert, tundra and swamp.**

## P5 seasons questions (answered 2026-12-20)

- **SQ1 warm-up on every session:** depends on its cost. It stays on until MiniMac measures it on a cold shader cache.
- **SQ2 saving the season:** not until a HUD season control exists.
- **SQ3 ocean freezes:** no.
- **SQ4 waterfalls freeze:** no.
- **SQ5 winter conifers:** snow-dusted (not dulled green).
- **SQ6 snow strength and grass press-down:** give the owner live adjustments to dial them in (URL key, native flag, script command; not saved). Defaults 0.85 and 0.8.
- **SQ7 spring tint on the hawthorn blossom:** accepted.

## P5 seasons review and P6 harbour review (2026-12-21)

Seasons branch `worktree-agent-ab7bb5a9d177667fe` (`88c3fa0`): `make checkall` and `make kit-check` exit 0 on MiniMac (orchestrator run). Sheet `docs/checkpoints/p5-seasons/p5-seasons-sheet.jpg`; dial and needle spot shots in `docs/checkpoints/p5-seasons/spot/`. Dials: `snow_cover` (0..1, 0.85), `grass_press` (0..1, 0.8), `season_tint` (0..2, 1), by URL key, native flag or `set_season_look`.

- **SR1. Approve the seasons look for merge?** O1 approve, O2 changes (say what; dial values become new defaults).
- **SR2. Warm-up (SQ1) with its measured cost.** Web, warm Metal cache: warm-up on costs 30-34 frames at settle with a longest frame of 44-240 ms; off costs a 33-36 ms hitch on the first switch to winter (one new pipeline). Native: no frame over 25 ms with it on. A true cold-cache web figure was not taken. O1 keep on, O2 off, O3 measure cold first with a separate test browser.
- **SQ8.** Wildflower clumps keep their colours in winter. O1 accept, O2 dull or hide them under snow.
- **SQ9.** Snow covers roads completely in winter. O1 accept, O2 keep roads cleared.
- **SQ10.** Beach sand stays bare in winter. O1 accept, O2 dust it.
- **SQ11.** The kit oak only goes yellow-olive in autumn. O1 accept, O2 retune the authored autumn tints toward orange and red.

Harbour branch `worktree-agent-ab4dff40e5b257b14` (`93d3889`): sheet `docs/checkpoints/harbor/sheet.jpg`. 6,586/1,202/525 tris, all kit gates green on MiniMac.

- **HR1. Approve the harbour piece?** O1 approve, O2 changes.
- **HQ1.** Gulls perch on O1 the bollards, O2 the store ridge, O3 neither.
- **HQ2.** Store: O1 the approved `house_cottage_b` as now, O2 a dedicated whitewashed store piece as in ref-1.
- **HQ3.** Basin water: O1 calmer than the open sea, O2 same as the sea.
- **HQ4.** Boats sail through the breakwater today (coast sailing starts 3.6 m out; the works reach about 11 m). O1 (recommended) a runtime follow-up keeps sailing out of the works' footprint and moors boats at the jetty and basin sockets, landing with or right after the piece. O2 hold the merge until that runtime work is done.

Factory: the agent stopped on an API safeguard flag after its bakes. Gates passed on MiniMac except provenance, which failed only because the scratch tree had no `.git` (`git ls-files`). Its tile registration is uncommitted in its worktree, and no review sheet exists yet.

- **FQ1.** O1 (recommended) a fresh agent resumes from the factory branch tip and finishes the registration, provenance and review sheet. O2 drop and restart.

### Answers (owner, 2026-12-21)

- **SR1:** approved for merge.
- **SR2:** O1, the warm-up stays on.
- **SQ8:** O2, wildflowers dull or hide under winter snow.
- **SQ9:** O1, snow covers roads.
- **SQ10:** O1, beach sand stays bare.
- **SQ11:** O2, retune the authored autumn tints toward orange and red.
- **HR1:** O1, the harbour piece is approved.
- **HQ1:** O1 and O2, gulls perch on the bollards and on the store ridge.
- **HQ2:** O1, the approved cottage stays as the store.
- **HQ3:** O1, the basin water is calmer than the open sea.
- **HQ4:** O1, merge the piece; a runtime follow-up keeps boats out of the works and moors them at the jetty and basin sockets.
- **FQ1:** O1, a fresh agent finishes the factory from its branch tip.

## P6 references: craters and mountain (2026-12-21, PQ15 O1)

Sheet: `docs/checkpoints/refs-p6-crater-mountain/refs-sheet.jpg`. Sources: `assets-source/refs/crater/`, `assets-source/refs/mountain/`. Prompts are the new `crater` and `mountain` arms in `scripts/refs/higgsfield-refs.sh`. Both reuse the approved granite and meadow wording.

- **PQ16. Crater references.** ref-1 is a dry grassy bowl about 22 m across and 4 m deep, with granite ledges and boulders on the inner slopes. ref-2 is the same with a small reed-ringed pool on the floor. ref-3 came back with a square tile, not a hexagon, and its cross-section cut runs through a corner, so it is only usable for the bowl depth. Options:
  - **O1 (recommended):** approve ref-1 and ref-2 and reject ref-3. One crater piece with an optional pool variant, following ref-1 for the bowl and ref-2 for the pool.
  - **O2:** approve ref-1 only (dry crater, no pool).
  - **O3:** re-roll.
  - ANSWER (owner, 2026-12-21): "crater refs approved", after viewing all three. Built per O1: ref-1 for the bowl, ref-2 for the pool variant, ref-3 for bowl depth only.
- **PQ17. Mountain references (7-hex mega tile, about 60 m).** ref-1 is bare granite with three ridges and spruce on the lower slopes. ref-2 and ref-3 add a permanent old-snow cap on the upper third. ref-3 asked for a low camera and came back at about 35 degrees. Options:
  - **O1 (recommended):** approve all three. The piece follows ref-2, with a snow cap baked into its masks so it reads in every season, and ref-1 for the rock and ridges.
  - **O2:** approve ref-1 only (no permanent snow; snow comes only from the winter season).
  - **O3:** re-roll.

## P6 factory: in-engine review (2026-12-21)

Branch `worktree-agent-afc3ae22692a25652` (tip `1c08340`): checkall-ci, kit-check and provenance green on MiniMac. Shots in `docs/checkpoints/factory/` on that branch; review page on par-artifacts (`01a299cb135d`).

- **FR1.** Approve the factory_works and factory_yard pieces for merge? O1 approve / O2 another pass.
- **FQ1.** The yard setts use the gravel set tinted grey, not ref-1's cobbles. O1 accept / O2 build a cobble set first.
- **FQ2.** The walker stands about 8 cm below the setts' top in the yard. O1 fix before merge (recommended) / O2 accept.
- **FQ3.** The yard sits beside the works (ref-3 layout), not in front (ref-1), because the road takes the front. O1 accept / O2 rework.
- **FQ4.** The window glass was darkened to ref-2's glazing. O1 approve / O2 lighter.
- **FQ5.** Placement stinger and sound. O1 town stinger plus a soft occasional works one-shot pool (recommended) / O2 road stinger, no one-shot.
- **FQ6.** The factory follows the road tiles in the picker (keeps Road straight on a number key). O1 accept / O2 move it with the town tiles.
- ANSWER (owner, 2026-12-21, on FR1): defect — "the horizontal stone cuts through the door" (the string course crosses the cart doors' arched surround). Sent back to the factory agent to stop the band at each arch surround; FR1 stays open until the re-capture.
- ANSWER (owner, 2026-12-21, on FR1): defect — "The placement of the chimney doesn't make sense. It's just going to the ground. The chimney should be coming out of the factory." Sent back: the stack must rise out of the works (through the roof or an engaged gable, or out of a boiler house joined to it), not stand free in the yard.
- RE-CAPTURE (2026-12-21, tip `e5091bc`): the stack is now a round tapered brick chimney engaged in the works' east-gable back corner, rising to 25 m past the roof (works LOD0 1,496 tris, 4 under the prop budget). The string course stops at the cart doors' arch surround. The walker stands on the yard setts (FQ2 fixed). Review page `01a299cb135d` updated to v2; FR1 and FQ1, FQ3 to FQ6 stay open for the owner.
- ANSWER (owner, 2026-12-21: "all approved"): FR1 O1 approve; FQ1 O1 accept; FQ3 O1 accept; FQ4 O1 approve; FQ5 O1 town stinger plus a soft works one-shot pool; FQ6 O1 accept.

## P6 harbour runtime: in-engine review (2026-12-21)

Branch `worktree-agent-a13dd076dcc9f9dd4` (tip `0cc3e2b`): checkall and kit-check green on MiniMac. Shots in `docs/checkpoints/harbor-runtime/` on that branch; review page on par-artifacts (`01a299ced9ea`).

- **HRR1.** Approve the harbour runtime (berthed boats, calm basin, harbour-only perches) for merge? O1 approve / O2 another pass.
- **HRQ1.** The sailing boat berths at the basin mouth, its stern near the breakwater head. O1 keep / O2 move it deeper into the basin.
- **HRQ2.** No gull piece exists, so goldfinches and starlings perch on the bollards and ridge. O1 commission gull references next (recommended) / O2 keep the current birds.
- ANSWER (owner, 2026-12-21: "all approved"): HRR1 O1 approve; HRQ1 O1 keep; HRQ2 O1 commission gull references next.

## P6 crater: in-engine review (2026-12-21)

Branch `worktree-agent-ad38e5d325b092b3f` (tip `77bcf7f`): checkall-ci and kit-check green on MiniMac. Shots and questions in `docs/checkpoints/crater/README.md` on that branch; review page on par-artifacts (`01a29a284411`).

- **CRR1.** Approve the dry crater (piece and tile) for merge? O1 approve / O2 another pass.
- **CR1.** Depth 3.5 m (the -4 m skirt limits it). a accept / b deepen the skirt for this piece.
- **CR2.** Rim crest 19.6 m across (brief about 22 m). a accept / b widen to 22 m.
- **CR3.** Few loose boulders land on the floor. a keep / b add a runtime bowl-floor boulder band.
- **CR4.** Eight granite ledges. a accept / b fewer, larger blocks as ref-1's far wall.
- **CR5.** Pool (ref-2). O1 a new engine pool water kind, its own card (recommended) / O2 a baked water mesh / O3 defer.
- ANSWER (owner, 2026-12-21: "all approved"): CRR1 O1 approve; CR1 a, CR2 a, CR3 a, CR4 a; CR5 O1 a new engine pool water kind on its own card.

## P5 precipitation: in-engine review (2026-12-21)

Branch `worktree-agent-a529fd8ac016845c0` (tip `70ee152`): checkall green on MiniMac. Precip pass +0.41 ms (rain) and +0.40 ms (snow) GPU p95 at High, under the 0.75 ms budget (PQ11). Shots and notes in `docs/checkpoints/p5-precip/` on that branch; review page on par-artifacts (`01a29a6f9639`).

- **PR1.** Approve P5 precipitation for merge (audio stays out until PQ-D)? O1 approve / O2 another pass.
- **PQ-A.** Cars take live snow in winter. O1 keep / O2 cars stay clean.
- **PQ-C.** Particle look (rain alpha 0.32, 0.45 m streaks; snow alpha 0.85, 3.5 cm flakes). O1 keep / O2 change.
- **PQ-D.** Thunder at the start of each lightning pulse. O1 at the flash / O2 delayed like distant thunder.
- **PQ-E.** Weather fog starts 1,500 m out (PQ5), past every world the game builds, so it never shows. O1 bring the start in (recommended) / O2 keep.
- **PQ-F.** Sea rain rings too small to read. O1 bigger, stronger sea rings (recommended) / O2 keep.
- ANSWER (owner, 2026-12-21: "all approved"): PR1 O1 approve; PQ-A O1 keep; PQ-C O1 keep; PQ-D O1 thunder at the flash; PQ-E O1 bring the fog start in; PQ-F O1 bigger, stronger sea rings.

## P6 gull references (2026-12-21)

Sheet: `assets-source/refs/gull/sheet.jpg`. Sources: `assets-source/refs/gull/` (ref-1..ref-3, `refs.json`). Prompts are the new `gull` arm in `scripts/refs/higgsfield-refs.sh`. The slots follow the approved birds case, with one bird per image on the neutral grey studio background and no sizes. The gull is commissioned per HRQ2 O1. Harbour birds perch on the 7 bollards and the store ridge, and today those birds are starlings and goldfinches. All three are first rolls, with no re-rolls, at 6 Higgsfield credits.

- ref-1: an adult herring gull gliding in true side profile from its left. It has a white head and underparts, pale silver-grey upper wings, black wingtips with white tip spots, a yellow bill with a red spot on the lower mandible, a pale yellow eye, a short white tail and pink feet tucked under the tail.
- ref-2: the same gull seen from directly above, right side up, wings flat. This is the planform: the long narrow wings, the grey mantle, the black wingtips with white mirrors at the feather tips, the white trailing edges and the white tail.
- ref-3: the gull perched on a black iron bollard on a granite block, side profile, wings folded so the black primaries cross over the white tail. It stands on two pink webbed feet. This one reads more like a painted wooden decoy than ref-1 does. The row of white dots on the folded black primaries is their stacked white tips, as on a real perched gull. The colour blocks and the posture are right.

- **GQ1. Approve the gull references?**
  - **O1 (recommended):** approve all three. ref-1 (glide) and ref-3 (perch pose, wings folded along the flanks over the tail) are the modeling references, as birds ref-1 and ref-3 were. ref-2 is for the planform and the wingtip pattern only. The feather tips and wingtip spots live in the albedo, at the boid triangle budget. Scale is a real herring gull (about 0.6 m long, 1.4 m wingspan), well above the starling.
  - **O2:** approve some (say which), for example ref-1 and ref-2 only, with the perch pose taken from birds ref-3.
  - **O3:** re-roll (say which slot and what to change).
- **ANSWER** (owner, 2026-12-22: "gull approved"): GQ1 O1, all three approved; ref-1 and ref-3 model the gull, ref-2 is the wing planform only (`assets-source/refs/gull/approval.json`).

## P6 mountain: in-engine review (2026-12-21)

Branch `worktree-agent-a3470ef12a5bb53c4` (rebased tip `58628b3`): checkall-ci and kit-check green on MiniMac (load 3.6 -> 11.9). A 61.5 m snow-capped granite mountain, the second 7-cell footprint tile (LOD0 10,361 of 12,000 hero tris). Shots in `docs/checkpoints/mountain/` on that branch; review page on par-artifacts (`01a29c24110e`).

- **MR1.** Approve the mountain (piece and tile) for merge? O1 approve / O2 another pass.
- **MQ1.** Rock texture density 17.8 px/m. O1 a mountain-only 15 px/m floor (recommended) / O2 more atlas space / O3 scree on the gravel material.
- **MQ2.** Lichen on the lower faces below 22 m (ref-1 reads barer). O1 keep / O2 fade it from lower down.
- **MQ3.** No Scots pine in the kit; spruce only. O1 spruce only for now (recommended) / O2 commission a Scots pine.
- **MQ4.** Picker position after the crater. O1 keep (recommended) / O2 next to the massif.
- **MQ5.** Snow covers about 8% of the rock in three narrow couloir streaks; ref-2 shows broader snow fields. O1 keep / O2 widen toward ref-2 (recommended; parameter change and rebake).
- **ANSWER** (owner, 2026-12-22: "approved go with all recomendations"): MR1 O1 approve; MQ1 O1 (mountain-only 15 px/m floor, already on the branch); MQ2 O1 keep the lichen; MQ3 O1 spruce only; MQ4 O1 picker after the crater; MQ5 O2 widen the snow toward ref-2 (parameter change and rebake before merge).

## P5 fog and sea rings: in-engine review (2026-12-21)

Branch `worktree-agent-aa00c14564562c2d1` (rebased tip `039cba7`): checkall-ci and web-smoke green on MiniMac (load 3.1 -> 3.1). PQ-E O1 and PQ-F O1: weather fog pulls in to the view anchor by fog 0.5 (clear unchanged), storms count as fog 0.8 and darker; sea rings 10x the river's with a foam crest. Rain at High +0.30 ms p95 over clear at the sea camera. Before/after in `docs/checkpoints/p5-precip-followups/` on that branch; review page on par-artifacts (`01a29c555c0a`).

- **PFR1.** Approve the fog and sea-ring follow-ups for merge? O1 approve / O2 another pass.
- **PFQ1.** Fogged land meets the unfogged sky at the horizon. O1 keep (recommended) / O2 tint the sky near the horizon under weather fog.
- **PFQ2.** Sea rings 10x the river's (up to 5 m). O1 keep (recommended) / O2 8x.
- **PFQ3.** Light fog below 0.4 is horizon haze only. O1 keep (recommended) / O2 reach the anchor by fog 0.3.
- **PFQ4.** A storm adds about 1.5 ms p95 in the particle pass (budget 0.75 ms), as it did before. O1 a follow-up card to bring storms under budget (recommended) / O2 accept as a rare state.
- **ANSWER** (owner, 2026-12-22: "approved go with all recomendations"): PFR1 O1 approve; PFQ1 O1 keep; PFQ2 O1 keep 10x; PFQ3 O1 keep; PFQ4 O1 a follow-up card to bring storms under the 0.75 ms budget.

## P6 crater pool: in-engine review (2026-12-22)

Branch `worktree-agent-af9fed30204c2e952` (rebased tip `58c091e`): checkall-ci green on MiniMac. The ref-2 floor pool as an engine water kind (owner CR5 O1), questions in `docs/checkpoints/crater-pool/README.md`. In the shots the pool reads as a dark grey gravel disc, not water.

- **CPR1.** Approve the crater pool for merge? Recommended in chat: yes, after the bed is baked teal and re-shot (CPQ1 b).
- **CPQ1.** Water colour. a accept the dark pool (the agent's recommendation) / b tint the bed teal under the water, a bake change (the orchestrator's recommendation, because the grey does not read as water) / c a still-pool water tint in the shader.
- **CPQ2.** Rain rings. a keep the river's rings (recommended) / b the sea's larger rings.
- **CPQ3.** Picker. a one shared Crater entry, R steps between the dry bowl and the pool (recommended) / b its own entry.
- **CPQ4.** Fish. a leave the pool empty (recommended) / b a few fish.
- **CPQ5.** Wet margin. a keep the pale gravel ring / b a reed and pebble band as runtime scatter, never baked, as a follow-up card (recommended).
- **ANSWER** (owner, 2026-12-22: "approved"): read as the recommendations put in chat. CPR1 approve after the teal rebake; CPQ1 b (the orchestrator's recommendation, not the README's a); CPQ2 a; CPQ3 a; CPQ4 a; CPQ5 b, a follow-up card. The storm-fix choice (Sonnet agent, run here, or park) was not answered.

## P5 seasons follow-ups: in-engine review (2026-12-22)

Branch `worktree-agent-a2a544364197bee0b` (tip `ce040cb`): checkall-ci green on MiniMac (load 9.55 -> 6.46), summer thumbs byte-identical. Review page https://artifacts.pardev.net/a/01a29f637f647685849c48df3329de46; evidence `docs/checkpoints/seasons-followups/`.

- **SFR1.** Approve for merge? O1 approve / O2 another pass.
- **SFQ1.** Autumn strength. O1 keep (recommended) / O2 more red / O3 less, toward amber.
- **SFQ2.** Wildflowers in winter read as grey tufts. O1 keep / O2 bury deeper (recommended, one constant) / O3 hide outright (layout change).
- **SFQ3.** Wheat goes bright orange, marram orange-red. O1 leafy plants keep the tint, wheat/marram/reeds get a straw autumn index (recommended) / O2 all as shot / O3 trees only.
- **SFQ4.** Station flower boxes keep colour under snow. O1 dull them like wildflowers (recommended) / O2 leave.
- **SFQ5.** Hedges and dark bushes go dark brown. O1 accept (recommended) / O2 brighten to orange.
- **ANSWER** (owner, 2026-12-22: "Seasonal follow-up approved."): confirmed in the next message, "Go with recommended options on other items." SFR1 approve; SFQ1 O1 keep; SFQ2 O2 bury the wildflowers deeper; SFQ3 O1 wheat, marram and reeds get a straw autumn index, leafy plants keep the new tint; SFQ4 O1 dull the station flower boxes under snow; SFQ5 O1 accept the brown hedges. SFQ2-SFQ4 are applied and re-shot before merge.

## P6 crater pool reeds and pebbles: in-engine review (2026-12-22)

Branch `worktree-agent-af0132577338b4b12` (tip `142327e`): checkall-ci green on MiniMac, only the crater_pool thumbs changed. Review page https://artifacts.pardev.net/a/01a29f713fca75f38b9a8edca6531d17; evidence `docs/checkpoints/crater-pool-reeds/`.

- **RPR1.** Approve for merge? O1 approve / O2 another pass.
- **RPQ1.** Pebble size: beach pebbles barely show. O1 keep (agent's recommendation) / O2 river bank stones (block the walker) / O3 a new larger piece.
- **RPQ2.** Reeds sit just back from the water. O1 keep footprints dry (agent's recommendation) / O2 only the centre dry, outer stems over the water.
- **RPQ3.** Density about 4 reeds, 7 pebble clusters. O1 keep (agent's recommendation) / O2 seeded 0-4 per pool / O3 about double the reeds so the edge reads from the play camera (orchestrator's recommendation).
- **ANSWER** (owner, 2026-12-22: "approved go with all recomended options"): RPR1 O1 approve; RPQ1 O1 keep the beach pebbles; RPQ2 O1 keep reed footprints dry; RPQ3 O3 about double the reeds (applied and re-shot before merge).

## P6 herring gull: in-engine review (2026-12-22)

Branch `worktree-agent-a27b64ad0c05aaa4c` (tip `6ee88a8`): kit-check and checkall-ci green on MiniMac. Review page https://artifacts.pardev.net/a/01a29fa99dc5757e9dbaf417f725ea5f; evidence `docs/checkpoints/bird_gull/`.

- **GLR1.** Approve for merge? O1 approve / O2 another pass.
- **GLQ1.** Look and size at 1.3x (overhangs a bollard cap). O1 as built (recommended) / O2 another scale / O3 change the look.
- **GLQ2.** Legs. O1 none, like the other birds (recommended) / O2 short pink legs.
- **GLQ3.** Count: 12 per 8 sea tiles, up to 24. O1 as built (recommended) / O2 only with a harbour / O3 more for big seas.
- **GLQ4.** Other perches. O1 harbour only (recommended, O2 as a follow-up if wanted) / O2 lighthouse gallery rail / O3 beach (needs legs).
- **GLQ5.** Harbour perches face the sea. O1 yes (recommended) / O2 along the ridge.
- **ANSWER** (owner, 2026-12-22: "approved use recomendations"): GLR1 approve; GLQ1 O1 as built at 1.3x; GLQ2 O1 no legs; GLQ3 O1 as built; GLQ4 O1 harbour only (the lighthouse rail follow-up was offered "if wanted" and not asked for, so not filed); GLQ5 O1 perches face the sea.

## P5 storm budget: findings (2026-12-22)

Branch `worktree-agent-a994565b5696dd5d5` (tip `2587c9d`), evidence `docs/checkpoints/p5-storm-budget/README.md`. p95 transparent segment at High on MiniMac M6, 3 interleaved rounds, load-guarded: clear 0.64, rain 1.12, storm 2.11, clouds 0.85 alone 2.07 ms on main; the branch equals main within noise. The storm's overage (+1.47 ms over clear, budget 0.75) is the sky's cloud lobes at cover 0.85; the rain particles add about 0.1 ms. Not under budget.

- **SBQ1.** How should the storm get under budget? O1 cut the cloud-lobe noise cost for the storm only and compare stills against main (recommended; pinning the billow noise measured about -0.5 ms in a single probe) / O2 lower the storm's minimum cover from 0.85 toward 0.75 (changes the sky) / O3 accept the storm as a rare over-budget state.
- **SBQ2.** Leave the rain as is (+0.48 ms, thinning buys about 0.1 ms)? O1 leave it (recommended) / O2 thin it.
- **SBQ1 follow-up** (owner, 2026-12-22: "measure O1 variations and O4 on minimac"): measure cheaper cloud-lobe noise variants (O1) and a half-resolution cloud pass upscaled to full (O4, added in chat) on MiniMac, with stills against main, before choosing. SBQ2 not yet answered.

## P5 precipitation shelter: in-engine review (2026-12-22)

Branch `worktree-agent-adca76acc9f112440` (tip `73f45cf`): checkall-ci green on MiniMac at `afe02be` (later commits docs and a shot-manifest string). Review page https://artifacts.pardev.net/a/01a29fe089c3700c8e6ee7323c2a9e88; evidence `docs/checkpoints/precip-shelter/`. Rain and snow p95 at High unchanged within spread on the perf world and a viaduct world.

- **PSR1.** Approve for merge? O1 approve / O2 another pass.
- **PSQ1.** Lying snow, wet ground and rain rings still show under roofs (surface and water shaders). O1 follow-up card to mask them from the same ceilings data (recommended) / O2 leave.
- **PSQ2.** Roofed air is 70-97% dry (boxes sit under the soffit). O1 accept (recommended) / O2 cover more.
- **PSQ3.** 32-box cap near the camera. O1 keep (recommended) / O2 raise.
- **PSQ4.** barn_red_b lean-to not covered. O1 leave (recommended) / O2 add.
- **ANSWER** (owner, 2026-12-22: "approved, use recomendations"): PSR1 approve; PSQ1 O1 a follow-up card to mask lying snow, wet ground and rain rings under the ceilings; PSQ2 O1 accept; PSQ3 O1 keep the 32-box cap; PSQ4 O1 leave the barn lean-to.

## P5 storm budget: O1 and O4 measured (2026-12-22)

Branch `worktree-agent-a994565b5696dd5d5` (`290a2e6`), evidence in `docs/checkpoints/p5-storm-budget/`, review page https://artifacts.pardev.net/a/01a2a0aca21e713e964fd10e2f0a3680. High, 2560x1440, MiniMac M6, 5 interleaved rounds, 160 samples, peak load 5.6. Storm cost over clear, p50 of opaque plus transparent (the O4 pass runs in opaque): main +1.30, best O1 (early out depth 3, no fine octave, no bend) +0.78, O4 half resolution +0.92, O4 quarter resolution +0.64. Only quarter resolution is under the +0.75 budget. O4 adds a 241-line pass, a 7.4 MB target and one texture binding; its bilinear upsample softens cloud edges.

- **SBQ3.** Which storm cloud cost cut should ship? O1 O4 at quarter resolution, with an edge-aware upsample to win back the edges, re-measured before merge (recommended: the only variant under budget) / O2 O4 at half resolution plus the O1 early out at depth 3 combined, measured first / O3 the cheapest O1 alone (+0.78, keeps full-resolution edges but changes cloud shapes most) / O4 relax the storm budget to about +1.0 ms and ship nothing yet.
- **SBQ2** (still open). Leave the rain as is? O1 leave it (recommended) / O2 thin it.
- **ANSWER** (owner, 2026-12-22: "all review items approved with recomended suggestions"): SBQ3 O1 quarter-resolution cloud pass with an edge-aware upsample, re-measured and shown in engine before merge; SBQ2 O1 leave the rain as is.

## P5 shelter mask: in-engine review (2026-12-22)

Branch `worktree-agent-a481e165ce79715eb` (`c038997`), evidence in `docs/checkpoints/precip-shelter-mask/`, review page https://artifacts.pardev.net/a/01a2a0ddca04760ea2a91c112d91a001. `make checkall-ci` exit 0 on MiniMac at `417d253` (later commits docs only); summer thumbs byte-identical; clear frames byte-identical. Cost: river camera within spread, viaduct close up in weather +0.17 to +0.22 ms p95.

- **PSMR1.** Approve the look for merge? approve / changes needed.
- **PSM1.** The +0.2 ms with a viaduct close up in weather: O1 accept (recommended) / O2 cheaper shader pre-check / O3 leave grass unmasked.
- **PSM2.** Soft edge: O1 keep 0.45 m (recommended) / O2 0.8 m / O3 0.25 m.
- **PSM3.** Thin white strips at the pier feet: O1 leave (recommended) / O2 wider ground-mask footprint.
- **PSM4.** Only the 32 nearest shelters masked: O1 leave (recommended) / O2 raise to 64.
- **PSM5.** Cars not masked: O1 leave (recommended) / O2 bind shelter data to the car material.
- **PSM6.** Masked ground under the viaduct in snow shows green summer grass: O1 keep (recommended) / O2 tint sheltered grass toward the season's winter colour.
- **ANSWER** (owner, 2026-12-22: "all review items approved with recomended suggestions"): PSMR1 approve for merge; PSM1 O1 accept the cost; PSM2 O1 keep 0.45 m; PSM3 O1 leave the strips; PSM4 O1 keep the 32 nearest; PSM5 O1 leave cars unmasked; PSM6 O1 keep the summer grass.

## Audio round 11 (2026-12-22)

Candidates thunder-4 and shop-bell-3 on `assets-source/audio/review.html`, listed with the review items above when the owner answered.

- **ANSWER** (owner, 2026-12-22: "all review items approved with recomended suggestions"): thunder-4 and shop-bell-3 approved.

## P5 storm clouds at quarter resolution: in-engine review (2026-12-23)

Branch `worktree-agent-a38511e8233e02964`, code commit `c4f73d3` measured on `5be987f`, since rebased onto `a4f6192`. Evidence `docs/checkpoints/p5-storm-quarter/`, review page https://artifacts.pardev.net/a/01a2a23a8c9e77a3a04509906ae2cfcd. `make checkall-ci`, `make web-smoke` and `make thumbs` exit 0 on MiniMac at `c4f73d3`. Storm over clear at the timing camera (High, 2560x1440, 5 rounds): opaque plus transparent +0.45 ms p50 and +0.67 p95 (main +1.24 and +1.58; one round of five +0.81 p95), frame time without markers +0.46 and +0.51 (main +1.43 and +1.19). Clear sky equals main without markers. The SBQ3 prototype figures probably carried a pass-order slowdown of up to 1.3 ms a frame, fixed in `c4f73d3`. *Timed again 2026-12-26 with the timing fix (`docs/perf/retime-2026-12-26/`): +0.46 ms p50 and +0.75 ms p95, and the pass-order slowdown is about 1 ms.*

- **SCR1.** Approve the look for merge? O1 approve (recommended) / O2 another pass.
- **SCQ1.** Small dim clouds near the horizon are softer than main at low cover. O1 accept (recommended) / O2 sharpen them too, which costs some headroom and needs re-timing.
- **SCQ2.** Horizon-view storms cost +1.2 ms p50 and +2.6 ms p95 over clear (main +3.8 for both). O1 accept, the bar is set at the timing camera (recommended) / O2 drop the per-pixel edge step, cheaper with softer edges / O3 find out why the slowest frames gain least first.
- **ANSWER** (owner, 2026-12-23: "approved, accepted, accepted"): SCR1 O1 approve for merge; SCQ1 O1 accept the softer small dim clouds; SCQ2 O1 accept the horizon-view storm cost.

## P8 ride the train: in-engine review (2026-12-23)

Branch `p8-ride-candidate` (`4670475`), page https://artifacts.pardev.net/a/01a2a46ce36077ad8f556b98c56aca1d. `make checkall-ci` (1,620 Rust tests), `make web-smoke` and `make ui-e2e` (9 of 9 scripts) pass on it. Evidence `docs/checkpoints/ride-train/` on the branch.

- **RTR1.** Approve the ride for merge? O1 approve (recommended) / O2 another pass.
- **RTQ1.** Two seats, engine and rear veranda, E takes the nearer. O1 keep both (recommended) / O2 engine only / O3 veranda only.
- **RTQ2.** The veranda is offered only when its carriage is last. O1 accept (recommended) / O2 always put that carriage last.
- **RTQ3.** The dome fills the view to the left of the engine seat. O1 accept (recommended) / O2 try another engine seat.
- **RTQ4.** No getting off in tunnels or on viaducts and bridges. O1 keep (recommended) / O2 put down at the nearest safe ground.
- **RTQ6.** The view keeps facing the same end when the train reverses. O1 keep (recommended) / O2 turn it round.
- **RTQ7.** Light shows through the open joints between the portal's arch stones. O1 merge now, fix separately (recommended) / O2 fix before merging / O3 leave it.
- **ANSWER** (owner, 2026-12-23: "o1 for all"): RTR1 O1 approve for merge; RTQ1 O1 keep both seats; RTQ2 O1 accept engine-only boarding when the veranda carriage is not last; RTQ3 O1 accept the dome to the left; RTQ4 O1 no getting off in tunnels or on viaducts and bridges; RTQ6 O1 the view keeps facing the same end; RTQ7 O1 merge now, close the arch joints as a separate fix.

## P8 drive a car: in-engine review (2026-12-23)

Branch `p8-drive-candidate` (`2a71da9`), page https://artifacts.pardev.net/a/01a2a4cd60ab77b196e302a495713ca3. `make checkall-ci` (1,679 Rust tests), `make web-smoke` and `make ui-e2e` (9 of 9 scripts) pass on it. Evidence `docs/checkpoints/drive-car/` on the branch. It carries the level crossing fix for ordinary cars (`88c1ad5`): over 1,200 runs, train hits 14 to 0 at the game's traffic rate and 218 to 0 at four times it, trips completed +0.1% and -2.7%, worst layout -5.6% at four times.

- **DCA1.** Approve driving for merge? O1 approve (recommended) / O2 another pass.
- **DCQ1.** The car fades away when you get out. O1 keep the fade (recommended) / O2 leave it parked.
- **DCQ2.** The seat is just over the front of the roof. O1 keep (recommended) / O2 a lower seat by the windscreen.
- **DCQ3.** Always one blue sedan. O1 keep for now (recommended) / O2 a choice of paint / O3 add the van and pickup.
- **DCQ4.** E while moving is refused. O1 keep (recommended) / O2 brake, then let you out.
- **DCQ6.** Blurry white patches on the bonnet in daylight, cause not confirmed. O1 merge now, look into it separately (recommended) / O2 fix before merging / O3 leave them.
- **DCQ7.** Other vehicles' and the train's headlight pools start 2 to 4.5 m too far ahead, an older fault. O1 fix separately (recommended) / O2 leave it.
- **ANSWER** (owner, 2026-12-23: "driving view headlights are not right looks like a single beam from center of car"; then "DCQ1 o1, DCQ2 o2, DCQ3 o2, DCQ4 o2, DCQ6 o2, DCQ7 o1"): keep the fade; a lower seat by the windscreen; a choice of paint; E brakes the car, then lets you out; fix the white bonnet patches before merging; fix the other vehicles' headlight offset separately. The player's headlights must read as two lamps. DCA1 was not answered, so driving is not approved: these changes go back to the owner in new shots first.
- **Second pass** (2026-12-23, `37446c2`): the changes above are built and on the same page (v2). Open: DCA1, approve driving for merge? O1 approve (recommended) / O2 another pass.
- **ANSWER** (owner, 2026-12-23: "approve driving for merge"): DCA1 O1. Merges once checkall-ci, web-smoke and ui-e2e pass on `37446c2`.

## Traffic and train headlights (2026-12-23, card `01a2a4d210c4`)

Page https://artifacts.pardev.net/a/01a2a564eac177dda2fd7453afc30600, branch `fix-traffic-headlights`, evidence `docs/checkpoints/traffic-headlights/`. checkall-ci passes.

- **THA1.** Merge the fix (pools start at the vehicle's front; the engine's lamp sits on its smokebox)? O1 merge (recommended) / O2 another pass.
- **THQ1.** Other vehicles still throw one straight-edged pool. O1 leave it / O2 two soft pools per car like the player's, as a separate change (recommended).
- **Owner report** (2026-12-23, on the crossing pair: "the before and after at the train crossing shows light shining from the car toward the left"): the light is a sedan's, hidden behind the engine on the far side. Two older faults: a pool passes under a vehicle in front of it, and it is a flat sheet, so the crossing's raised deck hides it (the pickup's own light too). Both are fixed on this branch before THA1 goes back to the owner. THA1 and THQ1 are not answered.
- **Second pass** (2026-12-23, `820ec63`, code `1ddac4d`): pools end at the vehicle ahead and follow raised road, on the same page (v3). checkall-ci passes (1,689 tests). In the reported view a strip of the far sedan's light still passes in front of the engine, which has not yet covered that lane. THA1 answered O1 (owner, 2026-12-23: "o1 to all").

## Tunnel arch joints (2026-12-23, card `01a2a48b3dbf`)

Page https://artifacts.pardev.net/a/01a2a57e2c4070a4a09277783fbe0bc8, branch `worktree-agent-a3bba5b464162b1f0` (`f3ff51b`), evidence `docs/checkpoints/tunnel-arch-joints/` on that branch. checkall-ci passes (1,684 tests).

- **TJQ1.** Merge the closed joints, including how faint they are in shade? O1 merge (recommended) / O2 another pass.
- **TJQ2.** The joints get fainter when LOD1 takes over at 150 m. O1 leave it (recommended) / O2 real grooves at LOD1.
- **TJQ3.** Hide the dark ring where the road portal meets the bore (asked as RT-Q2, 2026-11-14)? O1 yes, as a separate change (recommended) / O2 leave it.
- **TJQ4.** The rail track turns from brown to grey at 150 m, an older fault. O1 fix as a separate change (recommended) / O2 leave it.
- **TJQ5.** The rail portal's pending `open-2` review (2026-12-23): no turf hanging into a complete tunnel's mouth, live since the train ride. O1 approve (recommended) / O2 change it.
- **ANSWER** (owner, 2026-12-23: "approved, use all recommendations"): TJQ1 O1 merge; TJQ2 O1 leave it; TJQ3 O1 hide the dark ring, separate change; TJQ4 O1 fix the grey rail track, separate change; TJQ5 O1 approved. Read as THQ1 O2 too (two soft pools per car, separate change), which was open with that recommendation. THA1 is not answered: the owner has not seen the new crossing stills, so the headlight fix goes back first.

## Rail track colour and road tunnel ring (2026-12-23, cards `01a2a580a416` and `01a2a580a1fc`)

Page https://artifacts.pardev.net/a/01a2a65b690b72a09e342659e8148564, branch `worktree-agent-af62470930a8a9922` (`e729054`), evidence `docs/checkpoints/rail-lod-and-tunnel-ring/` on that branch.

- **RGQ1.** Merge the road tunnel without its dark ring? O1 merge (recommended) / O2 another pass.
- **RLQ1.** Merge the rail track fix at 150 m? O1 merge (recommended) / O2 another pass.
- **RLQ2.** Accept what is left at 400 m: two low views still change colour, more than before the fix (22 and 24 of 255, were 19 and 14), and from above the wide far sleepers look like blocks. Both were seen only zoomed in. O1 accept (recommended) / O2 spend more LOD2 triangles.
- **ANSWER** (owner, 2026-12-23: "o1 to all"): RGQ1 O1 merge; RLQ1 O1 merge; RLQ2 O1 accept the rest at 400 m. The same answer covers THA1 O1, merge the headlight fix, listed with them.
- **Cost of the soft headlight pools** (owner, 2026-12-23: "300 cars in 1ms feels like an unreasonable threshold given they are higher quality and i doubt there would ever even be a 100 cars active at once"): the old light's 1 ms for 300 cars is not a limit for card `01a2a580a5e1`. Judge the cost at about 100 cars; no more optimising unless that shows a real frame-time problem.

## Soft headlights for every car (2026-12-23, card `01a2a580a5e1`)

Page https://artifacts.pardev.net/a/01a2a68056497028b8e1c978ef0b1f7a, branch `twin-headlights`, evidence `docs/checkpoints/twin-headlights/` on that branch.

- **THS1.** Merge the soft headlights? O1 merge (recommended) / O2 another pass.
- **ANSWER** (owner, 2026-12-23: "merge and continue"): THS1 O1 merge. "Continue" is read as the recommended next step of N1 to N4, listed with it: N1, the volcano, references first.

## Desert, tundra and swamp (2026-12-23, design note asked for in PQ15 O1)

Page https://artifacts.pardev.net/a/01a2a6c2fd4b700d82d7f19b8469aaad. Note `docs/superpowers/specs/2026-12-23-new-biomes-design.md`. References wait for these answers.

- **BQ1.** How a new ground meets grass. O1 a grass rim on each tile, hidden between tiles of the same ground, as forest does (recommended) / O2 separate border tiles, as the beach has.
- **BQ2.** Roads, rails and rivers there. O1 the grass versions for now (recommended) / O2 matching road tiles in the first round.
- **BQ3.** Which first. O1 desert (recommended) / O2 swamp / O3 tundra.
- **BQ4.** Tundra snow in summer. O1 old patches stay all year (recommended) / O2 winter only.
- **ANSWER** (owner, 2026-12-24: "approved use all recomendations"): BQ1 O1 grass rim hidden between tiles of the same ground; BQ2 O1 grass road, rail and river tiles for now; BQ3 O1 desert first; BQ4 O1 old snow patches stay all year.

## Volcano: references and eruption (2026-12-23, card `01a2a6bf30de`)

Page https://artifacts.pardev.net/a/01a2a6c2fd4b700d82d7f19b8469aaad. Spec `docs/superpowers/specs/2026-12-23-volcano-design.md`, references `assets-source/refs/volcano/` (ref-1 the tile at rest, ref-2 the crater close up, ref-3 the eruption look). ref-1 and ref-3 were re-rolled once for a taller cone. Known differences from the build: in ref-3 the lava starts halfway down, and in the game it runs from the crater lip; ref-2 sits on a bare black hexagon with a wider crater, and is for rock and crust detail only.

- **VQ1.** References. O1 approve all three (recommended) / O2 approve with changes / O3 re-roll.
- **VQ2.** When it erupts. O1 when its tile finishes rising, then on its own every 5 to 10 minutes (recommended) / O2 only when placed / O3 only when the player triggers it.
- **VQ3.** At rest. O1 a thin smoke wisp and a faint glow in the crater (recommended) / O2 fully dormant / O3 a visible lava lake.
- **VQ4.** How far lava runs. O1 down the three channels, inside the tile (recommended) / O2 stays in the crater / O3 into neighbouring tiles.
- **VQ5.** Ground at the rim. O1 green meadow (recommended) / O2 ash and black sand.
- **ANSWER** (owner, 2026-12-24: "approved use all recomendations"): VQ1 O1 all three references; VQ2 O1 erupts when placed, then every 5 to 10 minutes; VQ3 O1 thin smoke wisp and faint glow; VQ4 O1 down the three channels, inside the tile; VQ5 O1 green meadow.

## Desert references (2026-12-24, BQ3 O1)

Review page: https://artifacts.pardev.net/a/01a2a8b8b902778ba94839b2967cbdba

`assets-source/refs/desert/` (ref-1 the tile, ref-2 a group beside meadow, ref-3 the scatter set). Ref-2 was re-rolled once: the first drew gaps between the sand tiles and no outer grass rim.

- **DSQ1.** References. O1 approve all three (recommended) / O2 approve with changes / O3 re-roll.
- **DSQ2.** Scatter pieces in the first round. O1 all seven (recommended) / O2 three: tall cactus, dry shrub, large rock.
- **DSQ3.** Cracked clay patches. O1 on some tiles only (recommended) / O2 none.
- **ANSWER** (owner, 2026-12-24: "approved use all recomendations", after the desert page): DSQ1 O1 all three references; DSQ2 O1 all seven scatter pieces; DSQ3 O1 clay patches on some tiles only.

## Volcano sounds (2026-12-24, audio round 12)

`assets-source/audio/review.html`, round 12. Candidates only: none ships or plays until approved by ear. `volcano-hiss-1` is a second take (the first was near-silent). All three carry a gate so their tails settle.

- **VSQ1.** `volcano-rumble-1`: approve or reject.
- **VSQ2.** `volcano-burst-1`: approve or reject.
- **VSQ3.** `volcano-hiss-1`: approve or reject.
- **ANSWER** (owner, 2026-12-24: "all three volcano sounds approved"): VSQ1 to VSQ3 approved.
- **Shop bells re-opened** (owner, 2026-12-24, after listening again): "shop-bell-1 sounds like more of a digital beeping", "shop-bell-2 has a weird reverb", both to be regenerated. The page plays only shop-bell-1 and shop-bell-3 (shop-bell-2 was retired 2026-12-22 and is not on it), so the second note is read as shop-bell-3. Both keep playing until a replacement is approved. New takes: round 13, shop-bell-4 to -6.
- **ANSWER** (owner, 2026-12-24: "new shop bells approved"): shop-bell-4, -5 and -6 approved and in the pool; shop-bell-1 and shop-bell-3 retired.

## Volcano in the game (2026-12-24)

Branch `worktree-agent-a3f24d2dbcb9735a7` (piece, eruption and sounds together, `fe5db3d`), page https://artifacts.pardev.net/a/01a2a97565d476a0b3a8835eaeb1da58. Not merged. Full gates and a repeat of the close-camera timing were still running when the page went out. Whole-tile camera, eruption running, against rest: +0.33 ms p95 (worst round +0.37), proposed limit 0.75.

- **VER1.** Merge the volcano once the gates are green. O1 approve (recommended) / O2 changes needed.
- **VEQ1.** Near-black shaded side. O1 accept (recommended) / O2 lighten the rock.
- **VEQ2.** 4.5 m of flat meadow at the lava tongues, plan about 5 m. O1 accept (recommended) / O2 shorten the tongues.
- **VEQ3.** Lava light on the slopes at night. O1 leave it out (recommended) / O2 try a cheap painted glow, shown before and after.
- **VEQ4.** Resting smoke under reduced motion. O1 keep it hidden (recommended) / O2 show it.
- **VEQ5.** Sound levels: rumble 0.7, burst 0.9, hiss 0.5. O1 keep (recommended) / O2 change.
- **ANSWER** (owner, 2026-12-24: "approve all with recomendations"): VER1 O1 merge once the gates are green; VEQ1 O1 accept the shaded side; VEQ2 O1 accept 4.5 m; VEQ3 O1 no lava light on the slopes; VEQ4 O1 resting smoke stays hidden under reduced motion; VEQ5 O1 keep the sound levels.

## Desert in the game (2026-12-24)

Branch `worktree-agent-a04aeee88d09c02f1` (ground, edges, clay and all ten props, with the volcano merged in), page https://artifacts.pardev.net/a/01a2a9d1076e73229423323ad36e2d6c. Not merged. `kit-check`, `thumbs`, `checkall-ci` and `web-smoke` passed on MiniMac. First load +21 KB (5.7 MiB of the budget free). Frame time against meadow in the same world, High: about 1.4 ms more from above, a little less at play distance and near the ground (`docs/checkpoints/desert/perf/`). *Timed again 2026-12-26 with the timing fix (`docs/perf/retime-2026-12-26/`): the desert costs less than Meadow at all three cameras.*

- **DER1.** Merge the desert. O1 approve (recommended) / O2 changes needed.
- **DEQ1.** Straw tufts at the rim read only up close. O1 merge now, add a small straw-tuft piece as a follow-up (recommended) / O2 leave the rim / O3 add them before merging.
- **DEQ2.** One dune layout, on a regular grid seen from directly above. O1 accept for now (recommended) / O2 a second layout as a follow-up.
- **DEQ3.** The dry shrubs flicker at play distance (0.12 to 0.18 of their contrast against 0.02 to 0.05, camera still at 60 m). O1 accept if the video is fine (recommended) / O2 fix before merging.
- **DEQ4.** Large sandstone simpler than ref-3, near-black in shade. O1 accept (recommended) / O2 add chips and broken edges.
- **DEQ5.** Clay patches small and greyish. O1 accept (recommended) / O2 larger and warmer.
- **ANSWER** (owner, 2026-12-24: "approved, use recomendations"): DER1 O1 merge; DEQ1 O1 merge now, a small straw-tuft piece as a follow-up; DEQ2 O1 one dune layout for now; DEQ3 O1 shrub flicker accepted; DEQ4 O1 sandstone accepted; DEQ5 O1 clay accepted.

## Tundra references (2026-12-24)

`assets-source/refs/tundra/` (ref-1 one tile, ref-2 a group beside meadow, ref-3 the scatter pieces), page https://artifacts.pardev.net/a/01a2aa154f85730597597b73ec2af261. Tundra before swamp is the orchestrator's choice; the owner fixed only desert as first (BQ3). No modelling before approval.

- **TUQ1.** Use the three references. O1 approve all (recommended) / O2 redo some.
- **TUQ2.** Birch height (the images show about twice the hiker's height). O1 about 1 m (recommended) / O2 as in the images / O3 about 0.5 m.
- **TUQ3.** Scatter pieces in the first round. O1 all six (recommended) / O2 three: large boulder, one birch, stone heap.
- **ANSWER** (owner, 2026-12-24: "approved use recomendations"): TUQ1 O1 all three references; TUQ2 O1 birches about 1 m; TUQ3 O1 all six scatter pieces.

## Desert straw tufts in the game (2026-12-24)

Branch `worktree-agent-aedecabdaa1442483` at `295033a` (the DEQ1 follow-up), page https://artifacts.pardev.net/a/01a2aab0ab4274cfbcb22c555c2d3ba7. Not merged. `kit-check`, `checkall-ci`, `thumbs` and `web-smoke` passed on MiniMac. 10 to 16 more kit draws in a 16-tile desert world; frame time not measured.

- **STR1.** Merge the straw tufts. O1 approve (recommended) / O2 changes needed.
- **STQ1.** Density: about 44% of the rim is bare and the tufts sit mostly on the sand side; ref-1 is almost continuous. O1 keep (recommended) / O2 denser, new stills before merging.
- **STQ2.** Light winter snow on the tufts. O1 accept (recommended) / O2 more snow.
- **ANSWER** (owner, 2026-12-24: "Approved using the recommendation."): STR1 O1 merge; STQ1 O1 keep the density; STQ2 O1 light winter snow accepted.

## Tundra in the game (2026-12-24)

Branch `worktree-agent-a1b39c91fe6c6e89c` (ground, edges, old snow and all six props, with the straw tufts merged in; gated at `5e06af4`), page https://artifacts.pardev.net/a/01a2aae88645772baba75e58e5de7264. Not merged. `kit-check`, `thumbs`, `checkall-ci` and `web-smoke` passed on MiniMac. Frame time against meadow in the same world (21 tundra tiles, High): 2.2 to 2.6 ms more from the high play camera (11.5 ms), a little less at closer play distance and near the ground (`docs/checkpoints/tundra/perf/`). *Timed again 2026-12-26 with the timing fix (`docs/perf/retime-2026-12-26/`): 0.8 ms more at 1440p and 1.5 ms more at 4K from the high play camera.*

- **TUR1.** Merge the tundra. O1 approve (recommended) / O2 changes needed.
- **TUQ4.** Rim narrower and straighter than ref-1, olive grass seen only up close. O1 merge now, olive tufts as a follow-up with the straw's rim rule (recommended) / O2 leave the rim / O3 add them before merging.
- **TUQ5.** Old snow patches smaller and flatter than ref-1. O1 keep (recommended) / O2 larger before merging.
- **TUQ6.** Birches keep their leaves in winter. O1 keep (recommended) / O2 drop them, as a follow-up.
- **TUQ7.** Birch flicker at play distance (0.08 to 0.16 held, up to 0.22 drifting), and the smaller birch nearly vanishes at 420 m. O1 accept if the video is fine (recommended) / O2 fix before merging.
- **TUQ8.** Large boulder simpler than ref-3, flat lichen, near-black in shade. O1 accept (recommended) / O2 finer cracks and raised lichen.
- **TUQ9.** 2.2 to 2.6 ms more in the high view. O1 merge now, look for the cause as a follow-up (recommended) / O2 bring it down before merging.
- **ANSWER** (owner, 2026-12-24: "Approve with all recommendations."): TUR1 O1 merge; TUQ4 O1 merge now, olive rim tufts as a follow-up; TUQ5 O1 keep the snow patches; TUQ6 O1 birches keep their leaves in winter; TUQ7 O1 birch flicker accepted; TUQ8 O1 boulders accepted; TUQ9 O1 merge now, look for the cause of the high view's cost as a follow-up.

## Swamp references (2026-12-24)

`assets-source/refs/swamp/` (ref-1 one tile, ref-2 a group beside meadow, ref-3 the new scatter pieces), page https://artifacts.pardev.net/a/01a2aaf3e509745c871cc074bbcb7ebc. No modelling before approval. A tile has one base and one fixed pool layout, so a pool cannot run across tiles as in ref-2.

- **SWQ1.** Use the three references. O1 approve all (recommended) / O2 redo some.
- **SWQ2.** Pools. O1 two inventory tiles, with and without pools, as the crater has (recommended) / O2 one tile, always the same pools / O3 no pools in the first round.
- **SWQ3.** Dead tree height (the images show about 9 m). O1 about 6 m, the broken one 3 m (recommended) / O2 about 9 m.
- **SWQ4.** Scatter pieces in the first round. O1 all six (recommended) / O2 four, without the stump and the roots.
- **ANSWER** (owner, 2026-12-24: "o1 for all"): SWQ1 O1 all three references; SWQ2 O1 two inventory tiles, with and without pools; SWQ3 O1 tall dead tree about 6 m, the broken one about 3 m; SWQ4 O1 all six scatter pieces.

## Tundra olive tufts in the game (2026-12-25)

Branch `worktree-agent-a7062cc33769a2f23` (the TUQ4 follow-up, with the one-sample moss swell from the TUQ9 follow-up), page https://artifacts.pardev.net/a/01a2af34903e75548aa6ba65964e2e16. Not merged. All four gates passed on the tufts at `6a5293e` and run again on `a65c778` with the moss change. Frame time, 21 tundra tiles from the high play camera: 11.45 to 11.80 ms at 1440p, 18.6 to 19.1 ms at 4K.

- **TTR1.** Merge the tufts. O1 approve (recommended) / O2 changes needed.
- **TTQ1.** Tone. O1 keep the lighter one, the rim shows from the play camera (recommended) / O2 the darker, truer olive, a short rebuild.
- **TTQ2.** Light winter snow on the tufts. O1 keep, as with the straw (recommended) / O2 more snow.
- **ANSWER** (owner, 2026-12-25: "approved, merge the tufts with all recommendations"): TTR1 O1 merge; TTQ1 O1 keep the lighter tone; TTQ2 O1 light winter snow accepted.

## Swamp in the game (2026-12-25)

Branch `worktree-agent-a145c2281a0723f66` (both tiles, pools, edges and all six props; gated at `e43c42f`), page https://artifacts.pardev.net/a/01a2afecc46b72259d5bbe5cb213f794. Not merged. `kit-check`, `thumbs`, `checkall-ci` and `web-smoke` passed on MiniMac. Frame time against meadow in the same world (24 swamp tiles, High, high play camera): 9.2 to 12.5 ms at 1440p, 16.2 to 20.3 ms at 4K (`docs/checkpoints/swamp/perf/` on the branch).

- **SWR1.** Merge the swamp, both tiles and all six pieces. O1 approve (recommended) / O2 changes needed.
- **SWQ5.** Pool colour, brown at the shore and pale sky in the middle. O1 keep (recommended) / O2 darker and clearer, may look like holes from above again.
- **SWQ6.** Standing dark tufts at the rim and a paler sedge. O1 as a follow-up (recommended) / O2 before the merge / O3 leave both.
- **SWQ7.** The speckled glint on the peat and the faceted ice. O1 fix in the same follow-up (recommended) / O2 before the merge / O3 leave both.
- **SWQ8.** 3.3 ms more in the high view at 1440p, 4.1 ms at 4K. O1 merge now, then find and reduce it before the tufts (recommended) / O2 before the merge / O3 accept it.
- **ANSWER** (owner, 2026-12-25: "approved, merge the swamp with all recommendations"): SWR1 O1 merge both tiles and all six pieces; SWQ5 O1 keep the pool colour; SWQ6 O1 rim tufts and a paler sedge as a follow-up; SWQ7 O1 peat glint and faceted ice in the same follow-up; SWQ8 O1 merge now, reduce the high view's cost before the tufts.

## Swamp follow-ups (2026-12-26)

Branch `worktree-agent-a102c5c7ccbbee5c6` (rim tufts, paler sedge, frozen pools, with the cost and peat film branch `worktree-agent-a9b22f07532e1f49a` merged in, at `ce3dc97`), page https://artifacts.pardev.net/a/01a2b160bf0870f59b6f77ad02e105a4. ANSWER 2026-12-26: approved, merge with all recommendations (SWR2, SWQ9 to SWQ12, all O1). Frame time of the combined version against the live one (24 swamp tiles, High, high play camera, MiniMac): 12.65 to 12.75 ms at 1440p, 20.41 to 20.12 ms at 4K.

- **SWR2.** Merge the follow-ups. O1 approve all (recommended) / O2 changes needed.
- **SWQ9.** The new peat, dark and even. O1 keep (recommended) / O2 glossier; an earlier glossy version left a pale patch toward the sun.
- **SWQ10.** Soften the dark flecks where peat meets moss, and roughen the painted rim so the six sides show less at 110 m. O1 as a small follow-up (recommended) / O2 before the merge / O3 leave both.
- **SWQ11.** The remaining cost, about 3.5 ms over Meadow at 1440p and 4 ms at 4K. O1 accept it and look into the unexplained 1.8 ms separately (recommended) / O2 also drop tree and reed reflections from the pools, 0.3 ms at 4K / O3 also use coarser models nearer the camera on every tile, 1.1 to 1.5 ms at 4K in a cut-down test, visible.
- **SWQ12.** More snow on the winter tufts. O1 no, keep them like the tundra (recommended) / O2 yes, on both.

## Softer swamp ground (2026-12-26)

Branch `worktree-agent-a50dd00e93fcb02a2` at `e4a9912` (SWQ10), page https://artifacts.pardev.net/a/01a2b384f8fb7419bbb9bce20c5116bb. Not merged. Evidence `docs/checkpoints/swamp-blend/README.md` on the branch. Frame time against the live version, timed again with the timing fix in both builds: 9.92 to 9.91 ms at 1440p, 18.36 to 18.54 ms at 4K (medians; nine 4K pairs differ by 0.01 ms in the median).

- **SWR3.** Merge the softer ground. O1 yes (recommended) / O2 changes needed.
- **SWQ13.** Hide the six sides further. O1 no, leave them (recommended) / O2 rebuild the swamp ground with a wider rim, a larger job that moves the approved tufts.
- **SWQ14.** The softer moss edge up close. O1 keep (recommended) / O2 clear clumps near the camera only, as a follow-up.
- **ANSWER** (owner, 2026-12-26: "approved, merge the softer ground with all recommendations"): SWR3, SWQ13 and SWQ14, all O1.

## Swamp willow references (2026-12-26)

Owner request, 2026-12-26: "I really love willow trees. Can we add some to the swamp?" `assets-source/refs/swamp_willow/` (ref-1 the two trees, ref-2 the large one on a pool tile, ref-3 bark and leaves), page https://artifacts.pardev.net/a/01a2b3d46e5870589a1daf0310ae68f7. No modelling before approval.

- **WLR1.** Use the three references. O1 yes (recommended) / O2 redo some.
- **WLQ1.** Which trees. O1 the old broad one and the smaller leaning one (recommended) / O2 only the broad one.
- **WLQ2.** Height. O1 about 9 m and 6 m (recommended) / O2 about 7 m and 5 m.
- **WLQ3.** How many. O1 about one on every two swamp tiles (recommended) / O2 about one a tile, denser and dearer to draw.
- **WLQ4.** Where. O1 mostly beside the pools, leaning over the water where there is room, now and then on the plain tile (recommended) / O2 only beside pools / O3 anywhere on the peat.
- **ANSWER** (owner, 2026-12-26: "approved, build the willows with all recommendations"): WLR1 and WLQ1 to WLQ4, all O1.

## Storm frame budget, timed again (2026-12-26)

Report `docs/perf/retime-2026-12-26/README.md`. The saved 2,066-tile world at 2560x1440, High, on the MiniMac, 12 rounds with the timing fix and an idle GPU. A storm takes the typical frame from 17.71 to 18.17 ms (+0.46) and the p95 frame from 18.15 to 18.90 ms (+0.75). The limit is 0.75 ms at p95. Single rounds read +0.21 to +1.29, 4 of 12 over, and the likely range is +0.39 to +1.04, so it is neither a pass nor a fail.

- **SCQ3.** The storm's p95. O1 accept the storm as it is, and time it again before adding any storm cost (recommended) / O2 make the storm cheaper until p95 is clearly under 0.75 ms, which may change its look / O3 time more rounds first.
- **ANSWER** (owner, 2026-12-26: "o1"): O1. The storm stays as it is. Time it again before adding any storm cost.

## Swamp willows in the game (2026-12-26)

Branch `worktree-agent-aae9dec4be652b6dd` at `d9e90eb`, page https://artifacts.pardev.net/a/01a2b50aef7d71b09772bbae4738c6e3. Not merged. Evidence `docs/checkpoints/swamp-willow/README.md` on the branch. Median frame, High, MiniMac: the 24-tile group 9.91 to 10.08 ms at 1440p and 18.24 to 18.48 ms at 4K, a willow close up 7.78 to 8.51 ms at 1440p and 14.89 to 16.50 ms at 4K. No large world with many willows was timed.

- **WLR2.** Use the willows as they are. O1 yes (recommended) / O2 another round first: rounder arches, smoother joins at the trunk, lighter leaves.
- **WLQ5.** Winter leaves. O1 a dull straw colour with snow on top, changed before the merge and shown to the owner (recommended) / O2 keep the oaks' rust red.
- **WLQ6.** Frame cost. O1 accept (recommended) / O2 fewer leaves first, which thins the crowns.
- **ANSWER** (owner, 2026-12-26: "approved, merge the willows with all recommendations"): WLR2, WLQ5 and WLQ6, all O1. The winter leaves turn straw before the merge.

## Towns with pedestrians (2026-12-26)

Owner, 2026-12-26: "start on towns with pedestrians". Design note `docs/superpowers/specs/2026-12-26-towns-design.md`, references `assets-source/refs/town_street/` and `assets-source/refs/townsfolk/`, page https://artifacts.pardev.net/a/01a2b630b17b77afb5a0c15120ea57aa. Card `01a2b62c72ce`.

**Answered 2026-12-27: all O1** ("approved, use all recommendations"). The owner sees one walking person before the other looks are made.

- **TWR1.** Use the three street pictures. O1 yes (recommended) / O2 redo some.
- **TWR2.** Use the three people pictures (faces and proportions from ref-1 and ref-2, as ref-3 is more cartoon-like). O1 yes (recommended) / O2 redo some.
- **TWQ1.** First tiles. O1 a straight street and a three-way junction, bends next (recommended) / O2 only the straight street / O3 also bends and a market square before anything ships.
- **TWQ2.** Looks. O1 six, each with several clothing colours (recommended) / O2 three.
- **TWQ3.** How busy. O1 about six people on a street tile, up to 200 in a world on High (recommended) / O2 about three a tile, up to 100.
- **TWQ4.** Crossing the road. O1 not at first, crossings where cars stop come next (recommended) / O2 in the first version.
- **TWQ5.** The bakery and house tiles. O1 leave them for now (recommended) / O2 add pavements in the first version.

## The first townsperson (2026-12-27)

Page https://artifacts.pardev.net/a/01a2b89e0a4b738c86dd67866d43a5ca. Branch `towns` (worktree `.claude/worktrees/towns`, not merged). Card `01a2b62c72ce`. **Answered 2026-12-27** ("slow walk by 20% use O1 for others"): TPR1 O1, TPQ1 slow the walk by 20 %, TPQ2 O1.

- **TPR1.** Is he right? O1 yes, make the other five to match (recommended) / O2 change something first.
- **TPQ1.** His walk. O1 keep it (recommended) / O2 change it, for example slower or with a smaller arm swing.
- **TPQ2.** More buildings, so a long street repeats less. O1 add three versions now: a sage-green shopfront, a cream-painted shop and a mirrored house (recommended) / O2 ship with these two and add more later.

## The finished town (2026-12-27)

Page https://artifacts.pardev.net/a/01a2b947b7b874b091d301635d511021. Card `01a2b62c72ce`. Timing: `docs/perf/town-crowd-2026-12-27/`. **Answered 2026-12-27** ("approved, use all recommendations"): all O1. Merged.

- **TMR1.** Ready to merge? O1 yes, live once every check passes (recommended) / O2 change something first.
- **TMQ1.** People out at night. O1 about a third by midnight, as built (recommended) / O2 more or fewer.
- **TMQ2.** Sounds. O1 merge without, then footsteps and street sounds for approval by ear (recommended) / O2 wait for them.
- **TMQ3.** Next for towns. O1 bends, then crossings where cars stop (recommended) / O2 crossings first / O3 something else.

## Town sounds (2026-12-27)

Page https://artifacts.pardev.net/a/01a2b9ef3eda764bb19cfaea0172d16d. Card `01a2b9dccc3d`. **Answered 2026-12-27** ("sounds approved"): TSR1 and TSR2 O1. TSQ1 was not answered on its own, so the level stays as in the previews.

- **TSR1.** Footsteps, five. O1 approve all (recommended) / O2 reject, with what is wrong.
- **TSR2.** Street sounds: milk can, window, apple crate, pigeons. O1 approve all four (recommended) / O2 name the ones to reject.
- **TSQ1.** Footstep level beside the player. O1 as in the previews (recommended) / O2 quieter / O3 louder.

## Town crossings in the game (2026-12-28)

Page https://artifacts.pardev.net/a/01a2bbcef27673809b2dc679fb5786e8. Card `01a2b9dccfcd`. **Answered by the owner on 2026-12-28: "Approved", taken as O1 for all three.** Frame rate measured (`docs/perf/town-crossings-2026-12-28/`), merged.

- **TXR1.** Ready to merge? O1 yes, live once every check passes and the frame rate has been measured (recommended) / O2 change something first.
- **TXQ1.** The beacons' bands blur together from about 140 m, since the approved post is slim. O1 keep it (recommended) / O2 a thicker post, less like the approved picture.
- **TXQ2.** Cars stuck in a jam. O1 fade out after 90 seconds and reappear parked where they were going, never while the player drives (recommended) / O2 leave them stuck.

## Town crossings: pictures and plan (2026-12-27)

Page https://artifacts.pardev.net/a/01a2bb488422749a992fd538c8a65526. Plan `docs/superpowers/specs/2026-12-27-town-crossings-design.md`. Card `01a2b9dccfcd`. **Answered by the owner on 2026-12-27: "Approved", taken as O1 for all five.**

- **TCR1.** Use the three pictures? O1 yes (recommended) / O2 redo some.
- **TCQ1.** Where crossings are. O1 a new tile, so the player decides (recommended) / O2 every straight town street.
- **TCQ2.** Do cars stop for the player on foot at a crossing? O1 yes (recommended) / O2 only for townspeople.
- **TCQ3.** The player's own car. O1 held at the bars while someone is crossing (recommended) / O2 the player must stop it.
- **TCQ4.** The beacons at night. O1 a steady amber glow (recommended) / O2 a slow blink, which needs new shader work.

## Street bends (2026-12-27)

Page https://artifacts.pardev.net/a/01a2ba600fb272d996df8201491b0bf3. Card `01a2b9dcce4d`. **Answered by the owner on 2026-12-27: "Approved", taken as O1 for all three.** Merged.

- **TBR1.** Ready to merge? O1 yes, live once every check passes (recommended) / O2 change something first.
- **TBQ1.** The sharp bend's outer pavement. O1 keep the straight back edges, one for each building (recommended) / O2 a smooth curve, with small gaps of grass in front of the buildings.
- **TBQ2.** The inside of the sharp bend. O1 open grass, no room for a building (recommended) / O2 something small, such as a tree or a bench.
