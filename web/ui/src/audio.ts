// The thin Web Audio layer (PRD §8, D13): game events from the bridge fire the manifest's cues,
// per-tile ambience loops follow the camera focus mix, a global bed follows the biome mix in view,
// and the music playlist crossfades by mood. Nothing is fetched before the first pointer or key
// press in the play scenario: the AudioContext needs that gesture, and the initial download stays
// as it was. `hexWorld.audio.state()` reports what is playing, so tests can verify it without listening.
import {
  type Bus,
  type Cue,
  type Format,
  type Manifest,
  busOf,
  eventCues,
  pickFormat,
  planDecode,
  playable,
} from "./audio-cues.ts";
import {
  type Biome,
  BED_CUE,
  type BellRequest,
  type BellState,
  bellIdle,
  bellStep,
  BOAT_CUES,
  BOAT_EVENT_KIND,
  type BoatEvent,
  type BoatPlay,
  type BoatState,
  type BoatVoice,
  boatIdle,
  boatStep,
  STEP_CUE,
  type StepState,
  stepIdle,
  stepStep,
  type Walker,
  CAR_CUES,
  CAR_EVENT_KIND,
  type Candidate,
  type CarKind,
  type CarPlay,
  type CarRequest,
  type CarState,
  type CarVoice,
  carIdle,
  carInRange,
  carStep,
  EMITTER_CUE,
  type Mix,
  type MusicState,
  ONE_SHOTS,
  OWNER_PENDING_POOLS,
  type OneShotGate,
  type OneShotState,
  type OneShotTile,
  type PlacedTile,
  type View,
  bedGains,
  biomeMix,
  biomeOf,
  emitterCues,
  cellWorld,
  emitterGain,
  fallEmitters,
  emptyMix,
  MUSIC_OPTS,
  musicGains,
  musicIdle,
  musicPin,
  musicStep,
  nightMix,
  nearestOneShotTile,
  oneShotDefs,
  oneShotGate,
  oneShotIdle,
  oneShotStep,
  pickEmitters,
  pickOneShotTile,
  poolGate,
  rainNow,
  windScale,
  rainStep,
  PLACE_SLOSH,
  PLACE_STINGER,
  pickVariant,
  placementPool,
  placementStinger,
  STINGER_FAMILIES,
  type StingerFamily,
  resolveOneShot,
  SHOP_BELL,
  TITLE_CUE,
  type TitlePhase,
  titleAfter,
  titleStep,
  THUNDER,
  type ThunderState,
  thunderIdle,
  thunderStep,
  TRAIN_CUES,
  type TrainKind,
  type TrainPlay,
  type TrainRequest,
  type TrainState,
  type TrainVoice,
  trainIdle,
  trainInRange,
  trainStep,
  VOLCANO_BUS,
  VOLCANO_CUES,
  type VolcanoState,
  volcanoIdle,
  volcanoStep,
} from "./audio-mix.ts";
import type { CarInfo, GameEvent, PlayState, State, TrainInfo } from "./bridge.ts";
import schema from "./bridge-schema.json" with { type: "json" };
import { versioned } from "./versioned.ts";

const BASE = "assets/audio/";
const STORE_KEY = "hexWorld.audio";
/** cues.json `sampleRate`: the context runs at the mastering rate, so loop points stay sample-exact. */
const SAMPLE_RATE = 48_000;
const UPDATE_MS = 100;
/** Smoothing time constant for gain moves, seconds. */
const GLIDE = 0.12;
const VOICES_PER_CUE = 3;
const SAME_CUE_GAP_S = 0.05;
const MAX_INSTANCES = 4;
/** The thunk waits for the tile to settle (D15); this long without a settle, it plays anyway. */
const SETTLE_TIMEOUT_S = 4;
/** One-shots that wait for a later `riseStage` at their cell instead of playing on the event. */
const WAIT_FOR_STAGE: Record<string, string> = { "place-thunk": "settled" };
const RADIUS: number = schema.catalog.hex_radius;
const BIOME_OF = new Map<string, Biome>(schema.catalog.tiles.map((t) => [t.id, biomeOf(t.id, t.edges)]));
const CUES_OF = new Map<string, string[]>(schema.catalog.tiles.map((t) => [t.id, emitterCues(t.id, t.edges)]));
/** Per tile def, the extra pool its placement plays with the thunk: the slosh for water tiles. */
const PLACE_POOL_OF = new Map(schema.catalog.tiles.map((t) => [t.id, placementPool(t.edges)]));
/** Per tile def, its family's placement stinger cue, played with the thunk as the tile settles. */
const STINGER_OF = new Map(schema.catalog.tiles.map((t) => [t.id, placementStinger(t.id, t.edges)]));
/** Per one-shot row, the tile defs it may play at. */
const ONE_SHOT_DEFS = new Map(ONE_SHOTS.map((row) => [row.name, oneShotDefs(row, schema.catalog.tiles)]));

export interface Volumes {
  master: number;
  music: number;
  ambience: number;
  effects: number;
  interface: number;
}
type VolumeKey = keyof Volumes;

/** The Legend Settings → Audio defaults (design/ui/legend/settings.html). */
const DEFAULTS: Volumes = { master: 0.8, music: 0.55, ambience: 0.1, effects: 0.75, interface: 0.5 };

interface Settings {
  muted: boolean;
  volumes: Volumes;
}

function loadSettings(): Settings {
  const s: Settings = { muted: false, volumes: { ...DEFAULTS } };
  try {
    const raw = JSON.parse(localStorage.getItem(STORE_KEY) ?? "null") as Partial<Settings> | null;
    if (raw && typeof raw === "object") {
      s.muted = raw.muted === true;
      for (const k of Object.keys(DEFAULTS) as VolumeKey[]) {
        const v = raw.volumes?.[k];
        if (typeof v === "number" && v >= 0 && v <= 1) s.volumes[k] = v;
      }
    }
  } catch {
    /* No storage (private window, blocked site data): the defaults hold for this visit. */
  }
  return s;
}

function saveSettings(s: Settings): void {
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify(s));
  } catch {
    /* Storage refused: the setting holds until the page closes. */
  }
}

interface Fired {
  id: string;
  event: string;
  t: number;
}

interface Voice {
  cue: string;
  src: AudioBufferSourceNode;
  gain: GainNode;
  pan: PannerNode | null;
  q: number;
  r: number;
  level: number;
}

/** The level an analyser hears now. */
function rmsOf(a: AnalyserNode): number {
  const buf = new Float32Array(a.fftSize);
  a.getFloatTimeDomainData(buf);
  let s = 0;
  for (const x of buf) s += x * x;
  return Math.sqrt(s / buf.length);
}

interface Track {
  el: HTMLAudioElement;
  gain: GainNode;
  level: number;
  /** The day and night mixes' gains, for a cue that carries both. */
  mixes: { day: GainNode; night: GainNode; heard: { day: AnalyserNode; night: AnalyserNode } } | null;
}

interface Pending {
  id: string;
  event: string;
  q: number;
  r: number;
  deadline: number;
  /** Sinks at the cell to let pass: a replace sinks the old tile before the new one settles. */
  skipSinks: number;
  /** A water tile's slosh variant, played with the thunk as the tile settles. */
  slosh: string | null;
  /** The placed tile's family stinger, played with the thunk as the tile settles. */
  stinger: string | null;
}

export interface AudioDebug {
  context: AudioContextState | "none";
  sampleRate: number | null;
  currentTime: number;
  format: Format | null;
  loading: "idle" | "manifest" | "cues" | "done" | "failed";
  error: string | null;
  muted: boolean;
  volumes: Volumes;
  masterGain: number;
  cues: {
    loaded: string[];
    /** Decoded length in sample frames per loaded cue: a loop must decode to its manifest `endSample`. */
    frames: Record<string, number>;
    streams: string[];
    failed: { id: string; reason: string }[];
    skipped: { id: string; reason: string }[];
  };
  decodedBytes: number;
  decodedBudgetBytes: number | null;
  eventCues: Record<string, string[]>;
  emitters: { cue: string; q: number; r: number; gain: number; voiced: boolean }[];
  /** The voiced waterfall loops at their pools (`fallEmitters` in audio-mix.ts). */
  falls: { x: number; z: number; gain: number }[];
  missingEmitters: string[];
  bed: { cue: string; gain: number }[];
  mix: Mix;
  view: { focus: [number, number, number]; zoom: number } | null;
  music: {
    tracks: number;
    current: string | null;
    previous: string | null;
    /** Per streamed track: its playlist gain, and whether its media element plays and where it is (seconds). */
    /** `night`: how far a track with a night mix has moved to it, and the level measured on each mix; null without one. */
    gains: {
      id: string;
      gain: number;
      paused: boolean;
      time: number;
      night: { gain: number; dayRms: number; nightRms: number } | null;
    }[];
    /** The title cue's phase, for a New world or a first visit (`TitlePhase` in audio-mix.ts). */
    title: TitlePhase;
  };
  lastCue: Fired | null;
  fired: number;
  recent: Fired[];
  outputRms: number;
  /** The occasional meadow-bees one-shot: schedule, last play and why the last due swarm was skipped. */
  bees: {
    cue: string;
    nextAt: number | null;
    lastAt: number | null;
    lastTile: { q: number; r: number } | null;
    plays: number;
    gatedBy: OneShotGate;
    flowerTiles: number;
  };
  /** Every occasional one-shot row by name: its pool's variants, schedule, last play and matching tiles in play. */
  oneShots: Record<string, OneShotState & { pool: string; variants: string[]; tiles: number }>;
  /**
   * Car cues: the voices sounding, trip events waiting for a voice, plays so far, the last variant per pool, why
   * the last cue was held back, driving cars in range of the focus, each pool's variants, and the latest plays
   * (`event` is carPulledOut, carParked or carDriving).
   */
  cars: {
    voices: CarVoice[];
    pending: number;
    plays: number;
    lastCue: Record<string, string>;
    gatedBy: CarState["gatedBy"];
    inRange: number;
    pools: Record<string, string[]>;
    recent: { id: string; event: string; car: number; t: number; gain: number; rate: number }[];
  };
  /**
   * Train cues: the voices sounding, departures waiting for a whistle, plays so far, the last variant per pool,
   * why the last cue was held back, moving trains in range of the focus, each pool's variants, and the latest
   * plays (`event` is trainDeparted for a whistle, trainAtLineEnd for a clunk, trainMoving for a chuff).
   */
  trains: {
    voices: TrainVoice[];
    pending: number;
    plays: number;
    lastCue: Record<string, string>;
    gatedBy: TrainState["gatedBy"];
    inRange: number;
    pools: Record<string, string[]>;
    recent: { id: string; event: string; train: number; t: number; gain: number }[];
  };
  /**
   * The shop bell a car's park at a bakery rings: its pool's variants, parks waiting for their bell, plays (on
   * demand too), the last variant and spot, and why the last due bell was dropped. `shops` counts bakeries in play.
   */
  shopBell: Omit<BellState, "pending"> & { pool: string; variants: string[]; pending: number; shops: number };
  /**
   * Boat cues: the voices sounding (oars capped at BOAT_OAR_VOICES), plays and drops so far, the last variant per
   * pool, why the last event was dropped, each pool's variants, and the latest plays (`event` is boatStroke,
   * sailFlap or shipEngine).
   */
  boats: {
    voices: BoatVoice[];
    plays: number;
    dropped: number;
    lastCue: Record<string, string>;
    gatedBy: BoatState["gatedBy"];
    pools: Record<string, string[]>;
    recent: { id: string; event: string; boat: number; t: number; gain: number; rate: number }[];
  };
  /**
   * The townspeople's footsteps: steps scheduled so far, why none is due, the pool's variants, and the latest
   * steps (`t` is the audio time the foot lands).
   */
  steps: {
    plays: number;
    gatedBy: StepState["gatedBy"];
    pool: string;
    variants: string[];
    recent: { id: string; walker: string; t: number; gain: number; rate: number }[];
  };
  /** The water slosh a placed water tile plays with the thunk: its pool's variants, plays and the last variant. */
  placeSlosh: { pool: string; variants: string[]; plays: number; lastCue: string | null };
  /**
   * Weather audio (P5): `rain` is the rain falling now (`rainNow` of `play.weather`), which drives the
   * `rain-patter` row in `oneShots`; `thunder` is the roll each `thunder` event plays at the flash: its pool's
   * variants, events received, plays, the last variant, audio time and storm, and why the last event was dropped
   * (`owner-pending` until the owner approves the pool by ear). `ownerPending` lists the pools held for that.
   */
  weather: {
    rain: number;
    ownerPending: string[];
    thunder: ThunderState & { pool: string; variants: string[] };
  };
  /**
   * The volcano's rumble, burst and hiss, one per `eruption` event: events received, plays, the last cue, its audio
   * time, cell and gain, why the last one was dropped, and each pool's variants.
   */
  volcano: VolcanoState & { pools: Record<string, string[]> };
  /**
   * The per-family placement stinger played with the thunk: its level as a share of the thunk's, each family's
   * cue and whether it decoded, plays so far, and the last stinger's cue, family, cell and audio time.
   */
  placeStinger: {
    level: number;
    cues: Record<StingerFamily, { cue: string; loaded: boolean }>;
    plays: number;
    lastCue: string | null;
    lastFamily: StingerFamily | null;
    lastTile: { q: number; r: number } | null;
    lastAt: number | null;
  };
}

/** What `audio.play(name)` did: the variant played and where, or why nothing played. */
export type PlayResult =
  | { played: string; pool: string; at: { q: number; r: number } | null }
  | { played: null; reason: "muted" | "not-loaded" | "unknown-cue" | "no-context" };

export interface AudioApi {
  state(): AudioDebug;
  setMuted(on: boolean): void;
  /** Sets a bus level (0–1); master when `bus` is omitted. */
  setVolume(v: number, bus?: VolumeKey): void;
  /** Plays a one-shot pool, row or single cue now, at the matching tile nearest the focus when there is one. */
  play(name: string): PlayResult;
}

const round = (v: number, n = 4): number => Math.round(v * 10 ** n) / 10 ** n;
const key = (q: number, r: number): string => `${q},${r}`;

export class GameAudio {
  private ctx: AudioContext | null = null;
  private master: GainNode | null = null;
  private analyser: AnalyserNode | null = null;
  private buses = new Map<Bus, GainNode>();
  private settings = loadSettings();
  private active = false;
  private loading: AudioDebug["loading"] = "idle";
  private error: string | null = null;
  private format: Format | null = null;
  private manifest: Manifest | null = null;
  private cues = new Map<string, Cue>();
  private buffers = new Map<string, AudioBuffer>();
  private streams: Cue[] = [];
  private failed: { id: string; reason: string }[] = [];
  private skipped: { id: string; reason: string }[] = [];
  private decoded = 0;
  private byEvent = new Map<string, string[]>();
  private emitters = new Map<string, Voice>();
  private candidates: Candidate[] = [];
  /** The waterfall loops, keyed by their pool's position. */
  private falls = new Map<string, Voice>();
  private oneShots = new Map<string, OneShotState>(ONE_SHOTS.map((row) => [row.name, oneShotIdle()]));
  /** Per row, its pool's variants from the manifest, in manifest order. */
  private variants = new Map<string, string[]>();
  /** Per row, the matching tiles in play at the last update. */
  private oneShotTiles = new Map<string, OneShotTile[]>();
  private beds = new Map<string, Voice>();
  private bedLevels = new Map<string, number>();
  private tracks = new Map<string, Track>();
  private music: MusicState = musicIdle();
  private title: TitlePhase = "off";
  private mix: Mix = emptyMix();
  private view: View | null = null;
  private instances = new Map<string, AudioBufferSourceNode[]>();
  private pending = new Map<string, Pending>();
  private cars: CarState = carIdle();
  /** Trip events drained since the last update. */
  private carEvents: CarRequest[] = [];
  /** Per car pool, its variants from the manifest, in manifest order. */
  private carPools = new Map<string, string[]>();
  /** The sounding car voice per car: its follow gain and panner, which a pass-by moves with its car. */
  private carNodes = new Map<number, { follow: GainNode; pan: PannerNode; kind: CarKind }>();
  private carRecent: AudioDebug["cars"]["recent"] = [];
  private carsInRange = 0;
  private trains: TrainState = trainIdle();
  /** Departures drained since the last update. */
  private trainEvents: TrainRequest[] = [];
  /** Per train pool, its variants from the manifest, in manifest order. */
  private trainPools = new Map<string, string[]>();
  /** The sounding train voices by `train:kind`: a chuff's follow gain and panner move with its train. */
  private trainNodes = new Map<string, { follow: GainNode; pan: PannerNode; kind: TrainKind; train: number }>();
  private trainRecent: AudioDebug["trains"]["recent"] = [];
  private trainsInRange = 0;
  private boats: BoatState = boatIdle();
  /** Oar strokes and sail flaps drained since the last update. */
  private boatEvents: BoatEvent[] = [];
  /** Per boat pool, its variants from the manifest, in manifest order. */
  private boatPools = new Map<string, string[]>();
  private boatRecent: AudioDebug["boats"]["recent"] = [];
  private steps: StepState = stepIdle();
  private stepVariants: string[] = [];
  private stepRecent: AudioDebug["steps"]["recent"] = [];
  private bell: BellState = bellIdle();
  private thunder: ThunderState = thunderIdle();
  /** The thunder pool's variants from the manifest, in manifest order. */
  private thunderVariants: string[] = [];
  private volcano: VolcanoState = volcanoIdle();
  /** Per volcano pool, its variants from the manifest, in manifest order. */
  private volcanoPools = new Map<string, string[]>();
  /** The rain falling now (`rainNow` of `play.weather`), read each update. */
  private rain = 0;
  /** How far the music has moved to its night mix (`nightMix` of the hour), read each update. */
  private night = 0;
  /** The live wind over the leaves (`windScale` of `state().season`), read each update. */
  private wind = windScale(1);
  /** Parks drained since the last update, for the shop bell. */
  private parks: Omit<BellRequest, "dueAt">[] = [];
  /** The shop-bell pool's variants from the manifest, in manifest order. */
  private bellVariants: string[] = [];
  /** The place-slosh pool's variants, and its plays and last variant. */
  private sloshVariants: string[] = [];
  private slosh = { plays: 0, lastCue: null as string | null };
  /** The slosh last picked, at the event: several placements can wait for their settle at once. */
  private sloshPicked: string | null = null;
  private stinger = {
    plays: 0,
    lastCue: null as string | null,
    lastFamily: null as StingerFamily | null,
    lastTile: null as { q: number; r: number } | null,
    lastAt: null as number | null,
  };
  /** Shop tiles in play at the last update, by cell key. */
  private shops = new Map<string, OneShotTile>();
  private recent: Fired[] = [];
  private fired = 0;
  private lastAt = 0;

  /**
   * A world came on screen (persistence's `shown`): `fresh` when the player's New world made it, or a first
   * visit's start world. A fresh world arms the title from its start (a first visit's plays from the first
   * gesture, which starts the audio); any other world ends a title still playing.
   */
  worldShown(fresh: boolean): void {
    this.title = titleStep(this.title, { kind: "world", fresh });
    const tr = this.tracks.get(TITLE_CUE);
    if (fresh && tr) tr.el.currentTime = 0;
  }

  /** Unlocks on the first pointer or key press. Install before the HUD's own capture listeners. */
  listen(): void {
    const unlock = () => this.unlock();
    addEventListener("pointerdown", unlock, { capture: true, passive: true });
    addEventListener("keydown", unlock, { capture: true, passive: true });
  }

  api(): AudioApi {
    return {
      state: () => this.debug(),
      setMuted: (on) => this.setMuted(on),
      setVolume: (v, bus) => this.setVolume(v, bus),
      play: (name) => this.playNamed(name),
    };
  }

  // The context is created and resumed synchronously inside the gesture (Safari needs that).
  private unlock(): void {
    if (!this.active) return;
    if (!this.ctx) {
      try {
        this.ctx = new AudioContext({ sampleRate: SAMPLE_RATE, latencyHint: "interactive" });
      } catch {
        try {
          this.ctx = new AudioContext();
        } catch {
          this.error = "Web Audio is unavailable";
          this.active = false;
          return;
        }
      }
      this.graph(this.ctx);
    }
    if (this.ctx.state !== "running") this.ctx.resume().catch(() => {});
    if (this.loading === "idle") void this.load(this.ctx);
  }

  private graph(ctx: AudioContext): void {
    this.master = ctx.createGain();
    this.master.gain.value = this.settings.muted ? 0 : this.settings.volumes.master;
    // A safety limiter on the sum; loudness comes from mastering and the bus levels, not from here.
    const limiter = ctx.createDynamicsCompressor();
    limiter.threshold.value = -3;
    limiter.knee.value = 3;
    limiter.ratio.value = 20;
    limiter.attack.value = 0.002;
    limiter.release.value = 0.2;
    this.analyser = ctx.createAnalyser();
    this.analyser.fftSize = 2048;
    this.master.connect(limiter).connect(this.analyser).connect(ctx.destination);
    for (const b of ["music", "ambience", "effects", "interface"] as const) {
      const g = ctx.createGain();
      g.gain.value = this.settings.volumes[b];
      g.connect(this.master);
      this.buses.set(b, g);
    }
  }

  private async load(ctx: AudioContext): Promise<void> {
    this.loading = "manifest";
    try {
      const res = await fetch(versioned(`${BASE}manifest.json`));
      if (!res.ok) throw new Error(`manifest HTTP ${res.status}`);
      const m = (await res.json()) as Manifest;
      this.manifest = m;
      for (const row of ONE_SHOTS) this.variants.set(row.name, resolveOneShot(row.pool, m.cues)?.variants ?? []);
      for (const { pool } of Object.values(CAR_CUES))
        this.carPools.set(pool, resolveOneShot(pool, m.cues, [])?.variants ?? []);
      for (const { pool } of Object.values(TRAIN_CUES))
        this.trainPools.set(pool, resolveOneShot(pool, m.cues, [])?.variants ?? []);
      for (const { pool } of Object.values(BOAT_CUES))
        this.boatPools.set(pool, resolveOneShot(pool, m.cues, [])?.variants ?? []);
      this.stepVariants = resolveOneShot(STEP_CUE.pool, m.cues, [])?.variants ?? [];
      this.bellVariants = resolveOneShot(SHOP_BELL.pool, m.cues, [])?.variants ?? [];
      this.sloshVariants = resolveOneShot(PLACE_SLOSH.pool, m.cues, [])?.variants ?? [];
      this.thunderVariants = resolveOneShot(THUNDER.pool, m.cues, [])?.variants ?? [];
      for (const { pool } of Object.values(VOLCANO_CUES))
        this.volcanoPools.set(pool, resolveOneShot(pool, m.cues, [])?.variants ?? []);
      const probe = document.createElement("audio");
      this.format = pickFormat(m.formats, (mime) => probe.canPlayType(mime));
      if (!this.format) throw new Error("no playable audio format");
      const cues = playable(m.cues, this.format);
      for (const c of cues) this.cues.set(c.id, c);
      this.byEvent = eventCues(cues);
      this.streams = cues.filter((c) => c.playback === "stream");
      const plan = planDecode(cues, m.decodedBudgetBytes, m.sampleRate, ctx.sampleRate);
      this.skipped = plan.skipped;
      this.loading = "cues";
      // Two at a time, in plan order: the interface and placement one-shots land first.
      const queue = [...plan.load];
      const worker = async () => {
        for (let c = queue.shift(); c; c = queue.shift()) await this.decode(ctx, c);
      };
      await Promise.all([worker(), worker()]);
      this.loading = "done";
    } catch (e) {
      this.loading = "failed";
      this.error = String((e as Error)?.message ?? e);
    }
  }

  private async decode(ctx: AudioContext, c: Cue): Promise<void> {
    const file = this.format && c.files?.[this.format];
    if (!file) return;
    try {
      const res = await fetch(versioned(BASE + file.path));
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      const buf = await ctx.decodeAudioData(await res.arrayBuffer());
      const bytes = buf.length * buf.numberOfChannels * 4;
      const budget = this.manifest?.decodedBudgetBytes ?? Number.POSITIVE_INFINITY;
      if (this.decoded + bytes > budget) {
        this.skipped.push({ id: c.id, reason: `decoded budget: ${this.decoded + bytes} B > ${budget} B` });
        return;
      }
      this.decoded += bytes;
      this.buffers.set(c.id, buf);
    } catch (e) {
      this.failed.push({ id: c.id, reason: String((e as Error)?.message ?? e) });
    }
  }

  // ---------- Controls ----------
  private setMuted(on: boolean): void {
    this.settings.muted = on;
    saveSettings(this.settings);
    this.applyMaster();
  }

  private setVolume(v: number, bus: VolumeKey = "master"): void {
    if (!Number.isFinite(v) || !(bus in DEFAULTS)) return;
    this.settings.volumes[bus] = Math.min(1, Math.max(0, v));
    saveSettings(this.settings);
    if (bus === "master") this.applyMaster();
    else if (this.ctx) this.glide(this.buses.get(bus)?.gain, this.settings.volumes[bus], 0.03);
  }

  private applyMaster(): void {
    if (this.ctx) this.glide(this.master?.gain, this.settings.muted ? 0 : this.settings.volumes.master, 0.03);
  }

  /** Moves a gain towards `v` from wherever it is now, so a change never clicks. */
  private glide(p: AudioParam | undefined, v: number, tau = GLIDE): void {
    if (!p || !this.ctx) return;
    const t = this.ctx.currentTime;
    if (typeof p.cancelAndHoldAtTime === "function") p.cancelAndHoldAtTime(t);
    else {
      const now = p.value;
      p.cancelScheduledValues(t);
      p.setValueAtTime(now, t);
    }
    p.setTargetAtTime(v, t, tau);
  }

  // ---------- Events ----------
  onEvents(batch: readonly GameEvent[]): void {
    // The first tiles release the title even before the context runs, so a placement made while the
    // cues load never leaves it armed. One placed before the title started (`early`) still lets it start.
    if (batch.some((e) => e.type === "tilePlaced" || e.type === "tileReplaced"))
      this.title = titleStep(this.title, { kind: "placed", playing: this.music.current === TITLE_CUE });
    const ctx = this.ctx;
    if (ctx?.state !== "running" || !this.active) return;
    for (const e of batch) {
      if (e.type === "riseStage") {
        this.onRise(e.q, e.r, e.stage);
        continue;
      }
      // Each trip event names one pool (CAR_CUES), never every variant its manifest cues list.
      if (e.type === "carPulledOut" || e.type === "carParked") {
        this.carEvents.push({ car: e.id, kind: CAR_EVENT_KIND[e.type]!, x: e.x, z: e.z, at: ctx.currentTime });
        if (e.type === "carParked") this.parks.push({ q: e.q, r: e.r, x: e.x, z: e.z });
        continue;
      }
      if (e.type === "trainDeparted") {
        this.trainEvents.push({ train: e.id, x: e.x, z: e.z, at: ctx.currentTime });
        continue;
      }
      // One pick from the buffer-clunk pool (TRAIN_CUES), never every variant the manifest lists for the event.
      if (e.type === "trainAtLineEnd") {
        this.trainEvents.push({ train: e.id, x: e.x, z: e.z, at: ctx.currentTime, kind: "clunk" });
        continue;
      }
      if (e.type === "boatStroke" || e.type === "sailFlap" || e.type === "shipEngine" || e.type === "shipHorn") {
        this.boatEvents.push({ boat: e.id, kind: BOAT_EVENT_KIND[e.type]!, x: e.x, z: e.z });
        continue;
      }
      // One thunder roll per lightning pulse, at the flash (PQ-D O1), never every variant at once.
      if (e.type === "thunder") {
        this.onThunder(ctx, e.storm);
        continue;
      }
      if (e.type === "eruption") {
        this.onEruption(ctx, e);
        continue;
      }
      const at = "q" in e && "r" in e ? { q: e.q, r: e.r } : null;
      for (const id of this.byEvent.get(e.type) ?? []) {
        const wait = WAIT_FOR_STAGE[id];
        if (wait && at) {
          this.pending.set(key(at.q, at.r), {
            id,
            event: e.type,
            q: at.q,
            r: at.r,
            deadline: ctx.currentTime + SETTLE_TIMEOUT_S,
            skipSinks: e.type === "tileReplaced" ? 1 : 0,
            slosh: "tile" in e && PLACE_POOL_OF.get(e.tile) ? this.pickSlosh() : null,
            stinger: "tile" in e ? (STINGER_OF.get(e.tile) ?? null) : null,
          });
          continue;
        }
        // Redo shares the undo cue, pitched up a little (assets-source/audio/README.md).
        this.play(id, e.type, at, e.type === "redone" ? 1.12 : 1);
      }
    }
  }

  private onThunder(ctx: AudioContext, storm: number): void {
    const { muted, volumes } = this.settings;
    const variants = this.thunderVariants.filter((id) => this.buffers.has(id));
    const gate = poolGate(
      THUNDER.pool,
      oneShotGate({ muted, master: volumes.master, ambience: volumes.ambience, loaded: variants.length > 0 }),
    );
    const step = thunderStep(this.thunder, ctx.currentTime, storm, gate, variants, Math.random);
    this.thunder = step.state;
    if (step.play) this.play(step.play.cue, "thunder", null, 1, step.play.gain, false);
  }

  /** An eruption's phase sounds at the vent as it starts. */
  private onEruption(ctx: AudioContext, e: Extract<GameEvent, { type: "eruption" }>): void {
    if (!this.view) return;
    const { muted, volumes } = this.settings;
    const gate: OneShotGate = muted || volumes.master <= 0 ? "muted" : null;
    const loaded = (pool: string) => (this.volcanoPools.get(pool) ?? []).filter((id) => this.buffers.has(id));
    const step = volcanoStep(this.volcano, ctx.currentTime, e, this.view, gate, loaded, Math.random);
    this.volcano = step.state;
    if (step.play) this.playAt(step.play.cue, step.play.x, step.play.z, step.play.gain, 1, VOLCANO_BUS);
  }

  private onRise(q: number, r: number, stage: string): void {
    const p = this.pending.get(key(q, r));
    if (!p) return;
    if (stage === "sink") {
      if (p.skipSinks > 0) p.skipSinks--;
      else this.pending.delete(key(q, r));
    } else if (stage === WAIT_FOR_STAGE[p.id]) {
      this.pending.delete(key(q, r));
      this.settle(p);
    }
  }

  /** A decoded slosh variant, never the last one twice in a row; null before the pool decodes. */
  private pickSlosh(): string | null {
    const ids = this.sloshVariants.filter((id) => this.buffers.has(id));
    const id = pickVariant(ids, this.sloshPicked, Math.random);
    if (id) this.sloshPicked = id;
    return id;
  }

  /** The held thunk, with the tile family's stinger and a water tile's slosh under it at shares of its level. */
  private settle(p: Pending): void {
    this.play(p.id, p.event, p, 1);
    const level = this.view ? this.placementLevel(p.q, p.r, this.view) : 1;
    if (p.stinger && this.buffers.has(p.stinger) && this.ctx) {
      this.play(p.stinger, p.event, p, 1, level * PLACE_STINGER.level, false);
      const family = STINGER_FAMILIES.find((f) => PLACE_STINGER.cue(f) === p.stinger) ?? null;
      this.stinger = {
        plays: this.stinger.plays + 1,
        lastCue: p.stinger,
        lastFamily: family,
        lastTile: { q: p.q, r: p.r },
        lastAt: this.ctx.currentTime,
      };
    }
    if (!p.slosh) return;
    this.play(p.slosh, p.event, p, 1, level * PLACE_SLOSH.level, false);
    this.slosh = { plays: this.slosh.plays + 1, lastCue: p.slosh };
  }

  private play(
    id: string,
    event: string,
    at: { q: number; r: number } | null,
    rate: number,
    gain?: number,
    record = true,
  ): void {
    const ctx = this.ctx;
    const buf = this.buffers.get(id);
    const cue = this.cues.get(id);
    if (!ctx || !buf || !cue) return;
    const t = ctx.currentTime;
    const last = this.recent.findLast((f) => f.id === id);
    if (last && t - last.t < SAME_CUE_GAP_S) return;
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.playbackRate.value = rate;
    const g = ctx.createGain();
    // Short attack and release, so a buffer that starts or ends off zero never clicks.
    const dur = buf.duration / rate;
    const level = gain ?? (at && this.view ? this.placementLevel(at.q, at.r, this.view) : 1);
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(level, t + 0.005);
    g.gain.setValueAtTime(level, Math.max(t + 0.005, t + dur - 0.012));
    g.gain.linearRampToValueAtTime(0, t + dur);
    let out: AudioNode = g;
    if (at && this.view) {
      const pan = this.panner(ctx, at.q, at.r);
      g.connect(pan);
      out = pan;
    }
    out.connect(this.buses.get(busOf(cue))!);
    src.connect(g);
    src.start(t);
    const live = (this.instances.get(id) ?? []).filter((s) => s !== src);
    live.push(src);
    if (live.length > MAX_INSTANCES) live.shift()?.stop();
    this.instances.set(id, live);
    src.onended = () => {
      g.disconnect();
      out.disconnect();
      this.instances.set(
        id,
        (this.instances.get(id) ?? []).filter((s) => s !== src),
      );
    };
    if (!record) return;
    const f = { id, event, t };
    this.recent.push(f);
    if (this.recent.length > 16) this.recent.shift();
    this.fired++;
  }

  /** Placement one-shots attenuate with distance but stay audible as feedback. */
  private placementLevel(q: number, r: number, v: View): number {
    const [x, z] = cellWorld(q, r, RADIUS);
    const d = Math.hypot(x - v.camera[0], v.camera[1], z - v.camera[2]);
    return 0.4 + 0.6 * Math.min(1, 40 / Math.max(d, 40));
  }

  private panner(ctx: AudioContext, q: number, r: number): PannerNode {
    const [x, z] = cellWorld(q, r, RADIUS);
    return this.pannerAt(ctx, x, z);
  }

  private pannerAt(ctx: AudioContext, x: number, z: number): PannerNode {
    // Panning only: the distance and focus gain is computed in audio-mix.ts and applied before this.
    return new PannerNode(ctx, {
      panningModel: "HRTF",
      distanceModel: "inverse",
      refDistance: 1,
      rolloffFactor: 0,
      positionX: x,
      positionY: 0,
      positionZ: z,
    });
  }

  // ---------- Frame ----------
  /** Called every HUD frame; the mix itself updates ten times a second. */
  update(play: PlayState | null, state: State): void {
    const wasActive = this.active;
    this.active = !!play;
    if (!play) {
      if (wasActive) this.silence();
      return;
    }
    const ctx = this.ctx;
    if (ctx?.state !== "running" || this.loading === "idle") return;
    const now = performance.now();
    if (now - this.lastAt < UPDATE_MS) return;
    this.lastAt = now;
    const cam = state.camera;
    if (!cam || !play.focus || play.zoom == null) return;
    const v: View = { camera: cam.pos, focus: play.focus, zoom: play.zoom, radius: RADIUS };
    this.view = v;
    this.rain = rainNow(play.weather);
    this.night = nightMix(play.time_of_day.hour);
    this.wind = windScale(state.season?.wind, state.season?.name === "winter");
    this.listener(ctx, cam.pos, cam.forward);

    const placed: PlacedTile[] = [];
    const oneShotTiles = new Map<string, OneShotTile[]>(ONE_SHOTS.map((row) => [row.name, []]));
    const cands: Candidate[] = [];
    this.shops.clear();
    for (const t of play.tiles) {
      const [x, z] = cellWorld(t.q, t.r, RADIUS);
      const biome = BIOME_OF.get(t.tile) ?? "meadow";
      placed.push({ x, z, biome });
      if (t.tile === SHOP_BELL.tile) this.shops.set(key(t.q, t.r), { q: t.q, r: t.r, x, z });
      for (const row of ONE_SHOTS)
        if (ONE_SHOT_DEFS.get(row.name)?.has(t.tile)) oneShotTiles.get(row.name)!.push({ q: t.q, r: t.r, x, z });
      for (const cue of CUES_OF.get(t.tile) ?? [])
        if (this.buffers.has(cue)) cands.push({ key: `${cue}@${key(t.q, t.r)}`, cue, gain: emitterGain(x, z, v) });
    }
    this.candidates = cands;
    this.mix = biomeMix(placed, v);
    this.updateEmitters(ctx, cands);
    this.updateFalls(ctx, fallEmitters(play.falls ?? [], v));
    this.updateBeds(ctx);
    this.updateMusic(ctx, play.photo_mode);
    this.oneShotTiles = oneShotTiles;
    this.updateOneShots(ctx, v);
    this.updateCars(ctx, v, play.car_list, state.photo?.agents_paused === true);
    this.updateTrains(ctx, v, play.train_list, state.photo?.agents_paused === true);
    this.updateBoats(ctx, v);
    this.updateSteps(ctx, v, state.photo?.agents_paused ? [] : (play.folk?.list ?? []));
    this.updateBell(ctx, v);
    for (const [k, p] of this.pending)
      if (ctx.currentTime > p.deadline) {
        this.pending.delete(k);
        this.settle(p);
      }
  }

  private listener(ctx: AudioContext, pos: readonly number[], fwd: readonly number[]): void {
    const l = ctx.listener;
    const [fx = 0, fy = -1, fz = 0] = fwd;
    // Up is world up made perpendicular to forward; straight down, the screen's up is -z.
    let [ux, uy, uz] = [-fy * fx, 1 - fy * fy, -fy * fz];
    const n = Math.hypot(ux, uy, uz);
    if (n < 1e-3) [ux, uy, uz] = [0, 0, -1];
    else [ux, uy, uz] = [ux / n, uy / n, uz / n];
    const vals = [pos[0] ?? 0, pos[1] ?? 0, pos[2] ?? 0, fx, fy, fz, ux, uy, uz];
    if (l.positionX) {
      const params = [l.positionX, l.positionY, l.positionZ, l.forwardX, l.forwardY, l.forwardZ, l.upX, l.upY, l.upZ];
      for (const [i, p] of params.entries()) p.setTargetAtTime(vals[i]!, ctx.currentTime, 0.05);
    } else {
      l.setPosition(vals[0]!, vals[1]!, vals[2]!);
      l.setOrientation(fx, fy, fz, ux, uy, uz);
    }
  }

  private loopVoice(
    ctx: AudioContext,
    cue: string,
    seed: string,
    q: number,
    r: number,
    positional: boolean,
    at?: readonly [number, number],
  ): Voice | null {
    const buf = this.buffers.get(cue);
    const c = this.cues.get(cue);
    if (!buf || !c) return null;
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.loop = true;
    const start = c.loop?.startSeconds ?? 0;
    const end = Math.min(c.loop?.endSeconds ?? buf.duration, buf.duration);
    src.loopStart = start;
    src.loopEnd = end;
    const gain = ctx.createGain();
    gain.gain.value = 0;
    const pan = !positional ? null : at ? this.pannerAt(ctx, at[0], at[1]) : this.panner(ctx, q, r);
    src.connect(gain);
    (pan ? gain.connect(pan) : gain).connect(this.buses.get("ambience")!);
    // Each emitter starts at its own point in the loop, so two copies of one buffer never comb.
    let h = 0;
    for (const ch of seed) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
    src.start(ctx.currentTime, start + ((h % 997) / 997) * (end - start));
    return { cue, src, gain, pan, q, r, level: 0 };
  }

  private stopVoice(ctx: AudioContext, v: Voice): void {
    this.glide(v.gain.gain, 0, 0.2);
    v.src.stop(ctx.currentTime + 1.2);
    v.src.onended = () => {
      v.gain.disconnect();
      v.pan?.disconnect();
    };
  }

  private updateEmitters(ctx: AudioContext, cands: readonly Candidate[]): void {
    const want = pickEmitters(cands, new Set(this.emitters.keys()), VOICES_PER_CUE);
    for (const [k, v] of this.emitters)
      if (!want.has(k)) {
        this.stopVoice(ctx, v);
        this.emitters.delete(k);
      }
    for (const c of cands) {
      if (!want.has(c.key)) continue;
      let v = this.emitters.get(c.key);
      if (!v) {
        const [q = 0, r = 0] = c.key.split("@")[1]!.split(",").map(Number);
        const made = this.loopVoice(ctx, c.cue, c.key, q, r, true);
        if (!made) continue;
        v = made;
        this.emitters.set(c.key, v);
      }
      v.level = c.gain;
      this.glide(v.gain.gain, c.gain);
    }
  }

  /** One loop per voiced fall at its pool; a fall that drops out of the voiced set fades out. */
  private updateFalls(ctx: AudioContext, want: ReturnType<typeof fallEmitters>): void {
    const at = (e: { x: number; z: number }) => `waterfall@${round(e.x, 2)},${round(e.z, 2)}`;
    const keep = new Set(want.map(at));
    for (const [k, v] of this.falls)
      if (!keep.has(k)) {
        this.stopVoice(ctx, v);
        this.falls.delete(k);
      }
    for (const e of want) {
      const k = at(e);
      let v = this.falls.get(k);
      if (!v) {
        const made = this.loopVoice(ctx, e.cue, k, 0, 0, true, [e.x, e.z]);
        if (!made) continue;
        v = made;
        this.falls.set(k, v);
      }
      v.level = e.gain;
      this.glide(v.gain.gain, e.gain);
    }
  }

  /** The decoded variants of a row's pool: a variant that failed to decode never blocks the others. */
  private loadedVariants(row: string): string[] {
    return (this.variants.get(row) ?? []).filter((id) => this.buffers.has(id));
  }

  /** The occasional one-shots: each row due at its own interval, at a matching tile near the focus, under the focus mix. */
  private updateOneShots(ctx: AudioContext, v: View): void {
    const { muted, volumes } = this.settings;
    for (const row of ONE_SHOTS) {
      const variants = this.loadedVariants(row.name);
      const tiles = this.oneShotTiles.get(row.name) ?? [];
      const gate = poolGate(
        row.pool,
        oneShotGate({
          muted,
          master: volumes.master,
          ambience: volumes.ambience,
          loaded: variants.length > 0,
        }),
      );
      const st = this.oneShots.get(row.name) ?? oneShotIdle();
      if (row.weather) {
        const step = rainStep(row, st, ctx.currentTime, this.rain, gate, variants, Math.random);
        this.oneShots.set(row.name, step.state);
        if (step.play) this.play(step.play.cue, row.name, null, 1, step.play.gain, false);
        continue;
      }
      const wind = row.wind ? this.wind : { rate: 1, gain: 1 };
      const step = oneShotStep(
        row,
        st,
        ctx.currentTime,
        gate,
        () => pickOneShotTile(row, tiles, v, Math.random),
        variants,
        Math.random,
        wind.rate,
      );
      this.oneShots.set(row.name, step.state);
      // Not recorded in `recent`: a one-shot is ambience, and the event-cue history stays deterministic for tests.
      if (step.play) {
        const { tile, cue } = step.play;
        this.play(cue, row.name, tile, 1, row.level * wind.gain * emitterGain(tile.x, tile.z, v), false);
      }
    }
  }

  /** Car cues (owner request 2026-10-14): trip events at their spots, pass-bys at driving cars, near the focus only. */
  private updateCars(ctx: AudioContext, v: View, driving: readonly CarInfo[], paused: boolean): void {
    const { muted, volumes } = this.settings;
    const events = this.carEvents;
    this.carEvents = [];
    const gate = oneShotGate({ muted, master: volumes.master, ambience: volumes.ambience, loaded: true });
    const step = carStep(
      this.cars,
      ctx.currentTime,
      events,
      driving,
      v,
      gate,
      (pool) => (this.carPools.get(pool) ?? []).filter((id) => this.buffers.has(id)),
      (cue) => this.buffers.get(cue)?.duration ?? 0,
      Math.random,
      paused,
    );
    this.cars = step.state;
    this.carsInRange = driving.filter((c) => carInRange(c.x, c.z, v)).length;
    for (const p of step.play) this.playCar(ctx, p);
    const at = new Map(driving.map((c) => [c.id, c]));
    for (const [car, n] of this.carNodes) {
      const c = at.get(car);
      if (!c || n.kind !== "drive") continue;
      n.pan.positionX.setTargetAtTime(c.x, ctx.currentTime, 0.05);
      n.pan.positionZ.setTargetAtTime(c.z, ctx.currentTime, 0.05);
      this.glide(n.follow.gain, CAR_CUES.drive.level * emitterGain(c.x, c.z, v));
    }
  }

  /** One car voice: the cue's own envelope, then a follow gain and a panner a pass-by moves with its car. */
  private playCar(ctx: AudioContext, p: CarPlay): void {
    const buf = this.buffers.get(p.cue);
    const cue = this.cues.get(p.cue);
    if (!buf || !cue) return;
    const t = ctx.currentTime;
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.playbackRate.value = p.rate;
    const env = ctx.createGain();
    const dur = buf.duration / p.rate;
    env.gain.setValueAtTime(0, t);
    env.gain.linearRampToValueAtTime(1, t + 0.005);
    env.gain.setValueAtTime(1, Math.max(t + 0.005, t + dur - 0.012));
    env.gain.linearRampToValueAtTime(0, t + dur);
    const follow = ctx.createGain();
    follow.gain.value = p.gain;
    const pan = this.pannerAt(ctx, p.x, p.z);
    src
      .connect(env)
      .connect(follow)
      .connect(pan)
      .connect(this.buses.get(busOf(cue))!);
    src.start(t);
    this.carNodes.set(p.car, { follow, pan, kind: p.kind });
    src.onended = () => {
      env.disconnect();
      follow.disconnect();
      pan.disconnect();
      if (this.carNodes.get(p.car)?.follow === follow) this.carNodes.delete(p.car);
    };
    const event = { start: "carPulledOut", door: "carParked", drive: "carDriving" }[p.kind];
    this.carRecent.push({ id: p.cue, event, car: p.car, t: round(t, 3), gain: round(p.gain), rate: round(p.rate) });
    if (this.carRecent.length > 16) this.carRecent.shift();
  }

  /** Train cues: a whistle at each departure, a chuff following each moving train, near the focus only. */
  private updateTrains(ctx: AudioContext, v: View, trains: readonly TrainInfo[], paused: boolean): void {
    const { muted, volumes } = this.settings;
    const events = this.trainEvents;
    this.trainEvents = [];
    const gate = oneShotGate({ muted, master: volumes.master, ambience: volumes.ambience, loaded: true });
    const step = trainStep(
      this.trains,
      ctx.currentTime,
      events,
      trains,
      v,
      gate,
      (pool) => (this.trainPools.get(pool) ?? []).filter((id) => this.buffers.has(id)),
      (cue) => this.buffers.get(cue)?.duration ?? 0,
      Math.random,
      paused,
    );
    this.trains = step.state;
    this.trainsInRange = trains.filter((t) => t.speed > 0 && trainInRange(t.x, t.z, v)).length;
    for (const p of step.play) this.playTrain(ctx, p);
    const at = new Map(trains.map((t) => [t.id, t]));
    for (const n of this.trainNodes.values()) {
      const t = at.get(n.train);
      if (!t || n.kind !== "chuff") continue;
      n.pan.positionX.setTargetAtTime(t.x, ctx.currentTime, 0.05);
      n.pan.positionZ.setTargetAtTime(t.z, ctx.currentTime, 0.05);
      // A chuff fades with its train's speed, so a train braking to a stand goes quiet.
      const pace = Math.min(1, t.speed / 6);
      this.glide(n.follow.gain, TRAIN_CUES.chuff.level * emitterGain(t.x, t.z, v) * pace);
    }
  }

  /** One train voice: the cue's own envelope, then a follow gain and a panner a chuff moves with its train. */
  private playTrain(ctx: AudioContext, p: TrainPlay): void {
    const buf = this.buffers.get(p.cue);
    const cue = this.cues.get(p.cue);
    if (!buf || !cue) return;
    const t = ctx.currentTime;
    const src = ctx.createBufferSource();
    src.buffer = buf;
    const env = ctx.createGain();
    env.gain.setValueAtTime(0, t);
    env.gain.linearRampToValueAtTime(1, t + 0.005);
    env.gain.setValueAtTime(1, Math.max(t + 0.005, t + buf.duration - 0.012));
    env.gain.linearRampToValueAtTime(0, t + buf.duration);
    const follow = ctx.createGain();
    follow.gain.value = p.gain;
    const pan = this.pannerAt(ctx, p.x, p.z);
    src
      .connect(env)
      .connect(follow)
      .connect(pan)
      .connect(this.buses.get(busOf(cue))!);
    src.start(t);
    const k = `${p.train}:${p.kind}`;
    this.trainNodes.set(k, { follow, pan, kind: p.kind, train: p.train });
    src.onended = () => {
      env.disconnect();
      follow.disconnect();
      pan.disconnect();
      if (this.trainNodes.get(k)?.follow === follow) this.trainNodes.delete(k);
    };
    const event = { whistle: "trainDeparted", clunk: "trainAtLineEnd", chuff: "trainMoving" }[p.kind];
    this.trainRecent.push({ id: p.cue, event, train: p.train, t: round(t, 3), gain: round(p.gain) });
    if (this.trainRecent.length > 16) this.trainRecent.shift();
  }

  /** Boat cues: an oar stroke at each catch of a rowing boat, a sail flap at each boom crossing, near the focus only. */
  private updateBoats(ctx: AudioContext, v: View): void {
    const { muted, volumes } = this.settings;
    const events = this.boatEvents;
    this.boatEvents = [];
    const gate = oneShotGate({ muted, master: volumes.master, ambience: volumes.ambience, loaded: true });
    const step = boatStep(
      this.boats,
      ctx.currentTime,
      events,
      v,
      gate,
      (pool) => (this.boatPools.get(pool) ?? []).filter((id) => this.buffers.has(id)),
      (cue) => this.buffers.get(cue)?.duration ?? 0,
      Math.random,
    );
    this.boats = step.state;
    for (const p of step.play) this.playBoat(ctx, p);
  }

  /** Footsteps: a step as each foot of the nearest walking townspeople lands, near the camera only. */
  private updateSteps(ctx: AudioContext, v: View, walkers: readonly Walker[]): void {
    const { muted, volumes } = this.settings;
    const variants = this.stepVariants.filter((id) => this.buffers.has(id));
    const gate = oneShotGate({
      muted,
      master: volumes.master,
      ambience: volumes.ambience,
      loaded: variants.length > 0,
    });
    const step = stepStep(
      this.steps,
      ctx.currentTime,
      walkers,
      v,
      poolGate(STEP_CUE.pool, gate),
      variants,
      Math.random,
    );
    this.steps = step.state;
    for (const p of step.play) {
      this.playAt(p.cue, p.x, p.z, p.gain, p.rate, undefined, p.at);
      this.stepRecent.push({
        id: p.cue,
        walker: p.walker,
        t: round(p.at, 3),
        gain: round(p.gain),
        rate: round(p.rate),
      });
      if (this.stepRecent.length > 16) this.stepRecent.shift();
    }
  }

  private playBoat(ctx: AudioContext, p: BoatPlay): void {
    this.playAt(p.cue, p.x, p.z, p.gain, p.rate);
    const event = { oar: "boatStroke", sail: "sailFlap", engine: "shipEngine", horn: "shipHorn" }[p.kind];
    const t = round(ctx.currentTime, 3);
    this.boatRecent.push({ id: p.cue, event, boat: p.boat, t, gain: round(p.gain), rate: round(p.rate) });
    if (this.boatRecent.length > 16) this.boatRecent.shift();
  }

  /** The shop bell: a park at a bakery rings a bell at the spot a moment after its door, near the focus only. */
  private updateBell(ctx: AudioContext, v: View): void {
    const { muted, volumes } = this.settings;
    const parks = this.parks;
    this.parks = [];
    const variants = this.bellVariants.filter((id) => this.buffers.has(id));
    const gate = oneShotGate({
      muted,
      master: volumes.master,
      ambience: volumes.ambience,
      loaded: variants.length > 0,
    });
    const step = bellStep(
      this.bell,
      ctx.currentTime,
      parks,
      (q, r) => this.shops.has(key(q, r)),
      v,
      gate,
      variants,
      Math.random,
    );
    this.bell = step.state;
    for (const p of step.play) this.playAt(p.cue, p.x, p.z, p.gain);
  }

  /** A one-shot at a world point (a parking spot or a boat rather than a tile centre), on its cue's bus or `bus`, at audio time `at` (now). */
  private playAt(id: string, x: number, z: number, gain: number, rate = 1, bus?: Bus, at = 0): void {
    const ctx = this.ctx;
    const buf = this.buffers.get(id);
    const cue = this.cues.get(id);
    if (!ctx || !buf || !cue) return;
    const t = Math.max(ctx.currentTime, at);
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.playbackRate.value = rate;
    const dur = buf.duration / rate;
    const g = ctx.createGain();
    g.gain.setValueAtTime(0, t);
    g.gain.linearRampToValueAtTime(gain, t + 0.005);
    g.gain.setValueAtTime(gain, Math.max(t + 0.005, t + dur - 0.012));
    g.gain.linearRampToValueAtTime(0, t + dur);
    const pan = this.pannerAt(ctx, x, z);
    src
      .connect(g)
      .connect(pan)
      .connect(this.buses.get(bus ?? busOf(cue))!);
    src.start(t);
    src.onended = () => {
      g.disconnect();
      pan.disconnect();
    };
  }

  /** `audio.play(name)`: a pool, row or cue now, sharing the row's last-variant memory and play count. */
  private playNamed(name: string): PlayResult {
    const ctx = this.ctx;
    if (!ctx) return { played: null, reason: "no-context" };
    if (this.settings.muted || this.settings.volumes.master <= 0) return { played: null, reason: "muted" };
    if (ctx.state !== "running" || !this.manifest) return { played: null, reason: "not-loaded" };
    const res = resolveOneShot(name, this.manifest.cues);
    if (!res) return { played: null, reason: "unknown-cue" };
    const st = res.row ? (this.oneShots.get(res.row.name) ?? oneShotIdle()) : null;
    const bell = res.pool === SHOP_BELL.pool;
    const slosh = res.pool === PLACE_SLOSH.pool;
    const cue = pickVariant(
      res.variants.filter((id) => this.buffers.has(id)),
      (bell ? this.bell.lastCue : slosh ? this.sloshPicked : st?.lastCue) ?? null,
      Math.random,
    );
    if (!cue) return { played: null, reason: "not-loaded" };
    const v = this.view;
    const tiles = bell ? [...this.shops.values()] : res.row ? (this.oneShotTiles.get(res.row.name) ?? []) : [];
    const tile = v ? nearestOneShotTile(tiles, v.focus) : null;
    const rowLevel = bell ? SHOP_BELL.level : res.pool === THUNDER.pool ? THUNDER.level : res.row?.level;
    const level = rowLevel !== undefined ? rowLevel * (tile && v ? emitterGain(tile.x, tile.z, v) : 1) : 1;
    const at = tile && { q: tile.q, r: tile.r };
    this.play(cue, "play", at, 1, level, false);
    if (bell)
      this.bell = { ...this.bell, lastAt: ctx.currentTime, lastTile: at, lastCue: cue, plays: this.bell.plays + 1 };
    if (slosh) {
      this.sloshPicked = cue;
      this.slosh = { plays: this.slosh.plays + 1, lastCue: cue };
    }
    if (res.row && st)
      this.oneShots.set(res.row.name, {
        ...st,
        lastAt: ctx.currentTime,
        lastTile: at,
        lastCue: cue,
        plays: st.plays + 1,
      });
    return { played: cue, pool: res.pool, at };
  }

  private updateBeds(ctx: AudioContext): void {
    this.bedLevels = bedGains(this.mix);
    for (const [cue, g] of this.bedLevels) {
      let v = this.beds.get(cue);
      if (!v && g > 0) {
        v = this.loopVoice(ctx, cue, `bed:${cue}`, 0, 0, false) ?? undefined;
        if (v) this.beds.set(cue, v);
      }
      if (!v) continue;
      v.level = g;
      this.glide(v.gain.gain, g, 0.6);
    }
  }

  private updateMusic(ctx: AudioContext, photo: boolean): void {
    const ids = this.streams.filter((c) => c.kind === "music" || c.class === "music").map((c) => c.id);
    const now = ctx.currentTime;
    // The title plays once: it hands over one fade before its end, so the crossfade finishes with it.
    const title = this.tracks.get(TITLE_CUE);
    if (this.title !== "off" && this.music.current === TITLE_CUE && title) {
      const end = Number.isFinite(title.el.duration) ? title.el.duration : this.cues.get(TITLE_CUE)?.durationSeconds;
      if (title.el.ended || (end != null && title.el.currentTime >= end - MUSIC_OPTS.fade))
        this.title = titleStep(this.title, { kind: "ended" });
    }
    const pin = musicPin(photo, this.title, this.music, now);
    this.music = musicStep(this.music, ids, this.mix, now, MUSIC_OPTS, pin);
    this.title = titleAfter(this.title, this.music);
    const gains = musicGains(this.music, now);
    for (const [id, g] of gains) {
      let tr = this.tracks.get(id);
      if (!tr && g > 0) tr = this.track(ctx, id) ?? undefined;
      if (!tr) continue;
      tr.level = g;
      this.glide(tr.gain.gain, g, 0.25);
      if (tr.mixes) {
        this.glide(tr.mixes.day.gain, 1 - this.night, 1);
        this.glide(tr.mixes.night.gain, this.night, 1);
      }
      if (tr.el.paused && g > 0) tr.el.play().catch(() => {});
    }
    for (const [id, tr] of this.tracks)
      if (!gains.has(id) && !tr.el.paused) {
        tr.level = 0;
        this.glide(tr.gain.gain, 0, 0.05);
        tr.el.pause();
      }
  }

  /** A music cue streams through a media element (playback "stream"), created when it first plays. */
  private track(ctx: AudioContext, id: string): Track | null {
    const file = this.format && this.cues.get(id)?.files?.[this.format];
    if (!file) return null;
    const el = document.createElement("audio");
    el.src = versioned(BASE + file.path);
    // The playlist and photo cues loop; the title (no manifest loop) plays once.
    el.loop = this.cues.get(id)?.loop != null;
    el.preload = "auto";
    const gain = ctx.createGain();
    gain.gain.value = 0;
    const src = ctx.createMediaElementSource(el);
    let mixes: Track["mixes"] = null;
    if (this.cues.get(id)?.night) {
      const split = ctx.createChannelSplitter(4);
      src.connect(split);
      const pair = (left: number, level: number) => {
        const merge = ctx.createChannelMerger(2);
        const g = ctx.createGain();
        split.connect(merge, left, 0);
        split.connect(merge, left + 1, 1);
        g.gain.value = level;
        merge.connect(g).connect(gain);
        const heard = ctx.createAnalyser();
        heard.fftSize = 2048;
        g.connect(heard);
        return { g, heard };
      };
      const [day, night] = [pair(0, 1 - this.night), pair(2, this.night)];
      mixes = { day: day.g, night: night.g, heard: { day: day.heard, night: night.heard } };
    } else src.connect(gain);
    gain.connect(this.buses.get("music")!);
    const tr: Track = { el, gain, level: 0, mixes };
    this.tracks.set(id, tr);
    return tr;
  }

  /** Out of the play scenario: every loop fades out and the music pauses. */
  private silence(): void {
    const ctx = this.ctx;
    if (!ctx) return;
    for (const v of [...this.emitters.values(), ...this.falls.values(), ...this.beds.values()]) this.stopVoice(ctx, v);
    this.emitters.clear();
    this.falls.clear();
    this.beds.clear();
    for (const tr of this.tracks.values()) tr.el.pause();
    this.music = musicIdle();
    this.title = "off";
    this.oneShots = new Map(ONE_SHOTS.map((row) => [row.name, oneShotIdle()]));
    this.pending.clear();
    this.cars = carIdle();
    this.carEvents = [];
    this.trains = trainIdle();
    this.trainEvents = [];
    this.boats = boatIdle();
    this.boatEvents = [];
    this.steps = stepIdle();
    this.bell = bellIdle();
    this.parks = [];
    this.thunder = thunderIdle();
    this.volcano = volcanoIdle();
    this.rain = 0;
  }

  // ---------- Debug hook ----------
  private rms(): number {
    return this.analyser ? rmsOf(this.analyser) : 0;
  }

  private debug(): AudioDebug {
    const ctx = this.ctx;
    const voiced = new Set(this.emitters.keys());
    const emitters = [...this.candidates]
      .sort((a, b) => b.gain - a.gain)
      .slice(0, 24)
      .map((c) => {
        const [q = 0, r = 0] = c.key.split("@")[1]!.split(",").map(Number);
        return { cue: c.cue, q, r, gain: round(c.gain), voiced: voiced.has(c.key) };
      });
    const wanted = new Set(Object.values(EMITTER_CUE).filter((c): c is string => !!c));
    for (const b of Object.values(BED_CUE)) if (b) wanted.add(b.cue);
    wanted.add("waterfall");
    const last = this.recent.at(-1) ?? null;
    const at = (t: number | null) => (t === null ? null : round(t, 3));
    const oneShots: AudioDebug["oneShots"] = {};
    for (const row of ONE_SHOTS) {
      const st = this.oneShots.get(row.name) ?? oneShotIdle();
      oneShots[row.name] = {
        pool: row.pool,
        variants: [...(this.variants.get(row.name) ?? [])],
        nextAt: at(st.nextAt),
        lastAt: at(st.lastAt),
        lastTile: st.lastTile && { ...st.lastTile },
        lastCue: st.lastCue,
        plays: st.plays,
        gatedBy: st.gatedBy,
        tiles: this.oneShotTiles.get(row.name)?.length ?? 0,
      };
    }
    const bees = oneShots.bees!;
    return {
      context: ctx?.state ?? "none",
      sampleRate: ctx?.sampleRate ?? null,
      currentTime: round(ctx?.currentTime ?? 0, 3),
      format: this.format,
      loading: this.loading,
      error: this.error,
      muted: this.settings.muted,
      volumes: { ...this.settings.volumes },
      masterGain: round(this.master?.gain.value ?? 0),
      cues: {
        loaded: [...this.buffers.keys()],
        frames: Object.fromEntries([...this.buffers].map(([id, b]) => [id, b.length])),
        streams: this.streams.map((c) => c.id),
        failed: [...this.failed],
        skipped: [...this.skipped],
      },
      decodedBytes: this.decoded,
      decodedBudgetBytes: this.manifest?.decodedBudgetBytes ?? null,
      eventCues: Object.fromEntries(this.byEvent),
      emitters,
      falls: [...this.falls].map(([k, v]) => {
        const [x = 0, z = 0] = k.split("@")[1]!.split(",").map(Number);
        return { x, z, gain: round(v.level) };
      }),
      missingEmitters: this.loading === "done" ? [...wanted].filter((c) => !this.buffers.has(c)).sort() : [],
      bed: [...this.bedLevels].map(([cue, gain]) => ({ cue, gain: round(gain) })),
      mix: Object.fromEntries(Object.entries(this.mix).map(([b, v]) => [b, round(v)])) as Mix,
      view: this.view ? { focus: [...this.view.focus] as [number, number, number], zoom: this.view.zoom } : null,
      music: {
        tracks: this.streams.length,
        current: this.music.current,
        previous: this.music.previous,
        gains: [...this.tracks].map(([id, tr]) => ({
          id,
          gain: round(tr.level),
          paused: tr.el.paused,
          time: round(tr.el.currentTime, 3),
          night: tr.mixes && {
            gain: round(tr.mixes.night.gain.value),
            dayRms: round(rmsOf(tr.mixes.heard.day), 6),
            nightRms: round(rmsOf(tr.mixes.heard.night), 6),
          },
        })),
        title: this.title,
      },
      lastCue: last && { ...last },
      fired: this.fired,
      recent: this.recent.map((f) => ({ ...f })),
      outputRms: round(this.rms(), 6),
      bees: {
        cue: bees.pool,
        nextAt: bees.nextAt,
        lastAt: bees.lastAt,
        lastTile: bees.lastTile,
        plays: bees.plays,
        gatedBy: bees.gatedBy,
        flowerTiles: bees.tiles,
      },
      oneShots,
      cars: {
        voices: this.cars.voices.map((x) => ({ ...x, endsAt: round(x.endsAt, 3) })),
        pending: this.cars.pending.length,
        plays: this.cars.plays,
        lastCue: { ...this.cars.lastCue },
        gatedBy: this.cars.gatedBy,
        inRange: this.carsInRange,
        pools: Object.fromEntries(this.carPools),
        recent: this.carRecent.map((f) => ({ ...f })),
      },
      trains: {
        voices: this.trains.voices.map((x) => ({ ...x, endsAt: round(x.endsAt, 3) })),
        pending: this.trains.pending.length,
        plays: this.trains.plays,
        lastCue: { ...this.trains.lastCue },
        gatedBy: this.trains.gatedBy,
        inRange: this.trainsInRange,
        pools: Object.fromEntries(this.trainPools),
        recent: this.trainRecent.map((f) => ({ ...f })),
      },
      steps: {
        plays: this.steps.plays,
        gatedBy: this.steps.gatedBy,
        pool: STEP_CUE.pool,
        variants: [...this.stepVariants],
        recent: this.stepRecent.map((f) => ({ ...f })),
      },
      boats: {
        voices: this.boats.voices.map((x) => ({ ...x, endsAt: round(x.endsAt, 3) })),
        plays: this.boats.plays,
        dropped: this.boats.dropped,
        lastCue: { ...this.boats.lastCue },
        gatedBy: this.boats.gatedBy,
        pools: Object.fromEntries(this.boatPools),
        recent: this.boatRecent.map((f) => ({ ...f })),
      },
      shopBell: {
        pool: SHOP_BELL.pool,
        variants: [...this.bellVariants],
        pending: this.bell.pending.length,
        lastAt: at(this.bell.lastAt),
        lastTile: this.bell.lastTile && { ...this.bell.lastTile },
        lastCue: this.bell.lastCue,
        plays: this.bell.plays,
        gatedBy: this.bell.gatedBy,
        shops: this.shops.size,
      },
      placeSlosh: {
        pool: PLACE_SLOSH.pool,
        variants: [...this.sloshVariants],
        plays: this.slosh.plays,
        lastCue: this.slosh.lastCue,
      },
      weather: {
        rain: round(this.rain, 3),
        ownerPending: [...OWNER_PENDING_POOLS],
        thunder: {
          ...this.thunder,
          lastAt: at(this.thunder.lastAt),
          pool: THUNDER.pool,
          variants: [...this.thunderVariants],
        },
      },
      volcano: {
        ...this.volcano,
        lastAt: at(this.volcano.lastAt),
        lastTile: this.volcano.lastTile && { ...this.volcano.lastTile },
        pools: Object.fromEntries(this.volcanoPools),
      },
      placeStinger: {
        level: PLACE_STINGER.level,
        cues: Object.fromEntries(
          STINGER_FAMILIES.map((f) => [
            f,
            { cue: PLACE_STINGER.cue(f), loaded: this.buffers.has(PLACE_STINGER.cue(f)) },
          ]),
        ) as AudioDebug["placeStinger"]["cues"],
        plays: this.stinger.plays,
        lastCue: this.stinger.lastCue,
        lastFamily: this.stinger.lastFamily,
        lastTile: this.stinger.lastTile && { ...this.stinger.lastTile },
        lastAt: at(this.stinger.lastAt),
      },
    };
  }
}
