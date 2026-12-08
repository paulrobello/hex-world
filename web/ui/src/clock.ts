// The play HUD's clock (owner 2026-12-08: the time of day must be reachable outside photo mode): a
// tool bar button showing the hour, which opens a small popover with the photo panel's Time of day
// fields (`TodPanel`, the same `photo-tod-model.ts` rules). The engine owns the clock; both surfaces
// send `set_time_of_day` and follow `play.time_of_day`.
import type { HexWorld, TimeOfDayState } from "./bridge.ts";
import { h } from "./dom.ts";
import { icon } from "./icons.ts";
import { TodPanel } from "./photo.ts";
import { dayIcon, hourLabel } from "./photo-tod-model.ts";

export class Clock {
  /** The tool bar button. */
  readonly btn: HTMLButtonElement;
  /** The popover: a direct child of the HUD root, which `hud.css` gives pointer events. */
  readonly el: HTMLElement;
  private readonly panel: TodPanel;
  private readonly label: HTMLElement;
  private readonly glyph: HTMLElement;
  private shownIcon = "";
  private shownLabel = "";
  private isOpen = false;
  private fresh = true;

  constructor(hw: Pick<HexWorld, "cmd">) {
    this.panel = new TodPanel(hw);
    this.glyph = h("span", { class: "clock__icon" });
    this.label = h("span", { class: "clock__hour" }, "12:00");
    this.btn = h(
      "button",
      {
        class: "tool clock",
        type: "button",
        "data-action": "clock",
        "data-tip": "Time of day||Hour, Auto and day length",
        "aria-label": "Time of day, 12:00",
        "aria-expanded": "false",
        "aria-haspopup": "dialog",
      },
      this.glyph,
      this.label,
    );
    this.el = h("section", { class: "clock-pop", role: "dialog", "aria-label": "Time of day" }, ...this.panel.fields);
    this.paint(12);
  }

  get open(): boolean {
    return this.isOpen;
  }

  set open(v: boolean) {
    if (v === this.isOpen) return;
    this.isOpen = v;
    this.fresh = v;
    this.el.classList.toggle("is-open", v);
    this.btn.classList.toggle("is-on", v);
    this.btn.setAttribute("aria-expanded", String(v));
    if (v) {
      this.panel.reset();
      const r = this.btn.getBoundingClientRect();
      // Right edge on the button's, so the popover leans away from the Tiles sheet on the right.
      this.el.style.left = `${Math.round(Math.max(8, r.right - this.el.offsetWidth))}px`;
      this.el.style.top = `${Math.round(r.bottom + 10)}px`;
    }
  }

  /** Whether `t` is inside the button or the popover. */
  holds(t: EventTarget | null): boolean {
    return t instanceof Node && (this.btn.contains(t) || this.el.contains(t));
  }

  /** Engine state for this frame: the button's hour and icon always, the fields while open. */
  render(st: TimeOfDayState): void {
    this.paint(st.hour);
    if (this.isOpen) {
      this.panel.follow(st, this.fresh);
      this.fresh = false;
    }
  }

  private paint(hour: number): void {
    const text = hourLabel(hour);
    if (text !== this.shownLabel) {
      this.shownLabel = text;
      this.label.textContent = text;
      this.btn.setAttribute("aria-label", `Time of day, ${text}`);
    }
    const id = dayIcon(hour);
    if (id !== this.shownIcon) {
      this.shownIcon = id;
      this.glyph.replaceChildren(icon(id));
    }
  }
}
