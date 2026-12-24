import type { Capabilities } from "../bindings/Capabilities";
import type { ChoiceOption } from "../launch";

/** Sections of the settings screen in titled groups (spec 2026-11-14 §3.3): each setting has one
 * home. Technical lines (forced-quit delays, ES-DE paths, scripts, update address) live in
 * Advanced; the home rows sit with the theme, the setup assistant in About (UX audit 2026-11-17). */
export const SECTION_GROUPS = [
  { id: "games", sections: ["emulators", "quality", "gamepads", "launch", "cheevos"] },
  { id: "library", sections: ["library", "stores", "scraper"] },
  { id: "interface", sections: ["interface", "theme", "controls", "saver", "parental"] },
  { id: "system", sections: ["startup", "remote", "host", "advanced", "about"] },
] as const;
export type SectionId = (typeof SECTION_GROUPS)[number]["sections"][number];
/** A phone has no PC stores to read, shares nothing, and opens neither folders nor scripts. */
const NOT_ON_ANDROID: ReadonlySet<SectionId> = new Set(["stores", "host", "advanced"]);

/** The groups this device shows. */
export function sectionGroups(platform: string | undefined): { id: string; sections: SectionId[] }[] {
  return SECTION_GROUPS.map((g) => ({
    id: g.id,
    sections: (g.sections as readonly SectionId[]).filter((s) => platform !== "android" || !NOT_ON_ANDROID.has(s)),
  }));
}

/** The sections in order (LB / RB walk through them). */
export const SECTIONS: readonly SectionId[] = SECTION_GROUPS.flatMap((g) => g.sections);

export type Opt = { value: unknown; label: string; detail?: string; image?: string };

/** Capability a line needs to be useful; it is hidden when the platform lacks it. */
export type Need = keyof Capabilities;

/** One line of a settings list. `toggle` and `choice` change a key of settings.json; `action`
 * runs something (sub-page, dialog); `info` only shows. */
export type Item =
  | { kind: "toggle"; id: string; label: string; path: string; detail?: string; needs?: Need }
  | {
      kind: "choice";
      id: string;
      label: string;
      path: string;
      options: Opt[];
      title?: string;
      needs?: Need;
      /** Its options go from less to more: ◀ ▶ step through them on a phone. */
      adjust?: boolean;
      /** A percentage, set with a slider by touch. */
      slider?: boolean;
    }
  | {
      kind: "action";
      id: string;
      label: string;
      value?: string;
      danger?: boolean;
      /** Shows data still being read: pressing it does nothing yet. */
      busy?: boolean;
      run: () => void | Promise<void>;
      needs?: Need;
    }
  | { kind: "info"; id: string; label: string; value: string; needs?: Need }
  /** Between two groups of lines; `label` names the one under it. */
  | { kind: "sep"; id: string; label?: string; needs?: Need };

/** Keeps the lines the platform can do. Before the capabilities are read, everything is shown. */
export function visibleItems(items: Item[], caps: Capabilities | null): Item[] {
  if (!caps) return items;
  return items.filter((i) => !i.needs || caps[i.needs]);
}

export function getPath(obj: unknown, path: string): unknown {
  return path
    .split(".")
    .reduce<unknown>(
      (o, k) => (o !== null && typeof o === "object" ? (o as Record<string, unknown>)[k] : undefined),
      obj,
    );
}

const same = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/** Text on the right of a line. */
export function valueText(item: Item, s: unknown, on: string, off: string): string {
  switch (item.kind) {
    case "toggle":
      return getPath(s, item.path) ? on : off;
    case "choice": {
      const v = getPath(s, item.path);
      return item.options.find((o) => same(o.value, v))?.label ?? (item.slider ? `${v} %` : String(v ?? ""));
    }
    case "action":
      return item.value ?? "";
    case "info":
      return item.value;
    default:
      return "";
  }
}

/** The value one step more or less; the same one at an end. */
export function adjusted(item: Extract<Item, { kind: "choice" }>, s: unknown, step: number): unknown {
  const v = Number(getPath(s, item.path));
  const values = item.options.map((o) => Number(o.value));
  const next = step > 0 ? values.find((x) => x > v) : values.reverse().find((x) => x < v);
  return next ?? v;
}

/** The options of a choice, the current one ticked; ids are indexes. */
export function choiceOptions(item: Extract<Item, { kind: "choice" }>, s: unknown): ChoiceOption[] {
  const v = getPath(s, item.path);
  return item.options.map((o, i) => ({
    id: String(i),
    label: o.label,
    detail: o.detail,
    image: o.image,
    on: same(o.value, v),
  }));
}

/** `1300` â†’ `1,3 s` in French. */
export function seconds(ms: number, locale: string): string {
  return `${(ms / 1000).toLocaleString(locale, { maximumFractionDigits: 1 })} s`;
}
