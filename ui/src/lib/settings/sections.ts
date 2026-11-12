import { api } from "../api";
import type { About } from "../bindings/About";
import type { Btn } from "../bindings/Btn";
import type { CollectionRow } from "../bindings/CollectionRow";
import type { EventScripts } from "../bindings/EventScripts";
import type { HomeSpec } from "../bindings/HomeSpec";
import type { InputMap } from "../bindings/InputMap";
import type { PadKind } from "../bindings/PadKind";
import type { Settings } from "../bindings/Settings";
import type { SystemEntry } from "../bindings/SystemEntry";
import type { ThemeEntry } from "../bindings/ThemeEntry";
import { collectionName } from "../collections";
import { buttonLabel, defaultActions } from "../glyphs";
import { plural, locale, t } from "../i18n";
import { KEY_ACTIONS, keyMap, prettyKey } from "../keymap";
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
  inputMap: InputMap | null;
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
  inputMap: null,
  hasCode: false,
});

export async function loadContext(): Promise<SectionCtx> {
  const [themes, systems, collections, scripts, about, warnings, home, mode, inputMap] = await Promise.all([
    api.themes().catch(() => []),
    api.systemList().catch(() => []),
    api.collections(true).catch(() => []),
    api.eventScripts().catch(() => []),
    api.about().catch(() => null),
    api.importWarnings().catch(() => []),
    api.homeSpec().catch(() => null),
    api.modeState().catch(() => null),
    api.inputMap().catch(() => null),
  ]);
  return { themes, systems, collections, scripts, about, warnings, home, inputMap, hasCode: mode?.hasCode ?? false };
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

function launchItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const secs = (list: number[]) => list.map((n) => ({ value: n, label: `${n} s` }));
  return [
    toggle("exitCombo", t("set.exitCombo"), "launch.exitCombo"),
    { kind: "choice", id: "killAfterS", label: t("set.killAfter"), path: "launch.killAfterS", options: secs([3, 6, 10, 15, 30]) },
    { kind: "choice", id: "pcKillAfterS", label: t("set.pcKillAfter"), path: "launch.pcKillAfterS", options: secs([6, 12, 20, 30, 60]) },
    {
      kind: "action",
      id: "selfExit",
      label: t("set.selfExit"),
      value: s.launch.selfExitEmulators.join(", ") || t("set.none"),
      run: () => a.editList("launch.selfExitEmulators", t("set.selfExit"), s.launch.selfExitEmulators),
    },
    { kind: "sep", id: "sep1" },
    toggle("pauseInterface", t("set.pauseInterface"), "launch.pauseInterface"),
    toggle("minimizeOnLaunch", t("set.minimizeOnLaunch"), "launch.minimizeOnLaunch"),
    toggle("returnToFront", t("set.returnToFront"), "launch.returnToFront"),
    toggle("trackPlaytime", t("set.trackPlaytime"), "launch.trackPlaytime"),
    toggle("writeBack", t("set.writeBack"), "esde.writeBack"),
    { kind: "sep", id: "sep2" },
    {
      kind: "action",
      id: "emulators",
      label: t("set.emulators"),
      value: plural("meta.systems", c.systems.filter((x) => !x.hidden).length),
      run: () => a.systemEmulators(c.systems),
    },
  ];
}

function libraryItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const path = (id: string, key: "esdeDataDir" | "esdeInstallDir" | "romDir"): Item => ({
    kind: "action",
    id,
    label: t(`set.${key}`),
    value: s[key] ?? t("set.path.auto"),
    run: () => a.editPath(key, t(`set.${key}`), s[key]),
  });
  const shown = c.systems.filter((x) => !s.library.hiddenSystems.includes(x.id)).length;
  return [
    path("esdeDataDir", "esdeDataDir"),
    path("esdeInstallDir", "esdeInstallDir"),
    path("romDir", "romDir"),
    { kind: "action", id: "systems", label: t("set.systems"), value: `${shown} / ${c.systems.length}`, run: a.openSystemsEditor },
    { kind: "sep", id: "sep1" },
    toggle("steam", "Steam", "pcGames.steam"),
    toggle("epic", "Epic Games", "pcGames.epic"),
    toggle("ubisoft", "Ubisoft Connect", "pcGames.ubisoft"),
    toggle("dupes", t("set.hideEsdeDuplicates"), "pcGames.hideEsdeDuplicates"),
    {
      kind: "action",
      id: "exclude",
      label: t("set.pcExclude"),
      value: plural("meta.games", s.pcGames.exclude.length),
      run: () => a.editList("pcGames.exclude", t("set.pcExclude"), s.pcGames.exclude, false),
    },
    { kind: "sep", id: "sep2" },
    {
      kind: "choice",
      id: "purge",
      label: t("set.purge"),
      path: "library.purgeMissingAfterDays",
      options: [7, 30, 90, 365].map((n) => ({ value: n, label: t("set.days", { n }) })),
    },
    { kind: "action", id: "reimport", label: t("set.reimport"), run: a.reimport },
    {
      kind: "action",
      id: "warnings",
      label: t("set.warnings"),
      value: String(c.warnings.length),
      run: () => a.report(t("set.warnings"), c.warnings.length ? "" : t("set.warnings.none"), c.warnings.slice(0, 200)),
    },
  ];
}

function parentalItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const cols = c.collections.filter((x) => !x.hidden).map((x) => ({ name: x.name, label: collectionName(x) }));
  return [
    { kind: "action", id: "mode", label: t("set.mode"), value: t(`mode.${s.interface.mode}`), run: a.changeMode },
    { kind: "action", id: "code", label: t(c.hasCode ? "menu.code.change" : "menu.code.set"), run: a.newCode },
    {
      kind: "choice",
      id: "maxAge",
      label: t("set.kid.maxAge"),
      path: "kid.maxAge",
      options: [
        { value: null, label: t("set.kid.maxAge.none") },
        ...[3, 7, 12, 16].map((n) => ({ value: n, label: t("set.kid.maxAge.n", { n }) })),
      ],
    },
    {
      kind: "action",
      id: "kidCollections",
      label: t("set.kid.collections"),
      value: s.kid.collections.length ? String(s.kid.collections.length) : t("set.all"),
      run: () => a.kidCollections(cols, s.kid.collections),
    },
  ];
}

function eventsItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    ...c.scripts.map(
      (e): Item => ({
        kind: "action",
        id: `ev:${e.event}`,
        label: e.event,
        value: e.scripts.length ? plural("set.scripts", e.scripts.length) : t("set.none"),
        run: () => a.testEvent(e.event, e.scripts),
      }),
    ),
    {
      kind: "choice",
      id: "timeout",
      label: t("set.events.timeoutS"),
      path: "events.timeoutS",
      options: [5, 10, 20, 30, 60].map((n) => ({ value: n, label: `${n} s` })),
    },
    { kind: "action", id: "folder", label: t("set.events.folder"), run: () => a.openFolder("scripts") },
  ];
}

function aboutItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const ab = c.about;
  return [
    { kind: "info", id: "version", label: "GameUnite", value: ab ? `${ab.version}${ab.portable ? ` · ${t("set.portable")}` : ""}` : "" },
    { kind: "action", id: "config", label: t("set.openConfig"), value: ab?.configDir ?? "", run: () => a.openFolder("config") },
    { kind: "action", id: "logs", label: t("set.openLogs"), run: () => a.openFolder("logs") },
    { kind: "sep", id: "sep1" },
    toggle("updates", t("set.updates"), "updates.enabled"),
    {
      kind: "action",
      id: "endpoint",
      label: t("set.updates.endpoint"),
      value: s.updates.endpoint || t("set.none"),
      run: () => a.editPath("updates.endpoint", t("set.updates.endpoint"), s.updates.endpoint || null),
    },
    { kind: "action", id: "check", label: t("set.update.check"), value: ab?.updatesReady ? "" : t("error.updates_off"), run: a.checkUpdate },
    { kind: "sep", id: "sep2" },
    { kind: "action", id: "reset", label: t("set.reset"), danger: true, run: a.resetSettings },
  ];
}

const PADS: PadKind[] = ["xbox", "playstation", "nintendo", "generic"];
const REMAP_ACTIONS = ["accept", "back", "favorite", "sound", "tab_prev", "tab_next", "page_prev", "page_next", "menu", "select"];
export const REMAP_BUTTONS: Btn[] = ["south", "east", "west", "north", "lb", "rb", "lt", "rt", "start", "select", "l3", "r3"];

/** Whose button names to print for `kind` (the glyph style can force one). */
function labelsFor(s: Settings, kind: PadKind): PadKind {
  return s.input.glyphs === "auto" ? kind : s.input.glyphs;
}

function controlsItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const labels = labelsFor(s, "xbox");
  return [
    {
      kind: "choice",
      id: "glyphs",
      label: t("set.glyphs"),
      path: "input.glyphs",
      options: (["auto", "xbox", "playstation", "nintendo", "generic"] as const).map((v) => ({ value: v, label: t(`set.glyphs.${v}`) })),
    },
    toggle("confirmEast", t("set.confirmEast"), "input.nintendoConfirmEast"),
    { kind: "sep", id: "sep1" },
    ...PADS.map(
      (k): Item => ({
        kind: "action",
        id: `pad:${k}`,
        label: t(`set.pad.${k}`),
        value: t(c.inputMap?.customized.includes(k) ? "set.pad.custom" : "set.pad.default"),
        run: () => a.openSub(`pad:${k}`, t(`set.pad.${k}`)),
      }),
    ),
    { kind: "action", id: "keyboard", label: t("set.keyboard"), run: () => a.openSub("keyboard", t("set.keyboard")) },
    { kind: "sep", id: "sep2" },
    toggle("exitCombo", t("set.exitCombo"), "launch.exitCombo"),
    {
      kind: "action",
      id: "exitButtons",
      label: t("set.exitButtons"),
      value: t("set.exitButtons.value", {
        a: buttonLabel(labels, s.input.exitButtons[0] as Btn),
        b: buttonLabel(labels, s.input.exitButtons[1] as Btn),
      }),
      run: () => a.pickExitButtons(labels, REMAP_BUTTONS),
    },
  ];
}

/** Sub-pages of the settings (`pad:<kind>`, `keyboard`). */
export function subItems(sub: string, s: Settings, map: InputMap | null, a: Actions): Item[] {
  if (sub === "keyboard") {
    const keys = keyMap(s.input.keyboard);
    return [
      ...KEY_ACTIONS.map(
        (k): Item => ({
          kind: "action",
          id: `key:${k}`,
          label: t(`set.action.${k}`),
          value: keys[k].map(prettyKey).join(" · ") || t("set.none"),
          run: () => void a.captureKey(k),
        }),
      ),
      { kind: "sep", id: "sep" },
      { kind: "action", id: "reset", label: t("set.keys.reset"), run: () => void a.resetKeys() },
    ];
  }
  const kind = sub.slice(4) as PadKind;
  const actions = map?.profiles[kind] ?? defaultActions(kind, s.input.nintendoConfirmEast);
  const labels = labelsFor(s, kind);
  return [
    ...REMAP_ACTIONS.map(
      (n): Item => ({
        kind: "action",
        id: `act:${n}`,
        label: t(`set.action.${n}`),
        value: actions[n] ? buttonLabel(labels, actions[n] as Btn) : "—",
        run: () => a.capturePad(kind, n),
      }),
    ),
    { kind: "sep", id: "sep" },
    { kind: "action", id: "reset", label: t("set.pad.reset"), run: () => a.resetPad(kind) },
  ];
}

type Builder = (s: Settings, c: SectionCtx, a: Actions) => Item[];

/** Filled section by section (tasks 14 to 18). */
const BUILDERS: Partial<Record<SectionId, Builder>> = {
  interface: interfaceItems,
  controls: controlsItems,
  launch: launchItems,
  library: libraryItems,
  saver: saverItems,
  parental: parentalItems,
  events: eventsItems,
  about: aboutItems,
};

export function sectionItems(id: SectionId, s: Settings, c: SectionCtx, a: Actions): Item[] {
  return BUILDERS[id]?.(s, c, a) ?? [];
}
