export type Dir = "up" | "down" | "left" | "right";

export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** Distance from `a` to `b` going `dir`, or null when `b` is not that way. Lower is better. */
export function score(a: Box, b: Box, dir: Dir): number | null {
  const aw = a.right - a.left;
  const ah = a.bottom - a.top;
  const ax = a.left + aw / 2;
  const ay = a.top + ah / 2;
  const bx = (b.left + b.right) / 2;
  const by = (b.top + b.bottom) / 2;
  let primary: number;
  let secondary: number;
  switch (dir) {
    case "right":
      if (b.left < a.left + aw * 0.5 || bx <= ax) return null;
      primary = Math.max(0, b.left - a.right);
      secondary = Math.abs(by - ay);
      break;
    case "left":
      if (b.right > a.right - aw * 0.5 || bx >= ax) return null;
      primary = Math.max(0, a.left - b.right);
      secondary = Math.abs(by - ay);
      break;
    case "down":
      if (b.top < a.top + ah * 0.5 || by <= ay) return null;
      primary = Math.max(0, b.top - a.bottom);
      secondary = Math.abs(bx - ax);
      break;
    case "up":
      if (b.bottom > a.bottom - ah * 0.5 || by >= ay) return null;
      primary = Math.max(0, a.top - b.bottom);
      secondary = Math.abs(bx - ax);
      break;
  }
  return dir === "left" || dir === "right" ? primary + secondary * 4 : primary * 1.2 + secondary * 0.6;
}

export function best<T>(from: Box, candidates: Array<{ item: T; box: Box }>, dir: Dir): T | null {
  let found: T | null = null;
  let bestScore = Infinity;
  for (const c of candidates) {
    const s = score(from, c.box, dir);
    if (s !== null && s < bestScore) {
      bestScore = s;
      found = c.item;
    }
  }
  return found;
}
