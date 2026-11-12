import type { RootRow } from "./bindings/RootRow";
import type { UnrecognisedRow } from "./bindings/UnrecognisedRow";

/** "SNES 120 · GBA 45", systems in catalog order, at most four then "+N". */
export function summary(
  counts: Record<string, number>,
  order: string[],
  label: (id: string) => string = (id) => id.toUpperCase(),
): string {
  const rank = (id: string) => {
    const i = order.indexOf(id);
    return i < 0 ? order.length : i;
  };
  const ids = Object.keys(counts).sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
  const parts = ids.slice(0, 4).map((id) => `${label(id)} ${counts[id]}`);
  if (ids.length > 4) parts.push(`+${ids.length - 4}`);
  return parts.join(" · ");
}

export function totalGames(root: RootRow): number {
  return Object.values(root.counts).reduce((n, x) => n + x, 0);
}

/** Unrecognised items in a steady order: by root, then by path. */
export function sortUnrecognised(rows: UnrecognisedRow[]): UnrecognisedRow[] {
  return [...rows].sort((a, b) => a.rootId.localeCompare(b.rootId) || a.path.localeCompare(b.path));
}

/** The systems offered for a fix, the guess (if any) first. */
export function systemsForGuess<T extends { id: string }>(systems: T[], guess: string | null): T[] {
  if (!guess) return systems;
  const hit = systems.find((s) => s.id === guess);
  return hit ? [hit, ...systems.filter((s) => s.id !== guess)] : systems;
}
