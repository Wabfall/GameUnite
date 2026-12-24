import type { CandidateRow } from "./bindings/CandidateRow";
import type { EmulatorRow } from "./bindings/EmulatorRow";
import { t } from "./i18n";

export type RowState = "installed" | "update" | "found" | "broken" | "absent" | "configure_only";
export type SheetAction = "install" | "guided" | "update" | "uninstall" | "uninstall_all";

export function rowState(r: EmulatorRow): RowState {
  if (r.installed) return r.update ? "update" : "installed";
  if (r.broken) return "broken";
  if (r.found) return "found";
  return r.policy === "configure-only" ? "configure_only" : "absent";
}

/** Emulators Home offers to install: absent (or unable to start anything), installable directly,
 * and needed by a system with games that no emulator already here covers (RetroArch often covers
 * them all). */
export function missingEmulators(rows: EmulatorRow[], android = false): EmulatorRow[] {
  const open = new Set(uncoveredSystems(rows));
  const out: EmulatorRow[] = [];
  for (const r of rows) {
    const installable = android ? androidChannels(r).length > 0 : r.policy === "direct";
    if (!installable || !["absent", "broken"].includes(rowState(r)) || !r.systems.some((s) => open.has(s))) continue;
    out.push(r);
  }
  return out;
}

/** Systems with games that no emulator already here runs. */
export function uncoveredSystems(rows: EmulatorRow[]): string[] {
  const here = (r: EmulatorRow) => ["installed", "update", "found"].includes(rowState(r));
  const covered = new Set(rows.filter(here).flatMap((r) => r.systems));
  return [...new Set(rows.flatMap((r) => r.systems))].filter((s) => !covered.has(s));
}

/** Emulators the library needs (systems with games) first, then by name. */
export function sortRows(rows: EmulatorRow[]): EmulatorRow[] {
  return [...rows].sort(
    (a, b) => Number(b.systems.length > 0) - Number(a.systems.length > 0) || a.name.localeCompare(b.name),
  );
}

export function sheetActions(r: EmulatorRow): SheetAction[] {
  if (r.installed) return [...(r.update ? (["update"] as const) : []), "uninstall", "uninstall_all"];
  if (r.policy === "direct") return ["install"];
  if (r.policy === "guided") return ["guided"];
  return [];
}

export type AndroidInstallChannel = "playStore" | "fdroid" | "apk";

/** The official Android channels a row can install through, in display order. */
export function androidChannels(r: EmulatorRow): { channel: AndroidInstallChannel; version: string | null }[] {
  const a = r.android;
  if (!a) return [];
  return [
    ...(a.playStore ? [{ channel: "playStore" as const, version: null }] : []),
    ...(a.fdroid ? [{ channel: "fdroid" as const, version: null }] : []),
    ...(a.apk ? [{ channel: "apk" as const, version: a.apk }] : []),
  ];
}

/** Recommended install first, then the newest, then by path. */
export function candidateOrder(list: CandidateRow[]): CandidateRow[] {
  return [...list].sort(
    (a, b) =>
      Number(b.recommended) - Number(a.recommended) ||
      compareVersions(b.version, a.version) ||
      a.exe.localeCompare(b.exe),
  );
}

function compareVersions(a: string | null, b: string | null): number {
  const parts = (v: string | null) => (v ?? "").split(".").map((p) => Number.parseInt(p, 10) || 0);
  const [x, y] = [parts(a), parts(b)];
  const len = Math.max(x.length, y.length);
  for (let i = 0; i < len; i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d !== 0) return d;
  }
  return 0;
}

/** What the row says under its name: install state, or where it was found. */
export function statusLine(r: EmulatorRow): string {
  if (r.installed) {
    const line = t("emu.found.installed", { version: r.installed });
    return r.update ? `${line} · ${t("emu.updates.available", { version: r.update })}` : line;
  }
  if (r.broken) return t("emu.state.broken");
  if (r.found) {
    if (r.candidates.length > 1 && !r.userChoice) return t("emu.found.choose");
    const ordered = candidateOrder(r.candidates);
    const current = ordered.find((c) => c.chosen) ?? ordered[0];
    const parts = [t("emu.found.found", { exe: current?.exe ?? r.found })];
    if (current?.version) parts.push(current.version);
    if (current?.portable) parts.push(t("emu.found.portable"));
    if (r.translated) parts.push(t("emu.found.translated", { arch: r.translated }));
    return parts.join(" · ");
  }
  return t(`emu.state.${rowState(r)}`, { version: "" });
}

/** The list in two groups: what is here, then what is not (or cannot start anything). */
export function groupRows(rows: EmulatorRow[]): { here: EmulatorRow[]; missing: EmulatorRow[] } {
  const here = (r: EmulatorRow) => ["installed", "update", "found"].includes(rowState(r));
  return { here: rows.filter(here), missing: rows.filter((r) => !here(r)) };
}

/** What the list says of an emulator when something is to know; its own page says the rest. */
export function rowNote(r: EmulatorRow): string {
  if (r.installed && r.update) return t("emu.updates.available", { version: r.update });
  if (r.installed) return "";
  if (r.broken) return t("emu.state.broken");
  if (r.found && r.candidates.length > 1 && !r.userChoice) return t("emu.found.choose");
  if (r.found && r.translated) return t("emu.found.translated", { arch: r.translated });
  return rowState(r) === "configure_only" ? t("emu.state.configure_only") : "";
}

/** The version of the emulator here, when it is known. */
export function rowVersion(r: EmulatorRow): string {
  return r.installed ?? (r.candidates.find((c) => c.chosen) ?? candidateOrder(r.candidates)[0])?.version ?? "";
}

/** Installed from the list, in one press; null when its page has more than one way, or none. */
export function quickInstall(r: EmulatorRow, android = false): "install" | "guided" | AndroidInstallChannel | null {
  if (android) {
    const channels = androidChannels(r);
    return channels.length === 1 ? channels[0].channel : null;
  }
  if (r.installed) return null;
  return r.policy === "direct" ? "install" : r.policy === "guided" ? "guided" : null;
}

/** Label and detail of one install in the choice dialog. */
export function candidateOption(c: CandidateRow): { label: string; detail: string } {
  const detail = [c.version, t(`emu.found.source.${c.source}`), c.recommended ? t("emu.found.recommended") : ""]
    .filter(Boolean)
    .join(" · ");
  return { label: c.exe, detail };
}

/** Installed emulators with a newer download. */
export function withUpdates(rows: EmulatorRow[]): EmulatorRow[] {
  return rows.filter((r) => r.installed && r.update);
}
