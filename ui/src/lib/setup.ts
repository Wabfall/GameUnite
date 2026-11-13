import type { Capabilities } from "./bindings/Capabilities";
import type { SetupState } from "./bindings/SetupState";
import type { Step } from "./bindings/Step";

/** Same order as the core's `Step::ALL`. */
export const STEP_ORDER: Step[] = [
  "welcome",
  "existing",
  "stores",
  "roms",
  "emulators",
  "bios",
  "players",
  "quality",
  "accounts",
  "startup",
  "summary",
];

/** What `setup_step_info` returned for each step (typed on the component side). */
export type StepInfos = Partial<Record<Step, unknown>>;

type AnyInfo = Record<string, unknown> | null | undefined;

/** A step with nothing found and nothing to propose is marked skipped and not shown. */
function showStep(step: Step, info: AnyInfo, caps: Capabilities | null): boolean {
  // Android has no PC stores, ES-DE frontends, pad ordering or GPU level: those steps are
  // desktop only (spec §7.5).
  if (caps?.platform === "android" && (step === "existing" || step === "players" || step === "quality")) {
    return false;
  }
  // No PC store on this platform (Android), and streaming hosts live in Settings › Remote.
  if (step === "stores" && caps && caps.stores.length === 0) return false;
  if (!info) return step === "welcome" || step === "summary";
  switch (step) {
    case "existing":
      return (
        info.found === true ||
        Number(info.games ?? 0) > 0 ||
        (Array.isArray(info.frontends) && info.frontends.length > 0)
      );
    case "bios": {
      const systems = info.systems;
      return Array.isArray(systems) && systems.some((s) => (s as { state?: string }).state !== "notNeeded");
    }
    default:
      return true;
  }
}

export function stepsToShow(infos: StepInfos, caps: Capabilities | null = null): Step[] {
  return STEP_ORDER.filter((step) => showStep(step, infos[step] as AnyInfo, caps));
}

/** The first step never answered (`welcome` for a new install). */
export function firstStep(state: { steps: SetupState["steps"]; answers?: Record<string, unknown> }): Step {
  return STEP_ORDER.find((step) => !state.steps[step]) ?? "summary";
}

/** The first step to show: the first unanswered shown one, else the first shown one. */
export function firstShownStep(
  state: { steps: SetupState["steps"]; answers?: Record<string, unknown> },
  shown: Step[],
): Step {
  return shown.find((step) => !state.steps[step]) ?? shown[0] ?? "welcome";
}

export function nextStep(shown: Step[], current: Step): Step | null {
  const i = shown.indexOf(current);
  return i >= 0 && i + 1 < shown.length ? shown[i + 1] : null;
}

export function previousStep(shown: Step[], current: Step): Step | null {
  const i = shown.indexOf(current);
  return i > 0 ? shown[i - 1] : null;
}

export function progress(shown: Step[], current: Step): { index: number; total: number } {
  return { index: shown.indexOf(current) + 1, total: shown.length };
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
      (modified === currentModified &&
        (rank[frontend.kind ?? ""] ?? 9) < (rank[current?.kind ?? ""] ?? 9))
    ) {
      best = index;
    }
  });
  return value.map((entry, index) => ({ ...(entry as Record<string, unknown>), import: index === best }));
}

/** Default answers of a step, from what its information found. */
export function defaultAnswers(step: Step, info: unknown, caps: Capabilities | null = null): Record<string, unknown> {
  const i = (info ?? {}) as Record<string, unknown>;
  switch (step) {
    case "welcome":
      return {
        language: (i.language as string | null) ?? null,
        density: "auto",
        fullscreen: true,
      };
    case "existing":
      return {
        import: i.import === true,
        sync: i.sync === true,
        frontends: tickedFrontend(i.frontends),
      };
    case "stores": {
      const detected = (i.detected ?? {}) as Record<string, boolean>;
      const stores: Record<string, boolean> = {};
      for (const key of ["steam", "epic", "ubisoft", "gog", "ea", "battlenet", "xbox"]) {
        stores[key] = detected[key] ?? key === "steam";
      }
      return { stores };
    }
    case "roms": {
      const candidates = (i.candidates ?? []) as { path: string; system: string | null; counts: Record<string, number> }[];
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
          .map((s) => ({ id: s.emulator as string, channel: (s.channels as { channel: string }[])[0].channel }));
        return { install: [], androidInstalls };
      }
      return {
        install: systems
          .filter((s) => (s.install === true || s.guided === true) && s.emulator)
          .map((s) => s.emulator as string),
      };
    }
    case "bios":
      return { folder: "" };
    case "quality":
      return { widescreen: true };
    case "startup":
      if (caps?.platform === "android") return { homeApp: false };
      return { startWithWindows: i.startWithWindows === true, fullscreen: i.fullscreen !== false };
    default:
      return {};
  }
}
