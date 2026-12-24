# Volcano (P6): tile and eruption

Status: **approved** (owner, 2026-12-24: VQ1 to VQ5, all O1; `docs/review/2026-12-20-owner-queue.md`). Source: PRD §15 P6, "volcano (with an eruption signature moment)"; the owner chose it as the next work on 2026-12-23 ("merge and continue").

## The tile

- **Footprint.** A 7-hex mega tile (`volcano`), like `mountain` and `massif_granite`: 18 plain Grass outer edges at its own level, Meadow ground at the rim, six rotations, raisable. No `Lava` socket in this round: everything volcanic stays inside the rim, so no neighbour rule changes.
- **Shape.** A steep dark cone with concave slopes, about 28 m high and 54 m across its foot, open at the top in a crater about 13 m across and 7 m deep. The rim's inward notches are 32 m from the centre, so the foot leaves about 5 m of flat meadow there. It must not read as the pale, pointed 60 m granite mountain.
- **Surface.** Charcoal basalt and ash, rust-red scoria round the crater lip, three old lava channels running down from notches in the lip and ending in black, lumpy flows well inside the rim. Grass and a few pines return on the lowest slopes.
- **Budget.** At most 12k triangles at LOD0 (PRD §10, hero piece), three LODs, built by a headless generator (owner A42 O1).

## What is baked and what is live

| Part | Where |
|---|---|
| Cone, crater, empty channels, cooled black flows | Baked kit piece: the volcano at rest |
| Lava in the crater and channels | Live. A separate part node, as the lighthouse lamp is (`<id>_<part>_lod<n>`), with its own material |
| Smoke, ash plume, thrown embers | Live. One merged mesh, moved in the vertex stage as a pure function of the clock, as the waterfall mist is (`water/mist.rs`) |

- **Lava glow needs its own control.** The kit's emissive hook (masks B) shows only at night, so it cannot light lava at noon. The lava part takes a heat value from 0 to 1 instead, and the hook keeps its meaning.
- **Weather.** Snow and wetness stay off the lava part and, by the masks, out of the crater. The cone takes snow and rain like any rock.
- **Thumbnails** show the volcano at rest, with no smoke, so they stay byte-reproducible.

## Contract between the piece and the eruption

The kit piece and the runtime are built side by side against these values. Heights are above the tile's level, in the runtime frame. A change to any of them goes to the other side before it is built.

- **Vent.** The crater's axis is the tile pivot. Lip about 28 m up and 6.5 m in radius; crater floor about 21 m up. The final measured values become Rust constants, checked against the GLB by a test.
- **Channels.** Three, 120 degrees apart, each running from a notch in the lip toward the centre of an alternate ring cell (that is where the rim is farthest, about 41 m; between cells it is only 32 m). The black tongues end within 35 m of the pivot.
- **Lava part.** Nodes `volcano_lava_lod<n>` (`hex_assets::part_mesh_name("volcano", "lava", n)`), on the piece's pivot: one crater disc and three ribbons that follow the channel beds and spread over the tongues. The surface lies 5 to 10 cm over the baked rock at every LOD, so it never fights it for depth, and stays inside the channel walls.
- **Lava UVs.** `UV_0.y` is the flow coordinate `s`: 0 at the crater's centre, 0.2 at the lip notch, 1 at a tongue's end, rising evenly with distance along each run. `UV_0.x` runs 0 to 1 across a ribbon, with 0.5 on its centre line. Vertices are dense enough along the run for a flow front to look smooth (about 1 m at LOD0).
- **At rest the baked rock is complete without the lava part.** The runtime hides the part whenever nothing on it glows. It is never baked into the maps, never a collider and casts no shadow. Its material belongs to the runtime.

## The eruption (about 25 s)

1. **Rumble (0 to 4 s).** A low sound, a slight camera shake (the tile-rise shake), and the crater glow brightens.
2. **Burst (4 to 10 s).** Embers arc out and die on the slopes, and a dark ash plume climbs to about 50 m over the lip and leans with the wind.
3. **Flow (6 to 18 s).** Lava runs down the three channels to their ends.
4. **Cool (18 to 25 s, then about 60 s).** The plume thins to the resting smoke, and the lava dims from orange through dull red to black.

- **It changes nothing else.** No tile, tree, car or train is damaged, and nothing about it is saved.
- **Reduced motion.** No shake, embers or plume. The lava still brightens and dims, slowly.
- **Scripting.** An `erupt` command and a fixed-clock capture path, so shots and tests replay exactly.
- **Birds** near the cone fly off when it starts, if the boid code already has a scare input. Otherwise that is left out.
- **Sound.** A rumble, a burst and a lava hiss, each approved by ear before it plays in the game.

## Proof before merge

- In-engine stills at rest, at the burst, in the flow and while cooling, at noon and at night, shown to the owner.
- Frame time with one volcano erupting against the same view at rest, on MiniMac under the load guard. Proposed limit: 0.75 ms at the 95th percentile, the storm's budget.
- `make web-smoke` for the new shaders, `make thumbs`, `make kit-check` and `make checkall-ci`.

## Questions for the owner

- **VQ1. References.** Approve all, some, or re-roll.
- **VQ2. When does it erupt?** O1 (recommended): once when its tile finishes rising, then on its own every 5 to 10 minutes. O2: only when placed. O3: only when the player triggers it.
- **VQ3. At rest?** O1 (recommended): a thin smoke wisp and a faint glow deep in the crater, clearer at night. O2: fully dormant. O3: a visible lava lake all the time.
- **VQ4. How far does lava run?** O1 (recommended): down the three channels, stopping inside the tile's rim. O2: it stays in the crater. O3: to the rim and into neighbouring tiles, which needs a `Lava` socket and new tiles.
- **VQ5. Ground at the rim?** O1 (recommended): green Meadow, so it fits every tile there is. O2: ash and black sand to the rim, which would meet grass at a visible border.
