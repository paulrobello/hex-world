# Drive a car (PRD P8, phase 2 of the ride and drive design)

Status: owner approved 2026-12-23 (DCA1), merged. In walk mode, with no train in reach, E takes a car on the lane beside you. W and S are the
pedals, A and D pick the exit at the next junction, R turns round, the mouse looks, and E gets out once the car has stopped.

`make shots-drive-car` makes every `drive-*` still that has a state dump beside it: four scripted drives from `make_shots.py`,
then `check.mjs`, which reads the dumps and fails when a still is not the drive its name says. Seed 1, fixed clocks. The
`drive-hint-*` stills are copied from the `e2e/ui.mjs` run in Chromium, and `seats/seats.sh` makes the seat comparison.
The native stills have no HUD, so the exit shown to the player is in the `drive-hint-*` stills only.

## Look at these first

| Still | Shows |
|---|---|
| `drive-open.jpg`, `-left`, `-right`, `-back` | Open road from the seat, and looking aside and behind |
| `drive-following.jpg`, `drive-following-close.jpg` | Behind a van that lives in the village |
| `drive-hint-junction.jpg` | The hint naming the exit picked at the next junction |
| `drive-junction.jpg`, `drive-junction-turn.jpg` | Up to the junction, and part way round the right turn |
| `drive-crossing-closed.jpg`, `-train`, `-train-side`, `-over` | Held at a level crossing, the engine passing, then over it |
| `drive-tunnel-mouth.jpg`, `-inside`, `-end` | Into, through and out of a road tunnel, lamps on |
| `drive-dusk.jpg`, `drive-night.jpg`, `drive-road-end-night.jpg` | The lamps at 18:24 and 22:00, and stopped at a road end at 22:00 |
| `drive-road-end.jpg`, `drive-turn-0.jpg` to `-5` | Stopped at the road's end, and the three-point turn |
| `drive-got-out.jpg`, `drive-walked-away.jpg` | On the verge as the car fades, and a second later (see DCQ1) |
| `drive-hint-offer.jpg`, `-road-end`, `-refused` | The other hints in the browser |
| `seats/comparison.jpg` | The seven seats tried |

## Choices

- **DCR1, the seat.** Over the front of the roof, 1.75 m above the road and 0.33 m clear of the shell. The bonnet shows along the
  bottom, so you can tell you are in a car, and the road behind is clear when you look back. `seats/comparison.jpg` has all
  seven spots, each looking ahead, right, back and left.

  | Spot | Verdict |
  |---|---|
  | `roof-front` | Chosen: bonnet ahead, open on every side |
  | `roof` | Nearly the same but higher, with less of the car in view |
  | `cowl-left` | Lower and more like a driver's place, but the view behind is a wall of dark glass |
  | `cowl-mid` | The same wall behind, and the windscreen cuts into both side views |
  | `bonnet` | Clean road view, but only a sliver of the car shows ahead, and the windscreen fills the view behind |
  | `nose` | Nothing of the car ahead, all of it behind |
  | `door` | The door mirror and wing fill the lower right, and looking right is all car |

- **DCR2, always the same car.** One blue sedan. The van and pickup shells are taller, and the spots tried on the sedan are inside or against
  them, so one seat cannot serve all three. It does not count against the car cap.
- **DCR3, reach.** 5.5 m from the lane's centre line. From the verge both lanes are in reach and the way you face picks the direction. A
  train in reach always comes first. Close to a road's end the car appears up to 6.6 m back from you.
- **DCR4, getting out while moving is refused** ("Stop before you get out") rather than braking for you.
- **DCR5, where you stand.** The verge on the right, else the left: dry, off the road, on its level, and clear of cars, trains and
  buildings. Refused in a tunnel, on a level crossing, on a bridge with no ground beside it, and where neither side has room.
- **DCR6, what the hint says.** The exit ahead, unless something the player should know holds the car: a closed crossing, being driven off
  one, or a road end. Traffic and bends are not mentioned, because they explain themselves.
- **DCR7, losing the car.** If its road or tunnel goes, or a train appears on it, you stand on the nearest good ground and the hint
  says why. A page reload at the wheel returns to the orbit camera, as on a train.
- **DCR9, changed after the owner's first review (2026-12-23).** These replace DCR1, DCR2's colour, DCR4 and DCR8's single pool: the
  seat is `cowl-left`, C changes the paint, E at speed brakes and lets you out, and each lamp throws its own pool. The white
  bonnet patches (DCF1) are fixed.
- **DCR8, the lamps.** From behind the bonnet the other cars' beam read as a lit panel lying on the road, with straight edges. The player's
  car has its own pool of light, 17 m long, that fades out on every side and stops
  where the ground does, so it does not hang in the air past a road end. Other cars and the train are unchanged.

## Found on the way

- **DCF1, fixed.** They were the sun baked into the reflection map, blurred to a few texels. `car_material.wesl` now holds a
  reflection brighter than the sky to the sky round it (`sunless_share`), for every car. As first reported: one or two small white patches sit on the bonnet and move as the car turns (`drive-open.jpg`,
  `drive-tunnel-inside.jpg`, `drive-junction-turn.jpg`). They have blurred, square edges. They look like reflections of the
  sun and sky from a low-resolution map on glossy paint, but the cause was not traced. All cars share the paint. They show
  here because the bonnet is so near.
- **DCF2, not fixed.** Daylight shows through the joints between the road portal's arch stones on the way out of a tunnel
  (`drive-tunnel-inside.jpg`, `drive-tunnel-refused.jpg`). It is the same fault as RTF3 on the rail portal and shows more here, about a
  dozen thin bright lines round the arch.
- **DCF3.** The road tunnel is open at both ends with no wall or turf across it. The ride-train notes had this seen on a rail tunnel only.
- **DCF4, as designed in the simulation.** In a three-point turn the nose passes over the kerb and the grass (`drive-turn-1.jpg`,
  `drive-turn-2.jpg`), and at a map edge it points out over the drop. The road is too narrow to turn inside the kerbs.
- **DCF5, fixed after the merge** (card `01a2a4d210c4`, `docs/checkpoints/traffic-headlights/`). The light on the road from every other car starts about 2 m ahead of its bumper, and the engine's about 4.5 m
  ahead, because the distance to the front is added twice (`headlights.rs`: once in `beam_mesh`, once in `spawn_rig`). It was there
  before this work. The player's car is right. Left alone because the fix changes how all traffic looks at night.

## Questions for the owner

Answered 2026-12-23: DCQ1 keep the fade, DCQ2 the lower seat, DCQ3 a choice of paint, DCQ4 brake then let out, DCQ6 fix before
merging, DCQ7 a separate fix. DCQ5 is its own card.

- **DCQ1.** Should the car stay parked after you get out? It fades within a quarter of a second, so `drive-got-out.jpg` shows only
  a faint trace of it. Recommended: keep the fade. A car left in the lane holds up all traffic behind it, and there is no
  roadside parking to put it in.
- **DCQ2.** Keep the seat over the roof? Recommended: yes. `cowl-left` is the alternative if a lower, more seated view matters more than seeing
  behind.
- **DCQ3.** Keep one blue sedan? Recommended: yes for now. A choice of paint is a small addition. Other bodies each need their
  own seat.
- **DCQ4.** Should E while moving brake the car and then let you out? Recommended: no. The hint says what to do, and the train
  works by refusal too.
- **DCQ5.** Close the arch-stone joints (DCF2)? Recommended: yes, as one asset change for the road and rail portals.
- **DCQ6.** Look into the bonnet highlights (DCF1)? Recommended: yes, as a separate change, since it touches the paint of every car.
- **DCQ7.** Start the other vehicles' light at the bumper (DCF5)? Recommended: yes, with a look at night stills of traffic and the train.
