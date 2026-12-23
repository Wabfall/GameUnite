/** Zoom steps over the fitted size (LT / RT). */
export const ZOOMS = [1, 1.5, 2, 3];

export type Fit = "page" | "width";

/** How far two fingers can go. */
export const MAX_ZOOM = 4;
/** What a double tap, or A on a phone, gives. */
export const CLOSER = 2;
/** The page of a phone held sideways: wide enough to read, never edge to edge. */
const COLUMN = 640;

/** Where to scroll so that what is under `at` (from the view's edge) stays there when the page
 * becomes `ratio` times larger. */
export function keepUnder(scroll: number, at: number, ratio: number): number {
  return Math.max(0, (scroll + at) * ratio - at);
}

/** A finger that swept across: 1 for the next page, -1 for the one before, 0 for anything else. */
export function swipe(dx: number, dy: number, ms: number): number {
  if (Math.abs(dx) < 50 || Math.abs(dx) < Math.abs(dy) * 1.5 || ms > 700) return 0;
  return dx < 0 ? 1 : -1;
}

/** Page, fit and zoom of the manual reader. */
export class ManualNav {
  page = 1;
  zoom = 0;
  fit: Fit = "page";
  /** Zoom given by two fingers; it stands in for the steps. */
  free: number | null = null;
  /** A phone: a margin around the whole page, or held sideways a column that scrolls. */
  phone: "upright" | "sideways" | null = null;

  constructor(public pages: number) {}

  /** False when already at the first or last page. */
  go(step: number): boolean {
    const p = Math.min(this.pages, Math.max(1, this.page + step));
    const moved = p !== this.page;
    this.page = p;
    if (moved && this.phone) this.free = null;
    return moved;
  }

  zoomBy(step: number): boolean {
    const z = Math.min(ZOOMS.length - 1, Math.max(0, this.zoom + step));
    const changed = z !== this.zoom || this.free !== null;
    this.free = null;
    this.zoom = z;
    return changed;
  }

  /** Two fingers; back to the steps once at the fitted size. */
  zoomTo(factor: number): void {
    const z = Math.min(MAX_ZOOM, Math.max(1, factor));
    this.zoom = 0;
    this.free = z > 1.02 ? z : null;
  }

  get factor(): number {
    return this.free ?? ZOOMS[this.zoom];
  }

  /** A: whole page ↔ full width; on a phone, where the page is fitted already, closer ↔ whole. */
  toggleFit(): void {
    if (this.phone) {
      this.zoomTo(this.factor > 1 ? 1 : CLOSER);
      return;
    }
    this.free = null;
    this.fit = this.fit === "page" ? "width" : "page";
    this.zoom = 0;
  }

  scale(pageW: number, pageH: number, viewW: number, viewH: number): number {
    if (this.phone === "sideways") return (Math.min(viewW - 24, COLUMN) / pageW) * this.factor;
    if (this.phone) return Math.min((viewW - 24) / pageW, (viewH - 24) / pageH) * this.factor;
    const base = this.fit === "page" ? Math.min(viewW / pageW, viewH / pageH) : viewW / pageW;
    return base * this.factor;
  }

  /** The page is larger than the view: the directions scroll. */
  get scrolls(): boolean {
    return this.fit === "width" || this.factor > 1;
  }
}
