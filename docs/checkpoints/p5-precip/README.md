# P5 precipitation: owner review

`sheet.jpg` is the review sheet: the town under each weather, the horizon under clear, fog, storm and a lightning pulse, and the close-ups. Every still beside it is a native capture on the MiniMac (Apple M6) at 1280x800, High, `--tilt off --clock fixed --water_clock fixed`, in photo mode (DOF off, agents running) at noon, made by `make shots-precip` (`scripts/shots/targets.json`). `make_shots.py` writes the three scripts. `sheet.py` builds the sheet. `*-shots.json` record each run's host load and every frame's mean, luma and contrast. The older `play-*.png`, `water-*.png`, `photo-weather.png` and `weather-popover.png` are the first captures (`80fdba7`, `48a0d6d`): one meadow tile on the void and the web HUD controls. The `precip-*` stills supersede the play ones.

## The world and the cameras

- **World:** the saved 2,066-tile world (`docs/perf/post-arc001-2026-10-16/local-world.hexworld`): rivers through forest, a town of houses and roads with driving and parked cars, beach and sea, all on level 0.
- **Empty cells:** the save has 41 of them, which draw as black hexes. Most lie in a band between the town and the coast, and 32 accept no tile at all. No frame shows one.
- **Coverage:** because of that band, the sea and the beach have their own close-ups rather than sharing the town overview.
- **Aiming:** each camera is aimed with the engine's own hex placement (`hex_core::Axial::to_world`) over the save's tile list (`world-tiles.json`). It is then ray-cast against that list before the script is written.
- **The check:** the target cell must hold the named tile, the frame must show its subjects, and it must show none of the empty cells. A low camera may not stand over a forest or house cell.
- **What went wrong before:** the earlier run's cameras used the same formula. They missed because they were aimed at cells near the origin that are beach, sea and empty cells in this save.
- **Tunnel:** the tunnel frames build the elevation checkpoint's world (road tunnel from (2, 2) to (4, 2)).

## What each frame shows

| Frames | What to look at |
|---|---|
| `precip-clear`, `-rain-0.6`, `-rain-1.0`, `-snow-0.6` | The town and river from the play camera. The rain frames set the surface fully wet (`wetness` 1) so the look does not depend on how long it rained. In rain the meadow goes dark and glossy and takes the sky's reflection. In winter the season itself lays 0.85 of snow (`season.season_snow`), so with snow 0.6 falling and 0.6 lying the surface is fully covered (`season.snow` 1.0 in `precip-snow-state.json`). |
| `precip-horizon-clear`, `-fog-0.6`, `-storm` | A low view over the town's north-west corner, with the sky above. The storm greys the sky and the light and raises the cover to at least 0.85. Fog 0.6 leaves this frame unchanged (see Known limits). |
| `precip-flash-00` to `-11` | Twelve consecutive frames (1/60 s apart) over one lightning pulse, timed from the pulse schedule. The sheet shows the brightest. Mean luma is 0.208 before the pulse, rises over 4 frames to 0.244 at `precip-flash-06` and has faded to 0.230 by `-11`. |
| `precip-close-river-dry`, `-river-rings` | A river reach from 24 m. |
| `precip-close-sea-dry`, `-sea-rings` | The shallows from 6 m, for the rain rings on the sea. |
| `precip-close-ground-dry`, `-ground-wet` | A road and meadow, dry and in rain 1.0. Rain darkens the asphalt and the grass. |
| `precip-close-ground-snow`, `-roofs-snow`, `-river-ice-snow` | Winter snow: the road and its cars (PQ-A), the houses, the frozen river under snow. |
| `precip-tunnel-dry`, `-tunnel-rain`, `-tunnel-inside-rain` | The tunnel's east mouth dry and in rain 1.0, then the view from inside the bore toward that mouth. From outside, rain falls in front of the portal and none under the arch. From inside, the bore floor is dry and no streak falls in it. The opening itself draws black from inside, as in the `open_tunnels` checkpoint, so the frame cannot show the rain outside. |
| `precip-*-state.json` | The weather per step (`play.weather`). `precip-cleared-state.json` shows the cover back at 0 after clearing every dial (PQ-B, fixed in `b2bb139`). |

## Known limits

- **Weather fog is invisible on this world, and on every world the game builds today (finding for PR1).**
  - Weather fog never starts nearer than 1,500 m past the view anchor, where the view meets the ground (owner PQ5 O1, `hooks::WEATHER_FOG_MIN_START`).
  - The 2,066-tile world is about 1.4 km across, so no land in it lies that far past the anchor. A farther camera does not help, because the start moves out with the anchor.
  - So `precip-fog-0.6` matches `precip-horizon-clear`. Making fog visible needs a nearer start than PQ5 chose, which is the owner's call.
- **Fog and storm reach the sky's own colour only through cover.** At noon under a clear base the sky behind the world stays the backdrop colour.
- **Wet meadow gloss.** In rain the ground and grass take a strong, wavy sky reflection (`precip-rain-1.0`, `precip-close-ground-wet`, the meadow in `precip-close-river-rings`). Whether that sheen is too strong at the play camera belongs under PR1.
- **Rain on water.** On the river, rain 1.0 reads as a bright sparkle field. On the sea it darkens the water and breaks up its caustic highlights rather than drawing distinct rings (`precip-close-sea-rings` from 6 m). The rings exist on the sea path (`rain_ring` feeds the sea's detail normal too), but each one grows to 0.5 m across at most and fades as it grows, and the sea's own ripple detail swamps them. The ring size and strength also belong under PR1.
- **Thunder is an engine event, not yet a sound.** A `thunder` event fires at the start of every lightning pulse (`sim::publish_thunder`; native runs log `event: {"type":"thunder","storm":1.0}`), and the bridge carries it. No audio cue plays it yet: Task 8 (rain and thunder audio) waits on PQ-D and the owner's ear.

## Performance (owner PQ11: up to 0.75 ms p95 at High over clear)

Measured with `e2e/perf-precip-native.mjs` on the MiniMac M6:

- **Setup:** native release, the same 2,066-tile save, 2560x1440, `--gpu_timing on`, a camera 12 m up by the forest and river so the particle box fills the view.
- **Arms:** clear, rain 1.0 (`wetness` 1) and snow 1.0, interleaved over 3 rounds per tier.
- **Load guard:** host 1-minute load had to be at most 15 before and after every sample. It ran between 2.26 and 3.94, and no sample was discarded.
- **Data:** `docs/perf/p5-precip/precip-perf.json`.

| Tier | Weather | GPU total p95 (ms) | Delta over clear, total p95 | `transparent` segment p95 (ms) | Delta over clear, segment p95 |
|---|---|---|---|---|---|
| High | clear | 19.62 | | 0.59 | |
| High | rain 1.0 | 20.03 | +0.41 | 1.08 | +0.49 |
| High | snow 1.0 | 20.02 | +0.40 | 1.06 | +0.47 |
| Low | clear | 12.56 | | 1.82 | |
| Low | rain 1.0 | 13.13 | +0.57 | 2.16 | +0.34 |
| Low | snow 1.0 | 13.17 | +0.60 | 2.10 | +0.28 |

- **Within budget in the stamps:** every case is under 0.75 ms, both in the GPU total and in the `transparent` segment where the particles draw. The High result agrees with an earlier load-guarded 2-round run on the same code (+0.50 and +0.43 ms segment).
- **Why Low reads high:** Low's p95 is dominated by an occasional slow frame in every arm, which is why its clear p95 is above its p50 by 9 ms.

Metal GPU-timing stamps are flagged untrusted (`diag().gpu.trusted` false; on the base M4 the per-segment split disagreed with a Metal System Trace by 2-3x). So the High rain case was also measured from a Metal System Trace:

- **Method:** `scripts/perf/low-camera-trace.sh native`, the same camera, save and flags, 4 s recorded 30 s after launch, clear and rain 1.0 interleaved, 2 rounds, load-guarded.
- **Discarded:** round 1, because another agent's test build drove the load to 35.8 during its clear run.
- **Data:** `docs/perf/p5-precip/precip-metal-trace.json`.

Round 2 (load 9.88 before and 5.58 after):

| Trace measure, High | Clear (ms) | Rain 1.0 (ms) | Delta |
|---|---|---|---|
| `main_transparent_pass_3d` encoder, GPU time per frame | 0.041 | 0.415 | +0.374 |
| GPU busy per frame, whole process | 15.94 | 16.23 | +0.28 |
| Trace's `transparent` segment (between the timing markers) | 0.587 | 0.996 | +0.41 |

- **Verdict:** the trace agrees with the stamps. Rain at High costs about 0.37-0.41 ms of GPU time, half the 0.75 ms budget.
- **Shading unchanged:** the particles keep the full `apply_pbr_lighting` shading. No case needed the lighter shading class.
- **Snow not traced:** snow was not traced. Its stamped cost matches rain's within 0.02 ms, with fewer particles (6,000 against 8,000).

## Owner questions

- **PR1. Approve P5 precipitation for merge?** Branch `worktree-agent-a529fd8ac016845c0`: Tasks 1-7, the PQ-B fix and this evidence. Rain and thunder audio (Task 8) stay out until PQ-D is answered.
- **PQ-A. Cars take live snow in winter.**
  - Today a car's material takes the stronger of its static hook and the world's lying snow and wetness (`receivers::apply_car_surface`), so in winter snow driving cars turn white like the roofs (`precip-close-ground-snow`).
  - Keep it, or keep cars wet-only so they stay readable against the snow?
- **PQ-C. The particle look.** Current values:
  - Rain streaks: alpha 0.32, 0.45 m long and 2.4 cm wide (both grow 2% per metre the box anchor sits ahead of the eye), falling at 9 m/s, drift 0.6 of the wind.
  - Snow flakes: alpha 0.85, radius 3.5 cm × 0.7–1.3 (same growth), falling at 1.1 m/s, drift 1.6 of the wind, swaying 0.35 m.
  - Counts per tier (rain / snow): Low 2,000 / 1,500, Medium 4,000 / 3,000, High 8,000 / 6,000, Ultra 12,000 / 9,000, in a box 40, 50 and 60 m across.
  - Reduced motion keeps a quarter at half speed.
  - Keep, or change any of them?
- **PQ-D. Thunder at the start of each lightning pulse.**
  - The engine sends `thunder` on each pulse's rising edge: about one pulse every 23 s in a full storm, never two within 8 s. It also fires under reduced motion, where the flash is off.
  - PQ7 O1 already chose distant thunder one-shots that follow each pulse after a delay, each approved by ear.
  - Is the pulse start the right trigger for that delay, and should thunder still sound under reduced motion?
