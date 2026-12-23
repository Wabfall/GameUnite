import type { GameSummary } from "../lib/bindings/GameSummary";
import type { HomeRow } from "../lib/bindings/HomeRow";

/** The game a home starts with: the last one played, else the first of the first row of games. */
export function firstGame(rows: HomeRow[]): { row: HomeRow; g: GameSummary } | null {
  const row = rows.find((r) => r.kind === "continue" && r.games.length > 0) ?? rows.find((r) => r.games.length > 0);
  return row ? { row, g: row.games[0] } : null;
}

/** The rows under a card that shows the last game played: Continue starts at the next one. */
export function withoutFirst(rows: HomeRow[]): HomeRow[] {
  const first = firstGame(rows);
  if (first?.row.kind !== "continue") return rows;
  return rows.flatMap((r) => {
    if (r !== first.row) return [r];
    return r.games.length > 1 ? [{ ...r, games: r.games.slice(1) }] : [];
  });
}
