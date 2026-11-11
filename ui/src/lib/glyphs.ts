import type { PadKind } from "./bindings/PadKind";

export type Action = "accept" | "back" | "favorite" | "sound" | "tabs";

const LABELS: Record<PadKind | "keyboard", Record<Action, string>> = {
  xbox: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB" },
  playstation: { accept: "✕", back: "○", favorite: "△", sound: "□", tabs: "L1 R1" },
  nintendo: { accept: "A", back: "B", favorite: "X", sound: "Y", tabs: "L R" },
  generic: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB" },
  keyboard: { accept: "⏎", back: "Esc", favorite: "F", sound: "M", tabs: "Tab" },
};

/** Label printed on the button that does `action` (Nintendo: A/B swap is a setting). */
export function glyph(kind: PadKind | "keyboard", action: Action, nintendoConfirmEast = true): string {
  if (kind === "nintendo" && !nintendoConfirmEast) {
    if (action === "accept") return "B";
    if (action === "back") return "A";
  }
  return LABELS[kind][action];
}
