// The Season fields (P5, owner 2026-12-28): the season, the Auto switch that lets the seasons change on
// their own, and how long each lasts. They sit in the play HUD's weather popover (`weather.ts`). The
// engine owns the season (`state().season`); the fields send `set_season` and follow it.
import type { HexWorld, Season, SeasonLength, SeasonState } from "./bridge.ts";
import { h } from "./dom.ts";
import { seg } from "./photo.ts";
import { SEASON_LENGTHS, SEASONS } from "./season-model.ts";

export class SeasonPanel {
  /** The fields, in order, for the host to place. */
  readonly fields: HTMLElement[];
  private readonly season: ReturnType<typeof seg<Season>>;
  private readonly length: ReturnType<typeof seg<SeasonLength>>;
  private readonly lengthField: HTMLElement;
  private readonly auto: HTMLButtonElement;
  private seen: Pick<SeasonState, "name" | "auto" | "length"> | null = null;

  constructor(hw: Pick<HexWorld, "cmd">) {
    this.season = seg<Season>("Season", [...SEASONS], (season) => hw.cmd({ cmd: "set_season", season, turn: true }));
    this.auto = h("button", {
      class: "switch",
      type: "button",
      role: "switch",
      "aria-checked": "false",
      "aria-label": "Auto season",
    });
    this.auto.addEventListener("click", () => {
      const on = this.auto.getAttribute("aria-checked") !== "true";
      this.syncAuto(on);
      hw.cmd({ cmd: "set_season", auto: on });
    });
    this.length = seg<SeasonLength>("Season length", [...SEASON_LENGTHS], (length) =>
      hw.cmd({ cmd: "set_season", length }),
    );
    this.lengthField = h(
      "div",
      { class: "field field--force" },
      h("span", { class: "field__label" }, "Season length"),
      this.length.el,
      h("span", { class: "field__hint" }, "Play time for one season while Auto season runs."),
    );
    this.season.set("summer");
    this.length.set("min5");
    this.syncAuto(false);
    this.fields = [
      h(
        "div",
        { class: "field field--force field--season" },
        h("span", { class: "field__label" }, "Season"),
        this.season.el,
      ),
      h("div", { class: "field" }, h("span", { class: "field__label" }, "Auto season"), this.auto),
      this.lengthField,
    ];
  }

  /** Forget the engine values last seen, so the next `follow` applies them all. */
  reset(): void {
    this.seen = null;
  }

  /** Each control takes the engine's value when that value changes. */
  follow(st: SeasonState): void {
    if (this.seen?.name !== st.name) this.season.set(st.name);
    if (this.seen?.auto !== st.auto) this.syncAuto(st.auto);
    if (this.seen?.length !== st.length) this.length.set(st.length);
    this.seen = { name: st.name, auto: st.auto, length: st.length };
  }

  private syncAuto(on: boolean): void {
    this.auto.setAttribute("aria-checked", String(on));
    this.lengthField.classList.toggle("is-disabled", !on);
    for (const b of this.length.el.querySelectorAll("button")) b.disabled = !on;
  }
}
