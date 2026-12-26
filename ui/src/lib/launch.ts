import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import type { Ended } from "./bindings/Ended";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import type { RemoteProblem } from "./bindings/RemoteProblem";
import { duration } from "./format";
import { t } from "./i18n";

/** What the launch error screen can offer to install. */
export type LaunchInstall = { id: string; label: string; core: string | null; guided: boolean };

/** What the launch error screen shows (maquette 11). */
export type LaunchErrorView = {
  id: number;
  name: string;
  eyebrow: string;
  title: string;
  text: string;
  /** The paths tried, or the end of the log. */
  lines: string[];
  /** They are the reason, and not only where it was looked for: shown at once. */
  open?: boolean;
  alternatives: string[];
  hasLog: boolean;
  install: LaunchInstall | null;
  /** macOS Gatekeeper blocked the app: show the Privacy & Security steps. */
  gatekeeper?: boolean;
  /** The game was asked of a host: "try again" asks it again. */
  remote?: boolean;
};

/** Text macOS and `open` produce when Gatekeeper blocks a quarantined app. */
export function looksLikeGatekeeper(exitCode: number | null, log: string[]): boolean {
  const text = log.join("\n").toLowerCase();
  return (
    text.includes("damaged") ||
    text.includes("cannot be opened") ||
    text.includes("can’t be opened") ||
    text.includes("can't be opened") ||
    text.includes("apple cannot check it for malicious software") ||
    text.includes("unidentified developer")
  );
}

/** One line of a choice dialog. `heading`: a title line between groups, never focused nor picked. */
export type ChoiceOption = {
  id: string;
  label: string;
  detail?: string;
  image?: string;
  disabled?: boolean;
  on?: boolean;
  heading?: boolean;
  /** Outline drawn before the label (24 × 24). */
  icon?: string;
  /** Second line, under the label; `detail` stays at the end of the line. */
  sub?: string;
};

export function isFailure(e: unknown): e is LaunchFailure {
  return typeof e === "object" && e !== null && "kind" in e && "message" in e && "id" in e;
}

/** Windows crash codes (NTSTATUS) read better in hexadecimal: -1073741819 → 0xC0000005. */
export function exitCode(code: number): string {
  return code < 0 || code > 0xffff ? "0x" + (code >>> 0).toString(16).toUpperCase().padStart(8, "0") : String(code);
}

/** What went wrong on the way to a host, and what the player can do about it. */
function remoteText(p: RemoteProblem, message: string): string {
  const { host, client } = p;
  const next = p.next ? ` ${t("launch.remote.next", { next: p.next })}` : "";
  switch (p.trouble) {
    case "asleep":
      return t("launch.remote.asleep", { host });
    case "away":
      return t("launch.remote.away", { host });
    case "not_ready":
      return t("launch.remote.not_ready", { host, action: t("set.remote.apollo.add") });
    case "no_streamer":
      return t("launch.remote.no_streamer", { host });
    case "refused":
      return t("launch.remote.refused", { host, message });
    case "busy":
      return t("launch.remote.busy", { host, game: message });
    case "no_client":
      return t("launch.remote.no_client", { host, client });
    case "not_started":
      return t("launch.remote.not_started", { host, client }) + next;
    case "other":
      return message;
  }
}

export function failureView(f: LaunchFailure): LaunchErrorView {
  const gatekeeper = looksLikeGatekeeper(null, [f.message]);
  const text =
    f.kind === "emulator_not_found"
      ? f.install
        ? t("launch.needs", { emulator: f.install.name })
        : t("launch.not_found")
      : f.kind === "blocked"
        ? t("launch.blocked", { message: f.message })
        : f.kind === "empty_file"
          ? t("game.warn.rom_empty")
          : f.kind === "closed_right_away"
            ? t("launch.closed_right_away")
            : f.kind === "needs_path"
              ? t("launch.needs_path")
              : f.kind === "architecture" && f.arch
                ? t("launch.arch", { emulator: f.arch.emulator, runs: f.arch.runs, core: f.arch.core })
                : f.remote
                  ? remoteText(f.remote, f.message)
                  : f.message;
  return {
    id: f.id,
    name: f.name,
    eyebrow: "",
    title: gatekeeper ? t("emu.gatekeeper.title", { name: f.name }) : t("launch.failed.title", { name: f.name }),
    text: gatekeeper ? t("emu.gatekeeper.steps", { name: f.name }) : text,
    lines: f.kind === "emulator_not_found" && f.tried.length ? [t("launch.tried"), ...f.tried] : [],
    alternatives: f.alternatives,
    hasLog: false,
    gatekeeper,
    remote: !!f.remote,
    install: f.install
      ? {
          id: f.install.id,
          label: t(f.install.core ? "launch.install_core" : "launch.install", {
            name: f.install.core ?? f.install.name,
          }),
          core: f.install.core,
          guided: f.install.guided,
        }
      : null,
  };
}

export function quickExitView(e: Ended): LaunchErrorView {
  const gatekeeper = looksLikeGatekeeper(e.exitCode, e.logTail);
  return {
    id: e.id,
    name: e.name,
    eyebrow: t("launch.quick.eyebrow", { n: e.durationS }),
    title: gatekeeper ? t("emu.gatekeeper.title", { name: e.name }) : t("launch.quick.title", { name: e.name }),
    text: gatekeeper
      ? t("emu.gatekeeper.steps", { name: e.name })
      : e.exitCode === null
        ? ""
        : t("launch.quick.code", { code: exitCode(e.exitCode) }),
    lines: gatekeeper || !e.logTail.length ? [] : [t("launch.quick.log"), ...e.logTail],
    open: true,
    alternatives: gatekeeper ? [] : e.alternatives,
    hasLog: gatekeeper ? false : e.logPath !== null,
    gatekeeper,
    install: null,
  };
}

/** The two lines of the "session over" panel (maquette 12). */
export function sessionLines(e: Ended): [string, string] {
  const second = [e.playtimeS ? t("session.total", { d: duration(e.playtimeS) }) : "", ...e.messages];
  return [t("session.ended", { d: duration(Math.max(e.durationS, 1)) }), second.filter(Boolean).join(" · ")];
}

/** Choices of the emulator picker: "default" first, then each command of the system. */
export function emulatorOptions(c: EmulatorChoice): ChoiceOption[] {
  return [
    { id: "", label: t("choice.default", { name: c.fallback ?? "?" }), on: c.chosen === null },
    ...c.options.map((o) => ({
      id: o.label,
      label: o.label,
      detail: o.available ? undefined : t("choice.unavailable"),
      disabled: !o.available,
      on: o.label === c.chosen,
    })),
  ];
}

/** The core RetroArch lacks, as its file is named; null for any other failure. */
export function missingCore(f: LaunchFailure): string | null {
  return f.kind === "core_missing" || f.kind === "core_unknown" ? (f.tried[0] ?? null) : null;
}

/** RetroArch lacks a core: GameUnite installs it, or another emulator. `byHand`: it could not,
 * so where to get it in RetroArch comes instead. */
export function coreOptions(f: LaunchFailure, byHand: boolean): ChoiceOption[] {
  return [
    ...(byHand
      ? [{ id: "open", label: t("launch.core.open"), detail: t("launch.core.steps", { core: f.message }) }]
      : [{ id: "install", label: t("launch.core.install"), detail: t("launch.core.install_help") }]),
    // GameUnite cannot see the cores of every RetroArch: the player says it once.
    ...(byHand && f.kind === "core_unknown" ? [{ id: "ready", label: t("launch.core.ready", { name: f.name }) }] : []),
    ...f.alternatives.slice(0, 3).map((a) => ({ id: `with:${a}`, label: t("launch.try", { name: a }) })),
  ];
}

/** `multi/FF VII (Disc 2).chd` → `FF VII (Disc 2)`; no disc → the whole playlist. */
export function discName(path: string | null): string {
  if (!path) return t("game.disc.all");
  return (path.split("/").pop() ?? path).replace(/\.[^.]+$/, "");
}

/** Store names shown in the interface, mirroring `Store::label` in `gu-pcgames`. */
export const STORE_LABELS: Record<string, string> = {
  steam: "Steam",
  epic: "Epic Games",
  ubisoft: "Ubisoft Connect",
  gog: "GOG",
  ea: "EA app",
  battlenet: "Battle.net",
  xbox: "Xbox",
  riot: "Riot Games",
  ankama: "Ankama",
  minecraft: "Minecraft",
  amazon: "Amazon Games",
  itch: "itch.io",
  rockstar: "Rockstar Games",
  hoyoverse: "HoYoPlay",
  wargaming: "Wargaming Game Center",
  roblox: "Roblox",
  lutris: "Lutris",
  local: "GameUnite",
  custom: "GameUnite",
};

/** `steam:1145360` → `Steam`; unknown prefixes are returned as they are. */
export function storeLabel(key: string): string {
  const prefix = key.split(":")[0] ?? key;
  return STORE_LABELS[prefix] ?? prefix;
}

/** Play an installed game; open its store to install an owned one. */
export function primaryAction(game: { installed?: boolean }): { kind: "play" | "install" } {
  return { kind: game.installed === false ? "install" : "play" };
}
