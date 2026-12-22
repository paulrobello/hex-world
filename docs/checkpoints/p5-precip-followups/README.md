# P5 precipitation follow-ups: weather fog start (PQ-E O1) and sea rain rings (PQ-F O1)

`sheet.jpg` pairs each `before/` still with its `after/` still. Both sets come from the same script (`followups.json`, written by `../p5-precip/make_shots.py`), cameras, save (`docs/perf/post-arc001-2026-10-16/local-world.hexworld`) and fixed clocks, natively on the MiniMac (Apple M6) at 1280x800, High, `--tilt off`. The before set ran the pre-change binary in a checkout of `99ce269`, because the water shader loads at run time from the checkout's `assets/`. The after set is `make shots-precip`'s follow-up run, re-run whole on the final sea-ring shader; the frames it left byte-identical (dry sea, walk clear and fog) keep their first-run files. `*-shots.json` record each run's host load (1-minute load 14.9 to 14.7 before, 3.3 to 4.2 after). `python3 sheet.py` rebuilds the sheet.

The play camera here is the orbit camera at the default play pose's pitch and distance (41°, 145 m), not photo mode, because walk mode refuses to start in photo mode.

## Weather fog start (PQ-E O1)

The PQ5 start (1,500 m past the view anchor) lay past every world the game builds, so weather fog never showed. Now:

- **The fog dial and a storm bring the start in.** The fog dial, and a storm at 0.8 of its intensity, pull the linear fog's start from 1,500 m past the view anchor (where the view meets the ground) to the anchor itself by fog 0.5. The end sits `300 m / fog` past the anchor (`hex_render::hooks::weather_fog`).
- **The near half of the view stays clear.** At the anchor the fog's share is 0 for every dial value (`fog_dial_brings_the_start_in_to_the_view_anchor`).
- **At the default play camera** (anchor 145 m, top of the frame 154 m past it), the share of fog in the farthest ground is (`weather_fog_reads_at_play_distance`):

  | Weather | Share at the far edge |
  |---|---|
  | Fog 0.6 | 22% |
  | Fog 1.0 | 49% |
  | Storm 1.0 | 39% |

- **Storm fog is darkened by half** (`STORM_FOG_DARKEN`) so it does not glow over the storm's dimmed land (`storm_fog_is_darker_than_plain_fog`).
- **Unchanged:**
  - clear weather (`fu-play-clear`, `fu-sea-play-dry` and `fu-walk-clear` are byte-identical before and after);
  - rain and snow alone, which keep the horizon band clear to 1,500 m past the anchor (`fu-play-rain-1.0`: a 0.09/255 mean difference, the run-to-run noise floor);
  - the hour's dawn and dusk fog (`fog_starts_at_least_1500_m_out_at_every_hour`).
- **Walk mode:** the walker's eye looks level, so its anchor is about 12 m out. Fog 0.6 greys only the far town on the horizon band (`fu-walk-fog-0.6`: the rows around the horizon change by 2.5/255 on average, the meadow in front by nothing).
- **Far orbit:** the 2,500 m orbit moves the range out with its anchor, so it stays clear, like the hour's fog.

## Sea rain rings (PQ-F O1)

Before, a sea ring grew to 0.5 m across at most and the sea's ripples swamped it. The sea now evaluates the river's ring field (`wc::rain_ring`, unchanged) at `p / 10` and on a 0.4x clock:

- each ring grows to 5 m across over 2.25 s;
- its tilt is 1.5 times the river's;
- its crest takes foam: 0.9 of the tilt, capped at 0.6 (`water.wesl` `ring_foam`).

A steeper tilt alone (tried at 3x) refracted the bed's sand into orange arcs along the ring fronts, which is why the crest whitens instead. Rivers keep the original rings (`fu-river-rain` differs by 0.11/255, the noise floor). A harbour basin's calm scales neither ring (`sea_rain_rings_are_larger_and_stronger_than_the_rivers` pins the shader source). At rain 0 the rings and their foam are exactly 0.

- `fu-sea-close-rain` (6 m): large, soft white rings.
- `fu-sea-play-rain` (play distance): separate small rings over the sea (the sheet's 2x crop).
- **Why 10x.** At the play camera a pixel covers about 0.15 to 0.25 m of sea. At 6x (rings up to 3 m, a crest band about 0.36 m wide) the crest was 1 to 2 pixels wide and aliased into speckle. At 10x (a 0.6 m band) the rings read individually. 12x read too, but its rings swamp the 6 m close-up.

## Performance (owner PQ11: up to 0.75 ms p95 at High over clear)

Measured with `e2e/perf-precip-native.mjs` on the MiniMac M6:

- **Setup:** native release, High, 2560x1440, `--gpu_timing on`, the same save, 3 interleaved rounds per arm. Data in `docs/perf/p5-precip-followups/`.
- **New options:** `PRECIP_ARMS` adds fog 0.6 and storm 1.0 arms, and `PRECIP_CAMERA=sea` uses the play-distance sea camera.
- **Paired runs:** the final tip (sea rings 10x) and the before binary (`99ce269`, run in its own checkout so it loads its own `water.wesl`) ran back to back on each camera (`precip-perf-paired-*.json`).
- **Load guard:** every sample was taken at a host 1-minute load of 1.7 to 3.5 before and after (the first round, 3.0 to 14.0). None was discarded.

| Camera, weather | Build | Clear total p95 (ms) | Weather total p95 (ms) | Delta total p95 | Delta `transparent` p95 |
|---|---|---|---|---|---|
| river, storm 1.0 | tip | 19.64 | 20.84 | +1.20 | +1.50 |
| river, storm 1.0 | before | 19.94 | 20.77 | +0.83 | +1.50 |
| sea (play distance), rain 1.0 | tip | 24.05 | 24.34 | +0.30 | +0.40 |
| sea (play distance), rain 1.0 | before | 24.07 | 24.47 | +0.40 | +0.42 |
| river, rain 1.0 (first round, sea rings 6x) | tip | 20.69 | 20.89 | +0.20 | +0.50 |
| river, fog 0.6 (first round) | tip | 20.69 | 20.18 | -0.52 (noise) | -0.01 |

- **Rain, fog and the sea rings are within budget.**
  - Rain adds +0.20 to +0.30 ms total p95.
  - Fog adds nothing: it is the same per-pixel fog term with different uniforms.
  - The sea rings cost nothing measurable: at the sea camera the tip's rain frame (24.34 ms p95) is no slower than the before binary's (24.47 ms), and the particle segment is the same.
- **Storms are over budget, and were before this change.**
  - A storm costs +1.50 ms in the `transparent` segment on both binaries, and its absolute total p95 is the same (20.84 and 20.77 ms). The total deltas differ only through the clear arms' noise.
  - The particles draw in that segment. A storm rains at full intensity with lightning on, about three times rain's segment cost.
  - The P5 perf table measured rain and snow only, so this was not seen before. See Q4.

## Owner questions

- **Q1. Fogged land against an unfogged sky.** Distance fog greys the land only, so at the horizon the grey land ends against the noon sky's own dark colour (`fu-horizon-fog-0.6`, `fu-horizon-storm`). Options:
  - **O1 (recommended):** keep it. It is the existing horizon model, and storms already grey the sky through cover.
  - **O2:** tint the sky toward the fog colour near the horizon under weather fog. This is a `sky.wesl` change, with its own review.
- **Q2. Sea ring size.** Rings up to 5 m across read as rings from the play camera and look large and soft from 6 m. Options:
  - **O1 (recommended):** keep 10x (`SEA_RING_SCALE`).
  - **O2:** 8x, finer close up, nearer the speckle limit at play distance.
- **Q3. Light fog in play.** Below fog 0.4 the start lies past the far edge of a play view (fog 0.3 starts 600 m past the anchor), so light fog shows only on the horizon. Options:
  - **O1 (recommended):** keep it, so light fog is a horizon haze.
  - **O2:** reach the anchor at fog 0.3 instead of 0.5, so light fog also greys the far town.
- **Q4. Storm frame cost.** A full storm adds about 1.5 ms p95 in the particle segment at High, against the 0.75 ms budget, and did so before these follow-ups. Options:
  - **O1 (recommended):** a follow-up card to find what a storm draws beyond rain 1.0 (streak length or count under the storm's wind, the lightning boost) and bring it under 0.75 ms.
  - **O2:** accept storms above budget as a rare state.
