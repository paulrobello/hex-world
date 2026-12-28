// The Weather fields (P5, owner PQ9 O2+O3): the photo panel's Weather group and the play HUD's
// weather popover, two `WeatherPanel`s over one engine weather (`play.weather`), each sending
// `set_weather` through `weather-model.ts`. The bar button and popover follow the clock's
// (`clock.ts`): a tool bar button showing the weather, a small popover under it.
import type { HexWorld, SeasonState, WeatherState } from "./bridge.ts";
import { h } from "./dom.ts";
import { icon } from "./icons.ts";
import { type Slider, setSlider, slider } from "./photo.ts";
import { SeasonPanel } from "./season.ts";
import { DIAL_STEP, DIALS, type Dial, dialLabel, WeatherControl, weatherIcon, weatherLabel } from "./weather-model.ts";

/** The Weather fields over one `WeatherControl`: four intensity sliders and the lightning switch. */
export class WeatherPanel {
  /** The fields, in order, for the host to place. */
  readonly fields: HTMLElement[];
  private readonly dials = new Map<Dial, Slider>();
  private readonly lightning: HTMLButtonElement;
  private readonly lightningField: HTMLElement;
  private readonly ctl: WeatherControl;
  private seenLightning: boolean | null = null;

  constructor(hw: Pick<HexWorld, "cmd">) {
    this.ctl = new WeatherControl((c) => hw.cmd(c));
    for (const d of DIALS) {
      const s = slider(d.label, 0, 1, DIAL_STEP, dialLabel);
      s.input.addEventListener("pointerdown", () => this.ctl.grab(d.key));
      s.input.addEventListener("input", () => this.ctl.slide(d.key, Number(s.input.value), performance.now()));
      setSlider(s, 0);
      this.dials.set(d.key, s);
    }
    // The release can land off the slider, so it is heard on the window.
    for (const ev of ["pointerup", "pointercancel"] as const)
      window.addEventListener(ev, () => this.ctl.release(performance.now()));
    this.lightning = h("button", {
      class: "switch",
      type: "button",
      role: "switch",
      "aria-checked": "true",
      "aria-label": "Lightning in storms",
    });
    this.lightning.addEventListener("click", () => {
      const on = this.lightning.getAttribute("aria-checked") !== "true";
      this.lightning.setAttribute("aria-checked", String(on));
      this.seenLightning = on;
      this.ctl.toggleLightning(on);
    });
    this.lightningField = h(
      "div",
      { class: "field field--force" },
      h("span", { class: "field__label" }, "Lightning"),
      this.lightning,
      h("span", { class: "field__hint" }, "Soft flashes in a storm. Off with reduced motion."),
    );
    this.fields = [...[...this.dials.values()].map((s) => s.field), this.lightningField];
  }

  /** Forget the engine values last seen, so the next `follow` applies the weather in full. */
  reset(): void {
    this.ctl.reset();
    this.seenLightning = null;
  }

  /** The controls follow the engine, except a slider the user holds. */
  follow(st: WeatherState): void {
    const now = performance.now();
    for (const [key, s] of this.dials) {
      const next = this.ctl.follow(key, st, Number(s.input.value), now);
      if (next !== null) setSlider(s, next);
    }
    if (this.seenLightning !== st.lightning) {
      this.seenLightning = st.lightning;
      this.lightning.setAttribute("aria-checked", String(st.lightning));
    }
    this.lightningField.classList.toggle("is-disabled", st.storm <= 0);
  }
}

/** The play HUD's weather: a tool bar button showing the weather, and its popover of the fields. */
export class WeatherBar {
  readonly btn: HTMLButtonElement;
  /** The popover: a direct child of the HUD root, which `hud.css` gives pointer events. */
  readonly el: HTMLElement;
  private readonly panel: WeatherPanel;
  private readonly season: SeasonPanel;
  private readonly glyph: HTMLElement;
  private shownIcon = "";
  private shownLabel = "";
  private isOpen = false;

  constructor(hw: Pick<HexWorld, "cmd">) {
    this.panel = new WeatherPanel(hw);
    this.season = new SeasonPanel(hw);
    this.glyph = h("span", { class: "weather__icon" });
    this.btn = h(
      "button",
      {
        class: "tool weather",
        type: "button",
        "data-action": "weather",
        "data-tip": "Weather||Rain, snow, fog, storms and season",
        "aria-label": "Weather, Clear",
        "aria-expanded": "false",
        "aria-haspopup": "dialog",
      },
      this.glyph,
    );
    this.el = h(
      "section",
      { class: "clock-pop", role: "dialog", "aria-label": "Weather and season" },
      ...this.panel.fields,
      ...this.season.fields,
    );
    this.paint(undefined);
  }

  get open(): boolean {
    return this.isOpen;
  }

  set open(v: boolean) {
    if (v === this.isOpen) return;
    this.isOpen = v;
    this.el.classList.toggle("is-open", v);
    this.btn.classList.toggle("is-on", v);
    this.btn.setAttribute("aria-expanded", String(v));
    if (v) {
      this.panel.reset();
      this.season.reset();
      const r = this.btn.getBoundingClientRect();
      this.el.style.left = `${Math.round(Math.max(8, r.right - this.el.offsetWidth))}px`;
      this.el.style.top = `${Math.round(r.bottom + 10)}px`;
    }
  }

  holds(t: EventTarget | null): boolean {
    return t instanceof Node && (this.btn.contains(t) || this.el.contains(t));
  }

  /** Engine state for this frame: the button always, the fields while open. */
  render(st: WeatherState | undefined, season?: SeasonState): void {
    this.paint(st);
    if (this.isOpen && st) this.panel.follow(st);
    if (this.isOpen && season) this.season.follow(season);
  }

  private paint(st: WeatherState | undefined): void {
    const text = weatherLabel(st);
    if (text !== this.shownLabel) {
      this.shownLabel = text;
      this.btn.setAttribute("aria-label", `Weather, ${text}`);
    }
    const id = `wx-${weatherIcon(st)}`;
    if (id !== this.shownIcon) {
      this.shownIcon = id;
      this.glyph.replaceChildren(icon(id));
    }
  }
}
