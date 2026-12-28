// The play HUD (S2–S7): tool bar, Tiles sheet, the tag beside the ghost, undo/redo toasts, bulldoze,
// first-run callouts and keys. It reads hexWorld.state() and events every frame and acts only
// through bridge commands, so the engine stays the one owner of game state.
import type { AudioApi } from "./audio.ts";
import type { Cell, Command, GameEvent, HexWorld, PlayState, Rect, State } from "./bridge.ts";
import { h, isMac, reduceMotion, retrigger, s, syncReducedMotion } from "./dom.ts";
import { icon } from "./icons.ts";
import { Rebuild } from "./loading.ts";
import { type Note, type Persistence, stateWords } from "./persist.ts";
import { type TileMap, cellKey, cutOff, tunnelCover, diffTiles, tileRise, tileMap } from "./rules.ts";
import { Clock } from "./clock.ts";
import { WeatherBar } from "./weather.ts";
import { Photo } from "./photo.ts";
import { DebugHud } from "./debug.ts";
import { Settings } from "./settings.ts";
import { SheetController } from "./sheet-controller.ts";
import { type EscapeStep, type KeyFlags, keyAction } from "./key-model.ts";
import { type PlacedNote, type RefusalNote, type TagPart, tagModel } from "./tag-model.ts";
import { Walk } from "./walk.ts";
import { actionText, bulldozeRefusal, plural, replaceRefusal, tileName } from "./words.ts";
import { Worlds } from "./worlds.ts";
import { readStored, writeStored } from "./storage.ts";

const MOD = isMac() ? "⌘" : "Ctrl+";
const HINTS_KEY = "hexWorld.hints";
const TOAST_MS = 4000;
const PLACED_TAG_MS = 1100;
const ROTATE_REPEAT_MS = 250;

const sameCell = (a: Cell | null | undefined, b: Cell | null | undefined): boolean =>
  !!a && !!b && a.q === b.q && a.r === b.r;

function isTypingTarget(target: HTMLElement | null): boolean {
  return !!target?.closest?.("input:not([type=range]), textarea, [contenteditable=true]");
}

function settingsOwnsControlKey(settings: Settings, target: HTMLElement | null, key: string): boolean {
  return settings.holds(target) && /^(Tab|Enter| |Arrow\w+|Home|End|PageUp|PageDown)$/.test(key);
}

function settingsOwnsListKey(settings: Settings, target: HTMLElement | null): boolean {
  return settings.holds(target) && !!target?.closest?.("[role=listbox]");
}

interface Tool {
  btn: HTMLButtonElement;
}

export class Hud {
  private readonly root: HTMLElement;
  private readonly inventory: SheetController;
  private readonly tools = new Map<string, Tool>();
  private readonly tiles: HTMLElement;
  private readonly worldBtn: HTMLButtonElement;
  private readonly worldName: HTMLElement;
  private readonly saveState: HTMLElement;
  private persist: Persistence | null = null;
  private worlds: Worlds | null = null;
  private saveSig = "";
  private readonly tag: HTMLElement;
  private readonly toast: HTMLElement;
  private readonly live: HTMLElement;
  private readonly tip: HTMLElement;
  private readonly callout: HTMLElement;
  private readonly leader: SVGElement;
  private readonly canvas: HTMLCanvasElement | null;
  private readonly photo: Photo;
  private readonly settings: Settings;
  private readonly debugHud = new DebugHud();
  private readonly rebuild = new Rebuild();
  private readonly walk: Walk;
  private readonly clock: Clock;
  private readonly weather: WeatherBar;

  private st: PlayState | null = null;
  private pending: GameEvent[] = [];
  private map: TileMap = new Map();
  private tilesRev = 0;
  private hidden = false;
  private pointerOff = true;
  private lastRotate = 0;
  private lastLevel = 0;
  private lastShape = 0;
  private placed: PlacedNote | null = null;
  private refusal: RefusalNote | null = null;
  private toastState: { verb: string; count: number } | null = null;
  private toastTimer = 0;
  private tipTimer = 0;
  private hint = -1;
  private hintTimer = 0;

  private readonly hw: HexWorld;

  constructor(host: HTMLElement, hw: HexWorld, audio: AudioApi | null = null) {
    this.hw = hw;
    this.root = host;
    this.canvas = document.querySelector<HTMLCanvasElement>("canvas#hex-world");
    this.inventory = new SheetController(
      (command) => this.cmd(command),
      (id) => this.selectTile(id),
      () => this.fire("inventory"),
    );
    this.tiles = h("span", {}, "1 tile");
    this.worldName = h("b", {}, "World");
    this.saveState = h("span", { class: "save-state", "data-state": "none" });
    this.worldBtn = h("button", { class: "bar__world", type: "button", "aria-expanded": "false" });
    this.tag = h("div", { class: "ghost-tag is-gone", "aria-hidden": "true" });
    this.toast = h("div", { class: "toast", "data-region": "toast", role: "status", "aria-live": "polite" });
    this.live = h("p", { class: "sr", "aria-live": "polite" });
    this.tip = h("div", { class: "tip", role: "tooltip" });
    this.callout = h("div", { class: "callout", role: "status" });
    this.leader = s("svg", { class: "leader", "aria-hidden": "true" }, s("path"), s("circle", { r: 4 }));
    const showUi = h("button", { class: "show-ui", type: "button" }, icon("eye"), "Show UI ", h("kbd", {}, "H"));
    showUi.addEventListener("click", () => this.setHidden(false));
    this.clock = new Clock(hw);
    this.weather = new WeatherBar(hw);
    this.root.append(
      this.bar(),
      this.clock.el,
      this.weather.el,
      this.inventory.sheet.el,
      this.tag,
      this.toast,
      this.live,
      showUi,
      this.callout,
      this.leader,
      this.tip,
    );
    this.photo = new Photo(hw);
    // Quality and tilt-shift travel in the save, so a change there queues an autosave.
    this.settings = new Settings(
      hw,
      audio,
      () => this.toggleSettings(),
      () => this.persist?.settingsChanged(),
      this.rebuild,
    );
    this.root.append(this.debugHud.labels, this.debugHud.perf, this.settings.el, this.rebuild.el);
    document.body.append(this.photo.root);
    this.walk = new Walk(hw, this.canvas);
    document.body.append(this.walk.root);
    this.wireInput();
    const done = Number(readStored(HINTS_KEY) ?? 0);
    if (done < HINTS.length) this.hint = done;
  }

  // ---------- Commands ----------
  private cmd(c: Command | Command[]): void {
    this.hw.cmd(c);
  }

  private selectTile(id: string): void {
    this.cmd({ cmd: "select_tile", id });
  }

  private toggleSheet(): void {
    this.inventory.toggle();
  }

  private rotate(back: boolean): void {
    const st = this.st;
    if (!st) return;
    this.fire("rotate");
    // One press, one engine step: the engine skips rotations that repeat an orientation (PRD §4.7 Q6).
    this.inventory.turns += back ? -1 : 1;
    this.cmd({ cmd: "rotate", dir: back ? "ccw" : "cw" });
    this.advanceHint("rotate");
  }

  /** E/Q: the ghost one level up or down; the engine clamps at the highest and lowest legal level. */
  private level(up: boolean): void {
    if (!this.st?.ghost) return;
    this.cmd({ cmd: "level", dir: up ? "up" : "down" });
  }

  /** T/Shift+T: the ghost's next or previous group member on its level; a lone tile stays put. */
  private shape(back: boolean): void {
    if (!this.st?.ghost) return;
    this.cmd({ cmd: "shape", dir: back ? "prev" : "next" });
  }

  // ---------- Worlds: autosave, saved worlds and files (S10) ----------
  /** Wires persistence in once storage has answered: the bar's save state and the Worlds sheet. */
  attach(p: Persistence): void {
    this.persist = p;
    const worlds = new Worlds(p, () => this.toggleWorlds(false));
    worlds.onWantOpen = () => this.toggleWorlds(true);
    this.worlds = worlds;
    this.root.append(worlds.el, worlds.menuEl);
    this.settings.attachWorld(p);
    this.syncWorld();
  }

  private toggleWorlds(open = !this.worlds?.open): void {
    if (!this.worlds) return;
    if (open && this.settings.open) this.toggleSettings();
    this.worlds.open = open;
    this.worldBtn.setAttribute("aria-expanded", String(open));
    this.worldBtn.classList.toggle("is-on", open);
  }

  /** Opens the Worlds sheet (the safe start does: the last world must stay reachable). */
  openWorlds(): void {
    this.toggleWorlds(true);
  }

  /** The bar title: world name, tile count and autosave state (owner Q3), and the open sheet. */
  syncWorld(): void {
    const p = this.persist;
    if (!p) return;
    const sig = `${p.current.name}|${p.state}`;
    if (sig !== this.saveSig) {
      this.saveSig = sig;
      this.worldName.textContent = p.current.name;
      const st = this.saveState;
      // All three words stack in one grid cell, so the bar keeps its width as the state changes.
      if (!st.childElementCount)
        st.append(
          h("span", { "data-s": "saved" }, h("i", { class: "save-dot", "aria-hidden": "true" }), stateWords("saved")),
          h("span", { "data-s": "saving" }, h("i", { class: "save-dot", "aria-hidden": "true" }), stateWords("saving")),
          h("span", { "data-s": "off" }, icon("alert", "ic ic--xs"), stateWords("off")),
        );
      st.dataset.state = p.state;
      this.worldBtn.setAttribute(
        "aria-label",
        `Worlds. ${p.current.name}, ${this.tiles.textContent}, ${stateWords(p.state)}`,
      );
    }
    this.worlds?.render();
  }

  /** A margin note bottom left: one at a time, updated in place, gone after 4 s. */
  note(n: Note): void {
    const el = this.toast;
    const text = h("p", {}, h("span", {}, n.text));
    if (n.sub) text.append(h("small", {}, n.sub));
    const parts: Node[] = [icon(n.icon), text];
    if (n.action) {
      const btn = h("button", { class: "toast__action", type: "button" }, n.action);
      btn.addEventListener("click", () => {
        el.classList.remove("is-shown");
        n.onAction?.();
      });
      parts.push(btn);
    }
    this.toastState = null;
    el.classList.remove("toast--ok", "toast--bad", "toast--caution");
    if (n.tone) el.classList.add(`toast--${n.tone}`);
    el.replaceChildren(...parts);
    if (!el.classList.contains("is-shown")) {
      void el.offsetWidth;
      el.classList.add("is-shown");
    }
    this.say(n.sub ? `${n.text}. ${n.sub}` : n.text);
    this.armToast();
  }

  // ---------- Tool bar ----------
  private bar(): HTMLElement {
    const world = this.worldBtn;
    world.dataset.tip = "Worlds||Save, load, export and import";
    world.append(this.worldName, h("span", {}, this.tiles, " · ", this.saveState));
    world.addEventListener("click", () => this.toggleWorlds());
    const bar = h("nav", { class: "bar", "data-region": "bar", "aria-label": "Tools" }, world, rule());
    const add = (a: string, ic: string, label: string, key: string, tip: string, aria?: string) => {
      const btn = h("button", { class: "tool", type: "button", "data-action": a, "data-tip": tip, "aria-label": aria });
      btn.append(icon(ic));
      if (label) btn.append(h("span", {}, label));
      if (key) btn.append(h("kbd", {}, key));
      btn.addEventListener("click", (e) => this.onTool(a, e.shiftKey));
      this.tools.set(a, { btn });
      bar.append(btn);
    };
    add("place", "place", "Place", "", "Place|Click");
    add(
      "rotate",
      "rotate",
      "Rotate",
      "R",
      "Rotate|R|Shift+R turns back, T changes the shape, E and Q raise and lower",
      "Rotate",
    );
    add("undo", "undo", "Undo", `${MOD}Z`, `Undo|${MOD}Z`, "Undo");
    add("redo", "redo", "", "", `Redo|${isMac() ? "⇧⌘Z" : "Ctrl+Shift+Z"}`, "Redo");
    add("bulldoze", "bulldoze", "Bulldoze", "B", "Bulldoze|B", "Bulldoze");
    bar.append(rule());
    add("inventory", "inventory", "Tiles", "Tab", "Tiles|Tab", "Tiles, Tab");
    bar.append(rule());
    this.clock.btn.addEventListener("click", () => this.toggleClock());
    bar.append(this.clock.btn);
    this.weather.btn.addEventListener("click", () => this.toggleWeather());
    bar.append(this.weather.btn);
    add("walk", "walk", "", "", "Walk around|F|First person: WASD walks, Esc leaves", "Walk around, F");
    add("photo", "photo", "", "", "Photo mode|P", "Photo mode, P");
    add("settings", "settings", "", "", "Settings", "Settings");
    return bar;
  }

  private onTool(a: string, shift: boolean): void {
    const st = this.st;
    if (!st || this.tools.get(a)?.btn.getAttribute("aria-disabled") === "true") return;
    if (a === "place") {
      if (st.tool !== "place") this.cmd({ cmd: "set_tool", mode: "place" });
      this.fire("place");
    } else if (a === "rotate") this.rotate(shift);
    else if (a === "undo") this.history(false);
    else if (a === "redo") this.history(true);
    else if (a === "bulldoze") this.toggleBulldoze();
    else if (a === "inventory") this.toggleSheet();
    else if (a === "photo") this.togglePhoto();
    else if (a === "walk") this.enterWalk();
    else if (a === "settings") this.toggleSettings();
  }

  /** The clock popover beside the bar; it closes when a sheet in the right margin opens. */
  private toggleClock(open = !this.clock.open): void {
    this.clock.open = open;
    if (open) this.weather.open = false;
    if (open) {
      clearTimeout(this.tipTimer);
      this.tip.classList.remove("is-shown");
    }
  }

  /** The weather popover beside the bar, as the clock's; one of the two is open at a time. */
  private toggleWeather(open = !this.weather.open): void {
    this.weather.open = open;
    if (open) {
      this.clock.open = false;
      clearTimeout(this.tipTimer);
      this.tip.classList.remove("is-shown");
    }
  }

  private togglePhoto(): void {
    this.toggleClock(false);
    this.toggleWeather(false);
    this.fire("photo");
    if (this.settings.open) this.toggleSettings();
    this.toggleWorlds(false);
    this.cmd({ cmd: "toggle", what: "photo" });
  }

  /** Leaves the sheets to the walk hint and asks the engine for first person. */
  private enterWalk(): void {
    this.toggleClock(false);
    this.toggleWeather(false);
    this.fire("walk");
    if (this.settings.open) this.toggleSettings();
    this.toggleWorlds(false);
    clearTimeout(this.tipTimer);
    this.tip.classList.remove("is-shown");
    this.walk.set(true);
  }

  private toggleSettings(): void {
    const returnFocus = this.settings.holds(document.activeElement);
    this.settings.open = !this.settings.open;
    if (returnFocus) this.tools.get("settings")?.btn.focus({ preventScroll: true });
    // Settings and Worlds share the right margin: one at a time.
    if (this.settings.open) this.toggleWorlds(false);
    this.tools.get("settings")?.btn.classList.toggle("is-on", this.settings.open);
  }

  private history(redo: boolean): void {
    const st = this.st;
    if (!st || !(redo ? st.can_redo : st.can_undo)) return;
    this.fire(redo ? "redo" : "undo");
    this.cmd({ cmd: redo ? "redo" : "undo" });
  }

  private toggleBulldoze(): void {
    this.fire("bulldoze");
    this.cmd({ cmd: "toggle", what: "bulldoze" });
  }

  private fire(a: string): void {
    const b = this.tools.get(a)?.btn;
    if (b && !reduceMotion()) retrigger(b, "is-fired");
  }

  private syncBar(st: PlayState): void {
    const t = (a: string) => this.tools.get(a)!.btn;
    t("place").classList.toggle("is-active", st.tool === "place");
    t("bulldoze").classList.toggle("is-active", st.tool === "bulldoze");
    t("inventory").classList.toggle("is-on", this.inventory.open);
    for (const [a, can, none] of [
      ["undo", st.can_undo, "Nothing to undo"],
      ["redo", st.can_redo, "Nothing to redo"],
    ] as const) {
      const b = t(a);
      b.setAttribute("aria-disabled", String(!can));
      b.dataset.tip = can ? (a === "undo" ? `Undo|${MOD}Z` : `Redo|${isMac() ? "⇧⌘Z" : "Ctrl+Shift+Z"}`) : none;
    }
    const n = st.tiles.length;
    const text = plural(n, "tile");
    if (this.tiles.textContent !== text) this.tiles.textContent = text;
  }

  // ---------- Frame ----------
  /** Out of the play scenario: forget the game, so keys pass through to the engine again. */
  sleep(): void {
    this.st = null;
    this.pending = [];
  }

  onEvents(batch: GameEvent[]): void {
    this.pending.push(...batch);
    this.photo.onEvents(batch);
    this.walk.onEvents(batch);
  }

  render(st: PlayState, state: State = {}): void {
    syncReducedMotion(st.reduced_motion);
    this.rebuild.render(state.tier);
    this.photo.render(st.photo_mode, state.photo, st.time_of_day, st.weather);
    this.clock.render(st.time_of_day);
    this.weather.render(st.weather, state.season);
    if (st.photo_mode || st.walk_mode) {
      this.toggleClock(false);
      this.toggleWeather(false);
    }
    this.walk.render(st.walk_mode, st.photo_mode, state.walk);
    this.root.classList.toggle("is-walking", st.walk_mode);
    this.settings.render(state.tilt, state.tier, state.grade, state.grass, state.walk, state.debug, state.frame_cap);
    this.debugHud.render(this.hw, state, st);
    this.root.classList.toggle("is-photo", st.photo_mode);
    const prev = this.st;
    this.st = st;
    const events = this.pending;
    this.pending = [];
    const now = performance.now();

    const changed =
      !prev ||
      prev.tiles.length !== st.tiles.length ||
      events.some(
        (e) =>
          e.type === "tilePlaced" ||
          e.type === "tileReplaced" ||
          e.type === "tileBulldozed" ||
          e.type === "undone" ||
          e.type === "redone" ||
          e.type === "loaded",
      );
    const before = this.map;
    if (changed) {
      this.map = tileMap(st.tiles);
      this.tilesRev++;
    }
    for (const e of events) this.onEvent(e, before, now);

    if (this.inventory.sync(st, this.map, this.pointerOff)) this.advanceHint("hover");

    this.syncBar(st);
    this.syncWorld();
    this.inventory.render(st, this.tilesRev);
    this.renderTag(st, now);
    this.root.classList.toggle("is-hidden", this.hidden || st.photo_mode || st.walk_mode);
    this.renderHint(st);
  }

  private onEvent(e: GameEvent, before: TileMap, now: number): void {
    switch (e.type) {
      case "tilePlaced":
        this.placed = { cell: e, level: e.level, text: `Placed ${tileName(e.tile)}`, until: now + PLACED_TAG_MS };
        this.refusal = null;
        this.fire("place");
        this.say(`Placed ${tileName(e.tile)}.`);
        this.advanceHint("place");
        break;
      case "tileReplaced": {
        const text = `Replaced ${tileName(e.replaced)} with ${tileName(e.tile)}`;
        this.placed = { cell: e, level: e.level, text, until: now + PLACED_TAG_MS };
        this.refusal = null;
        this.fire("place");
        this.say(`${text}.`);
        break;
      }
      case "placementRefused": {
        const text = replaceRefusal(
          e.tile,
          this.map.get(cellKey(e)),
          e.reason,
          this.coverCells().has(cellKey(e)),
          e.code,
        );
        this.refusal = { cell: e, tile: e.tile, text, until: now + 2000 };
        if (!reduceMotion()) retrigger(this.tag, "is-pulse");
        this.say(`${tileName(e.tile)} doesn't fit here. ${text}`);
        break;
      }
      case "bulldozeRefused":
        this.fire("bulldoze");
        if (!reduceMotion()) retrigger(this.tag, "is-pulse");
        this.say(bulldozeRefusal(e.reason, cutOff(this.map, e)).head);
        break;
      case "tileBulldozed":
        this.showToast({ text: `Removed ${tileName(e.tile)}`, icon: "bulldoze", action: "Undo", redo: false });
        this.toastState = null;
        break;
      case "undone":
      case "redone": {
        const redo = e.type === "redone";
        const verb = redo ? "Redid" : "Undid";
        const visible = this.toast.classList.contains("is-shown");
        const count = visible && this.toastState?.verb === verb ? this.toastState.count + 1 : 1;
        this.toastState = { verb, count };
        const what = actionText(diffTiles(before, this.map), redo);
        const text = count > 1 ? `${verb} ${count} actions` : `${verb}: ${what}`;
        this.showToast({ text, icon: redo ? "redo" : "undo", action: redo ? "Undo" : "Redo", redo: !redo, count });
        this.say(`${verb} ${what}.`);
        if (!redo) this.advanceHint("undo");
        break;
      }
      case "toolChanged":
        if (e.mode === "bulldoze") this.advanceHint("bulldoze");
        break;
      case "loaded":
        // A different world: nothing pointed at, placed or refused carries over.
        this.inventory.slot = null;
        this.placed = null;
        this.refusal = null;
        this.inventory.turns = 0;
        break;
      default:
        break;
    }
  }

  private coverRev = -1;
  private cover = new Set<string>();
  /** The cells under a complete tunnel's cover, recomputed only when the tiles change. */
  private coverCells(): Set<string> {
    if (this.coverRev !== this.tilesRev) {
      this.cover = tunnelCover(this.map);
      this.coverRev = this.tilesRev;
    }
    return this.cover;
  }

  private say(msg: string): void {
    this.live.textContent = msg;
  }

  // ---------- Tag beside the ghost or the bulldoze target ----------
  private renderTag(st: PlayState, now: number): void {
    const tag = this.tag;
    if (this.placed && now > this.placed.until) this.placed = null;
    if (this.refusal && now > this.refusal.until) this.refusal = null;
    const model = tagModel(st, this.map, this.placed, this.refusal, () => this.coverCells(), now);
    if (!model) {
      tag.classList.add("is-gone");
      tag.dataset.sig = "";
      return;
    }
    const { cell, level } = model;
    if (tag.dataset.sig !== model.sig) {
      tag.dataset.sig = model.sig;
      tag.replaceChildren(...model.parts.map(tagPartNode));
      tag.classList.toggle("ghost-tag--bad", model.bad);
      tag.classList.toggle("is-stacked", model.stacked);
      tag.setAttribute("aria-label", tag.textContent ?? "");
    }
    // A hillside or ramp stands up to one level above its own, so the tag anchors at its high side.
    const ghostTile = st.tool === "place" && st.ghost && sameCell(st.ghost, cell) ? st.ghost.tile : null;
    const rise = tileRise(ghostTile ?? this.map.get(cellKey(cell))?.tile ?? "");
    const rect = this.hw.cellRect(cell.q, cell.r, level, rise);
    if (!rect) {
      tag.classList.add("is-gone");
      return;
    }
    this.placeTag(rect);
    tag.classList.remove("is-gone");
  }

  private placeTag(rect: Rect): void {
    const [l, t, r, b] = rect;
    const w = this.tag.offsetWidth;
    const hgt = this.tag.offsetHeight;
    const panel = this.worlds?.open ? this.worlds.el : this.inventory.open ? this.inventory.sheet.el : null;
    const limit = innerWidth - (panel && !this.hidden ? panel.offsetWidth + 40 : 20);
    let x = r + 14;
    let y = (t + b) / 2 - hgt / 2;
    if (x + w > limit) {
      x = Math.max(20, Math.min(limit - w, (l + r) / 2 - w / 2));
      y = b + 12;
    }
    y = Math.max(84, Math.min(innerHeight - hgt - 20, y));
    this.tag.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
  }

  // ---------- Toast ----------
  private showToast(o: { text: string; icon: string; action: string; redo: boolean; count?: number }): void {
    const el = this.toast;
    const btn = h("button", { class: "toast__action", type: "button" }, o.action);
    btn.addEventListener("click", () => this.history(o.redo));
    const line = h("span", {});
    if ((o.count ?? 1) > 1) line.append(h("span", { class: "toast__count" }, String(o.count)));
    line.append(o.text);
    el.classList.remove("toast--ok", "toast--bad", "toast--caution");
    el.replaceChildren(icon(o.icon), h("p", {}, line), btn);
    if (!el.classList.contains("is-shown")) {
      void el.offsetWidth;
      el.classList.add("is-shown");
    }
    this.armToast();
  }

  private armToast(): void {
    clearTimeout(this.toastTimer);
    this.toastTimer = window.setTimeout(() => {
      this.toast.classList.remove("is-shown");
      this.toastState = null;
    }, TOAST_MS);
  }

  // ---------- First-run callouts ----------
  private advanceHint(ev: string): void {
    const h0 = HINTS[this.hint];
    if (!h0?.done.includes(ev)) return;
    this.hint++;
    writeStored(HINTS_KEY, String(this.hint));
    this.callout.classList.remove("is-shown");
    this.leader.classList.remove("is-shown");
    clearTimeout(this.hintTimer);
    this.hintTimer = 0;
  }

  private renderHint(st: PlayState): void {
    const hint = HINTS[this.hint];
    const shown = this.callout.classList.contains("is-shown");
    if (!hint) return;
    // The clock and weather popovers open where a callout may sit.
    const covered = this.hidden || this.weather.open || this.clock.open;
    const anchor = !covered && hint.when(st) ? hint.anchor(this, st) : null;
    if (!anchor) {
      if (shown) {
        this.callout.classList.remove("is-shown");
        this.leader.classList.remove("is-shown");
      }
      clearTimeout(this.hintTimer);
      this.hintTimer = 0;
      return;
    }
    if (!shown && !this.hintTimer) {
      // A callout appears after 1.5 s of calm, never mid-action.
      this.hintTimer = window.setTimeout(
        () => {
          this.hintTimer = 0;
          if (this.st) this.callout.replaceChildren(...hint.body(this.st));
          this.callout.classList.add("is-shown");
          this.leader.classList.add("is-shown");
        },
        reduceMotion() ? 0 : 1500,
      );
    }
    if (shown) this.drawLeader(anchor, hint.offset);
  }

  private drawLeader(a: [number, number], off: [number, number]): void {
    const box = this.callout;
    const w = box.offsetWidth;
    const hh = box.offsetHeight;
    const x = Math.max(20, Math.min(innerWidth - w - 20, a[0] + off[0]));
    const y = Math.max(84, Math.min(innerHeight - hh - 20, a[1] + off[1]));
    box.style.transform = `translate(${Math.round(x)}px, ${Math.round(y)}px)`;
    const sx = x + w < a[0] ? x + w : x > a[0] ? x : x + w / 2;
    const sy = y + hh < a[1] ? y + hh : y > a[1] ? y : y + hh / 2;
    this.leader
      .querySelector("path")!
      .setAttribute("d", `M${sx},${sy} C${(sx + a[0]) / 2},${sy} ${a[0]},${(sy + a[1]) / 2} ${a[0]},${a[1]}`);
    const c = this.leader.querySelector("circle")!;
    c.setAttribute("cx", String(a[0]));
    c.setAttribute("cy", String(a[1]));
  }

  /** Centre of a cell on screen, for callouts. */
  cellCentre(c: Cell): [number, number] | null {
    const t = this.map.get(cellKey(c));
    const r = this.hw.cellRect(c.q, c.r, t?.level ?? 0, tileRise(t?.tile ?? ""));
    return r ? [(r[0] + r[2]) / 2, (r[1] + r[3]) / 2] : null;
  }

  toolAnchor(a: string): [number, number] | null {
    const b = this.tools.get(a)?.btn.getBoundingClientRect();
    return b ? [b.left + b.width / 2, b.bottom + 2] : null;
  }

  tagAnchor(): [number, number] | null {
    if (this.tag.classList.contains("is-gone")) return null;
    const k = this.tag.querySelector("kbd")?.getBoundingClientRect();
    return k ? [k.left + k.width / 2, k.bottom + 2] : null;
  }

  // ---------- Input ----------
  private wireInput(): void {
    // Game keys belong to the overlay: caught at the window before the canvas (and Bevy) sees
    // them, then sent as commands, so one press acts once. Camera keys (WASD, arrows) pass through.
    addEventListener("keydown", (e) => this.onKey(e), { capture: true });
    // A press anywhere outside the clock button and its popover closes the popover.
    addEventListener(
      "pointerdown",
      (e) => {
        if (this.clock.open && !this.clock.holds(e.target)) this.toggleClock(false);
        if (this.weather.open && !this.weather.holds(e.target)) this.toggleWeather(false);
      },
      { capture: true },
    );
    // Keep keyboard focus on the canvas when a HUD control is clicked, so WASD keeps panning.
    this.root.addEventListener("mousedown", (e) => {
      if ((e.target as Element).closest("button, [data-tip]")) e.preventDefault();
    });
    this.root.addEventListener(
      "wheel",
      (e) => {
        if (!e.ctrlKey && !e.metaKey) return;
        e.preventDefault();
        if (this.st?.ghost && !this.rebuild.active) this.rotate(e.deltaY > 0);
      },
      { passive: false },
    );
    // Ctrl+click is the macOS context menu. The engine reads a left press with Ctrl or Cmd held as
    // a replace; when the browser reports that click as the right button, the overlay sends it.
    let downButton = -1;
    this.canvas?.addEventListener("pointerdown", (e) => {
      downButton = e.button;
    });
    this.canvas?.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      const st = this.st;
      if (isMac() && e.ctrlKey && downButton === 2 && st?.tool === "place" && !st.photo_mode && st.hovered)
        this.cmd({ cmd: "replace", q: st.hovered.q, r: st.hovered.r });
      downButton = -1;
    });
    this.canvas?.addEventListener("pointerleave", () => {
      this.pointerOff = true;
    });
    this.canvas?.addEventListener("pointerenter", () => {
      this.pointerOff = false;
      this.inventory.hoverResent = false;
    });
    // Tooltips: name and key after 350 ms of hover, at once on keyboard focus.
    this.root.addEventListener("pointerover", (e) => {
      const t = (e.target as Element).closest<HTMLElement>("[data-tip]");
      if (!t) return;
      clearTimeout(this.tipTimer);
      this.tipTimer = window.setTimeout(() => this.showTip(t), 350);
    });
    this.root.addEventListener("pointerout", (e) => {
      if ((e.target as Element).closest("[data-tip]")) {
        clearTimeout(this.tipTimer);
        this.tip.classList.remove("is-shown");
      }
    });
    this.root.addEventListener("focusin", (e) => {
      const t = (e.target as Element).closest<HTMLElement>("[data-tip]");
      if (t?.matches(":focus-visible")) this.showTip(t);
    });
    this.root.addEventListener("focusout", () => this.tip.classList.remove("is-shown"));
    this.toast.addEventListener("mouseenter", () => clearTimeout(this.toastTimer));
    this.toast.addEventListener("mouseleave", () => this.armToast());
  }

  showTip(el: HTMLElement): void {
    if (this.clock.open && this.clock.holds(el)) return;
    if (this.weather.open && this.weather.holds(el)) return;
    const [name, key, note] = (el.dataset.tip ?? "").split("|");
    if (!name) return;
    this.tip.replaceChildren(name);
    if (key) this.tip.append(h("kbd", {}, key));
    if (note) this.tip.append(h("small", {}, note));
    const r = el.getBoundingClientRect();
    const x = Math.min(innerWidth - this.tip.offsetWidth - 8, r.left);
    this.tip.style.transform = `translate(${Math.round(x)}px, ${Math.round(r.bottom + 8)}px)`;
    this.tip.classList.add("is-shown");
  }

  private setHidden(v: boolean): void {
    this.hidden = v;
    this.root.classList.toggle("is-hidden", v);
  }

  private onKey(e: KeyboardEvent): void {
    // A quality change in flight holds every key press from the world and the HUD; releases pass,
    // so a camera key held into it does not stick.
    if (this.rebuild.active) {
      e.preventDefault();
      e.stopImmediatePropagation();
      return;
    }
    const st = this.st;
    if (!st || e.altKey) return;
    // Typing (a world name) keeps every key, game keys included.
    const target = e.target as HTMLElement | null;
    if (isTypingTarget(target)) return;
    // Inside Settings, Tab walks its controls and Enter, Space and arrows act on them; Esc still closes.
    if (settingsOwnsControlKey(this.settings, target, e.key)) return;
    // The clock popover: Esc closes it, and its slider, switch and day length keep their own keys.
    if (this.clock.open && e.key === "Escape" && !st.photo_mode && !st.walk_mode) {
      e.preventDefault();
      e.stopImmediatePropagation();
      this.toggleClock(false);
      this.clock.btn.focus({ preventScroll: true });
      return;
    }
    if (
      this.clock.open &&
      this.clock.el.contains(target) &&
      /^(Tab|Enter| |Arrow\w+|Home|End|PageUp|PageDown)$/.test(e.key)
    )
      return;
    // The weather popover, as the clock's.
    if (this.weather.open && e.key === "Escape" && !st.photo_mode && !st.walk_mode) {
      e.preventDefault();
      e.stopImmediatePropagation();
      this.toggleWeather(false);
      this.weather.btn.focus({ preventScroll: true });
      return;
    }
    if (
      this.weather.open &&
      this.weather.el.contains(target) &&
      /^(Tab|Enter| |Arrow\w+|Home|End|PageUp|PageDown)$/.test(e.key)
    )
      return;
    // Inside the Worlds sheet and its row menu, Tab walks the confirm and import panel buttons.
    if (target?.closest?.(".sheet--worlds, .menu") && /^(Tab|Enter| )$/.test(e.key)) return;
    // An open select's list (the colour grade) takes every key: Esc closes it, letters type ahead.
    if (settingsOwnsListKey(this.settings, target)) return;
    const mod = e.ctrlKey || e.metaKey;
    const take = () => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    // Photo mode owns P, Esc and H and swallows the game keys; with a modifier nothing acts (no undo).
    if (st.photo_mode || this.photo.active) {
      if (this.photo.key(e)) take();
      return;
    }
    // Walk mode owns F, Esc and P (photo mode from the walker's eye) and swallows the game keys; WASD,
    // the arrows, Shift and Space walk in the engine, E takes a train or a car and gets off, and R turns the car round.
    if (st.walk_mode || this.walk.on) {
      if (this.walk.key(e)) take();
      return;
    }
    const onRow = (e.target as Element).closest?.(".row");
    const flags: KeyFlags = { worldsOpen: !!this.worlds?.open, settingsOpen: this.settings.open, hidden: this.hidden };
    const action = keyAction(st, flags, e, mod, !!onRow || !!(e.target as Element).closest?.("button"));
    if (mod && action.kind === "ignore") return;
    if (!mod && this.inventory.sheet.handleKey(e)) {
      take();
      return;
    }
    switch (action.kind) {
      case "history":
        take();
        this.history(action.redo);
        return;
      case "cycle_focus":
        take();
        this.cycleFocus(action.back);
        return;
      case "rotate":
        take();
        if (action.repeat && performance.now() - this.lastRotate < ROTATE_REPEAT_MS) return;
        this.lastRotate = performance.now();
        this.rotate(e.shiftKey);
        return;
      case "level":
        take();
        if (action.repeat && performance.now() - this.lastLevel < ROTATE_REPEAT_MS) return;
        this.lastLevel = performance.now();
        this.level(action.up);
        return;
      case "shape":
        take();
        if (action.repeat && performance.now() - this.lastShape < ROTATE_REPEAT_MS) return;
        this.lastShape = performance.now();
        this.shape(action.back);
        return;
      case "toggle_bulldoze":
        take();
        if (!action.repeat) this.toggleBulldoze();
        return;
      case "toggle_photo":
        take();
        if (!action.repeat) this.togglePhoto();
        return;
      case "toggle_hidden":
        take();
        if (!action.repeat) this.setHidden(!this.hidden);
        return;
      case "enter_walk":
        take();
        if (!action.repeat) this.enterWalk();
        return;
      case "escape":
        take();
        this.escape(action.step);
        return;
      case "place_ghost":
        take();
        if (action.at) this.cmd({ cmd: "place", q: action.at.q, r: action.at.r });
        return;
      default:
        return;
    }
  }

  private escape(step: EscapeStep): void {
    switch (step) {
      case "unpin":
        this.cmd({ cmd: "unpin" });
        return;
      case "close_worlds":
        if (!this.worlds?.escape()) this.toggleWorlds(false);
        return;
      case "close_settings":
        if (!this.settings.escape()) this.toggleSettings();
        return;
      case "leave_bulldoze":
        this.cmd({ cmd: "set_tool", mode: "place" });
        return;
      case "show_hud":
        this.setHidden(false);
        return;
      case "clear_slot":
        this.inventory.slot = null;
        return;
    }
  }

  private cycleFocus(back: boolean): void {
    const regions: HTMLElement[] = [...this.root.querySelectorAll<HTMLElement>("[data-region]")].filter(
      (r) => !r.classList.contains("is-closed") && (r !== this.toast || r.classList.contains("is-shown")),
    );
    if (this.hidden) regions.length = 0;
    const all: HTMLElement[] = this.canvas ? [...regions, this.canvas] : regions;
    if (!all.length) return;
    const i = all.findIndex((r) => r.contains(document.activeElement));
    const next = all[(i + (back ? -1 : 1) + all.length) % all.length]!;
    if (next === this.canvas) next.focus();
    else next.querySelector<HTMLElement>("button:not([aria-disabled=true]), [tabindex='0']")?.focus();
  }
}

/** The DOM for one part of a tag's line (`tag-model.ts` decides what the parts are). */
function tagPartNode(p: TagPart): Node {
  switch (p.kind) {
    case "icon":
      return p.cls ? icon(p.name, p.cls) : icon(p.name);
    case "text":
      return h("span", {}, p.text);
    case "fit":
      return h("span", { class: p.tone === "plain" ? "ghost-tag__fit" : `ghost-tag__fit is-${p.tone}` }, p.text);
    case "stack":
      return h("span", { class: "tag-stack" }, h("span", {}, p.head), h("small", {}, p.sub));
    case "kbd":
      return h("kbd", {}, p.key);
  }
}

function rule(): HTMLElement {
  return h("span", { class: "bar__rule", "aria-hidden": "true" });
}

interface Hint {
  done: string[];
  when: (st: PlayState) => boolean;
  anchor: (hud: Hud, st: PlayState) => [number, number] | null;
  offset: [number, number];
  body: (st: PlayState) => (Node | string)[];
}

/** One callout at a time; each leaves on its action and never returns (stored per browser). */
const HINTS: Hint[] = [
  {
    done: ["hover", "place"],
    when: (st) => st.tiles.length === 1 && st.tool === "place",
    anchor: (hud, st) => {
      const west = st.frontier.find((c) => c.q === -1 && c.r === 0) ?? st.frontier[0];
      return west ? hud.cellCentre(west) : null;
    },
    offset: [-170, 150],
    body: (st) => [icon("place"), `Click a dashed slot to pin it, click again to place ${tileName(st.selected)}`],
  },
  {
    done: ["rotate", "place"],
    when: (st) => !!st.ghost,
    anchor: (hud) => hud.tagAnchor(),
    offset: [-60, 60],
    body: () => [h("kbd", {}, "R"), "turns the tile before you place it, ", h("kbd", {}, "T"), "changes its shape"],
  },
  {
    done: ["undo", "place"],
    when: (st) => st.can_undo,
    anchor: (hud) => hud.toolAnchor("undo"),
    offset: [-30, 50],
    body: () => [h("kbd", {}, `${MOD}Z`), "takes it back"],
  },
  {
    done: ["bulldoze"],
    when: (st) => st.tiles.length >= 3,
    anchor: (hud) => hud.toolAnchor("bulldoze"),
    offset: [-30, 50],
    body: () => [h("kbd", {}, "B"), "clears a tile away"],
  },
];
