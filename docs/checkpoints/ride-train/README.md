# Ride the train (PRD P8, phase 1 of the ride and drive design)

Status: approved for merge (owner, 2026-12-23: "o1 for all"; answers in `docs/review/2026-12-20-owner-queue.md`). In walk mode, E boards a train in reach, standing or moving, and E gets off.
`make shots-ride-train` reproduces the `ride-*` stills that have a state dump beside them (three scripted runs from
`make_shots.py`, then `check.mjs`, which reads the dumps). Seed 1, fixed clocks. Not made by that target:
`ride-hint-*.jpg` (copied from the `e2e/ui.mjs` run), `bend-strip.jpg` (a montage of `ride-bend-0` to `-7`),
`tunnel-before-after.jpg` (fixed-camera pairs, before and after the turf fix), `arch-joint-sky.jpg` and `seats/`, which used a temporary seat
override that is no longer in the code, so those stills cannot be made again from this tree.

## Look at these first

| Still | Shows |
|---|---|
| `ride-open.jpg` | The engine seat on open track |
| `ride-veranda-viaduct.jpg` | The veranda seat, off the end of a viaduct |
| `ride-tunnel-engine-mouth.jpg`, `ride-tunnel-engine.jpg` | Into and through a tunnel on the engine |
| `ride-tunnel-engine-under.jpg` | The engine seat passing under the mouth |
| `ride-tunnel-end.jpg` | Out of the tunnel at the veranda |
| `ride-dusk.jpg`, `ride-night.jpg` | The headlamp ahead at 18:24 and 22:00 |
| `ride-station-right.jpg`, `ride-veranda-platform.jpg` | At the station from each seat |
| `ride-hint-board.jpg`, `ride-hint-riding.jpg` | The HUD hint in the browser (from `e2e/ui.mjs`, which has the grass off by then) |
| `bend-strip.jpg` | Eight frames, a third of a second apart, round a 60 degree bend: the engine stays put in the frame and the world turns 65 degrees |

## Choices

- **RTR1, two seats.** Any vehicle in reach boards its train at whichever seat is nearer the player.
  - Engine: outside, on the right-hand tank ahead of the dome, eye 3.45 m above the rail base, looking ahead past the boiler and chimney.
  - Veranda: the brake third's open end, eye 2.9 m, looking away from the engine. Offered only when the brake third is the last vehicle.
  - Both face a fixed end of the train, not the way it is going. On a loop the engine leads. At a line end the train runs back the
    other way without turning, so on those legs the engine seat looks backward and the veranda leads (`ride-tunnel-mouth.jpg`).
- **RTR2, why those.** `seats/comparison.jpg` has all eight spots tried. The first column (`00`) is each spot's own starting
  look, which for the two verandas (`tail`, `verA`) is away from the engine; the others look 90, 180 and 270 degrees clockwise from
  the engine end. The first column is beside it at full size.

  | Spot | Verdict |
  |---|---|
  | `tankfront` | Chosen: clear track ahead, and the boiler and chimney say you are on an engine |
  | `tail` | Chosen: open view back, with the veranda's posts and railings when you look aside |
  | `front` | Cleanest track view, but nothing of the train is in it, and behind is a black wall |
  | `cabside` | The cab fills a third of the view, looking left is black, and the spot is outside the train's width |
  | `tank` | The dome crowds the left, the cab fills the view behind |
  | `plate`, `plateback` | The smokebox hides the track on the left, no chimney |
  | `verA` | The same veranda coupled second: the next carriage's end fills the view |

- **RTR3, getting off.** Within 2.5 m of the vehicle's side and between 1.1 m below and 1.3 m above its rail level, the platform
  side first at a station. Refused, staying aboard, in a tunnel and on a viaduct or bridge, or where nothing stands.
- **RTR4, losing the train.** If the vehicle vanishes the player is put on the nearest standable ground. A page reload while riding
  returns to the orbit camera: the feet stored on a viaduct would otherwise stand the walker in the valley below.
- **RTR5, photo mode.** As in walking: the camera is free from where the eye was, and the photo panel's pause setting decides whether
  the world runs. Paused, the train holds. Running, it goes on without the camera. Leaving photo mode returns to the same seat, wherever the train is.

Numbers: boarding reach 3.0 m from the vehicle's side; trains run at 6 m/s.

## Found on the way

- **RTF1, tunnels were walled at both ends.** A complete tunnel hides its portals' back walls, but once a tile settled the
  walls were drawn by the instanced path, which ignores visibility. Trains ran through a stone wall. Riding made it obvious; it
  showed in plain walk mode too. Fixed in `hex-play` (`chunks.rs`, `coalesce.rs`) with two tests.
  Seen fixed on a rail tunnel first, and since then on road tunnels too (`docs/checkpoints/tunnel-arch-joints/`, TJF7).
  The same fault drew the open-tunnel ridge on a lone portal, so the six `rail_tunnel_portal` thumbnails were rendered again
  (`make thumbs` on the reference host changed nothing else).
- **RTF2, turf in the tunnel, fixed.** Three separate faults, seen on complete rail tunnels:
  - The green slab over the mouth (`ride-tunnel-end.jpg`) was the portal's own turf mound. It eases down to the 4 m hill at the
    tile's edge, a metre under the 5 m crown. Those cells are now on a `turf_back` slot, hidden while the tunnel is complete, when
    the ridge covers them. The generator checks every turf triangle against the opening in every LOD. A lone portal is unchanged.
  - The thin wide strip at the far end (`ride-tunnel-engine-mouth.jpg`) was the ground of the cover meadow. Its hollows dip to
    3.80 m, under the engine seat's 3.91 m eye, so their tops showed. The ground now opens over the bore.
  - A tunnel completed after its cover had settled kept that cover's soil walls and flowers inside the bore. The ride scripts
    place everything at once, so they never showed it. Before and after: `tunnel-before-after.jpg`. The soil walls of a road
    tunnel take the same path and the same fix, since seen in `docs/checkpoints/tunnel-arch-joints/` (TJF7).
  - Left as it is: beyond 400 m the coarse cover ground still crosses the top of the mouth, seen from outside and above 4 m.

- **RTF3, fixed separately.** The 15 mm joints between the portal's arch stones were open, so the sky showed through one for a moment
  as the engine seat went under (top right of `arch-joint-sky.jpg`, taken 0.7 m further out than `ride-tunnel-engine-under.jpg`, and
  kept as the record of the fault). The road portal had them too. Both are closed and await the owner's look:
  `docs/checkpoints/tunnel-arch-joints/`. `ride-tunnel-mouth.jpg`, `ride-tunnel-end.jpg` and `ride-tunnel-engine-mouth.jpg`
  were taken again with the closed joints.

## Questions for the owner

All answered with the recommendation, 2026-12-23. RTF3's open arch joints are a separate fix (RTQ7).

- **RTQ1.** Keep two seats chosen by where you stand? Recommended: yes. They are different rides, and it needs no extra key.
- **RTQ2.** When the brake third runs second the train has only the engine seat. Recommended: accept it. The mixed
  order is your earlier decision (A13-Q2), and changing it means changing the rail simulation.
- **RTQ3.** Looking left from the engine seat meets the dome. Recommended: accept it, as the right side and the track are clear.
- **RTQ4.** E is refused in tunnels and on viaducts, and the hint says why. Recommended: keep it.
- **RTQ5.** Done, nothing to decide: the turf of RTF2 is fixed. The rebuilt portal awaits your look at `ride-tunnel-end.jpg` and
  `ride-tunnel-engine-under.jpg`.
- **RTQ6.** Should the view turn round when the train reverses at a line end? Recommended: no. The mouse already looks anywhere, and a view
  that swings by itself is unpleasant.
