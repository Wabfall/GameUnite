import type { Hotkeys } from "./bindings/Hotkeys";
import type { PadBtn } from "./bindings/PadBtn";
import { t } from "./i18n";

const ORDER: [keyof Hotkeys, string][] = [
  ["save", "players.hk.save"],
  ["load", "players.hk.load"],
  ["slotPrev", "players.hk.slot_prev"],
  ["slotNext", "players.hk.slot_next"],
  ["fastForward", "players.hk.ff"],
  ["rewind", "players.hk.rewind"],
  ["pause", "players.hk.pause"],
  ["screenshot", "players.hk.screenshot"],
  ["menu", "players.hk.menu"],
];

export function memoLines(h: Hotkeys, label: (b: PadBtn) => string): string[] {
  return ORDER.map(([k, key]) => `${label(h.modifier)} + ${label(h[k])} · ${t(key)}`);
}
