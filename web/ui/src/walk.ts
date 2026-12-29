// First-person walk mode (PRD P8) in the overlay: the hint that replaces the HUD while walking, and
// the page's pointer lock. The engine owns the walker; this layer only sends `walk` commands.
import type { CarLost, CarPaint, GameEvent, HexWorld, MountKind, WalkState } from "./bridge.ts";
import { CAR_PAINT_KEY } from "./car-paint.ts";
import { h } from "./dom.ts";
import { icon } from "./icons.ts";
import { walkKey } from "./key-model.ts";
import { writeStored } from "./storage.ts";
import { lostLine, REFUSED_MS, refusedLine, walkHint } from "./walk-hint.ts";

export class Walk {
  readonly root: HTMLElement;
  private readonly look: HTMLElement;
  private readonly keys: HTMLElement;
  private readonly hw: HexWorld;
  private readonly canvas: HTMLCanvasElement | null;
  /** Walk mode as this layer last asked for it, ahead of the engine's next frame. */
  private wanted = false;
  private engine = false;
  private locked = false;
  /** Photo mode asked for or open from the walker's eye: the pointer is free and walking waits. */
  private photo = false;
  /** The engine has reported that photo mode, so its end hands the walker back. */
  private photoSeen = false;
  /** Why the walker could not get in or off, or lost the car, shown until `until`. */
  private refused: { line: string; until: number } | null = null;
  /** What the walker rode and the lost car as last seen. */
  private riding: MountKind | null = null;
  private lost: CarLost | null = null;
  /** The car's paint as last seen at the wheel, kept for the viewer when C changes it. */
  private paint: CarPaint | null = null;
  /** At the ship's wheel, where H is her horn. */
  private atWheel = false;
  /** The hint on screen, so an unchanged one is not written (it is a live region). */
  private shownHint = "";

  constructor(hw: HexWorld, canvas: HTMLCanvasElement | null) {
    this.hw = hw;
    this.canvas = canvas;
    this.look = h("span", { class: "walk-hint__look" }, "Click to look around");
    this.keys = h("small", {});
    const leave = h("button", { class: "walk-hint__leave", type: "button" }, "Leave ", h("kbd", {}, "Esc"));
    leave.addEventListener("click", () => this.set(false));
    const hint = h(
      "div",
      { class: "walk-hint", role: "status" },
      icon("walk"),
      h("p", {}, this.look, this.keys),
      leave,
    );
    this.root = h(
      "div",
      { class: "hud walk-ui is-off", "aria-hidden": "true" },
      h("i", { class: "walk-reticle" }),
      hint,
    );
    // In photo mode a click on the canvas focuses the lens, so it takes no lock.
    canvas?.addEventListener("click", () => {
      if (this.wanted && !this.locked && !this.photo) this.lock();
    });
    document.addEventListener("pointerlockchange", () => {
      const locked = !!this.canvas && document.pointerLockElement === this.canvas;
      if (locked === this.locked) return;
      this.locked = locked;
      this.hw.cmd({ cmd: "walk", on: null, pointer_lock: locked });
      // The browser takes Esc to release the lock and may not pass the key on: losing it leaves walk
      // mode, unless photo mode released it.
      if (!locked && this.wanted && !this.photo) this.set(false);
    });
  }

  get on(): boolean {
    return this.wanted;
  }

  /** Enters or leaves walk mode. Called inside a click or key handler, so the pointer lock may be taken. */
  set(on: boolean): void {
    if (on === this.wanted) return;
    this.wanted = on;
    this.hw.cmd({ cmd: "walk", on, pointer_lock: null });
    if (on) this.lock();
    else if (this.locked) document.exitPointerLock();
  }

  /** Owns walk exit and P (photo mode from here) and suppresses build keys, leaving movement to the engine. */
  key(e: KeyboardEvent): boolean {
    switch (walkKey(e, this.riding === "car", this.atWheel)) {
      case "leave_walk":
        if (!e.repeat) this.set(false);
        return true;
      case "photo":
        if (!e.repeat) this.openPhoto();
        return true;
      case "swallow":
        return true;
      case "pass":
        return false;
    }
  }

  /** Opens photo mode at the walker's eye. The lock is released first, so losing it does not leave walk mode. */
  private openPhoto(): void {
    if (this.photo) return;
    this.photo = true;
    this.photoSeen = false;
    if (this.locked) document.exitPointerLock();
    this.hw.cmd({ cmd: "toggle", what: "photo" });
  }

  private lock(): void {
    const c = this.canvas as (HTMLCanvasElement & { requestPointerLock(): Promise<void> | undefined }) | null;
    if (!c?.requestPointerLock) return;
    try {
      // A refusal (no gesture, a headless browser) is fine: dragging still looks around.
      c.requestPointerLock()?.catch(() => {});
    } catch {
      /* Older engines throw instead of rejecting. */
    }
  }

  onEvents(batch: readonly GameEvent[]): void {
    for (const e of batch) {
      if (e.type !== "actionRefused" || e.action !== "ride") continue;
      this.say(refusedLine(e.reason, this.riding));
    }
  }

  private say(line: string | null): void {
    if (line) this.refused = { line, until: performance.now() + REFUSED_MS };
  }

  private renderHint(walk: WalkState | undefined): void {
    const [riding, lost] = [walk?.riding ?? null, walk?.car_lost ?? null];
    if (this.refused && (performance.now() > this.refused.until || riding !== this.riding || !walk?.on))
      this.refused = null;
    if (lost && lost !== this.lost) this.say(lostLine(lost));
    const paint = riding === "car" ? (walk?.car_paint ?? null) : null;
    if (paint && this.paint && paint !== this.paint) writeStored(CAR_PAINT_KEY, paint);
    this.paint = paint;
    this.riding = riding;
    this.atWheel = walk?.boat?.kind === "ship";
    this.lost = lost;
    const hint = walkHint(walk, this.locked, this.refused?.line);
    const key = JSON.stringify(hint);
    if (key === this.shownHint) return;
    this.shownHint = key;
    this.look.textContent = hint.line;
    this.keys.replaceChildren(...hint.keys.flatMap(([k, label], i) => [i ? " · " : "", h("kbd", {}, k), ` ${label}`]));
  }

  /**
   * Follows the engine's flags (a script, a load or a native key may change them). Photo mode
   * opened while walking hides the walk hint; when it ends, walking resumes and the next click on
   * the canvas retakes the lock.
   */
  render(engineOn: boolean, photoOn = false, walk?: WalkState): void {
    this.renderHint(walk);
    if (engineOn !== this.engine) {
      this.engine = engineOn;
      this.wanted = engineOn;
      if (!engineOn && this.locked) document.exitPointerLock();
    }
    if (photoOn) {
      this.photo = engineOn;
      this.photoSeen = engineOn;
    } else if (this.photoSeen || !engineOn) {
      this.photo = false;
      this.photoSeen = false;
      // The engine refuses leaving walk mode while photo mode is open, so an F or Esc sent before
      // it reported photo mode left `wanted` false with the walker still on.
      this.wanted = engineOn;
    }
    const shown = engineOn && !photoOn;
    this.root.classList.toggle("is-off", !shown);
    this.root.setAttribute("aria-hidden", String(!shown));
  }
}
