import { beforeEach, describe, expect, it } from "vitest";
import type { EmulatorChoice } from "./bindings/EmulatorChoice";
import type { Ended } from "./bindings/Ended";
import type { LaunchFailure } from "./bindings/LaunchFailure";
import { setLanguage } from "./i18n";
import {
  coreOptions,
  discName,
  emulatorOptions,
  exitCode,
  failureView,
  isFailure,
  missingCore,
  primaryAction,
  quickExitView,
  sessionLines,
  storeLabel,
} from "./launch";

const ended = (over: Partial<Ended> = {}): Ended => ({
  id: 7,
  name: "Diamant",
  emulator: "Eden",
  durationS: 1,
  playtimeS: 148200,
  exitCode: -1073741819,
  quickExit: true,
  logTail: ["Device loss detected"],
  logPath: "C:\\eden_log.txt",
  messages: [],
  alternatives: ["Ryujinx"],
  ...over,
});

describe("launch views", () => {
  beforeEach(() => setLanguage("fr"));

  it("shows Windows crash codes in hexadecimal", () => {
    expect(exitCode(-1073741819)).toBe("0xC0000005");
    expect(exitCode(3)).toBe("3");
  });

  it("recognises launch failures", () => {
    const f: LaunchFailure = {
      id: 1,
      name: "Zelda",
      kind: "emulator_not_found",
      message: "x",
      tried: ["C:\\a.exe"],
      alternatives: ["B"],
      install: null,
      arch: null,
      remote: null,
    };
    expect(isFailure(f)).toBe(true);
    expect(isFailure("text")).toBe(false);
    const v = failureView(f);
    expect(v.title).toBe("Zelda n'a pas pu démarrer");
    expect(v.text).toBe("L'émulateur de ce jeu est introuvable.");
    expect(v.lines).toEqual(["Chemins essayés :", "C:\\a.exe"]);
    // Where it was looked for is a detail, behind a button.
    expect(v.open).toBeFalsy();
    expect(v.alternatives).toEqual(["B"]);
    expect(failureView({ ...f, kind: "blocked", message: "NAS absent" }).text).toBe(
      "Lancement annulé par un script : NAS absent",
    );
  });

  it("explains an emulator and a core built for different processors", () => {
    const v = failureView({
      id: 1,
      name: "Zelda",
      kind: "architecture",
      message: "raw",
      tried: [],
      alternatives: [],
      install: { id: "retroarch", name: "RetroArch", guided: false, core: null },
      arch: { emulator: "RetroArch", runs: "Intel", core: "Apple Silicon" },
      remote: null,
    });
    expect(v.text).toContain("RetroArch est prévu pour Intel, mais son cœur pour Apple Silicon");
    expect(v.install?.id).toBe("retroarch");
  });

  it("says in the player's language why a game did not start on its PC, and asks the PC again", () => {
    const f: LaunchFailure = {
      id: 1,
      name: "Among Us",
      kind: "failed",
      message: "Among Us did not start on PC. Moonlight closed before the game began.",
      tried: [],
      alternatives: [],
      install: null,
      arch: null,
      remote: { trouble: "not_started", host: "PC", client: "Artemis", next: "Moonlight" },
    };
    const v = failureView(f);
    expect(v.remote).toBe(true);
    expect(v.text).toContain("Ouvre Artemis et vérifie que ce PC y est associé");
    expect(v.text).toContain("Le prochain essai se fera avec Moonlight.");
    const busy = { trouble: "busy", host: "PC", client: "Moonlight", next: null } as const;
    expect(failureView({ ...f, message: "Celeste", remote: busy }).text).toBe(
      "Celeste est déjà ouvert sur PC. Lance ce jeu pour y revenir, quitte-le, puis réessaie.",
    );
    const away = { trouble: "away", host: "PC", client: "Moonlight", next: null } as const;
    expect(failureView({ ...f, remote: away }).text).toContain("n'est pas sur le même réseau que PC");
    const other = { trouble: "other", host: "PC", client: "Moonlight", next: null } as const;
    expect(failureView({ ...f, remote: other }).text).toBe(f.message);
    expect(failureView({ ...f, remote: null }).remote).toBe(false);
  });

  it("offers to install the missing emulator", () => {
    const v = failureView({
      id: 1,
      name: "Okami",
      kind: "emulator_not_found",
      message: "",
      tried: [],
      alternatives: [],
      install: { id: "pcsx2", name: "PCSX2", guided: false, core: null },
      arch: null,
      remote: null,
    });
    expect(v.text).toBe("Il lui faut PCSX2, et GameUnite ne le trouve pas.");
    expect(v.lines).toEqual([]);
    expect(v.install).toEqual({ id: "pcsx2", label: "Installer PCSX2", core: null, guided: false });
  });

  it("offers to install a missing core, or shows where to get it when that failed", () => {
    const f: LaunchFailure = {
      id: 1,
      name: "Mario Kart DS",
      kind: "core_unknown",
      message: "melonDS DS",
      tried: ["melondsds"],
      alternatives: ["melonDS"],
      install: null,
      arch: null,
      remote: null,
    };
    expect(missingCore(f)).toBe("melondsds");
    expect(coreOptions(f, false).map((o) => o.id)).toEqual(["install", "with:melonDS"]);
    expect(coreOptions(f, true).map((o) => o.id)).toEqual(["open", "ready", "with:melonDS"]);
    // A core known to be missing: nothing to confirm.
    expect(coreOptions({ ...f, kind: "core_missing" }, true).map((o) => o.id)).toEqual(["open", "with:melonDS"]);
  });

  it("describes a quick exit", () => {
    const v = quickExitView(ended());
    expect(v.eyebrow).toBe("Le jeu s'est fermé au bout de 1 s");
    expect(v.text).toBe("Code de sortie 0xC0000005.");
    expect(v.lines).toEqual(["Dernières lignes de son journal :", "Device loss detected"]);
    expect(v.open).toBe(true);
    expect(quickExitView(ended({ logTail: [] })).lines).toEqual([]);
    expect(v.hasLog).toBe(true);
  });

  it("session lines", () => {
    expect(sessionLines(ended({ durationS: 4320, playtimeS: 148200, messages: ["sauvegarde synchronisée"] }))).toEqual([
      "Session terminée · 1 h 12",
      "41 h au total · sauvegarde synchronisée",
    ]);
  });

  it("emulator options start with the default", () => {
    const c: EmulatorChoice = {
      options: [
        { label: "Eden", available: true, detail: "" },
        { label: "Ryujinx", available: false, detail: "missing" },
      ],
      current: "Eden",
      chosen: null,
      fallback: "Eden",
    };
    expect(emulatorOptions(c)).toEqual([
      { id: "", label: "Par défaut (Eden)", on: true },
      { id: "Eden", label: "Eden", detail: undefined, disabled: false, on: false },
      { id: "Ryujinx", label: "Ryujinx", detail: "introuvable", disabled: true, on: false },
    ]);
    expect(discName("multi/FF VII (Disc 2).chd")).toBe("FF VII (Disc 2)");
    expect(discName(null)).toBe("Tous (playlist)");
  });

  it("offers Install for a game that is not installed", () => {
    const game = { installed: false };
    expect(primaryAction(game).kind).toBe("install");
    expect(primaryAction({ installed: true }).kind).toBe("play");
    expect(primaryAction({}).kind).toBe("play");
  });

  it("names the store of a game key", () => {
    expect(storeLabel("steam:1145360")).toBe("Steam");
    expect(storeLabel("battlenet:Fen")).toBe("Battle.net");
    expect(storeLabel("other:1")).toBe("other");
  });
});
