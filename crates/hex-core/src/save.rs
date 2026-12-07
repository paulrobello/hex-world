//! Versioned binary save and the `.hexworld` file envelope (PRD §12.2, D9). The byte layout,
//! version history, migration rule and error list are the contract in `docs/save-format.md`.
//!
//! The payload is postcard, which is not self-describing: field order and enum variant order are
//! the format. Each version therefore has its own frozen wire structs (module `v1`), converted to
//! and from the runtime types, so a change to [`World`] can never silently change the format.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::axial::Axial;
use crate::catalog::TileCatalog;
use crate::footprint;
use crate::river;
use crate::tile::{TileDef, opposite_edge};
use crate::world::{
    Action, HISTORY_DEPTH, MAX_LEVEL, Orientation, PlacedTile, World, facing_in, footprint_index,
    level_allowed, river_network_uphill, river_tiles_of,
};

/// First bytes of every `.hexworld` file.
pub const SAVE_MAGIC: [u8; 8] = *b"HEXWORLD";

/// The format version [`SaveData::encode`] writes. [`SaveData::decode`] reads `1..=` this.
pub const SAVE_FORMAT_VERSION: u16 = 4;

/// Largest file [`SaveData::decode`] looks at.
pub const MAX_SAVE_BYTES: usize = 16 * 1024 * 1024;

/// Most tiles a decoded world may hold (owner decision, 2026-11-15; PRD §12.2). About ten times
/// the largest measured world, it bounds the history replay's worst-case flood and the cost of
/// running a loaded world.
pub const MAX_SAVE_TILES: usize = 20_000;

/// Magic, version (u16 LE) and payload length (u32 LE). Magic and version are frozen for every
/// version; the length field and CRC trailer belong to the version's layout.
const PREFIX_LEN: usize = 14;

/// Largest `|q|` or `|r|` a saved cell may have. Far beyond any reachable world, and small enough
/// that neighbor and distance arithmetic on a loaded world cannot overflow `i32`.
const CELL_LIMIT: i32 = 1 << 24;

/// CRC-32 (IEEE) trailer over everything before it, u32 LE.
const CRC_LEN: usize = 4;

/// Orbit camera pose, engine-free. `focus` is the orbit pivot in world meters; angles are radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraState {
    pub focus: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

/// Quality tier choice (PRD §9.2). `Auto` lets the game detect a tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualitySetting {
    Auto,
    Low,
    Medium,
    High,
    Ultra,
}

/// Time-of-day auto-run speed: `Off` holds the clock, the others set the real seconds one game day
/// takes. The serde names are save format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DaySpeed {
    #[default]
    Off,
    Min1,
    Min5,
    Min20,
}

impl DaySpeed {
    /// Real seconds per game day, `None` while the clock is held.
    pub fn day_seconds(self) -> Option<f32> {
        match self {
            DaySpeed::Off => None,
            DaySpeed::Min1 => Some(60.0),
            DaySpeed::Min5 => Some(300.0),
            DaySpeed::Min20 => Some(1200.0),
        }
    }
}

/// The hour a world opens at when its save has no clock (format v1 to v3) and the default clock.
pub const NOON_HOUR: f32 = 12.0;

/// Linear gains in `0.0..=1.0` per mix bus (PRD §8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioVolumes {
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
    pub ambience: f32,
    pub ui: f32,
}

/// Player settings that travel with the save.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameSettings {
    pub quality: QualitySetting,
    pub tilt_shift: bool,
    /// The player toggled tilt-shift themselves, so a quality-tier change keeps their toggle and
    /// strength. While false the tier drives tilt-shift (format v2; v1 files load as false).
    pub tilt_shift_chosen: bool,
    pub tilt_shift_strength: f32,
    pub volumes: AudioVolumes,
    /// The world clock, `0.0..24.0` (format v4; earlier files load at noon).
    pub time_of_day_hour: f32,
    /// The clock runs at `time_of_day_speed` (format v4; earlier files load with it off).
    pub time_of_day_auto: bool,
    pub time_of_day_speed: DaySpeed,
}

/// Everything a save holds. Agents are not saved: they are re-derived on load (PRD §12.2).
#[derive(Clone, Debug, PartialEq)]
pub struct SaveData {
    /// Tile map, rotations, seeds and the undo/redo history.
    pub world: World,
    /// Unlocked content ids (P3). Not checked against the catalog.
    pub unlocks: BTreeSet<String>,
    pub camera: CameraState,
    pub settings: GameSettings,
}

/// Summary of a save slot for the slot list. hex-core reads no clock, so the caller supplies the
/// timestamp.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveSlotMeta {
    pub name: String,
    /// Unix time in milliseconds.
    pub saved_at_ms: u64,
    pub tile_count: u32,
    pub format_version: u16,
}

impl SaveSlotMeta {
    pub fn new(name: impl Into<String>, saved_at_ms: u64, save: &SaveData) -> Self {
        Self {
            name: name.into(),
            saved_at_ms,
            tile_count: u32::try_from(save.world.tiles().len()).unwrap_or(u32::MAX),
            format_version: SAVE_FORMAT_VERSION,
        }
    }
}

/// Which history stack an issue was found in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryStack {
    Undo,
    Redo,
}

/// Why a tile map fails the world rules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorldIssue {
    Empty,
    DuplicateCell(Axial),
    /// A coordinate is outside `-2^24..=2^24`.
    OutOfRange(Axial),
    /// A tile level above [`MAX_LEVEL`], or a level its tile may not stand at ([`level_allowed`]).
    LevelOutOfRange {
        cell: Axial,
        level: u8,
    },
    UnknownTile {
        cell: Axial,
        id: String,
    },
    BadRotation {
        cell: Axial,
        rotation: u8,
    },
    /// The tile at `cell` and its neighbor across world edge `edge` do not fit.
    Incompatible {
        cell: Axial,
        edge: u8,
    },
    /// Two footprints, or a footprint and a tile, both cover `cell`.
    FootprintOverlap {
        cell: Axial,
    },
    Disconnected,
    /// More tiles than [`MAX_SAVE_TILES`], with the count.
    TooManyTiles(usize),
    /// A river network that cannot flow downhill ([`river::orient`]): the upper cell and world
    /// edge of its first offending waterfall.
    RiverUphill {
        cell: Axial,
        edge: u8,
    },
}

impl fmt::Display for WorldIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorldIssue::Empty => write!(f, "the world has no tiles"),
            WorldIssue::DuplicateCell(c) => write!(f, "cell ({}, {}) appears twice", c.q, c.r),
            WorldIssue::OutOfRange(c) => write!(f, "cell ({}, {}) is out of range", c.q, c.r),
            WorldIssue::LevelOutOfRange { cell, level } => write!(
                f,
                "level {level} at ({}, {}) is not allowed for its tile (0..={MAX_LEVEL})",
                cell.q, cell.r
            ),
            WorldIssue::UnknownTile { cell, id } => {
                write!(f, "unknown tile {id:?} at ({}, {})", cell.q, cell.r)
            }
            WorldIssue::BadRotation { cell, rotation } => {
                write!(
                    f,
                    "rotation {rotation} at ({}, {}) is not 0..6",
                    cell.q, cell.r
                )
            }
            WorldIssue::Incompatible { cell, edge } => {
                write!(f, "edge {edge} of ({}, {}) does not fit", cell.q, cell.r)
            }
            WorldIssue::FootprintOverlap { cell } => {
                write!(f, "cell ({}, {}) is covered twice", cell.q, cell.r)
            }
            WorldIssue::Disconnected => write!(f, "the world is not connected"),
            WorldIssue::TooManyTiles(n) => write!(f, "{n} tiles exceed the {MAX_SAVE_TILES} cap"),
            WorldIssue::RiverUphill { cell, edge } => write!(
                f,
                "the river over edge {edge} of ({}, {}) runs uphill",
                cell.q, cell.r
            ),
        }
    }
}

/// Why the saved undo/redo history cannot be replayed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryIssue {
    /// Undo plus redo exceeds [`HISTORY_DEPTH`], which play can never produce.
    TooDeep(usize),
    /// Action `index` (0 = the next one applied) does not match the world it applies to.
    Mismatch {
        stack: HistoryStack,
        index: usize,
        cell: Axial,
    },
    /// Applying action `index` leaves a world that breaks the rules.
    InvalidState {
        stack: HistoryStack,
        index: usize,
        issue: WorldIssue,
    },
}

impl fmt::Display for HistoryIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HistoryIssue::TooDeep(n) => {
                write!(f, "{n} history actions exceed the depth {HISTORY_DEPTH}")
            }
            HistoryIssue::Mismatch { stack, index, cell } => write!(
                f,
                "{stack:?} action {index} does not match cell ({}, {})",
                cell.q, cell.r
            ),
            HistoryIssue::InvalidState {
                stack,
                index,
                issue,
            } => write!(
                f,
                "{stack:?} action {index} leaves an invalid world: {issue}"
            ),
        }
    }
}

/// Why a `.hexworld` file was rejected. Decoding never panics on untrusted bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    /// Larger than [`MAX_SAVE_BYTES`].
    TooLarge(usize),
    BadMagic,
    /// Version 0, or newer than [`SAVE_FORMAT_VERSION`].
    UnsupportedVersion(u16),
    /// Shorter than its header says.
    Truncated {
        expected: u64,
        actual: u64,
    },
    /// Extra bytes after the checksum.
    TrailingBytes(u64),
    ChecksumMismatch {
        stored: u32,
        computed: u32,
    },
    /// The payload is not a valid postcard encoding of its version's schema.
    Decode(String),
    /// A camera or settings value is non-finite or out of range; names the field.
    InvalidValue(&'static str),
    InvalidWorld(WorldIssue),
    InvalidHistory(HistoryIssue),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::TooLarge(n) => write!(f, "{n} bytes is over the {MAX_SAVE_BYTES} limit"),
            SaveError::BadMagic => write!(f, "not a .hexworld file"),
            SaveError::UnsupportedVersion(v) => write!(
                f,
                "format version {v} is not supported (this build reads 1..={SAVE_FORMAT_VERSION})"
            ),
            SaveError::Truncated { expected, actual } => {
                write!(f, "file is truncated: {actual} of {expected} bytes")
            }
            SaveError::TrailingBytes(n) => write!(f, "{n} unexpected bytes after the checksum"),
            SaveError::ChecksumMismatch { stored, computed } => write!(
                f,
                "checksum mismatch: stored {stored:#010x}, computed {computed:#010x}"
            ),
            SaveError::Decode(e) => write!(f, "payload does not decode: {e}"),
            SaveError::InvalidValue(field) => write!(f, "{field} is out of range"),
            SaveError::InvalidWorld(issue) => write!(f, "invalid world: {issue}"),
            SaveError::InvalidHistory(issue) => write!(f, "invalid history: {issue}"),
        }
    }
}

impl std::error::Error for SaveError {}

impl SaveData {
    /// The `.hexworld` bytes at [`SAVE_FORMAT_VERSION`]. Autosave slots store the same bytes.
    pub fn encode(&self) -> Vec<u8> {
        let payload = postcard::to_allocvec(&v4::Save::from_runtime(self))
            .expect("postcard serializes the v4 wire structs");
        envelope(SAVE_FORMAT_VERSION, &payload)
    }

    /// Reads a `.hexworld` file of any supported version, migrates it to the current schema and
    /// validates it against `catalog`.
    pub fn decode(bytes: &[u8], catalog: &TileCatalog) -> Result<Self, SaveError> {
        let (version, payload) = open_envelope(bytes)?;
        let mut save = migrate(version, payload)?;
        save.validate(catalog)?;
        save.world.rebuild_members(catalog);
        Ok(save)
    }

    fn validate(&self, catalog: &TileCatalog) -> Result<(), SaveError> {
        validate_values(&self.camera, &self.settings)?;
        validate_tiles(self.world.tiles(), catalog).map_err(SaveError::InvalidWorld)?;
        validate_history(&self.world, catalog).map_err(SaveError::InvalidHistory)
    }
}

/// Wraps a payload: magic, version, payload length, payload, CRC-32 of all of that.
fn envelope(version: u16, payload: &[u8]) -> Vec<u8> {
    let len = u32::try_from(payload.len()).expect("a save payload is far below 4 GiB");
    let mut out = Vec::with_capacity(PREFIX_LEN + payload.len() + CRC_LEN);
    out.extend_from_slice(&SAVE_MAGIC);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(payload);
    let crc = crc32fast::hash(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

/// Checks the envelope in contract order and returns the version and payload.
fn open_envelope(bytes: &[u8]) -> Result<(u16, &[u8]), SaveError> {
    if bytes.len() > MAX_SAVE_BYTES {
        return Err(SaveError::TooLarge(bytes.len()));
    }
    let seen = bytes.len().min(SAVE_MAGIC.len());
    if bytes[..seen] != SAVE_MAGIC[..seen] {
        return Err(SaveError::BadMagic);
    }
    let actual = bytes.len() as u64;
    if bytes.len() < PREFIX_LEN {
        return Err(SaveError::Truncated {
            expected: (PREFIX_LEN + CRC_LEN) as u64,
            actual,
        });
    }
    let version = u16::from_le_bytes([bytes[8], bytes[9]]);
    if version == 0 || version > SAVE_FORMAT_VERSION {
        return Err(SaveError::UnsupportedVersion(version));
    }
    let declared = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as u64;
    let expected = (PREFIX_LEN + CRC_LEN) as u64 + declared;
    if actual < expected {
        return Err(SaveError::Truncated { expected, actual });
    }
    if actual > expected {
        return Err(SaveError::TrailingBytes(actual - expected));
    }
    let body_end = bytes.len() - CRC_LEN;
    let stored = u32::from_le_bytes([
        bytes[body_end],
        bytes[body_end + 1],
        bytes[body_end + 2],
        bytes[body_end + 3],
    ]);
    let computed = crc32fast::hash(&bytes[..body_end]);
    if stored != computed {
        return Err(SaveError::ChecksumMismatch { stored, computed });
    }
    Ok((version, &bytes[PREFIX_LEN..body_end]))
}

/// The migration chain: decodes `payload` with its version's wire structs, upgrades them one
/// version at a time to the current one, and converts to runtime types. Rules are not checked.
/// A new version `N` adds an arm `N => …` and turns the `N - 1` arm into an upgrade step.
pub(crate) fn migrate(version: u16, payload: &[u8]) -> Result<SaveData, SaveError> {
    match version {
        1 => v4::Save::from(v3::Save::from(v2::Save::from(decode_exact::<v1::Save>(
            payload,
        )?)))
        .into_runtime(),
        2 => v4::Save::from(v3::Save::from(decode_exact::<v2::Save>(payload)?)).into_runtime(),
        3 => v4::Save::from(decode_exact::<v3::Save>(payload)?).into_runtime(),
        4 => decode_exact::<v4::Save>(payload)?.into_runtime(),
        v => Err(SaveError::UnsupportedVersion(v)),
    }
}

/// Postcard decode that also rejects unread payload bytes (`from_bytes` would ignore them).
fn decode_exact<'a, T: Deserialize<'a>>(payload: &'a [u8]) -> Result<T, SaveError> {
    let (value, rest) =
        postcard::take_from_bytes(payload).map_err(|e| SaveError::Decode(e.to_string()))?;
    if !rest.is_empty() {
        return Err(SaveError::Decode(format!(
            "{} unread payload bytes",
            rest.len()
        )));
    }
    Ok(value)
}

fn validate_values(camera: &CameraState, settings: &GameSettings) -> Result<(), SaveError> {
    let finite: [(&'static str, f32); 8] = [
        ("camera.focus.x", camera.focus[0]),
        ("camera.focus.y", camera.focus[1]),
        ("camera.focus.z", camera.focus[2]),
        ("camera.yaw", camera.yaw),
        ("camera.pitch", camera.pitch),
        ("camera.distance", camera.distance),
        ("settings.tilt_shift_strength", settings.tilt_shift_strength),
        ("settings.time_of_day_hour", settings.time_of_day_hour),
    ];
    if let Some((field, _)) = finite.iter().find(|(_, v)| !v.is_finite()) {
        return Err(SaveError::InvalidValue(field));
    }
    if !(0.0..24.0).contains(&settings.time_of_day_hour) {
        return Err(SaveError::InvalidValue("settings.time_of_day_hour"));
    }
    let v = &settings.volumes;
    let gains: [(&'static str, f32); 5] = [
        ("settings.volumes.master", v.master),
        ("settings.volumes.music", v.music),
        ("settings.volumes.sfx", v.sfx),
        ("settings.volumes.ambience", v.ambience),
        ("settings.volumes.ui", v.ui),
    ];
    match gains.iter().find(|(_, g)| !(0.0..=1.0).contains(g)) {
        Some((field, _)) => Err(SaveError::InvalidValue(field)),
        None => Ok(()),
    }
}

/// The per-tile rules for one anchor and its tile: the cell in range, the tile known, the
/// rotation `0..6`, the level allowed, and a mega tile's ring cells in range.
fn check_tile(cell: Axial, tile: &PlacedTile, catalog: &TileCatalog) -> Result<(), WorldIssue> {
    let out_of_range = |c: Axial| {
        [c.q, c.r]
            .iter()
            .any(|v| !(-CELL_LIMIT..=CELL_LIMIT).contains(v))
    };
    if out_of_range(cell) {
        return Err(WorldIssue::OutOfRange(cell));
    }
    let Some(def) = catalog.get(&tile.def) else {
        return Err(WorldIssue::UnknownTile {
            cell,
            id: tile.def.clone(),
        });
    };
    if tile.rotation >= 6 {
        return Err(WorldIssue::BadRotation {
            cell,
            rotation: tile.rotation,
        });
    }
    if !level_allowed(def, tile.level) {
        return Err(WorldIssue::LevelOutOfRange {
            cell,
            level: tile.level,
        });
    }
    // The anchor is in range, so its ring cells are at most one past the limit.
    if def.is_mega()
        && let Some(&m) = footprint::members(cell).iter().find(|&&m| out_of_range(m))
    {
        return Err(WorldIssue::OutOfRange(m));
    }
    Ok(())
}

/// The seam rule for one occupied cell against its neighbours: the same `facing_in` and
/// `facings_meet` check the whole-map sweep runs, skipping same-anchor neighbours. `sweep` is 3
/// in the full pass (the rule is symmetric, so each touching pair is checked once) and 6 when
/// the incremental replay checks only the cells one action touched.
fn check_edges(
    tiles: &BTreeMap<Axial, PlacedTile>,
    members: &BTreeMap<Axial, Axial>,
    catalog: &TileCatalog,
    occupied: &BTreeSet<Axial>,
    cell: Axial,
    sweep: u8,
) -> Result<(), WorldIssue> {
    let anchor = |c: Axial| members.get(&c).copied().unwrap_or(c);
    for w in 0..sweep {
        let n = cell.neighbor(w);
        if !occupied.contains(&n) || anchor(n) == anchor(cell) {
            continue;
        }
        let mine = facing_in(tiles, members, catalog, cell, w);
        let theirs = facing_in(tiles, members, catalog, n, opposite_edge(w));
        let fits = match (mine, theirs) {
            (Some(a), Some(b)) => catalog.facings_meet(a, b),
            _ => false,
        };
        if !fits {
            return Err(WorldIssue::Incompatible { cell, edge: w });
        }
    }
    Ok(())
}

/// The world rules every reachable world obeys: non-empty, coordinates in range (a mega tile's ring
/// cells too), known tiles, rotations `0..6`, no cell covered twice, every touching edge pair
/// compatible, one connected piece, and river networks that flow downhill. A mega tile is saved once, at its anchor; its footprint
/// comes from its definition. The range check runs before any neighbor arithmetic.
fn validate_tiles(
    tiles: &BTreeMap<Axial, PlacedTile>,
    catalog: &TileCatalog,
) -> Result<(), WorldIssue> {
    let Some(&start) = tiles.keys().next() else {
        return Err(WorldIssue::Empty);
    };
    for (&cell, t) in tiles {
        check_tile(cell, t, catalog)?;
    }
    let members =
        footprint_index(tiles, catalog).map_err(|cell| WorldIssue::FootprintOverlap { cell })?;
    let occupied: BTreeSet<Axial> = tiles.keys().chain(members.keys()).copied().collect();
    // The seam rule (`TileCatalog::facings_meet`) is symmetric, so checking world edges 0..3 of
    // every occupied cell covers each touching pair once.
    for &cell in &occupied {
        check_edges(tiles, &members, catalog, &occupied, cell, 3)?;
    }
    let mut seen: BTreeSet<Axial> = BTreeSet::from([start]);
    let mut stack = vec![start];
    while let Some(cell) = stack.pop() {
        for e in 0..6 {
            let n = cell.neighbor(e);
            if occupied.contains(&n) && seen.insert(n) {
                stack.push(n);
            }
        }
    }
    if seen.len() != occupied.len() {
        return Err(WorldIssue::Disconnected);
    }
    river::orient(&river_tiles_of(tiles, catalog))
        .map(|_| ())
        .map_err(uphill_issue)
}

/// The [`WorldIssue`] for a river network's first uphill seam.
fn uphill_issue(u: river::Uphill) -> WorldIssue {
    WorldIssue::RiverUphill {
        cell: u.cell,
        edge: u.edge,
    }
}

/// Whether a `Replace` keeps its footprint kind. Undo and redo swap only the anchor's tile, so a
/// replace between a single and a mega tile would leave the members stale. A definition missing
/// from `catalog` counts as a single tile; the world check then reports it.
fn same_footprint(catalog: &TileCatalog, from: &PlacedTile, to: &PlacedTile) -> bool {
    let mega = |t: &PlacedTile| catalog.get(&t.def).is_some_and(TileDef::is_mega);
    mega(from) == mega(to)
}

/// Replays the whole undo stack backward and the whole redo stack forward from the current world,
/// as [`World::undo`] and [`World::redo`] would, checking each action against the cell it touches
/// and the world it leaves. Those methods skip rule checks, so a tampered history would otherwise
/// reach play. The replay checks each action locally (see [`Replay::step`]), so the cost is the
/// history depth, not depth times world size.
fn validate_history(world: &World, catalog: &TileCatalog) -> Result<(), HistoryIssue> {
    let (undo, redo) = world.history_stacks();
    let depth = undo.len() + redo.len();
    if depth > HISTORY_DEPTH {
        return Err(HistoryIssue::TooDeep(depth));
    }
    let mut replay = Replay::new(world, catalog);
    for (index, action) in undo.iter().rev().enumerate() {
        replay.step(catalog, HistoryStack::Undo, index, action, true)?;
    }
    // Each walk starts from the saved world: the undo walk reconstructs earlier states and the
    // redo walk the states undo left behind.
    let mut replay = Replay::new(world, catalog);
    for (index, action) in redo.iter().rev().enumerate() {
        replay.step(catalog, HistoryStack::Redo, index, action, false)?;
    }
    Ok(())
}

/// The replay's state: the tile map a stack walk reconstructs, plus the footprint index and the
/// occupied set derived from it, so one action updates all three together.
struct Replay {
    tiles: BTreeMap<Axial, PlacedTile>,
    members: BTreeMap<Axial, Axial>,
    occupied: BTreeSet<Axial>,
}

impl Replay {
    /// From the saved world. Decode has already validated it, so the footprint index cannot
    /// collide.
    fn new(world: &World, catalog: &TileCatalog) -> Self {
        let tiles = world.tiles().clone();
        let members = footprint_index(&tiles, catalog).expect("decode validated the saved world");
        let occupied: BTreeSet<Axial> = tiles.keys().chain(members.keys()).copied().collect();
        Self {
            tiles,
            members,
            occupied,
        }
    }

    /// Applies one replayed `action` (inverse for the undo walk, forward for the redo walk) and
    /// checks the world it leaves: the touched tile, its footprint's overlap and edges, and the
    /// connectivity the change can break. The rest of the full sweep cannot change under one
    /// action: unchanged tiles stay valid, and a removal creates no new touching pair. Failures
    /// report the same [`HistoryIssue`] the per-step full validation would.
    fn step(
        &mut self,
        catalog: &TileCatalog,
        stack: HistoryStack,
        index: usize,
        action: &Action,
        inverse: bool,
    ) -> Result<(), HistoryIssue> {
        let cell = action.cell();
        // The pre-state decides which rules this one change can break.
        let was_present = self.tiles.contains_key(&cell);
        let was_empty = self.tiles.is_empty();
        let was_mega = self
            .tiles
            .get(&cell)
            .and_then(|t| catalog.get(&t.def))
            .is_some_and(TileDef::is_mega);
        let mut footprint_cells = Vec::new();
        let mut former = Vec::new();
        if was_present {
            if was_mega {
                footprint_cells.extend(footprint::members(cell));
            } else {
                footprint_cells.push(cell);
            }
            for &c in &footprint_cells {
                former.extend(
                    (0..6u8)
                        .map(|w| c.neighbor(w))
                        .filter(|&n| self.occupied.contains(&n) && !footprint_cells.contains(&n)),
                );
            }
            former.sort_unstable();
            former.dedup();
        }
        let ok = match (inverse, action) {
            (true, Action::Place { cell, tile }) => self.tiles.remove(cell).as_ref() == Some(tile),
            (true, Action::Bulldoze { cell, tile }) => {
                self.tiles.insert(*cell, tile.clone()).is_none()
            }
            (true, Action::Replace { cell, from, to }) => {
                same_footprint(catalog, from, to)
                    && self.tiles.insert(*cell, from.clone()).as_ref() == Some(to)
            }
            (false, Action::Place { cell, tile }) => {
                self.tiles.insert(*cell, tile.clone()).is_none()
            }
            (false, Action::Bulldoze { cell, tile }) => {
                self.tiles.remove(cell).as_ref() == Some(tile)
            }
            (false, Action::Replace { cell, from, to }) => {
                same_footprint(catalog, from, to)
                    && self.tiles.insert(*cell, to.clone()).as_ref() == Some(from)
            }
        };
        if !ok {
            return Err(HistoryIssue::Mismatch { stack, index, cell });
        }
        let Some(tile) = self.tiles.get(&cell).cloned() else {
            // A removal: the footprint can only empty the map or have held it together.
            if was_mega {
                for m in footprint::members(cell).into_iter().skip(1) {
                    self.members.remove(&m);
                    self.occupied.remove(&m);
                }
            }
            self.occupied.remove(&cell);
            if self.tiles.is_empty() {
                return Err(HistoryIssue::InvalidState {
                    stack,
                    index,
                    issue: WorldIssue::Empty,
                });
            }
            if former.len() > 1 {
                let mut seen = BTreeSet::from([former[0]]);
                let mut rest: BTreeSet<Axial> = former[1..].iter().copied().collect();
                let mut pending = vec![former[0]];
                while let Some(c) = pending.pop() {
                    for w in 0..6u8 {
                        let n = c.neighbor(w);
                        if self.occupied.contains(&n) && seen.insert(n) {
                            if rest.remove(&n) && rest.is_empty() {
                                pending.clear();
                                break;
                            }
                            pending.push(n);
                        }
                    }
                }
                if !rest.is_empty() {
                    return Err(HistoryIssue::InvalidState {
                        stack,
                        index,
                        issue: WorldIssue::Disconnected,
                    });
                }
            }
            return Ok(());
        };
        // An insertion or a replace: the tile itself, then what its footprint touches.
        check_tile(cell, &tile, catalog).map_err(|issue| HistoryIssue::InvalidState {
            stack,
            index,
            issue,
        })?;
        let mega = catalog.get(&tile.def).is_some_and(TileDef::is_mega);
        if !was_present {
            // A fresh footprint claims cells the pre-state must leave free, its anchor
            // included: an anchor sitting in another mega's ring is an overlap.
            let mut claimed = vec![cell];
            if mega {
                claimed.extend(footprint::members(cell).into_iter().skip(1));
            }
            for c in &claimed {
                let overlapped =
                    self.members.contains_key(c) || (c != &cell && self.tiles.contains_key(c));
                if overlapped {
                    return Err(HistoryIssue::InvalidState {
                        stack,
                        index,
                        issue: WorldIssue::FootprintOverlap { cell: *c },
                    });
                }
            }
        }
        if mega {
            for m in footprint::members(cell).into_iter().skip(1) {
                self.members.insert(m, cell);
                self.occupied.insert(m);
            }
        }
        self.occupied.insert(cell);
        let mut touched = vec![cell];
        if mega {
            touched.extend(footprint::members(cell).into_iter().skip(1));
        }
        for c in &touched {
            check_edges(&self.tiles, &self.members, catalog, &self.occupied, *c, 6).map_err(
                |issue| HistoryIssue::InvalidState {
                    stack,
                    index,
                    issue,
                },
            )?;
        }
        if !was_present && !was_empty {
            let inside: BTreeSet<Axial> = touched.iter().copied().collect();
            let touches = touched.iter().any(|&c| {
                (0..6u8).any(|w| {
                    let n = c.neighbor(w);
                    self.occupied.contains(&n) && !inside.contains(&n)
                })
            });
            if !touches {
                return Err(HistoryIssue::InvalidState {
                    stack,
                    index,
                    issue: WorldIssue::Disconnected,
                });
            }
        }
        // An insertion can only break the river networks the inserted tile joins; a removal
        // never makes a legal network run uphill.
        let def = catalog.get(&tile.def).expect("check_tile found the tile");
        let o = Orientation::new(tile.rotation, tile.level);
        river_network_uphill(&self.tiles, catalog, cell, def, o).map_err(|u| {
            HistoryIssue::InvalidState {
                stack,
                index,
                issue: uphill_issue(u),
            }
        })
    }
}

/// The pre-incremental per-step full validation, kept as the replay's test oracle:
/// `incremental_history_replay_matches_the_full_sweep` compares the two over played worlds and
/// tampered histories.
#[cfg(test)]
fn validate_history_full(world: &World, catalog: &TileCatalog) -> Result<(), HistoryIssue> {
    let (undo, redo) = world.history_stacks();
    let depth = undo.len() + redo.len();
    if depth > HISTORY_DEPTH {
        return Err(HistoryIssue::TooDeep(depth));
    }
    let mut tiles = world.tiles().clone();
    for (index, action) in undo.iter().rev().enumerate() {
        let stack = HistoryStack::Undo;
        let ok = match action {
            Action::Place { cell, tile } => tiles.remove(cell).as_ref() == Some(tile),
            Action::Bulldoze { cell, tile } => tiles.insert(*cell, tile.clone()).is_none(),
            Action::Replace { cell, from, to } => {
                same_footprint(catalog, from, to)
                    && tiles.insert(*cell, from.clone()).as_ref() == Some(to)
            }
        };
        check_step(&tiles, catalog, stack, index, action, ok)?;
    }
    let mut tiles = world.tiles().clone();
    for (index, action) in redo.iter().rev().enumerate() {
        let stack = HistoryStack::Redo;
        let ok = match action {
            Action::Place { cell, tile } => tiles.insert(*cell, tile.clone()).is_none(),
            Action::Bulldoze { cell, tile } => tiles.remove(cell).as_ref() == Some(tile),
            Action::Replace { cell, from, to } => {
                same_footprint(catalog, from, to)
                    && tiles.insert(*cell, to.clone()).as_ref() == Some(from)
            }
        };
        check_step(&tiles, catalog, stack, index, action, ok)?;
    }
    Ok(())
}

#[cfg(test)]
fn check_step(
    tiles: &BTreeMap<Axial, PlacedTile>,
    catalog: &TileCatalog,
    stack: HistoryStack,
    index: usize,
    action: &Action,
    matched: bool,
) -> Result<(), HistoryIssue> {
    if !matched {
        return Err(HistoryIssue::Mismatch {
            stack,
            index,
            cell: action.cell(),
        });
    }
    validate_tiles(tiles, catalog).map_err(|issue| HistoryIssue::InvalidState {
        stack,
        index,
        issue,
    })
}

/// Format version 1 wire schema. Frozen: never edit these types once a v1 file exists; add a
/// `v2` module and an upgrade step instead (docs/save-format.md).
mod v1 {
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Save {
        pub world_seed: u64,
        /// Sorted by `(q, r)`.
        pub tiles: Vec<Tile>,
        /// Oldest first.
        pub undo: Vec<HistoryAction>,
        /// The next redo last.
        pub redo: Vec<HistoryAction>,
        /// Sorted.
        pub unlocks: Vec<String>,
        pub camera: Camera,
        pub settings: Settings,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Tile {
        pub q: i32,
        pub r: i32,
        /// Elevation level (PRD D5, live from P4). Decode rejects anything above [`MAX_LEVEL`];
        /// the world rules then check it against the tile ([`level_allowed`]).
        pub level: u8,
        pub def: String,
        pub rotation: u8,
        pub seed: u64,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) enum ActionKind {
        Place,
        Bulldoze,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct HistoryAction {
        pub kind: ActionKind,
        pub tile: Tile,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Camera {
        pub focus: [f32; 3],
        pub yaw: f32,
        pub pitch: f32,
        pub distance: f32,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) enum Quality {
        Auto,
        Low,
        Medium,
        High,
        Ultra,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Settings {
        pub quality: Quality,
        pub tilt_shift: bool,
        pub tilt_shift_strength: f32,
        pub volume_master: f32,
        pub volume_music: f32,
        pub volume_sfx: f32,
        pub volume_ambience: f32,
        pub volume_ui: f32,
    }

    impl Tile {
        pub(super) fn new(cell: Axial, t: &PlacedTile) -> Self {
            Self {
                q: cell.q,
                r: cell.r,
                level: t.level,
                def: t.def.clone(),
                rotation: t.rotation,
                seed: t.seed,
            }
        }

        pub(super) fn into_runtime(self) -> Result<(Axial, PlacedTile), WorldIssue> {
            let cell = Axial::new(self.q, self.r);
            if self.level > MAX_LEVEL {
                return Err(WorldIssue::LevelOutOfRange {
                    cell,
                    level: self.level,
                });
            }
            Ok((
                cell,
                PlacedTile {
                    def: self.def,
                    rotation: self.rotation,
                    level: self.level,
                    seed: self.seed,
                },
            ))
        }
    }
}

/// Format version 2: v1 plus `Settings::tilt_shift_chosen`, the player's own tilt-shift toggle
/// (owner, 2026-10-14). Tiles, history and camera keep v1's wire types. Frozen once a v2 file exists.
mod v2 {
    use super::v1::{Camera, HistoryAction, Quality, Tile};
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Save {
        pub world_seed: u64,
        /// Sorted by `(q, r)`.
        pub tiles: Vec<Tile>,
        /// Oldest first.
        pub undo: Vec<HistoryAction>,
        /// The next redo last.
        pub redo: Vec<HistoryAction>,
        /// Sorted.
        pub unlocks: Vec<String>,
        pub camera: Camera,
        pub settings: Settings,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Settings {
        pub quality: Quality,
        pub tilt_shift: bool,
        pub tilt_shift_chosen: bool,
        pub tilt_shift_strength: f32,
        pub volume_master: f32,
        pub volume_music: f32,
        pub volume_sfx: f32,
        pub volume_ambience: f32,
        pub volume_ui: f32,
    }

    /// v1 to v2: a v1 file cannot say whether its tilt-shift was the player's toggle or the
    /// tier's default, so it loads as not chosen and the tier drives tilt-shift.
    impl From<v1::Save> for Save {
        fn from(v: v1::Save) -> Self {
            let s = v.settings;
            Self {
                world_seed: v.world_seed,
                tiles: v.tiles,
                undo: v.undo,
                redo: v.redo,
                unlocks: v.unlocks,
                camera: v.camera,
                settings: Settings {
                    quality: s.quality,
                    tilt_shift: s.tilt_shift,
                    tilt_shift_chosen: false,
                    tilt_shift_strength: s.tilt_shift_strength,
                    volume_master: s.volume_master,
                    volume_music: s.volume_music,
                    volume_sfx: s.volume_sfx,
                    volume_ambience: s.volume_ambience,
                    volume_ui: s.volume_ui,
                },
            }
        }
    }
}

/// Format version 3: v2 plus the `Replace` history record (owner feedback, 2026-10-14: Ctrl or
/// Cmd-click swaps a placed tile as one undoable action). Tiles, camera and settings keep the v1 and
/// v2 wire types. Frozen once a v3 file exists.
mod v3 {
    use super::v1::{Camera, Tile};
    use super::v2::Settings;
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Save {
        pub world_seed: u64,
        /// Sorted by `(q, r)`.
        pub tiles: Vec<Tile>,
        /// Oldest first.
        pub undo: Vec<HistoryAction>,
        /// The next redo last.
        pub redo: Vec<HistoryAction>,
        /// Sorted.
        pub unlocks: Vec<String>,
        pub camera: Camera,
        pub settings: Settings,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) enum ActionKind {
        Place,
        Bulldoze,
        Replace,
    }

    /// `tile` is the tile a `Place` or `Replace` put down, or the tile a `Bulldoze` removed, and its
    /// `q` and `r` are the action's cell. `replaced` is the tile a `Replace` swapped out, at the same
    /// cell; it is `None` for the other kinds.
    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct HistoryAction {
        pub kind: ActionKind,
        pub tile: Tile,
        pub replaced: Option<Tile>,
    }

    /// v2 to v3: every v2 record is a `Place` or a `Bulldoze`, which v3 keeps as they were.
    impl From<v2::Save> for Save {
        fn from(v: v2::Save) -> Self {
            let up = |a: v1::HistoryAction| HistoryAction {
                kind: match a.kind {
                    v1::ActionKind::Place => ActionKind::Place,
                    v1::ActionKind::Bulldoze => ActionKind::Bulldoze,
                },
                tile: a.tile,
                replaced: None,
            };
            Self {
                world_seed: v.world_seed,
                tiles: v.tiles,
                undo: v.undo.into_iter().map(up).collect(),
                redo: v.redo.into_iter().map(up).collect(),
                unlocks: v.unlocks,
                camera: v.camera,
                settings: v.settings,
            }
        }
    }

    impl HistoryAction {
        pub(super) fn new(action: &Action) -> Self {
            match action {
                Action::Place { cell, tile } => Self {
                    kind: ActionKind::Place,
                    tile: Tile::new(*cell, tile),
                    replaced: None,
                },
                Action::Bulldoze { cell, tile } => Self {
                    kind: ActionKind::Bulldoze,
                    tile: Tile::new(*cell, tile),
                    replaced: None,
                },
                Action::Replace { cell, from, to } => Self {
                    kind: ActionKind::Replace,
                    tile: Tile::new(*cell, to),
                    replaced: Some(Tile::new(*cell, from)),
                },
            }
        }

        /// `Err(None)` is a record whose kind and `replaced` disagree, or whose two tiles sit on
        /// different cells; `Err(Some(issue))` is a tile that breaks a structural rule.
        fn into_runtime(self) -> Result<Action, Option<WorldIssue>> {
            let (cell, tile) = self.tile.into_runtime().map_err(Some)?;
            let replaced = match self.replaced {
                Some(t) => Some(t.into_runtime().map_err(Some)?),
                None => None,
            };
            match (self.kind, replaced) {
                (ActionKind::Place, None) => Ok(Action::Place { cell, tile }),
                (ActionKind::Bulldoze, None) => Ok(Action::Bulldoze { cell, tile }),
                (ActionKind::Replace, Some((at, from))) if at == cell => Ok(Action::Replace {
                    cell,
                    from,
                    to: tile,
                }),
                _ => Err(None),
            }
        }
    }

    /// Converts one history stack; issues use [`HistoryIssue`] indices (0 = the next applied).
    pub(super) fn history_into_runtime(
        actions: Vec<HistoryAction>,
        stack: HistoryStack,
    ) -> Result<Vec<Action>, SaveError> {
        let len = actions.len();
        actions
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                let index = len - 1 - i;
                let cell = Axial::new(a.tile.q, a.tile.r);
                a.into_runtime().map_err(|issue| {
                    SaveError::InvalidHistory(match issue {
                        Some(issue) => HistoryIssue::InvalidState {
                            stack,
                            index,
                            issue,
                        },
                        None => HistoryIssue::Mismatch { stack, index, cell },
                    })
                })
            })
            .collect()
    }
}

/// Format version 4: v3 plus the world clock in `Settings` (day/night, 2026-12-06): the hour, whether
/// it runs and its speed. History, tiles and camera keep the v1 to v3 wire types. Frozen once a v4
/// file exists.
mod v4 {
    use super::v1::{Camera, Quality, Tile};
    use super::v3::HistoryAction;
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Save {
        pub world_seed: u64,
        /// Sorted by `(q, r)`.
        pub tiles: Vec<Tile>,
        /// Oldest first.
        pub undo: Vec<HistoryAction>,
        /// The next redo last.
        pub redo: Vec<HistoryAction>,
        /// Sorted.
        pub unlocks: Vec<String>,
        pub camera: Camera,
        pub settings: Settings,
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    pub(super) struct Settings {
        pub quality: Quality,
        pub tilt_shift: bool,
        pub tilt_shift_chosen: bool,
        pub tilt_shift_strength: f32,
        pub volume_master: f32,
        pub volume_music: f32,
        pub volume_sfx: f32,
        pub volume_ambience: f32,
        pub volume_ui: f32,
        pub time_of_day_hour: f32,
        pub time_of_day_auto: bool,
        pub time_of_day_speed: DaySpeed,
    }

    /// v3 to v4: a v3 file has no clock, so it opens at noon with Auto off.
    impl From<v3::Save> for Save {
        fn from(v: v3::Save) -> Self {
            let s = v.settings;
            Self {
                world_seed: v.world_seed,
                tiles: v.tiles,
                undo: v.undo,
                redo: v.redo,
                unlocks: v.unlocks,
                camera: v.camera,
                settings: Settings {
                    quality: s.quality,
                    tilt_shift: s.tilt_shift,
                    tilt_shift_chosen: s.tilt_shift_chosen,
                    tilt_shift_strength: s.tilt_shift_strength,
                    volume_master: s.volume_master,
                    volume_music: s.volume_music,
                    volume_sfx: s.volume_sfx,
                    volume_ambience: s.volume_ambience,
                    volume_ui: s.volume_ui,
                    time_of_day_hour: NOON_HOUR,
                    time_of_day_auto: false,
                    time_of_day_speed: DaySpeed::Off,
                },
            }
        }
    }

    impl Save {
        pub(super) fn from_runtime(save: &SaveData) -> Self {
            let (undo, redo) = save.world.history_stacks();
            let c = &save.camera;
            let s = &save.settings;
            Self {
                world_seed: save.world.seed(),
                tiles: save
                    .world
                    .tiles()
                    .iter()
                    .map(|(&cell, t)| Tile::new(cell, t))
                    .collect(),
                undo: undo.iter().map(v3::HistoryAction::new).collect(),
                redo: redo.iter().map(v3::HistoryAction::new).collect(),
                unlocks: save.unlocks.iter().cloned().collect(),
                camera: Camera {
                    focus: c.focus,
                    yaw: c.yaw,
                    pitch: c.pitch,
                    distance: c.distance,
                },
                settings: Settings {
                    quality: match s.quality {
                        QualitySetting::Auto => Quality::Auto,
                        QualitySetting::Low => Quality::Low,
                        QualitySetting::Medium => Quality::Medium,
                        QualitySetting::High => Quality::High,
                        QualitySetting::Ultra => Quality::Ultra,
                    },
                    tilt_shift: s.tilt_shift,
                    tilt_shift_chosen: s.tilt_shift_chosen,
                    tilt_shift_strength: s.tilt_shift_strength,
                    volume_master: s.volumes.master,
                    volume_music: s.volumes.music,
                    volume_sfx: s.volumes.sfx,
                    volume_ambience: s.volumes.ambience,
                    volume_ui: s.volumes.ui,
                    time_of_day_hour: s.time_of_day_hour,
                    time_of_day_auto: s.time_of_day_auto,
                    time_of_day_speed: s.time_of_day_speed,
                },
            }
        }

        /// Structural conversion only. It catches the rules the runtime types cannot carry:
        /// duplicate cells (a map would silently keep one), levels above MAX_LEVEL, and more
        /// tiles than [`MAX_SAVE_TILES`].
        pub(super) fn into_runtime(self) -> Result<SaveData, SaveError> {
            if self.tiles.len() > MAX_SAVE_TILES {
                return Err(SaveError::InvalidWorld(WorldIssue::TooManyTiles(
                    self.tiles.len(),
                )));
            }
            let mut tiles: BTreeMap<Axial, PlacedTile> = BTreeMap::new();
            for t in self.tiles {
                let (cell, tile) = t.into_runtime().map_err(SaveError::InvalidWorld)?;
                if tiles.insert(cell, tile).is_some() {
                    return Err(SaveError::InvalidWorld(WorldIssue::DuplicateCell(cell)));
                }
            }
            let undo: VecDeque<Action> =
                v3::history_into_runtime(self.undo, HistoryStack::Undo)?.into();
            let redo: Vec<Action> = v3::history_into_runtime(self.redo, HistoryStack::Redo)?;
            let s = self.settings;
            Ok(SaveData {
                world: World::from_parts(self.world_seed, tiles, undo, redo),
                unlocks: self.unlocks.into_iter().collect(),
                camera: CameraState {
                    focus: self.camera.focus,
                    yaw: self.camera.yaw,
                    pitch: self.camera.pitch,
                    distance: self.camera.distance,
                },
                settings: GameSettings {
                    quality: match s.quality {
                        Quality::Auto => QualitySetting::Auto,
                        Quality::Low => QualitySetting::Low,
                        Quality::Medium => QualitySetting::Medium,
                        Quality::High => QualitySetting::High,
                        Quality::Ultra => QualitySetting::Ultra,
                    },
                    tilt_shift: s.tilt_shift,
                    tilt_shift_chosen: s.tilt_shift_chosen,
                    tilt_shift_strength: s.tilt_shift_strength,
                    volumes: AudioVolumes {
                        master: s.volume_master,
                        music: s.volume_music,
                        sfx: s.volume_sfx,
                        ambience: s.volume_ambience,
                        ui: s.volume_ui,
                    },
                    time_of_day_hour: s.time_of_day_hour,
                    time_of_day_auto: s.time_of_day_auto,
                    time_of_day_speed: s.time_of_day_speed,
                },
            })
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::world::Orientation;

    fn catalog() -> TileCatalog {
        TileCatalog::builtin().unwrap_or_else(|e| panic!("{e}"))
    }

    const EAST: Axial = Axial { q: 1, r: 0 };
    const WEST: Axial = Axial { q: -1, r: 0 };

    pub(crate) fn camera() -> CameraState {
        CameraState {
            focus: [12.5, 0.0, -3.25],
            yaw: 0.75,
            pitch: 0.9,
            distance: 180.0,
        }
    }

    pub(crate) fn settings() -> GameSettings {
        GameSettings {
            quality: QualitySetting::High,
            tilt_shift: true,
            tilt_shift_chosen: true,
            tilt_shift_strength: 0.6,
            volumes: AudioVolumes {
                master: 0.8,
                music: 0.5,
                sfx: 1.0,
                ambience: 0.7,
                ui: 0.0,
            },
            time_of_day_hour: 21.5,
            time_of_day_auto: true,
            time_of_day_speed: DaySpeed::Min5,
        }
    }

    /// Three places, a bulldoze and one undo: both history stacks are non-empty.
    fn sample(c: &TileCatalog) -> SaveData {
        let mut w = World::new(42);
        w.place(c, EAST, "road_straight", Orientation::new(1, 0))
            .unwrap();
        w.place(c, WEST, "forest", Orientation::new(2, 0)).unwrap();
        w.place(c, Axial::new(0, 1), "meadow", Orientation::new(0, 0))
            .unwrap();
        w.bulldoze(c, WEST).unwrap();
        w.undo(c);
        SaveData {
            world: w,
            unlocks: BTreeSet::from(["windmill".to_owned()]),
            camera: camera(),
            settings: settings(),
        }
    }

    /// Tiles without rail beyond a station's stopped rail ends (owner, 2026-10-25) pass load
    /// validation, history included.
    #[test]
    fn tiles_against_a_stopped_rail_end_load() {
        let c = catalog();
        let mut w = World::new(42);
        w.place(&c, EAST, "rail_station", Orientation::new(1, 0))
            .unwrap();
        w.place(&c, Axial::new(1, 1), "meadow", Orientation::new(0, 0))
            .unwrap();
        w.place(&c, Axial::new(1, -1), "forest", Orientation::new(0, 0))
            .unwrap();
        w.undo(&c);
        let save = SaveData {
            world: w,
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        assert_eq!(decode(&save.encode()).unwrap(), save);
    }

    fn wire(save: &SaveData) -> v4::Save {
        v4::Save::from_runtime(save)
    }

    fn file(wire: &v4::Save) -> Vec<u8> {
        envelope(SAVE_FORMAT_VERSION, &postcard::to_allocvec(wire).unwrap())
    }

    fn decode(bytes: &[u8]) -> Result<SaveData, SaveError> {
        SaveData::decode(bytes, &catalog())
    }

    #[test]
    fn round_trip_keeps_tiles_history_camera_and_settings() {
        let c = catalog();
        let save = sample(&c);
        let bytes = save.encode();
        assert_eq!(&bytes[..8], b"HEXWORLD");
        assert_eq!(&bytes[8..10], &SAVE_FORMAT_VERSION.to_le_bytes());
        let back = SaveData::decode(&bytes, &c).unwrap();
        assert_eq!(back, save);
        assert_eq!(back.encode(), bytes, "encoding is deterministic");

        // The restored history behaves exactly like the original.
        let (mut a, mut b) = (save.world.clone(), back.world.clone());
        assert!(b.can_undo() && b.can_redo());
        while a.undo(&c) {
            assert!(b.undo(&c));
            assert_eq!(a, b);
        }
        assert!(!b.undo(&c));
        while a.redo(&c) {
            assert!(b.redo(&c));
            assert_eq!(a, b);
        }
        assert!(!b.redo(&c));
        assert_eq!(b.tile(WEST), None, "the bulldoze was redone last");
    }

    /// An empty tile map encodes, and the decoder refuses it (`WorldIssue::Empty`): `encode` is
    /// infallible, so any caller holding an empty `World` can produce a real `.hexworld` file no
    /// load ever opens. Play cannot reach the state today (the start tile is not undoable and
    /// `can_bulldoze` refuses the last tile), which is why the autosave also skips it
    /// (web/ui/src/persist.ts) instead of trusting that nobody ever holds one.
    #[test]
    fn an_empty_world_encodes_but_does_not_decode() {
        let save = SaveData {
            world: World::from_parts(42, BTreeMap::new(), VecDeque::new(), Vec::new()),
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        let bytes = save.encode();
        assert_eq!(
            &bytes[..8],
            b"HEXWORLD",
            "encode produces a real .hexworld file"
        );
        assert_eq!(
            decode(&bytes),
            Err(SaveError::InvalidWorld(WorldIssue::Empty))
        );
    }

    /// The windmill tile (P3 piece, in the inventory ahead of P3) saves and loads like any tile:
    /// its id, rotation and the history that placed it.
    #[test]
    fn a_placed_windmill_round_trips() {
        let c = catalog();
        let mut w = World::new(9);
        w.place(&c, EAST, "windmill", Orientation::new(3, 0))
            .unwrap();
        w.place(&c, WEST, "meadow", Orientation::new(0, 0)).unwrap();
        let save = SaveData {
            world: w,
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        let back = decode(&save.encode()).unwrap();
        assert_eq!(back, save);
        let mill = back.world.tile(EAST).unwrap();
        assert_eq!((mill.def.as_str(), mill.rotation), ("windmill", 3));
        let mut w = back.world.clone();
        assert!(
            w.undo(&c) && w.undo(&c),
            "both placements undo after the load"
        );
        assert_eq!(w.tile(EAST), None);
        assert!(w.redo(&c));
        assert_eq!(w.tile(EAST).unwrap().def, "windmill");
    }

    /// The farm tile (P3 pieces, in the inventory ahead of P3) saves and loads like any tile: its
    /// id, rotation and the history that placed it. Its animals are hero props, so nothing about
    /// them is saved.
    #[test]
    fn a_placed_farm_round_trips() {
        let c = catalog();
        let mut w = World::new(9);
        w.place(&c, EAST, "farm", Orientation::new(2, 0)).unwrap();
        w.place(&c, WEST, "meadow", Orientation::new(0, 0)).unwrap();
        let save = SaveData {
            world: w,
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        let back = decode(&save.encode()).unwrap();
        assert_eq!(back, save);
        let farm = back.world.tile(EAST).unwrap();
        assert_eq!((farm.def.as_str(), farm.rotation), ("farm", 2));
        let mut w = back.world.clone();
        assert!(
            w.undo(&c) && w.undo(&c),
            "both placements undo after the load"
        );
        assert_eq!(w.tile(EAST), None);
        assert!(w.redo(&c));
        assert_eq!(w.tile(EAST).unwrap().def, "farm");
    }

    /// The wheat field (in the inventory ahead of P3) saves and loads like any tile.
    #[test]
    fn a_placed_wheat_field_round_trips() {
        let c = catalog();
        let mut w = World::new(9);
        w.place(&c, EAST, "wheat_field", Orientation::new(0, 0))
            .unwrap();
        let save = SaveData {
            world: w,
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        let back = decode(&save.encode()).unwrap();
        assert_eq!(back, save);
        assert_eq!(back.world.tile(EAST).unwrap().def, "wheat_field");
    }

    /// The bakery (a Shop destination tile) saves and loads like any tile; its visitors are
    /// re-derived on load, never saved.
    #[test]
    fn a_placed_bakery_round_trips() {
        let c = catalog();
        let mut w = World::new(9);
        w.place(&c, EAST, "bakery", Orientation::new(1, 0)).unwrap();
        let save = SaveData {
            world: w,
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        let back = decode(&save.encode()).unwrap();
        assert_eq!(back, save);
        assert_eq!(back.world.tile(EAST).unwrap().def, "bakery");
    }

    #[test]
    fn a_fresh_world_round_trips() {
        let save = SaveData {
            world: World::new(7),
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        assert_eq!(decode(&save.encode()), Ok(save));
    }

    /// Random legal play, including more recorded actions than [`HISTORY_DEPTH`]: every world it
    /// reaches must pass validation and round-trip.
    #[test]
    fn every_world_reached_by_play_round_trips() {
        let c = catalog();
        let massif = c.get(MASSIF).unwrap();
        let mut checked_with_redo = 0;
        let mut checked_with_massif = 0;
        for seed in 0..20u64 {
            let mut rng = Rng(seed);
            let mut w = World::new(seed);
            for step in 1..=400 {
                match rng.below(10) {
                    0..=4 => {
                        let frontier = w.frontier();
                        let cell = frontier[rng.below(frontier.len())];
                        let options = w.inventory(&c, cell);
                        if !options.is_empty() {
                            let def = options[rng.below(options.len())];
                            let legal = w.legal_orientations(&c, cell, def);
                            let o = legal[rng.below(legal.len())];
                            w.place(&c, cell, &def.id, o).unwrap();
                        }
                    }
                    5 => {
                        let slots = w.mega_slots(&c, massif);
                        if !slots.is_empty() {
                            let (a, legal) = &slots[rng.below(slots.len())];
                            let o = legal[rng.below(legal.len())];
                            w.place(&c, *a, MASSIF, o).unwrap();
                        }
                    }
                    6 => {
                        let cells: Vec<Axial> = w.tiles().keys().copied().collect();
                        let _ = w.bulldoze(&c, cells[rng.below(cells.len())]);
                    }
                    7 | 8 => {
                        w.undo(&c);
                    }
                    _ => {
                        w.redo(&c);
                    }
                }
                if step % 50 == 0 {
                    checked_with_redo += usize::from(w.can_redo());
                    checked_with_massif += usize::from(!w.members().is_empty());
                    let save = SaveData {
                        world: w.clone(),
                        unlocks: BTreeSet::new(),
                        camera: camera(),
                        settings: settings(),
                    };
                    assert_eq!(decode(&save.encode()), Ok(save), "seed {seed} step {step}");
                }
            }
        }
        assert!(checked_with_redo > 0);
        assert!(checked_with_massif > 0);
    }

    #[test]
    fn slot_meta_counts_tiles() {
        let save = sample(&catalog());
        let meta = SaveSlotMeta::new("Valley", 1_760_000_000_000, &save);
        assert_eq!(meta.tile_count, 4);
        assert_eq!(meta.format_version, SAVE_FORMAT_VERSION);
        assert_eq!(meta.name, "Valley");
    }

    #[test]
    fn envelope_errors_are_typed() {
        let good = sample(&catalog()).encode();
        assert_eq!(decode(b"PK\x03\x04 zip"), Err(SaveError::BadMagic));
        assert_eq!(decode(b"hexworld"), Err(SaveError::BadMagic));
        assert_eq!(
            decode(b""),
            Err(SaveError::Truncated {
                expected: 18,
                actual: 0
            })
        );
        assert_eq!(
            decode(b"HEXW"),
            Err(SaveError::Truncated {
                expected: 18,
                actual: 4
            })
        );
        assert_eq!(
            decode(&vec![0; MAX_SAVE_BYTES + 1]),
            Err(SaveError::TooLarge(MAX_SAVE_BYTES + 1))
        );

        let short = &good[..good.len() - 1];
        assert_eq!(
            decode(short),
            Err(SaveError::Truncated {
                expected: good.len() as u64,
                actual: short.len() as u64
            })
        );
        let mut long = good.clone();
        long.push(0);
        assert_eq!(decode(&long), Err(SaveError::TrailingBytes(1)));

        let mut flipped = good.clone();
        flipped[PREFIX_LEN + 3] ^= 0x10;
        assert!(matches!(
            decode(&flipped),
            Err(SaveError::ChecksumMismatch { .. })
        ));
    }

    #[test]
    fn versions_outside_the_supported_range_are_rejected_before_the_checksum() {
        let good = sample(&catalog()).encode();
        for v in [0u16, SAVE_FORMAT_VERSION + 1, u16::MAX] {
            let mut bytes = good.clone();
            bytes[8..10].copy_from_slice(&v.to_le_bytes());
            assert_eq!(decode(&bytes), Err(SaveError::UnsupportedVersion(v)));
        }
        assert_eq!(
            migrate(SAVE_FORMAT_VERSION + 1, &[]).unwrap_err(),
            SaveError::UnsupportedVersion(SAVE_FORMAT_VERSION + 1)
        );
    }

    #[test]
    fn bad_payloads_fail_to_decode() {
        assert!(matches!(
            decode(&envelope(1, &[0xff; 40])),
            Err(SaveError::Decode(_))
        ));
        assert!(matches!(
            decode(&envelope(1, &[])),
            Err(SaveError::Decode(_))
        ));
        let mut payload = postcard::to_allocvec(&wire(&sample(&catalog()))).unwrap();
        payload.push(0);
        assert_eq!(
            decode(&envelope(SAVE_FORMAT_VERSION, &payload)),
            Err(SaveError::Decode("1 unread payload bytes".into()))
        );
    }

    #[test]
    fn non_finite_and_out_of_range_values_are_rejected() {
        let c = catalog();
        let mut w = wire(&sample(&c));
        w.camera.yaw = f32::NAN;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidValue("camera.yaw"))
        );
        let mut w = wire(&sample(&c));
        w.camera.focus[2] = f32::INFINITY;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidValue("camera.focus.z"))
        );
        let mut w = wire(&sample(&c));
        w.settings.volume_music = 1.5;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidValue("settings.volumes.music"))
        );
        let mut w = wire(&sample(&c));
        w.settings.volume_ui = f32::NAN;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidValue("settings.volumes.ui"))
        );
    }

    fn tile_at(w: &mut v4::Save, q: i32, r: i32) -> &mut v1::Tile {
        w.tiles.iter_mut().find(|t| (t.q, t.r) == (q, r)).unwrap()
    }

    #[test]
    fn worlds_that_break_the_rules_are_rejected() {
        let c = catalog();
        let invalid = |w: &v4::Save| match decode(&file(w)) {
            Err(SaveError::InvalidWorld(issue)) => issue,
            other => panic!("expected InvalidWorld, got {other:?}"),
        };

        let mut w = wire(&sample(&c));
        tile_at(&mut w, 0, 1).def = "castle".into();
        assert_eq!(
            invalid(&w),
            WorldIssue::UnknownTile {
                cell: Axial::new(0, 1),
                id: "castle".into()
            }
        );

        let mut w = wire(&sample(&c));
        tile_at(&mut w, 0, 1).rotation = 6;
        assert_eq!(
            invalid(&w),
            WorldIssue::BadRotation {
                cell: Axial::new(0, 1),
                rotation: 6
            }
        );

        // Rotation 0 points the road end at the start meadow (world edge 3 of EAST).
        let mut w = wire(&sample(&c));
        tile_at(&mut w, 1, 0).rotation = 0;
        assert_eq!(
            invalid(&w),
            WorldIssue::Incompatible {
                cell: Axial::ORIGIN,
                edge: 0
            }
        );

        let mut w = wire(&sample(&c));
        let t = tile_at(&mut w, 0, 1);
        (t.q, t.r) = (5, 5);
        assert_eq!(invalid(&w), WorldIssue::Disconnected);

        let mut w = wire(&sample(&c));
        let dup = v1::Tile {
            q: 0,
            r: 1,
            level: 0,
            def: "forest".into(),
            rotation: 0,
            seed: 1,
        };
        w.tiles.push(dup);
        assert_eq!(invalid(&w), WorldIssue::DuplicateCell(Axial::new(0, 1)));

        let mut w = wire(&sample(&c));
        w.tiles.clear();
        w.undo.clear();
        w.redo.clear();
        assert_eq!(invalid(&w), WorldIssue::Empty);
    }

    #[test]
    fn level_above_max_is_rejected() {
        let c = catalog();
        assert!(wire(&sample(&c)).tiles.iter().all(|t| t.level == 0));

        let mut w = wire(&sample(&c));
        tile_at(&mut w, 0, 1).level = 4;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidWorld(WorldIssue::LevelOutOfRange {
                cell: Axial::new(0, 1),
                level: 4
            }))
        );

        // A tile that is not raisable (a rail station) stands on level 0 only.
        let mut rail = sample(&c);
        rail.world = World::new(42);
        rail.world
            .place(&c, WEST, "rail_station", Orientation::new(1, 0))
            .unwrap();
        let mut w = wire(&rail);
        tile_at(&mut w, -1, 0).level = 1;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidWorld(WorldIssue::LevelOutOfRange {
                cell: WEST,
                level: 1
            }))
        );

        // History records carry the same field. undo[0] is the oldest action, applied last.
        let mut w = wire(&sample(&c));
        w.undo[0].tile.level = 4;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidHistory(HistoryIssue::InvalidState {
                stack: HistoryStack::Undo,
                index: 2,
                issue: WorldIssue::LevelOutOfRange {
                    cell: EAST,
                    level: 4
                }
            }))
        );
        let mut w = wire(&sample(&c));
        w.redo[0].tile.level = 4;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidHistory(HistoryIssue::InvalidState {
                stack: HistoryStack::Redo,
                index: 0,
                issue: WorldIssue::LevelOutOfRange {
                    cell: WEST,
                    level: 4
                }
            }))
        );
    }

    /// Meadows stepping up from level 0 to 3 in a line east of the start, a raised road, a replace
    /// that changes only a level, and undo: every level survives encode and decode, history too.
    #[test]
    fn levels_round_trip() {
        let c = catalog();
        let mut w = World::new(9);
        for (q, level) in [(1, 1), (2, 2), (3, 3)] {
            w.place(&c, Axial::new(q, 0), "meadow", Orientation::new(0, level))
                .unwrap();
        }
        // Road on world edges 0 and 3, its grass sides against the meadows at levels 0 and 1.
        w.place(
            &c,
            Axial::new(0, 1),
            "road_straight",
            Orientation::new(0, 2),
        )
        .unwrap();
        w.replace(&c, Axial::new(2, 0), "meadow", Orientation::new(0, 1))
            .unwrap();
        w.replace(&c, Axial::new(3, 0), "meadow", Orientation::new(0, 0))
            .unwrap();
        assert!(w.undo(&c));
        let levels: Vec<u8> = w.tiles().values().map(|t| t.level).collect();
        assert_eq!(levels.iter().copied().max(), Some(3));
        assert!(levels.contains(&2) && levels.contains(&1) && levels.contains(&0));
        let save = SaveData {
            world: w,
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        };
        assert!(
            wire(&save)
                .redo
                .iter()
                .any(|a| a.tile.level == 0 && a.replaced.as_ref().is_some_and(|r| r.level == 3))
        );
        let back = decode(&save.encode()).unwrap();
        assert_eq!(back, save);
        assert_eq!(back.world.tile(Axial::new(3, 0)).unwrap().level, 3);
    }

    #[test]
    fn extreme_coordinates_are_rejected_without_overflow() {
        let c = catalog();
        for q in [i32::MAX, i32::MIN, CELL_LIMIT + 1] {
            let mut w = wire(&sample(&c));
            tile_at(&mut w, 0, 1).q = q;
            assert_eq!(
                decode(&file(&w)),
                Err(SaveError::InvalidWorld(WorldIssue::OutOfRange(Axial::new(
                    q, 1
                ))))
            );
        }
        let mut w = wire(&sample(&c));
        w.redo.push(v3::HistoryAction {
            kind: v3::ActionKind::Place,
            tile: v1::Tile {
                q: 0,
                r: i32::MIN,
                level: 0,
                def: "meadow".into(),
                rotation: 0,
                seed: 0,
            },
            replaced: None,
        });
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidHistory(HistoryIssue::InvalidState {
                stack: HistoryStack::Redo,
                index: 0,
                issue: WorldIssue::OutOfRange(Axial::new(0, i32::MIN))
            }))
        );
    }

    #[test]
    fn histories_that_cannot_replay_are_rejected() {
        let c = catalog();
        let invalid = |w: &v4::Save| match decode(&file(w)) {
            Err(SaveError::InvalidHistory(issue)) => issue,
            other => panic!("expected InvalidHistory, got {other:?}"),
        };

        // The newest undo action placed (0,1); claim it placed a forest instead of a meadow.
        let mut w = wire(&sample(&c));
        w.undo.last_mut().unwrap().tile.def = "forest".into();
        assert_eq!(
            invalid(&w),
            HistoryIssue::Mismatch {
                stack: HistoryStack::Undo,
                index: 0,
                cell: Axial::new(0, 1)
            }
        );

        // Redo would bulldoze WEST, but the saved tile there differs.
        let mut w = wire(&sample(&c));
        w.redo[0].tile.rotation = 5;
        assert_eq!(
            invalid(&w),
            HistoryIssue::Mismatch {
                stack: HistoryStack::Redo,
                index: 0,
                cell: WEST
            }
        );

        // Undoing a bulldoze that never happened would overwrite the occupied origin.
        let mut w = wire(&sample(&c));
        w.undo.push(v3::HistoryAction {
            kind: v3::ActionKind::Bulldoze,
            tile: v1::Tile {
                q: 0,
                r: 0,
                level: 0,
                def: "meadow".into(),
                rotation: 0,
                seed: 0,
            },
            replaced: None,
        });
        assert_eq!(
            invalid(&w),
            HistoryIssue::Mismatch {
                stack: HistoryStack::Undo,
                index: 0,
                cell: Axial::ORIGIN
            }
        );

        // Undoing every placement of a one-tile world removes the last tile.
        let mut w = wire(&SaveData {
            world: World::new(1),
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        });
        w.undo.push(v3::HistoryAction {
            kind: v3::ActionKind::Place,
            tile: v1::Tile::new(Axial::ORIGIN, World::new(1).tile(Axial::ORIGIN).unwrap()),
            replaced: None,
        });
        assert_eq!(
            invalid(&w),
            HistoryIssue::InvalidState {
                stack: HistoryStack::Undo,
                index: 0,
                issue: WorldIssue::Empty
            }
        );

        // A redo that drops an unknown tile into the world.
        let mut w = wire(&sample(&c));
        w.redo.clear();
        w.redo.push(v3::HistoryAction {
            kind: v3::ActionKind::Place,
            tile: v1::Tile {
                q: 2,
                r: 0,
                level: 0,
                def: "castle".into(),
                rotation: 0,
                seed: 0,
            },
            replaced: None,
        });
        assert!(matches!(
            invalid(&w),
            HistoryIssue::InvalidState {
                stack: HistoryStack::Redo,
                index: 0,
                issue: WorldIssue::UnknownTile { .. }
            }
        ));

        let mut w = wire(&sample(&c));
        let filler = || v3::HistoryAction {
            kind: v3::ActionKind::Place,
            tile: v1::Tile {
                q: 9,
                r: 9,
                level: 0,
                def: "meadow".into(),
                rotation: 0,
                seed: 0,
            },
            replaced: None,
        };
        w.undo.splice(0..0, (0..HISTORY_DEPTH).map(|_| filler()));
        let depth = w.undo.len() + w.redo.len();
        assert!(depth > HISTORY_DEPTH);
        assert_eq!(invalid(&w), HistoryIssue::TooDeep(depth));
    }

    /// River straights in a row at levels 0, 1 and 0: two waterfalls facing each other, a
    /// network no placement builds. `from_parts` skips the rules, as a tampered file would.
    fn uphill_world() -> World {
        let a = Axial::new(4, 4);
        let tile = |cell: Axial, level: u8| {
            (
                cell,
                PlacedTile {
                    def: "river_straight".into(),
                    rotation: 0,
                    level,
                    seed: crate::cell_seed(1, cell),
                },
            )
        };
        World::from_parts(
            1,
            BTreeMap::from([
                tile(a, 0),
                tile(a.neighbor(0), 1),
                tile(a.neighbor(0).neighbor(0), 0),
            ]),
            VecDeque::new(),
            Vec::new(),
        )
    }

    #[test]
    fn a_tampered_uphill_river_is_refused() {
        let bytes = save_of(uphill_world()).encode();
        let lip = Axial::new(4, 4).neighbor(0);
        assert_eq!(
            decode(&bytes),
            Err(SaveError::InvalidWorld(WorldIssue::RiverUphill {
                cell: lip,
                edge: 0
            }))
        );
    }

    /// A played river chain (level 1, 0, 0) whose last tile was bulldozed, with the bulldoze
    /// record edited to name the tile one level up: undoing it re-inserts a fall that runs
    /// against the first one, so both validators refuse that step.
    #[test]
    fn replay_rechecks_rivers_on_every_insert() {
        let c = catalog();
        let mut w = World::new(7);
        let a = Axial::ORIGIN.neighbor(1);
        let (b, end) = (a.neighbor(0), a.neighbor(0).neighbor(0));
        w.place(&c, a, "river_straight", Orientation::new(0, 1))
            .unwrap();
        w.place(&c, b, "river_straight", Orientation::new(0, 0))
            .unwrap();
        w.place(&c, end, "river_straight", Orientation::new(0, 0))
            .unwrap();
        assert_eq!(w.rivers(&c).falls.len(), 1);
        w.bulldoze(&c, end).unwrap();
        let (undo, redo) = w.history_stacks();
        let mut undo = undo.clone();
        match undo.back_mut() {
            Some(Action::Bulldoze { tile, .. }) => tile.level = 1,
            other => panic!("the last action is the bulldoze, got {other:?}"),
        }
        let tampered = World::from_parts(w.seed(), w.tiles().clone(), undo, redo.to_vec());
        let want = Err(HistoryIssue::InvalidState {
            stack: HistoryStack::Undo,
            index: 0,
            issue: WorldIssue::RiverUphill { cell: a, edge: 0 },
        });
        assert_eq!(validate_history_full(&tampered, &c), want);
        assert_eq!(validate_history(&tampered, &c), want);
        assert!(matches!(
            decode(&save_of(tampered).encode()),
            Err(SaveError::InvalidHistory(HistoryIssue::InvalidState {
                issue: WorldIssue::RiverUphill { .. },
                ..
            }))
        ));
    }

    /// A tiny seeded RNG (xorshift64*) for the replay oracle, so its worlds and tampering are
    /// reproducible.
    struct OracleRng(u64);

    impl OracleRng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// The incremental history replay and the full per-step sweep must agree: worlds played at
    /// random (placements, replaces, bulldozes, undos, redos), each saved, one history action
    /// mutated, and both validators run over the same world. A mutation may leave the history
    /// valid; the two must then both accept it. The river worlds form waterfalls, and their
    /// tampering also moves an inserted tile to another level, which can run a river uphill.
    #[test]
    fn incremental_history_replay_matches_the_full_sweep() {
        let c = catalog();
        let land: &[&str] = &[
            "meadow",
            "forest",
            "oak",
            "road_straight",
            "beach",
            "massif_granite",
        ];
        // River worlds place from the legal orientations, so they raise tiles and form falls.
        let water: &[&str] = &[
            "meadow",
            "river_straight",
            "river_bend",
            "river_bend_60",
            "river_fork",
            "river_spring",
            "river_mouth",
        ];
        let mut rng = OracleRng(0x5EED);
        let (mut rejects, mut falls, mut uphill) = (0, 0, 0);
        for (ids, rivers, rounds) in [(land, false, 300), (water, true, 1000)] {
            for _ in 0..rounds {
                let mut w = World::new(rng.next());
                for _ in 0..30 {
                    let here = w
                        .tiles()
                        .keys()
                        .nth(rng.below(w.tiles().len()))
                        .copied()
                        .expect("a played world always holds the start tile");
                    match rng.below(6) {
                        0 | 1 => {
                            let cell = here.neighbor(rng.below(6) as u8);
                            let id = ids[rng.below(ids.len())];
                            let legal = if rivers {
                                w.legal_orientations(&c, cell, c.get(id).unwrap())
                            } else {
                                Vec::new()
                            };
                            let o = if legal.is_empty() {
                                Orientation::new(rng.below(6) as u8, rng.below(4) as u8)
                            } else {
                                legal[rng.below(legal.len())]
                            };
                            let _ = w.place(&c, cell, id, o);
                        }
                        2 => {
                            let id = ids[rng.below(ids.len())];
                            let os = w.replace_orientations(&c, here, c.get(id).unwrap());
                            if !os.is_empty() {
                                let _ = w.replace(&c, here, id, os[rng.below(os.len())]);
                            }
                        }
                        3 => {
                            if w.can_bulldoze(&c, here).is_ok() {
                                let _ = w.bulldoze(&c, here);
                            }
                        }
                        4 => {
                            w.undo(&c);
                        }
                        _ => {
                            w.redo(&c);
                        }
                    }
                }
                if rivers && !w.rivers(&c).falls.is_empty() {
                    falls += 1;
                }
                let save = save_of(w);
                // The clean save replays: both validators accept a world play reached.
                let full = validate_history_full(&save.world, &c);
                assert_eq!(full, Ok(()), "a played world must pass the full sweep");
                assert_eq!(
                    validate_history(&save.world, &c),
                    full,
                    "the replay must accept every world the sweep accepts"
                );

                // Tamper one action and compare again, whatever the verdict.
                let (undo, redo) = save.world.history_stacks();
                let mut undo: VecDeque<Action> = undo.clone();
                let mut redo: Vec<Action> = redo.to_vec();
                let on_undo = !undo.is_empty() && (redo.is_empty() || rng.below(2) == 0);
                let mut i = rng.below(if on_undo { undo.len() } else { redo.len() });
                let tamper = if rivers {
                    rng.below(8).min(4)
                } else {
                    rng.below(4)
                };
                if tamper == 4 {
                    // A level change only reaches the river check on a record the walk
                    // inserts (an undone bulldoze, a redone place); on any other it mismatches.
                    let inserts: Vec<usize> = if on_undo {
                        (0..undo.len())
                            .filter(|&j| matches!(undo[j], Action::Bulldoze { .. }))
                            .collect()
                    } else {
                        (0..redo.len())
                            .filter(|&j| matches!(redo[j], Action::Place { .. }))
                            .collect()
                    };
                    if !inserts.is_empty() {
                        i = inserts[rng.below(inserts.len())];
                    }
                }
                let base = if on_undo {
                    undo[i].clone()
                } else {
                    redo[i].clone()
                };
                let mutated = match (&base, tamper) {
                    (_, 0) => match &base {
                        Action::Place { cell, tile } => Action::Bulldoze {
                            cell: *cell,
                            tile: tile.clone(),
                        },
                        Action::Bulldoze { cell, tile } => Action::Place {
                            cell: *cell,
                            tile: tile.clone(),
                        },
                        Action::Replace { cell, to, .. } => Action::Place {
                            cell: *cell,
                            tile: to.clone(),
                        },
                    },
                    (Action::Replace { .. }, 1) => match &base {
                        Action::Replace { cell, from, to } => Action::Replace {
                            cell: *cell,
                            from: to.clone(),
                            to: from.clone(),
                        },
                        other => other.clone(),
                    },
                    (_, 1) | (_, 2) => {
                        let mut a = base.clone();
                        match &mut a {
                            Action::Place { tile, .. } | Action::Bulldoze { tile, .. } => {
                                tile.def = ids[rng.below(ids.len())].to_owned();
                            }
                            Action::Replace { from, to, .. } => {
                                if rng.below(2) == 0 {
                                    from.def = ids[rng.below(ids.len())].to_owned();
                                } else {
                                    to.def = ids[rng.below(ids.len())].to_owned();
                                }
                            }
                        }
                        a
                    }
                    (_, 4) => {
                        let mut a = base.clone();
                        let level = rng.below(4) as u8;
                        match &mut a {
                            Action::Place { tile, .. } | Action::Bulldoze { tile, .. } => {
                                tile.level = level;
                            }
                            Action::Replace { from, to, .. } => {
                                if rng.below(2) == 0 {
                                    from.level = level;
                                } else {
                                    to.level = level;
                                }
                            }
                        }
                        a
                    }
                    _ => {
                        let mut a = base.clone();
                        match &mut a {
                            Action::Place { cell, .. } | Action::Bulldoze { cell, .. } => {
                                *cell = cell.neighbor(rng.below(6) as u8);
                            }
                            Action::Replace { cell, .. } => {
                                *cell = cell.neighbor(rng.below(6) as u8);
                            }
                        }
                        a
                    }
                };
                if on_undo {
                    undo[i] = mutated;
                } else {
                    redo[i] = mutated;
                }
                let seed = save.world.seed();
                let tampered = SaveData {
                    world: World::from_parts(seed, save.world.tiles().clone(), undo, redo),
                    unlocks: save.unlocks.clone(),
                    camera: save.camera,
                    settings: save.settings,
                };
                let full = validate_history_full(&tampered.world, &c);
                let incremental = validate_history(&tampered.world, &c);
                if full.is_err() {
                    rejects += 1;
                }
                if let Err(HistoryIssue::InvalidState {
                    issue: WorldIssue::RiverUphill { .. },
                    ..
                }) = full
                {
                    uphill += 1;
                    assert_eq!(
                        incremental, full,
                        "the replay must name the same uphill seam"
                    );
                }
                if incremental != full {
                    // When one tampered state breaks several rules, or one seam breaks, the two
                    // sweeps can name a different first failure (the replay checks the touched
                    // cells over all six edges, the sweep each touching pair once from the first
                    // cell in map order). Accept versus reject must still agree.
                    assert_eq!(
                        incremental.is_err(),
                        full.is_err(),
                        "the replay and the sweep disagree on accept/reject: {full:?} vs {incremental:?}"
                    );
                }
            }
        }
        assert!(
            rejects > 100,
            "the tampering must reject most mutated histories, got {rejects}"
        );
        assert!(
            falls > 200 && uphill >= 10,
            "the river worlds must form falls and the level tampering must run some uphill, got \
             {falls} worlds with falls and {uphill} uphill rejects"
        );
    }

    /// The targeted version of the overlap tamper the random mutation rarely produces: a redo
    /// `Place` moved onto a mega tile's ring cell. The anchor sits inside another footprint, so
    /// both validators must report `FootprintOverlap` at the same action.
    #[test]
    fn a_place_moved_into_a_megas_ring_is_an_overlap_on_both_validators() {
        let c = catalog();
        let centre = Axial::new(2, 0);
        let mut w = World::new(9);
        w.place(&c, centre, "massif_granite", Orientation::new(0, 0))
            .expect("the massif fits east of the start meadow");
        let beside = centre.neighbor(0).neighbor(0);
        w.place(&c, beside, "meadow", Orientation::new(0, 0))
            .expect("the meadow fits two steps east");
        assert!(w.undo(&c) && w.undo(&c));
        let (undo, redo) = w.history_stacks();
        let mut redo: Vec<Action> = redo.to_vec();
        assert_eq!(redo.len(), 2, "the massif place and the meadow place");
        let first = redo.first_mut().expect("non-empty");
        let tile = match first {
            Action::Place { tile, .. } => tile.clone(),
            other => panic!("the oldest redo is the meadow place, got {other:?}"),
        };
        *first = Action::Place {
            cell: centre.neighbor(0),
            tile,
        };
        let tampered = World::from_parts(w.seed(), w.tiles().clone(), undo.clone(), redo);
        let full = validate_history_full(&tampered, &c);
        assert_eq!(
            full,
            Err(HistoryIssue::InvalidState {
                stack: HistoryStack::Redo,
                index: 1,
                issue: WorldIssue::FootprintOverlap {
                    cell: centre.neighbor(0)
                },
            }),
            "the sweep must name the ring cell, got {full:?}"
        );
        assert_eq!(
            validate_history(&tampered, &c),
            full,
            "the replay must agree with the sweep"
        );
    }

    /// Regression guard for the replay's complexity, not a performance measurement: a 5,000-tile
    /// world with a full history window must still decode in bounded time now that the replay
    /// checks each action locally, where the per-step full sweep cost depth times world size.
    /// Run with `cargo test -p hex-core --release -- --ignored history_cost`.
    #[test]
    #[ignore = "release-profile complexity guard; run explicitly"]
    fn history_cost() {
        let c = catalog();
        let mut w = World::new(11);
        for i in 1..=5_000 {
            w.place(&c, Axial::new(i, 0), "meadow", Orientation::new(0, 0))
                .expect("a straight row of meadows always fits");
        }
        assert_eq!(w.tiles().len(), 5_001);
        let bytes = save_of(w).encode();
        let started = std::time::Instant::now();
        SaveData::decode(&bytes, &c).unwrap();
        let elapsed = started.elapsed();
        assert!(
            elapsed < std::time::Duration::from_millis(50),
            "decode took {elapsed:?}"
        );
    }

    /// The sample with the road at EAST replaced by a forest, then the meadow at (0, 1) replaced by
    /// a forest and that replace undone: a `Replace` on top of each stack.
    fn replaced_sample(c: &TileCatalog) -> SaveData {
        let mut save = sample(c);
        let w = &mut save.world;
        w.redo(c);
        w.replace(c, EAST, "forest", Orientation::new(0, 0))
            .unwrap();
        w.replace(c, Axial::new(0, 1), "forest", Orientation::new(4, 0))
            .unwrap();
        w.undo(c);
        save
    }

    #[test]
    fn replace_records_round_trip_and_replay() {
        let c = catalog();
        let save = replaced_sample(&c);
        let (undo, redo) = save.world.history_stacks();
        assert!(matches!(undo.back(), Some(Action::Replace { .. })));
        assert!(matches!(redo.last(), Some(Action::Replace { .. })));
        let back = decode(&save.encode()).unwrap();
        assert_eq!(back, save);
        let mut w = back.world;
        assert!(w.undo(&c));
        let road = w.tile(EAST).unwrap();
        assert_eq!(
            (road.def.as_str(), road.rotation),
            ("road_straight", 1),
            "undo brings the road back at its rotation"
        );
        assert!(w.redo(&c) && w.redo(&c));
        assert_eq!(w.tile(Axial::new(0, 1)).unwrap().def, "forest");
    }

    #[test]
    fn tampered_replace_records_are_rejected() {
        let c = catalog();
        let invalid = |w: &v4::Save| match decode(&file(w)) {
            Err(SaveError::InvalidHistory(issue)) => issue,
            other => panic!("expected InvalidHistory, got {other:?}"),
        };
        // The newest undo record replaced EAST's road: claim it swapped out a forest. Undoing it
        // puts that forest back, so the oldest record, the road's placement, no longer matches.
        let mut w = wire(&replaced_sample(&c));
        w.undo.last_mut().unwrap().replaced.as_mut().unwrap().def = "forest".into();
        assert_eq!(
            invalid(&w),
            HistoryIssue::Mismatch {
                stack: HistoryStack::Undo,
                index: 4,
                cell: EAST
            }
        );
        // Claim it put down a meadow, which is not the tile at EAST now.
        let mut w = wire(&replaced_sample(&c));
        w.undo.last_mut().unwrap().tile.def = "meadow".into();
        assert_eq!(
            invalid(&w),
            HistoryIssue::Mismatch {
                stack: HistoryStack::Undo,
                index: 0,
                cell: EAST
            }
        );
        // A replace whose two tiles sit on different cells.
        let mut w = wire(&replaced_sample(&c));
        w.undo.last_mut().unwrap().replaced.as_mut().unwrap().q = 7;
        assert_eq!(
            invalid(&w),
            HistoryIssue::Mismatch {
                stack: HistoryStack::Undo,
                index: 0,
                cell: EAST
            }
        );
        // A place carrying a replaced tile, and a replace without one.
        let mut w = wire(&replaced_sample(&c));
        let place = w.undo.first_mut().unwrap();
        place.replaced = Some(v1::Tile::new(
            Axial::new(9, 9),
            &World::new(1).tiles()[&Axial::ORIGIN],
        ));
        assert!(matches!(invalid(&w), HistoryIssue::Mismatch { .. }));
        let mut w = wire(&replaced_sample(&c));
        w.redo.last_mut().unwrap().replaced = None;
        assert!(matches!(invalid(&w), HistoryIssue::Mismatch { .. }));
        // Redoing a replace into a tile that does not fit the neighbours.
        let mut w = wire(&replaced_sample(&c));
        w.redo.last_mut().unwrap().tile.def = "ocean".into();
        assert!(matches!(
            invalid(&w),
            HistoryIssue::InvalidState {
                stack: HistoryStack::Redo,
                index: 0,
                issue: WorldIssue::Incompatible { .. }
            }
        ));
    }

    /// The v2 wire settings of `s`, which has no clock.
    fn v2_settings(s: &v4::Settings) -> v2::Settings {
        v2::Settings {
            quality: match s.quality {
                v1::Quality::Auto => v1::Quality::Auto,
                v1::Quality::Low => v1::Quality::Low,
                v1::Quality::Medium => v1::Quality::Medium,
                v1::Quality::High => v1::Quality::High,
                v1::Quality::Ultra => v1::Quality::Ultra,
            },
            tilt_shift: s.tilt_shift,
            tilt_shift_chosen: s.tilt_shift_chosen,
            tilt_shift_strength: s.tilt_shift_strength,
            volume_master: s.volume_master,
            volume_music: s.volume_music,
            volume_sfx: s.volume_sfx,
            volume_ambience: s.volume_ambience,
            volume_ui: s.volume_ui,
        }
    }

    /// `save` with the clock a file older than v4 opens at.
    fn at_noon(mut save: SaveData) -> SaveData {
        save.settings.time_of_day_hour = NOON_HOUR;
        save.settings.time_of_day_auto = false;
        save.settings.time_of_day_speed = DaySpeed::Off;
        save
    }

    #[test]
    fn a_v2_payload_upgrades_with_its_history() {
        let c = catalog();
        let save = sample(&c);
        let (undo, redo) = save.world.history_stacks();
        let old = |a: &Action| match a {
            Action::Place { cell, tile } => v1::HistoryAction {
                kind: v1::ActionKind::Place,
                tile: v1::Tile::new(*cell, tile),
            },
            Action::Bulldoze { cell, tile } => v1::HistoryAction {
                kind: v1::ActionKind::Bulldoze,
                tile: v1::Tile::new(*cell, tile),
            },
            Action::Replace { .. } => unreachable!("the sample has no replace"),
        };
        let w4 = wire(&save);
        let w2 = v2::Save {
            world_seed: w4.world_seed,
            tiles: w4.tiles,
            undo: undo.iter().map(old).collect(),
            redo: redo.iter().map(old).collect(),
            unlocks: w4.unlocks,
            camera: w4.camera,
            settings: v2_settings(&w4.settings),
        };
        let bytes = envelope(2, &postcard::to_allocvec(&w2).unwrap());
        assert_eq!(decode(&bytes), Ok(at_noon(save)));
    }

    #[test]
    fn a_v3_payload_opens_at_noon_with_auto_off() {
        let c = catalog();
        let save = sample(&c);
        let w4 = wire(&save);
        let w3 = v3::Save {
            world_seed: w4.world_seed,
            tiles: w4.tiles,
            undo: w4.undo,
            redo: w4.redo,
            unlocks: w4.unlocks,
            camera: w4.camera,
            settings: v2_settings(&w4.settings),
        };
        let bytes = envelope(3, &postcard::to_allocvec(&w3).unwrap());
        let loaded = decode(&bytes).unwrap();
        assert_eq!(loaded.settings.time_of_day_hour, NOON_HOUR);
        assert!(!loaded.settings.time_of_day_auto);
        assert_eq!(loaded.settings.time_of_day_speed, DaySpeed::Off);
        assert_eq!(loaded, at_noon(save));
    }

    #[test]
    fn a_v4_payload_round_trips_the_clock() {
        let c = catalog();
        let save = sample(&c);
        let back = SaveData::decode(&save.encode(), &c).unwrap();
        assert_eq!(back.settings.time_of_day_hour, 21.5);
        assert!(back.settings.time_of_day_auto);
        assert_eq!(back.settings.time_of_day_speed, DaySpeed::Min5);
    }

    #[test]
    fn a_v4_clock_outside_0_to_24_or_not_finite_is_refused() {
        let c = catalog();
        for bad in [-0.5, 24.0, 99.0, f32::NAN, f32::INFINITY] {
            let mut w = wire(&sample(&c));
            w.settings.time_of_day_hour = bad;
            assert_eq!(
                decode(&file(&w)),
                Err(SaveError::InvalidValue("settings.time_of_day_hour")),
                "{bad}"
            );
        }
    }

    const MASSIF: &str = "massif_granite";
    /// A legal massif centre two steps east of the start meadow; ring cell 3 is `EAST`.
    const CENTRE: Axial = Axial { q: 2, r: 0 };
    /// East of the massif, touching only its ring cell 0.
    const PAST_MASSIF: Axial = Axial { q: 4, r: 0 };
    /// South-east of the massif, touching only its ring cell 1.
    const BELOW_MASSIF: Axial = Axial { q: 2, r: 2 };

    fn save_of(world: World) -> SaveData {
        SaveData {
            world,
            unlocks: BTreeSet::new(),
            camera: camera(),
            settings: settings(),
        }
    }

    fn placed(c: &TileCatalog, id: &str, rotation: u8, cell: Axial) -> PlacedTile {
        assert!(c.get(id).is_some(), "{id}");
        PlacedTile {
            def: id.into(),
            rotation,
            level: 0,
            seed: crate::world::cell_seed(1, cell),
        }
    }

    fn wire_tile(c: &TileCatalog, id: &str, rotation: u8, cell: Axial) -> v1::Tile {
        v1::Tile::new(cell, &placed(c, id, rotation, cell))
    }

    fn record(
        kind: v3::ActionKind,
        tile: v1::Tile,
        replaced: Option<v1::Tile>,
    ) -> v3::HistoryAction {
        v3::HistoryAction {
            kind,
            tile,
            replaced,
        }
    }

    /// A massif with single tiles around it, a massif-to-massif replace that turns it, and a
    /// bulldoze undone, so both stacks are non-empty.
    fn massif_save(c: &TileCatalog) -> SaveData {
        let mut w = World::new(5);
        w.place(c, WEST, "meadow", Orientation::new(0, 0)).unwrap();
        w.place(c, CENTRE, MASSIF, Orientation::new(2, 0)).unwrap();
        w.place(c, PAST_MASSIF, "meadow", Orientation::new(0, 0))
            .unwrap();
        let forest = c.get("forest").unwrap();
        let o = w.legal_orientations(c, BELOW_MASSIF, forest)[0];
        w.place(c, BELOW_MASSIF, "forest", o).unwrap();
        w.replace(c, CENTRE.neighbor(4), MASSIF, Orientation::new(3, 0))
            .unwrap();
        w.bulldoze(c, PAST_MASSIF).unwrap();
        assert!(w.undo(c));
        save_of(w)
    }

    /// `members` is exactly what the tiles derive.
    fn assert_members_derived(w: &World, c: &TileCatalog) {
        let mut r = w.clone();
        r.rebuild_members(c);
        assert_eq!(r.members(), w.members());
    }

    #[test]
    fn massif_world_round_trips() {
        let c = catalog();
        let save = massif_save(&c);
        assert_eq!(save.world.members().len(), 6);
        let (undo, redo) = save.world.history_stacks();
        assert!(!undo.is_empty() && !redo.is_empty());
        let w3 = wire(&save);
        assert_eq!(
            w3.tiles.len(),
            save.world.tiles().len(),
            "one entry per anchor"
        );
        assert!(
            w3.tiles
                .iter()
                .all(|t| !save.world.members().contains_key(&Axial::new(t.q, t.r)))
        );
        let bytes = save.encode();
        let back = decode(&bytes).unwrap();
        assert_eq!(back.world.members(), save.world.members());
        assert_eq!(back, save);
        assert_eq!(back.encode(), bytes);

        let (mut a, mut b) = (save.world.clone(), back.world);
        while a.undo(&c) {
            assert!(b.undo(&c));
            assert_members_derived(&b, &c);
            assert_eq!(a, b);
        }
        assert_eq!(b.tiles().len(), 1);
        while a.redo(&c) {
            assert!(b.redo(&c));
            assert_members_derived(&b, &c);
            assert_eq!(a, b);
        }
        assert_eq!(b.tile(PAST_MASSIF), None, "the bulldoze was redone last");
    }

    #[test]
    fn overlapping_footprints_are_rejected() {
        let c = catalog();
        let invalid = |w: &v4::Save| match decode(&file(w)) {
            Err(SaveError::InvalidWorld(issue)) => issue,
            other => panic!("expected InvalidWorld, got {other:?}"),
        };
        // A second massif one cell east: its anchor is the first one's ring cell 0.
        let second = CENTRE.neighbor(0);
        let mut w = wire(&massif_save(&c));
        w.tiles.push(wire_tile(&c, MASSIF, 0, second));
        assert_eq!(invalid(&w), WorldIssue::FootprintOverlap { cell: second });
        // A single tile on a ring cell.
        let mut w = wire(&massif_save(&c));
        w.tiles.push(wire_tile(&c, "meadow", 0, EAST));
        assert_eq!(invalid(&w), WorldIssue::FootprintOverlap { cell: EAST });
        // Two massifs whose rings share a cell, their anchors two steps apart.
        let mut w = wire(&massif_save(&c));
        w.tiles
            .retain(|t| (t.q, t.r) != (PAST_MASSIF.q, PAST_MASSIF.r));
        w.tiles.push(wire_tile(&c, MASSIF, 0, PAST_MASSIF));
        assert_eq!(
            invalid(&w),
            WorldIssue::FootprintOverlap {
                cell: CENTRE.neighbor(0)
            }
        );
    }

    #[test]
    fn member_out_of_range_is_rejected() {
        let c = catalog();
        let anchor = Axial::new(CELL_LIMIT, 0);
        let mut w = wire(&save_of(World::new(1)));
        w.tiles.push(wire_tile(&c, MASSIF, 0, anchor));
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidWorld(WorldIssue::OutOfRange(
                anchor.neighbor(0)
            )))
        );
    }

    #[test]
    fn a_bad_neighbour_of_a_member_is_rejected() {
        let c = catalog();
        // Rotation 0 puts a road end on world edge 3 of `PAST_MASSIF`, against ring cell 0.
        let mut w = wire(&massif_save(&c));
        let t = tile_at(&mut w, PAST_MASSIF.q, PAST_MASSIF.r);
        t.def = "road_straight".into();
        t.rotation = 0;
        assert_eq!(
            decode(&file(&w)),
            Err(SaveError::InvalidWorld(WorldIssue::Incompatible {
                cell: CENTRE.neighbor(0),
                edge: 0
            }))
        );
    }

    #[test]
    fn massif_history_replays() {
        let c = catalog();
        let invalid = |w: &v4::Save| match decode(&file(w)) {
            Err(SaveError::InvalidHistory(issue)) => issue,
            other => panic!("expected InvalidHistory, got {other:?}"),
        };
        // A meadow stands on what would be the massif's ring cell 3.
        let mut beside = World::new(1);
        beside
            .place(&c, EAST, "meadow", Orientation::new(0, 0))
            .unwrap();
        let base = || {
            let mut w = wire(&save_of(beside.clone()));
            w.undo.clear();
            w.redo.clear();
            w
        };
        let overlap = |stack| HistoryIssue::InvalidState {
            stack,
            index: 0,
            issue: WorldIssue::FootprintOverlap { cell: EAST },
        };
        // Redoing a massif placement over it.
        let mut w = base();
        let massif = wire_tile(&c, MASSIF, 0, CENTRE);
        w.redo.push(record(v3::ActionKind::Place, massif, None));
        assert_eq!(invalid(&w), overlap(HistoryStack::Redo));
        // Undoing a massif bulldoze over it.
        let mut w = base();
        let massif = wire_tile(&c, MASSIF, 0, CENTRE);
        w.undo.push(record(v3::ActionKind::Bulldoze, massif, None));
        assert_eq!(invalid(&w), overlap(HistoryStack::Undo));

        // With the massif placed, a ring cell holds no tile of its own to undo...
        let mut w = wire(&massif_save(&c));
        let meadow = wire_tile(&c, "meadow", 0, EAST);
        w.undo.push(record(v3::ActionKind::Place, meadow, None));
        assert_eq!(
            invalid(&w),
            HistoryIssue::Mismatch {
                stack: HistoryStack::Undo,
                index: 0,
                cell: EAST
            }
        );
        // ...and a tile redone onto one overlaps the footprint.
        let mut w = wire(&massif_save(&c));
        w.redo.clear();
        let meadow = wire_tile(&c, "meadow", 0, EAST);
        w.redo.push(record(v3::ActionKind::Place, meadow, None));
        assert_eq!(invalid(&w), overlap(HistoryStack::Redo));
    }

    /// Undo and redo of a `Replace` swap only the anchor's tile, so a replace between a single and
    /// a mega tile would leave the footprint members stale.
    #[test]
    fn cross_kind_replace_in_history_is_rejected() {
        let c = catalog();
        let mismatch = |stack| {
            Err(SaveError::InvalidHistory(HistoryIssue::Mismatch {
                stack,
                index: 0,
                cell: Axial::ORIGIN,
            }))
        };
        let meadow = || wire_tile(&c, "meadow", 0, Axial::ORIGIN);
        let massif = || wire_tile(&c, MASSIF, 0, Axial::ORIGIN);
        // Redo turns the start meadow into a massif.
        let mut w = wire(&save_of(World::new(1)));
        w.tiles = vec![meadow()];
        w.redo
            .push(record(v3::ActionKind::Replace, massif(), Some(meadow())));
        assert_eq!(decode(&file(&w)), mismatch(HistoryStack::Redo));
        // Undo turns a lone massif back into a meadow.
        let mut w = wire(&save_of(World::new(1)));
        w.tiles = vec![massif()];
        w.undo
            .push(record(v3::ActionKind::Replace, massif(), Some(meadow())));
        assert_eq!(decode(&file(&w)), mismatch(HistoryStack::Undo));
        // Redo turns a lone massif into a meadow.
        let mut w = wire(&save_of(World::new(1)));
        w.tiles = vec![massif()];
        w.redo
            .push(record(v3::ActionKind::Replace, meadow(), Some(massif())));
        assert_eq!(decode(&file(&w)), mismatch(HistoryStack::Redo));
    }

    /// SplitMix64, so the fuzz corpus is reproducible without a `rand` dependency.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }

        fn bytes(&mut self, len: usize) -> Vec<u8> {
            (0..len).map(|_| self.next() as u8).collect()
        }
    }

    /// Outcome counts: accepted, payload decode errors, and rule (value/world/history) errors.
    #[derive(Default)]
    struct Tally {
        ok: usize,
        decode: usize,
        rules: usize,
    }

    impl Tally {
        /// Any input the decoder accepts must be a valid save that round-trips.
        fn record(&mut self, bytes: &[u8], c: &TileCatalog) {
            match SaveData::decode(bytes, c) {
                Ok(save) => {
                    assert_eq!(SaveData::decode(&save.encode(), c), Ok(save));
                    self.ok += 1;
                }
                Err(SaveError::Decode(_)) => self.decode += 1,
                Err(
                    SaveError::InvalidValue(_)
                    | SaveError::InvalidWorld(_)
                    | SaveError::InvalidHistory(_),
                ) => self.rules += 1,
                Err(e) => panic!("a valid envelope failed at the envelope: {e}"),
            }
        }
    }

    #[test]
    fn fuzz_random_bytes_never_panic() {
        let c = catalog();
        let mut rng = Rng(0x5EED_0001);
        for i in 0..3000 {
            let len = rng.below(256);
            let mut bytes = rng.bytes(len);
            if i % 2 == 0 && bytes.len() >= 8 {
                bytes[..8].copy_from_slice(&SAVE_MAGIC);
            }
            assert!(SaveData::decode(&bytes, &c).is_err());
        }
    }

    #[test]
    fn fuzz_every_truncation_and_bit_flip_fails_cleanly() {
        let c = catalog();
        let good = sample(&c).encode();
        for len in 0..good.len() {
            assert!(SaveData::decode(&good[..len], &c).is_err(), "prefix {len}");
        }
        for bit in 0..good.len() * 8 {
            let mut bytes = good.clone();
            bytes[bit / 8] ^= 1 << (bit % 8);
            assert!(SaveData::decode(&bytes, &c).is_err(), "bit {bit}");
        }
    }

    #[test]
    fn fuzz_payloads_behind_a_valid_checksum_never_panic() {
        let c = catalog();
        let payload = postcard::to_allocvec(&wire(&sample(&c))).unwrap();
        let mut rng = Rng(0x5EED_0002);
        let mut random = Tally::default();
        for _ in 0..3000 {
            let len = rng.below(payload.len() * 2);
            random.record(&envelope(SAVE_FORMAT_VERSION, &rng.bytes(len)), &c);
        }
        assert!(random.decode > 0);
        let mut mutated_tally = Tally::default();
        for _ in 0..3000 {
            let mut mutated = payload.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(mutated.len());
                mutated[i] = rng.next() as u8;
            }
            if rng.below(4) == 0 {
                mutated.truncate(rng.below(mutated.len()));
            }
            mutated_tally.record(&envelope(SAVE_FORMAT_VERSION, &mutated), &c);
        }
        // The corpus reaches every stage: postcard, the rule checks, and acceptance.
        let t = &mutated_tally;
        assert!(
            t.ok > 0 && t.decode > 0 && t.rules > 0,
            "ok {} decode {} rules {}",
            t.ok,
            t.decode,
            t.rules
        );
    }
}
