// Typed view of window.hexWorld (index.html) and the Rust command, event and state shapes
// (crates/hex-app/src/{control,game}.rs). The *_FIELDS tables are checked against
// bridge-schema.json, which a Rust test regenerates from the real enums (make ui-schema).

export type SocketKind = "Grass" | "Forest" | "Road" | "River" | "Beach" | "Ocean" | "Rail" | "Sand" | "Snow" | "Marsh";
export type Tool = "place" | "bulldoze";
export type Spin = "cw" | "ccw";
/** `level` direction: `up` is E, `down` is Q. */
export type LevelStep = "up" | "down";
/** `shape` direction: `next` is T, `prev` is Shift+T. */
export type ShapeStep = "next" | "prev";
export type ToggleTarget = "bulldoze" | "inventory" | "photo";
export type EdgeStatus = "Compatible" | "Incompatible" | "Neutral";
/** Which way the river runs across a ghost's River lane edge (hex-core `FlowDir`). */
export type FlowDir = "in" | "out";
export type HoveredKind = "tile" | "slot" | "empty";
/** Photo mode's depth of field: off, the tilt-shift kernel, or the lens (manual). */
export type Dof = "off" | "tilt" | "manual";
/** Photo mode's colour filter: none, black and white, or sepia. */
export type PhotoFilter = "normal" | "mono" | "sepia";
/** Quality tiers (PRD §9.2). */
export type TierName = "low" | "medium" | "high" | "ultra";
/** A quality choice: a tier, or `auto` (the detected tier). The save stores it. */
export type QualityChoice = "auto" | TierName;
/** The named looks (tone mapper, exposure and grading), in the engine's display order (`hex_render::Grade::ALL`). */
export const GRADES = ["aces", "tony", "rich-1", "rich-2", "rich-3"] as const;
export type GradeName = (typeof GRADES)[number];
/**
 * The stepped grass levels the density slider replaced, Off to Lush, still accepted by `?grass=` /
 * `--grass` (`hex_play_state::Density::ALIASES`).
 */
export const GRASS = ["off", "sparse", "normal", "lush"] as const;
export type GrassAlias = (typeof GRASS)[number];
/**
 * The grass distance stops, nearest first, also accepted by `?grass_distance=` / `--grass_distance`
 * (`hex_play_state::GrassDistance::ALIASES`): multipliers 1, 1.5, 2 and 3 on the Near tuning.
 */
export const GRASS_DISTANCE = ["near", "medium", "far", "very-far"] as const;
export type GrassDistanceName = (typeof GRASS_DISTANCE)[number];
/** World-clock speeds: `off` holds the clock, the others are the real minutes one game day takes (`hex_core::DaySpeed`). */
export type DaySpeed = "off" | "min1" | "min5" | "min20";
/** How long a season lasts while the seasons change on their own (`hex_render::season::SeasonLength`), in minutes of play. */
export type SeasonLength = "min2" | "min5" | "min20";
/** The season the wind follows (`hex_render::wind::Season`); summer is the default. */
export type Season = "spring" | "summer" | "autumn" | "winter";
/** Where the tier in force came from (`docs/agent-operability.md`, "Quality tier"). */
export type TierSource = "default" | "explicit" | "detected" | "probe" | "runtime";

export interface Cell {
  q: number;
  r: number;
}

export type Vec3 = [number, number, number];

/** Audio bus gains as a save carries them (the audio layer's `effects` and `interface` are `sfx` and `ui`). */
export interface Volumes {
  master: number;
  music: number;
  sfx: number;
  ambience: number;
  ui: number;
}

/**
 * The settings a `loaded` event reports. The engine has already applied `quality` (a `tier` key
 * still wins) and the tilt-shift pair; `volumes` stay unapplied, since audio levels are per viewer.
 */
export interface SavedSettings {
  quality: QualityChoice;
  tilt_shift: boolean;
  tilt_shift_strength: number;
  volumes: Volumes;
}

/** Why `.hexworld` bytes were refused: the check that failed, in words, and the file's version for version refusals. */
export type LoadRefusalCode =
  | "too_large"
  | "too_many_tiles"
  | "bad_magic"
  | "newer_version"
  | "unsupported_version"
  | "truncated"
  | "trailing_bytes"
  | "checksum"
  | "decode"
  | "invalid_value"
  | "invalid_world"
  | "invalid_history"
  | "io"
  | "no_file";

/** `hexWorld.load(bytes)`: answered at once; on ok the load is queued behind earlier commands. */
export type LoadResult =
  | { ok: true; tiles: number; version: number }
  | { ok: false; code: LoadRefusalCode; reason: string; version: number | null };

/** `hexWorld.inspect(bytes)`: the same checks as `load`, with nothing loaded. `supported` is the newest format this build reads. */
export type InspectResult =
  | { ok: true; version: number; supported: number; tiles: PlayTile[] }
  | { ok: false; code: LoadRefusalCode; reason: string; version: number | null; supported: number };

export type Command =
  | { cmd: "camera"; pos: [number, number, number]; look_at: [number, number, number] }
  | { cmd: "screenshot"; name: string }
  | { cmd: "wait"; frames: number }
  | { cmd: "scenario"; name: string }
  | { cmd: "tilt"; on: boolean | null; strength: number | null }
  | { cmd: "dump_state"; name: string }
  | { cmd: "set_tier"; tier: QualityChoice }
  | { cmd: "set_grade"; grade: GradeName }
  /** `density`: share of the Normal density, 0 (off) to 1.5; the engine clamps it and rounds to whole percent. */
  | { cmd: "set_grass"; density: number }
  /** `scale`: multiplier on every grass distance, 1 (Near) to 3; the engine clamps it and rounds to hundredths. */
  | { cmd: "set_grass_distance"; scale: number }
  | { cmd: "set_reduced_motion"; on: boolean }
  /** Test hook (e2e, scripts): hold the car cap at `cap` over the tier's; `null` hands it back. The HUD never sends it. */
  | { cmd: "set_car_cap"; cap: number | null }
  /** Frame rate cap: `null` (or 0) is Off, else one of `FRAME_CAPS`; any other value is skipped. */
  | { cmd: "set_frame_cap"; fps: FrameCapFps | null }
  /** The world clock, each field optional: `hour` wraps into 0..24 (a non-number is skipped), `auto` runs it at `speed`. Saved with the world. */
  | { cmd: "set_time_of_day"; hour?: number | null; auto?: boolean | null; speed?: DaySpeed | null }
  /**
   * The weather, every field optional: the cloud field's `cover` (0 clear to 1 solid), `offset` (world xz, m) and `wind` (m/s);
   * the precipitation's `rain`, `snow`, `fog` and `storm` (0..1; a storm raises the cover), whether a storm's `lightning`
   * may flash; and the surface's `wetness` and `snow_lying` (0..1, set directly). Session state, not saved.
   */
  | {
      cmd: "set_weather";
      cover?: number | null;
      offset?: [number, number] | null;
      wind?: [number, number] | null;
      rain?: number | null;
      snow?: number | null;
      fog?: number | null;
      storm?: number | null;
      wetness?: number | null;
      snow_lying?: number | null;
      lightning?: boolean | null;
    }
  /** The season: at once, or eased over about 12 s with `turn`. `auto` lets the seasons change on their own, each lasting `length`. Not saved. */
  | {
      cmd: "set_season";
      season?: Season | null;
      turn?: boolean | null;
      auto?: boolean | null;
      length?: SeasonLength | null;
    }
  | { cmd: "set_season_look"; snow_cover?: number | null; grass_press?: number | null; tint?: number | null }
  /**
   * A volcano erupts now: the one covering `(q, r)`, or every one with the cell omitted. `at` starts it that many
   * seconds in without the earlier cues; `hold` stays there until the next `erupt` (captures). The HUD never sends it.
   */
  | { cmd: "erupt"; q?: number | null; r?: number | null; at?: number | null; hold?: boolean | null }
  | { cmd: "exit" }
  | { cmd: "select_tile"; id: string }
  | { cmd: "hover"; q: number; r: number }
  | { cmd: "pin"; q: number; r: number }
  | { cmd: "unpin" }
  | { cmd: "rotate"; dir: Spin }
  /** E/Q: the ghost one level up or down; a no-op past the highest or lowest legal level. */
  | { cmd: "level"; dir: LevelStep }
  /** T/Shift+T: the next or previous picker-group member that fits on the ghost's level; a no-op for a lone tile. */
  | { cmd: "shape"; dir: ShapeStep }
  | { cmd: "place"; q: number; r: number; level?: number }
  | { cmd: "replace"; q: number; r: number }
  | { cmd: "undo" }
  | { cmd: "redo" }
  | { cmd: "bulldoze"; q: number; r: number }
  | { cmd: "set_tool"; mode: Tool }
  | { cmd: "toggle"; what: ToggleTarget }
  | {
      cmd: "photo";
      dof?: Dof | null;
      focus?: number | null;
      aperture?: number | null;
      exposure?: number | null;
      fov?: number | null;
      roll?: number | null;
      pause_agents?: boolean | null;
      filter?: PhotoFilter | null;
      filter_strength?: number | null;
      vignette?: number | null;
      vignette_softness?: number | null;
      grain?: number | null;
      aberration?: number | null;
      /** A click on the scene, `[x, y]` across the viewport from its top left (0..1): Tilt and
       * Manual focus on the surface under it; with DOF off it does nothing. */
      focus_at?: [number, number] | null;
    }
  | { cmd: "photo_export"; scale: 1 | 2 | 4; name: string }
  | { cmd: "save"; tag: string | null; path: string | null; volumes: Volumes | null }
  | { cmd: "load"; path: string | null }
  | { cmd: "new_world" }
  | { cmd: "walk"; on: boolean | null; pointer_lock: boolean | null }
  | { cmd: "walk_to"; x: number; z: number; heading: number | null; pitch: number | null }
  | { cmd: "walk_step"; forward: number; right: number; seconds: number; sprint: boolean | null }
  | { cmd: "set_walk_speed"; speed: number }
  | { cmd: "walk_look"; heading: number | null; pitch: number | null }
  | { cmd: "ride"; on: boolean | null }
  | { cmd: "ride_look"; yaw: number | null; pitch: number | null }
  /** Driving: a null pedal stays as it is; both hold until the next `drive` or a pedal key. */
  | { cmd: "drive"; throttle: number | null; brake: number | null; exit: DriveExit | null }
  | { cmd: "turn_round" }
  /** In a boat: a null part stays as it is; both hold until the next `helm` or a helm key. */
  | { cmd: "helm"; ahead: number | null; turn: number | null }
  /** At the ship's wheel: sound her horn. */
  | { cmd: "horn" }
  /** The paint of the car the player drives, now and later. */
  | { cmd: "set_car_paint"; paint: CarPaint }
  /** Developer overlays: each switch given is set, omitted ones keep theirs. Never saved. */
  | {
      cmd: "debug";
      lod_tint?: boolean | null;
      force_lod?: ForceLod | null;
      perf?: boolean | null;
      grid?: boolean | null;
      sockets?: boolean | null;
      colliders?: boolean | null;
      scatter?: boolean | null;
      networks?: boolean | null;
    };

/** Force LOD: `auto` keeps the distance bands; a level pins every kit piece to it. */
export type ForceLod = "auto" | "0" | "1" | "2";

/** `state().debug`: the overlay switches, drawn LOD parts per level and the frame sampler. */
export interface DebugState {
  lod_tint: boolean;
  force_lod: ForceLod;
  perf: boolean;
  grid: boolean;
  sockets: boolean;
  colliders: boolean;
  scatter: boolean;
  networks: boolean;
  /** Drawn LOD-tagged parts and their triangles per level (updated while LOD tint, Force LOD or perf is on). */
  lod: { by_lod: [number, number, number]; tris_by_lod: [number, number, number] };
  /** Over the last second (updated while perf is on). */
  frame: { fps: number; mean_ms: number; worst_ms: number; entities: number };
  /** Overlay system runs since start: stays 0 while every overlay is off. */
  work: number;
}

/** The parts of `state().diag` the performance readout shows. */
export interface DiagGpu {
  enabled: boolean;
  passes?: Record<string, { mean: number }>;
  total?: { mean: number };
}

export type GameEvent =
  | { type: "tilePlaced"; q: number; r: number; tile: string; rotation: number; level: number }
  | {
      type: "placementRefused";
      q: number;
      r: number;
      tile: string;
      rotation: number;
      level: number;
      reason: string;
      /** The socket refusal behind an edges-don't-fit case, for words.ts; null otherwise. */
      code: RefusalCode | null;
    }
  | { type: "tileBulldozed"; q: number; r: number; tile: string }
  | { type: "bulldozeRefused"; q: number; r: number; reason: string }
  | { type: "tileReplaced"; q: number; r: number; tile: string; rotation: number; level: number; replaced: string }
  | { type: "undone" }
  | { type: "redone" }
  | { type: "tileSelected"; tile: string }
  | { type: "ghostRotated"; rotation: number; level: number; valid: boolean }
  | { type: "hoverChanged"; cell: Cell | null }
  | { type: "pinChanged"; cell: Cell | null }
  | { type: "toolChanged"; mode: Tool }
  | { type: "inventoryToggled"; open: boolean }
  | { type: "photoModeToggled"; on: boolean }
  | { type: "walkModeToggled"; on: boolean }
  | { type: "actionRefused"; action: string; reason: string }
  | { type: "riseStage"; q: number; r: number; tile: string; stage: string; skipped: boolean }
  /** A car reverses out of its spot (trip start): its sim id, the spot's cell and world XZ in metres. */
  | { type: "carPulledOut"; id: number; q: number; r: number; x: number; z: number }
  /** A car stands in its reserved spot (trip end), as carPulledOut. */
  | { type: "carParked"; id: number; q: number; r: number; x: number; z: number }
  /** A train moves off from a stand (first move, line-end dwell, a junction or train hold): its sim id and front XZ. */
  | { type: "trainDeparted"; id: number; x: number; z: number }
  /** A train comes to rest against a buffer stop (owner D2-Q5): its sim id and the stop's pivot XZ. */
  | { type: "trainAtLineEnd"; id: number; x: number; z: number }
  /** A moving rowing boat's oar blades catch the water (one stroke): the boat's id and its world XZ. */
  | { type: "boatStroke"; id: number; x: number; z: number }
  /** A sailing boat's boom crosses to the other side on a turn (a tack or a gybe): its id and world XZ. */
  | { type: "sailFlap"; id: number; x: number; z: number }
  /** The steered ship's engine beats, once every second turn of her screw: her boat id and world XZ. */
  | { type: "shipEngine"; id: number; x: number; z: number }
  /** The steered ship's horn: her boat id and world XZ. */
  | { type: "shipHorn"; id: number; x: number; z: number }
  /** A storm's lightning pulse began (P5): the audio layer's distant thunder, at the storm's intensity. */
  | { type: "thunder"; storm: number }
  /** A phase of a volcano's eruption started, at its cell and its vent's world XZ (m). Sent under reduced motion too. */
  | { type: "eruption"; q: number; r: number; x: number; z: number; phase: Exclude<EruptionPhase, "rest"> }
  | { type: "photoExported"; name: string; width: number; height: number }
  | { type: "photoExportFailed"; name: string; reason: string }
  | { type: "saved"; tag: string | null; tiles: number; bytes: number }
  | { type: "loaded"; tiles: number; version: number; settings: SavedSettings | null }
  | { type: "loadRefused"; code: LoadRefusalCode; reason: string; version: number | null };

export interface PlayTile {
  q: number;
  r: number;
  tile: string;
  rotation: number;
  /** The level the tile stands on (P4): 0 is the ground. */
  level: number;
}

export interface Ghost {
  q: number;
  r: number;
  tile: string;
  rotation: number;
  /** The level the ghost would stand on; `legal_rotations` are the rotations legal on it. */
  level: number;
  valid: boolean;
  legal_rotations: number[];
  /** Per world edge; all `Neutral` for a footprint tile, whose glow is `outer_edges`. */
  edges: EdgeStatus[];
  /** A footprint tile's 18 outer edges in local outer-index order (`catalog.footprint_outer`); null for a single tile. */
  outer_edges: EdgeStatus[] | null;
  /** The seven cells a footprint ghost covers, its centre (`q`, `r`) first; null for a single tile. */
  footprint: Cell[] | null;
  /**
   * The flow this placement would give each River lane world edge, in edge order (hex-core
   * `World::ghost_flow`, RQ11 O2); empty for a tile without a river or an orientation that does not fit.
   */
  flow: { edge: number; dir: FlowDir }[];
  /** World edges where the ghost meets a neighbour as an accepted waterfall (its marker, never a cliff), ascending. */
  waterfalls: number[];
}

/**
 * A legal centre of a footprint tile (`play.mega_slots`, hex-core `World::mega_slots`) with its legal
 * orientations in hex-core order. Engine output: the HUD reads where a massif fits from these and
 * never re-derives the seven-cell rules (A52 Q6 O1).
 */
export interface MegaSlot {
  q: number;
  r: number;
  tile: string;
  orientations: { rotation: number; level: number }[];
}

/**
 * Every refusal code the engine can publish in `play.fits` entries (hex-core `Refusal::codes`,
 * ENH-002), in bridge-schema.json's order: the five fixed codes, a `missing_` code per socket
 * kind, a `clash_` code per ordered kind pair, a `slope_` code per kind (a flat edge against a
 * placed sloped one) and `own_slope` (the tile's sloped edge against a placed flat one), kinds in
 * declaration order. `REFUSAL_CODES`
 * is checked against the schema by test/bridge-sync.test.ts; the type stays closed here.
 */
const KIND_WORDS = ["grass", "forest", "road", "river", "beach", "ocean", "rail", "sand", "snow", "marsh"] as const;
type KindWord = (typeof KIND_WORDS)[number];
export type RefusalCode =
  | "inner_slot"
  | "deck_end"
  | "footprint_edges"
  | "no_footprint_room"
  | "river_uphill"
  | `missing_${KindWord}`
  | `clash_${KindWord}_${KindWord}`
  | `slope_${KindWord}`
  | "own_slope";
const missingCode = (k: KindWord): RefusalCode => `missing_${k}`;
const clashCode = (mine: KindWord, theirs: KindWord): RefusalCode => `clash_${mine}_${theirs}`;
export const REFUSAL_CODES: RefusalCode[] = [
  "inner_slot",
  "deck_end",
  "footprint_edges",
  "no_footprint_room",
  "river_uphill",
  ...KIND_WORDS.map(missingCode),
  ...KIND_WORDS.flatMap((mine) => KIND_WORDS.map((theirs) => clashCode(mine, theirs))),
  ...KIND_WORDS.map((k): RefusalCode => `slope_${k}`),
  "own_slope",
];

/**
 * The sheet's fits at the target slot (`play.fits`, ENH-002): the ranking, refusals, the
 * nearest-slot offer and what each slot edge touches, all from the engine — the sheet reads its
 * view from here and the TypeScript rules mirror is gone. Null with no slot (bulldoze, photo,
 * walk or nothing pointed at).
 */
export interface Fits {
  slot: Cell;
  needs: (SocketKind | null)[];
  stopped: boolean[];
  /** The nearest frontier slot where some entry fits, when nothing fits at this slot. */
  nearest: NearestSlot | null;
  entries: FitsEntry[];
}

/** Where the sheet's "Show the nearest slot" jumps and how many entries fit there. */
export interface NearestSlot {
  q: number;
  r: number;
  /** How many picker entries fit at this slot (the sheet's "N tiles fit there"). */
  tiles: number;
}

export interface FitsEntry {
  id: string;
  /**
   * Every member's distinct legal orientations as `[member tile id, rotation, level]`, in hex-core
   * ranking order (fewest cliffs, smallest drop, lowest level when cliff-free and highest
   * otherwise, then member, then rotation): the steps R walks, each tagged with its member so the
   * sheet knows which member a step turns onto.
   */
  orientations: [member: string, rotation: number, level: number][];
  /** Why nothing fits (hex-core `Refusal`'s code), for words.ts; null while something fits. */
  refusal: RefusalCode | null;
  /** What an unfitting row shows: the member and rotation with the fewest clashing edges. */
  best: [member: string, rotation: number] | null;
}

export interface BulldozeTarget {
  q: number;
  r: number;
  allowed: boolean;
  reason: string | null;
}

export interface ActionResult {
  action: string;
  ok: boolean;
  cell: Cell | null;
  reason: string | null;
}

/** A tile mid-rise: its stage name and the timeline position `t` in seconds. */
export interface RisingTile {
  q: number;
  r: number;
  tile: string;
  stage: string;
  t: number;
}

/**
 * A driving car in `play.car_list`: its sim id, trip phase, world XZ position in metres and headlight
 * level (1 inside a tunnel, ramping up over the metres before an arch and down after the far one).
 */
export interface CarInfo {
  id: number;
  phase: "pulling_out" | "leaving" | "road" | "parking";
  x: number;
  z: number;
  lamps: number;
}

/**
 * A train in `play.train_list` (P3): its sim id, front world XZ, speed, what it waits for, the
 * station cell it is heading for and the meters of track along its route to that station's stop
 * (both `null` with no station in reach).
 */
export interface TrainInfo {
  id: number;
  x: number;
  z: number;
  speed: number;
  waiting: "none" | "line_end" | "train" | "junction" | "station";
  destination: { q: number; r: number } | null;
  route: number | null;
}

/** A waterfall in `play.falls`: its upper cell, that cell's world edge, the drop in levels, the
 * pool's world XZ at the seam midpoint and its mist landings (one per tier: each lip below the top,
 * then the plunge pool). */
export interface PlayFall {
  q: number;
  r: number;
  edge: number;
  drop: number;
  x: number;
  z: number;
  mist: number;
}

/** A complete tunnel in `play.tunnels`: its portal cells, the cover cells between and its kind. */
export interface TunnelInfo {
  a: Cell;
  b: Cell;
  /** The world edge from `a` toward `b`. */
  dir: number;
  cover: Cell[];
  level: number;
  kind: "Road" | "Rail";
}

/** A rail junction in `play.junctions`: its cell, the leg its switch is set to and the legs facing trains took. */
export interface JunctionInfo {
  q: number;
  r: number;
  set: "straight" | "branch";
  facing: ("straight" | "branch")[];
}

export interface PlayState {
  tool: Tool;
  selected: string;
  rotation: number;
  inventory_open: boolean;
  photo_mode: boolean;
  /** First-person walk mode (PRD P8): the HUD hides behind the walk hint. */
  walk_mode: boolean;
  tiles: PlayTile[];
  frontier: Cell[];
  /** The level each free slot's outline sits on, where it is not 0 (P4). */
  slot_levels: (Cell & { level: number })[];
  /** Every legal centre of every footprint tile, recomputed when the world changes. */
  mega_slots: MegaSlot[];
  hovered: Cell | null;
  /** The slot a click pinned: the ghost stays there while the pointer moves; null when nothing is pinned. */
  pinned: Cell | null;
  hovered_kind: HoveredKind | null;
  ghost: Ghost | null;
  inventory: string[];
  bulldoze: BulldozeTarget | null;
  /**
   * Every picker entry's fits at the target slot (`play.fits`): the Tiles sheet and the ghost tag
   * read their fits from here. Null with no slot (bulldoze, photo, walk or nothing pointed at).
   */
  fits: Fits | null;
  can_undo: boolean;
  can_redo: boolean;
  last_result: ActionResult | null;
  recent_events: GameEvent[];
  /** Cars driving. */
  cars: number;
  /** Cars standing in house parking spots (PRD §7.1). */
  parked_cars: number;
  /** The world's car cap at the quality tier in force (PRD §7.2: 75, 150, 300 and 300). */
  car_cap: number;
  /** Every driving car and the part of its trip it is on. */
  car_list: CarInfo[];
  connected_destinations: number;
  spawn_rate_hz: number;
  /** Trains running (P3). */
  trains: number;
  train_list: TrainInfo[];
  junctions: JunctionInfo[];
  /** Level crossings closed to cars while a train is near. */
  closed_crossings: Cell[];
  /** The zebra crossings: whether cars hold for each and whether people may step out. */
  zebras: (Cell & { held: boolean; walk: boolean })[];
  /** The complete tunnels: portal cells, the cover between, the level and the network kind. */
  tunnels: TunnelInfo[];
  /** The waterfalls, sorted by (q, r, edge). */
  falls: PlayFall[];
  rising: RisingTile[];
  reduced_motion: boolean;
  /** The ground point the camera orbits, in world metres, or null without a camera. */
  focus: Vec3 | null;
  /** The camera's distance from `focus` in metres (§4.5 zoom range 12 to 2,500). */
  zoom: number | null;
  /** The orbit camera's pose, unrounded (while walking or in photo mode, the one leaving returns to); null without a camera. */
  orbit: OrbitPose | null;
  /** The world clock: noon, Auto off and speed `off` by default. */
  time_of_day: TimeOfDayState;
  /** The weather: all 0 with lightning allowed under the default clear sky. */
  weather: WeatherState;
  /** Every placed volcano, sorted by cell. */
  volcanoes: VolcanoState[];
  /** The townspeople (P6). */
  folk: FolkState;
}

/** What a volcano is doing. */
export type EruptionPhase = "rest" | "rumble" | "burst" | "flow" | "cool";

/** A volcano in `play.volcanoes`. */
export interface VolcanoState {
  q: number;
  r: number;
  phase: EruptionPhase;
  /** Seconds into its eruption, null at rest. */
  t: number | null;
  /** Whole seconds until it erupts by itself; null before its tile has risen and while held. */
  next_in: number | null;
  /** An `erupt` with `hold` pins it at `t`. */
  held: boolean;
}

/** `play.folk`: the townspeople out now, and how many live on the town tiles. */
export interface FolkState {
  people: number;
  homes: number;
  list: FolkPerson[];
}

/** Someone out on the pavements: `home` and `index` name them for as long as their home tile stands. */
export interface FolkPerson {
  cell: [number, number];
  home: [number, number];
  index: number;
  piece: string;
  /** World XZ in metres. */
  pos: [number, number];
  dir: [number, number];
  /** Their speed now (m/s): 0 while they wait. */
  speed: number;
  /** Share of a gait cycle (0..1): a foot lands at 0 and at 0.5. */
  phase: number;
  /** Metres one gait cycle covers at this speed. */
  stride: number;
  opacity: number;
}

/** `play.weather`: the cloud cover, the precipitation (0..1 each), whether a storm may flash, and the surface it left. */
export interface WeatherState {
  cover: number;
  rain: number;
  snow: number;
  fog: number;
  storm: number;
  lightning: boolean;
  /** How wet the world is: eases toward the rain and dries back after it. */
  wetness: number;
  /** Fallen snow lying on top of the season's own. */
  snow_lying: number;
}

/** `play.time_of_day`: the hour (0 up to, not including, 24), whether the clock runs and its speed. */
export interface TimeOfDayState {
  hour: number;
  auto: boolean;
  speed: DaySpeed;
}

/** `play.orbit`: the orbit camera as a save stores it. `camera` with `pos` on the orbit and `look_at` at `focus` puts it back. */
export interface OrbitPose {
  /** The ground point the camera orbits, world metres. */
  focus: Vec3;
  /** Radians about +Y, from +Z toward +X: the camera sits at focus + (cos pitch sin yaw, sin pitch, cos pitch cos yaw) × distance. */
  yaw: number;
  /** Radians above the ground plane. */
  pitch: number;
  /** Metres from `focus`. */
  distance: number;
}

/** A photo export in flight: its name, scale and PNG size in pixels. */
export interface PhotoExportJob {
  name: string;
  scale: number;
  width: number;
  height: number;
}

/** `state().photo`: the photo panel (PRD §4.6) and what the engine is doing with it. */
export interface PhotoState {
  on: boolean;
  dof: Dof;
  /** Metres: the view depth in focus. */
  focus: number;
  /** The tilt-shift band's screen row, 0 at the top: 0.5 until a click focuses on another row. */
  focus_row: number;
  /** Clicks that landed on a surface and refocused; the overlay syncs its slider when it moves. */
  focus_picks: number;
  /** Clicks that met nothing (the sky, past the map) and kept the focus. */
  focus_misses: number;
  /** The world point the last landed click focused on. */
  focus_point: [number, number, number] | null;
  /** What that point is on; null before any click landed. */
  focus_hit: "ground" | "water" | PropKind | null;
  /** f-number. */
  aperture: number;
  /** Stops brighter than the game camera. */
  exposure: number;
  /** Degrees. */
  fov: number;
  /** Degrees. */
  roll: number;
  pause_agents: boolean;
  agents_paused: boolean;
  /** The car sim's fixed ticks so far; it holds still while agents are paused. */
  sim_ticks: number;
  exporting: PhotoExportJob | null;
  /** The GPU's largest texture side, which caps the export size; null before the renderer starts. */
  max_texture: number | null;
  /** Effects: the colour filter and its strength, then the amounts, each 0 to 1. */
  filter: PhotoFilter;
  filter_strength: number;
  vignette: number;
  vignette_softness: number;
  grain: number;
  aberration: number;
  /** Whether the camera carries the effects pass this frame (photo mode on and an effect set). */
  fx_active: boolean;
}

/** What a prop is to the player (`walk::prop_kind`): walk blocks and photo focus hits report it. */
export type PropKind =
  | "building"
  | "tree"
  | "hay"
  | "animal"
  | "log"
  | "fence"
  | "lever"
  | "buffer_stop"
  | "lamp"
  | "person"
  | "boat"
  | "stage"
  | "well"
  | "rock"
  | "waterfall";

/** Why the walker's latest move stopped. */
export type WalkBlocked = PropKind | "water" | "edge" | "steep";

/** What the walker rides or E would board. */
export type MountKind = "train" | "car" | "boat";

export type BoatKindName = "rowing" | "sailing" | "ship";

/** Why boarding, getting off, turning round or a `walk_step` aboard was refused. */
export type RideRefusal =
  | "nothing_in_reach"
  | "not_riding"
  | "not_driving"
  | "not_steering"
  | "riding"
  | "tunnel"
  | "viaduct"
  | "bridge"
  | "no_room"
  /** In a boat, no ground in reach to step onto. */
  | "no_shore"
  /** In the ship, no ground near enough: she keeps farther off than a boat. */
  | "no_shore_ship"
  /** No car here: another is in the way, its pieces are still loading, or cars turn in and out here. */
  | "road_busy"
  | "loading"
  | "forecourt"
  /** On foot, too close to a level crossing for a car; driving, no getting out on one. */
  | "crossing"
  | "turning"
  | "turn_moving"
  | "turn_no_room"
  | "turn_blocked"
  | "turn_crossing";

/** The paints of the car the player drives, in the C key's order (`hex_play::cars::PAINT_NAMES`). */
export const CAR_PAINTS = [
  "white",
  "silver",
  "graphite",
  "black",
  "red",
  "blue",
  "teal",
  "green",
  "yellow",
  "orange",
  "beige",
  "maroon",
] as const;
export type CarPaint = (typeof CAR_PAINTS)[number];

/** A way out of a junction. */
export type DriveExit = "left" | "straight" | "right";

/** What keeps the car from going faster. */
export type DriveLimit = "none" | "bend" | "traffic" | "crossing" | "zebra" | "leaving_crossing" | "road_end";

/** Why the car went from under its driver. */
export type CarLost = "road_gone" | "tunnel_gone" | "train";

/** A junction on the car's way. */
export interface JunctionAhead {
  /** Metres to it. */
  distance: number;
  /** Left to right. */
  exits: DriveExit[];
  chosen: DriveExit;
  /** The car is too close to change its exit. */
  locked: boolean;
}

/** `state().walk.driving`: the car while driving. */
export interface DrivingState {
  /** m/s, never negative. */
  speed: number;
  reversing: boolean;
  /** In a three-point turn: the pedals do nothing. */
  turning: boolean;
  /** 0 to 1. */
  throttle: number;
  brake: number;
  /** Braking to let the driver out; the throttle calls it off. */
  getting_out: boolean;
  limit: DriveLimit;
  /** Metres left before it stops at its road's end, once that is in sight. */
  road_end: number | null;
  in_tunnel: boolean;
  /** Those in sight, nearest first. The exit keys act on the first that is not locked. */
  junctions: JunctionAhead[];
  /** An exit asked for before its junction is in sight. */
  wish: DriveExit | null;
}

/** What bars the boat's way. */
export type BoatStop = "shore" | "bridge" | "waterfall" | "edge" | "boat";

/** `state().walk.boat`: the boat while steering it. */
export interface SteeredBoat {
  kind: BoatKindName;
  /** m/s along the bow, negative astern. */
  speed: number;
  /** The helm: -1 astern to 1 ahead, and -1 to port to 1 to starboard. */
  ahead: number;
  turn: number;
  stop: BoatStop | null;
}

/** `state().walk`: first-person walk mode (PRD P8). Position fields are null while it is off. */
export interface WalkState {
  on: boolean;
  /** Feet on the ground, world metres. */
  feet: Vec3 | null;
  eye: Vec3 | null;
  /** Degrees clockwise viewed from above, 0 toward -Z. */
  heading: number | null;
  pitch: number | null;
  /** Ground height under the feet (m). */
  ground: number | null;
  water_depth: number | null;
  cell: Cell | null;
  tile: string | null;
  blocked: WalkBlocked | null;
  /** The collider's kit piece when `blocked` is a prop kind. */
  blocked_by: string | null;
  moving: boolean;
  airborne: boolean;
  /** Metres walked since entering. */
  distance: number;
  /** Seconds left of a scripted `walk_step`. */
  step_left: number | null;
  pointer_lock: boolean;
  /** What the walker rides, with its vehicle and train ids; null on foot. The feet are then 1.7 m under the eye. */
  riding: MountKind | null;
  vehicle: number | null;
  train: number | null;
  /** What E would board now, with the ids it would ride; null while riding or with nothing in reach. */
  boards: MountKind | null;
  boards_vehicle: number | null;
  boards_train: number | null;
  /** The kind of boat E would take, when that is what it would board. */
  boards_boat: BoatKindName | null;
  /** The last refusal, until a boarding or getting off succeeds. */
  ride_refused: RideRefusal | null;
  /** The car while driving, else null. */
  driving: DrivingState | null;
  /** The boat while steering one, else null. */
  boat: SteeredBoat | null;
  /** Why the last car went from under its driver, until the next boarding or leaving walk mode. */
  car_lost: CarLost | null;
  /** The paint setting, reported whether driving or not. */
  car_paint: CarPaint;
  /** The walk speed setting (m/s, 2.8 to 8), reported whether walk mode is on or not. */
  walk_speed: number;
  /** Shift's speed: always twice `walk_speed`. */
  sprint_speed: number;
}

/** `state().tilt`: the game camera's tilt-shift (PRD §9.1). */
export interface TiltState {
  enabled: boolean;
  strength: number;
  taps: number;
}

/** `state().tier`: the tier in force, why, and what detection found (the overlay reads these fields). */
export interface TierState {
  tier: TierName;
  source: TierSource;
  reason: string;
  /** The static rules' answer, also when a `tier` key overrides it; null before the render device exists. */
  detected: { tier: TierName; reason: string } | null;
  /** The web warm-up probe; null natively, for explicit tiers and before it decides. */
  probe: { median_ms: number; kept: number; hitches: number; tier: TierName; reason: string } | null;
  /** Tier changes applied since startup (scene rebuilds). */
  changes: number;
  /** The latest change the GPU has finished drawing; behind `changes` while a rebuild is in flight. */
  drawn: number;
  /** Quality requests the engine has handled (`set_tier`, a loaded save's quality), no-ops included. */
  requests: number;
  /** `drawn !== changes`. */
  rebuilding: boolean;
  /** The idle pipeline warm-up for the neighbouring tier (`hex_play::tier::warm`; on by default on the web). */
  warm?: {
    enabled: boolean;
    active: boolean;
    runs: number;
    tiers: TierName[];
    added: number;
    frames: number;
    pipelines: number;
    current: boolean;
  };
}

/** One look preset as `state().grade.presets` lists it. */
export interface GradePreset {
  name: GradeName;
  /** The engine's one-line description. */
  detail: string;
}

/** The frame rate caps the engine accepts (`crate::frame_cap::CHOICES`); Off is `null`. */
export const FRAME_CAPS = [30, 60, 120] as const;
export type FrameCapFps = (typeof FRAME_CAPS)[number];

/** `state().frame_cap`: the cap in force and how it is applied (docs/agent-operability.md). */
export interface FrameCapState {
  /** `null` while Off. */
  fps: FrameCapFps | null;
  interval_ms: number | null;
  /** `raf`: the page's animation-frame gate (web); `sleep`: the native main-thread limiter. */
  limiter: "raf" | "sleep";
  /** The engine's update while the canvas or window is unfocused. */
  unfocused: "continuous" | "reactive_60hz";
}

/** `state().grade`: the look in force, the default look, and every preset in display order. */
export interface GradeState {
  name: GradeName;
  /** The look with no `?grade=` and no stored choice (`hex_render::Grade::default()`). */
  default: GradeName;
  presets: GradePreset[];
}

/** One tile holding a blade group in `state().grass.tiles`. */
export interface GrassTile {
  q: number;
  r: number;
  tile: string;
  blades: number;
  area_m2: number;
  layout: string;
}

/** `state().grass`: the density, why grass draws or not (`on`, `off`, `tier`, `scenario`), and its instanced groups. */
export interface GrassState {
  /** Share of the Normal density, 0 to 1.5, in whole percent steps. */
  density: number;
  /** Multiplier on every grass distance (`thin`, `fade`, `build_radius`), 1 (Near) to 3. */
  distance: number;
  status: "on" | "off" | "tier" | "scenario";
  groups: number;
  /** Blades drawn at this density (each group's instance count). */
  blades: number;
  triangles: number;
  /** Blades held in the GPU instance buffers: each group's whole 150% set. */
  instances: number;
  /** GPU bytes: the shared blade mesh and every group's instance buffer. */
  mesh_bytes: number;
  /** Instance buffers uploaded since start: one per new group, none on a density change. */
  uploads: number;
  /** Blades per m² of grass ground at this density, before a slot's own thinning. */
  per_m2: number;
  thin: number[];
  fade: number[];
  build_radius: number;
  /** The slowest single tile build (seeded set and instances, ms) in the latest frame that built one. */
  last_build_ms: number;
  /** The whole grass work (ms) of the latest frame that built a tile: every tile's ground, exclusions, build, group and fingerprint. */
  last_frame_build_ms: number;
  /** The slowest single density change (a group's drawn count, ms) in the latest frame that changed one. */
  last_swap_ms: number;
  tiles: GrassTile[];
}

/** `hexWorld.state()`: only the fields the overlay reads; the rest are documented in docs/agent-operability.md. */
export interface State {
  frames?: number;
  scenario?: string;
  play?: PlayState | null;
  photo?: PhotoState;
  walk?: WalkState;
  tilt?: TiltState;
  tier?: TierState;
  season?: SeasonState;
  grade?: GradeState;
  grass?: GrassState;
  frame_cap?: FrameCapState;
  /** The game camera: position and unit forward vector in world metres. */
  camera?: { pos: Vec3; forward: Vec3 } | null;
  /** Placed tiles hidden until their kit packs arrive (they are not walkable ground yet). */
  pack_waiting?: { q: number; r: number; tile: string; packs: string[] }[] | null;
  /** Every kit pack's status. */
  packs?: Record<string, "idle" | "loading" | "ready"> | null;
  debug?: DebugState;
  diag?: { gpu?: DiagGpu } | null;
}

/** `state().season`: the season (`set_season`), the snow lying on the world (0..1, the season's
 * share plus fallen snow) and the season warm-up that keeps a change from compiling a pipeline. */
export interface SeasonState {
  name: Season;
  /** The seasons change on their own, each lasting `length`. */
  auto: boolean;
  length: SeasonLength;
  /** The share of the old season still showing while one turns: 1 as it starts, 0 at rest. */
  turning: number;
  /** The live wind's strongest push over a clear summer's: 1 there, at most 1.5. */
  wind: number;
  snow: number;
  season_snow: number;
  /** The review dials (`set_season_look`, `snow_cover=`, `grass_press=`, `season_tint=`). */
  look: { snow_cover: number; grass_press: number; tint: number };
  /** The warm-up runs only in play; `current` stays false in a world with no water. `switch_added`
   * is the pipelines the latest change created (null while its 60-frame window is open or before
   * the first change). */
  warm: {
    active: boolean;
    runs: number;
    current: boolean;
    switches: number;
    switch_added: number | null;
    last_start: number | null;
    last_frames: number;
  } | null;
}

export type Rect = [left: number, top: number, right: number, bottom: number];

/** `hexWorld.exportPhoto()`: the offscreen PNG data URL and the export's pixel size (`width` and
 * `height` are null when the `photoExported` event read was not this call's export). */
export type PhotoExportResult = {
  name: string;
  width: number | null;
  height: number | null;
  url: string;
};

export interface HexWorld {
  ready(): boolean;
  state(): State;
  cmd(c: Command | Command[]): void;
  events(): GameEvent[];
  /** Overlay hook: every drained batch, without taking it from `events()` callers. */
  watchEvents(cb: (batch: GameEvent[]) => void): void;
  pumpEvents(): void;
  /**
   * The screen rectangle around the cell standing on `level` (0 when omitted). `rise` is how many
   * levels the tile's highest corner stands above its own level (a hillside or ramp: 1), which
   * lifts the rectangle's top so a tag anchors at the high side.
   */
  cellRect(q: number, r: number, level?: number, rise?: number): Rect | null;
  /** Removes and returns a finished capture's PNG data URL (screenshots and photo exports). */
  takeShot(name: string): string | null;
  /** The `.hexworld` bytes of the `save` command tagged `tag`, once its `saved` event fired; null before or after. */
  takeSave(tag: string): Uint8Array | null;
  /** Validates `.hexworld` bytes and queues their load behind earlier commands. */
  load(bytes: Uint8Array): LoadResult;
  /** Decodes `.hexworld` bytes without loading them, for the import preview and refusal checks. */
  inspect(bytes: Uint8Array): InspectResult;
  /** The world as of the last frame as `.hexworld` bytes, at once; null before the first frame. */
  saveNow(volumes: Volumes | null): Uint8Array | null;
  /** The engine's diagnostic counters (`?diag=1` and the Settings Debug tab read these). */
  diag(): Record<string, unknown>;
  /** The full state as of the last frame, without the queue-count overlays `state()` adds. */
  dumpState(): State;
  newWorld(): void;
  selectTile(id: string): void;
  hover(q: number, r: number): void;
  rotateGhost(dir?: "cw" | "ccw"): void;
  placeTile(q: number, r: number): void;
  replaceTile(q: number, r: number): void;
  pin(q: number, r: number): void;
  unpin(): void;
  undo(): void;
  redo(): void;
  bulldoze(q: number, r: number): void;
  setTool(mode: Tool): void;
  toggle(what: ToggleTarget): void;
  /** Sets any of the world clock's hour, Auto and speed (`set_time_of_day`). */
  setTimeOfDay(values: { hour?: number; auto?: boolean; speed?: DaySpeed }): void;
  /** Photo-mode panel values (`{ dof, focus, aperture, exposure, fov, roll, pause_agents }`). */
  photo(values: Partial<Extract<Command, { cmd: "photo" }>>): void;
  /** Resolves once the offscreen photo export's PNG lands, or rejects with the reason. */
  exportPhoto(scale?: number, name?: string, timeoutMs?: number): Promise<PhotoExportResult>;
  /** Resolves a PNG data URL once the capture lands, after any queued commands. */
  screenshot(name?: string, timeoutMs?: number): Promise<string>;
}

// ---------- Field tables, checked against bridge-schema.json by test/bridge-sync.test.ts ----------
// `keys<T>()` takes an object literal with exactly T's keys, so a field added to or dropped from a
// type above fails to compile here until the table matches it.
type Exactly<T> = { [K in keyof Required<T>]: true };
const keys = <T>(o: Exactly<T>): string[] => Object.keys(o).sort();
type CommandOf<K extends Command["cmd"]> = Omit<Extract<Command, { cmd: K }>, "cmd">;
type EventOf<K extends GameEvent["type"]> = Omit<Extract<GameEvent, { type: K }>, "type">;

export const COMMAND_FIELDS: { [K in Command["cmd"]]: string[] } = {
  camera: keys<CommandOf<"camera">>({ pos: true, look_at: true }),
  screenshot: keys<CommandOf<"screenshot">>({ name: true }),
  wait: keys<CommandOf<"wait">>({ frames: true }),
  scenario: keys<CommandOf<"scenario">>({ name: true }),
  tilt: keys<CommandOf<"tilt">>({ on: true, strength: true }),
  dump_state: keys<CommandOf<"dump_state">>({ name: true }),
  set_tier: keys<CommandOf<"set_tier">>({ tier: true }),
  set_grade: keys<CommandOf<"set_grade">>({ grade: true }),
  set_grass: keys<CommandOf<"set_grass">>({ density: true }),
  set_grass_distance: keys<CommandOf<"set_grass_distance">>({ scale: true }),
  set_reduced_motion: keys<CommandOf<"set_reduced_motion">>({ on: true }),
  set_car_cap: keys<CommandOf<"set_car_cap">>({ cap: true }),
  set_frame_cap: keys<CommandOf<"set_frame_cap">>({ fps: true }),
  set_time_of_day: keys<CommandOf<"set_time_of_day">>({ hour: true, auto: true, speed: true }),
  set_weather: keys<CommandOf<"set_weather">>({
    cover: true,
    offset: true,
    wind: true,
    rain: true,
    snow: true,
    fog: true,
    storm: true,
    wetness: true,
    snow_lying: true,
    lightning: true,
  }),
  set_season: keys<CommandOf<"set_season">>({ season: true, turn: true, auto: true, length: true }),
  set_season_look: keys<CommandOf<"set_season_look">>({ snow_cover: true, grass_press: true, tint: true }),
  erupt: keys<CommandOf<"erupt">>({ q: true, r: true, at: true, hold: true }),
  exit: keys<CommandOf<"exit">>({}),
  select_tile: keys<CommandOf<"select_tile">>({ id: true }),
  hover: keys<CommandOf<"hover">>({ q: true, r: true }),
  pin: keys<CommandOf<"pin">>({ q: true, r: true }),
  unpin: keys<CommandOf<"unpin">>({}),
  rotate: keys<CommandOf<"rotate">>({ dir: true }),
  level: keys<CommandOf<"level">>({ dir: true }),
  shape: keys<CommandOf<"shape">>({ dir: true }),
  place: keys<CommandOf<"place">>({ q: true, r: true, level: true }),
  replace: keys<CommandOf<"replace">>({ q: true, r: true }),
  undo: keys<CommandOf<"undo">>({}),
  redo: keys<CommandOf<"redo">>({}),
  bulldoze: keys<CommandOf<"bulldoze">>({ q: true, r: true }),
  set_tool: keys<CommandOf<"set_tool">>({ mode: true }),
  toggle: keys<CommandOf<"toggle">>({ what: true }),
  photo: keys<CommandOf<"photo">>({
    dof: true,
    focus: true,
    aperture: true,
    exposure: true,
    fov: true,
    roll: true,
    pause_agents: true,
    filter: true,
    filter_strength: true,
    vignette: true,
    vignette_softness: true,
    grain: true,
    aberration: true,
    focus_at: true,
  }),
  photo_export: keys<CommandOf<"photo_export">>({ scale: true, name: true }),
  save: keys<CommandOf<"save">>({ tag: true, path: true, volumes: true }),
  load: keys<CommandOf<"load">>({ path: true }),
  new_world: keys<CommandOf<"new_world">>({}),
  walk: keys<CommandOf<"walk">>({ on: true, pointer_lock: true }),
  walk_to: keys<CommandOf<"walk_to">>({ x: true, z: true, heading: true, pitch: true }),
  walk_step: keys<CommandOf<"walk_step">>({ forward: true, right: true, seconds: true, sprint: true }),
  set_walk_speed: keys<CommandOf<"set_walk_speed">>({ speed: true }),
  walk_look: keys<CommandOf<"walk_look">>({ heading: true, pitch: true }),
  ride: keys<CommandOf<"ride">>({ on: true }),
  ride_look: keys<CommandOf<"ride_look">>({ yaw: true, pitch: true }),
  drive: keys<CommandOf<"drive">>({ throttle: true, brake: true, exit: true }),
  turn_round: keys<CommandOf<"turn_round">>({}),
  helm: keys<CommandOf<"helm">>({ ahead: true, turn: true }),
  horn: keys<CommandOf<"horn">>({}),
  set_car_paint: keys<CommandOf<"set_car_paint">>({ paint: true }),
  debug: keys<CommandOf<"debug">>({
    lod_tint: true,
    force_lod: true,
    perf: true,
    grid: true,
    sockets: true,
    colliders: true,
    scatter: true,
    networks: true,
  }),
};

export const EVENT_FIELDS: { [K in GameEvent["type"]]: string[] } = {
  tilePlaced: keys<EventOf<"tilePlaced">>({ q: true, r: true, tile: true, rotation: true, level: true }),
  placementRefused: keys<EventOf<"placementRefused">>({
    q: true,
    r: true,
    tile: true,
    rotation: true,
    level: true,
    reason: true,
    code: true,
  }),
  tileBulldozed: keys<EventOf<"tileBulldozed">>({ q: true, r: true, tile: true }),
  bulldozeRefused: keys<EventOf<"bulldozeRefused">>({ q: true, r: true, reason: true }),
  tileReplaced: keys<EventOf<"tileReplaced">>({
    q: true,
    r: true,
    tile: true,
    rotation: true,
    level: true,
    replaced: true,
  }),
  undone: keys<EventOf<"undone">>({}),
  redone: keys<EventOf<"redone">>({}),
  tileSelected: keys<EventOf<"tileSelected">>({ tile: true }),
  ghostRotated: keys<EventOf<"ghostRotated">>({ rotation: true, level: true, valid: true }),
  hoverChanged: keys<EventOf<"hoverChanged">>({ cell: true }),
  pinChanged: keys<EventOf<"pinChanged">>({ cell: true }),
  toolChanged: keys<EventOf<"toolChanged">>({ mode: true }),
  inventoryToggled: keys<EventOf<"inventoryToggled">>({ open: true }),
  photoModeToggled: keys<EventOf<"photoModeToggled">>({ on: true }),
  walkModeToggled: keys<EventOf<"walkModeToggled">>({ on: true }),
  actionRefused: keys<EventOf<"actionRefused">>({ action: true, reason: true }),
  riseStage: keys<EventOf<"riseStage">>({ q: true, r: true, tile: true, stage: true, skipped: true }),
  carPulledOut: keys<EventOf<"carPulledOut">>({ id: true, q: true, r: true, x: true, z: true }),
  carParked: keys<EventOf<"carParked">>({ id: true, q: true, r: true, x: true, z: true }),
  trainDeparted: keys<EventOf<"trainDeparted">>({ id: true, x: true, z: true }),
  trainAtLineEnd: keys<EventOf<"trainAtLineEnd">>({ id: true, x: true, z: true }),
  boatStroke: keys<EventOf<"boatStroke">>({ id: true, x: true, z: true }),
  sailFlap: keys<EventOf<"sailFlap">>({ id: true, x: true, z: true }),
  shipEngine: keys<EventOf<"shipEngine">>({ id: true, x: true, z: true }),
  shipHorn: keys<EventOf<"shipHorn">>({ id: true, x: true, z: true }),
  thunder: keys<EventOf<"thunder">>({ storm: true }),
  eruption: keys<EventOf<"eruption">>({ q: true, r: true, x: true, z: true, phase: true }),
  photoExported: keys<EventOf<"photoExported">>({ name: true, width: true, height: true }),
  photoExportFailed: keys<EventOf<"photoExportFailed">>({ name: true, reason: true }),
  saved: keys<EventOf<"saved">>({ tag: true, tiles: true, bytes: true }),
  loaded: keys<EventOf<"loaded">>({ tiles: true, version: true, settings: true }),
  loadRefused: keys<EventOf<"loadRefused">>({ code: true, reason: true, version: true }),
};

export const ENUMS = {
  tool: keys<Record<Tool, true>>({ place: true, bulldoze: true }),
  spin: keys<Record<Spin, true>>({ cw: true, ccw: true }),
  level_step: keys<Record<LevelStep, true>>({ up: true, down: true }),
  shape_step: keys<Record<ShapeStep, true>>({ next: true, prev: true }),
  toggle: keys<Record<ToggleTarget, true>>({ bulldoze: true, inventory: true, photo: true }),
  edge_status: keys<Record<EdgeStatus, true>>({ Compatible: true, Incompatible: true, Neutral: true }),
  flow_dir: keys<Record<FlowDir, true>>({ in: true, out: true }),
  refusal: [...REFUSAL_CODES],
  drive_exit: keys<Record<DriveExit, true>>({ left: true, straight: true, right: true }),
  car_paint: [...CAR_PAINTS],
  dof: keys<Record<Dof, true>>({ off: true, tilt: true, manual: true }),
  photo_filter: keys<Record<PhotoFilter, true>>({ normal: true, mono: true, sepia: true }),
  // Display order, not sorted: the schema lists the presets as the engine shows them.
  grade: [...GRADES],
  grass: [...GRASS],
  grass_distance: [...GRASS_DISTANCE],
  day_speed: keys<Record<DaySpeed, true>>({ off: true, min1: true, min5: true, min20: true }),
  season: keys<Record<Season, true>>({ spring: true, summer: true, autumn: true, winter: true }),
  season_length: keys<Record<SeasonLength, true>>({ min2: true, min5: true, min20: true }),
};

export const STATE_FIELDS = {
  frame_cap: keys<FrameCapState>({ fps: true, interval_ms: true, limiter: true, unfocused: true }),
  play: keys<PlayState>({
    tool: true,
    selected: true,
    rotation: true,
    inventory_open: true,
    photo_mode: true,
    walk_mode: true,
    tiles: true,
    frontier: true,
    slot_levels: true,
    mega_slots: true,
    hovered: true,
    pinned: true,
    hovered_kind: true,
    ghost: true,
    inventory: true,
    bulldoze: true,
    fits: true,
    can_undo: true,
    can_redo: true,
    last_result: true,
    recent_events: true,
    cars: true,
    parked_cars: true,
    car_cap: true,
    car_list: true,
    connected_destinations: true,
    spawn_rate_hz: true,
    trains: true,
    train_list: true,
    junctions: true,
    closed_crossings: true,
    zebras: true,
    tunnels: true,
    falls: true,
    rising: true,
    reduced_motion: true,
    focus: true,
    zoom: true,
    orbit: true,
    time_of_day: true,
    weather: true,
    volcanoes: true,
    folk: true,
  }),
  volcano: keys<VolcanoState>({ q: true, r: true, phase: true, t: true, next_in: true, held: true }),
  folk: keys<FolkState>({ people: true, homes: true, list: true }),
  folk_person: keys<FolkPerson>({
    cell: true,
    home: true,
    index: true,
    piece: true,
    pos: true,
    dir: true,
    speed: true,
    phase: true,
    stride: true,
    opacity: true,
  }),
  time_of_day: keys<TimeOfDayState>({ hour: true, auto: true, speed: true }),
  weather: keys<WeatherState>({
    cover: true,
    rain: true,
    snow: true,
    fog: true,
    storm: true,
    lightning: true,
    wetness: true,
    snow_lying: true,
  }),
  orbit: keys<OrbitPose>({ focus: true, yaw: true, pitch: true, distance: true }),
  ghost: keys<Ghost>({
    q: true,
    r: true,
    tile: true,
    rotation: true,
    level: true,
    valid: true,
    legal_rotations: true,
    edges: true,
    outer_edges: true,
    footprint: true,
    flow: true,
    waterfalls: true,
  }),
  mega_slot: keys<MegaSlot>({ q: true, r: true, tile: true, orientations: true }),
  orientation: keys<MegaSlot["orientations"][number]>({ rotation: true, level: true }),
  bulldoze: keys<BulldozeTarget>({ q: true, r: true, allowed: true, reason: true }),
  fits: keys<Fits>({ slot: true, needs: true, stopped: true, nearest: true, entries: true }),
  fits_entry: keys<FitsEntry>({ id: true, orientations: true, refusal: true, best: true }),
  last_result: keys<ActionResult>({ action: true, ok: true, cell: true, reason: true }),
  tile: keys<PlayTile>({ q: true, r: true, tile: true, rotation: true, level: true }),
  rising: keys<RisingTile>({ q: true, r: true, tile: true, stage: true, t: true }),
  cell: keys<Cell>({ q: true, r: true }),
  hovered_kind: keys<Record<HoveredKind, true>>({ tile: true, slot: true, empty: true }),
  photo: keys<PhotoState>({
    on: true,
    dof: true,
    focus: true,
    focus_row: true,
    focus_picks: true,
    focus_misses: true,
    focus_point: true,
    focus_hit: true,
    aperture: true,
    exposure: true,
    fov: true,
    roll: true,
    pause_agents: true,
    agents_paused: true,
    sim_ticks: true,
    exporting: true,
    max_texture: true,
    filter: true,
    filter_strength: true,
    vignette: true,
    vignette_softness: true,
    grain: true,
    aberration: true,
    fx_active: true,
  }),
  walk: keys<WalkState>({
    on: true,
    feet: true,
    eye: true,
    heading: true,
    pitch: true,
    ground: true,
    water_depth: true,
    cell: true,
    tile: true,
    blocked: true,
    blocked_by: true,
    moving: true,
    airborne: true,
    distance: true,
    step_left: true,
    pointer_lock: true,
    riding: true,
    vehicle: true,
    train: true,
    boards: true,
    boards_vehicle: true,
    boards_train: true,
    boards_boat: true,
    ride_refused: true,
    driving: true,
    boat: true,
    car_lost: true,
    car_paint: true,
    walk_speed: true,
    sprint_speed: true,
  }),
  driving: keys<DrivingState>({
    speed: true,
    reversing: true,
    turning: true,
    throttle: true,
    brake: true,
    getting_out: true,
    limit: true,
    road_end: true,
    in_tunnel: true,
    junctions: true,
    wish: true,
  }),
  boat: keys<SteeredBoat>({ kind: true, speed: true, ahead: true, turn: true, stop: true }),
  junction_ahead: keys<JunctionAhead>({ distance: true, exits: true, chosen: true, locked: true }),
  grade: keys<GradeState>({ name: true, default: true, presets: true }),
  grade_preset: keys<GradePreset>({ name: true, detail: true }),
  grass: keys<GrassState>({
    density: true,
    distance: true,
    status: true,
    groups: true,
    blades: true,
    triangles: true,
    instances: true,
    mesh_bytes: true,
    uploads: true,
    per_m2: true,
    thin: true,
    fade: true,
    build_radius: true,
    last_build_ms: true,
    last_frame_build_ms: true,
    last_swap_ms: true,
    tiles: true,
  }),
};
