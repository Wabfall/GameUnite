// What the core would answer on a player's device, for everything that depends on the machine
// (emulators installed, stores, PCs around, downloads…): the gallery must look the same on a Mac,
// on CI and next month. Typed with the core's own bindings, so a changed type fails the check
// (`npm run gallery:types`). Names and paths are made up, like the games.
import type { About } from "../../ui/src/lib/bindings/About";
import type { ApolloStatus } from "../../ui/src/lib/bindings/ApolloStatus";
import type { BiosInfo } from "../../ui/src/lib/bindings/BiosInfo";
import type { BiosLine } from "../../ui/src/lib/bindings/BiosLine";
import type { ClientHostView } from "../../ui/src/lib/bindings/ClientHostView";
import type { DeviceView } from "../../ui/src/lib/bindings/DeviceView";
import type { DirRow } from "../../ui/src/lib/bindings/DirRow";
import type { Download } from "../../ui/src/lib/bindings/Download";
import type { EmulatorRow } from "../../ui/src/lib/bindings/EmulatorRow";
import type { EmulatorsInfo } from "../../ui/src/lib/bindings/EmulatorsInfo";
import type { Ended } from "../../ui/src/lib/bindings/Ended";
import type { ExistingInfo } from "../../ui/src/lib/bindings/ExistingInfo";
import type { FoundHostView } from "../../ui/src/lib/bindings/FoundHostView";
import type { FrontendReport } from "../../ui/src/lib/bindings/FrontendReport";
import type { FrontendRow } from "../../ui/src/lib/bindings/FrontendRow";
import type { GameProgress } from "../../ui/src/lib/bindings/GameProgress";
import type { HostDownloadsView } from "../../ui/src/lib/bindings/HostDownloadsView";
import type { HostInfo } from "../../ui/src/lib/bindings/HostInfo";
import type { InstallTarget } from "../../ui/src/lib/bindings/InstallTarget";
import type { LaunchFailure } from "../../ui/src/lib/bindings/LaunchFailure";
import type { OrganisePlanView } from "../../ui/src/lib/bindings/OrganisePlanView";
import type { PhoneFormInfo } from "../../ui/src/lib/bindings/PhoneFormInfo";
import type { Player } from "../../ui/src/lib/bindings/Player";
import type { QualityInfo } from "../../ui/src/lib/bindings/QualityInfo";
import type { Queue } from "../../ui/src/lib/bindings/Queue";
import type { RemoteStatus } from "../../ui/src/lib/bindings/RemoteStatus";
import type { RomsInfo } from "../../ui/src/lib/bindings/RomsInfo";
import type { RootRow } from "../../ui/src/lib/bindings/RootRow";
import type { ScrapeStatus } from "../../ui/src/lib/bindings/ScrapeStatus";
import type { StoresInfo } from "../../ui/src/lib/bindings/StoresInfo";
import type { StoresStatus } from "../../ui/src/lib/bindings/StoresStatus";
import type { SummaryInfo } from "../../ui/src/lib/bindings/SummaryInfo";
import type { UnrecognisedRow } from "../../ui/src/lib/bindings/UnrecognisedRow";

/** The gallery's "now": the clock of every screen, the library's dates and the ones below. */
export const NOW = Date.UTC(2026, 5, 13, 18, 42);
const at = (daysAgo: number) => Math.floor(NOW / 1000) - daysAgo * 86_400;
const GB = 1024 ** 3;

type Row = Partial<EmulatorRow> & Pick<EmulatorRow, "id" | "name" | "systems">;
const emulator = (r: Row): EmulatorRow => ({
  policy: "direct",
  policyNote: "",
  license: "GPL-3.0-or-later",
  licenseUrl: "https://example.org/licence",
  homepage: "https://example.org",
  donateUrl: null,
  installed: null,
  update: null,
  found: null,
  translated: null,
  broken: false,
  candidates: [],
  userChoice: null,
  android: null,
  androidConfig: null,
  pads: true,
  quality: true,
  cheevos: true,
  ...r,
});

const ONE_FOUND = "D:\\Emulation\\DuckStation\\duckstation-qt.exe";
const TWO = ["C:\\Program Files\\PCSX2\\pcsx2-qt.exe", "D:\\Emulation\\pcsx2\\pcsx2-qt.exe"];

/** One emulator per state: installed, to update, found, two of them, broken, missing. */
export const emulatorsPc: EmulatorRow[] = [
  emulator({
    id: "retroarch",
    name: "RetroArch",
    systems: ["snes", "megadrive", "gba", "n64"],
    installed: "1.22.2",
  }),
  emulator({ id: "dolphin", name: "Dolphin", systems: ["gc", "wii"], installed: "2606", update: "2609b" }),
  emulator({
    id: "duckstation",
    name: "DuckStation",
    systems: ["psx"],
    policy: "guided",
    license: "CC-BY-NC-ND-4.0",
    found: ONE_FOUND,
    candidates: [
      { exe: ONE_FOUND, version: "0.1.9", source: "folder", portable: true, chosen: true, recommended: true },
    ],
  }),
  emulator({
    id: "pcsx2",
    name: "PCSX2",
    systems: ["ps2"],
    found: TWO[0],
    candidates: TWO.map((exe, i) => ({
      exe,
      version: i ? "2.2.0" : "2.8.2",
      source: i ? "folder" : "uninstall",
      portable: i === 1,
      chosen: false,
      recommended: i === 0,
    })),
  }),
  emulator({ id: "cemu", name: "Cemu", systems: ["wiiu"], license: "MPL-2.0", installed: null, broken: true }),
  emulator({ id: "ppsspp", name: "PPSSPP", systems: ["psp"], license: "GPL-2.0-or-later" }),
];

export const emulatorsAndroid: EmulatorRow[] = [
  emulator({
    id: "retroarch",
    name: "RetroArch",
    systems: ["snes", "megadrive", "gba", "n64"],
    installed: "1.22.2",
    android: { package: "com.retroarch", playStore: false, fdroid: "com.retroarch", apk: "1.22.2" },
    androidConfig: { status: "automatic", path: "/storage/emulated/0/GameUnite/retroarch.cfg" },
  }),
  emulator({
    id: "dolphin",
    name: "Dolphin",
    systems: ["gc", "wii"],
    android: { package: "org.dolphinemu.dolphinemu", playStore: true, fdroid: null, apk: null },
    androidConfig: { status: "manual", path: null },
  }),
  emulator({
    id: "azahar",
    name: "Azahar",
    systems: ["n3ds"],
    installed: "2126.2",
    android: { package: "org.azahar_emu.azahar", playStore: false, fdroid: null, apk: "2126.2" },
    androidConfig: { status: "manual", path: null },
  }),
  emulator({
    id: "ppsspp",
    name: "PPSSPP",
    systems: ["psp"],
    android: { package: "org.ppsspp.ppsspp", playStore: true, fdroid: null, apk: null },
    androidConfig: { status: "manual", path: null },
  }),
];

const BIOS = "D:\\Emulation\\RetroArch\\system";
const bios = (l: Partial<BiosLine> & Pick<BiosLine, "system" | "systemName" | "name" | "state">): BiosLine => ({
  folder: BIOS,
  purposeFr: "Démarrage de la console",
  purposeEn: "Console start-up",
  required: true,
  ...l,
});
export const systemFiles: BiosLine[] = [
  bios({ system: "psx", systemName: "PlayStation", name: "scph5502.bin", state: "ok" }),
  bios({ system: "psx", systemName: "PlayStation", name: "scph5501.bin", state: "missing", required: false }),
  bios({ system: "segacd", systemName: "Mega-CD", name: "bios_CD_E.bin", state: "missing" }),
  bios({ system: "saturn", systemName: "Saturn", name: "sega_101.bin", state: "unknown" }),
  bios({
    system: "gba",
    systemName: "Game Boy Advance",
    name: "gba_bios.bin",
    state: "missing",
    required: false,
    purposeFr: "Logo de démarrage",
    purposeEn: "Start-up logo",
  }),
];

const pad = (n: number, name: string, kind: Player["pad"]["kind"]): Player => ({
  n,
  pad: {
    name,
    guidRaw: `0300000000000000000000000000000${n}`,
    guidXinput: "",
    vendor: 0,
    product: 0,
    kind,
    sensors: kind !== "xbox",
    index: n - 1,
    xinputSlot: kind === "xbox" ? n - 1 : null,
  },
});
export const players: Player[] = [
  pad(1, "Xbox Wireless Controller", "xbox"),
  pad(2, "DualSense Wireless Controller", "ps5"),
  pad(3, "Pro Controller", "switch_pro"),
];

const download = (d: Partial<Download> & Pick<Download, "key" | "name" | "state">): Download => ({
  backend: "steam",
  progress: { done: 0, total: null, speedBps: null, etaS: null },
  addedAt: at(0),
  finishedAt: null,
  update: false,
  ...d,
});
export const downloads: Queue = {
  items: [
    download({
      key: "epic:lantern",
      name: "Lantern Valley",
      backend: "legendary",
      state: { kind: "running" },
      progress: { done: 11.4 * GB, total: 18.2 * GB, speedBps: 42 * 1024 ** 2, etaS: 166 },
    }),
    download({
      key: "gog:ironwood",
      name: "Ironwood Keep",
      backend: "gogdl",
      state: { kind: "paused" },
      progress: { done: 2.1 * GB, total: 9.6 * GB, speedBps: null, etaS: null },
      update: true,
    }),
    download({ key: "steam:1001", name: "Sky Orchard", state: { kind: "waitingForClient" } }),
    download({
      key: "epic:tidebreaker",
      name: "Tidebreaker",
      backend: "legendary",
      state: { kind: "failed", reason: "No space left on the drive" },
      progress: { done: 1.2 * GB, total: 30 * GB, speedBps: null, etaS: null },
    }),
  ],
  completed: [
    download({
      key: "steam:1002",
      name: "Clockwork Garden",
      state: { kind: "done" },
      progress: { done: 4.4 * GB, total: 4.4 * GB, speedBps: null, etaS: null },
      finishedAt: at(1),
    }),
  ],
};
export const noDownloads: Queue = { items: [], completed: [] };

const HOST: ClientHostView = {
  id: "pc-salon",
  name: "PC-Salon",
  addr: "192.168.1.20:47800",
  state: "online",
  macs: ["02:00:00:00:00:01"],
};
export const pairedHosts: ClientHostView[] = [
  HOST,
  { id: "pc-bureau", name: "PC-Bureau", addr: "192.168.1.21:47800", state: "no_answer", macs: [] },
];
export const foundHosts: FoundHostView[] = [
  { id: "pc-chambre", name: "PC-Chambre", addr: "192.168.1.22:47800", fingerprint: "A1:B2:C3:D4" },
];
export const hostDownloads: HostDownloadsView[] = [
  {
    host: HOST.id,
    name: HOST.name,
    online: true,
    downloads: {
      items: [
        {
          key: "steam:1003",
          name: "Granite Cup",
          backend: "steam",
          state: { kind: "running" },
          progress: { done: 3 * GB, total: 12 * GB, speedBps: 20 * 1024 ** 2, etaS: 460 },
          addedAt: at(0),
          finishedAt: null,
          update: false,
          game: "steam:1003",
        },
      ],
      completed: [],
    },
  },
];
export const remoteDevices: DeviceView[] = [
  { id: "phone", name: "Téléphone", pairedAt: at(12), lastSeen: at(1) },
  { id: "laptop", name: "Portable", pairedAt: at(40), lastSeen: at(3) },
];
export const remoteStatus: RemoteStatus = { running: true, fingerprint: "A1:B2:C3:D4:E5:F6:07:18" };
export const apolloReady: ApolloStatus = {
  installed: true,
  name: "Apollo",
  service: "ApolloService",
  serviceRunning: true,
  appsPath: "C:\\Program Files\\Apollo\\config\\apps.json",
  appPresent: true,
  firewallOpen: true,
  ready: true,
  canInstall: true,
};
export const apolloMissing: ApolloStatus = {
  installed: false,
  name: null,
  service: null,
  serviceRunning: false,
  appsPath: null,
  appPresent: false,
  firewallOpen: false,
  ready: false,
  canInstall: true,
};

export const stores: StoresStatus = {
  steamConnected: true,
  steamId: "Lumi",
  steamRefreshedAt: at(1),
  steamOwned: 128,
  gogGalaxy: true,
  legendary: true,
  epicConnected: true,
  gogConnected: false,
};

export const quality: QualityInfo = {
  gpu: { name: "NVIDIA GeForce RTX 4070", vendor: "nvidia", vramMb: 12_282, integrated: false },
  display: { width: 3840, height: 2160, hz: 120 },
  override: null,
  tier: "very_high",
  autoTier: "very_high",
};

export const about: About = {
  version: "0.5.0",
  configDir: "C:\\Users\\Lumi\\AppData\\Roaming\\GameUnite",
  logDir: "C:\\Users\\Lumi\\AppData\\Roaming\\GameUnite\\logs",
  portable: false,
  updatesReady: true,
};

const scrape: ScrapeStatus = {
  running: false,
  paused: false,
  queued: 0,
  done: 0,
  current: null,
  waitingUntil: null,
  quota: null,
  recent: [],
  warnings: [],
  account: null,
  hasDev: true,
  overwrite: false,
  sources: ["screenscraper", "launchbox", "libretro"],
};
export const scraperIdle = scrape;
export const scraperRunning: ScrapeStatus = {
  ...scrape,
  running: true,
  queued: 34,
  done: 14,
  current: "Echo Forge",
  quota: { used: 8_200, max: 20_000 },
  account: "lumi",
  recent: [
    {
      id: 1,
      name: "Copper Comet",
      status: "found",
      fields: ["description", "genre"],
      media: ["cover", "screenshot"],
      matchedBy: "crc",
      errors: [],
    },
    { id: 2, name: "Hollow Bell", status: "not_found", fields: [], media: [], matchedBy: null, errors: [] },
    { id: 3, name: "Rune Sprint", status: "complete", fields: [], media: [], matchedBy: null, errors: [] },
  ],
};

export const roots: RootRow[] = [
  {
    id: "r1",
    path: "D:\\Emulation\\roms",
    system: null,
    watch: true,
    network: false,
    rescanMinutes: 0,
    counts: { snes: 8, megadrive: 8, psx: 8, gba: 8, n64: 8, arcade: 8 },
  },
  {
    id: "r2",
    path: "\\\\NAS\\jeux\\psx",
    system: "psx",
    watch: false,
    network: true,
    rescanMinutes: 60,
    counts: { psx: 42 },
  },
];
export const unrecognised: UnrecognisedRow[] = [
  { rootId: "r1", path: "D:\\Emulation\\roms\\Vieux jeux", isDir: true, guess: null },
  { rootId: "r1", path: "D:\\Emulation\\roms\\Mega Drive (USA)", isDir: true, guess: "megadrive" },
  { rootId: "r1", path: "D:\\Emulation\\roms\\Violet Peak.bin", isDir: false, guess: "n64" },
];
export const organise: OrganisePlanView = {
  moves: [
    ["Copper Comet.sfc", "snes"],
    ["Rune Sprint.sfc", "snes"],
    ["Neon Harbor.md", "megadrive"],
    ["Pixel Pilgrims.gba", "gba"],
  ].map(([file, system]) => ({
    from: `D:\\Emulation\\roms\\${file}`,
    to: `D:\\Emulation\\roms\\${system}\\${file}`,
  })),
  conflicts: ["D:\\Emulation\\roms\\Hollow Bell.sfc"],
  unknown: ["D:\\Emulation\\roms\\notes.bin"],
};
export const frontends: FrontendRow[] = [
  { kind: "launchBox", dir: "D:\\LaunchBox", games: 312, modified: at(4) },
  { kind: "playnite", dir: "C:\\Users\\Lumi\\AppData\\Roaming\\Playnite", games: 128, modified: at(60) },
];
export const frontendReport: FrontendReport = {
  matched: 287,
  updatedFields: 640,
  descriptions: 201,
  covers: 254,
  favorites: 12,
  mediaCopied: 254,
  collections: 5,
  notFound: 25,
  suggestedRoots: ["D:\\LaunchBox\\Games"],
  warnings: [],
};
export const folders: DirRow[] = ["Emulation", "Jeux", "Musique", "Vidéos"].map((name) => ({
  name,
  path: `D:\\${name}`,
}));

export const installTarget: InstallTarget = { size: 18.2 * GB, folder: "D:\\Jeux\\Epic", free: 412 * GB };

export const achievements: GameProgress = {
  raId: 1,
  title: "Lantern Valley",
  earned: 5,
  total: 12,
  pointsEarned: 60,
  pointsTotal: 180,
  achievements: Array.from({ length: 12 }, (_, i) => ({
    id: i + 1,
    title: ["First light", "Night walker", "Nine lanterns", "Quiet river"][i % 4],
    description: "Light every lantern of the valley before dawn.",
    points: 5 * ((i % 4) + 1),
    badgeUrl: "",
    earned: i < 5 ? "2026-06-10T20:00:00Z" : null,
    order: i,
  })),
};

/** A drawn square in the place of the QR code: a real one would change with the address. */
export const phoneForm: PhoneFormInfo = {
  url: "http://192.168.1.20:47811/s/7KQ2",
  qrSvg:
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 21" shape-rendering="crispEdges"><path fill="#fff" d="M0 0h21v21H0z"/><path d="M1 1h7v7H1zM13 1h7v7h-7zM1 13h7v7H1zM10 2h1v4h-1zM10 9h3v2h-3zM15 10h4v2h-4zM11 14h2v5h-2zM15 15h2v2h-2zM18 18h2v2h-2z"/><path fill="#fff" d="M2 2h5v5H2zM14 2h5v5h-5zM2 14h5v5H2z"/><path d="M3 3h3v3H3zM15 3h3v3h-3zM3 15h3v3H3z"/></svg>',
};

export const failureNotFound: LaunchFailure = {
  id: 0,
  name: "Echo Forge",
  kind: "emulator_not_found",
  message: "",
  tried: ["D:\\Emulation\\DuckStation\\duckstation-qt.exe", "C:\\Program Files\\DuckStation\\duckstation-qt.exe"],
  alternatives: ["RetroArch (SwanStation)"],
  install: { id: "duckstation", name: "DuckStation", guided: true, core: null },
  arch: null,
  remote: null,
};
export const failureCore: LaunchFailure = {
  id: 0,
  name: "Lantern Valley",
  kind: "core_missing",
  message: "Snes9x",
  tried: ["snes9x_libretro"],
  alternatives: [],
  install: null,
  arch: null,
  remote: null,
};
export const failureRemote: LaunchFailure = {
  id: 0,
  name: "Frost Line",
  kind: "failed",
  message: "",
  tried: [],
  alternatives: [],
  install: null,
  arch: null,
  remote: { trouble: "asleep", host: "PC-SALON", client: "Moonlight", next: null },
};
export const failureAway: LaunchFailure = {
  ...failureRemote,
  remote: { trouble: "away", host: "PC-Salon", client: "Moonlight", next: null },
};
export const endedCrash: Ended = {
  id: 0,
  name: "Cloud Courier",
  emulator: "Mupen64Plus",
  durationS: 2,
  playtimeS: 0,
  exitCode: -1073741819,
  quickExit: true,
  logTail: ["[INFO] Loading Cloud Courier (Europe).zip", "[ERROR] Video driver: no suitable device found"],
  logPath: "D:\\Emulation\\RetroArch\\logs\\retroarch.log",
  messages: [],
  alternatives: ["ParaLLEl N64"],
};
export const endedWell: Ended = {
  id: 0,
  name: "Lantern Valley",
  emulator: "Snes9x",
  durationS: 4_320,
  playtimeS: 45_000,
  exitCode: 0,
  quickExit: false,
  logTail: [],
  logPath: null,
  messages: [],
  alternatives: [],
};

const SYSTEMS = ["snes", "megadrive", "psx", "gba", "n64", "arcade"];
export const setupStores: StoresInfo = {
  steamInstalled: true,
  gogGalaxy: true,
  heroic: false,
  steamConnected: false,
  steamId: "Lumi",
  steamOwned: 0,
  detected: { steam: true, epic: true, gog: true, ubisoft: false },
};
export const setupRoms: RomsInfo = {
  candidates: [
    {
      path: "D:\\Emulation\\roms",
      multiSystem: true,
      system: null,
      counts: { snes: 8, megadrive: 8, psx: 8, gba: 8, n64: 8, arcade: 8 },
      source: "scan",
    },
    { path: "E:\\ROMs\\psx", multiSystem: false, system: "psx", counts: { psx: 42 }, source: "esde" },
  ],
  scratchSystems: SYSTEMS,
  pickSaf: false,
};
export const setupEmulators: EmulatorsInfo = {
  systems: SYSTEMS.map((system, i) => ({
    system,
    present: i < 3,
    install: i >= 3,
    guided: false,
    configureOnly: false,
    emulator: system === "psx" ? "duckstation" : "retroarch",
    emulatorName: system === "psx" ? "DuckStation" : "RetroArch",
    note: "",
    channels: i >= 3 ? [{ channel: "apk", version: "1.22.2" }] : [],
    core: null,
  })),
};
/** Android: RetroArch is there, without the cores of three consoles. */
export const setupCores: EmulatorsInfo = {
  systems: setupEmulators.systems.map((s) =>
    s.install ? { ...s, install: false, channels: [], core: "mupen64plus_next_gles3" } : s,
  ),
};
export const setupBios: BiosInfo = {
  systems: [
    { system: "psx", state: "missing", missing: ["scph5502.bin"] },
    { system: "snes", state: "none", missing: [] },
  ],
};
export const setupExisting: ExistingInfo = {
  found: true,
  location: "D:\\Emulation\\ES-DE",
  games: 48,
  import: true,
  sync: true,
  frontends: [],
};
export const setupHost: HostInfo = { enabled: true, apollo: { ...apolloMissing, firewallOpen: true } };
export const setupSummary: SummaryInfo = {
  items: [],
  facts: {
    games: 176,
    systems: 6,
    stores: ["steam", "epic", "gog"],
    installing: true,
    hosts: ["PC-Salon"],
    sharing: true,
  },
  steamInstalled: true,
};
