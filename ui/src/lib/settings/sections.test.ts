import { beforeEach, describe, expect, it } from "vitest";
import { LANGUAGES, setLanguage, t } from "../i18n";
import { ui } from "../ui.svelte";
import type { Actions } from "./actions";
import { SECTIONS, SECTION_GROUPS, type SectionId } from "./items";
import { emptyContext, pendingItems, sectionItems, sectionSummary, SUMMARY, subItems } from "./sections";
import type { SectionCtx } from "./sections";
import type { Settings } from "../bindings/Settings";

/** Every action does nothing: only the shape of the sections is tested. */
export const noActions = new Proxy({}, { get: () => () => undefined }) as Actions;

export const settings = {
  language: null,
  interface: {
    mode: "full",
    code: [],
    startFullscreen: true,
    startWithWindows: false,
    previews: true,
    previewDelayMs: 1300,
    previewSound: "auto",
    uiSounds: true,
    uiSoundVolume: 60,
  },
  screensaver: { delayMin: 10, kind: "video", source: "all" },
} as unknown as Settings;

/** Every settings group a builder reads. */
const every = {
  ...settings,
  input: { nintendoConfirmEast: true, glyphs: "auto", profiles: {}, keyboard: {}, exitButtons: ["select", "start"] },
  launch: {
    emulatorWindow: "fullscreen",
    exitCombo: true,
    killAfterS: 6,
    pcKillAfterS: 12,
    selfExitEmulators: [],
    pauseInterface: true,
    minimizeOnLaunch: false,
    returnToFront: true,
    trackPlaytime: true,
    emulatorLogs: {},
  },
  esde: { writeBack: true },
  esdeDataDir: null,
  esdeInstallDir: null,
  romDir: null,
  pcGames: {
    steam: true,
    epic: true,
    ubisoft: true,
    gog: true,
    ea: true,
    battlenet: true,
    xbox: true,
    riot: true,
    ankama: true,
    minecraft: true,
    amazon: true,
    itch: true,
    rockstar: true,
    hoyoverse: true,
    wargaming: true,
    roblox: true,
    lutris: true,
    launchers: true,
    customGames: [],
    showOwned: true,
    steamId: null,
    exclude: [],
    hideEsdeDuplicates: true,
    pauseWhilePlaying: true,
  },
  library: { purgeMissingAfterDays: 30, hiddenSystems: [], systemOrder: [], showHiddenGames: false },
  kid: { maxAge: null, collections: [] },
  events: { timeoutS: 10 },
  updates: { enabled: false, endpoint: "" },
  display: { theme: "salon", density: "auto", textScale: 100, overscan: 0 },
  quality: { forcedTier: null, widescreen: true },
  cheevos: { hardcore: false },
  scraper: {
    sources: [],
    regions: [],
    languages: [],
    media: [],
    fields: [],
    overwrite: false,
    auto: true,
    duringGame: false,
    retryDays: 30,
  },
  remote: { prefer: "local", passResolution: true, hostEnabled: true, hostName: null, sharedSystems: [], port: 47990 },
} as unknown as Settings;
const everyCtx: SectionCtx = {
  ...emptyContext(),
  about: { version: "0.1.0", configDir: "C:\\cfg", logDir: "C:\\logs", portable: false, updatesReady: false },
};

describe("settings sections", () => {
  beforeEach(() => setLanguage("fr"));

  it("languages not yet read by a native speaker say beta", () => {
    const item = sectionItems("interface", settings as unknown as Settings, emptyContext(), noActions).find(
      (i) => i.id === "language",
    );
    const labels = item && "options" in item ? item.options.map((o) => o.label) : [];
    expect(labels).toContain("English");
    expect(labels).toContain("Français");
    expect(labels).toContain("Deutsch (bêta)");
    expect(labels).toContain("日本語 (bêta)");
    expect(labels.filter((l) => l.endsWith("(bêta)"))).toHaveLength(12);
  });

  it("four groups, games first, every section listed once", () => {
    expect(SECTION_GROUPS.map((g) => g.id)).toEqual(["games", "library", "interface", "system"]);
    expect(SECTIONS).toEqual([
      "emulators",
      "quality",
      "gamepads",
      "launch",
      "cheevos",
      "library",
      "stores",
      "scraper",
      "interface",
      "theme",
      "controls",
      "saver",
      "parental",
      "startup",
      "remote",
      "host",
      "advanced",
      "about",
    ]);
    expect(new Set(SECTIONS).size).toBe(SECTIONS.length);
  });

  it("a phone's list says what a section is set to, by a line this section really has", () => {
    for (const [id, line] of Object.entries(SUMMARY) as [SectionId, string][]) {
      const items = sectionItems(id, every, everyCtx, noActions);
      expect(
        items.map((i) => i.id),
        id,
      ).toContain(line);
    }
    const items = sectionItems("interface", { ...every, language: "fr" }, everyCtx, noActions);
    expect(sectionSummary("interface", items, { ...every, language: "fr" })).toBe("Français");
    expect(sectionSummary("remote", [], every)).toBe("");
  });

  it("Interface: language, previews, sounds", () => {
    const items = sectionItems("interface", settings, emptyContext(), noActions);
    expect(items.map((i) => i.id)).toEqual([
      "language",
      "sep2",
      "previews",
      "previewDelay",
      "previewSound",
      "sep3",
      "uiSounds",
      "uiSoundVolume",
    ]);
    const lang = items[0];
    if (lang.kind !== "choice") throw new Error();
    expect(lang.path).toBe("language");
    expect(lang.options.map((o) => o.value)).toEqual([null, ...LANGUAGES.map((l) => l.id)]);
    expect(lang.options.find((o) => o.value === "ja")?.label).toBe("日本語 (bêta)");
  });

  it("Screensaver: the collections are sources", () => {
    const ctx = {
      ...emptyContext(),
      collections: [{ id: 1, name: "Canapé", kind: "custom", hidden: false }],
    } as ReturnType<typeof emptyContext>;
    const src = sectionItems("saver", settings, ctx, noActions).find((i) => i.id === "source");
    if (src?.kind !== "choice") throw new Error();
    expect(src.options.map((o) => o.value)).toEqual(["all", "favorites", "collection:Canapé"]);
  });

  it("Launching, Library, Advanced and About have their lines", () => {
    const full = {
      ...settings,
      launch: {
        emulatorWindow: "fullscreen",
        exitCombo: true,
        killAfterS: 6,
        pcKillAfterS: 12,
        selfExitEmulators: ["retroarch"],
        pauseInterface: true,
        minimizeOnLaunch: false,
        returnToFront: true,
        trackPlaytime: true,
        emulatorLogs: {},
      },
      esde: { writeBack: true },
      esdeDataDir: null,
      esdeInstallDir: null,
      romDir: null,
      pcGames: { steam: true, epic: true, ubisoft: true, exclude: [], hideEsdeDuplicates: true },
      library: { purgeMissingAfterDays: 30, hiddenSystems: ["nes"], systemOrder: [] },
      kid: { maxAge: null, collections: [] },
      events: { timeoutS: 10 },
      updates: { enabled: false, endpoint: "" },
    } as unknown as Settings;
    const ctx: SectionCtx = {
      ...emptyContext(),
      systems: [
        {
          id: "snes",
          fullName: "Super Nintendo",
          manufacturer: "Nintendo",
          gameCount: 3,
          hidden: false,
          source: "builtIn",
        },
        { id: "nes", fullName: "NES", manufacturer: "Nintendo", gameCount: 1, hidden: true, source: "override" },
      ],
      scripts: [{ event: "game-start", scripts: ["game-mode.bat"] }],
      about: { version: "0.1.0", configDir: "C:\\cfg", logDir: "C:\\logs", portable: false, updatesReady: false },
    };
    const ids = (id: Parameters<typeof sectionItems>[0]) => sectionItems(id, full, ctx, noActions).map((i) => i.id);
    expect(ids("launch")).toEqual([
      "emulatorWindow",
      "sep1",
      "pauseInterface",
      "minimizeOnLaunch",
      "returnToFront",
      "trackPlaytime",
    ]);
    expect(ids("launch")).not.toContain("writeBack");
    expect(ids("launch")).not.toContain("exitCombo");
    expect(ids("launch")).not.toContain("emulators");
    // No ES-DE in this library: its lines stay hidden.
    expect(ids("library")).not.toContain("writeBack");
    expect(ids("library")).not.toContain("romDir");
    const lib = sectionItems("library", full, ctx, noActions);
    expect(lib.find((i) => i.id === "systems")).toMatchObject({ value: "1 / 2" });
    expect(ids("advanced")).toEqual([
      "killAfterS",
      "pcKillAfterS",
      "selfExit",
      "sepEsde",
      "romDir",
      "esdeDataDir",
      "esdeInstallDir",
      "sepEvents",
      "ev:game-start",
      "timeout",
      "folder",
      "sepFiles",
      "endpoint",
      "config",
      "logs",
    ]);
    expect(ids("about")).toEqual([
      "version",
      "updates",
      "check",
      "licenses",
      "sep1",
      "run",
      "skipped",
      "sep2",
      "reset",
    ]);
    expect(ids("parental")).toEqual(["mode", "code", "maxAge", "kidCollections", "kidRows"]);
  });

  it("Startup on Android: the home app only; on a Mac the label names macOS", () => {
    const s = { ...settings } as unknown as Settings;
    const android = { platform: "android", canAutostart: false } as unknown as NonNullable<
      Parameters<typeof sectionItems>[4]
    >;
    const mac = { platform: "macos", canAutostart: true } as unknown as NonNullable<Parameters<typeof sectionItems>[4]>;
    try {
      ui.capabilities = android;
      expect(sectionItems("startup", s, emptyContext(), noActions, android).map((i) => i.id)).toEqual(["homeApp"]);
      ui.capabilities = mac;
      const items = sectionItems("startup", s, emptyContext(), noActions, mac);
      expect(items.find((i) => i.id === "startWithWindows")).toMatchObject({ label: t("setup.startup.withMacos") });
    } finally {
      ui.capabilities = null;
    }
  });

  it("Library: Android apps toggles only on Android", () => {
    const s = { ...every, androidApps: { games: true, allApps: false, exclude: [] } } as unknown as Settings;
    const ids = (caps: Parameters<typeof sectionItems>[4]) =>
      sectionItems("library", s, everyCtx, noActions, caps).map((i) => i.id);
    const android = { platform: "android" } as unknown as NonNullable<Parameters<typeof sectionItems>[4]>;
    expect(ui.capabilities).toBeNull();
    ui.capabilities = android;
    try {
      expect(ids(android)).toEqual(expect.arrayContaining(["androidGames", "androidAllApps"]));
    } finally {
      ui.capabilities = null;
    }
    expect(ids(null)).not.toContain("androidGames");
    expect(ids(null)).not.toContain("androidAllApps");
  });

  it("Controls: glyphs, pads, keyboard, exit combo; a pad lists its 10 actions", () => {
    const s = {
      ...settings,
      input: {
        nintendoConfirmEast: true,
        glyphs: "auto",
        profiles: {},
        keyboard: {},
        exitButtons: ["select", "start"],
      },
      launch: { exitCombo: true },
    } as unknown as Settings;
    const map = { profiles: { xbox: { accept: "south", favorite: "north" } }, customized: [] };
    const ids = sectionItems("controls", s, { ...emptyContext(), inputMap: map }, noActions).map((i) => i.id);
    expect(ids).toEqual([
      "glyphs",
      "confirmEast",
      "sep1",
      "pad:xbox",
      "pad:playstation",
      "pad:nintendo",
      "pad:generic",
      "keyboard",
    ]);
    const pad = subItems("pad:xbox", s, map, noActions);
    expect(pad.filter((i) => i.kind === "action" && i.id.startsWith("act:")).length).toBe(10);
    expect(pad.find((i) => i.id === "act:accept")).toMatchObject({ value: "A" });
    expect(subItems("keyboard", s, map, noActions).find((i) => i.id === "key:favorite")).toMatchObject({ value: "F" });
  });

  it("Startup, In-game controllers and Emulators hold what moved there", () => {
    const s = {
      ...settings,
      input: { glyphs: "auto", exitButtons: ["select", "start"] },
      launch: { exitCombo: true },
    } as unknown as Settings;
    expect(sectionItems("startup", s, emptyContext(), noActions).map((i) => i.id)).toEqual([
      "startFullscreen",
      "startWithWindows",
      "addToSteam",
    ]);
    expect(sectionItems("gamepads", s, emptyContext(), noActions).map((i) => i.id)).toEqual([
      "players",
      "sep1",
      "exitCombo",
      "exitButtons",
    ]);
    expect(sectionItems("emulators", s, emptyContext(), noActions).map((i) => i.id)).toEqual([
      "list",
      "perSystem",
      "bios",
    ]);
  });

  it("no setting and no action has two homes", () => {
    const seen = new Map<string, string>();
    for (const sec of SECTIONS) {
      for (const it of sectionItems(sec, every, everyCtx, noActions)) {
        if (it.kind === "sep" || it.kind === "info") continue;
        const key = it.kind === "action" ? `action:${it.label}` : `path:${it.path}`;
        const other = seen.get(key);
        if (other && other !== sec) throw new Error(`${key} is in ${other} and ${sec}`);
        seen.set(key, sec);
      }
    }
  });

  it("Theme: Salon can only be duplicated; a user theme has its own lines", () => {
    const s = {
      ...settings,
      display: { theme: "salon", density: "auto", textScale: 100, overscan: 0 },
    } as unknown as Settings;
    const salon = { id: "salon", name: "Salon", builtin: true, theme: {} } as never;
    const ids = (theme: unknown) =>
      sectionItems("theme", s, { ...emptyContext(), theme: theme as never }, noActions).map((i) => i.id);
    expect(ids(salon)).toEqual([
      "theme",
      "duplicate",
      "sep2",
      "rows",
      "reset",
      "sep3",
      "density",
      "textScale",
      "overscan",
    ]);
    const mine = {
      id: "bleu",
      name: "Bleu",
      builtin: false,
      theme: {
        colors: { accent: "#4da3ff", background: "#0b0c10", favorite: "#ff5a6e" },
        sizes: { tile: 100 },
        radius: 100,
        backdrop: { blur: 18, dim: 0.75 },
        anchor: 55,
        videos: true,
        animations: "normal",
      },
    };
    expect(ids(mine)).toEqual([
      "theme",
      "duplicate",
      "sep1",
      "accent",
      "background",
      "favorite",
      "sizes",
      "radius",
      "blur",
      "dim",
      "anchor",
      "videos",
      "animations",
      "delete",
      "sep2",
      "rows",
      "reset",
      "sep3",
      "density",
      "textScale",
      "overscan",
    ]);
    const accent = sectionItems("theme", s, { ...emptyContext(), theme: mine as never }, noActions).find(
      (i) => i.id === "accent",
    );
    expect(accent).toMatchObject({ value: "Bleu" });
  });

  it("theme choice: a theme with a preview shows its image", () => {
    const s = {
      ...settings,
      display: { theme: "salon", density: "auto", textScale: 100, overscan: 0 },
    } as unknown as Settings;
    const c = {
      ...emptyContext(),
      themes: [
        { id: "salon", name: "Salon", builtin: true, preview: false },
        { id: "neon", name: "Néon", builtin: false, preview: true },
      ],
    } as never;
    const item = sectionItems("theme", s, c, noActions).find((i) => i.id === "theme");
    const opts = item?.kind === "choice" ? item.options : [];
    expect(opts.find((o) => o.value === "neon")?.image).toMatch(/theme-preview\/neon$/);
    expect(opts.find((o) => o.value === "salon")?.image).toBeUndefined();
  });

  it("Library and PC games: the ES-DE lines only when ES-DE is used", () => {
    const esde = {
      ...emptyContext(),
      systems: [
        {
          id: "snes",
          fullName: "Super Nintendo",
          manufacturer: "Nintendo",
          gameCount: 3,
          hidden: false,
          source: "esde",
        },
      ],
    } as SectionCtx;
    const ids = (sec: "library" | "stores", s: Settings, c: SectionCtx) =>
      sectionItems(sec, s, c, noActions).map((i) => i.id);
    expect(ids("library", every, esde)).toContain("writeBack");
    expect(ids("stores", every, esde)).toContain("dupes");
    expect(ids("library", every, emptyContext())).not.toContain("writeBack");
    expect(ids("stores", every, emptyContext())).not.toContain("dupes");
    const path = { ...every, esdeDataDir: "D:\\ES-DE" } as Settings;
    expect(ids("library", path, emptyContext())).toContain("writeBack");
  });

  it("Scraper: the screen first, then what to fill", () => {
    const s = {
      ...settings,
      scraper: {
        sources: ["screenscraper", "launchbox", "libretro"],
        regions: ["fr"],
        languages: ["fr"],
        media: ["cover"],
        fields: [],
        overwrite: false,
        auto: true,
        duringGame: false,
        retryDays: 30,
      },
    } as unknown as Settings;
    expect(sectionItems("scraper", s, emptyContext(), noActions).map((i) => i.id)).toEqual([
      "screen",
      "overwrite",
      "auto",
      "duringGame",
      "retryDays",
      "sep1",
      "sources",
      "regions",
      "languages",
      "media",
    ]);
  });

  it("PC games: each store with its account, then tools, display, downloads", () => {
    expect(sectionItems("stores", every, emptyContext(), noActions).map((i) => i.id)).toEqual([
      "steam",
      "steamAccount",
      "epic",
      "epicAccount",
      "epicPhone",
      "gog",
      "gogAccount",
      "gogPhone",
      "toolsNote",
      "ubisoft",
      "ea",
      "battlenet",
      "xbox",
      "riot",
      "ankama",
      "minecraft",
      "amazon",
      "itch",
      "rockstar",
      "hoyoverse",
      "wargaming",
      "roblox",
      "lutris",
      "launchers",
      "local",
      "sepCustom",
      "addGame",
      "sep1",
      "gogLocal",
      "legendaryLocal",
      "sep2",
      "showOwned",
      "exclude",
      "sep3",
      "pauseDownloads",
    ]);
  });

  it("remote play: client and host are two sections; removing lines say so", () => {
    const ctx: SectionCtx = {
      ...emptyContext(),
      remoteClientHosts: [{ id: "h1", name: "Salon", addr: "192.168.1.5", state: "online", macs: [] }],
      remoteDevices: [{ id: "d1", name: "iPhone", pairedAt: 0, lastSeen: null }],
    };
    const client = sectionItems("remote", every, ctx, noActions);
    expect(client.map((i) => i.id)).toEqual([
      "remoteFoundNone",
      "remoteAddress",
      "remoteHost:h1",
      "remotePrefer",
      "remotePassResolution",
    ]);
    expect(client.find((i) => i.id === "remoteHost:h1")).toMatchObject({ value: expect.stringMatching(/· Oublier$/) });
    const host = sectionItems("host", every, ctx, noActions);
    expect(host.map((i) => i.id)).toEqual([
      "remoteHost",
      "remoteName",
      "remoteSystems",
      "remotePort",
      "remoteFingerprint",
      "remoteApollo",
      "remoteApolloAdd",
      "remoteWol",
      "remoteSep",
      "remoteDev:d1",
    ]);
    expect(host.find((i) => i.id === "remoteDev:d1")).toMatchObject({ value: expect.stringMatching(/· Retirer$/) });
  });

  it("the PC games are offered once among the shared consoles", async () => {
    let offered: { value: string }[] = [];
    const actions = new Proxy(
      {},
      {
        get: (_, k) =>
          k === "toggleList" ? (_p: string, _t: string, o: { value: string }[]) => (offered = o) : () => undefined,
      },
    ) as Actions;
    const system = (id: string) => ({ id, fullName: id, manufacturer: null, gameCount: 1, hidden: false });
    const ctx = { ...emptyContext(), systems: ["pcgames", "snes"].map(system) as SectionCtx["systems"] };
    const item = sectionItems("host", every, ctx, actions).find((i) => i.id === "remoteSystems");
    if (item?.kind === "action") await item.run();
    expect(offered.map((o) => o.value)).toEqual(["pcgames", "snes"]);
  });

  it("offers to prepare the streamer only where GameUnite can", () => {
    const ids = (platform: string) => {
      ui.capabilities = { platform } as unknown as NonNullable<typeof ui.capabilities>;
      try {
        return sectionItems("host", every, emptyContext(), noActions).map((i) => i.id);
      } finally {
        ui.capabilities = null;
      }
    };
    expect(ids("windows")).toEqual(expect.arrayContaining(["remoteApolloAdd", "remoteWol"]));
    expect(ids("linux")).toContain("remoteApolloAdd");
    expect(ids("linux")).not.toContain("remoteWol");
    expect(ids("macos").filter((i) => /Apollo|Wol/.test(i))).toEqual([]);
  });

  it("a value not read yet shows as pending, never as zero", () => {
    const items = sectionItems("library", every, emptyContext(), noActions);
    const before = pendingItems("library", items, new Set(["roots"]));
    expect(before.find((i) => i.id === "systems")).toMatchObject({ value: "…", busy: false });
    expect(before.find((i) => i.id === "warnings")).toMatchObject({ value: "…", busy: true });
    expect(before.find((i) => i.id === "roots")).not.toHaveProperty("busy");
    const after = pendingItems("library", items, new Set(["roots", "systems", "unrecognised", "warnings"]));
    expect(after).toEqual(items);
  });
});
