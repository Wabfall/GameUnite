import type { Capabilities } from "./bindings/Capabilities";
import type { SetupState } from "./bindings/SetupState";
import type { Step } from "./bindings/Step";

/** Same order as the core's `Step::ALL`. */
export const STEP_ORDER: Step[] = [
  "welcome",
  "profile",
  "existing",
  "stores",
  "roms",
  "emulators",
  "bios",
  "remote",
  "host",
  "startup",
  "summary",
];

/** The ways of playing asked first: they decide which screens follow. */
export type Way = "pc" | "emulation" | "android" | "remote" | "host";

/**
 * What the user sees: one screen answers one or more steps of the core
 * (the profile also takes the existing collections, the consoles their system files, the
 * last screen the start-up options).
 */
export type Screen = "welcome" | "profile" | "stores" | "roms" | "emulators" | "remote" | "host" | "summary";

export const SCREEN_ORDER: Screen[] = [
  "welcome",
  "profile",
  "stores",
  "roms",
  "emulators",
  "remote",
  "host",
  "summary",
];

export const SCREEN_STEPS: Record<Screen, Step[]> = {
  welcome: ["welcome"],
  profile: ["profile", "existing"],
  stores: ["stores"],
  roms: ["roms"],
  emulators: ["emulators", "bios"],
  remote: ["remote"],
  host: ["host"],
  summary: ["startup", "summary"],
};

/** The way of playing a screen belongs to; the others are always shown. */
export const SCREEN_WAY: Partial<Record<Screen, Way>> = {
  stores: "pc",
  roms: "emulation",
  emulators: "emulation",
  remote: "remote",
  host: "host",
};

/** What `setup_step_info` returned for each step (typed on the component side). */
export type StepInfos = Partial<Record<Step, unknown>>;

type AnyInfo = Record<string, unknown> | null | undefined;

/**
 * The ways this device offers, most likely first. Android has no PC store and does not share
 * its games; a Mac is first of all a remote-play client (the games run on the PC).
 */
export function availableWays(caps: Capabilities | null): Way[] {
  const platform = caps?.platform ?? "windows";
  const pc = (caps?.stores.length ?? 1) > 0;
  if (platform === "android") return ["emulation", "android", "remote"];
  if (platform === "macos") return ["remote", ...(pc ? (["pc"] as Way[]) : []), "emulation"];
  return [...(pc ? (["pc"] as Way[]) : []), "emulation", "remote", "host"];
}

/** An ES-DE library or another frontend to take over, shown under the profile cards. */
export function hasExisting(info: unknown): boolean {
  const i = (info ?? {}) as AnyInfo;
  if (!i) return false;
  return i.found === true || Number(i.games ?? 0) > 0 || (Array.isArray(i.frontends) && i.frontends.length > 0);
}

/** The ways the machine already shows signs of: "Found here" on the profile screen. */
export function foundWays(infos: StepInfos, caps: Capabilities | null): Way[] {
  const found = new Set<Way>();
  const stores = (infos.stores ?? {}) as { detected?: Record<string, boolean>; steamConnected?: boolean };
  if (Object.values(stores.detected ?? {}).some(Boolean) || stores.steamConnected) found.add("pc");
  const roms = (infos.roms ?? {}) as { candidates?: { counts?: Record<string, number> }[] };
  const romsFound = (roms.candidates ?? []).some((c) => Object.values(c.counts ?? {}).some((n) => n > 0));
  if (romsFound || hasExisting(infos.existing)) found.add("emulation");
  const remote = (infos.remote ?? {}) as { found?: unknown[]; paired?: unknown[] };
  if ((remote.found?.length ?? 0) > 0 || (remote.paired?.length ?? 0) > 0) found.add("remote");
  const host = (infos.host ?? {}) as { enabled?: boolean; apollo?: { installed?: boolean } };
  if (host.enabled || host.apollo?.installed) found.add("host");
  return availableWays(caps).filter((w) => found.has(w));
}

/** The ways ticked at first: those found, and on Android the two it is made for. */
export function detectedWays(infos: StepInfos, caps: Capabilities | null): Way[] {
  const found = foundWays(infos, caps);
  const android = caps?.platform === "android";
  return availableWays(caps).filter((w) => found.includes(w) || (android && (w === "android" || w === "emulation")));
}

/** The screens for the ways chosen, welcome and profile first and the last screen at the end. */
export function screensFor(ways: Way[], caps: Capabilities | null): Screen[] {
  const offered = new Set(availableWays(caps));
  return SCREEN_ORDER.filter((screen) => {
    const way = SCREEN_WAY[screen];
    if (!way) return true;
    if (!offered.has(way) || !ways.includes(way)) return false;
    // No PC store on this platform: nothing to turn on.
    if (screen === "stores" && caps && caps.stores.length === 0) return false;
    return true;
  });
}

/** The screen a step is answered on. */
export function screenOf(step: Step): Screen {
  return SCREEN_ORDER.find((screen) => SCREEN_STEPS[screen].includes(step)) ?? "summary";
}

/** The first screen whose main step was never answered (`welcome` for a new install). */
export function firstScreen(state: { steps: SetupState["steps"] }, screens: Screen[]): Screen {
  return screens.find((screen) => !state.steps[SCREEN_STEPS[screen][0]]) ?? screens[0] ?? "welcome";
}

export function nextScreen(screens: Screen[], current: Screen): Screen | null {
  const i = screens.indexOf(current);
  return i >= 0 && i + 1 < screens.length ? screens[i + 1] : null;
}

export function previousScreen(screens: Screen[], current: Screen): Screen | null {
  const i = screens.indexOf(current);
  return i > 0 ? screens[i - 1] : null;
}

export function progress(screens: Screen[], current: Screen): { index: number; total: number } {
  return { index: screens.indexOf(current) + 1, total: screens.length };
}

/** The most recently used frontend, ties going to Playnite, LaunchBox, RetroBat, Pegasus. */
function tickedFrontend(value: unknown): Record<string, unknown>[] {
  if (!Array.isArray(value)) return [];
  const rank: Record<string, number> = { playnite: 0, launchBox: 1, retroBat: 2, pegasus: 3 };
  let best = -1;
  value.forEach((entry, index) => {
    const frontend = entry as { kind?: string; modified?: number };
    const current = value[best] as { kind?: string; modified?: number } | undefined;
    const modified = Number(frontend.modified ?? 0);
    const currentModified = Number(current?.modified ?? -1);
    if (
      best < 0 ||
      modified > currentModified ||
      (modified === currentModified && (rank[frontend.kind ?? ""] ?? 9) < (rank[current?.kind ?? ""] ?? 9))
    ) {
      best = index;
    }
  });
  return value.map((entry, index) => ({ ...(entry as Record<string, unknown>), import: index === best }));
}

/** Android's install channels, the one that installs by itself first. */
const CHANNEL_RANK: Record<string, number> = { playStore: 0, apk: 1, fdroid: 2 };

/** Default answers of a step, from what its information found. */
export function defaultAnswers(step: Step, info: unknown, caps: Capabilities | null = null): Record<string, unknown> {
  const i = (info ?? {}) as Record<string, unknown>;
  switch (step) {
    case "welcome":
      // The language follows the system until it is changed on the screen or in Settings.
      return {};
    case "profile":
      return { ways: Array.isArray(i.chosen) ? (i.chosen as Way[]) : [] };
    case "existing":
      return {
        import: i.import === true,
        sync: i.sync === true,
        frontends: tickedFrontend(i.frontends),
      };
    case "stores": {
      const stores: Record<string, boolean> = {};
      const offered = caps?.stores.length
        ? caps.stores
        : ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox"];
      // A store that is not here yet stays on: its games come the day it is installed.
      for (const key of offered) stores[key] = true;
      return { stores };
    }
    case "roms": {
      const candidates = (i.candidates ?? []) as {
        path: string;
        system: string | null;
        counts: Record<string, number>;
      }[];
      return {
        roots: candidates
          .filter((c) => Object.values(c.counts ?? {}).some((n) => n > 0))
          .map((c) => ({ path: c.path, system: c.system })),
        rootsSaf: [] as { path: string; tree: string; system: string | null }[],
        extraPaths: [] as string[],
        scratch: false,
        scratchDrive: null as string | null,
        scratchSystems: ((i.scratchSystems ?? []) as string[]).slice(0, 12),
      };
    }
    case "emulators": {
      const systems = (i.systems ?? []) as {
        present?: boolean;
        install?: boolean;
        guided?: boolean;
        emulator?: string | null;
        channels?: { channel: string; version: string | null }[];
      }[];
      if (caps?.platform === "android") {
        const androidInstalls = systems
          .filter((s) => !s.present && s.emulator && (s.channels?.length ?? 0) > 0)
          .map((s) => {
            const channels = [...(s.channels ?? [])].sort(
              (a, b) => (CHANNEL_RANK[a.channel] ?? 9) - (CHANNEL_RANK[b.channel] ?? 9),
            );
            return { id: s.emulator as string, channel: channels[0].channel };
          });
        return { install: [], androidInstalls };
      }
      // One line per emulator, even when it runs several consoles of the library.
      return {
        install: [
          ...new Set(
            systems
              .filter((s) => (s.install === true || s.guided === true) && s.emulator)
              .map((s) => s.emulator as string),
          ),
        ],
      };
    }
    case "bios":
      return { folder: "" };
    case "remote":
      return {};
    case "host":
      return { enabled: true };
    case "startup":
      if (caps?.platform === "android") return { homeApp: false };
      return { startWithWindows: i.startWithWindows === true, fullscreen: i.fullscreen !== false };
    default:
      return {};
  }
}

/** The label key of "start with the system", named after the system. */
export function startWithSystemKey(caps: Capabilities | null): string {
  switch (caps?.platform) {
    case "macos":
      return "setup.startup.withMacos";
    case "linux":
      return "setup.startup.withLinux";
    default:
      return "set.startWithWindows";
  }
}

/** The emulator of a console by its name (never its id in the catalogue), then the system files
 * still missing. On Android, `note` names the apps that run it, in the catalogue or not. */
export function emulatorLine(
  s: { emulatorName: string | null; note: string },
  android: boolean,
  missing: string[] = [],
): string {
  const name = (android && s.note) || s.emulatorName || "—";
  return [name, ...(missing.length ? [missing.join(", ")] : [])].join(" · ");
}
