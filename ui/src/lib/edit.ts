import type { EditField } from "./bindings/EditField";
import type { GameFields } from "./bindings/GameFields";
import type { MediaKind } from "./bindings/MediaKind";
import type { PlayerRange } from "./bindings/PlayerRange";
import { t } from "./i18n";

type Tr = (key: string, vars?: Record<string, string | number>) => string;

export type RowKind = "text" | "long" | "date" | "genre" | "players" | "rating" | "flag";

export type FieldRow = {
  field: EditField;
  kind: RowKind;
  label: string;
  /** What the row shows on the right. */
  value: string;
  /** Flags: current state. */
  on?: boolean;
  locked: boolean;
};

/** Rows of the editor, in the order of the mock-up. */
const ROWS: [EditField, RowKind][] = [
  ["name", "text"],
  ["genre", "genre"],
  ["players", "players"],
  ["rating", "rating"],
  ["release_date", "date"],
  ["developer", "text"],
  ["publisher", "text"],
  ["description", "long"],
  ["kid_friendly", "flag"],
  ["hidden", "flag"],
];

/** Images that can become the cover, in order of preference. */
export const COVER_FROM: MediaKind[] = ["screenshot", "titlescreen", "fanart", "3dbox", "physical", "miximage", "back"];

export function playersText(p: PlayerRange | null): string {
  if (!p) return "—";
  return p.min === p.max && p.min === 1 ? "1" : `${p.min}–${p.max}`;
}

/** Id of a players choice. */
export function playersId(p: PlayerRange | null): string {
  return p ? `${p.min}-${p.max}` : "none";
}

export const PLAYER_CHOICES: (PlayerRange | null)[] = [
  null,
  { min: 1, max: 1 },
  { min: 1, max: 2 },
  { min: 1, max: 3 },
  { min: 1, max: 4 },
  { min: 1, max: 6 },
  { min: 1, max: 8 },
  { min: 2, max: 2 },
  { min: 2, max: 4 },
];

/** Five stars by halves. */
export function ratingText(r: number | null): string {
  if (r === null) return "—";
  const halves = Math.round(r * 10);
  const full = Math.floor(halves / 2);
  const half = halves % 2;
  return "★".repeat(full) + (half ? "½" : "") + "☆".repeat(5 - full - half);
}

/** No rating, then half a star to five stars. */
export function ratingChoices(): (number | null)[] {
  return [null, ...Array.from({ length: 10 }, (_, i) => (i + 1) / 10)];
}

export function dateText(d: string | null): string {
  if (!d) return "—";
  const [y, m, day] = d.split("-");
  return `${day}/${m}/${y}`;
}

/** What the keyboard starts with: the on-screen keyboard has no `/` nor `-`. */
export function dateInput(d: string | null): string {
  if (!d) return "";
  const [y, m, day] = d.split("-");
  return `${day} ${m} ${y}`;
}

export function words(s: string | null): number {
  return s ? s.trim().split(/\s+/).filter(Boolean).length : 0;
}

/** Text value of a text field. */
export function textOf(f: GameFields, field: EditField): string | null {
  switch (field) {
    case "name":
      return f.name;
    case "description":
      return f.description;
    case "genre":
      return f.genre;
    case "release_date":
      return f.releaseDate;
    case "developer":
      return f.developer;
    case "publisher":
      return f.publisher;
    default:
      return null;
  }
}

export function fieldRows(f: GameFields, tr: Tr = t): FieldRow[] {
  return ROWS.map(([field, kind]) => {
    const row: FieldRow = {
      field,
      kind,
      label: tr(`edit.field.${field}`),
      value: "",
      locked: f.locked.includes(field),
    };
    switch (kind) {
      case "players":
        row.value = playersText(f.players);
        break;
      case "rating":
        row.value = ratingText(f.rating);
        break;
      case "date":
        row.value = dateText(f.releaseDate);
        break;
      case "long":
        row.value = tr("edit.words", { n: words(f.description) });
        break;
      case "flag":
        row.on = field === "hidden" ? f.hidden : f.kidFriendly;
        break;
      default:
        row.value = textOf(f, field) ?? "—";
    }
    return row;
  });
}

export function coverChoices(media: MediaKind[]): MediaKind[] {
  return COVER_FROM.filter((k) => media.includes(k));
}
