# Save format (`.hexworld`)

This is the schema contract for Hex World saves (PRD §12.2, D9). The code is `crates/hex-core/src/save.rs`, and the historical fixtures live in `crates/hex-core/tests/fixtures/save/`.

## What a save holds

| Part | Contents |
|---|---|
| World | The world seed, and every placed tile with its cell, elevation level, tile id, rotation and per-cell seed |
| History | The undo stack and the redo stack (PRD §4.2), so Ctrl+Z works after a load |
| Unlocks | Unlocked content ids (P3). Always empty today |
| Camera | Orbit focus point, yaw, pitch and distance |
| Settings | Quality tier (Auto, Low, Medium, High, Ultra), the tilt-shift toggle and strength, whether the player chose that toggle (v2), and audio volumes for the master, music, SFX, ambience and UI buses |

Agents are not saved. They are re-derived from the world on load.

## File layout

The envelope integers are fixed-width little-endian.

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | Magic `HEXWORLD` (ASCII) |
| 8 | 2 | Format version, u16 |
| 10 | 4 | Payload length `N`, u32 |
| 14 | `N` | Payload: postcard encoding of the version's schema |
| 14 + `N` | 4 | CRC-32 (IEEE, as computed by `crc32fast`) over bytes `0 .. 14 + N`, u32 |

The 10-byte magic and version prefix is frozen for every version. Everything after it belongs to the version, and every version so far uses the layout above. Files larger than 16 MiB are rejected before any parsing.

## Payload encoding

The payload is postcard 1.x (pinned to `=1.1.3`). Postcard is not self-describing, so field order and enum variant order are the format.

- `u8` and `bool` are one byte. A `bool` must be 0 or 1.
- `u16`, `u32` and `u64` are LEB128 varints. `i32` is zigzag-encoded, then written as a varint.
- `f32` is 4 bytes, IEEE-754, little-endian.
- A `String` is a varint byte length followed by UTF-8. A `Vec` is a varint count followed by its elements. A fixed array such as `[f32; 3]` is its elements with no count.
- A struct is its fields in declaration order, with no names. An enum is a varint variant index followed by that variant's fields.

## Current schema (version 4)

Version 4 is version 3 with the world clock appended to `Settings`: `time_of_day_hour` (f32, 0 up to, not including, 24), `time_of_day_auto` (bool) and `time_of_day_speed` (`DaySpeed`, the variant index of `off`, `min1`, `min5`, `min20`). Decode refuses a non-finite hour or one outside 0..24 as `InvalidValue("settings.time_of_day_hour")`. A file of version 1 to 3 opens at noon (`NOON_HOUR`, 12.0) with Auto off and speed `off`. Everything else keeps the version 3 wire types. Version 3 was version 2 with a third history record kind, `Replace`, and a `replaced` tile on every history record. Tiles, camera and settings keep the version 1 and 2 wire types.

```rust
Save {
    world_seed: u64,
    tiles: Vec<Tile>,          // sorted by (q, r); each cell at most once
    undo: Vec<HistoryAction>,  // oldest first
    redo: Vec<HistoryAction>,  // the next redo last
    unlocks: Vec<String>,      // sorted
    camera: Camera,
    settings: Settings,
}
Tile { q: i32, r: i32, level: u8, def: String, rotation: u8, seed: u64 }
HistoryAction { kind: ActionKind, tile: Tile, replaced: Option<Tile> }  // tile.q and tile.r are the action's cell
ActionKind = Place (0) | Bulldoze (1) | Replace (2)
Camera { focus: [f32; 3], yaw: f32, pitch: f32, distance: f32 }
Settings {
    quality: Quality,
    tilt_shift: bool,
    tilt_shift_chosen: bool,   // since v2: the player toggled tilt-shift themselves
    tilt_shift_strength: f32,
    volume_master: f32,
    volume_music: f32,
    volume_sfx: f32,
    volume_ambience: f32,
    volume_ui: f32,
}
Quality = Auto (0) | Low (1) | Medium (2) | High (3) | Ultra (4)
```

`q` and `r` are pointy-top axial coordinates. `level` is the tile's elevation level, reserved from day one (PRD D5) and live since P4: encoders write the tile's level and decoders accept 0..=3 (`MAX_LEVEL`). The level byte stayed at version 3 (no new field was needed), because the level byte was always in the schema, so a file of any version that uses levels is still valid for that version. The same holds for tunnels: they are implied by the portal tiles and the raised cover, so a save stores nothing extra for them. Mega tiles work the same way: a seven-cell tile such as a massif is one `Tile` at its anchor (the centre cell), and its six ring cells are implied by its definition's footprint. Decode expands every footprint from the catalog and validates it (step 10), then derives the ring-cell map the runtime world uses, so the wire is unchanged and a file with mega tiles needed no format change. History records name the anchor too, and a `Place` or `Bulldoze` of a mega tile adds or removes the whole footprint. Every save written before P4 holds 0 everywhere and loads unchanged. A pre-P4 build reports a file with levels as `LevelOutOfRange` rather than `UnsupportedVersion`. Rotation `k` means local edge `e` faces world edge `e + k`. A `Place` action carries the tile it placed, and a `Bulldoze` action carries the tile it removed. A `Replace` action carries the tile it put down in `tile` and the tile it swapped out in `replaced`, on the same cell; `replaced` is `None` for the other kinds, and a record whose kind and `replaced` disagree, or whose two tiles sit on different cells, is `InvalidHistory` with `Mismatch`. Version 2 records (`HistoryAction { kind: ActionKind, tile: Tile }` with `ActionKind = Place (0) | Bulldoze (1)`) upgrade with `replaced: None`. Distances are in meters, angles are in radians, and volumes are linear gains.

## Versions

| Version | Introduced | Change | Fixture |
|---|---|---|---|
| 1 | 2026-10-13 (P2 wave 2, W2a) | First version | `v1-small-world.hexworld` |
| 2 | 2026-10-14 (owner decision A21) | `Settings::tilt_shift_chosen`: whether the player toggled tilt-shift themselves. While it is false, a quality-tier change drives tilt-shift; while it is true, the tier keeps the player's toggle and strength. A v1 file upgrades with it false, because v1 cannot tell the player's toggle from the tier's default | `v2-tilt-chosen.hexworld` |
| 3 | 2026-10-14 (owner feedback on placement) | The `Replace` history record: Ctrl or Cmd-click swaps a placed tile in one undoable step, which v2's place and bulldoze records cannot express without a disconnected or empty world in between. A v2 file upgrades with every record's `replaced` empty | `v3-replaced.hexworld`, `v3-massif.hexworld` (a mega tile; same wire format), `v3-waterfall.hexworld` (a level-2 spring and fork with waterfalls of 1 and 2 levels and a mouth; same wire format) |
| 4 | 2026-12-06 (P5 day/night) | The world clock in `Settings`: `time_of_day_hour`, `time_of_day_auto`, `time_of_day_speed`. A v1 to v3 file upgrades to noon, Auto off, speed `off` | `v4-night.hexworld` (midnight, Auto on, `min5`) |

## Decode order and errors

`SaveData::decode(bytes, catalog)` runs these checks in order and returns the first failure as a `SaveError`. It never panics on untrusted bytes. Fuzz tests in `save.rs` cover random input, every truncation and single-bit flip of a valid file, and random or mutated payloads behind a valid checksum.

1. `TooLarge`: the file is over 16 MiB.
2. `BadMagic`: the file does not start with `HEXWORLD`. A file that is a prefix of the magic is `Truncated` instead.
3. `Truncated`: the file is shorter than the 14-byte header.
4. `UnsupportedVersion`: the version is 0 or newer than this build. This runs before the length and checksum checks, so a file from a newer build always reports it, whatever that version's layout is.
5. `Truncated` or `TrailingBytes`: the file length differs from `18 + N`.
6. `ChecksumMismatch`: the CRC-32 trailer does not match.
7. `Decode`: postcard rejects the payload, or bytes remain after the schema ends.
8. Migration to the current schema (see below). Converting to runtime types rejects a duplicate cell (`InvalidWorld` with `DuplicateCell`), a level above the supported maximum (`InvalidWorld` with `LevelOutOfRange` for a tile, or `InvalidHistory` with `InvalidState` for a history record), and a file holding more tiles than the cap of 20,000 (`InvalidWorld` with `TooManyTiles`, naming the count; owner decision 2026-11-15, PRD §12.2).
9. `InvalidValue`: a camera or settings float is non-finite, or a volume is outside `0.0..=1.0`. The error names the field.
10. `InvalidWorld`, with a `WorldIssue`: the tile map is `Empty`, repeats a cell (`DuplicateCell`), carries a level its tile may not stand at (`LevelOutOfRange`: above 0 for a tile that is not raisable, or `level + top` above 3), has a coordinate outside `-2^24..=2^24` (`OutOfRange`, checked on every anchor before any neighbor arithmetic so extreme values cannot overflow, then on every mega tile's ring cells), names a tile id the catalog lacks (`UnknownTile`), has a rotation of 6 or more (`BadRotation`), has a cell that two footprints, or a footprint and a tile, both cover (`FootprintOverlap`), has a touching edge pair the socket table rejects (`Incompatible`: each seam between two different tiles is checked once, a mega tile showing its outer sockets and its interior edges skipped), is not one connected piece over every covered cell (`Disconnected`), or has a river network that cannot flow downhill (`RiverUphill`, naming the upper cell and world edge of the first offending waterfall; the whole map's rivers are oriented once, as `World::rivers` derives them).
11. `InvalidHistory`, with a `HistoryIssue`: undo plus redo exceeds the history depth of 128 (`TooDeep`), an action does not match the cell it applies to (`Mismatch`, also for a `Replace` between a mega tile and a single tile, which play never records), or applying an action leaves a world that fails step 10 (`InvalidState`).

The history check replays the whole undo stack backward and the whole redo stack forward from the saved world. `World::undo` and `World::redo` skip rule checks, so a tampered history would otherwise reach play. Every world that play can reach passes this check. The replay validates each step locally: the touched tile, its footprint's overlap and edges, and the connectivity the one change can break (a removal flood-fills from the removed footprint's former neighbours; an insertion requires the footprint to touch the world it joins), and for every step that inserts a tile (a place, a replace, or a bulldoze the undo walk puts back) the river networks the inserted tile joins, oriented as placement checks them. A removal never makes a legal network run uphill, so removal-only steps skip the river check. The untouched rest cannot change under one action, so the result is the same check the whole-map sweep would report, at a cost linear in history depth instead of depth times world size (an inserting step into a multi-level river network also floods and orients that one network). The old per-step full validation is kept as the test oracle `validate_history_full`, and `incremental_history_replay_matches_the_full_sweep` compares the two over random worlds and one-action tampering.

Some fields are deliberately not checked:

- Per-cell seeds are not compared with `cell_seed`, so a later feature can reroll a tile without a format change.
- Unlock ids are not checked against the catalog, because P3 defines what they name.

## Import threat model

A `.hexworld` file is untrusted data, not executable code. Imports run locally in the importing browser tab, with no server-side save processing. The decoder rejects files larger than 16 MiB before parsing, limits undo plus redo to 128 actions, and rejects worlds over 20,000 tiles outright. The 16 MiB limit caps encoded input, not total runtime memory: decoded tile maps and validation copies require additional memory.

`validate_history` replays every accepted history action and validates the resulting world after each step, including connectivity. A hostile file within those limits can therefore consume substantial CPU and make the importer's own tab unresponsive. This local denial of service is an accepted risk for the current single-player, user-initiated import flow. It does not consume a shared service's resources or execute code from the save. A user can close the affected tab to stop the import. The replay's cost is linear in history depth, each step local to one footprint, with a worst-case single flood over the whole map per removal and one network-sized river flood and orient per inserting step; the tile cap bounds both and the post-load cost of running the world. Reassess this decision before adding automatic imports or shared/server-side save processing.

## Migrations

**The rule: every format change bumps the version and adds a fixture.** Never edit an existing `vN` wire module or an existing fixture.

`migrate(version, payload)` decodes a payload with its own version's wire structs, upgrades them one version at a time to the current version, and converts the result to the runtime types. To add version `N`:

1. Copy `mod v{N-1}` in `save.rs` to `mod vN` and make the change there. Move the runtime conversions (`from_runtime` and `into_runtime`) to `vN`, and give `v{N-1}::Save` an upgrade step that produces `vN::Save`.
2. Add an `N` arm to `migrate`. The `N-1` arm becomes "decode, then upgrade".
3. Bump `SAVE_FORMAT_VERSION`.
4. Add an `#[ignore]` writer for `v<N>-<name>.hexworld` in `tests/save_fixtures.rs`. Run it once, commit the file, and add a test that checks the new fixture's contents. Writers refuse to overwrite an existing file.
5. Add a row to the version table above.

`every_fixture_loads_and_every_version_has_one` loads every `v<N>-*.hexworld` file and checks four things:

- the header version matches the file name
- the file decodes and validates against the built-in catalog
- every version from 1 to the current one has a fixture
- current-version fixtures re-encode byte for byte, which catches accidental wire changes

Wire structs never use serde attributes that postcard cannot honor: `#[serde(default)]`, `skip_serializing_if`, `flatten` or `untagged`. A new field always means a new version.

**Catalog changes are migration events too.** Saves are validated against the built-in tile catalog. Renaming or removing a tile id, or changing sockets so that an existing adjacency becomes illegal, breaks older saves. The fixture test fails when that happens. Handle it with a version bump whose upgrade step maps or repairs the old data.

## Tests

The decoder's randomized coverage lives in `tests/save_props.rs` (ENH-004), running under `cargo test` so every gate covers it: `decode` never panics on arbitrary or mutated bytes (mutants are CRC-restamped so the payload parse runs), `encode`/`decode` round-trip a played world, a decoded world tolerates the operations play runs on a resume (undo, redo, `can_bulldoze`), and a world translated to the coordinate bound `CELL_LIMIT` (a mega tile's ring included) still decodes and stays playable. Cases default to 256 per property and `PROPTEST_CASES` raises it locally; found cases persist under `proptest-regressions/` and replay in every later run. A found case is a decoder or operation bug: fix that, and add the shrunk case as an example test beside the existing ones — never relax the property.

`CELL_LIMIT` (±2^24) is a decode bound, not a rendering guarantee: `f32` world positions lose integer precision well inside it, so a loaded world near the bound simulates correctly (the `hex-sim` near-limit test) but is not promised to render correctly. Lowering the bound is an owner decision; until then the accepted range is wider than the playable-for-rendering range. Measured (2026-11-18): saved coordinates stay exact — tile positions are `i32` on the wire and only the derived render positions lose precision through `Axial::to_world`'s `i32`→`f32` cast. With cell spacing 27.71 m: from s = q + r/2 ≈ 2^23 the half-step r/2 is lost and tile centers shift up to ~16 m; from s ≈ 9,686,331 (0.577·2^24) adjacent east neighbours round to the same position (ulp 32 m at the bound, wider than the spacing), so two distinct tiles can land on one render position. The camera's `focus` (also `f32`) has the same 32 m quantization there.

## Slots and autosave

The web layer's IndexedDB slots (`web/ui/src/slots.ts` and `persist.ts`) store the same `.hexworld` bytes as a file export, produced by the bridge's `save` command and read back through `hexWorld.load(bytes)` (`crates/hex-app/src/persist.rs`). The world name is slot metadata, not part of the save, so a renamed world needs no format change and an imported file takes its name from the file name. Database `hex-world` version 1 has two object stores:

| Store | Key | Value |
|---|---|---|
| `slots` | `id` (keyPath) | `{id, name, tiles, updatedAt, bytes, mix, map}`: the slot-list summary. `updatedAt` is Unix milliseconds of the last write or open, so the most recent slot resumes on start. `mix` counts tile edges per socket kind (the Worlds mix strip) and `map` keeps up to 400 `[q, r, tile, rotation]` for the thumbnail |
| `saves` | slot id | The `.hexworld` bytes (a `Uint8Array`) |

A write puts both records in one transaction. Autosave runs after every placement, bulldoze, undo and redo, debounced by 600 ms. hex-core's `SaveSlotMeta` (name, save time, tile count, format version) is the engine-side form of the summary; the caller supplies the save time, because hex-core reads no clock (`SystemTime::now` panics on `wasm32-unknown-unknown`).

An empty world is never autosaved: `SaveData::encode` is infallible, but the decoder refuses an empty tile map, so a written slot could not open on the next start. Play cannot reach the state today (the start tile is not undoable and `can_bulldoze` refuses the last tile), so the autosave drops the waiting write and the slot keeps the last state that opens as a guard on the asymmetry (2026-11-16, from the SEC-002 review).

A start recovers from a world that froze or aborted it (ENH-003, 2026-11-16). The start-up resume raises a `hexworld.resuming` flag in `sessionStorage` before it asks the engine to load the most recent slot, and the engine's `loaded` event clears it; a start that finds the flag still raised skips the resume as if the address had `?safe=1` (a refusal also clears the flag, so only an unanswered load keeps skipping). Skipped resumes show the start world, say so in a notice and open the Worlds screen, where the last world can be opened, exported or deleted; no slot is touched. A `.hexworld` file also decodes once per import: the preview's decode is kept keyed by byte length and CRC, and the confirm's load of the same bytes reuses it.
