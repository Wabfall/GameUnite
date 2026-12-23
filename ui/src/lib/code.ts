import type { Btn } from "./bindings/Btn";
import { buttonLabel, glyph, type Action, type GlyphCtx } from "./glyphs";

/** Same list as the core (`gu_app::modes::CODE_KEYS`). */
export const CODE_KEYS = [
  "up",
  "down",
  "left",
  "right",
  "accept",
  "favorite",
  "sound",
  "tab_prev",
  "tab_next",
] as const;
export type CodeKey = (typeof CODE_KEYS)[number];

/** The key behind each digit, 1 to 9 (D52). The digits lie like on a phone and the arrows point the
 * way they do on a pad: 2 is up, 4 left, 6 right, 8 down, with A in the middle. A code set with
 * the buttons before the digits is the same code. */
export const DIGITS: readonly CodeKey[] = [
  "tab_prev",
  "up",
  "tab_next",
  "left",
  "accept",
  "right",
  "sound",
  "down",
  "favorite",
];

export const isCodeKey = (k: string): k is CodeKey => (CODE_KEYS as readonly string[]).includes(k);

const ARROWS: Partial<Record<CodeKey, string>> = { up: "↑", down: "↓", left: "←", right: "→" };

export function codeGlyph(k: CodeKey, c: GlyphCtx): string {
  const arrow = ARROWS[k];
  if (arrow) return arrow;
  if (k === "tab_prev" || k === "tab_next") {
    if (c.kind === "keyboard") return k === "tab_prev" ? "⇧Tab" : "Tab";
    const b = c.actions[k];
    return b ? buttonLabel(c.labels, b as Btn) : "—";
  }
  return glyph(c, k as Action);
}

/** Keyboard keys of the code entry. */
export function codeKeyOf(key: string, shift: boolean): CodeKey | null {
  if (/^[1-9]$/.test(key)) return DIGITS[Number(key) - 1];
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
