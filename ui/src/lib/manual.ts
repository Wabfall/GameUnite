/** Zoom steps over the fitted size (LT / RT). */
export const ZOOMS = [1, 1.5, 2, 3];

export type Fit = "page" | "width";

/** Page, fit and zoom of the manual reader. */
export class ManualNav {
  page = 1;
  zoom = 0;
  fit: Fit = "page";

  constructor(public pages: number) {}

  /** False when already at the first or last page. */
  go(step: number): boolean {
    const p = Math.min(this.pages, Math.max(1, this.page + step));
    const moved = p !== this.page;
    this.page = p;
    return moved;
  }

  zoomBy(step: number): boolean {
    const z = Math.min(ZOOMS.length - 1, Math.max(0, this.zoom + step));
    const changed = z !== this.zoom;
    this.zoom = z;
    return changed;
  }

  /** A: whole page ↔ full width. */
  toggleFit(): void {
    this.fit = this.fit === "page" ? "width" : "page";
    this.zoom = 0;
  }

  scale(pageW: number, pageH: number, viewW: number, viewH: number): number {
    const base = this.fit === "page" ? Math.min(viewW / pageW, viewH / pageH) : viewW / pageW;
    return base * ZOOMS[this.zoom];
  }

  /** The page is larger than the view: the directions scroll. */
  get scrolls(): boolean {
    return this.fit === "width" || this.zoom > 0;
  }
}
