import type { PadKind } from "./bindings/PadKind";
import { glyph, type Action } from "./glyphs";

/** Same list as the core (`gu_app::modes::CODE_KEYS`). */
export const CODE_KEYS = ["up", "down", "left", "right", "accept", "favorite", "sound", "tab_prev", "tab_next"] as const;
export type CodeKey = (typeof CODE_KEYS)[number];

export const isCodeKey = (k: string): k is CodeKey => (CODE_KEYS as readonly string[]).includes(k);

const ARROWS: Partial<Record<CodeKey, string>> = { up: "↑", down: "↓", left: "←", right: "→" };

export function codeGlyph(k: CodeKey, kind: PadKind | "keyboard", confirmEast: boolean): string {
  const arrow = ARROWS[k];
  if (arrow) return arrow;
  if (k === "tab_prev" || k === "tab_next") {
    if (kind === "keyboard") return k === "tab_prev" ? "⇧Tab" : "Tab";
    const [l, r] = glyph(kind, "tabs", confirmEast).split(" ");
    return k === "tab_prev" ? l : (r ?? l);
  }
  return glyph(kind, k as Action, confirmEast);
}

/** Keyboard keys of the code entry. */
export function codeKeyOf(key: string, shift: boolean): CodeKey | null {
  switch (key) {
    case "ArrowUp":
      return "up";
    case "ArrowDown":
      return "down";
    case "ArrowLeft":
      return "left";
    case "ArrowRight":
      return "right";
    case "Enter":
      return "accept";
    case "Tab":
      return shift ? "tab_prev" : "tab_next";
  }
  const k = key.toLowerCase();
  if (k === "f") return "favorite";
  if (k === "m") return "sound";
  return null;
}
