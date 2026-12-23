/** A bottom sheet follows the finger that pulls it by its top, and closes once pulled far enough. */
export const PULL_TO_CLOSE = 90;
/** The top of a sheet that can be taken: its handle and its title. */
const GRIP = 72;

export type SheetOptions = {
  /** A sheet at the bottom, used with the fingers. */
  on: () => boolean;
  close: () => void;
};

export function sheet(wrap: HTMLElement, o: SheetOptions): { destroy(): void } {
  let panel: HTMLElement | null = null;
  let from = 0;
  let by = 0;

  const start = (e: TouchEvent) => {
    panel = null;
    if (!o.on() || e.touches.length !== 1) return;
    const p = wrap.querySelector<HTMLElement>(".panel");
    const y = e.touches[0].clientY;
    if (!p?.contains(e.target as Node) || y - p.getBoundingClientRect().top > GRIP) return;
    panel = p;
    from = y;
    by = 0;
  };
  const move = (e: TouchEvent) => {
    if (!panel) return;
    // Not the page's own scrolling, nor the panel's.
    e.preventDefault();
    by = Math.max(0, e.touches[0].clientY - from);
    panel.style.transition = "none";
    panel.style.transform = `translateY(${by}px)`;
  };
  const end = (e: TouchEvent) => {
    const p = panel;
    panel = null;
    if (!p) return;
    if (by > PULL_TO_CLOSE && e.type !== "touchcancel") {
      o.close();
      return;
    }
    p.style.transition = "transform 0.18s ease-out";
    p.style.transform = "";
  };
  wrap.addEventListener("touchstart", start, { passive: true });
  wrap.addEventListener("touchmove", move, { passive: false });
  wrap.addEventListener("touchend", end);
  wrap.addEventListener("touchcancel", end);
  return {
    destroy() {
      wrap.removeEventListener("touchstart", start);
      wrap.removeEventListener("touchmove", move);
      wrap.removeEventListener("touchend", end);
      wrap.removeEventListener("touchcancel", end);
    },
  };
}
