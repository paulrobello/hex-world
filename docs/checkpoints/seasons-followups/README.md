# Seasons follow-ups: autumn toward orange and red (SQ11 O2), wildflowers under winter snow (SQ8 O2), and the owner's answers to SFQ1-SFQ5

`sheet.jpg` pairs each `before/` still with its `after/` still. Both sets come from the same scripts (`followups-kit.json`: the kit showcase; `followups-play.json`: the seasons day-night patch with agents paused), cameras and fixed clocks, natively on the MiniMac (Apple M6) at 1280x800. The before set ran the base binary (`e23f2a9`, main at the rebase) in a checkout of that commit, because `kit_material.wesl` loads at run time from the checkout's `assets/`. Both sets were re-shot after the owner's answers (2026-12-22), so `after/` shows the answered state. The after set is `make shots-seasons-followups`. `*-shots.json` record each run's host load. `python3 sheet.py` rebuilds the sheet.

## Autumn tints (SQ11 O2)

The two autumn arms of `hooks.wesl` `season_tint` now push the leaf green to orange and red:

| Index | Before | After | Oak leaf, red over green (before, after) | Oak leaf brightness vs summer (before, after) |
|---|---|---|---|---|
| 1, early autumn | (1.30, 0.80, 0.30) | (2.30, 0.50, 0.15) | 0.9, 2.5 | 86%, 74% |
| 2, late autumn | (1.15, 0.48, 0.20) | (2.40, 0.28, 0.12) | 1.3, 4.6 | 57%, 57% |

The ratios are worked from the oak leaf albedo's mean linear colour (0.053, 0.098, 0.013). A 1.5 m world cell picks early or late per tree part, as before.

- **The tinted colour is clamped to 1.** The red boost would lift bright foliage (wheat, flower petals, marram) past an albedo of 1. The clamp sits inside the season branch, so summer is untouched.
- **Conifers are unchanged.** They take index 0 in autumn (`FLAG_EVERGREEN`).
- **Leafy plants take these tints**: oaks, hedges, verge bushes, forest shrubs, ferns, lilies, the station flowers and the wildflowers.
  - The oaks read orange (`kit-autumn-oaks`, `kit-autumn-grove`, `play-autumn-oak`).
  - The hedges and the dark verge bushes go dark brown, not orange (`kit-autumn-hedge`, `kit-autumn-verge`). Their leaf albedo is about a third of the oak's red, so the red boost only reaches brown. The owner accepted the brown (SFQ5 O1).
- **The grasses and crops turn straw instead** (owner SQ3 O1, below).

## Straw autumn on wheat, marram and reeds (SFQ3 O1)

A new slot flag, `FLAG_STRAW` (`hooks::is_straw`: `wheat_field`, `beach_dunegrass*`, `river_reeds*`, `reed_bed`), sends those slots to a new autumn index, 8, in place of the leaf indices 1 and 2. `kit_material.wesl` first moves the texel 0.75 of the way to its own luminance (scaled by the `season_tint=` dial), then multiplies by the straw arm (1.42, 0.96, 0.30), a hue of unit luminance. The green reeds and marram therefore turn straw, and the gold wheat stays gold rather than going orange. Spring and winter on these slots are unchanged.

The ripe wheat in autumn, as the mean sRGB of the field in `kit-autumn-wheat` (the same 680 x 150 pixel window in each frame):

| State | Field colour (sRGB) | Red over green |
|---|---|---|
| Summer | (170, 159, 97) | 1.07 |
| Autumn on main, the first yellow-olive tints | (179, 143, 61) | 1.25 |
| Autumn with the SQ11 orange tints, round one | (194, 122, 50), bright orange | 1.58 |
| Autumn now, the straw index | (171, 153, 85), gold straw | 1.12 |

The wheat albedo's mean linear colour moves from (0.312, 0.196, 0.050) in summer to (0.335, 0.198, 0.051) under the straw index (red over green 1.59 and 1.69: nearly its summer gold, a touch warmer). Under round one's orange arm it was (0.625, 0.098, 0.007), red over green 6.4. The marram goes from grey-green to straw (`kit-autumn-dunes`). The reeds have no frame, but by the same arithmetic on their albedo they go from green (red over green 0.56) to straw (about 1.3).

## Wildflowers under snow (SQ8 O2)

The wildflower pieces (`wildflower_clump*`, `wildflower_single*`) and the station's flower boxes (`rail_station_flowers`, owner SFQ4 O1) take a new slot flag, `FLAG_WILDFLOWER`. Under lying snow, `kit_material.wesl` does two things:

- **Dulls the petals.** They fade toward a straw of their own brightness, by min(1.5 × snow, 1). At the default winter cover (0.85) they are fully dulled.
- **Buries them.** Snow covers 1.0 × snow of every face, with no up-facing term (owner SFQ2 O2 raised it from 0.75). The petal cards stand upright, which is why the old up-facing cover left them in full colour.

In the frames (`play-winter-flowers`, `kit-winter-flowers`) the clumps lose every petal colour and nearly vanish: at the default winter cover (0.85) each face is 85% snow, and what remains reads as faint grey tufts a little darker than the snow around them (an upright card is lit less than the flat ground). The station's red flower boxes go white under the snow (`kit-winter-station`), and stay red in autumn (`kit-autumn-station`: the boxes are foliage too, so the red arm deepens their red slightly; the frame's main change is the oak behind the station turning orange).

Spring, summer and autumn are unchanged, since no snow lies. The effect follows the lying snow, so the `snow_cover` dial moves it, and snow fallen in another season dulls the flowers too. The flag is a uniform bit, not a pipeline key, so a season change still compiles no pipeline. Hiding the flowers outright would need either a discard (which leaves holes in the depth prepass and keeps their shadows) or a vertex-stage burial (which needs the weather buffer in the vertex stage, a bind-group layout change). See SFQ2.

## Summer parity

Summer is untouched: every new term sits behind the season branch or the lying-snow branch, and clear summer enters neither.

- **Thumbnails.** `make thumbs` on the MiniMac reference (exit 0, 1-minute load 5.6 before and 3.4 after) left every `assets/thumbs/` file unchanged, and the regenerated contact sheet's SHA-256 equals its committed LFS object id (`85ef453e…`).
- **Play frames (agents paused).** Before and after summer frames differ by at most 14 pixels of 1.02 M by more than 8/255 (`play-summer-close`; the other three are under 8/255 everywhere), which is the JPEG and run-to-run floor.
- **Kit frames.** The kit scenario runs its animals and wind live, so its summer frames show scattered speckle on the cow, leaf edges and far roofs (`kit-summer-oaks`: 529 pixels over 8/255, mean 0.28/255). The wheat, marram, wildflower and station frames are byte-identical.

Capture loads (1-minute, before and after each run, as `*-shots.json` records them). Each run started only once no `hex-app` or `hex-world` game process was running and the 1-minute load was 15 or below; another agent's perf-precip runs launch their own `hex-world` process, so the check covered them too: before kit 4.1 and 33.8, before play 14.0 and 12.9, after kit 12.1 and 19.9, after play 8.6 and 5.6. Other agents' cargo builds started on the MiniMac during both kit runs. The guard can only hold a run's start, so those two ended over 15. These are stills, not timings, and the summer frames above still match within the earlier run-to-run floor, so the load did not change what was rendered.

## Owner questions

Answered by the owner on 2026-12-22 (`docs/review/2026-12-20-owner-queue.md`): SFQ1 O1 (keep), SFQ2 O2 (buried deeper), SFQ3 O1 (straw index for wheat, marram and reeds), SFQ4 O1 (station flowers dull under snow), SFQ5 O1 (accept the brown). This set shows those answers. The questions as asked:

- **SFQ1. Autumn strength.**
  - O1 (recommended): keep the tints as shot.
  - O2: more red (a lower green multiplier on both arms).
  - O3: less, toward amber. The live `season_tint=` dial (0 to 2) previews either way without a rebuild.
- **SFQ2. Wildflowers in winter.**
  - O1: dulled to grey tufts, as shot.
  - O2 (recommended): buried deeper, so the tufts nearly vanish into the snow (a higher `WILDFLOWER_SNOW` cover share in `kit_material.wesl`, a one-constant change with no new pipeline).
  - O3: hidden outright. This costs a vertex-stage weather binding, a layout change.
- **SFQ3. Which plants take the new autumn tint.** Today every deciduous foliage slot does: hedges, verge bushes, forest shrubs, ferns, wheat, marram, reeds, lilies, station flowers and wildflowers.
  - O1 (recommended): keep it for leafy plants (oaks, hedges, bushes, shrubs, ferns), and give the grasses and crops (wheat, marram, reeds) their own straw autumn index, as the meadow grass has.
  - O2: everything keeps the new tint, as shot.
  - O3: only the trees take it.
- **SFQ4. Station flower boxes in winter.** `rail_station_flowers` keeps its colours under snow, because it is not a wildflower piece.
  - O1 (recommended): dull it the same way, adding it to `FLAG_WILDFLOWER`.
  - O2: keep it as is.
- **SFQ5. Hedges and dark bushes in autumn.** They go dark brown, not orange (`kit-autumn-hedge`).
  - O1 (recommended): accept the brown. Hawthorn and blackthorn hedges brown and drop rather than flare.
  - O2: lift the autumn brightness of dark-albedo slots so they read orange like the oaks.
