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

const ARROWS: Partial<Record<PadBtn, string>> = { up: "↑", down: "↓", left: "←", right: "→" };

/** The shortcuts of a game: the button held, then what each other button does with it. */
export function memo(h: Hotkeys, label: (b: PadBtn) => string): { held: string; keys: [string, string][] } {
  const name = (b: PadBtn) => ARROWS[b] ?? label(b);
  return { held: name(h.modifier), keys: ORDER.map(([k, key]) => [name(h[k]), t(key)]) };
}
