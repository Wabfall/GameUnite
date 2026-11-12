import type { EmulatorRow } from "./bindings/EmulatorRow";

export type RowState = "installed" | "update" | "found" | "absent" | "configure_only";
export type SheetAction = "install" | "guided" | "update" | "uninstall" | "uninstall_all";

export function rowState(r: EmulatorRow): RowState {
  if (r.installed) return r.update ? "update" : "installed";
  if (r.found) return "found";
  return r.policy === "configure-only" ? "configure_only" : "absent";
}

/** Emulators the library needs (systems with games) first, then by name. */
export function sortRows(rows: EmulatorRow[]): EmulatorRow[] {
  return [...rows].sort((a, b) => Number(b.systems.length > 0) - Number(a.systems.length > 0) || a.name.localeCompare(b.name));
}

export function sheetActions(r: EmulatorRow): SheetAction[] {
  if (r.installed) return [...(r.update ? (["update"] as const) : []), "uninstall", "uninstall_all"];
  if (r.policy === "direct") return ["install"];
  if (r.policy === "guided") return ["guided"];
  return [];
}
