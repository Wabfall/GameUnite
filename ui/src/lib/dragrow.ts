import type { Action } from "svelte/action";

/** Reordering a list with a finger: the handle of a row is dragged, the rows make room. */
export type DragRow = {
  /** Place of this row when the finger goes down. */
  index: number;
  /** The rows, each with its place in this attribute (`data-row`). */
  attr: string;
  start: (index: number) => void;
  /** The held row goes from `index` one step up (-1) or down (1). */
  step: (index: number, delta: -1 | 1) => void;
  end: () => void;
};

/** Steps that bring the held row where the finger is. */
export function stepsTo(from: number, to: number): (-1 | 1)[] {
  return Array.from({ length: Math.abs(to - from) }, () => (to > from ? 1 : -1));
}

/** Speed of the page while the finger waits near an edge, in pixels per frame. */
export function edgeSpeed(y: number, height: number, edge = 110): number {
  if (y < edge) return -Math.ceil((edge - y) / 8);
  if (y > height - edge) return Math.ceil((y - height + edge) / 8);
  return 0;
}

export const dragRow: Action<HTMLElement, DragRow> = (node, param) => {
  let p = param;
  let at: number | null = null;
  let y = 0;
  let frame = 0;

  function follow(): void {
    if (at === null) return;
    const x = node.getBoundingClientRect().left + 8;
    const row = document.elementFromPoint(x, y)?.closest(`[${p.attr}]`);
    const to = row ? Number(row.getAttribute(p.attr)) : at;
    for (const d of stepsTo(at, to)) {
      p.step(at, d);
      at += d;
    }
  }

  function tick(): void {
    const speed = edgeSpeed(y, innerHeight);
    const page = document.querySelector("#views > .view:not([hidden]) .scroller");
    if (speed && page) {
      page.scrollBy(0, speed);
      follow();
    }
    frame = requestAnimationFrame(tick);
  }

  function move(e: PointerEvent): void {
    y = e.clientY;
    follow();
  }

  function up(): void {
    if (at === null) return;
    at = null;
    cancelAnimationFrame(frame);
    // On the window: the row leaves its place in the page while the finger holds it.
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", up);
    p.end();
  }

  function down(e: PointerEvent): void {
    if (e.pointerType === "mouse" && e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    at = p.index;
    y = e.clientY;
    p.start(at);
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
    frame = requestAnimationFrame(tick);
  }
  const swallow = (e: Event) => e.stopPropagation();

  node.addEventListener("pointerdown", down);
  // A tap on the handle alone does not press the row.
  node.addEventListener("click", swallow);
  return {
    update: (next) => (p = next),
    destroy: () => {
      up();
      node.removeEventListener("pointerdown", down);
      node.removeEventListener("click", swallow);
    },
  };
};
