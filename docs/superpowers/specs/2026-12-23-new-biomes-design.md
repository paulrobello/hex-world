# Desert, tundra and swamp (P6): design note

Status: **approved** (owner, 2026-12-24: BQ1 to BQ4, all O1, desert first; `docs/review/2026-12-20-owner-queue.md`). The owner asked for this note before any reference images for the three (PQ15 O1, 2026-12-21). Nothing is built.

## The problem

Every land tile today has green grass at its edges, and `data/sockets.ron` lets only Grass and Forest edges touch. Three things have to be settled before references: how sand, snow and marsh meet grass, what roads and rivers do there, and which comes first.

## How a new ground meets grass

Forest already solves this. `forest_base` keeps a grass rim, so it joins a meadow with no visible joint, and where two forest tiles touch, an edge piece lays litter over the rim (`pair_edge_pieces`, `forest_forest_edge`).

**Recommended: the same for each new ground.** Each gets a base with a grass rim, a socket kind (`Sand`, `Snow`, `Marsh`) that meets Grass, Forest and itself, and an edge piece that covers the rim where two tiles of that ground touch.

- **For the player:** any of them can be placed beside any meadow, and a group of them reads as one unbroken landscape.
- **Cost for each ground:** one base, up to six edge-piece variants (forest needs one per edge, because its base is not symmetric), two or three scatter pieces, and the socket rows.
- **Different new grounds side by side** (sand against snow) also meet at the grass rim, so no extra pieces are needed.

The alternative is separate border tiles, as the beach is for the sea. The border would look richer, but the player would have to place a border tile all the way round, and the three grounds would need a full set of shapes each.

## The three grounds

| | Desert | Tundra | Swamp |
|---|---|---|---|
| Ground | Pale rippled sand, low dunes | Short brown-green moss, lichen, old snow in the hollows | Dark wet peat, moss |
| Water | None | None at first | Still, dark pools: the crater pool's water kind (`WaterKind::Pool`) |
| Scatter | Cacti, dry shrubs, sandstone rocks | Dwarf birch, frost-cracked boulders | Dead trees, plus the reeds and cattails the game already has |
| Grass blades | None on the sand | Short and sparse | Tall and patchy |
| Winter | A light dusting | Full snow | Pools freeze, as rivers do |
| Sound | Wind gusts | Wind gusts | Frogs, dripping water |

All new scatter is placed at runtime, never baked into a tile (owner, 2026-10-26). Sounds are occasional one-shots, each approved by ear.

## Roads, rails and rivers

These are their own tiles with grass ground. They can touch the new grounds from the first day, but a road across a desert would run along a green strip.

**Recommended: accept that in the first round.** Sand, snow and marsh versions of the straight and bend tiles follow once a ground has been approved in the game.

## Not checked yet

- How the runtime grass thins out across the rim of a new base.
- The download size of three new ground texture sets. Each ground would get its own streaming pack, so the first load does not grow.

## Questions for the owner

- **BQ1. Border.** O1 (recommended): a grass rim on each tile that disappears between tiles of the same ground, as forest does. O2: separate border tiles, as the beach has.
- **BQ2. Roads, rails and rivers.** O1 (recommended): the grass versions for now, matching versions later. O2: matching road tiles in the first round of each ground.
- **BQ3. Which first?** O1 (recommended): desert, because sand against grass is the hardest border and proves the method. O2: swamp, which reuses the most. O3: tundra.
- **BQ4. Tundra snow in summer.** O1 (recommended): patches of old snow stay all year, as on the mountain. O2: snow only in winter.
