import { api } from "../api";
import type { About } from "../bindings/About";
import type { CollectionRow } from "../bindings/CollectionRow";
import type { EventScripts } from "../bindings/EventScripts";
import type { HomeSpec } from "../bindings/HomeSpec";
import type { Settings } from "../bindings/Settings";
import type { SystemEntry } from "../bindings/SystemEntry";
import type { ThemeEntry } from "../bindings/ThemeEntry";
import { collectionName } from "../collections";
import { locale, t } from "../i18n";
import type { Actions } from "./actions";
import { seconds, type Item, type SectionId } from "./items";

/** What the sections show besides settings.json, read when the screen opens. */
export type SectionCtx = {
  themes: ThemeEntry[];
  systems: SystemEntry[];
  collections: CollectionRow[];
  scripts: EventScripts[];
  about: About | null;
  warnings: string[];
  home: HomeSpec | null;
  /** A code exists (Kiosk and Kid modes). */
  hasCode: boolean;
};

export const emptyContext = (): SectionCtx => ({
  themes: [],
  systems: [],
  collections: [],
  scripts: [],
  about: null,
  warnings: [],
  home: null,
  hasCode: false,
});

export async function loadContext(): Promise<SectionCtx> {
  const [themes, systems, collections, scripts, about, warnings, home, mode] = await Promise.all([
    api.themes().catch(() => []),
    api.systemList().catch(() => []),
    api.collections(true).catch(() => []),
    api.eventScripts().catch(() => []),
    api.about().catch(() => null),
    api.importWarnings().catch(() => []),
    api.homeSpec().catch(() => null),
    api.modeState().catch(() => null),
  ]);
  return { themes, systems, collections, scripts, about, warnings, home, hasCode: mode?.hasCode ?? false };
}

const toggle = (id: string, label: string, path: string): Item => ({ kind: "toggle", id, label, path });

function interfaceItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const loc = locale();
  return [
    {
      kind: "choice",
      id: "language",
      label: t("set.language"),
      path: "language",
      options: [
        { value: null, label: t("set.language.system") },
        { value: "fr", label: "Français" },
        { value: "en", label: "English" },
      ],
    },
    { kind: "action", id: "mode", label: t("set.mode"), value: t(`mode.${s.interface.mode}`), run: a.changeMode },
    { kind: "action", id: "code", label: t(c.hasCode ? "menu.code.change" : "menu.code.set"), run: a.newCode },
    { kind: "sep", id: "sep1" },
    toggle("startFullscreen", t("set.startFullscreen"), "interface.startFullscreen"),
    toggle("startWithWindows", t("set.startWithWindows"), "interface.startWithWindows"),
    { kind: "sep", id: "sep2" },
    toggle("previews", t("set.previews"), "interface.previews"),
    {
      kind: "choice",
      id: "previewDelay",
      label: t("set.previewDelay"),
      path: "interface.previewDelayMs",
      options: [800, 1300, 2000, 3000].map((ms) => ({ value: ms, label: seconds(ms, loc) })),
    },
    {
      kind: "choice",
      id: "previewSound",
      label: t("set.previewSound"),
      path: "interface.previewSound",
      options: (["auto", "always", "never"] as const).map((v) => ({ value: v, label: t(`set.previewSound.${v}`) })),
    },
  ];
}

function saverItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  const cols = c.collections.filter((x) => !x.hidden);
  return [
    {
      kind: "choice",
      id: "delay",
      label: t("set.saver.delay"),
      path: "screensaver.delayMin",
      options: [0, 5, 10, 15, 30, 60].map((n) => ({ value: n, label: n ? t("set.minutes", { n }) : t("set.never") })),
    },
    {
      kind: "choice",
      id: "kind",
      label: t("set.saver.kind"),
      path: "screensaver.kind",
      options: (["video", "slideshow"] as const).map((v) => ({ value: v, label: t(`set.saver.kind.${v}`) })),
    },
    {
      kind: "choice",
      id: "source",
      label: t("set.saver.source"),
      path: "screensaver.source",
      options: [
        { value: "all", label: t("set.saver.source.all") },
        { value: "favorites", label: t("set.saver.source.favorites") },
        ...cols.map((x) => ({ value: `collection:${x.name}`, label: collectionName(x) })),
      ],
    },
    { kind: "action", id: "start", label: t("menu.screensaver"), run: a.startSaver },
  ];
}

type Builder = (s: Settings, c: SectionCtx, a: Actions) => Item[];

/** Filled section by section (tasks 14 to 18). */
const BUILDERS: Partial<Record<SectionId, Builder>> = {
  interface: interfaceItems,
  saver: saverItems,
};

export function sectionItems(id: SectionId, s: Settings, c: SectionCtx, a: Actions): Item[] {
  return BUILDERS[id]?.(s, c, a) ?? [];
}
