import type { GameFilter } from "./bindings/GameFilter";
import type { GameQuery } from "./bindings/GameQuery";
import type { SortBy } from "./bindings/SortBy";
import { locale, t } from "./i18n";

export const emptyFilter = (): GameFilter => ({
  genres: [],
  systems: [],
  minPlayers: null,
  minRating: null,
  favoritesOnly: false,
  neverPlayed: false,
  installedOnly: false,
  text: null,
});

export const withPreset = (p: Partial<GameFilter>): GameFilter => ({ ...emptyFilter(), ...p });

/** Filter chips of a list. */
export const PRESETS: { id: string; label: string; filter: Partial<GameFilter> }[] = [
  { id: "all", label: "filter.all", filter: {} },
  { id: "fav", label: "filter.favorites", filter: { favoritesOnly: true } },
  { id: "top", label: "filter.top", filter: { minRating: 0.8 } },
  { id: "never", label: "filter.never", filter: { neverPlayed: true } },
  { id: "installed", label: "filter.installed", filter: { installedOnly: true } },
];

/** Sorts of a list; a collection page adds `position` in front. */
export const SORTS: SortBy[] = [
  "name",
  "ratingDesc",
  "releaseDesc",
  "lastPlayedDesc",
  "playtimeDesc",
  "playCountDesc",
  "addedDesc",
];

export const PLAYERS: (number | null)[] = [null, 2, 3, 4];
export const RATINGS: (number | null)[] = [null, 0.6, 0.8, 0.9];

function norm(f: GameFilter): string {
  return JSON.stringify({
    ...f,
    genres: [...f.genres].sort(),
    systems: [...f.systems].sort(),
    text: f.text?.trim() || null,
  });
}

/** The chip a filter is (`sys:<id>` for one console alone), or null for a custom filter. */
export function presetOf(f: GameFilter): string | null {
  const key = norm(f);
  const p = PRESETS.find((x) => norm(withPreset(x.filter)) === key);
  if (p) return p.id;
  if (f.systems.length === 1 && norm(withPreset({ systems: f.systems })) === key) return `sys:${f.systems[0]}`;
  return null;
}

/** The page's own query narrowed by the filter (a filter never widens the page). */
export function mergeQuery(base: Partial<GameQuery>, f: GameFilter): Partial<GameQuery> {
  const q: Partial<GameQuery> = { ...base };
  if (f.genres.length) q.genres = [...(base.genres ?? []), ...f.genres];
  if (f.systems.length) q.systems = [...f.systems];
  if (f.minPlayers !== null) q.minPlayers = Math.max(f.minPlayers, base.minPlayers ?? 0);
  if (f.minRating !== null) q.minRating = Math.max(f.minRating, base.minRating ?? 0);
  if (f.favoritesOnly) q.favoritesOnly = true;
  if (f.neverPlayed) q.neverPlayed = true;
  if (f.installedOnly) q.installedOnly = true;
  const text = f.text?.trim();
  if (text) q.text = text;
  return q;
}

export const sortLabel = (s: SortBy): string => t(`sort.${s}`);

export function nextSort(sorts: SortBy[], s: SortBy): SortBy {
  return sorts[(sorts.indexOf(s) + 1) % sorts.length];
}

/** 0.8 → "4", 0.9 → "4,5" (stars out of 5). */
export function stars(rating: number): string {
  return (Math.round(rating * 50) / 10).toLocaleString(locale());
}

/** Short text for a page header: "SNES · 2 joueurs et plus · ★ 4 et plus". */
export function describeFilter(f: GameFilter, systemName: (id: string) => string): string {
  const parts: string[] = [];
  const text = f.text?.trim();
  if (text) parts.push(`« ${text} »`);
  if (f.genres.length) parts.push(f.genres.join(", "));
  if (f.systems.length) parts.push(f.systems.map(systemName).join(", "));
  if (f.minPlayers) parts.push(t("filter.players_min", { n: f.minPlayers }));
  if (f.minRating) parts.push(t("filter.rating_min", { n: stars(f.minRating) }));
  if (f.favoritesOnly) parts.push(t("filter.favorites"));
  if (f.neverPlayed) parts.push(t("filter.never"));
  if (f.installedOnly) parts.push(t("filter.installed"));
  return parts.join(" · ");
}
