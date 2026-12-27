# Towns with pedestrians (P6): design note

Status: **approved, all O1** (owner, 2026-12-27: TWR1, TWR2 and TWQ1 to TWQ5 in `docs/review/2026-12-20-owner-queue.md`). Asked for by the owner on 2026-12-26. References: `assets-source/refs/town_street/` and `assets-source/refs/townsfolk/`.

## What the player gets

Town street tiles: the road the game already has, with a stone pavement and a row of small shops and houses on each side. People walk the pavements. Town streets join each other and every existing road.

Measurements every town piece is built to: `docs/kit/town-contract.md`.

## The street

- **Joining.** A town street keeps the `Road` socket and the road's cross-section at the tile border, so it meets every road, bridge, crossing and tunnel already in the game. Its own pavement stops just inside the border with a rounded end.
- **Two town streets side by side.** An overlay piece carries both pavements across the seam, as the desert, tundra and swamp edges do. The pair lookup goes by socket kind today, and both sides are `Road`, so the edge gets a new `pavement` marker that the lookup also reads. The marker does not affect which tiles may touch. A new socket kind would do the same job but would have to be added everywhere the road kind is used.
- **Saves.** Saved worlds should not need a new format version, since tiles are stored by id. To be confirmed when it is built.
- **Room for buildings.** The tile is 32 m wide at its middle and 16 m along an edge. The pavement runs from the kerb to about 5.3 m from the centre line. Behind it, a row 7 m deep has about 12 m of frontage on each side: two small buildings, or one large one. Buildings stay inside their own tile, so a row always has a gap at a seam.
- **Buildings.** New pieces in the family of the cottages, the bakery and the factory: timber frame, red brick and cream render, two storeys, about 8 m tall. Windows and street lamps light up at night through the existing night-light channel.
- **Cars.** The first street has no car destination, so it needs no parking (owner rule, 2026-10-19). Cars drive through.

## The people

- **Where they walk.** Lanes on both pavements, on the same 20 Hz tick as the cars. At a seam with another town street they carry on. Where the pavement ends they turn back, so a single town tile works alone. They come out of doors and go back in.
- **Keeping clear.** Of buildings, lamps, the road, each other and the player on foot. Removing a tile fades its people out, as cars do.
- **Saves.** People are worked out again when a world loads, as cars and animals are.
- **Movement.** The farm animals already walk in the vertex shader, with no skeleton. People need more than that shader has: arms that swing from the shoulder, and knees. That is a person version of it, not a drop-in. PRD §7.2 asks for baked animation for skinned creatures, and the farm animals already do without it. People would follow the animals.
- **Colours.** An animal's per-instance number is full (gait, walk and head), so there is no room beside it for a colour as cars have. The person version uses a shorter gait and picks clothes from a small palette.
- **First step.** One person, walking, judged at eye height in walk mode, before the other looks are made. People are the closest thing to the camera the game has had, so this is the main risk.
- **At night.** Fewer people after dark.

## Cost

- **Limits.** The overview stays at or under 500 draw calls. The number of people scales with the quality setting, as cars do, and people far from the camera are not drawn.
- **Measured before merging.** Frame time on the MiniMac in the saved 2,066-tile world, with and without town tiles and people.
- **Download.** The buildings and people get their own pack, so the first load does not grow.

## Order of work

1. The straight street, its pavement overlay and the first buildings.
2. One walking person, shown to the owner.
3. The junction, the other people, and the pavement lanes.
4. Measurements, sounds by ear, and in-game pictures for the owner before merging.

## Not checked yet

- Whether two or three building pieces are enough variety for a long street.
- How the pavement overlay sits on a street at a raised level.
- What a crossing costs in the car code: cars give way only to cars and closed rail crossings today.

## Questions for the owner

Approved by the owner on 2026-12-27, all O1 ("approved, use all recommendations").

- **TWR1. Street pictures.** O1 (recommended): use them. O2: redo some.
- **TWR2. People pictures.** O1 (recommended): use them. O2: redo some.
- **TWQ1. First tiles.** O1 (recommended): a straight street and a three-way junction, bends next. O2: only the straight street. O3: also bends and a market square before anything ships.
- **TWQ2. How many looks.** O1 (recommended): six, each with several clothing colours. O2: three, sooner and lighter.
- **TWQ3. How busy.** O1 (recommended): about six people on a street tile, up to 200 in a world on High. O2: about three a tile, up to 100.
- **TWQ4. Crossing the road.** O1 (recommended): people stay on their own pavement at first, and crossings where cars stop come next. O2: crossings in the first version.
- **TWQ5. The bakery and house tiles.** O1 (recommended): leave them as they are, and look at pavements for them once the street is approved. O2: give them pavements in the first version.
