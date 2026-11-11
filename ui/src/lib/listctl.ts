import type { GameFilter } from "./bindings/GameFilter";
import type { GameQuery } from "./bindings/GameQuery";
import type { SortBy } from "./bindings/SortBy";

/** What the quick menu, the filter panel and the triggers can do with the list of a view. */
export interface ListCtl {
  readonly base: Partial<GameQuery>;
  readonly filter: GameFilter;
  readonly sort: SortBy;
  readonly sorts: SortBy[];
  readonly count: number;
  setFilter(f: GameFilter): void;
  setSort(s: SortBy): void;
  /** Opens a game at random among those shown. */
  surprise(): void;
  /** Previous / next letter (sorted by name only). */
  jump(dir: -1 | 1): void;
  /** Sorts by name if needed; resolves with the letters present. */
  byName(): Promise<string[]>;
  jumpTo(letter: string): Promise<void>;
}

const lists = new WeakMap<Element, ListCtl>();

export const registerList = (view: Element, c: ListCtl): void => void lists.set(view, c);
export const unregisterList = (view: Element): void => void lists.delete(view);
export const listOf = (view: Element | null): ListCtl | null => (view ? (lists.get(view) ?? null) : null);
