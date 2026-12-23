// What the walk hint says: its first line and its keys, for the walker's state. Free of the DOM so
// Node tests read it directly.
import type { RideRefusal, WalkState } from "./bridge.ts";

/** A key and what it does. */
export type HintKey = readonly [key: string, label: string];

export interface WalkHint {
  line: string;
  keys: readonly HintKey[];
}

/** How long the hint says why the rider could not get off. */
export const REFUSED_MS = 4000;

const REFUSED: Partial<Record<RideRefusal, string>> = {
  tunnel: "No getting off in a tunnel",
  viaduct: "No getting off on a viaduct",
  bridge: "No getting off on a bridge",
  no_room: "No room to get off here",
};

/** The hint's words for a refusal; null for one the player needs no telling about (E with no train near). */
export const refusedLine = (reason: string): string | null => REFUSED[reason as RideRefusal] ?? null;

/** The hint while walking or riding. `refused` is a refusal's words while they show. */
export function walkHint(
  walk: Pick<WalkState, "riding" | "boards"> | null | undefined,
  locked: boolean,
  refused: string | null = null,
): WalkHint {
  const line = refused ?? (locked ? "Mouse looks around" : "Click to look around");
  if (walk?.riding)
    return {
      line,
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
  if (walk?.boards) keys.unshift(["E", `board the ${walk.boards}`]);
  return { line, keys };
}
