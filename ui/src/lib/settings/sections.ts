import { STEP_ORDER, startWithSystemKey } from "../setup";
import { api } from "../api";
import type { About } from "../bindings/About";
import type { ApolloStatus } from "../bindings/ApolloStatus";
import type { Btn } from "../bindings/Btn";
import type { Capabilities } from "../bindings/Capabilities";
import type { ClientHostView } from "../bindings/ClientHostView";
import type { CollectionRow } from "../bindings/CollectionRow";
import type { DeviceView } from "../bindings/DeviceView";
import type { FoundHostView } from "../bindings/FoundHostView";
import type { EventScripts } from "../bindings/EventScripts";
import type { HomeSpec } from "../bindings/HomeSpec";
import type { InputMap } from "../bindings/InputMap";
import type { PadKind } from "../bindings/PadKind";
import type { QualityInfo } from "../bindings/QualityInfo";
import type { RemoteStatus } from "../bindings/RemoteStatus";
import type { RootRow } from "../bindings/RootRow";
import type { UnrecognisedRow } from "../bindings/UnrecognisedRow";
import type { Settings } from "../bindings/Settings";
import type { SetupState } from "../bindings/SetupState";
import type { Step } from "../bindings/Step";
import type { StoresStatus } from "../bindings/StoresStatus";
import type { SystemEntry } from "../bindings/SystemEntry";
import type { Tier } from "../bindings/Tier";
import type { ThemeEntry } from "../bindings/ThemeEntry";
import type { ThemeView } from "../bindings/ThemeView";
import { collectionName } from "../collections";
import { buttonLabel, defaultActions } from "../glyphs";
import { LANGUAGES as UI_LANGUAGES, plural, locale, t } from "../i18n";
import { MEDIA_BASE } from "../media";
import { signIn } from "../phonelogin";
import { KEY_ACTIONS, keyMap, prettyKey } from "../keymap";
import { hostLabel, hostState } from "../remote";
import { textOn } from "../theme";
import { ui } from "../ui.svelte";
import type { Actions } from "./actions";
import { seconds, valueText, visibleItems, type Item, type Need, type SectionId } from "./items";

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
  theme: ThemeView | null;
  quality: QualityInfo | null;
  cheevosUser: string | null;
  stores: StoresStatus | null;
  remoteDevices: DeviceView[];
  remoteStatus: RemoteStatus | null;
  remoteFound: FoundHostView[];
  /** Android 17+: false while the player has not opened the local network to GameUnite. */
  localNetwork: boolean;
  remoteClientHosts: ClientHostView[];
  apollo: ApolloStatus | null;
  roots: RootRow[];
  unrecognised: UnrecognisedRow[];
  setup: SetupState | null;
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
  theme: null,
  quality: null,
  cheevosUser: null,
  stores: null,
  remoteDevices: [],
  remoteStatus: null,
  remoteFound: [],
  localNetwork: true,
  remoteClientHosts: [],
  apollo: null,
  roots: [],
  unrecognised: [],
  setup: null,
  hasCode: false,
});

type Part = keyof SectionCtx;

/** Everything a section reads besides settings.json, each with what it shows when it fails. */
const LOADERS: { [K in Part]?: () => Promise<SectionCtx[K]> } = {
  themes: () => api.themes().catch(() => []),
  systems: () => api.systemList().catch(() => []),
  collections: () => api.collections(true).catch(() => []),
  scripts: () => api.eventScripts().catch(() => []),
  about: () => api.about().catch(() => null),
  warnings: () => api.importWarnings().catch(() => []),
  home: () => api.homeSpec().catch(() => null),
  hasCode: () =>
    api
      .modeState()
      .then((m) => m.hasCode)
      .catch(() => false),
  inputMap: () => api.inputMap().catch(() => null),
  quality: () => api.qualityInfo().catch(() => null),
  cheevosUser: () => api.cheevosAccount().catch(() => null),
  stores: () => api.storesStatus().catch(() => null),
  remoteDevices: () => api.remoteDevices().catch(() => []),
  remoteStatus: () => api.remoteStatus().catch(() => null),
  localNetwork: () => api.localNetwork(false).catch(() => true),
  remoteFound: () => api.remoteDiscovered().catch(() => []),
  remoteClientHosts: () => api.remoteHosts().catch(() => []),
  apollo: () => api.remoteApolloStatus().catch(() => null),
  roots: () => api.rootsList().catch(() => []),
  unrecognised: () => api.unrecognisedList().catch(() => []),
  setup: () => api.setupState().catch(() => null),
};

/** Reads everything again, handing over each part as soon as it is there: one slow answer (a
 * search for hosts, an account) does not hold the others back. */
export async function loadContext(onPart: (part: Partial<SectionCtx>) => void): Promise<void> {
  await Promise.all(
    Object.entries(LOADERS).map(async ([key, read]) => {
      onPart({ [key]: await read() });
    }),
  );
}

/** Lines whose value comes from the context: until it is read they show "…", never a false zero. */
const FROM: Partial<Record<SectionId, Record<string, Part>>> = {
  emulators: { perSystem: "systems" },
  quality: { screen: "quality", gpu: "quality" },
  cheevos: { account: "cheevosUser" },
  library: { roots: "roots", unrecognised: "unrecognised", systems: "systems", warnings: "warnings" },
  stores: { steamAccount: "stores", epicAccount: "stores", gogAccount: "stores" },
  remote: { remoteFoundNone: "remoteFound", remoteClientNone: "remoteClientHosts" },
  host: {
    remoteSystems: "systems",
    remoteFingerprint: "remoteStatus",
    remoteApollo: "apollo",
    remoteApolloAdd: "apollo",
    remoteDevicesNone: "remoteDevices",
  },
  parental: { code: "hasCode", kidCollections: "collections", kidRows: "home" },
  theme: { rows: "home" },
  about: { version: "about", check: "about", skipped: "setup" },
};

/** Lines that open a page reading its own data: usable at once, whatever their value waits for. */
const OPENERS: ReadonlySet<string> = new Set(["roots", "unrecognised", "systems", "kidRows", "rows", "check"]);

/** The lines of a section, those still waiting for their data marked as such. */
export function pendingItems(id: SectionId, items: Item[], loaded: ReadonlySet<string>): Item[] {
  const from = FROM[id] ?? {};
  return items.map((i) => {
    const part = from[i.id];
    if (!part || loaded.has(part)) return i;
    if (i.kind === "action") return { ...i, value: "…", busy: !OPENERS.has(i.id) };
    return i.kind === "info" ? { ...i, value: "…" } : i;
  });
}

const toggle = (id: string, label: string, path: string, needs?: Need): Item => ({
  kind: "toggle",
  id,
  label,
  path,
  needs,
});

function interfaceItems(_s: Settings, _c: SectionCtx, _a: Actions): Item[] {
  const loc = locale();
  return [
    {
      kind: "choice",
      id: "language",
      label: t("set.language"),
      path: "language",
      options: [
        { value: null, label: t("set.language.system") },
        ...UI_LANGUAGES.map((l) => ({
          value: l.id,
          label: l.beta ? t("set.language.beta", { name: l.name }) : l.name,
        })),
      ],
    },
    ...(ui.capabilities?.platform === "android"
      ? [
          {
            kind: "choice" as const,
            id: "orientation",
            label: t("set.orientation"),
            path: "interface.orientation",
            options: (["auto", "landscape", "portrait"] as const).map((v) => ({
              value: v,
              label: t(`set.orientation.${v}`),
            })),
          },
        ]
      : []),
    { kind: "sep", id: "sep2", label: t("set.previews") },
    toggle("previews", t("set.previews.play"), "interface.previews"),
    {
      kind: "choice",
      id: "previewDelay",
      adjust: true,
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
    { kind: "sep", id: "sep3", label: t("set.uiSounds") },
    toggle("uiSounds", t("set.uiSounds.on"), "interface.uiSounds"),
    {
      kind: "choice",
      id: "uiSoundVolume",
      adjust: true,
      slider: true,
      label: t("set.uiSoundVolume"),
      path: "interface.uiSoundVolume",
      options: [20, 40, 60, 80, 100].map((v) => ({ value: v, label: `${v} %` })),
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

function startupItems(_s: Settings, _c: SectionCtx, a: Actions): Item[] {
  // Android: the app is always immersive and starts as the home app, not with the session.
  const android = ui.capabilities?.platform === "android";
  return [
    ...(android ? [] : [toggle("startFullscreen", t("set.startFullscreen"), "interface.startFullscreen")]),
    toggle("startWithWindows", t(startWithSystemKey(ui.capabilities)), "interface.startWithWindows", "canAutostart"),
    { kind: "action", id: "addToSteam", label: t("set.addToSteam"), needs: "canAddToSteam", run: a.addToSteam },
    ...(ui.capabilities?.platform === "android"
      ? [{ kind: "action" as const, id: "homeApp", label: t("set.homeApp"), run: a.setHomeApp }]
      : []),
  ];
}

function launchItems(_s: Settings, _c: SectionCtx, _a: Actions): Item[] {
  // Android decides how an app shows and comes back: only what GameUnite does itself is left.
  if (ui.capabilities?.platform === "android") {
    return [
      toggle("pauseInterface", t("set.pauseInterface"), "launch.pauseInterface"),
      toggle("trackPlaytime", t("set.trackPlaytime"), "launch.trackPlaytime"),
    ];
  }
  return [
    {
      kind: "choice",
      id: "emulatorWindow",
      label: t("set.emulatorWindow"),
      path: "launch.emulatorWindow",
      options: (["fullscreen", "windowed", "emulator"] as const).map((v) => ({
        value: v,
        label: t(`set.emulatorWindow.${v}`),
        detail: v === "windowed" ? t("set.emulatorWindow.windowedDetail") : undefined,
      })),
    },
    { kind: "sep", id: "sep1" },
    toggle("pauseInterface", t("set.pauseInterface"), "launch.pauseInterface"),
    toggle("minimizeOnLaunch", t("set.minimizeOnLaunch"), "launch.minimizeOnLaunch"),
    toggle("returnToFront", t("set.returnToFront"), "launch.returnToFront"),
    toggle("trackPlaytime", t("set.trackPlaytime"), "launch.trackPlaytime"),
  ];
}

function emulatorsItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    {
      kind: "action",
      id: "list",
      label: t("set.emulators.open"),
      needs: "canConfigureEmulators",
      run: a.openEmulators,
    },
    {
      kind: "action",
      id: "perSystem",
      label: t("set.emulators"),
      value: plural("meta.systems", c.systems.filter((x) => !x.hidden).length),
      run: () => a.systemEmulators(c.systems),
    },
    {
      kind: "action",
      id: "bios",
      label: t("set.emulators.bios"),
      needs: "canConfigureEmulators",
      run: a.openSystemFiles,
    },
  ];
}

const TIERS: Tier[] = ["light", "medium", "high", "very_high"];
const tierLabel = (tier: Tier): string => t(`quality.tier.${tier}`);

function qualityItems(_s: Settings, c: SectionCtx, _a: Actions): Item[] {
  const q = c.quality;
  const auto = q?.autoTier ?? "medium";
  const d = q?.display;
  const screen = d ? `${d.width} × ${d.height} @ ${d.hz} Hz${q?.override ? ` (${t("quality.override")})` : ""}` : "-";
  const gpu = q?.gpu ? `${q.gpu.name}${q.gpu.vramMb ? ` · ${q.gpu.vramMb} MB` : ""}` : "-";
  return [
    { kind: "info", id: "gpu", label: t("quality.gpu"), value: gpu },
    { kind: "info", id: "screen", label: t("quality.screen"), value: screen },
    {
      kind: "info",
      id: "tierAuto",
      label: t("quality.tier"),
      value: t("quality.tier.auto", { tier: tierLabel(auto) }),
    },
    {
      kind: "choice",
      id: "forcedTier",
      label: t("quality.forcedTier"),
      path: "quality.forcedTier",
      options: [
        { value: null, label: t("quality.tier.auto", { tier: tierLabel(auto) }) },
        ...TIERS.map((x) => ({ value: x, label: tierLabel(x) })),
      ],
    },
    toggle("widescreenDefault", t("quality.widescreen.default"), "quality.widescreen"),
  ];
}

function cheevosItems(_s: Settings, c: SectionCtx, _a: Actions): Item[] {
  // A QR code: the phone types the key and the password (UX audit 2026-11-17).
  const login = () => signIn("cheevos");
  const logout = async () => {
    if (!(await ui.confirm(t("cheevos.logout"), t("cheevos.logout")))) return;
    try {
      await api.cheevosLogout();
      ui.settingsVersion++;
      ui.notify(t("cheevos.logout.done"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  };
  return [
    { kind: "info", id: "account", label: t("cheevos.account"), value: c.cheevosUser ?? t("cheevos.none") },
    c.cheevosUser
      ? { kind: "action", id: "logout", label: t("cheevos.logout"), run: logout }
      : { kind: "action", id: "login", label: t("cheevos.login"), run: login },
    { kind: "sep", id: "sep1" },
    {
      kind: "toggle",
      id: "hardcore",
      label: t("cheevos.hardcore"),
      path: "cheevos.hardcore",
      detail: t("cheevos.hardcore.detail"),
    },
  ];
}

/** ES-DE is part of this library: its paths are set or its systems were read. Otherwise the
 * ES-DE lines (write-back, duplicates) mean nothing to the user and stay hidden. */
export function usesEsde(s: Settings, c: SectionCtx): boolean {
  return !!(s.esdeDataDir || s.esdeInstallDir) || c.systems.some((x) => x.source === "esde");
}

function libraryItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const shown = c.systems.filter((x) => !s.library.hiddenSystems.includes(x.id)).length;
  return [
    {
      kind: "action",
      id: "roots",
      label: t("roots.title"),
      value: plural("roots.folders", c.roots.length),
      run: a.openRoots,
    },
    {
      kind: "action",
      id: "unrecognised",
      label: t("roots.unrecognised.title"),
      value: String(c.unrecognised.length),
      run: a.openUnrecognised,
    },
    { kind: "sep", id: "sep0" },
    {
      kind: "action",
      id: "systems",
      label: t("set.systems"),
      value: `${shown} / ${c.systems.length}`,
      run: a.openSystemsEditor,
    },
    { kind: "sep", id: "sep1" },
    toggle("showHidden", t("set.showHiddenGames"), "library.showHiddenGames"),
    { kind: "action", id: "importFrontend", label: t("frontends.settings"), run: a.openImportFrontend },
    ...(usesEsde(s, c) ? [toggle("writeBack", t("set.writeBack"), "esde.writeBack")] : []),
    { kind: "sep", id: "sep2" },
    {
      kind: "choice",
      id: "purge",
      label: t("set.purge"),
      path: "library.purgeMissingAfterDays",
      options: [7, 30, 90, 365].map((n) => ({ value: n, label: t("set.days", { n }) })),
    },
    ...(ui.capabilities?.platform === "android"
      ? [
          { kind: "sep" as const, id: "sepAndroid" },
          toggle("androidGames", t("androidApps.games"), "androidApps.games"),
          toggle("androidAllApps", t("androidApps.allApps"), "androidApps.allApps"),
        ]
      : []),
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

function storesItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const connectByCode = async (store: "epic" | "gog") => {
    try {
      const url = await api.storeLoginUrl(store);
      await ui.askText(
        t("store.phone"),
        "",
        async (code) => {
          try {
            await api.storeConnectCode(store, code);
            await ui.closeModal();
            ui.settingsVersion++;
            ui.notify(t(`store.${store}.connected`));
          } catch (e) {
            await ui.closeModal();
            ui.notify(ui.errorText(e));
          }
        },
        { hint: t("store.phone.hint", { url }) },
      );
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  };
  const st = c.stores;
  const connected = st?.steamConnected ?? false;
  const when = st?.steamRefreshedAt ? new Date(st.steamRefreshedAt * 1000).toLocaleDateString(locale()) : "";
  const value = connected
    ? [st?.steamId ?? "", when ? t("store.steam.refreshed", { when }) : ""].filter(Boolean).join(" · ")
    : t("store.steam.connect");
  // A QR code: the phone types the key, and the profile when no Steam client is signed in here.
  const connect = () => signIn("steam", { needsAccount: !st?.steamId });
  const disconnect = async () => {
    if (!(await ui.confirm(t("store.steam.disconnect"), t("store.steam.disconnect")))) return;
    try {
      await api.steamDisconnect();
      ui.settingsVersion++;
      ui.notify(t("store.steam.disconnected"));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  };
  const connectTool = async (store: "epic" | "gog") => {
    try {
      await api.storeConnect(store);
      ui.settingsVersion++;
      ui.notify(t(`store.${store}.connected`));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  };
  const disconnectTool = async (store: "epic" | "gog") => {
    if (!(await ui.confirm(t(`store.${store}.disconnect`), t(`store.${store}.disconnect`)))) return;
    try {
      await api.storeDisconnect(store);
      ui.settingsVersion++;
      ui.notify(t(`store.${store}.disconnected`));
    } catch (e) {
      ui.notify(ui.errorText(e));
    }
  };
  return [
    toggle("steam", "Steam", "pcGames.steam"),
    {
      kind: "action",
      id: "steamAccount",
      label: t("store.steam.account"),
      value,
      run: connected ? disconnect : connect,
    },
    toggle("epic", "Epic Games", "pcGames.epic"),
    {
      kind: "action",
      id: "epicAccount",
      label: t("store.epic.account"),
      value: st?.epicConnected ? t("store.epic.connected") : t("store.epic.connect"),
      run: () => (st?.epicConnected ? disconnectTool("epic") : connectTool("epic")),
    },
    { kind: "action", id: "epicPhone", label: t("store.phone"), value: "", run: () => connectByCode("epic") },
    toggle("gog", "GOG", "pcGames.gog"),
    {
      kind: "action",
      id: "gogAccount",
      label: t("store.gog.account"),
      value: st?.gogConnected ? t("store.gog.connected") : t("store.gog.connect"),
      run: () => (st?.gogConnected ? disconnectTool("gog") : connectTool("gog")),
    },
    { kind: "action", id: "gogPhone", label: t("store.phone"), value: "", run: () => connectByCode("gog") },
    { kind: "info", id: "toolsNote", label: "", value: t("store.tools.note") },
    toggle("ubisoft", "Ubisoft Connect", "pcGames.ubisoft"),
    toggle("ea", "EA app", "pcGames.ea"),
    toggle("battlenet", "Battle.net", "pcGames.battlenet"),
    toggle("xbox", "Xbox", "pcGames.xbox"),
    toggle("riot", "Riot Games", "pcGames.riot"),
    toggle("ankama", "Ankama Launcher", "pcGames.ankama"),
    toggle("minecraft", "Minecraft", "pcGames.minecraft"),
    toggle("amazon", "Amazon Games", "pcGames.amazon"),
    toggle("itch", "itch.io", "pcGames.itch"),
    toggle("rockstar", "Rockstar Games", "pcGames.rockstar"),
    toggle("hoyoverse", "HoYoPlay", "pcGames.hoyoverse"),
    toggle("wargaming", "Wargaming Game Center", "pcGames.wargaming"),
    toggle("roblox", "Roblox", "pcGames.roblox"),
    toggle("lutris", "Lutris", "pcGames.lutris"),
    toggle("launchers", t("store.launchers"), "pcGames.launchers"),
    toggle("local", t("store.outside"), "pcGames.local"),
    { kind: "sep", id: "sepCustom" },
    { kind: "action", id: "addGame", label: t("addgame.title"), run: () => ui.open({ kind: "add_game" }) },
    ...s.pcGames.customGames.map((g) => ({
      kind: "action" as const,
      id: `custom:${g.id}`,
      label: g.name || g.target,
      value: t("addgame.edit"),
      run: () => ui.open({ kind: "add_game", id: g.id }),
    })),
    { kind: "sep", id: "sep1" },
    {
      kind: "info",
      id: "gogLocal",
      label: t("store.local.gog"),
      value: t(st?.gogGalaxy ? "store.local.found" : "store.local.missing"),
    },
    {
      kind: "info",
      id: "legendaryLocal",
      label: t("store.local.legendary"),
      value: t(st?.legendary ? "store.local.found" : "store.local.missing"),
    },
    { kind: "sep", id: "sep2" },
    toggle("showOwned", t("store.showOwned"), "pcGames.showOwned"),
    ...(usesEsde(s, c) ? [toggle("dupes", t("set.hideEsdeDuplicates"), "pcGames.hideEsdeDuplicates")] : []),
    {
      kind: "action",
      id: "exclude",
      label: t("set.pcExclude"),
      value: plural("meta.games", s.pcGames.exclude.length),
      run: () => a.editList("pcGames.exclude", t("set.pcExclude"), s.pcGames.exclude, false),
    },
    { kind: "sep", id: "sep3" },
    toggle("pauseDownloads", t("download.pause_while_playing"), "pcGames.pauseWhilePlaying"),
  ];
}

function remoteItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const items: Item[] = [];
  if (c.remoteFound.length) {
    for (const h of c.remoteFound) {
      items.push({
        kind: "action",
        id: `remoteFound:${h.id}`,
        label: hostLabel(h),
        value: t("set.remote.client.pair"),
        run: () => a.pairRemoteHost(h),
      });
    }
  } else if (!c.localNetwork) {
    items.push({
      kind: "action",
      id: "remoteDenied",
      label: t("emu.android.permission.open"),
      value: t("remote.network.denied"),
      run: () => a.openAppSettings(),
    });
  } else {
    items.push({
      kind: "info",
      id: "remoteFoundNone",
      label: t("set.remote.found"),
      value: t("set.remote.found.none"),
    });
  }
  items.push({
    kind: "action",
    id: "remoteAddress",
    label: t("set.remote.client.address"),
    run: () => a.addRemoteByAddress(),
  });
  if (c.remoteClientHosts.length) {
    for (const h of c.remoteClientHosts) {
      items.push({
        kind: "action",
        id: `remoteHost:${h.id}`,
        label: hostLabel(h),
        value: `${t(`set.remote.client.${hostState(h)}`)} · ${t("set.remote.client.forget")}`,
        run: () => a.forgetRemoteHost(h),
      });
    }
  } else {
    items.push({
      kind: "info",
      id: "remoteClientNone",
      label: t("set.remote.client.paired"),
      value: t("set.remote.devices.none"),
    });
  }
  items.push({
    kind: "choice",
    id: "remotePrefer",
    label: t("set.remote.client.prefer"),
    path: "remote.prefer",
    options: [
      { value: "local", label: t("set.remote.client.prefer.local") },
      { value: "remote", label: t("set.remote.client.prefer.remote") },
    ],
  });
  items.push(toggle("remotePassResolution", t("set.remote.client.passResolution"), "remote.passResolution"));
  return items;
}

function hostItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const systems = [
    { value: "pcgames", label: t("set.remote.pc") },
    // The PC games are a system of the library too: listed once, under their own name above.
    ...c.systems.filter((x) => !x.hidden && x.id !== "pcgames").map((x) => ({ value: x.id, label: x.fullName })),
  ];
  const items: Item[] = [];
  items.push(
    toggle("remoteHost", t("set.remote.host"), "remote.hostEnabled"),
    {
      kind: "action",
      id: "remoteName",
      label: t("set.remote.name"),
      value: s.remote.hostName || t("set.remote.name.default"),
      run: () => a.editRemoteName(s.remote.hostName),
    },
    {
      kind: "action",
      id: "remoteSystems",
      label: t("set.remote.systems"),
      value: plural("meta.systems", s.remote.sharedSystems.length),
      run: () => a.toggleList("remote.sharedSystems", t("set.remote.systems"), systems, s.remote.sharedSystems),
    },
    { kind: "info", id: "remotePort", label: t("set.remote.port"), value: String(s.remote.port) },
  );
  if (s.remote.hostEnabled) {
    items.push({
      kind: "info",
      id: "remoteFingerprint",
      label: t("set.remote.fingerprint"),
      value: c.remoteStatus?.running ? (c.remoteStatus.fingerprint ?? "") : t("set.remote.stopped"),
    });
  }
  // GameUnite prepares the streamer on Windows and Linux, and the wake-up over the network on
  // Windows only: elsewhere these lines would promise what it does not do.
  const platform = ui.capabilities?.platform;
  const apollo = c.apollo;
  const streamer: Item[] = [];
  streamer.push({
    kind: "info",
    id: "remoteApollo",
    label: t("set.remote.apollo"),
    value: apollo?.installed
      ? apollo.serviceRunning
        ? t("set.remote.apollo.running")
        : t("set.remote.apollo.stopped")
      : t("set.remote.apollo.missing"),
  });
  streamer.push({
    kind: "action",
    id: "remoteApolloAdd",
    label: t("set.remote.apollo.add"),
    value: apollo?.ready ? t("set.remote.apollo.present") : "",
    run: () => a.addToApollo(),
  });
  if (!platform || platform === "windows" || platform === "linux") items.push(...streamer);
  if (!platform || platform === "windows") {
    items.push({
      kind: "info",
      id: "remoteWol",
      label: t("set.remote.wol"),
      value: t("set.remote.wol.hint"),
    });
  }
  items.push({ kind: "sep", id: "remoteSep" });
  if (c.remoteDevices.length) {
    for (const d of c.remoteDevices) {
      items.push({
        kind: "action",
        id: `remoteDev:${d.id}`,
        label: d.name,
        value: `${new Date(d.pairedAt * 1000).toLocaleDateString(locale())} · ${t("set.remote.remove")}`,
        run: () => a.removeRemoteDevice(d),
      });
    }
  } else {
    items.push({
      kind: "info",
      id: "remoteDevicesNone",
      label: t("set.remote.devices"),
      value: t("set.remote.devices.none"),
    });
  }
  return items;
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
    {
      kind: "action",
      id: "kidRows",
      label: t("set.kid.rows"),
      value: c.home ? String(c.home.rows.filter((r) => r.visibleInKidMode).length) : "",
      run: a.openHomeEditor,
    },
  ];
}

function homeItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    {
      kind: "action",
      id: "rows",
      label: t("homeedit.title"),
      value: c.home ? plural("homeedit.rows", c.home.rows.length) : "",
      run: a.openHomeEditor,
    },
    { kind: "action", id: "reset", label: t("homeedit.reset"), run: a.resetHome },
  ];
}

/** What only a tinkerer changes: forced-quit delays, ES-DE paths, event scripts, files. */
function advancedItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const secs = (list: number[]) => list.map((n) => ({ value: n, label: `${n} s` }));
  const path = (id: string, key: "esdeDataDir" | "esdeInstallDir" | "romDir"): Item => ({
    kind: "action",
    id,
    label: t(`set.${key}`),
    value: s[key] ?? t("set.path.auto"),
    run: () => a.editPath(key, t(`set.${key}`), s[key]),
  });
  const ab = c.about;
  const android = ui.capabilities?.platform === "android";
  return [
    {
      kind: "choice",
      id: "killAfterS",
      label: t("set.killAfter"),
      path: "launch.killAfterS",
      options: secs([3, 6, 10, 15, 30]),
      needs: "canWatchProcess",
    },
    {
      kind: "choice",
      id: "pcKillAfterS",
      label: t("set.pcKillAfter"),
      path: "launch.pcKillAfterS",
      options: secs([6, 12, 20, 30, 60]),
      needs: "canKillGame",
    },
    {
      kind: "action",
      id: "selfExit",
      label: t("set.selfExit"),
      value: s.launch.selfExitEmulators.join(", ") || t("set.none"),
      run: () => a.editList("launch.selfExitEmulators", t("set.selfExit"), s.launch.selfExitEmulators),
    },
    { kind: "sep", id: "sepEsde" },
    path("romDir", "romDir"),
    path("esdeDataDir", "esdeDataDir"),
    path("esdeInstallDir", "esdeInstallDir"),
    { kind: "sep", id: "sepEvents" },
    ...eventsItems(s, c, a),
    { kind: "sep", id: "sepFiles" },
    ...(android
      ? []
      : [
          {
            kind: "action" as const,
            id: "endpoint",
            label: t("set.updates.endpoint"),
            value: s.updates.endpoint || t("set.updates.official"),
            run: () => a.editPath("updates.endpoint", t("set.updates.endpoint"), s.updates.endpoint || null),
          },
        ]),
    {
      kind: "action",
      id: "config",
      label: t("set.openConfig"),
      value: ab?.configDir ?? "",
      run: () => a.openFolder("config"),
    },
    { kind: "action", id: "logs", label: t("set.openLogs"), run: () => a.openFolder("logs") },
  ];
}

function eventsItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    ...c.scripts.map((e): Item => ({
      kind: "action",
      id: `ev:${e.event}`,
      label: e.event,
      value: e.scripts.length ? plural("set.scripts", e.scripts.length) : t("set.none"),
      run: () => a.testEvent(e.event, e.scripts),
    })),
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
  // Android updates come from the GitHub release (A3.3): no endpoint to configure, always on.
  const android = ui.capabilities?.platform === "android";
  return [
    {
      kind: "info",
      id: "version",
      label: "GameUnite",
      value: ab ? `${ab.version}${ab.portable ? ` · ${t("set.portable")}` : ""}` : "",
    },
    ...(android ? [] : [toggle("updates", t("set.updates"), "updates.enabled")]),
    {
      kind: "action",
      id: "check",
      label: t("set.update.check"),
      value: android || ab?.updatesReady ? "" : t("error.updates_off"),
      run: a.checkUpdate,
    },
    { kind: "action", id: "licenses", label: t("set.licenses"), run: a.openLicenses },
    { kind: "sep", id: "sep1" },
    ...setupItems(s, c, a),
    { kind: "sep", id: "sep2" },
    { kind: "action", id: "reset", label: t("set.reset"), danger: true, run: a.resetSettings },
  ];
}

const PADS: PadKind[] = ["xbox", "playstation", "nintendo", "generic"];
const REMAP_ACTIONS = [
  "accept",
  "back",
  "favorite",
  "sound",
  "tab_prev",
  "tab_next",
  "page_prev",
  "page_next",
  "menu",
  "select",
];
export const REMAP_BUTTONS: Btn[] = [
  "south",
  "east",
  "west",
  "north",
  "lb",
  "rb",
  "lt",
  "rt",
  "start",
  "select",
  "l3",
  "r3",
];

/** Whose button names to print for `kind` (the glyph style can force one). */
function labelsFor(s: Settings, kind: PadKind): PadKind {
  return s.input.glyphs === "auto" ? kind : s.input.glyphs;
}

function controlsItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  return [
    {
      kind: "choice",
      id: "glyphs",
      label: t("set.glyphs"),
      path: "input.glyphs",
      options: (["auto", "xbox", "playstation", "nintendo", "generic"] as const).map((v) => ({
        value: v,
        label: t(`set.glyphs.${v}`),
      })),
    },
    toggle("confirmEast", t("set.confirmEast"), "input.nintendoConfirmEast"),
    { kind: "sep", id: "sep1" },
    ...PADS.map((k): Item => ({
      kind: "action",
      id: `pad:${k}`,
      label: t(`set.pad.${k}`),
      value: t(c.inputMap?.customized.includes(k) ? "set.pad.custom" : "set.pad.default"),
      run: () => a.openSub(`pad:${k}`, t(`set.pad.${k}`)),
    })),
    { kind: "action", id: "keyboard", label: t("set.keyboard"), run: () => a.openSub("keyboard", t("set.keyboard")) },
  ];
}

function gamepadsItems(s: Settings, _c: SectionCtx, a: Actions): Item[] {
  const labels = labelsFor(s, "xbox");
  return [
    { kind: "action", id: "players", label: t("set.controls.players"), run: a.openPlayers },
    { kind: "sep", id: "sep1" },
    toggle("exitCombo", t("set.exitCombo"), "launch.exitCombo", "hasExitCombo"),
    {
      kind: "action",
      id: "exitButtons",
      needs: "hasExitCombo",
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
      ...KEY_ACTIONS.map((k): Item => ({
        kind: "action",
        id: `key:${k}`,
        label: t(`set.action.${k}`),
        value: keys[k].map(prettyKey).join(" · ") || t("set.none"),
        run: () => void a.captureKey(k),
      })),
      { kind: "sep", id: "sep" },
      { kind: "action", id: "reset", label: t("set.keys.reset"), run: () => void a.resetKeys() },
    ];
  }
  const kind = sub.slice(4) as PadKind;
  const actions = map?.profiles[kind] ?? defaultActions(kind, s.input.nintendoConfirmEast);
  const labels = labelsFor(s, kind);
  return [
    ...REMAP_ACTIONS.map((n): Item => ({
      kind: "action",
      id: `act:${n}`,
      label: t(`set.action.${n}`),
      value: actions[n] ? buttonLabel(labels, actions[n] as Btn) : "—",
      run: () => a.capturePad(kind, n),
    })),
    { kind: "sep", id: "sep" },
    { kind: "action", id: "reset", label: t("set.pad.reset"), run: () => a.resetPad(kind) },
  ];
}

const ACCENTS: [string, string][] = [
  ["#f4f5f7", "white"],
  ["#4da3ff", "blue"],
  ["#3ddc84", "green"],
  ["#ffd23f", "yellow"],
  ["#ff8a3d", "orange"],
  ["#ff5a6e", "red"],
  ["#b18cff", "purple"],
  ["#ff7ac6", "pink"],
];
const BACKGROUNDS: [string, string][] = [
  ["#0b0c10", "night"],
  ["#161a22", "slate"],
  ["#0b1426", "navy"],
  ["#0d1a14", "forest"],
  ["#1c0d12", "wine"],
  ["#1e1f24", "grey"],
];

function themeItems(s: Settings, c: SectionCtx, a: Actions): Item[] {
  const v = c.theme;
  const pct = (n: number) => `${n} %`;
  const same = (x: unknown, y: unknown) => JSON.stringify(x) === JSON.stringify(y);
  const items: Item[] = [
    {
      kind: "choice",
      id: "theme",
      label: t("set.theme"),
      path: "display.theme",
      options: c.themes.map((x) => ({
        value: x.id,
        label: x.name,
        detail: x.builtin ? t("set.theme.builtin") : undefined,
        image: x.preview ? `${MEDIA_BASE}theme-preview/${x.id}` : undefined,
      })),
    },
    {
      kind: "action",
      id: "duplicate",
      label: t("set.theme.duplicate"),
      run: () => a.duplicateTheme(s.display.theme, v?.name ?? "Salon"),
    },
  ];
  if (v && !v.builtin) {
    const tm = v.theme;
    const line = (
      id: string,
      label: string,
      list: { value: unknown; label: string }[],
      current: unknown,
      set: (x: unknown) => Promise<void>,
    ): Item => ({
      kind: "action",
      id,
      label,
      value: list.find((o) => same(o.value, current))?.label ?? String(current),
      run: () =>
        a.themeChoice(
          label,
          list.map((o) => ({ ...o, on: same(o.value, current) })),
          set,
        ),
    });
    const colors = (list: [string, string][]) => list.map(([hex, name]) => ({ value: hex, label: t(`color.${name}`) }));
    items.push(
      { kind: "sep", id: "sep1" },
      line("accent", t("set.theme.accent"), colors(ACCENTS), tm.colors.accent, async (x) => {
        await a.themeValue("colors.accent", x);
        await a.themeValue("colors.accentText", textOn(String(x)));
      }),
      line("background", t("set.theme.background"), colors(BACKGROUNDS), tm.colors.background, (x) =>
        a.themeValue("colors.background", x),
      ),
      line("favorite", t("set.theme.favorite"), colors(ACCENTS), tm.colors.favorite, (x) =>
        a.themeValue("colors.favorite", x),
      ),
      line(
        "sizes",
        t("set.theme.sizes"),
        [80, 90, 100, 115, 130].map((n) => ({ value: n, label: pct(n) })),
        tm.sizes.tile,
        async (x) => {
          for (const k of ["tile", "poster", "system"]) await a.themeValue(`sizes.${k}`, x);
        },
      ),
      line(
        "radius",
        t("set.theme.radius"),
        [0, 50, 100, 150].map((n) => ({ value: n, label: pct(n) })),
        tm.radius,
        (x) => a.themeValue("radius", x),
      ),
      line(
        "blur",
        t("set.theme.blur"),
        [0, 10, 18, 30].map((n) => ({ value: n, label: `${n} px` })),
        tm.backdrop.blur,
        (x) => a.themeValue("backdrop.blur", x),
      ),
      line(
        "dim",
        t("set.theme.dim"),
        [0.5, 0.65, 0.75, 0.85].map((n) => ({ value: n, label: pct(Math.round(n * 100)) })),
        tm.backdrop.dim,
        (x) => a.themeValue("backdrop.dim", x),
      ),
      line(
        "anchor",
        t("set.theme.anchor"),
        [45, 55, 65].map((n) => ({ value: n, label: pct(n) })),
        tm.anchor,
        (x) => a.themeValue("anchor", x),
      ),
      line(
        "videos",
        t("set.theme.videos"),
        [
          { value: true, label: t("common.on") },
          { value: false, label: t("common.off") },
        ],
        tm.videos,
        (x) => a.themeValue("videos", x),
      ),
      line(
        "animations",
        t("set.theme.animations"),
        (["normal", "reduced"] as const).map((x) => ({ value: x, label: t(`set.theme.animations.${x}`) })),
        tm.animations,
        (x) => a.themeValue("animations", x),
      ),
      {
        kind: "action",
        id: "delete",
        label: t("set.theme.delete"),
        danger: true,
        run: () => a.deleteTheme(v.id, v.name),
      },
    );
  }
  items.push(
    { kind: "sep", id: "sep2" },
    ...homeItems(s, c, a),
    { kind: "sep", id: "sep3" },
    {
      kind: "choice",
      id: "density",
      label: t("set.density"),
      path: "display.density",
      options: (["auto", "compact", "normal", "large"] as const).map((d) => ({
        value: d,
        label: t(`set.density.${d}`),
      })),
    },
    {
      kind: "choice",
      id: "textScale",
      label: t("set.textScale"),
      path: "display.textScale",
      options: [85, 100, 115, 130].map((n) => ({ value: n, label: pct(n) })),
    },
    {
      kind: "choice",
      id: "overscan",
      label: t("set.overscan"),
      path: "display.overscan",
      options: [0, 1, 2, 3, 4, 5].map((n) => ({ value: n, label: n ? pct(n) : t("set.none") })),
    },
  );
  return items;
}

const SOURCES = ["screenscraper", "launchbox", "libretro"];
const REGIONS = ["fr", "eu", "us", "wor", "jp"];
const LANGUAGES = ["fr", "en"];
const MEDIA = [
  "cover",
  "back",
  "fanart",
  "screenshot",
  "titlescreen",
  "marquee",
  "3dbox",
  "physical",
  "video",
  "manual",
  "miximage",
];

function scraperItems(s: Settings, _c: SectionCtx, a: Actions): Item[] {
  const sc = s.scraper;
  return [
    { kind: "action", id: "screen", label: t("set.scraper.screen"), run: a.openScraper },
    {
      kind: "choice",
      id: "overwrite",
      label: t("set.scraper.fill"),
      path: "scraper.overwrite",
      options: [
        { value: false, label: t("set.scraper.fill.empty") },
        { value: true, label: t("set.scraper.fill.all") },
      ],
    },
    toggle("auto", t("set.scraper.auto"), "scraper.auto"),
    toggle("duringGame", t("set.scraper.duringGame"), "scraper.duringGame"),
    {
      kind: "choice",
      id: "retryDays",
      label: t("set.scraper.retryDays"),
      path: "scraper.retryDays",
      options: [7, 30, 90].map((n) => ({ value: n, label: t("set.days", { n }) })),
    },
    { kind: "sep", id: "sep1" },
    {
      kind: "action",
      id: "sources",
      label: t("set.scraper.sources"),
      value: sc.sources.map((x) => t(`set.scraper.source.${x}`)).join(" › "),
      run: () =>
        a.reorderList("scraper.sources", t("set.scraper.sources"), sc.sources.length ? sc.sources : SOURCES, (x) =>
          t(`set.scraper.source.${x}`),
        ),
    },
    {
      kind: "action",
      id: "regions",
      label: t("set.scraper.regions"),
      value: sc.regions.join(" › "),
      run: () =>
        a.reorderList("scraper.regions", t("set.scraper.regions"), sc.regions.length ? sc.regions : REGIONS, (x) =>
          t(`set.scraper.region.${x}`),
        ),
    },
    {
      kind: "action",
      id: "languages",
      label: t("set.scraper.languages"),
      value: sc.languages.join(" › "),
      run: () =>
        a.reorderList(
          "scraper.languages",
          t("set.scraper.languages"),
          sc.languages.length ? sc.languages : LANGUAGES,
          (x) => (x === "fr" ? "Français" : "English"),
        ),
    },
    {
      kind: "action",
      id: "media",
      label: t("set.scraper.media"),
      value: String(sc.media.length),
      run: () =>
        a.toggleList(
          "scraper.media",
          t("set.scraper.media"),
          MEDIA.map((m) => ({ value: m, label: t(`media.kind.${m}`) })),
          sc.media,
        ),
    },
  ];
}

function setupItems(_s: Settings, c: SectionCtx, a: Actions): Item[] {
  // Only the current steps: a setup.json from the first version keeps keys no longer asked.
  const steps = Object.fromEntries(
    Object.entries(c.setup?.steps ?? {}).filter(([k]) => STEP_ORDER.includes(k as Step)),
  );
  const skipped = Object.values(steps).filter((r) => r?.status === "skipped").length;
  const failed = Object.entries(steps)
    .filter(([, r]) => r?.status === "failed")
    .map(([step]) => step as Step);
  return [
    { kind: "action", id: "run", label: t("setup.run"), run: () => a.resetSetup() },
    {
      kind: "info",
      id: "skipped",
      label: t("setup.skipped"),
      value: skipped ? String(skipped) : t("setup.skipped.none"),
    },
    ...failed.map((step): Item => ({
      kind: "action",
      id: `setup:${step}`,
      label: t(`setup.step.${step}`),
      value: t("setup.redo"),
      run: () => a.openSetup(step),
    })),
  ];
}

type Builder = (s: Settings, c: SectionCtx, a: Actions) => Item[];

/** Filled section by section (tasks 14 to 18). */
const BUILDERS: Partial<Record<SectionId, Builder>> = {
  interface: interfaceItems,
  controls: controlsItems,
  launch: launchItems,
  emulators: emulatorsItems,
  quality: qualityItems,
  cheevos: cheevosItems,
  library: libraryItems,
  stores: storesItems,
  remote: remoteItems,
  scraper: scraperItems,
  saver: saverItems,
  theme: themeItems,
  parental: parentalItems,
  advanced: advancedItems,
  about: aboutItems,
  gamepads: gamepadsItems,
  startup: startupItems,
  host: hostItems,
};

export function sectionItems(
  id: SectionId,
  s: Settings,
  c: SectionCtx,
  a: Actions,
  caps: Capabilities | null = ui.capabilities,
): Item[] {
  return visibleItems(BUILDERS[id]?.(s, c, a) ?? [], caps);
}

/** The line that sums a section up in a phone's list of sections. */
export const SUMMARY: Partial<Record<SectionId, string>> = {
  emulators: "perSystem",
  quality: "forcedTier",
  launch: "emulatorWindow",
  cheevos: "account",
  library: "roots",
  interface: "language",
  theme: "theme",
  controls: "glyphs",
  saver: "delay",
  parental: "mode",
  about: "version",
};

/** What a section is set to, in a word or two; empty when no line says it. */
export function sectionSummary(id: SectionId, items: Item[], s: Settings): string {
  const line = items.find((i) => i.id === SUMMARY[id]);
  return line ? valueText(line, s, t("common.on"), t("common.off")) : "";
}
