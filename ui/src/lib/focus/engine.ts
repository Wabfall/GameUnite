import { pageScale } from "../screen";
import { best, type Box, type Dir } from "./spatial";

export interface EngineHooks {
  /** Containers of the focusable elements; the last one is the active view. */
  roots(): HTMLElement[];
  onFocus(el: HTMLElement, pointer: boolean): void;
  /** More candidates for a move (home: the row above, hidden while scrolled past). */
  extra?(dir: Dir, from: HTMLElement): HTMLElement[];
  /** False: the place is remembered but not shown (fingers: nothing is selected). */
  marks?(): boolean;
  /** Vertical placement handled by the view (home rows); true when done. */
  align?(el: HTMLElement): boolean;
}

/** A field being typed in. */
const isField = (el: Element | null): el is HTMLElement =>
  el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement;

/** How far the home's rows (`.track`) still have to slide to their place, reached half a second later. */
function toSlide(track: HTMLElement): number {
  const end = /translateY\((-?[\d.]+)px\)/.exec(track.style.transform);
  if (!end) return 0;
  const now = /^matrix\((?:[^,]+,){5}\s*([^)]+)\)$/.exec(getComputedStyle(track).transform);
  return Number(end[1]) - (now ? Number(now[1]) : 0);
}

/** Where elements are once nothing slides any more: a quick second press must not aim at rows on the move. */
function settledBox(): (el: HTMLElement) => Box {
  const slides = new Map<HTMLElement, number>();
  return (el) => {
    const r = el.getBoundingClientRect();
    const track = el.closest<HTMLElement>(".track");
    if (!track) return r;
    const dy = slides.get(track) ?? toSlide(track);
    slides.set(track, dy);
    return { left: r.left, right: r.right, top: r.top + dy, bottom: r.bottom + dy };
  };
}

export class FocusEngine {
  cur: HTMLElement | null = null;
  private laneMemory = new WeakMap<Element, HTMLElement>();
  private viewMemory = new WeakMap<Element, HTMLElement>();

  constructor(private hooks: EngineHooks) {}

  activeView(): HTMLElement | null {
    const r = this.hooks.roots();
    return r[r.length - 1] ?? null;
  }

  inRoots(el: Element): boolean {
    return this.hooks.roots().some((r) => r.contains(el));
  }

  private candidates(): HTMLElement[] {
    return this.hooks
      .roots()
      .flatMap((r) => [...r.querySelectorAll<HTMLElement>(".fx")])
      .filter((e) => e !== this.cur && e.getClientRects().length > 0 && !e.closest(".row.above, .past, [hidden]"));
  }

  /**
   * The system's focus goes where the selection goes: a screen reader says it, a magnifier shows
   * it. A field of the same page keeps it (a name, the search), until a move.
   */
  private native(el: HTMLElement): void {
    const has = document.activeElement;
    if (has === el || (isField(has) && el.closest("#modal, .view")?.contains(has))) return;
    el.focus({ preventScroll: true });
  }

  /** Gives the system's focus back to the selection, after something else took it. */
  restore(): void {
    if (this.cur?.isConnected) this.native(this.cur);
  }

  /** `reveal` false: the page stays where it is (the element is already on screen). */
  set(el: HTMLElement | null, pointer = false, reveal = !pointer): void {
    if (!el) return;
    if (el === this.cur) {
      if (!pointer) this.native(el);
      return;
    }
    if (this.cur) {
      this.cur.classList.remove("f");
      this.cur.style.removeProperty("--rx");
      this.cur.style.removeProperty("--ry");
    }
    this.cur = el;
    if (this.hooks.marks?.() !== false) el.classList.add("f");
    const view = el.closest(".view");
    if (view) this.viewMemory.set(view, el);
    const lane = el.closest(".lane");
    if (lane) this.laneMemory.set(lane, el);
    if (reveal) this.reveal(el);
    this.hooks.onFocus(el, pointer);
    // Not from a mouse passing over: a field would lose the letters being typed.
    if (!pointer) this.native(el);
  }

  /** Shows or hides the mark on the element that has the focus. */
  mark(on: boolean): void {
    this.cur?.classList.toggle("f", on);
  }

  /** Forgets the focus (element gone or hidden), its mark included. */
  drop(): void {
    this.cur?.classList.remove("f");
    this.cur = null;
  }

  /** The element last focused in the view, else its first focusable; `reveal`: scrolls to it. */
  focusFirst(view: Element | null = this.activeView(), reveal = true): void {
    if (!view) return;
    const mem = this.viewMemory.get(view);
    this.set(
      mem && mem.isConnected && view.contains(mem) ? mem : view.querySelector<HTMLElement>(".fx"),
      false,
      reveal,
    );
  }

  /** False when nothing was in that direction (the focus stayed). */
  move(dir: Dir): boolean {
    const cur = this.cur;
    if (!cur || !cur.isConnected || cur.closest("[hidden]")) {
      this.drop();
      this.focusFirst();
      return true;
    }
    let list = this.candidates();
    if (this.hooks.extra) list = list.concat(this.hooks.extra(dir, cur).filter((e) => e !== cur));
    // Left and right stay in their row: at its end, nothing happens (no jump to a row below).
    const curLane = cur.closest(".lane");
    if (curLane && (dir === "left" || dir === "right")) list = list.filter((e) => e.closest(".lane") === curLane);
    const box = settledBox();
    const target = best(
      box(cur),
      list.map((item) => ({ item, box: box(item) })),
      dir,
    );
    if (!target) return false;
    let next = target;
    if (dir === "down" && cur.closest(".top")) {
      const v = this.activeView();
      const mem = v ? this.viewMemory.get(v) : undefined;
      if (mem && mem.isConnected && v!.contains(mem)) next = mem;
    }
    const lane = next.closest(".lane");
    if ((dir === "up" || dir === "down") && lane && lane !== cur.closest(".lane")) {
      const mem = this.laneMemory.get(lane);
      if (mem && lane.contains(mem)) next = mem;
    }
    // Under the game shown at the top, up is for Play, whatever button is the nearest.
    const acts = next.closest(".nact");
    if (dir === "up" && acts && acts !== cur.closest(".nact")) next = acts.querySelector<HTMLElement>(".fx") ?? next;
    if (isField(document.activeElement)) document.activeElement.blur();
    this.set(next);
    return true;
  }

  activate(): void {
    this.cur?.click();
  }

  /** At least half of it shows in its scrolling page. */
  private inSight(el: HTMLElement): boolean {
    const r = el.getBoundingClientRect();
    const s = el.closest(".scroller")?.getBoundingClientRect();
    const mid = r.top + r.height / 2;
    return !!s && mid > s.top && mid < s.bottom;
  }

  reveal(el: HTMLElement): void {
    // The settings' columns stay put (sticky) and scroll on their own.
    const panel = el.closest<HTMLElement>(".set-panel, .set-nav");
    if (this.hooks.marks?.() === false && this.inSight(el)) return;
    if (el.closest("#modal") || (panel && getComputedStyle(panel).position === "sticky")) {
      el.scrollIntoView?.({ block: "nearest" });
      return;
    }
    const lane = el.closest<HTMLElement>(".lane");
    if (lane) {
      const lr = lane.getBoundingClientRect();
      const er = el.getBoundingClientRect();
      const pad = parseFloat(getComputedStyle(lane).paddingLeft) || 0;
      if (er.left < lr.left + pad * 0.8 || er.right > lr.right - pad * 0.8) {
        lane.scrollTo({
          left: Math.max(0, lane.scrollLeft + er.left - lr.left - pad - lr.width * 0.12),
          behavior: "smooth",
        });
      }
    }
    if (this.hooks.align?.(el)) return;
    const scroller =
      el.closest<HTMLElement>(".scroller") ?? this.activeView()?.querySelector<HTMLElement>(".scroller") ?? null;
    if (!scroller) return;
    if (el.closest(".top") || el.closest(".g-top")) {
      scroller.scrollTo({ top: 0, behavior: "smooth" });
      return;
    }
    const sr = scroller.getBoundingClientRect();
    const er = el.getBoundingClientRect();
    const k = pageScale();
    if (er.top < sr.top + 120 * k || er.bottom > sr.bottom - 70 * k) {
      scroller.scrollTo({
        top: Math.max(0, scroller.scrollTop + er.top - sr.top - sr.height * 0.36),
        behavior: "smooth",
      });
    }
  }
}
