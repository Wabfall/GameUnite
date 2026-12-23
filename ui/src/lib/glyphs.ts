import type { Btn } from "./bindings/Btn";
import type { PadKind } from "./bindings/PadKind";
import { prettyKey, type KeyAction, type KeyMap } from "./keymap";

export type Action = "accept" | "back" | "favorite" | "sound" | "tabs" | "menu" | "select" | "letters" | "adjust";

/** What is printed on each button (by position) of each kind of pad. */
const BUTTONS: Record<PadKind, Partial<Record<Btn, string>>> = {
  xbox: {
    south: "A",
    east: "B",
    west: "X",
    north: "Y",
    lb: "LB",
    rb: "RB",
    lt: "LT",
    rt: "RT",
    start: "☰",
    select: "⧉",
    l3: "L3",
    r3: "R3",
  },
  playstation: {
    south: "✕",
    east: "○",
    west: "□",
    north: "△",
    lb: "L1",
    rb: "R1",
    lt: "L2",
    rt: "R2",
    start: "Options",
    select: "Share",
    l3: "L3",
    r3: "R3",
  },
  nintendo: {
    south: "B",
    east: "A",
    west: "Y",
    north: "X",
    lb: "L",
    rb: "R",
    lt: "ZL",
    rt: "ZR",
    start: "+",
    select: "−",
    l3: "L3",
    r3: "R3",
  },
  generic: {
    south: "A",
    east: "B",
    west: "X",
    north: "Y",
    lb: "LB",
    rb: "RB",
    lt: "LT",
    rt: "RT",
    start: "Start",
    select: "Select",
    l3: "L3",
    r3: "R3",
  },
};

export const buttonLabel = (labels: PadKind, btn: Btn): string => BUTTONS[labels][btn] ?? btn;

/** Default profile (same as `gu_input::Profile::default_for`): action → button. */
export function defaultActions(kind: PadKind, confirmEast: boolean): Record<string, Btn> {
  const swap = kind === "nintendo" && confirmEast;
  return {
    accept: swap ? "east" : "south",
    back: swap ? "south" : "east",
    favorite: "north",
    sound: "west",
    tab_prev: "lb",
    tab_next: "rb",
    page_prev: "lt",
    page_next: "rt",
    menu: "start",
    select: "select",
  };
}

/** `kind`: the device; `labels`: whose button names to print; `actions`: action → button. */
export type GlyphCtx = {
  kind: PadKind | "keyboard";
  labels: PadKind;
  actions: { [a in string]?: string };
  keys: KeyMap;
};

const PAIRS: Partial<Record<Action, [string, string]>> = {
  tabs: ["tab_prev", "tab_next"],
  letters: ["page_prev", "page_next"],
};

/** Label of the button (or key) doing `action` now. */
export function glyph(c: GlyphCtx, action: Action): string {
  if (action === "adjust") return "◀ ▶";
  const ids = PAIRS[action] ?? [action];
  if (c.kind === "keyboard") return ids.map((a) => prettyKey(c.keys[a as KeyAction]?.[0] ?? "—")).join(" ");
  return ids
    .map((a) => {
      const b = c.actions[a];
      return b ? buttonLabel(c.labels, b as Btn) : "—";
    })
    .join(" ");
}
