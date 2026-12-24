# Traffic and train headlight pools

Status: owner approved 2026-12-23 (THA1 O1, "o1 to all"), merged (card `01a2a4d210c4`, owner DCQ7 O1).

- **Pools start at the vehicle.** The light on the road from every car except the player's started 2.1 to 2.5 m ahead of its
  bumper, and the engine's 4.5 m ahead, because `headlights.rs` added the distance to the front twice.
- **Engine lamp.** The engine's round lamp hung in the air 0.85 m ahead of its smokebox. It now sits on the smokebox door.
- **Pools end at the vehicle ahead** (owner report, 2026-12-23: light "shining from the car toward the left" at the level
  crossing). A waiting sedan's light passed under the engine and came out on the other side. Each part of a pool now ends at the
  first car or train it meets, so a car in the other lane takes only the light that falls on it. In `night-queue` part of that
  light still passes ahead of the engine, which has not yet covered the sedan's lane.
- **Pools lie on raised road.** They were flat sheets, so a level crossing's deck hid them. They now follow the deck and the
  road ramps, and run on level over kerbs and verges as they do on flat road.
- **The player's car** has both changes. On clear, flat road every pool is the same mesh as before.
- **Cost.** 300 cars at night, in queues of ten on flat road: about 1 ms a frame driving and 0.7 ms standing, in an unoptimised
  test build on an M4 Max under load (`time_three_hundred_cars`). On a ramp or crossing a pool is laid again each frame the car
  moves: about 0.2 ms for a car and 1 ms for the player's, same build (`time_a_laid_beam`). Not timed in the game.

Stills: the crossing-queue world at 22:00, `before/` on `c757ff9` and `after/` on `1ddac4d`, MiniMac. `make_shots.py` finds each
vehicle in a scouting run and writes `headlights.json`; its `check` confirmed every vehicle stands in the same place in both runs.

## Questions for the owner

- **THA1, answered O1** (2026-12-23): merge this fix.
- **THQ1, answered O2** (2026-12-23): every car gets two soft pools like the player's, as a separate change (card `01a2a580a5e1`).
