import type { RowSpec } from "./bindings/RowSpec";
import { t } from "./i18n";

/** Same list as the core (`gu_library::ROW_TYPES`). */
export const ROW_TYPES = [
  "continue",
  "remote",
  "favorites",
  "because_you_played",
  "systems",
  "top_rated",
  "collection",
  "collections",
  "never_played",
  "random",
  "filter",
  "system",
  "recently_added",
  "cheevos_in_progress",
] as const;

export type RowOption =
  | "title"
  | "shape"
  | "limit"
  | "basedOn"
  | "excludePlayed"
  | "perSystemMax"
  | "collection"
  | "minRating"
  | "system"
  | "sort"
  | "days"
  | "genres"
  | "systems"
  | "minPlayers"
  | "visibleInKidMode";

/** Names shown for a collection (by name) and a console (by id). */
export type Names = { collections: Map<string, string>; systems: Map<string, string> };

const GAMES: RowOption[] = ["title", "shape", "limit"];

/** Settings of a row, by type (spec §10.1). */
export function rowOptions(type: string): RowOption[] {
  switch (type) {
    case "continue":
    case "remote":
    case "favorites":
    case "random":
      return [...GAMES, "visibleInKidMode"];
    case "because_you_played":
      return [...GAMES, "basedOn", "excludePlayed", "visibleInKidMode"];
    case "top_rated":
      return [...GAMES, "perSystemMax", "visibleInKidMode"];
    case "collection":
      return ["collection", ...GAMES, "visibleInKidMode"];
    case "never_played":
      return [...GAMES, "minRating", "visibleInKidMode"];
    case "system":
      return ["system", "sort", ...GAMES, "visibleInKidMode"];
    case "recently_added":
      return [...GAMES, "days", "visibleInKidMode"];
    case "filter":
      return ["title", "genres", "systems", "minRating", "minPlayers", "shape", "limit", "visibleInKidMode"];
    case "systems":
    case "collections":
      return ["title", "visibleInKidMode"];
    case "cheevos_in_progress":
      return [...GAMES, "visibleInKidMode"];
    default:
      return ["visibleInKidMode"];
  }
}

const emptyFilter = () => ({
  genre: [] as string[],
  manufacturer: [] as string[],
  system: [] as string[],
  minRating: null,
  minPlayers: null,
});

/** A complete row of this type, ready to show. */
export function newRow(type: string, subject?: string): RowSpec {
  const r: RowSpec = {
    type,
    title: null,
    shape: null,
    limit: null,
    basedOn: null,
    excludePlayed: false,
    perSystemMax: null,
    collection: null,
    minRating: null,
    filter: null,
    system: null,
    sort: null,
    days: null,
    visibleInKidMode: false,
    reshuffle: null,
  };
  if (type === "collection") r.collection = subject ?? null;
  if (type === "system") {
    r.system = subject ?? null;
    r.sort = "rating";
  }
  if (type === "filter") r.filter = { ...emptyFilter(), minRating: 0.8 };
  if (type === "never_played") r.minRating = 0.8;
  if (type === "because_you_played") {
    r.basedOn = 1;
    r.excludePlayed = true;
  }
  if (type === "recently_added") r.days = 14;
  return r;
}

export const typeLabel = (type: string): string => t(`homeedit.type.${type}`);

export function rowLabel(r: RowSpec, n: Names): string {
  if (r.title) return r.title;
  const name =
    r.type === "collection"
      ? (n.collections.get(r.collection ?? "") ?? r.collection ?? "")
      : r.type === "system"
        ? (n.systems.get(r.system ?? "") ?? r.system ?? "")
        : r.type === "because_you_played"
          ? t("homeedit.lastPlayed")
          : "";
  return t(`home.row.${r.type}`, { name });
}

const stars = (r: number) => `${Math.round(r * 50) / 10}/5`;

/** Values offered for an option (collection, console and genres come from the library). */
export function choicesFor(o: RowOption): { value: unknown; label: string }[] {
  const auto = { value: null, label: t("homeedit.auto") };
  const any = { value: null, label: t("homeedit.any") };
  switch (o) {
    case "shape":
      return [
        auto,
        { value: "poster", label: t("homeedit.shape.poster") },
        { value: "wide", label: t("homeedit.shape.wide") },
      ];
    case "limit":
      return [auto, ...[6, 12, 18, 24, 30, 60].map((n) => ({ value: n, label: String(n) }))];
    case "basedOn":
      return [1, 2, 3].map((n) => ({ value: n, label: t(`homeedit.basedOn.${n}`) }));
    case "perSystemMax":
      return [any, ...[1, 2, 3, 5].map((n) => ({ value: n, label: String(n) }))];
    case "minRating":
      return [any, ...[0.6, 0.7, 0.8, 0.9].map((n) => ({ value: n, label: stars(n) }))];
    case "sort":
      return ["rating", "recent", "name", "added"].map((s) => ({ value: s, label: t(`homeedit.sort.${s}`) }));
    case "days":
      return [7, 14, 30, 60].map((n) => ({ value: n, label: t("set.days", { n }) }));
    case "minPlayers":
      return [any, ...[2, 3, 4].map((n) => ({ value: n, label: `${n}+` }))];
    default:
      return [];
  }
}

/** The value of an option as stored (filter options live in `filter`). */
export function optionRaw(r: RowSpec, o: RowOption): unknown {
  switch (o) {
    case "genres":
      return r.filter?.genre ?? [];
    case "systems":
      return r.filter?.system ?? [];
    case "minPlayers":
      return r.filter?.minPlayers ?? null;
    case "minRating":
      return (r.type === "filter" ? r.filter?.minRating : r.minRating) ?? null;
    default:
      return r[o] ?? null;
  }
}

export function optionValue(r: RowSpec, o: RowOption, n: Names): string {
  const v = optionRaw(r, o);
  switch (o) {
    case "title":
      return (v as string | null) ?? t("homeedit.title.default");
    case "excludePlayed":
    case "visibleInKidMode":
      return t(v ? "common.on" : "common.off");
    case "collection":
      return n.collections.get(v as string) ?? String(v ?? "—");
    case "system":
      return n.systems.get(v as string) ?? String(v ?? "—");
    case "genres":
    case "systems": {
      const list = v as string[];
      return list.length
        ? list.map((x) => (o === "systems" ? (n.systems.get(x) ?? x) : x)).join(", ")
        : t("homeedit.any");
    }
    default:
      return choicesFor(o).find((c) => JSON.stringify(c.value) === JSON.stringify(v))?.label ?? String(v ?? "—");
  }
}

/** The row with one option changed. */
export function setOption(r: RowSpec, o: RowOption, v: unknown): RowSpec {
  const f = r.filter ?? emptyFilter();
  switch (o) {
    case "genres":
      return { ...r, filter: { ...f, genre: v as string[] } };
    case "systems":
      return { ...r, filter: { ...f, system: v as string[] } };
    case "minPlayers":
      return { ...r, filter: { ...f, minPlayers: v as number | null } };
    case "minRating":
      return r.type === "filter"
        ? { ...r, filter: { ...f, minRating: v as number | null } }
        : { ...r, minRating: v as number | null };
    default:
      return { ...r, [o]: v };
  }
}
