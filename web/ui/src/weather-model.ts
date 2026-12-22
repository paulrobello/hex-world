// The Weather controls as data (P5, owner PQ9 O2+O3): rain, snow, fog and storm sliders and the
// lightning switch, shown in the photo panel's Weather group and in the play HUD's weather popover
// (one `WeatherControl` each). The engine owns the weather (`play.weather`,
// hex_render::precip::Precipitation); the panel sends `set_weather` and follows the engine's
// values, except a slider the user holds. Session state: nothing here is saved.
import type { WeatherState } from "./bridge.ts";

/** The four intensity sliders, in panel order. */
export const DIALS = [
  { key: "rain", label: "Rain" },
  { key: "snow", label: "Snow" },
  { key: "fog", label: "Fog" },
  { key: "storm", label: "Storm" },
] as const;

export type Dial = (typeof DIALS)[number]["key"];

export const DIAL_STEP = 0.05;
/** After a slide, engine states still carry the old value for a frame or two; the slider ignores them this long. */
export const HOLD_MS = 400;

export type WeatherCommand = { cmd: "set_weather" } & Partial<Record<Dial, number>> & { lightning?: boolean };

/** An intensity as the slider's label: Off, or a whole percent. */
export const dialLabel = (v: number): string => (v <= 0 ? "Off" : `${Math.round(Math.min(1, v) * 100)}%`);

/** A slider position as the intensity to send, snapped to the step and clamped into 0..1. */
export const dialValue = (v: number): number =>
  Math.min(1, Math.max(0, Math.round(Math.round(v / DIAL_STEP) * DIAL_STEP * 100) / 100));

/** The bar button's icon: the strongest weather falling, else clear. */
export function weatherIcon(st: WeatherState | undefined): "storm" | "snow" | "rain" | "fog" | "clear" {
  if (!st) return "clear";
  if (st.storm > 0) return "storm";
  if (st.snow > 0 && st.snow >= st.rain) return "snow";
  if (st.rain > 0) return "rain";
  if (st.fog > 0) return "fog";
  return "clear";
}

/** The bar button's spoken state: the weather falling, or Clear. */
export function weatherLabel(st: WeatherState | undefined): string {
  if (!st) return "Clear";
  const on = DIALS.filter((d) => st[d.key] > 0).map((d) => `${d.label} ${dialLabel(st[d.key])}`);
  return on.length ? on.join(", ") : "Clear";
}

/** What the controls send, and which engine values each slider takes. Times are `performance.now()` ms. */
export class WeatherControl {
  private readonly send: (c: WeatherCommand) => void;
  private held: Dial | null = null;
  private heldUntil = Number.NEGATIVE_INFINITY;

  constructor(send: (c: WeatherCommand) => void) {
    this.send = send;
  }

  grab(d: Dial): void {
    this.held = d;
    this.heldUntil = Number.POSITIVE_INFINITY;
  }

  release(now: number): void {
    if (this.held === null) return;
    this.heldUntil = now + HOLD_MS;
  }

  slide(d: Dial, v: number, now: number): void {
    this.held = d;
    if (this.heldUntil !== Number.POSITIVE_INFINITY) this.heldUntil = now + HOLD_MS;
    this.send({ cmd: "set_weather", [d]: dialValue(v) });
  }

  toggleLightning(on: boolean): void {
    this.send({ cmd: "set_weather", lightning: on });
  }

  /** Whether the user's position wins over the engine's for `d`. */
  holds(d: Dial, now: number): boolean {
    return this.held === d && now < this.heldUntil;
  }

  /** The slider position to show for the engine's value of `d`, or null to leave it where it is. */
  follow(d: Dial, st: WeatherState, shown: number, now: number): number | null {
    if (this.holds(d, now) || Math.abs(st[d] - shown) < DIAL_STEP / 2) return null;
    return dialValue(st[d]);
  }

  reset(): void {
    this.held = null;
    this.heldUntil = Number.NEGATIVE_INFINITY;
  }
}
