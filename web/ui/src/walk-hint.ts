// What the walk hint says: its first line and its keys, for the walker's state. Free of the DOM so
// Node tests read it directly.
import type {
  BoatKindName,
  BoatStop,
  CarLost,
  DriveExit,
  DrivingState,
  MountKind,
  RideRefusal,
  SteeredBoat,
  WalkState,
} from "./bridge.ts";

/** A key and what it does. */
export type HintKey = readonly [key: string, label: string];

export interface WalkHint {
  line: string;
  keys: readonly HintKey[];
}

/** How long the hint says why something was refused, or that the car is gone. */
export const REFUSED_MS = 4000;

type Lines = Partial<Record<RideRefusal, string>>;

const ON_TRAIN: Lines = {
  tunnel: "No getting off in a tunnel",
  viaduct: "No getting off on a viaduct",
  bridge: "No getting off on a bridge",
  no_room: "No room to get off here",
};

const IN_CAR: Lines = {
  turning: "Wait for the turn to finish",
  tunnel: "No getting out in a tunnel",
  bridge: "No getting out on a bridge",
  crossing: "No getting out on a crossing",
  no_room: "No room to get out here",
  turn_moving: "Stop before you turn round",
  turn_no_room: "No room to turn round here",
  turn_blocked: "No turning round, a car is in the way",
  turn_crossing: "No turning round at a crossing",
};

const IN_BOAT: Lines = {
  no_shore: "No shore in reach to step onto",
  no_shore_ship: "Bring the ship closer to a beach or quay",
};

const ON_FOOT: Lines = {
  road_busy: "No car here, one is in the way",
  crossing: "No car here, too close to a crossing",
  forecourt: "No car here, too close to parking",
  loading: "The car is still loading",
};

/** The hint's words for a refusal; null for one the player needs no telling about (E with nothing near). */
export function refusedLine(reason: string, riding: MountKind | null): string | null {
  const lines = riding === "car" ? IN_CAR : riding === "train" ? ON_TRAIN : riding === "boat" ? IN_BOAT : ON_FOOT;
  return lines[reason as RideRefusal] ?? null;
}

const LOST: Record<CarLost, string> = {
  road_gone: "The road under the car was removed",
  tunnel_gone: "The tunnel around the car was removed",
  train: "A train took the car",
};

/** The hint's words when the car goes from under its driver. */
export const lostLine = (why: CarLost): string => LOST[why];

const EXIT: Record<DriveExit, string> = { left: "Left", straight: "Straight on", right: "Right" };

/** The exits ahead: the one the car is committed to, and the one the exit keys can still change. */
function exitLine({ junctions, wish }: DrivingState): string | null {
  const here = junctions[0]?.locked ? junctions[0].chosen : null;
  const next = wish ?? junctions.find((j) => !j.locked)?.chosen;
  if (here && next) return `${EXIT[here]} here, then ${EXIT[next].toLowerCase()}`;
  if (here) return `${EXIT[here]} at this junction`;
  return next ? `${EXIT[next]} at the next junction` : null;
}

/** What the driver needs to know now: what holds the car, else the exit it will take, and with the
 * pointer free (as after photo mode) how to look round. */
function drivingLine(d: DrivingState, locked: boolean): string | null {
  if (d.turning) return "Turning round";
  if (d.getting_out) return "Stopping to let you out";
  if (d.limit === "crossing") return "Waiting for the level crossing";
  if (d.limit === "zebra") return "Waiting for people to cross";
  if (d.limit === "leaving_crossing") return "Clearing the level crossing";
  if (d.limit === "road_end") return "The road ends here, R turns round";
  const exit = exitLine(d);
  return exit && !locked ? `${exit} · click to look around` : exit;
}

const DRIVE_KEYS: readonly HintKey[] = [
  ["W", "go"],
  ["S", "brake"],
  ["A D", "pick exit"],
  ["R", "turn round"],
  ["C", "paint"],
  ["E", "get out"],
  ["P", "photo"],
];

const STOPPED: Partial<Record<BoatStop, string>> = {
  bridge: "The bridge is too low for the boat",
  waterfall: "No way past the waterfall",
  edge: "The world ends here",
};

/** What stops the boat, where the player cannot see it plainly; a shore or another boat speaks for itself. */
const boatLine = ({ stop, ahead }: SteeredBoat): string | null => (stop && ahead ? (STOPPED[stop] ?? null) : null);

const BOAT: Record<BoatKindName, { ahead: string; take: string }> = {
  rowing: { ahead: "row", take: "row a boat" },
  sailing: { ahead: "sail", take: "sail a boat" },
  ship: { ahead: "ahead", take: "board the ship" },
};

const boatKeys = (kind: BoatKindName = "rowing"): readonly HintKey[] => [
  ["W", BOAT[kind].ahead],
  ["S", kind === "ship" ? "astern" : "back"],
  ["A D", "turn"],
  ...(kind === "ship" ? ([["H", "horn"]] as const) : []),
  ["E", "go ashore"],
  ["P", "photo"],
];

/** The hint while walking, riding, driving or in a boat. `refused` is a refusal's words while they show. */
export function walkHint(
  walk: Pick<WalkState, "riding" | "boards" | "driving" | "boards_boat" | "boat"> | null | undefined,
  locked: boolean,
  refused: string | null = null,
): WalkHint {
  const look = refused ?? (locked ? "Mouse looks around" : "Click to look around");
  if (walk?.riding === "car")
    return { line: refused ?? (walk.driving && drivingLine(walk.driving, locked)) ?? look, keys: DRIVE_KEYS };
  if (walk?.riding === "boat")
    return { line: refused ?? (walk.boat && boatLine(walk.boat)) ?? look, keys: boatKeys(walk.boat?.kind) };
  if (walk?.riding)
    return {
      line: look,
      keys: [
        ["E", "get off"],
        ["P", "photo"],
      ],
    };
  const keys: HintKey[] = [
    ["WASD", "walk"],
    ["Shift", "sprint"],
    ["Space", "hop"],
    ["P", "photo"],
  ];
  if (walk?.boards === "boat") keys.unshift(["E", BOAT[walk.boards_boat ?? "rowing"].take]);
  else if (walk?.boards) keys.unshift(["E", walk.boards === "car" ? "drive a car" : "board the train"]);
  return { line: look, keys };
}
