import { expect, it } from "vitest";
import type { HomeRow } from "../lib/bindings/HomeRow";
import { firstGame, withoutFirst } from "./first";

const row = (kind: string, ...ids: number[]) => ({ kind, games: ids.map((id) => ({ id })) }) as unknown as HomeRow;

it("a home starts with the last game played, wherever its row is", () => {
  expect(firstGame([row("favorites", 5), row("continue", 1, 2)])?.g.id).toBe(1);
  expect(firstGame([row("systems"), row("favorites", 5)])?.g.id).toBe(5);
  expect(firstGame([])).toBeNull();
});

it("the game on the card is not in the row under it", () => {
  const ids = (rows: HomeRow[]) => rows.map((r) => [r.kind, r.games.map((g) => g.id)]);
  expect(ids(withoutFirst([row("continue", 1, 2), row("favorites", 1)]))).toEqual([
    ["continue", [2]],
    ["favorites", [1]],
  ]);
  // Only one game played: no empty row.
  expect(ids(withoutFirst([row("continue", 1), row("favorites", 1)]))).toEqual([["favorites", [1]]]);
  // Nothing played yet: the card takes from another row, which stays whole.
  expect(ids(withoutFirst([row("favorites", 5, 6)]))).toEqual([["favorites", [5, 6]]]);
});
