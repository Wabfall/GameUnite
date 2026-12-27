// The names of the consoles, for the screens that only have their id: a folder just found, an
// emulator, a filter without a result. The lists of games carry theirs.

import { api } from "./api";

let names = $state.raw<Record<string, string> | null>(null);

/** Read by each screen that shows them, again after an import: a console can be added to ES-DE. */
export async function loadSystemNames(): Promise<void> {
  names = await api.systemNames().catch(() => names);
}

/** "Nintendo 3DS", not `n3ds`. "…" until the names are there. */
export function systemName(id: string): string {
  return names ? (names[id] ?? id) : "…";
}
