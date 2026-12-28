// The Season fields as data (`season.ts`).
import type { Season, SeasonLength } from "./bridge.ts";

export const SEASONS: readonly { value: Season; text: string }[] = [
  { value: "spring", text: "Spring" },
  { value: "summer", text: "Summer" },
  { value: "autumn", text: "Autumn" },
  { value: "winter", text: "Winter" },
];

/** Play time one season lasts while the seasons change on their own (`SeasonLength::secs`). */
export const SEASON_LENGTHS: readonly { value: SeasonLength; text: string }[] = [
  { value: "min2", text: "2 min" },
  { value: "min5", text: "5 min" },
  { value: "min20", text: "20 min" },
];
