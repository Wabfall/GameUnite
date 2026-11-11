import type { PadKind } from "./bindings/PadKind";

export type Action = "accept" | "back" | "favorite" | "sound" | "tabs" | "menu" | "select" | "letters";

const LABELS: Record<PadKind | "keyboard", Record<Action, string>> = {
  xbox: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB", menu: "☰", select: "⧉", letters: "LT RT" },
  playstation: { accept: "✕", back: "○", favorite: "△", sound: "□", tabs: "L1 R1", menu: "Options", select: "Share", letters: "L2 R2" },
  nintendo: { accept: "A", back: "B", favorite: "X", sound: "Y", tabs: "L R", menu: "+", select: "−", letters: "ZL ZR" },
  generic: { accept: "A", back: "B", favorite: "Y", sound: "X", tabs: "LB RB", menu: "Start", select: "Select", letters: "LT RT" },
  keyboard: { accept: "⏎", back: "Esc", favorite: "F", sound: "M", tabs: "Tab", menu: "F10", select: "R", letters: "PgUp PgDn" },
};

/** Label printed on the button that does `action` (Nintendo: A/B swap is a setting). */
export function glyph(kind: PadKind | "keyboard", action: Action, nintendoConfirmEast = true): string {
  if (kind === "nintendo" && !nintendoConfirmEast) {
    if (action === "accept") return "B";
    if (action === "back") return "A";
  }
  return LABELS[kind][action];
}
