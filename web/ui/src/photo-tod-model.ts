// The Time of day controls as data: the hour slider, the Auto switch and the day-length speed, shown
// in the photo panel and in the play HUD's clock popover (one `TodControl` each). The engine owns the clock (`play.time_of_day`, hex_render::hooks::TimeOfDay); the panel sends
// `set_time_of_day` and follows the engine's hour, except while the user holds the slider.
import type { DaySpeed, TimeOfDayState } from "./bridge.ts";

export const HOUR_MAX = 24;
export const HOUR_STEP = 0.1;
/** After a slide, engine states still carry the old hour for a frame or two; the slider ignores them this long. */
export const HOLD_MS = 400;

/** The day length Auto starts at when none is chosen: 5 minutes per day. */
export const DEFAULT_SPEED: DaySpeed = "min5";

export type TodCommand = { cmd: "set_time_of_day"; hour?: number; auto?: boolean; speed?: DaySpeed };

/** The speed buttons, in panel order: real time one game day takes (`hex_core::DaySpeed::day_seconds`). */
export const SPEEDS: readonly { value: DaySpeed; text: string }[] = [
  { value: "off", text: "Off" },
  { value: "min1", text: "1 min" },
  { value: "min5", text: "5 min" },
  { value: "min20", text: "20 min" },
];

/** The hour wrapped into 0..24, as the engine wraps it. */
const wrap = (h: number): number => ((h % HOUR_MAX) + HOUR_MAX) % HOUR_MAX;

/** The hour as 24-hour `HH:MM`, minutes floored; 24 reads 00:00. */
export function hourLabel(h: number): string {
  const minutes = Math.floor(wrap(h) * 60 + 1e-6) % (HOUR_MAX * 60);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(Math.floor(minutes / 60))}:${p(minutes % 60)}`;
}

/** An engine hour as a slider position on the 0.1 step. */
export const hourSlider = (h: number): number => Math.round(wrap(h) / HOUR_STEP) / 10;

/** A slider position as the hour to send; the right end is midnight, sent as 0. */
export const sliderHour = (v: number): number => Math.round(wrap(v) / HOUR_STEP) / 10;

/** The HUD bar's clock icon: the sun between 06:00 and 18:00 (the sun's arc above the horizon,
 * `hex_render::hooks::sun_arc`), the moon otherwise. */
export const dayIcon = (h: number): "sun" | "moon" => {
  const w = wrap(h);
  return w >= 6 && w < 18 ? "sun" : "moon";
};

/** Hours apart around the clock, so 23.98 and 0.01 are close. */
function apart(a: number, b: number): number {
  const d = Math.abs(wrap(a) - wrap(b));
  return Math.min(d, HOUR_MAX - d);
}

/** What the controls send, and which engine values the panel takes. Times are `performance.now()` ms. */
export class TodControl {
  private readonly send: (c: TodCommand) => void;
  private dragging = false;
  private heldUntil = Number.NEGATIVE_INFINITY;
  private seen: { auto: boolean; speed: DaySpeed } | null = null;

  constructor(send: (c: TodCommand) => void) {
    this.send = send;
  }

  grab(): void {
    this.dragging = true;
  }

  release(now: number): void {
    if (!this.dragging) return;
    this.dragging = false;
    this.heldUntil = now + HOLD_MS;
  }

  slide(v: number, now: number): void {
    this.heldUntil = now + HOLD_MS;
    this.send({ cmd: "set_time_of_day", hour: sliderHour(v) });
  }

  /** Auto on with the day length Off would move nothing, so it also picks the default speed. */
  toggleAuto(on: boolean): void {
    const idle = on && (this.seen === null || this.seen.speed === "off");
    this.send(idle ? { cmd: "set_time_of_day", auto: on, speed: DEFAULT_SPEED } : { cmd: "set_time_of_day", auto: on });
    if (idle) this.seen = { auto: this.seen?.auto ?? on, speed: DEFAULT_SPEED };
  }

  pickSpeed(speed: DaySpeed): void {
    this.send({ cmd: "set_time_of_day", speed });
  }

  /** Whether the user's slider position wins over the engine's hour. */
  held(now: number): boolean {
    return this.dragging || now < this.heldUntil;
  }

  /** The slider position to show for the engine's hour, or null to leave the slider where it is. */
  follow(st: TimeOfDayState, shown: number, now: number): number | null {
    if (this.held(now) || apart(st.hour, shown) < HOUR_STEP / 2) return null;
    return hourSlider(st.hour);
  }

  /** The engine's Auto and speed where they changed since last seen, so a local click is not undone
   * by the frame before its command lands. */
  engine(st: TimeOfDayState): Partial<Pick<TimeOfDayState, "auto" | "speed">> {
    const out: Partial<Pick<TimeOfDayState, "auto" | "speed">> = {};
    if (this.seen?.auto !== st.auto) out.auto = st.auto;
    if (this.seen?.speed !== st.speed) out.speed = st.speed;
    this.seen = { auto: st.auto, speed: st.speed };
    return out;
  }

  /** Forget the last engine values, so the next state applies in full (on entering photo mode). */
  reset(): void {
    this.seen = null;
    this.dragging = false;
    this.heldUntil = Number.NEGATIVE_INFINITY;
  }
}
