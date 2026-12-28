# Town crossings (P6): design note

Status: **approved, all O1** (owner, 2026-12-27: TCR1 and TCQ1 to TCQ4 in `docs/review/2026-12-20-owner-queue.md`). The owner chose crossings as the step after the street bends (TWQ4 and TMQ3 O1, 2026-12-27). Card `01a2b9dccfcd`. References: `assets-source/refs/town_crossing/`.

## What the player gets

A town crossing tile: the straight town street with a zebra crossing in the middle and a striped beacon on each pavement. People cross there and nowhere else, and cars stop for them.

## The tile (TCQ1 O1)

- `town_crossing`: the edges, buildings and road of `town_street`, so it joins everything a street joins. Its own centre piece has the painted bars, about 3 m wide along the road, and kerbs that dip at both ends.
- `town_beacon`: a new prop, about 2.6 m tall, one on each side at the kerb, clear of the walking lanes.
- ref-1 sets the layout, ref-2 the paint and the dropped kerb. ref-3 is for the paint and glass only: its post is too short and thick.

## The people

- A share of the people who reach the crossing on the kerb lane turn to cross, wait at the kerb until it is safe, walk over and join the lanes on the far side. The rest walk on.
- The lanes on each side are one way, so the lanes over the road are one way too, and nobody meets head-on.
- Someone waiting must not block the kerb lane for the people behind.
- The pavement drops 0.2 m to the road, so their height follows the dropped kerb.

## The cars

- The rail crossing already holds cars at a stop line and queues them. This uses the same rule at a new kind of crossing.
- People and cars run in different crates today (`hex_play::folk` and `hex_sim`), so each tick passes who is on or waiting at a crossing one way, and which crossings are clear the other.
- Someone steps out only when every car can still stop. A car never stops on the bars: it waits before them until there is room beyond, as at a railway.
- A steady stream of people must not hold the cars for good, so after a set time people wait and let the queue go.
- The same world and seed must still replay the same way.

## Checks before merging

- Tests: no car on the bars while anyone is on them; nobody crosses anywhere else; no car waits beyond the limit; a queue back into a junction clears; removing the tile with people and cars on it leaves no one stranded.
- Frame time on the MiniMac with a town full of crossings.
- In-game pictures and a clip for the owner.

## Not checked yet

- How the bars look from the high view, and whether they shimmer in the distance.
- Whether two crossings next to each other can block each other's queue.

## Questions for the owner

- **TCR1. Pictures.** O1 (recommended): use them. O2: redo some.
- **TCQ1. Where crossings are.** O1 (recommended): a new tile, so the player decides where. O2: on every straight town street.
- **TCQ2. The player on foot.** O1 (recommended): cars stop for the player at a crossing too. O2: only for townspeople.
- **TCQ3. The player's own car.** O1 (recommended): it is held at the bars while someone is crossing, as it is at a closed railway crossing. O2: the player must stop it, and people wait until it has.
- **TCQ4. The beacons at night.** O1 (recommended): a steady amber glow, like the street lamps. O2: a slow blink, as real ones have, which needs new shader work.
